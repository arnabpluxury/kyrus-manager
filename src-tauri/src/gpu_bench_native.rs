//! Native Unlocked-FPS AAA & FurMark 3D GPU Benchmark Engine (`wgpu 25` DX12 / Vulkan + `winit 0.30`).
//!
//! - Renders at exact render-scaled resolution (`width * scale x height * scale`) into a native GPU offscreen
//!   render target synced via real hardware fences (`queue.on_submitted_work_done`), bypassing Windows DWM &
//!   driver global VSync without altering any NVIDIA/AMD user settings.
//! - Ships 6 heavy 3D scenes (keys 1-6 live):
//!   1. `vice-neon-city`       — GTA-6-inspired coastal neon waterfront city, wet reflections, ocean & skyscrapers
//!   2. `alpine-sunlit-valley` — Daylight open-world canyon, Rayleigh sky, volumetric sunbeams & reflective lake
//!   3. `rt-chrome-gallery`    — Multi-bounce real-time ray-traced chrome/glass/gold mirror gallery
//!   4. `furmark-donut`        — Classic 24–80 shell volumetric extruded furry torus + plasma vortex
//!   5. `furmark-knot`         — FurMark 2 heavy trefoil torus-knot (24–80 fur shells)
//!   6. `geometry-storm`       — 16K–72K instanced metallic PBR crystals (up to 2.5M+ verts/frame)
//! - Every graphics setting (Texture Quality, Mesh Quality, Ray Tracing Bounces, Ray Reconstruction,
//!   Reflections, Volumetrics, Upscaler Render Scale + CAS Resolve) genuinely drives real GPU shader & mesh load.

use crate::gpu_bench_hud::{FontAtlas, HudBuilder, HudVertex, HUD_WGSL};
use crate::jobs;
use crate::shellutil;
use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::f32::consts::TAU;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeGpuBenchConfig {
    pub scene: String,
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    pub duration_sec: Option<u32>,
    pub api: String, // "dx12" | "vulkan" | "auto"
    pub thermal_cutoff_c: u32,
    #[serde(default = "default_q2")]
    pub texture_quality: u32, // 0=Low, 1=Med, 2=High, 3=Ultra
    #[serde(default = "default_q2")]
    pub mesh_quality: u32, // 0=Low, 1=Med, 2=High, 3=Ultra
    #[serde(default = "default_q1")]
    pub ray_tracing: u32, // 0=Off, 1=Reflections, 2=RT GI+Shadows, 3=Path Traced 3-Bounce
    #[serde(default)]
    pub ray_reconstruction: bool,
    #[serde(default = "default_q2")]
    pub volumetrics: u32, // 0=Low, 1=Med, 2=High, 3=Ultra
    #[serde(default = "default_q2")]
    pub reflections: u32, // 0=SSR, 1=Planar, 2=Full RT
    #[serde(default = "default_upscaler")]
    pub upscaler_preset: String, // "native" | "quality" | "balanced" | "performance" | "ultra-perf"
    #[serde(default)]
    pub fur_shells: Option<u32>,
}

fn default_q1() -> u32 {
    1
}
fn default_q2() -> u32 {
    2
}
fn default_upscaler() -> String {
    "native".into()
}

fn upscaler_scale(preset: &str) -> f32 {
    match preset {
        "quality" => 0.67,
        "balanced" => 0.58,
        "performance" => 0.50,
        "ultra-perf" => 0.35,
        _ => 1.0,
    }
}

fn upscaler_label(preset: &str) -> &'static str {
    match preset {
        "quality" => "QUALITY 67%",
        "balanced" => "BALANCED 58%",
        "performance" => "PERF 50%",
        "ultra-perf" => "ULTRA PERF 35%",
        _ => "NATIVE 100%",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct NativeGpuBenchTick {
    pub event_type: String,
    pub scene: String,
    pub api: String,
    pub adapter_name: String,
    pub present_mode: String,
    pub width: u32,
    pub height: u32,
    pub render_width: u32,
    pub render_height: u32,
    pub fullscreen: bool,
    pub fps: f64,
    pub avg_fps: f64,
    pub min_fps: f64,
    pub max_fps: f64,
    pub one_percent_low: f64,
    pub point_one_percent_low: f64,
    pub frame_time_ms: f64,
    pub frames: u64,
    pub elapsed_sec: f64,
    pub duration_sec: Option<u32>,
    pub score: u32,
    pub gpu_temp_c: Option<f32>,
    pub peak_temp_c: Option<f32>,
    pub gpu_load_pct: Option<f32>,
    pub power_w: Option<f32>,
    pub power_limit_w: Option<f32>,
    pub peak_power_w: Option<f32>,
    pub clock_mhz: Option<u32>,
    pub peak_clock_mhz: Option<u32>,
    pub vram_used_mb: Option<u32>,
    pub vram_total_mb: Option<u32>,
    pub fan_pct: Option<u32>,
    pub thermal_cutoff_tripped: bool,
}

#[derive(Clone, Default)]
struct LiveSensorData {
    temp_c: Option<f32>,
    peak_temp_c: Option<f32>,
    load_pct: Option<f32>,
    power_w: Option<f32>,
    power_limit_w: Option<f32>,
    peak_power_w: Option<f32>,
    clock_mhz: Option<u32>,
    peak_clock_mhz: Option<u32>,
    vram_used_mb: Option<u32>,
    vram_total_mb: Option<u32>,
    fan_pct: Option<u32>,
}

pub fn launch_native_gpu_bench(
    app: AppHandle,
    cfg: NativeGpuBenchConfig,
) -> Result<NativeGpuBenchTick, String> {
    let exe = std::env::current_exe().map_err(|e| format!("Failed to locate exe: {}", e))?;
    let cfg_json =
        serde_json::to_string(&cfg).map_err(|e| format!("Serialize config failed: {}", e))?;

    let job_title = format!(
        "GPU 3D {} ({}x{})",
        scene_display_name(&cfg.scene),
        cfg.width,
        cfg.height
    );
    let handle = jobs::JobHandle::start(
        "benchmark",
        &job_title,
        "Launching native unlocked DX12/Vulkan engine",
        cfg.duration_sec.unwrap_or(0) as u64,
        false,
        true,
    );

    let mut cmd = Command::new(&exe);
    cmd.arg("--gpu-bench")
        .arg(&cfg_json)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to launch native GPU benchmark window: {}", e))?;

    handle.set_child_pid(Some(child.id()));

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Failed to attach stdout pipe".to_string())?;
    let reader = BufReader::new(stdout);
    let mut last_tick: Option<NativeGpuBenchTick> = None;

    for line in reader.lines().flatten() {
        if handle.is_cancelled() {
            let _ = child.kill();
            break;
        }
        let trimmed = line.trim();
        if !trimmed.starts_with('{') {
            continue;
        }
        if let Ok(tick) = serde_json::from_str::<NativeGpuBenchTick>(trimmed) {
            let detail = format!(
                "{:.1} FPS · {}°C · {} · {}x{}",
                tick.fps,
                tick.gpu_temp_c
                    .map(|t| format!("{:.0}", t))
                    .unwrap_or_else(|| "-".into()),
                tick.api,
                tick.render_width,
                tick.render_height
            );
            handle.update(
                &detail,
                tick.elapsed_sec.round() as u64,
                cfg.duration_sec.unwrap_or(0) as u64,
                0,
            );
            let _ = app.emit("gpu-bench-tick", &tick);
            last_tick = Some(tick);
        }
    }

    let status = child.wait();
    if handle.is_cancelled() {
        handle.finish("cancelled", "GPU benchmark stopped by user", 0);
        if let Some(mut t) = last_tick {
            t.event_type = "final".into();
            return Ok(t);
        }
        return Err("GPU benchmark cancelled".into());
    }

    if let Some(mut final_tick) = last_tick {
        final_tick.event_type = "final".into();
        let summary = format!(
            "Score {} · Avg {:.1} FPS · 1% Low {:.1} FPS",
            final_tick.score, final_tick.avg_fps, final_tick.one_percent_low
        );
        handle.finish("completed", &summary, 0);
        let _ = app.emit("gpu-bench-tick", &final_tick);
        Ok(final_tick)
    } else {
        let code = status.map(|s| s.code().unwrap_or(-1)).unwrap_or(-1);
        handle.finish("failed", "Native GPU renderer exited without results", 0);
        Err(format!(
            "Native GPU renderer exited unexpectedly (code {}). Ensure DirectX 12 or Vulkan GPU drivers are active.",
            code
        ))
    }
}

fn scene_display_name(scene: &str) -> &'static str {
    match scene {
        "vice-neon-city" => "Vice Neon Waterfront",
        "alpine-sunlit-valley" => "Alpine Sunlit Valley",
        "rt-chrome-gallery" => "Path-Traced Mirror Cathedral",
        "furmark-donut" => "FurMark Donut",
        "furmark-knot" => "FurMark 2 Knot",
        "geometry-storm" => "Geometry Storm",
        _ => "Vice Neon Waterfront",
    }
}

fn scene_index(scene: &str) -> usize {
    match scene {
        "vice-neon-city" => 0,
        "alpine-sunlit-valley" => 1,
        "rt-chrome-gallery" => 2,
        "furmark-donut" => 3,
        "furmark-knot" => 4,
        "geometry-storm" => 5,
        _ => 0,
    }
}

fn scene_from_index(idx: usize) -> &'static str {
    match idx {
        0 => "vice-neon-city",
        1 => "alpine-sunlit-valley",
        2 => "rt-chrome-gallery",
        3 => "furmark-donut",
        4 => "furmark-knot",
        5 => "geometry-storm",
        _ => "vice-neon-city",
    }
}

fn quality_word(q: u32) -> &'static str {
    match q {
        0 => "LOW",
        1 => "MED",
        2 => "HIGH",
        _ => "ULTRA",
    }
}

fn rt_word(rt: u32) -> &'static str {
    match rt {
        0 => "OFF",
        1 => "REFL",
        2 => "GI+SHAD",
        _ => "PATH 3B",
    }
}

// ---------------------------------------------------------------------------
// 3D Geometry Builders & Math
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct MeshVertex {
    pos: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct SceneUniforms {
    view_proj: [[f32; 4]; 4],
    model: [[f32; 4]; 4],
    time: f32,
    shell_count: f32,
    width: f32,
    height: f32,
    scene_mode: u32,
    tex_q: u32,
    mesh_q: u32,
    rt_level: u32,
    vol_q: u32,
    refl_q: u32,
    ray_recon: u32,
    _pad: u32,
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct BlitUniforms {
    inv_res: [f32; 2],
    ray_recon: f32,
    sharpen: f32,
}

fn build_torus(major_r: f32, minor_r: f32, seg_u: u32, seg_v: u32) -> (Vec<MeshVertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(((seg_u + 1) * (seg_v + 1)) as usize);
    let mut indices = Vec::with_capacity((seg_u * seg_v * 6) as usize);
    for iu in 0..=seg_u {
        let u = (iu as f32 / seg_u as f32) * TAU;
        let (cu, su) = (u.cos(), u.sin());
        for iv in 0..=seg_v {
            let v = (iv as f32 / seg_v as f32) * TAU;
            let (cv, sv) = (v.cos(), v.sin());
            let r = major_r + minor_r * cv;
            verts.push(MeshVertex {
                pos: [r * cu, minor_r * sv, r * su],
                normal: [cv * cu, sv, cv * su],
                uv: [iu as f32 / seg_u as f32, iv as f32 / seg_v as f32],
            });
        }
    }
    let stride = seg_v + 1;
    for iu in 0..seg_u {
        for iv in 0..seg_v {
            let a = iu * stride + iv;
            let b = (iu + 1) * stride + iv;
            let c = (iu + 1) * stride + iv + 1;
            let d = iu * stride + iv + 1;
            indices.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }
    (verts, indices)
}

fn trefoil_point(t: f32) -> [f32; 3] {
    [
        (t.sin() + 2.0 * (2.0 * t).sin()) * 0.56,
        (t.cos() - 2.0 * (2.0 * t).cos()) * 0.56,
        -((3.0 * t).sin()) * 0.68,
    ]
}

fn v_sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn v_cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn v_norm(a: [f32; 3]) -> [f32; 3] {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-6);
    [a[0] / l, a[1] / l, a[2] / l]
}

fn build_trefoil_knot(tube_r: f32, seg_u: u32, seg_v: u32) -> (Vec<MeshVertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(((seg_u + 1) * (seg_v + 1)) as usize);
    let mut indices = Vec::with_capacity((seg_u * seg_v * 6) as usize);
    for iu in 0..=seg_u {
        let t = (iu as f32 / seg_u as f32) * TAU;
        let p = trefoil_point(t);
        let tangent = v_norm(v_sub(trefoil_point(t + 0.002), trefoil_point(t - 0.002)));
        let up = if tangent[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
        let binorm = v_norm(v_cross(tangent, up));
        let normal_frame = v_norm(v_cross(binorm, tangent));
        for iv in 0..=seg_v {
            let v = (iv as f32 / seg_v as f32) * TAU;
            let (cv, sv) = (v.cos(), v.sin());
            let n = [
                normal_frame[0] * cv + binorm[0] * sv,
                normal_frame[1] * cv + binorm[1] * sv,
                normal_frame[2] * cv + binorm[2] * sv,
            ];
            verts.push(MeshVertex {
                pos: [p[0] + n[0] * tube_r, p[1] + n[1] * tube_r, p[2] + n[2] * tube_r],
                normal: v_norm(n),
                uv: [iu as f32 / seg_u as f32, iv as f32 / seg_v as f32],
            });
        }
    }
    let stride = seg_v + 1;
    for iu in 0..seg_u {
        for iv in 0..seg_v {
            let a = iu * stride + iv;
            let b = (iu + 1) * stride + iv;
            let c = (iu + 1) * stride + iv + 1;
            let d = iu * stride + iv + 1;
            indices.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }
    (verts, indices)
}

fn build_octahedron() -> (Vec<MeshVertex>, Vec<u32>) {
    let top = [0.0, 1.35, 0.0];
    let bot = [0.0, -1.35, 0.0];
    let ring = [
        [0.85, 0.0, 0.0],
        [0.425, 0.0, 0.736],
        [-0.425, 0.0, 0.736],
        [-0.85, 0.0, 0.0],
        [-0.425, 0.0, -0.736],
        [0.425, 0.0, -0.736],
    ];
    let mut verts = Vec::new();
    let mut indices = Vec::new();
    let mut push_tri = |a: [f32; 3], b: [f32; 3], c: [f32; 3]| {
        let n = v_norm(v_cross(v_sub(b, a), v_sub(c, a)));
        let base = verts.len() as u32;
        verts.push(MeshVertex { pos: a, normal: n, uv: [0.0, 0.0] });
        verts.push(MeshVertex { pos: b, normal: n, uv: [1.0, 0.0] });
        verts.push(MeshVertex { pos: c, normal: n, uv: [0.5, 1.0] });
        indices.extend_from_slice(&[base, base + 1, base + 2]);
    };
    for i in 0..6 {
        let a = ring[i];
        let b = ring[(i + 1) % 6];
        push_tri(top, a, b);
        push_tri(bot, b, a);
    }
    (verts, indices)
}

fn mat4_mul(a: [[f32; 4]; 4], b: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut out = [[0.0; 4]; 4];
    for c in 0..4 {
        for r in 0..4 {
            out[c][r] = a[0][r] * b[c][0] + a[1][r] * b[c][1] + a[2][r] * b[c][2] + a[3][r] * b[c][3];
        }
    }
    out
}

fn mat4_perspective(fov_y_rad: f32, aspect: f32, near: f32, far: f32) -> [[f32; 4]; 4] {
    let f = 1.0 / (fov_y_rad * 0.5).tan();
    [
        [f / aspect, 0.0, 0.0, 0.0],
        [0.0, f, 0.0, 0.0],
        [0.0, 0.0, far / (near - far), -1.0],
        [0.0, 0.0, (far * near) / (near - far), 0.0],
    ]
}

fn mat4_translate(x: f32, y: f32, z: f32) -> [[f32; 4]; 4] {
    [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [x, y, z, 1.0]]
}

fn mat4_rot_y(a: f32) -> [[f32; 4]; 4] {
    let (s, c) = a.sin_cos();
    [[c, 0.0, -s, 0.0], [0.0, 1.0, 0.0, 0.0], [s, 0.0, c, 0.0], [0.0, 0.0, 0.0, 1.0]]
}

fn mat4_rot_x(a: f32) -> [[f32; 4]; 4] {
    let (s, c) = a.sin_cos();
    [[1.0, 0.0, 0.0, 0.0], [0.0, c, s, 0.0], [0.0, -s, c, 0.0], [0.0, 0.0, 0.0, 1.0]]
}

// ---------------------------------------------------------------------------
// WGSL Shaders:
// 1. CAS Upscaler + Edge-Preserving Bilateral Ray Reconstruction Resolve
// 2. 3 AAA Realistic 3D Scenes (Vice Neon Waterfront, Alpine Sunlit Valley, Path-Traced Mirror Cathedral)
//    + FurMark Plasma Tunnel Backdrop
// 3. 24–80 Shell Volumetric Extruded Fur Shader (FurMark Donut & Knot)
// 4. 16K–72K Instanced PBR Metallic Crystal Storm Shader
// ---------------------------------------------------------------------------

const BLIT_AND_RECON_WGSL: &str = r#"
@group(0) @binding(0) var t_scene: texture_2d<f32>;
@group(0) @binding(1) var s_scene: sampler;
struct BlitU {
    inv_res: vec2<f32>,
    ray_recon: f32,
    sharpen: f32,
};
@group(0) @binding(2) var<uniform> bu: BlitU;

struct Vout {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_blit(@builtin(vertex_index) vid: u32) -> Vout {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0)
    );
    var o: Vout;
    o.clip = vec4<f32>(pos[vid], 0.0, 1.0);
    o.uv = vec2<f32>(pos[vid].x * 0.5 + 0.5, 0.5 - pos[vid].y * 0.5);
    return o;
}

@fragment
fn fs_blit(v: Vout) -> @location(0) vec4<f32> {
    let c = textureSample(t_scene, s_scene, v.uv).rgb;
    if (bu.ray_recon < 0.5 && bu.sharpen < 0.05) {
        return vec4<f32>(c, 1.0);
    }
    let dx = vec2<f32>(bu.inv_res.x, 0.0);
    let dy = vec2<f32>(0.0, bu.inv_res.y);
    let n = textureSample(t_scene, s_scene, v.uv - dy).rgb;
    let s = textureSample(t_scene, s_scene, v.uv + dy).rgb;
    let e = textureSample(t_scene, s_scene, v.uv + dx).rgb;
    let w = textureSample(t_scene, s_scene, v.uv - dx).rgb;

    var out_col = c;
    // Real edge-preserving 9-tap bilateral spatial Ray Reconstruction filter
    if (bu.ray_recon > 0.5) {
        let ne = textureSample(t_scene, s_scene, v.uv + dx - dy).rgb;
        let nw = textureSample(t_scene, s_scene, v.uv - dx - dy).rgb;
        let se = textureSample(t_scene, s_scene, v.uv + dx + dy).rgb;
        let sw = textureSample(t_scene, s_scene, v.uv - dx + dy).rgb;
        var sum = c * 2.0;
        var wt = 2.0;
        let taps = array<vec3<f32>, 8>(n, s, e, w, ne, nw, se, sw);
        for (var i = 0; i < 8; i = i + 1) {
            let diff = length(taps[i] - c);
            let k = exp(-diff * diff * 28.0) * select(0.75, 1.0, i < 4);
            sum += taps[i] * k;
            wt += k;
        }
        out_col = sum / wt;
    }

    // AMD-style Contrast-Adaptive Sharpening (CAS) for upscaled render targets
    if (bu.sharpen > 0.05) {
        let mn = min(min(min(n, s), min(e, w)), out_col);
        let mx = max(max(max(n, s), max(e, w)), out_col);
        let amp = clamp(min(mn, vec3<f32>(1.0) - mx) / max(mx, vec3<f32>(0.001)), vec3<f32>(0.0), vec3<f32>(1.0));
        let k = sqrt(amp) * (-0.16 * bu.sharpen);
        out_col = clamp((out_col + (n + s + e + w) * k) / (vec3<f32>(1.0) + 4.0 * k), vec3<f32>(0.0), vec3<f32>(1.0));
    }
    return vec4<f32>(out_col, 1.0);
}
"#;

const AAA_SCENES_WGSL: &str = r#"
struct Uniforms {
    view_proj: mat4x4<f32>,
    model: mat4x4<f32>,
    time: f32,
    shell_count: f32,
    width: f32,
    height: f32,
    scene_mode: u32,
    tex_q: u32,
    mesh_q: u32,
    rt_level: u32,
    vol_q: u32,
    refl_q: u32,
    ray_recon: u32,
    _pad: u32,
};
@group(0) @binding(0) var<uniform> u: Uniforms;

struct Vout {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_full(@builtin(vertex_index) vid: u32) -> Vout {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0)
    );
    var o: Vout;
    o.clip = vec4<f32>(pos[vid], 0.9999, 1.0);
    o.uv = pos[vid] * 0.5 + 0.5;
    return o;
}

fn hash21(p_in: vec2<f32>) -> f32 {
    var p = fract(p_in * vec2<f32>(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash21(i), hash21(i + vec2<f32>(1.0, 0.0)), w.x),
        mix(hash21(i + vec2<f32>(0.0, 1.0)), hash21(i + vec2<f32>(1.0, 1.0)), w.x),
        w.y
    );
}

fn fbm2(p_in: vec2<f32>, octaves: u32) -> f32 {
    var p = p_in;
    var v = 0.0;
    var a = 0.5;
    let count = clamp(octaves, 2u, 8u);
    for (var i = 0u; i < 8u; i = i + 1u) {
        if (i >= count) { break; }
        v += a * noise2(p);
        p = vec2<f32>(p.x * 1.62 - p.y * 1.24, p.x * 1.24 + p.y * 1.62) + vec2<f32>(13.1, 7.7);
        a *= 0.5;
    }
    return v;
}

fn sd_box(p: vec3<f32>, b: vec3<f32>) -> f32 {
    let q = abs(p) - b;
    return length(max(q, vec3<f32>(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0);
}

// =========================================================================
// SCENE 0: VICE NEON WATERFRONT (GTA-6-INSPIRED COASTAL CITY + WET PBR + RT)
// =========================================================================
fn vice_sky(rd: vec3<f32>) -> vec3<f32> {
    let h = clamp(rd.y, 0.0, 1.0);
    let sunset_dir = normalize(vec3<f32>(-0.35, 0.14, -1.0));
    let sun_dot = max(dot(rd, sunset_dir), 0.0);
    // Warm tropical Miami/Vice twilight gradient
    var sky = mix(vec3<f32>(0.18, 0.07, 0.20), vec3<f32>(0.03, 0.04, 0.12), pow(h, 0.55));
    sky += vec3<f32>(1.0, 0.36, 0.22) * pow(sun_dot, 7.0) * 0.65;
    sky += vec3<f32>(1.0, 0.78, 0.45) * pow(sun_dot, 96.0) * 1.8;
    // Layered dusk clouds scaled by volumetric quality
    if (rd.y > 0.02) {
        let uv_c = rd.xz / (rd.y + 0.18) * 1.2 + vec2<f32>(u.time * 0.04, 0.0);
        let oct = 2u + u.vol_q * 2u;
        let cl = smoothstep(0.45, 0.85, fbm2(uv_c, oct));
        let cloud_col = mix(vec3<f32>(0.22, 0.10, 0.28), vec3<f32>(0.98, 0.42, 0.35), pow(sun_dot, 2.5));
        sky = mix(sky, cloud_col, cl * 0.55 * smoothstep(0.02, 0.22, rd.y));
    }
    return sky;
}

fn vice_city_map(p: vec3<f32>) -> vec2<f32> {
    // Ground plane: Left side (x < -1.2) is ocean bay, Right side (x >= -1.2) is wet coastal boulevard + skyscrapers
    var d_best = p.y;
    var mat = select(2.0, 1.0, p.x < -1.2); // 1=ocean, 2=wet asphalt boulevard

    // Skyscraper blocks along the right waterfront (x > 1.8)
    if (p.x > 0.6) {
        let cell_z = floor(p.z / 3.8);
        let cell_x = floor((p.x - 1.8) / 3.8);
        if (cell_x >= 0.0) {
            let id = hash21(vec2<f32>(cell_x, cell_z));
            let h = 2.6 + id * 8.5 + sin(cell_z * 0.7) * 1.2;
            let q = vec3<f32>(
                (p.x - 1.8) - (cell_x + 0.5) * 3.8,
                p.y - h * 0.5,
                p.z - (cell_z + 0.5) * 3.8
            );
            let bw = 1.25 + fract(id * 13.7) * 0.38;
            let bd = 1.32;
            let d_bldg = sd_box(q, vec3<f32>(bw, h * 0.5, bd));
            if (d_bldg < d_best) {
                d_best = d_bldg;
                mat = 3.0; // illuminated glass skyscraper
            }
        }
    }

    // Centerpiece chrome-and-neon waterfront sculpture hovering along boulevard
    let sc_z = floor(p.z / 12.0 + 0.5) * 12.0;
    let sp = p - vec3<f32>(0.2, 1.15 + sin(u.time * 1.6 + sc_z) * 0.14, sc_z);
    let d_orb = length(sp) - 0.55;
    if (d_orb < d_best) {
        d_best = d_orb;
        mat = 4.0; // mirror chrome orb
    }

    return vec2<f32>(d_best, mat);
}

fn vice_normal(p: vec3<f32>) -> vec3<f32> {
    let e = 0.004;
    return normalize(vec3<f32>(
        vice_city_map(p + vec3<f32>(e, 0.0, 0.0)).x - vice_city_map(p - vec3<f32>(e, 0.0, 0.0)).x,
        vice_city_map(p + vec3<f32>(0.0, e, 0.0)).x - vice_city_map(p - vec3<f32>(0.0, e, 0.0)).x,
        vice_city_map(p + vec3<f32>(0.0, 0.0, e)).x - vice_city_map(p - vec3<f32>(0.0, 0.0, e)).x
    ));
}

fn vice_shade_hit(pos: vec3<f32>, rd: vec3<f32>, mat: f32, oct: u32) -> vec3<f32> {
    let sun_dir = normalize(vec3<f32>(-0.35, 0.25, -1.0));
    if (mat < 1.5) {
        // Animated ocean water surface
        let w_uv = pos.xz * 0.55 + vec2<f32>(u.time * 0.35, -u.time * 0.22);
        let nx = (fbm2(w_uv + vec2<f32>(0.08, 0.0), oct) - fbm2(w_uv - vec2<f32>(0.08, 0.0), oct)) * 1.4;
        let nz = (fbm2(w_uv + vec2<f32>(0.0, 0.08), oct) - fbm2(w_uv - vec2<f32>(0.0, 0.08), oct)) * 1.4;
        let n = normalize(vec3<f32>(nx, 1.0, nz));
        let fres = pow(1.0 - max(dot(n, -rd), 0.0), 4.0);
        let refl_d = reflect(rd, n);
        let spec = pow(max(dot(refl_d, sun_dir), 0.0), 64.0);
        let deep = vec3<f32>(0.02, 0.07, 0.14);
        let neon_sheen = vec3<f32>(0.98, 0.22, 0.55) * exp(-abs(pos.x + 1.2) * 0.32) * (0.45 + 0.55 * sin(pos.z * 0.8 + u.time * 2.0));
        return mix(deep, vice_sky(refl_d) + neon_sheen, clamp(0.25 + fres * 0.85, 0.0, 1.0)) + vec3<f32>(1.0, 0.72, 0.42) * spec * 1.2;
    }
    if (mat < 2.5) {
        // Rain-slicked Vice coastal asphalt boulevard with lane markings & neon car light streaks
        let puddle = smoothstep(0.42, 0.64, fbm2(pos.xz * 0.65, oct));
        let lane = smoothstep(0.06, 0.02, abs(pos.x - 0.15)) * step(0.35, fract(pos.z * 0.4));
        let curb = smoothstep(0.14, 0.04, abs(pos.x + 1.15));
        var col = vec3<f32>(0.045, 0.045, 0.055) + vec3<f32>(0.95, 0.78, 0.28) * lane * 0.7 + vec3<f32>(0.16, 0.92, 0.84) * curb * 0.55;
        // Moving headlight / taillight reflections
        let car_z = fract(pos.z * 0.09 - u.time * 0.65);
        let tail = exp(-abs(car_z - 0.5) * 28.0) * exp(-abs(pos.x - 0.6) * 2.4);
        col += vec3<f32>(1.0, 0.14, 0.26) * tail * 1.4;
        return col + vec3<f32>(0.08, 0.12, 0.22) * puddle;
    }
    if (mat < 3.5) {
        // Skyscraper facade with glowing interior windows + neon rooftop trim
        let n = vice_normal(pos);
        let wx = fract(pos.z * 1.65 + pos.x * 1.65);
        let wy = fract(pos.y * 1.45);
        let win_mask = step(0.22, wx) * step(wx, 0.78) * step(0.25, wy) * step(wy, 0.78);
        let room_id = hash21(floor(vec2<f32>(pos.z * 1.65 + pos.x * 1.65, pos.y * 1.45)));
        let lit = step(0.46, room_id) * win_mask;
        let warm_room = mix(vec3<f32>(1.0, 0.76, 0.42), vec3<f32>(0.22, 0.88, 0.96), step(0.76, room_id));
        let neon_band = smoothstep(0.08, 0.0, abs(fract(pos.y * 0.28) - 0.5)) * vec3<f32>(1.0, 0.18, 0.62);
        let diff = max(dot(n, sun_dir), 0.0);
        return vec3<f32>(0.06, 0.07, 0.11) * (0.4 + diff) + warm_room * lit * 1.35 + neon_band * 0.85;
    }
    // Mirror chrome sculpture
    let n = vice_normal(pos);
    let refl = reflect(rd, n);
    return vice_sky(refl) * 1.15 + vec3<f32>(0.98, 0.35, 0.62) * pow(1.0 - max(dot(n, -rd), 0.0), 3.0);
}

fn render_vice_city(p: vec2<f32>) -> vec3<f32> {
    let oct = 2u + u.tex_q * 2u;
    let max_steps = 52u + u.mesh_q * 24u;
    let ro = vec3<f32>(-0.35 + sin(u.time * 0.32) * 0.55, 1.85 + sin(u.time * 0.24) * 0.25, u.time * 3.8);
    let look_at = ro + vec3<f32>(0.55, -0.18, 6.0);
    let fwd = normalize(look_at - ro);
    let right = normalize(cross(fwd, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(right, fwd);
    let rd = normalize(fwd * 1.55 + right * p.x + up * p.y);

    var t = 0.0;
    var hit_mat = 0.0;
    for (var i = 0u; i < 128u; i = i + 1u) {
        if (i >= max_steps) { break; }
        let res = vice_city_map(ro + rd * t);
        if (res.x < 0.004) {
            hit_mat = res.y;
            break;
        }
        if (t > 68.0) { break; }
        t += res.x * 0.85;
    }

    var col = vice_sky(rd);
    if (hit_mat > 0.5) {
        let pos = ro + rd * t;
        col = vice_shade_hit(pos, rd, hit_mat, oct);

        // REAL-TIME RAY TRACED REFLECTIONS (controlled by u.rt_level & u.refl_q!)
        if (u.rt_level >= 1u && (hit_mat < 2.5 || hit_mat > 3.5)) {
            var n = select(vec3<f32>(0.0, 1.0, 0.0), vice_normal(pos), hit_mat > 3.5);
            if (hit_mat < 1.5) {
                let w_uv = pos.xz * 0.55 + vec2<f32>(u.time * 0.35, -u.time * 0.22);
                n = normalize(vec3<f32>(
                    (noise2(w_uv + vec2<f32>(0.1, 0.0)) - noise2(w_uv - vec2<f32>(0.1, 0.0))) * 0.65,
                    1.0,
                    (noise2(w_uv + vec2<f32>(0.0, 0.1)) - noise2(w_uv - vec2<f32>(0.0, 0.1))) * 0.65
                ));
            }
            let r_rd = reflect(rd, n);
            let r_ro = pos + n * 0.03;
            let rt_steps = 26u + u.rt_level * 16u + u.refl_q * 10u;
            var rt_t = 0.0;
            var rt_mat = 0.0;
            for (var k = 0u; k < 96u; k = k + 1u) {
                if (k >= rt_steps) { break; }
                let rr = vice_city_map(r_ro + r_rd * rt_t);
                if (rr.x < 0.01) {
                    rt_mat = rr.y;
                    break;
                }
                if (rt_t > 44.0) { break; }
                rt_t += rr.x * 0.9;
            }
            let refl_col = select(vice_sky(r_rd), vice_shade_hit(r_ro + r_rd * rt_t, r_rd, rt_mat, max(2u, oct - 2u)), rt_mat > 0.5);
            let fres = clamp(0.18 + 0.78 * pow(1.0 - max(dot(n, -rd), 0.0), 3.0), 0.0, 0.95);
            col = mix(col, refl_col, fres * select(0.55, 0.88, hit_mat > 3.5 || hit_mat < 1.5));
        }

        // Volumetric coastal atmospheric haze
        let fog = 1.0 - exp(-t * (0.018 + f32(u.vol_q) * 0.004));
        let haze_col = mix(vec3<f32>(0.22, 0.09, 0.24), vec3<f32>(0.85, 0.32, 0.38), 0.35);
        col = mix(col, haze_col, clamp(fog, 0.0, 0.92));
    }
    return col;
}

// =========================================================================
// SCENE 1: ALPINE SUNLIT VALLEY & REFLECTIVE LAKE (DAYLIGHT OPEN-WORLD)
// =========================================================================
fn terrain_h(xz: vec2<f32>, oct: u32) -> f32 {
    let valley = smoothstep(1.2, 7.5, abs(xz.x)) * 4.4;
    let ridges = fbm2(xz * 0.14, oct) * 5.2 + fbm2(xz * 0.48, max(2u, oct - 2u)) * 0.85;
    return valley + ridges - 2.35;
}

fn alpine_sky(rd: vec3<f32>, sun_dir: vec3<f32>) -> vec3<f32> {
    let h = clamp(rd.y, 0.0, 1.0);
    let sd = max(dot(rd, sun_dir), 0.0);
    var col = mix(vec3<f32>(0.68, 0.82, 0.96), vec3<f32>(0.16, 0.44, 0.85), pow(h, 0.6));
    col += vec3<f32>(1.0, 0.86, 0.58) * pow(sd, 12.0) * 0.55;
    col += vec3<f32>(1.0, 0.96, 0.85) * pow(sd, 180.0) * 2.4;
    return col;
}

fn render_alpine_valley(p: vec2<f32>) -> vec3<f32> {
    let oct = 2u + u.tex_q * 2u;
    let max_steps = 60u + u.mesh_q * 22u;
    let sun_dir = normalize(vec3<f32>(0.42, 0.34, 0.84));
    let ro = vec3<f32>(sin(u.time * 0.28) * 1.4, 2.55, u.time * 2.6);
    let rd = normalize(vec3<f32>(p.x, p.y - 0.14, 1.55));

    var t = 0.2;
    var hit_terrain = false;
    var hit_water = false;
    let water_y = 0.0;

    for (var i = 0u; i < 128u; i = i + 1u) {
        if (i >= max_steps) { break; }
        let pos = ro + rd * t;
        let h = terrain_h(pos.xz, oct);
        if (pos.y < h) {
            hit_terrain = true;
            break;
        }
        if (pos.y < water_y) {
            hit_water = true;
            break;
        }
        if (t > 58.0) { break; }
        t += max(0.08, (pos.y - max(h, water_y)) * 0.48);
    }

    var col = alpine_sky(rd, sun_dir);
    if (hit_terrain) {
        let pos = ro + rd * t;
        let e = 0.06;
        let n = normalize(vec3<f32>(
            terrain_h(pos.xz - vec2<f32>(e, 0.0), oct) - terrain_h(pos.xz + vec2<f32>(e, 0.0), oct),
            2.0 * e,
            terrain_h(pos.xz - vec2<f32>(0.0, e), oct) - terrain_h(pos.xz + vec2<f32>(0.0, e), oct)
        ));
        let rock = vec3<f32>(0.36, 0.34, 0.32);
        let grass = vec3<f32>(0.18, 0.38, 0.16);
        let snow = vec3<f32>(0.92, 0.95, 0.98);
        var alb = mix(rock, grass, smoothstep(0.55, 0.85, n.y));
        alb = mix(alb, snow, smoothstep(2.4, 3.6, pos.y + n.y * 0.6));

        // Optional RT / Volumetric soft shadow ray
        var shad = 1.0;
        if (u.rt_level >= 2u || u.vol_q >= 2u) {
            var st = 0.25;
            let s_steps = 12u + u.vol_q * 6u;
            for (var k = 0u; k < 32u; k = k + 1u) {
                if (k >= s_steps) { break; }
                let sp = pos + sun_dir * st;
                let sh = terrain_h(sp.xz, max(2u, oct - 2u));
                if (sp.y < sh) {
                    shad = 0.24;
                    break;
                }
                st += 0.55;
            }
        }
        let diff = max(dot(n, sun_dir), 0.0) * shad;
        col = alb * (vec3<f32>(0.24, 0.34, 0.48) * 0.55 + vec3<f32>(1.05, 0.95, 0.82) * diff);
        let fog = 1.0 - exp(-t * 0.022);
        col = mix(col, alpine_sky(rd, sun_dir), clamp(fog, 0.0, 0.9));
    } else if (hit_water) {
        let wt = (water_y - ro.y) / min(rd.y, -0.001);
        let pos = ro + rd * wt;
        let w_uv = pos.xz * 0.9 + vec2<f32>(u.time * 0.4, u.time * 0.25);
        let n = normalize(vec3<f32>(
            (fbm2(w_uv + vec2<f32>(0.08, 0.0), oct) - fbm2(w_uv - vec2<f32>(0.08, 0.0), oct)) * 1.1,
            1.0,
            (fbm2(w_uv + vec2<f32>(0.0, 0.08), oct) - fbm2(w_uv - vec2<f32>(0.0, 0.08), oct)) * 1.1
        ));
        let refl_d = reflect(rd, n);
        var refl_col = alpine_sky(refl_d, sun_dir);
        if (u.rt_level >= 1u) {
            // Trace reflected mountain peaks across the lake surface
            var rt_t = 0.3;
            for (var k = 0u; k < 36u; k = k + 1u) {
                let rp = pos + refl_d * rt_t;
                if (rp.y < terrain_h(rp.xz, max(2u, oct - 2u))) {
                    refl_col = vec3<f32>(0.22, 0.30, 0.28);
                    break;
                }
                rt_t += 0.85;
            }
        }
        let fres = pow(1.0 - max(dot(n, -rd), 0.0), 4.0);
        let spec = pow(max(dot(refl_d, sun_dir), 0.0), 120.0);
        col = mix(vec3<f32>(0.04, 0.18, 0.26), refl_col, clamp(0.25 + fres * 0.75, 0.0, 1.0)) + vec3<f32>(1.0, 0.95, 0.82) * spec * 1.8;
    }

    // Volumetric sun shafts (god rays) when volumetrics >= High
    if (u.vol_q >= 2u) {
        let shaft = pow(max(dot(rd, sun_dir), 0.0), 5.0) * (0.14 + f32(u.vol_q) * 0.04);
        col += vec3<f32>(1.0, 0.88, 0.62) * shaft;
    }
    return col;
}

// =========================================================================
// SCENE 2: PATH-TRACED MIRROR CATHEDRAL (MULTI-BOUNCE REAL-TIME RAY TRACING)
// =========================================================================
fn rt_gallery_map(p: vec3<f32>) -> vec2<f32> {
    var d = p.y + 1.0; // glossy marble floor
    var mat = 1.0;

    // 4 orbiting chrome/gold/emerald spheres + central giant mirror orb
    let c0 = length(p - vec3<f32>(0.0, 0.15 + sin(u.time * 1.3) * 0.15, 0.0)) - 0.95;
    if (c0 < d) { d = c0; mat = 2.0; } // Chrome

    for (var i = 0; i < 4; i = i + 1) {
        let ang = u.time * 0.75 + f32(i) * 1.57079;
        let orb_p = vec3<f32>(cos(ang) * 2.1, -0.35 + sin(u.time * 1.5 + f32(i)) * 0.25, sin(ang) * 2.1);
        let ds = length(p - orb_p) - 0.48;
        if (ds < d) {
            d = ds;
            mat = 3.0 + f32(i % 2); // 3=Gold, 4=Emerald glass
        }
    }

    // Architectural columns
    let col_p = vec3<f32>(abs(p.x) - 3.6, p.y, fract((p.z + 2.5) / 5.0) * 5.0 - 2.5);
    let dc = length(col_p.xz) - 0.42;
    if (dc < d) { d = dc; mat = 5.0; }

    return vec2<f32>(d, mat);
}

fn rt_gallery_norm(p: vec3<f32>) -> vec3<f32> {
    let e = 0.002;
    return normalize(vec3<f32>(
        rt_gallery_map(p + vec3<f32>(e, 0.0, 0.0)).x - rt_gallery_map(p - vec3<f32>(e, 0.0, 0.0)).x,
        rt_gallery_map(p + vec3<f32>(0.0, e, 0.0)).x - rt_gallery_map(p - vec3<f32>(0.0, e, 0.0)).x,
        rt_gallery_map(p + vec3<f32>(0.0, 0.0, e)).x - rt_gallery_map(p - vec3<f32>(0.0, 0.0, e)).x
    ));
}

fn render_rt_gallery(p: vec2<f32>) -> vec3<f32> {
    let cam_ang = u.time * 0.28;
    let ro_init = vec3<f32>(sin(cam_ang) * 4.8, 1.35 + sin(u.time * 0.4) * 0.3, cos(cam_ang) * 4.8);
    let fwd = normalize(-ro_init + vec3<f32>(0.0, -0.15, 0.0));
    let right = normalize(cross(fwd, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(right, fwd);
    var ro = ro_init;
    var rd = normalize(fwd * 1.65 + right * p.x + up * p.y);

    // Real multi-bounce Ray Tracing depth driven directly by u.rt_level (1 to 4 bounces!)
    let bounces = 1u + u.rt_level;
    let march_steps = 56u + u.mesh_q * 20u;
    var accum = vec3<f32>(0.0);
    var throughput = vec3<f32>(1.0);
    let l1 = normalize(vec3<f32>(2.4, 3.8, 2.2));
    let l2 = normalize(vec3<f32>(-2.8, 2.2, -2.5));

    for (var b = 0u; b < 4u; b = b + 1u) {
        if (b >= bounces) { break; }
        var t = 0.0;
        var mat = 0.0;
        for (var i = 0u; i < 116u; i = i + 1u) {
            if (i >= march_steps) { break; }
            let r = rt_gallery_map(ro + rd * t);
            if (r.x < 0.002) {
                mat = r.y;
                break;
            }
            if (t > 36.0) { break; }
            t += r.x * 0.85;
        }

        if (mat < 0.5) {
            // Studio HDRI area light dome
            let dome = mix(vec3<f32>(0.03, 0.035, 0.05), vec3<f32>(0.16, 0.22, 0.34), clamp(rd.y * 0.5 + 0.5, 0.0, 1.0));
            let strip1 = smoothstep(0.92, 0.99, dot(rd, l1)) * vec3<f32>(1.6, 1.2, 0.8);
            let strip2 = smoothstep(0.90, 0.98, dot(rd, l2)) * vec3<f32>(0.4, 1.2, 1.1);
            accum += throughput * (dome + strip1 + strip2);
            break;
        }

        let pos = ro + rd * t;
        let n = rt_gallery_norm(pos);
        // Real RT soft shadow ray
        var shad = 1.0;
        if (u.rt_level >= 1u) {
            var st = 0.04;
            for (var s = 0u; s < 24u; s = s + 1u) {
                let sd = rt_gallery_map(pos + l1 * st).x;
                if (sd < 0.002) { shad = 0.16; break; }
                shad = min(shad, 8.0 * sd / st);
                st += max(sd, 0.04);
                if (st > 10.0) { break; }
            }
        }

        let diff = max(dot(n, l1), 0.0) * shad + max(dot(n, l2), 0.0) * 0.4;
        let spec = pow(max(dot(reflect(-l1, n), -rd), 0.0), 48.0) * shad;

        var alb = vec3<f32>(0.85);
        var refl_k = 0.35;
        if (mat < 1.5) {
            // Glossy checkered obsidian & warm marble floor
            let chk = (i32(floor(pos.x * 1.2)) + i32(floor(pos.z * 1.2))) & 1;
            let vein = fbm2(pos.xz * 2.5, 2u + u.tex_q * 2u) * 0.14;
            alb = select(vec3<f32>(0.06, 0.06, 0.08) + vein, vec3<f32>(0.82, 0.78, 0.72) - vein, chk == 0);
            refl_k = 0.48;
        } else if (mat < 2.5) {
            alb = vec3<f32>(0.92, 0.94, 0.98);
            refl_k = 0.88;
        } else if (mat < 3.5) {
            alb = vec3<f32>(1.0, 0.72, 0.24);
            refl_k = 0.78;
        } else if (mat < 4.5) {
            alb = vec3<f32>(0.18, 0.92, 0.68);
            refl_k = 0.72;
        } else {
            alb = vec3<f32>(0.14, 0.15, 0.18);
            refl_k = 0.22;
        }

        accum += throughput * (alb * (0.08 + diff * 0.85) * (1.0 - refl_k * 0.55) + vec3<f32>(1.0) * spec * 0.8);
        throughput *= alb * refl_k;
        ro = pos + n * 0.015;
        rd = reflect(rd, n);
    }
    return accum;
}

@fragment
fn fs_full(v: Vout) -> @location(0) vec4<f32> {
    let aspect = u.width / max(u.height, 1.0);
    let p = vec2<f32>((v.uv.x - 0.5) * 2.0 * aspect, (0.5 - v.uv.y) * 2.0);

    var col = vec3<f32>(0.0);
    if (u.scene_mode == 0u) {
        col = render_vice_city(p);
    } else if (u.scene_mode == 1u) {
        col = render_alpine_valley(p);
    } else if (u.scene_mode == 2u) {
        col = render_rt_gallery(p);
    } else {
        // FurMark animated spiral plasma tunnel backdrop (Scenes 3, 4, 5)
        let r = length(p);
        let a = atan2(p.y, p.x);
        let spiral1 = sin(a * 7.0 + r * 10.0 - u.time * 3.6);
        let spiral2 = cos(a * 5.0 - r * 13.0 + u.time * 2.4);
        let tunnel = sin(2.1 / max(r, 0.08) - u.time * 4.2 + spiral1 * 0.85);
        let energy = 0.5 + 0.5 * (spiral1 * 0.45 + spiral2 * 0.35 + tunnel * 0.2);
        let dark_core = vec3<f32>(0.025, 0.025, 0.032);
        let warm_ember = vec3<f32>(0.46, 0.15, 0.03);
        let cool_teal = vec3<f32>(0.05, 0.22, 0.20);
        let accent = select(warm_ember, cool_teal, u.scene_mode == 5u);
        let vig = clamp(1.0 - r * 0.48, 0.12, 1.0);
        col = mix(dark_core, accent, energy * 0.76) * vig + vec3<f32>(0.58, 0.23, 0.05) * exp(-r * 2.2) * 0.46;
        return vec4<f32>(col, 1.0);
    }

    // ACES Filmic Tone Mapping + sRGB Gamma
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    col = clamp((col * (a * col + b)) / (col * (c * col + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(pow(col, vec3<f32>(0.4545)), 1.0);
}
"#;

const FUR_SHELLS_WGSL: &str = r#"
struct Uniforms {
    view_proj: mat4x4<f32>,
    model: mat4x4<f32>,
    time: f32,
    shell_count: f32,
    width: f32,
    height: f32,
    scene_mode: u32,
    tex_q: u32,
    mesh_q: u32,
    rt_level: u32,
    vol_q: u32,
    refl_q: u32,
    ray_recon: u32,
    _pad: u32,
};
@group(0) @binding(0) var<uniform> u: Uniforms;

struct Vin {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};
struct Vout {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_norm: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) shell_t: f32,
};

@vertex
fn vs_fur(v: Vin, @builtin(instance_index) inst: u32) -> Vout {
    let t = f32(inst) / max(u.shell_count - 1.0, 1.0);
    let fur_len = 0.30;
    let sway = vec3<f32>(
        sin(u.time * 2.6 + v.pos.y * 3.5) * 0.06 * t * t,
        -0.07 * t * t,
        cos(u.time * 2.1 + v.pos.x * 3.5) * 0.06 * t * t
    );
    let extruded = v.pos + v.normal * (t * fur_len) + sway;
    let wp = (u.model * vec4<f32>(extruded, 1.0)).xyz;
    let wn = normalize((u.model * vec4<f32>(v.normal, 0.0)).xyz);
    var o: Vout;
    o.clip = u.view_proj * vec4<f32>(wp, 1.0);
    o.world_pos = wp;
    o.world_norm = wn;
    o.uv = v.uv;
    o.shell_t = t;
    return o;
}

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(127.1, 311.7));
    q += dot(q, q + 34.12);
    return fract(q.x * q.y);
}
fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u2 = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash21(i), hash21(i + vec2<f32>(1.0, 0.0)), u2.x),
        mix(hash21(i + vec2<f32>(0.0, 1.0)), hash21(i + vec2<f32>(1.0, 1.0)), u2.x),
        u2.y
    );
}

@fragment
fn fs_fur(v: Vout) -> @location(0) vec4<f32> {
    let density = select(vec2<f32>(200.0, 100.0), vec2<f32>(280.0, 76.0), u.scene_mode == 4u);
    let grid = v.uv * density;
    let cell = floor(grid);
    let local = fract(grid) - vec2<f32>(0.5, 0.5);
    let h = hash21(cell);
    let h2 = hash21(cell + vec2<f32>(19.3, 73.1));
    let strand_height = 0.25 + h * 0.75;
    let radius = (1.0 - v.shell_t / max(strand_height, 0.01)) * 0.55;
    if (v.shell_t > 0.02 && (v.shell_t > strand_height || length(local) > radius)) {
        discard;
    }
    let p1 = noise2(v.uv * vec2<f32>(18.0, 10.0) + vec2<f32>(sin(v.uv.y * 12.0) * 0.5, 0.0));
    let p2 = noise2(v.uv * vec2<f32>(42.0, 24.0));
    let stripes = smoothstep(0.30, 0.72, p1 * 0.75 + p2 * 0.25 + sin(v.uv.x * 38.0 + p1 * 4.0) * 0.22);
    let fur_col = mix(vec3<f32>(0.15, 0.05, 0.02), mix(vec3<f32>(0.99, 0.54, 0.08), vec3<f32>(1.0, 0.86, 0.36), h2), stripes);
    let root_ao = mix(0.20, 1.15, pow(v.shell_t, 0.65));
    let n = normalize(v.world_norm);
    let view_dir = normalize(vec3<f32>(0.0, 0.0, 4.2) - v.world_pos);
    let l1 = normalize(vec3<f32>(cos(u.time * 1.1) * 3.5, 2.6, 3.0) - v.world_pos);
    let l2 = normalize(vec3<f32>(-2.8, -1.8, 2.5) - v.world_pos);
    let diff1 = pow(dot(n, l1) * 0.5 + 0.5, 1.5);
    let diff2 = max(dot(n, l2), 0.0);
    let spec = pow(max(dot(reflect(-l1, n), view_dir), 0.0), 24.0) * v.shell_t;
    let fres = pow(1.0 - max(dot(n, view_dir), 0.0), 2.6) * (0.4 + 0.6 * v.shell_t);
    var col = fur_col * root_ao * (0.18 + diff1 * 1.18 + diff2 * 0.38) + vec3<f32>(1.0, 0.88, 0.64) * spec * 0.78 + vec3<f32>(1.0, 0.48, 0.14) * fres * 0.68;
    col = col / (col + vec3<f32>(1.0));
    return vec4<f32>(pow(col, vec3<f32>(0.4545)), 1.0);
}
"#;

const STORM_WGSL: &str = r#"
struct Uniforms {
    view_proj: mat4x4<f32>,
    model: mat4x4<f32>,
    time: f32,
    shell_count: f32,
    width: f32,
    height: f32,
    scene_mode: u32,
    tex_q: u32,
    mesh_q: u32,
    rt_level: u32,
    vol_q: u32,
    refl_q: u32,
    ray_recon: u32,
    _pad: u32,
};
@group(0) @binding(0) var<uniform> u: Uniforms;

struct Vin {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};
struct Vout {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_norm: vec3<f32>,
    @location(2) hue: f32,
};

fn hash11(n: f32) -> f32 {
    return fract(sin(n * 127.1 + 311.7) * 43758.5453);
}

@vertex
fn vs_storm(v: Vin, @builtin(instance_index) inst: u32) -> Vout {
    let fi = f32(inst);
    let r1 = hash11(fi);
    let r2 = hash11(fi + 17.3);
    let r3 = hash11(fi + 53.7);
    let orbit_r = 0.72 + r1 * 2.2;
    let angle = r2 * 6.28318 + u.time * (0.28 + (1.0 - r1) * 0.75);
    let y_off = (r3 - 0.5) * 2.2 + sin(u.time * 1.4 + r2 * 12.0) * 0.25;
    let center = vec3<f32>(cos(angle) * orbit_r, y_off, sin(angle) * orbit_r);
    let spin = u.time * (1.2 + r3 * 2.0) + r1 * 6.28;
    let cs = cos(spin);
    let sn = sin(spin);
    let sp = v.pos * (0.026 + r2 * 0.044);
    let rp = vec3<f32>(sp.x * cs - sp.z * sn, sp.y, sp.x * sn + sp.z * cs);
    let rn = normalize(vec3<f32>(v.normal.x * cs - v.normal.z * sn, v.normal.y, v.normal.x * sn + v.normal.z * cs));
    let wp = center + rp;
    var o: Vout;
    o.clip = u.view_proj * vec4<f32>(wp, 1.0);
    o.world_pos = wp;
    o.world_norm = rn;
    o.hue = r1;
    return o;
}

@fragment
fn fs_storm(v: Vout) -> @location(0) vec4<f32> {
    let n = normalize(v.world_norm);
    let view_dir = normalize(vec3<f32>(0.0, 0.0, 4.4) - v.world_pos);
    let l1 = normalize(-v.world_pos);
    let l2 = normalize(vec3<f32>(3.0, 4.0, 4.0) - v.world_pos);
    let d1 = max(dot(n, l1), 0.0);
    let d2 = max(dot(n, l2), 0.0);
    let sp = pow(max(dot(reflect(-l2, n), view_dir), 0.0), 48.0);
    let fres = pow(1.0 - max(dot(n, view_dir), 0.0), 2.5);
    let base = mix(vec3<f32>(0.18, 0.85, 0.65), vec3<f32>(0.96, 0.56, 0.16), v.hue);
    var col = base * (0.18 + d1 * 1.1 + d2 * 0.65) + vec3<f32>(1.0) * sp * 0.9 + base * fres * 0.5;
    col = col / (col + vec3<f32>(1.0));
    return vec4<f32>(pow(col, vec3<f32>(0.4545)), 1.0);
}
"#;

// ---------------------------------------------------------------------------
// Background Non-Blocking NVML Sensor Thread
// ---------------------------------------------------------------------------

fn spawn_sensor_poller(
    shared: Arc<RwLock<LiveSensorData>>,
    stop: Arc<AtomicBool>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) {
            let mut cmd = Command::new("nvidia-smi");
            shellutil::hide(&mut cmd);
            cmd.args([
                "--query-gpu=temperature.gpu,utilization.gpu,power.draw,power.limit,clocks.current.graphics,memory.used,memory.total,fan.speed",
                "--format=csv,noheader,nounits",
            ]);
            if let Ok(out) = cmd.output() {
                if out.status.success() {
                    let line = String::from_utf8_lossy(&out.stdout);
                    if let Some(first) = line.lines().next() {
                        let parts: Vec<&str> = first.split(',').map(|s| s.trim()).collect();
                        if parts.len() >= 8 {
                            let temp = parts[0].parse::<f32>().ok();
                            let load = parts[1].parse::<f32>().ok();
                            let pwr = parts[2].parse::<f32>().ok();
                            let plim = parts[3].parse::<f32>().ok();
                            let clk = parts[4].parse::<u32>().ok();
                            let vused = parts[5].parse::<u32>().ok();
                            let vtot = parts[6].parse::<u32>().ok();
                            let fan = parts[7].parse::<u32>().ok();
                            if let Ok(mut g) = shared.write() {
                                g.temp_c = temp;
                                if let Some(t) = temp {
                                    g.peak_temp_c = Some(g.peak_temp_c.map_or(t, |p| p.max(t)));
                                }
                                g.load_pct = load;
                                g.power_w = pwr;
                                g.power_limit_w = plim;
                                if let Some(p) = pwr {
                                    g.peak_power_w = Some(g.peak_power_w.map_or(p, |m| m.max(p)));
                                }
                                g.clock_mhz = clk;
                                if let Some(c) = clk {
                                    g.peak_clock_mhz = Some(g.peak_clock_mhz.map_or(c, |m| m.max(c)));
                                }
                                g.vram_used_mb = vused;
                                g.vram_total_mb = vtot;
                                g.fan_pct = fan;
                            }
                        }
                    }
                }
            }
            for _ in 0..7 {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    })
}

// ---------------------------------------------------------------------------
// wgpu 25 Decoupled Offscreen-Render + Clivne TrueType HUD Renderer
// ---------------------------------------------------------------------------

struct GpuRenderer {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    api_name: String,
    adapter_name: String,

    render_w: u32,
    render_h: u32,
    offscreen_view: wgpu::TextureView,
    offscreen_depth: wgpu::TextureView,
    blit_bg: wgpu::BindGroup,

    uniform_buf: wgpu::Buffer,
    uniform_bg: wgpu::BindGroup,

    bg_pipeline: wgpu::RenderPipeline,
    fur_pipeline: wgpu::RenderPipeline,
    storm_pipeline: wgpu::RenderPipeline,
    blit_pipeline: wgpu::RenderPipeline,
    hud_pipeline: wgpu::RenderPipeline,
    hud_bg: wgpu::BindGroup,
    atlas: FontAtlas,

    donut_vb: wgpu::Buffer,
    donut_ib: wgpu::Buffer,
    donut_idx_count: u32,
    knot_vb: wgpu::Buffer,
    knot_ib: wgpu::Buffer,
    knot_idx_count: u32,
    crystal_vb: wgpu::Buffer,
    crystal_ib: wgpu::Buffer,
    crystal_idx_count: u32,

    hud_vb: wgpu::Buffer,
    hud_vb_cap: usize,

    submitted_frames: u64,
    completed_frames: Arc<AtomicU64>,
    completed_dts_ms: Arc<Mutex<Vec<f64>>>,
    last_completed_at: Arc<Mutex<Instant>>,
}

impl GpuRenderer {
    fn new(window: Arc<Window>, cfg: &NativeGpuBenchConfig) -> Self {
        let scale = upscaler_scale(&cfg.upscaler_preset);
        let render_w = ((cfg.width as f32 * scale).round() as u32).max(320);
        let render_h = ((cfg.height as f32 * scale).round() as u32).max(180);

        let backends = match cfg.api.to_lowercase().as_str() {
            "vulkan" | "vk" => wgpu::Backends::VULKAN,
            "dx12" | "d3d12" => wgpu::Backends::DX12,
            _ => wgpu::Backends::DX12 | wgpu::Backends::VULKAN,
        };
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends,
            ..Default::default()
        });
        let surface = instance
            .create_surface(window.clone())
            .expect("create wgpu surface");

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .or_else(|_| {
            let inst2 = wgpu::Instance::default();
            let surf2 = inst2.create_surface(window.clone()).expect("fallback surface");
            pollster::block_on(inst2.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surf2),
                force_fallback_adapter: false,
            }))
        })
        .expect("No DX12 or Vulkan GPU adapter found");

        let info = adapter.get_info();
        let api_name = format!("{:?}", info.backend).to_uppercase();
        let adapter_name = info.name.clone();

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("Kyrus AAA 3D Device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .expect("request wgpu device");

        let caps = surface.get_capabilities(&adapter);
        let surface_format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Immediate) {
            wgpu::PresentMode::Immediate
        } else if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::AutoNoVsync
        };

        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let offscreen_format = wgpu::TextureFormat::Bgra8Unorm;
        let offscreen_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("bench-offscreen-color"),
            size: wgpu::Extent3d { width: render_w, height: render_h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: offscreen_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let offscreen_view = offscreen_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let depth_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("bench-offscreen-depth"),
            size: wgpu::Extent3d { width: render_w, height: render_h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let offscreen_depth = depth_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        use wgpu::util::DeviceExt;
        let blit_u = BlitUniforms {
            inv_res: [1.0 / render_w as f32, 1.0 / render_h as f32],
            ray_recon: if cfg.ray_reconstruction { 1.0 } else { 0.0 },
            sharpen: if scale < 0.99 { 0.85 } else { 0.0 },
        };
        let blit_u_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("blit-u"),
            contents: bytemuck::bytes_of(&blit_u),
            usage: wgpu::BufferUsages::UNIFORM,
        });

        let blit_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("blit-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let blit_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("blit-bg"),
            layout: &blit_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&offscreen_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: blit_u_buf.as_entire_binding() },
            ],
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene-uniforms"),
            size: std::mem::size_of::<SceneUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("u-bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let uniform_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("u-bg"),
            layout: &bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform_buf.as_entire_binding() }],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene-pl"),
            bind_group_layouts: &[&bgl],
            push_constant_ranges: &[],
        });

        let mesh_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<MeshVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
        };

        let bg_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("aaa-scenes"),
            source: wgpu::ShaderSource::Wgsl(AAA_SCENES_WGSL.into()),
        });
        let bg_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("bg-pipeline"),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &bg_mod, entry_point: Some("vs_full"), buffers: &[], compilation_options: Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &bg_mod,
                entry_point: Some("fs_full"),
                targets: &[Some(wgpu::ColorTargetState { format: offscreen_format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Always,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let fur_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fur-shells"),
            source: wgpu::ShaderSource::Wgsl(FUR_SHELLS_WGSL.into()),
        });
        let fur_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("fur-pipeline"),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &fur_mod, entry_point: Some("vs_fur"), buffers: &[mesh_layout.clone()], compilation_options: Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &fur_mod,
                entry_point: Some("fs_fur"),
                targets: &[Some(wgpu::ColorTargetState { format: offscreen_format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let storm_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("storm"),
            source: wgpu::ShaderSource::Wgsl(STORM_WGSL.into()),
        });
        let storm_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("storm-pipeline"),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &storm_mod, entry_point: Some("vs_storm"), buffers: &[mesh_layout], compilation_options: Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &storm_mod,
                entry_point: Some("fs_storm"),
                targets: &[Some(wgpu::ColorTargetState { format: offscreen_format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let blit_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("blit-recon"),
            source: wgpu::ShaderSource::Wgsl(BLIT_AND_RECON_WGSL.into()),
        });
        let blit_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("blit-pl"),
            bind_group_layouts: &[&blit_bgl],
            push_constant_ranges: &[],
        });
        let blit_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("blit-pipeline"),
            layout: Some(&blit_pl),
            vertex: wgpu::VertexState { module: &blit_mod, entry_point: Some("vs_blit"), buffers: &[], compilation_options: Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &blit_mod,
                entry_point: Some("fs_blit"),
                targets: &[Some(wgpu::ColorTargetState { format: surface_format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // Build TrueType Font Atlas Texture (R8Unorm) for Clivne-Grade OSD
        let atlas = FontAtlas::build();
        let atlas_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hud-font-atlas"),
            size: wgpu::Extent3d { width: atlas.width, height: atlas.height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &atlas_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &atlas.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(atlas.width),
                rows_per_image: Some(atlas.height),
            },
            wgpu::Extent3d { width: atlas.width, height: atlas.height, depth_or_array_layers: 1 },
        );
        let atlas_view = atlas_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let hud_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hud-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let hud_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hud-bg"),
            layout: &hud_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&atlas_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });

        let hud_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hud"),
            source: wgpu::ShaderSource::Wgsl(HUD_WGSL.into()),
        });
        let hud_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("hud-pl"),
            bind_group_layouts: &[&hud_bgl],
            push_constant_ranges: &[],
        });
        let hud_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("hud-pipeline"),
            layout: Some(&hud_pl),
            vertex: wgpu::VertexState {
                module: &hud_mod,
                entry_point: Some("vs_hud"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<HudVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32x4],
                }],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &hud_mod,
                entry_point: Some("fs_hud"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let (dv, di) = build_torus(1.08, 0.44, 128, 64);
        let donut_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("donut-vb"), contents: bytemuck::cast_slice(&dv), usage: wgpu::BufferUsages::VERTEX,
        });
        let donut_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("donut-ib"), contents: bytemuck::cast_slice(&di), usage: wgpu::BufferUsages::INDEX,
        });
        let (kv, ki) = build_trefoil_knot(0.32, 220, 48);
        let knot_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("knot-vb"), contents: bytemuck::cast_slice(&kv), usage: wgpu::BufferUsages::VERTEX,
        });
        let knot_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("knot-ib"), contents: bytemuck::cast_slice(&ki), usage: wgpu::BufferUsages::INDEX,
        });
        let (cv, ci) = build_octahedron();
        let crystal_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("crystal-vb"), contents: bytemuck::cast_slice(&cv), usage: wgpu::BufferUsages::VERTEX,
        });
        let crystal_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("crystal-ib"), contents: bytemuck::cast_slice(&ci), usage: wgpu::BufferUsages::INDEX,
        });

        let hud_vb_cap = 120_000;
        let hud_vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hud-vb"),
            size: (hud_vb_cap * std::mem::size_of::<HudVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            window, surface, device, queue, config, api_name, adapter_name,
            render_w, render_h, offscreen_view, offscreen_depth, blit_bg,
            uniform_buf, uniform_bg,
            bg_pipeline, fur_pipeline, storm_pipeline, blit_pipeline, hud_pipeline, hud_bg, atlas,
            donut_vb, donut_ib, donut_idx_count: di.len() as u32,
            knot_vb, knot_ib, knot_idx_count: ki.len() as u32,
            crystal_vb, crystal_ib, crystal_idx_count: ci.len() as u32,
            hud_vb, hud_vb_cap,
            submitted_frames: 0,
            completed_frames: Arc::new(AtomicU64::new(0)),
            completed_dts_ms: Arc::new(Mutex::new(Vec::with_capacity(16_384))),
            last_completed_at: Arc::new(Mutex::new(Instant::now())),
        }
    }

    fn resize(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 { return; }
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
    }

    fn submit_benchmark_frame(&mut self, t: f32, scene_idx: usize, cfg: &NativeGpuBenchConfig) {
        while self.submitted_frames.saturating_sub(self.completed_frames.load(Ordering::Acquire)) >= 2 {
            let _ = self.device.poll(wgpu::MaintainBase::Poll);
            std::thread::yield_now();
        }

        let shells = cfg.fur_shells.unwrap_or(match cfg.mesh_quality {
            0 => 24,
            1 => 40,
            2 => 56,
            _ => 80,
        }).clamp(16, 80);
        let crystals: u32 = match cfg.mesh_quality {
            0 => 16_000,
            1 => 32_000,
            2 => 48_000,
            _ => 72_000,
        };

        let aspect = self.render_w as f32 / self.render_h.max(1) as f32;
        let proj = mat4_perspective(48.0f32.to_radians(), aspect, 0.1, 100.0);
        let cam_z = if scene_idx == 5 { -4.4 } else { -3.95 };
        let view_proj = mat4_mul(proj, mat4_translate(0.0, 0.0, cam_z));
        let model = mat4_mul(mat4_rot_y(t * 0.72), mat4_rot_x(t * 0.48 + 0.35));

        let uniforms = SceneUniforms {
            view_proj,
            model,
            time: t,
            shell_count: shells as f32,
            width: self.render_w as f32,
            height: self.render_h as f32,
            scene_mode: scene_idx as u32,
            tex_q: cfg.texture_quality.min(3),
            mesh_q: cfg.mesh_quality.min(3),
            rt_level: cfg.ray_tracing.min(3),
            vol_q: cfg.volumetrics.min(3),
            refl_q: cfg.reflections.min(2),
            ray_recon: if cfg.ray_reconstruction { 1 } else { 0 },
            _pad: 0,
        };
        self.queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniforms));

        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("bench-enc") });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("offscreen-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.offscreen_view,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.02, g: 0.02, b: 0.025, a: 1.0 }), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.offscreen_depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            pass.set_pipeline(&self.bg_pipeline);
            pass.set_bind_group(0, &self.uniform_bg, &[]);
            pass.draw(0..3, 0..1);

            match scene_idx {
                3 => {
                    pass.set_pipeline(&self.fur_pipeline);
                    pass.set_bind_group(0, &self.uniform_bg, &[]);
                    pass.set_vertex_buffer(0, self.donut_vb.slice(..));
                    pass.set_index_buffer(self.donut_ib.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..self.donut_idx_count, 0, 0..shells);
                }
                4 => {
                    pass.set_pipeline(&self.fur_pipeline);
                    pass.set_bind_group(0, &self.uniform_bg, &[]);
                    pass.set_vertex_buffer(0, self.knot_vb.slice(..));
                    pass.set_index_buffer(self.knot_ib.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..self.knot_idx_count, 0, 0..shells);
                }
                5 => {
                    pass.set_pipeline(&self.storm_pipeline);
                    pass.set_bind_group(0, &self.uniform_bg, &[]);
                    pass.set_vertex_buffer(0, self.crystal_vb.slice(..));
                    pass.set_index_buffer(self.crystal_ib.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..self.crystal_idx_count, 0, 0..crystals);
                }
                _ => {}
            }
        }

        self.queue.submit(std::iter::once(enc.finish()));
        self.submitted_frames += 1;

        let done_counter = Arc::clone(&self.completed_frames);
        let dts = Arc::clone(&self.completed_dts_ms);
        let last_at = Arc::clone(&self.last_completed_at);
        let submitted_at = Instant::now();
        self.queue.on_submitted_work_done(move || {
            let now = Instant::now();
            let prev_count = done_counter.fetch_add(1, Ordering::Release);
            if let Ok(mut guard) = last_at.lock() {
                let delta_ms = (now - *guard).as_secs_f64() * 1000.0;
                let latency_ms = (now - submitted_at).as_secs_f64() * 1000.0;
                *guard = now;
                if prev_count >= 16 && delta_ms >= 0.4 && delta_ms <= (latency_ms * 2.5).max(40.0) {
                    if let Ok(mut list) = dts.lock() {
                        if list.len() < 40_000 {
                            list.push(delta_ms);
                        }
                    }
                }
            }
        });
        let _ = self.device.poll(wgpu::MaintainBase::Poll);
    }

    fn present_live_preview(&mut self, hud_verts: &[HudVertex]) {
        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            Err(_) => return,
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());

        let count = hud_verts.len().min(self.hud_vb_cap);
        if count > 0 {
            self.queue.write_buffer(&self.hud_vb, 0, bytemuck::cast_slice(&hud_verts[..count]));
        }

        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("present-enc") });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("present-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.blit_pipeline);
            pass.set_bind_group(0, &self.blit_bg, &[]);
            pass.draw(0..3, 0..1);

            if count > 0 {
                pass.set_pipeline(&self.hud_pipeline);
                pass.set_bind_group(0, &self.hud_bg, &[]);
                pass.set_vertex_buffer(0, self.hud_vb.slice(..));
                pass.draw(0..count as u32, 0..1);
            }
        }
        self.queue.submit(std::iter::once(enc.finish()));
        frame.present();
    }
}

struct BenchApp {
    cfg: NativeGpuBenchConfig,
    scene_idx: usize,
    show_hud: bool,
    fullscreen: bool,
    renderer: Option<GpuRenderer>,
    sensors: Arc<RwLock<LiveSensorData>>,
    stop_sensors: Arc<AtomicBool>,

    started: Instant,
    last_emit: Instant,
    last_graph: Instant,
    last_present: Instant,
    last_fps_win: Instant,
    last_win_completed: u64,
    smooth_fps: f64,
    fps_graph: VecDeque<f32>,
    temp_graph: VecDeque<f32>,
    thermal_tripped: bool,
    emitted_final: bool,
}

impl BenchApp {
    fn build_tick(&self, event_type: &str) -> NativeGpuBenchTick {
        let r = self.renderer.as_ref();
        let elapsed_sec = self.started.elapsed().as_secs_f64().max(0.001);
        let frames = r.map(|x| x.completed_frames.load(Ordering::Acquire)).unwrap_or(0);
        let avg_fps = frames as f64 / elapsed_sec;

        let dts: Vec<f64> = r
            .and_then(|x| x.completed_dts_ms.lock().ok().map(|g| g.clone()))
            .unwrap_or_default();

        let (min_fps, max_fps, one_low, p1_low, avg_ft) = if !dts.is_empty() {
            let mut sorted = dts;
            sorted.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
            let worst_ms = sorted[0].max(0.05);
            let best_ms = sorted[sorted.len() - 1].max(0.05);
            let i1 = ((sorted.len() as f64 * 0.01).floor() as usize).min(sorted.len() - 1);
            let i01 = ((sorted.len() as f64 * 0.001).floor() as usize).min(sorted.len() - 1);
            let mean = sorted.iter().sum::<f64>() / sorted.len() as f64;
            (1000.0 / worst_ms, 1000.0 / best_ms, 1000.0 / sorted[i1].max(0.05), 1000.0 / sorted[i01].max(0.05), mean)
        } else {
            (avg_fps, avg_fps, avg_fps, avg_fps, if avg_fps > 0.0 { 1000.0 / avg_fps } else { 0.0 })
        };

        let rw = r.map(|x| x.render_w).unwrap_or(self.cfg.width);
        let rh = r.map(|x| x.render_h).unwrap_or(self.cfg.height);
        // 3DMark Time Spy / FurMark style workload-weighted score (scales fairly by pixel count & RT depth)
        let pixel_weight = ((rw as f64 * rh as f64) / (1920.0 * 1080.0)).max(0.35);
        let rt_weight = 1.0 + (self.cfg.ray_tracing as f64 * 0.25);
        let score = (avg_fps * pixel_weight * rt_weight * 60.0).round() as u32;

        let s = self.sensors.read().map(|g| g.clone()).unwrap_or_default();
        NativeGpuBenchTick {
            event_type: event_type.into(),
            scene: scene_from_index(self.scene_idx).into(),
            api: r.map(|x| x.api_name.clone()).unwrap_or_else(|| "DX12".into()),
            adapter_name: r.map(|x| x.adapter_name.clone()).unwrap_or_else(|| "GPU".into()),
            present_mode: "UNLOCKED OFFSCREEN (VSYNC BYPASSED)".into(),
            width: self.cfg.width,
            height: self.cfg.height,
            render_width: rw,
            render_height: rh,
            fullscreen: self.fullscreen,
            fps: (self.smooth_fps * 10.0).round() / 10.0,
            avg_fps: (avg_fps * 10.0).round() / 10.0,
            min_fps: (min_fps * 10.0).round() / 10.0,
            max_fps: (max_fps * 10.0).round() / 10.0,
            one_percent_low: (one_low * 10.0).round() / 10.0,
            point_one_percent_low: (p1_low * 10.0).round() / 10.0,
            frame_time_ms: (avg_ft * 100.0).round() / 100.0,
            frames,
            elapsed_sec: (elapsed_sec * 10.0).round() / 10.0,
            duration_sec: self.cfg.duration_sec,
            score,
            gpu_temp_c: s.temp_c,
            peak_temp_c: s.peak_temp_c,
            gpu_load_pct: s.load_pct,
            power_w: s.power_w,
            power_limit_w: s.power_limit_w,
            peak_power_w: s.peak_power_w,
            clock_mhz: s.clock_mhz,
            peak_clock_mhz: s.peak_clock_mhz,
            vram_used_mb: s.vram_used_mb,
            vram_total_mb: s.vram_total_mb,
            fan_pct: s.fan_pct,
            thermal_cutoff_tripped: self.thermal_tripped,
        }
    }

    fn emit_final_once(&mut self) {
        if self.emitted_final { return; }
        self.emitted_final = true;
        if let Some(r) = &self.renderer {
            let _ = r.device.poll(wgpu::MaintainBase::Wait);
        }
        self.stop_sensors.store(true, Ordering::Relaxed);
        let tick = self.build_tick("final");
        if let Ok(json) = serde_json::to_string(&tick) {
            println!("{}", json);
        }
    }

    fn pump_benchmark_step(&mut self, event_loop: &ActiveEventLoop) {
        if self.emitted_final { return; }

        let cur_sensor = self.sensors.read().map(|g| g.clone()).unwrap_or_default();
        if let Some(t) = cur_sensor.temp_c {
            if t >= self.cfg.thermal_cutoff_c as f32 {
                self.thermal_tripped = true;
                self.emit_final_once();
                event_loop.exit();
                return;
            }
        }
        if let Some(dur) = self.cfg.duration_sec {
            if self.started.elapsed().as_secs_f64() >= dur as f64 {
                self.emit_final_once();
                event_loop.exit();
                return;
            }
        }

        let t = self.started.elapsed().as_secs_f32();
        let scene_idx = self.scene_idx;
        let cfg_clone = self.cfg.clone();

        if let Some(r) = &mut self.renderer {
            let burst_start = Instant::now();
            while burst_start.elapsed() < Duration::from_millis(20) {
                r.submit_benchmark_frame(t + burst_start.elapsed().as_secs_f32(), scene_idx, &cfg_clone);
            }
        }

        let now = Instant::now();
        let completed_now = self.renderer.as_ref().map(|r| r.completed_frames.load(Ordering::Acquire)).unwrap_or(0);

        // Fast 120ms real-time FPS counter window so numbers visibly respond immediately!
        let win_s = self.last_fps_win.elapsed().as_secs_f64();
        if win_s >= 0.12 {
            let delta = completed_now.saturating_sub(self.last_win_completed);
            self.smooth_fps = delta as f64 / win_s;
            self.last_win_completed = completed_now;
            self.last_fps_win = now;
        }

        if self.last_graph.elapsed() >= Duration::from_millis(200) {
            self.last_graph = now;
            self.fps_graph.push_back(self.smooth_fps as f32);
            if self.fps_graph.len() > 140 { self.fps_graph.pop_front(); }
            if let Some(tc) = cur_sensor.temp_c {
                self.temp_graph.push_back(tc);
                if self.temp_graph.len() > 140 { self.temp_graph.pop_front(); }
            }
        }

        if self.last_emit.elapsed() >= Duration::from_millis(400) {
            self.last_emit = now;
            let tick = self.build_tick("tick");
            if let Ok(json) = serde_json::to_string(&tick) {
                println!("{}", json);
            }
        }

        if self.last_present.elapsed() >= Duration::from_millis(16) {
            self.last_present = now;
            let tk = self.build_tick("tick");
            let fps_slice = self.fps_graph.make_contiguous();
            let temp_slice = self.temp_graph.make_contiguous();
            if let Some(r) = &mut self.renderer {
                let hud_verts = if self.show_hud {
                    build_clivne_osd(
                        r.config.width,
                        r.config.height,
                        &r.atlas,
                        &tk,
                        &self.cfg,
                        fps_slice,
                        temp_slice,
                    )
                } else {
                    Vec::new()
                };
                r.present_live_preview(&hud_verts);
            }
        }
    }
}

impl ApplicationHandler for BenchApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.renderer.is_some() { return; }
        let mut attrs = Window::default_attributes()
            .with_title(format!("Kyrus 3D Benchmark · {} ({}x{})", scene_display_name(scene_from_index(self.scene_idx)), self.cfg.width, self.cfg.height))
            .with_inner_size(LogicalSize::new(self.cfg.width.min(1600), self.cfg.height.min(900)));
        if self.fullscreen {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));
        let renderer = GpuRenderer::new(window.clone(), &self.cfg);
        self.renderer = Some(renderer);
        let now = Instant::now();
        self.started = now;
        self.last_emit = now;
        self.last_graph = now;
        self.last_present = now;
        self.last_fps_win = now;
        window.request_redraw();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                self.emit_final_once();
                event_loop.exit();
            }
            WindowEvent::Resized(new_size) => {
                if let Some(r) = &mut self.renderer {
                    r.resize(new_size.width, new_size.height);
                }
            }
            WindowEvent::KeyboardInput { event: key, .. } => {
                if key.state == ElementState::Pressed {
                    match key.physical_key {
                        PhysicalKey::Code(KeyCode::Escape) => {
                            self.emit_final_once();
                            event_loop.exit();
                        }
                        PhysicalKey::Code(KeyCode::KeyH) | PhysicalKey::Code(KeyCode::Space) => {
                            self.show_hud = !self.show_hud;
                        }
                        PhysicalKey::Code(KeyCode::F11) => {
                            self.fullscreen = !self.fullscreen;
                            if let Some(r) = &self.renderer {
                                r.window.set_fullscreen(if self.fullscreen { Some(Fullscreen::Borderless(None)) } else { None });
                            }
                        }
                        PhysicalKey::Code(KeyCode::Digit1) => self.scene_idx = 0,
                        PhysicalKey::Code(KeyCode::Digit2) => self.scene_idx = 1,
                        PhysicalKey::Code(KeyCode::Digit3) => self.scene_idx = 2,
                        PhysicalKey::Code(KeyCode::Digit4) => self.scene_idx = 3,
                        PhysicalKey::Code(KeyCode::Digit5) => self.scene_idx = 4,
                        PhysicalKey::Code(KeyCode::Digit6) => self.scene_idx = 5,
                        _ => {}
                    }
                }
            }
            WindowEvent::RedrawRequested => self.pump_benchmark_step(event_loop),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.pump_benchmark_step(event_loop);
    }
}

/// Clivne-Grade Smoked Obsidian Rounded-Glass Telemetry OSD Overlay.
fn build_clivne_osd(
    w: u32,
    h: u32,
    atlas: &FontAtlas,
    tk: &NativeGpuBenchTick,
    cfg: &NativeGpuBenchConfig,
    fps_hist: &[f32],
    temp_hist: &[f32],
) -> Vec<HudVertex> {
    let mut hud = HudBuilder::new(w, h, atlas);
    let glass = [0.055, 0.055, 0.068, 0.84];
    let inset = [0.10, 0.10, 0.125, 0.90];
    let ink = [0.96, 0.96, 0.97, 1.0];
    let ink2 = [0.72, 0.73, 0.78, 1.0];
    let emerald = [0.20, 0.84, 0.60, 1.0];
    let emerald_soft = [0.10, 0.28, 0.22, 0.90];
    let amber = [0.95, 0.66, 0.20, 1.0];
    let red = [0.97, 0.44, 0.44, 1.0];
    let blue_soft = [0.12, 0.20, 0.34, 0.92];
    let blue = [0.46, 0.70, 1.0, 1.0];

    let s = (w as f32 / 1440.0).clamp(0.85, 1.45);
    let m = 20.0 * s;

    // 1. Top-Left Clivne Telemetry Card (Rounded 16px Smoked Obsidian)
    let tl_w = 530.0 * s;
    let tl_h = 182.0 * s;
    hud.rounded_rect(m, m, tl_w, tl_h, 16.0 * s, glass);

    hud.text(m + 18.0 * s, m + 14.0 * s, 18, s, scene_display_name(&tk.scene), ink);

    // Status pills row
    let mut px = m + 18.0 * s;
    let py = m + 40.0 * s;
    px += hud.pill(px, py, &tk.api, blue_soft, blue, s) + 7.0 * s;
    px += hud.pill(px, py, &format!("RT {}", rt_word(cfg.ray_tracing)), emerald_soft, emerald, s) + 7.0 * s;
    px += hud.pill(px, py, upscaler_label(&cfg.upscaler_preset), inset, ink, s) + 7.0 * s;
    if cfg.ray_reconstruction {
        hud.pill(px, py, "RR ON", emerald_soft, emerald, s);
    }

    // Giant smooth real-time FPS figure
    let fps_str = format!("{:.1}", tk.fps);
    hud.text(m + 18.0 * s, m + 74.0 * s, 38, s, &fps_str, emerald);
    hud.text(m + 132.0 * s, m + 94.0 * s, 14, s, "FPS", ink2);

    // Precision stats column right of big FPS
    let st_x = m + 184.0 * s;
    hud.text(
        st_x,
        m + 76.0 * s,
        14,
        s,
        &format!("Avg {:.1}  ·  Min {:.1}  ·  1% Low {:.1}", tk.avg_fps, tk.min_fps, tk.one_percent_low),
        ink,
    );
    hud.text(
        st_x,
        m + 96.0 * s,
        14,
        s,
        &format!("Frame {:.2} ms  ·  {} frames  ·  Score {}", tk.frame_time_ms, tk.frames, tk.score),
        ink2,
    );
    hud.text(
        st_x,
        m + 115.0 * s,
        14,
        s,
        &format!("Tex {} · Mesh {} · Vol {} · {}×{}", quality_word(cfg.texture_quality), quality_word(cfg.mesh_quality), quality_word(cfg.volumetrics), tk.render_width, tk.render_height),
        ink2,
    );

    // Smooth rounded progress pill track
    let bx = m + 18.0 * s;
    let by = m + 144.0 * s;
    let bw = tl_w - 36.0 * s;
    hud.rounded_rect(bx, by, bw, 7.0 * s, 3.5 * s, inset);
    if let Some(dur) = tk.duration_sec {
        let pct = (tk.elapsed_sec / (dur.max(1) as f64)).clamp(0.02, 1.0) as f32;
        hud.rounded_rect(bx, by, bw * pct, 7.0 * s, 3.5 * s, emerald);
        hud.text(bx, by + 11.0 * s, 14, s, &format!("Benchmark {:.1}s / {}s  ·  {}", tk.elapsed_sec, dur, tk.adapter_name), ink2);
    } else {
        hud.rounded_rect(bx, by, bw, 7.0 * s, 3.5 * s, amber);
        hud.text(bx, by + 11.0 * s, 14, s, &format!("Continuous Burn-In {:.1}s  ·  {}", tk.elapsed_sec, tk.adapter_name), amber);
    }

    // 2. Top-Right Clivne Live GPU Sensors Card
    let tr_w = 328.0 * s;
    let tr_h = 182.0 * s;
    let tr_x = (w as f32 - tr_w - m).max(m + tl_w + 14.0);
    hud.rounded_rect(tr_x, m, tr_w, tr_h, 16.0 * s, glass);

    let temp_col = match tk.gpu_temp_c {
        Some(t) if t >= (cfg.thermal_cutoff_c.saturating_sub(4)) as f32 => red,
        Some(t) if t >= 74.0 => amber,
        _ => emerald,
    };
    hud.text(tr_x + 18.0 * s, m + 14.0 * s, 18, s, "GPU Sensors", ink);
    hud.pill(
        tr_x + tr_w - 110.0 * s,
        m + 14.0 * s,
        &format!("Limit {}°C", cfg.thermal_cutoff_c),
        inset,
        ink2,
        s,
    );

    let temp_big = tk.gpu_temp_c.map(|t| format!("{:.0}°C", t)).unwrap_or_else(|| "-".into());
    hud.text(tr_x + 18.0 * s, m + 46.0 * s, 38, s, &temp_big, temp_col);
    hud.text(
        tr_x + 128.0 * s,
        m + 52.0 * s,
        14,
        s,
        &format!("Peak {}°C  ·  Load {}%", tk.peak_temp_c.map(|t| format!("{:.0}", t)).unwrap_or_else(|| "-".into()), tk.gpu_load_pct.map(|l| format!("{:.0}", l)).unwrap_or_else(|| "-".into())),
        ink,
    );
    hud.text(
        tr_x + 128.0 * s,
        m + 72.0 * s,
        14,
        s,
        &format!("Power {} / {} W", tk.power_w.map(|p| format!("{:.1}", p)).unwrap_or_else(|| "-".into()), tk.power_limit_w.map(|p| format!("{:.0}", p)).unwrap_or_else(|| "-".into())),
        ink2,
    );

    // Inset sensor pills at bottom of right card
    hud.rounded_rect(tr_x + 16.0 * s, m + 108.0 * s, tr_w - 32.0 * s, 56.0 * s, 12.0 * s, inset);
    hud.text(
        tr_x + 28.0 * s,
        m + 118.0 * s,
        14,
        s,
        &format!("Core {} MHz  ·  Fan {}%", tk.clock_mhz.map(|c| c.to_string()).unwrap_or_else(|| "-".into()), tk.fan_pct.map(|f| f.to_string()).unwrap_or_else(|| "-".into())),
        ink,
    );
    hud.text(
        tr_x + 28.0 * s,
        m + 139.0 * s,
        14,
        s,
        &format!("VRAM {} / {} MiB", tk.vram_used_mb.map(|v| v.to_string()).unwrap_or_else(|| "-".into()), tk.vram_total_mb.map(|v| v.to_string()).unwrap_or_else(|| "-".into())),
        ink2,
    );

    // 3. Bottom-Left Shaded Dual-Trace FPS & Thermal Graph Card
    let gw = 440.0 * s;
    let gh = 118.0 * s;
    let gy = h as f32 - gh - m;
    hud.rounded_rect(m, gy, gw, gh, 16.0 * s, glass);
    hud.text(m + 16.0 * s, gy + 11.0 * s, 14, s, "Live Telemetry  ·  Green: FPS   Amber: Temp (°C)", ink2);
    let px0 = m + 16.0 * s;
    let py0 = gy + 34.0 * s;
    let pw = gw - 32.0 * s;
    let ph = gh - 46.0 * s;
    hud.rounded_rect(px0, py0, pw, ph, 10.0 * s, inset);
    let fps_max = fps_hist.iter().copied().fold(120.0f32, f32::max).max(60.0);
    hud.area_graph(px0 + 4.0, py0 + 4.0, pw - 8.0, ph - 8.0, fps_hist, 0.0, fps_max * 1.12, emerald, 0.22);
    hud.area_graph(px0 + 4.0, py0 + 4.0, pw - 8.0, ph - 8.0, temp_hist, 25.0, 100.0, amber, 0.14);

    // 4. Bottom-Right Hotkey Capsule Pill
    let hk_text = "F11 Fullscreen  ·  1–6 Scene  ·  H Hide HUD  ·  Esc Stop";
    let hk_w = atlas.measure(hk_text, 14, s) + 32.0 * s;
    let hk_h = 36.0 * s;
    let hk_x = (w as f32 - hk_w - m).max(m + gw + 14.0);
    let hk_y = h as f32 - hk_h - m;
    hud.rounded_rect(hk_x, hk_y, hk_w, hk_h, hk_h * 0.5, glass);
    hud.text(hk_x + 16.0 * s, hk_y + 10.0 * s, 14, s, hk_text, ink);

    hud.verts
}

pub fn run_gpu_bench_cli() {
    let args: Vec<String> = std::env::args().collect();
    let cfg: NativeGpuBenchConfig = args
        .windows(2)
        .find(|w| w[0] == "--gpu-bench")
        .and_then(|w| serde_json::from_str(&w[1]).ok())
        .unwrap_or(NativeGpuBenchConfig {
            scene: "vice-neon-city".into(),
            width: 1920,
            height: 1080,
            fullscreen: false,
            duration_sec: Some(60),
            api: "auto".into(),
            thermal_cutoff_c: 86,
            texture_quality: 2,
            mesh_quality: 2,
            ray_tracing: 1,
            ray_reconstruction: true,
            volumetrics: 2,
            reflections: 2,
            upscaler_preset: "native".into(),
            fur_shells: None,
        });

    let sensors = Arc::new(RwLock::new(LiveSensorData::default()));
    let stop_sensors = Arc::new(AtomicBool::new(false));
    let _sensor_thread = spawn_sensor_poller(Arc::clone(&sensors), Arc::clone(&stop_sensors));

    let event_loop = EventLoop::new().expect("create winit event loop");
    event_loop.set_control_flow(ControlFlow::Poll);

    let now = Instant::now();
    let mut app = BenchApp {
        scene_idx: scene_index(&cfg.scene),
        show_hud: true,
        fullscreen: cfg.fullscreen,
        cfg,
        renderer: None,
        sensors,
        stop_sensors,
        started: now,
        last_emit: now,
        last_graph: now,
        last_present: now,
        last_fps_win: now,
        last_win_completed: 0,
        smooth_fps: 0.0,
        fps_graph: VecDeque::with_capacity(160),
        temp_graph: VecDeque::with_capacity(160),
        thermal_tripped: false,
        emitted_final: false,
    };

    let _ = event_loop.run_app(&mut app);
    app.emit_final_once();
}
