//! Native Unlocked-FPS 3D GPU Benchmark & FurMark-Class Stress Engine (`wgpu 25` DX12 / Vulkan + `winit`).
//!
//! Architecture (Immune to Windows DWM & NVIDIA Global VSync without touching any user driver setting):
//! - Renders every benchmark frame at the EXACT target resolution (`width x height`, e.g., 1920x1080 or 3840x2160)
//!   into a native GPU offscreen render target + Depth32Float buffer.
//! - Uses a 2-frame in-flight GPU hardware fence (`queue.on_submitted_work_done`) so every single counted frame is
//!   genuinely executed & completed by the GPU at 99-100% GPU load & full TDP — NEVER throttled by 60 Hz VSync!
//! - Blits the latest rendered GPU frame + FurMark-style On-Screen Telemetry HUD to the live window/fullscreen
//!   swapchain smoothly at monitor cadence (~60-144 Hz) with zero VSync stall on the benchmark timer.

use crate::gpu_bench_hud::{HudBuilder, HudVertex, HUD_WGSL};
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
    pub scene: String, // "furmark-donut" | "furmark-knot" | "raymarch-cathedral" | "geometry-storm"
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    pub duration_sec: Option<u32>, // None = continuous burn-in stress test
    pub api: String,               // "dx12" | "vulkan" | "auto"
    pub thermal_cutoff_c: u32,
    pub fur_shells: Option<u32>, // default 48 (extreme 72)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct NativeGpuBenchTick {
    pub event_type: String, // "tick" | "final"
    pub scene: String,
    pub api: String,
    pub adapter_name: String,
    pub present_mode: String,
    pub width: u32,
    pub height: u32,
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

// ---------------------------------------------------------------------------
// Parent-Process Tauri Launcher (spawns current_exe() --gpu-bench <config>)
// ---------------------------------------------------------------------------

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
        "Initializing unlocked DX12/Vulkan engine",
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
                "{:.0} FPS · {}°C · {} · {}",
                tick.fps,
                tick.gpu_temp_c
                    .map(|t| format!("{:.0}", t))
                    .unwrap_or_else(|| "-".into()),
                tick.api,
                tick.present_mode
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
        "furmark-knot" => "FurMark Knot",
        "raymarch-cathedral" => "Fractal Raymarch Extreme",
        "geometry-storm" => "Geometry Storm 1.2M",
        _ => "FurMark Donut",
    }
}

fn scene_index(scene: &str) -> usize {
    match scene {
        "furmark-knot" => 1,
        "raymarch-cathedral" => 2,
        "geometry-storm" => 3,
        _ => 0,
    }
}

fn scene_from_index(idx: usize) -> &'static str {
    match idx {
        1 => "furmark-knot",
        2 => "raymarch-cathedral",
        3 => "geometry-storm",
        _ => "furmark-donut",
    }
}

// ---------------------------------------------------------------------------
// 3D Geometry Builders (High-Poly FurMark Torus, Trefoil Knot & Crystal Storm)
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
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
}

fn build_torus(major_r: f32, minor_r: f32, seg_u: u32, seg_v: u32) -> (Vec<MeshVertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(((seg_u + 1) * (seg_v + 1)) as usize);
    let mut indices = Vec::with_capacity((seg_u * seg_v * 6) as usize);

    for iu in 0..=seg_u {
        let u = (iu as f32 / seg_u as f32) * TAU;
        let cu = u.cos();
        let su = u.sin();
        for iv in 0..=seg_v {
            let v = (iv as f32 / seg_v as f32) * TAU;
            let cv = v.cos();
            let sv = v.sin();
            let r = major_r + minor_r * cv;
            let x = r * cu;
            let y = minor_r * sv;
            let z = r * su;
            verts.push(MeshVertex {
                pos: [x, y, z],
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
    let x = (t.sin() + 2.0 * (2.0 * t).sin()) * 0.56;
    let y = (t.cos() - 2.0 * (2.0 * t).cos()) * 0.56;
    let z = -((3.0 * t).sin()) * 0.68;
    [x, y, z]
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
        let p_next = trefoil_point(t + 0.002);
        let p_prev = trefoil_point(t - 0.002);
        let tangent = v_norm(v_sub(p_next, p_prev));
        let up = if tangent[1].abs() < 0.9 {
            [0.0, 1.0, 0.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let binorm = v_norm(v_cross(tangent, up));
        let normal_frame = v_norm(v_cross(binorm, tangent));

        for iv in 0..=seg_v {
            let v = (iv as f32 / seg_v as f32) * TAU;
            let cv = v.cos();
            let sv = v.sin();
            let n = [
                normal_frame[0] * cv + binorm[0] * sv,
                normal_frame[1] * cv + binorm[1] * sv,
                normal_frame[2] * cv + binorm[2] * sv,
            ];
            let pos = [
                p[0] + n[0] * tube_r,
                p[1] + n[1] * tube_r,
                p[2] + n[2] * tube_r,
            ];
            verts.push(MeshVertex {
                pos,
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
            out[c][r] = a[0][r] * b[c][0]
                + a[1][r] * b[c][1]
                + a[2][r] * b[c][2]
                + a[3][r] * b[c][3];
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
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [x, y, z, 1.0],
    ]
}

fn mat4_rot_y(a: f32) -> [[f32; 4]; 4] {
    let (s, c) = a.sin_cos();
    [
        [c, 0.0, -s, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [s, 0.0, c, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn mat4_rot_x(a: f32) -> [[f32; 4]; 4] {
    let (s, c) = a.sin_cos();
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, c, s, 0.0],
        [0.0, -s, c, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

// ---------------------------------------------------------------------------
// WGSL Shaders (Background/Raymarch, Fur Shells, Crystal Storm, Blit Present)
// ---------------------------------------------------------------------------

const BLIT_WGSL: &str = r#"
@group(0) @binding(0) var t_scene: texture_2d<f32>;
@group(0) @binding(1) var s_scene: sampler;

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
    return textureSample(t_scene, s_scene, v.uv);
}
"#;

const BG_AND_RAYMARCH_WGSL: &str = r#"
struct Uniforms {
    view_proj: mat4x4<f32>,
    model: mat4x4<f32>,
    time: f32,
    shell_count: f32,
    width: f32,
    height: f32,
    scene_mode: u32,
    _p0: u32,
    _p1: u32,
    _p2: u32,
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

fn mandelbulb_de(pos: vec3<f32>, power: f32) -> vec2<f32> {
    var z = pos;
    var dr = 1.0;
    var r = 0.0;
    var trap = 1e6;
    for (var i = 0; i < 8; i = i + 1) {
        r = length(z);
        if (r > 2.2) { break; }
        trap = min(trap, r);
        let theta = acos(clamp(z.z / max(r, 1e-5), -1.0, 1.0));
        let phi = atan2(z.y, z.x);
        dr = pow(r, power - 1.0) * power * dr + 1.0;
        let zr = pow(r, power);
        let nt = theta * power;
        let np = phi * power;
        z = zr * vec3<f32>(sin(nt) * cos(np), sin(np) * sin(nt), cos(nt)) + pos;
    }
    return vec2<f32>(0.5 * log(max(r, 1e-5)) * r / max(dr, 1e-5), trap);
}

fn rot2(a: f32) -> mat2x2<f32> {
    let s = sin(a);
    let c = cos(a);
    return mat2x2<f32>(c, -s, s, c);
}

fn scene_de(p_in: vec3<f32>) -> vec2<f32> {
    var p = p_in;
    let r1 = rot2(u.time * 0.28);
    let r2 = rot2(u.time * 0.19);
    let xz = r1 * p.xz;
    p.x = xz.x; p.z = xz.y;
    let yz = r2 * p.yz;
    p.y = yz.x; p.z = yz.y;
    let power = 7.0 + sin(u.time * 0.4) * 1.4;
    return mandelbulb_de(p, power);
}

fn calc_normal(p: vec3<f32>) -> vec3<f32> {
    let e = 0.0022;
    return normalize(vec3<f32>(
        scene_de(p + vec3<f32>(e, 0.0, 0.0)).x - scene_de(p - vec3<f32>(e, 0.0, 0.0)).x,
        scene_de(p + vec3<f32>(0.0, e, 0.0)).x - scene_de(p - vec3<f32>(0.0, e, 0.0)).x,
        scene_de(p + vec3<f32>(0.0, 0.0, e)).x - scene_de(p - vec3<f32>(0.0, 0.0, e)).x
    ));
}

@fragment
fn fs_full(v: Vout) -> @location(0) vec4<f32> {
    let aspect = u.width / max(u.height, 1.0);
    let p = vec2<f32>((v.uv.x - 0.5) * 2.0 * aspect, (0.5 - v.uv.y) * 2.0);

    if (u.scene_mode == 2u) {
        let ro = vec3<f32>(0.0, 0.0, 2.55);
        let rd = normalize(vec3<f32>(p, -1.55));
        var t = 0.0;
        var hit = false;
        var trap = 0.0;
        var steps_taken = 0.0;
        for (var i = 0; i < 88; i = i + 1) {
            let pos = ro + rd * t;
            let res = scene_de(pos);
            trap = res.y;
            steps_taken = f32(i);
            if (res.x < 0.0014) {
                hit = true;
                break;
            }
            if (t > 5.0) { break; }
            t += res.x * 0.72;
        }
        var col = mix(vec3<f32>(0.02, 0.03, 0.05), vec3<f32>(0.11, 0.05, 0.03), clamp(1.0 - length(p) * 0.65, 0.0, 1.0));
        if (hit) {
            let pos = ro + rd * t;
            let n = calc_normal(pos);
            let l1 = normalize(vec3<f32>(2.4, 2.2, 2.6));
            let l2 = normalize(vec3<f32>(-2.2, -1.4, 1.8));
            let diff1 = max(dot(n, l1), 0.0);
            let diff2 = max(dot(n, l2), 0.0);
            let spec = pow(max(dot(reflect(-l1, n), -rd), 0.0), 40.0);
            let fres = pow(1.0 - max(dot(n, -rd), 0.0), 3.0);
            let ao = clamp(1.0 - steps_taken / 88.0, 0.08, 1.0);
            let palA = vec3<f32>(0.98, 0.42, 0.12);
            let palB = vec3<f32>(0.14, 0.85, 0.68);
            let palC = vec3<f32>(0.95, 0.82, 0.35);
            let albedo = mix(mix(palA, palB, clamp(trap * 1.4, 0.0, 1.0)), palC, fres * 0.5);
            col = albedo * (0.14 + diff1 * 1.05 + diff2 * 0.38) * ao
                + vec3<f32>(1.0, 0.92, 0.82) * spec * 0.9
                + vec3<f32>(0.25, 0.92, 0.72) * fres * 0.55;
        } else {
            let glow = exp(-length(p) * 1.6) * (0.35 + 0.2 * sin(u.time * 2.0));
            col += vec3<f32>(0.95, 0.38, 0.10) * glow * 0.45;
        }
        col = col / (col + vec3<f32>(1.0));
        return vec4<f32>(pow(col, vec3<f32>(0.4545)), 1.0);
    }

    // Iconic FurMark animated spiral plasma vortex tunnel
    let r = length(p);
    let a = atan2(p.y, p.x);
    let spiral1 = sin(a * 7.0 + r * 10.0 - u.time * 3.6);
    let spiral2 = cos(a * 5.0 - r * 13.0 + u.time * 2.4);
    let tunnel = sin(2.1 / max(r, 0.08) - u.time * 4.2 + spiral1 * 0.85);
    let energy = 0.5 + 0.5 * (spiral1 * 0.45 + spiral2 * 0.35 + tunnel * 0.2);

    let dark_core = vec3<f32>(0.025, 0.025, 0.032);
    let warm_ember = vec3<f32>(0.46, 0.15, 0.03);
    let cool_teal = vec3<f32>(0.05, 0.22, 0.20);
    let accent = select(warm_ember, cool_teal, u.scene_mode == 3u);
    let vig = clamp(1.0 - r * 0.48, 0.12, 1.0);
    var col = mix(dark_core, accent, energy * 0.76) * vig;
    col += vec3<f32>(0.58, 0.23, 0.05) * exp(-r * 2.2) * 0.46;
    return vec4<f32>(col, 1.0);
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
    _p0: u32,
    _p1: u32,
    _p2: u32,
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
    let density = select(vec2<f32>(200.0, 100.0), vec2<f32>(280.0, 76.0), u.scene_mode == 1u);
    let grid = v.uv * density;
    let cell = floor(grid);
    let local = fract(grid) - vec2<f32>(0.5, 0.5);
    let h = hash21(cell);
    let h2 = hash21(cell + vec2<f32>(19.3, 73.1));

    let strand_height = 0.25 + h * 0.75;
    let dist_center = length(local);
    let radius = (1.0 - v.shell_t / max(strand_height, 0.01)) * 0.55;
    if (v.shell_t > 0.02 && (v.shell_t > strand_height || dist_center > radius)) {
        discard;
    }

    // Multi-octave FurMark tiger/leopard glowing amber-crimson-gold coat
    let p1 = noise2(v.uv * vec2<f32>(18.0, 10.0) + vec2<f32>(sin(v.uv.y * 12.0) * 0.5, 0.0));
    let p2 = noise2(v.uv * vec2<f32>(42.0, 24.0));
    let stripes = smoothstep(0.30, 0.72, p1 * 0.75 + p2 * 0.25 + sin(v.uv.x * 38.0 + p1 * 4.0) * 0.22);
    let c_dark = vec3<f32>(0.15, 0.05, 0.02);
    let c_amber = vec3<f32>(0.99, 0.54, 0.08);
    let c_gold = vec3<f32>(1.0, 0.86, 0.36);
    let fur_col = mix(c_dark, mix(c_amber, c_gold, h2), stripes);

    let root_ao = mix(0.20, 1.15, pow(v.shell_t, 0.65));
    let n = normalize(v.world_norm);
    let view_dir = normalize(vec3<f32>(0.0, 0.0, 4.2) - v.world_pos);
    let l1 = normalize(vec3<f32>(cos(u.time * 1.1) * 3.5, 2.6, 3.0) - v.world_pos);
    let l2 = normalize(vec3<f32>(-2.8, -1.8, 2.5) - v.world_pos);

    let diff1 = pow(dot(n, l1) * 0.5 + 0.5, 1.5);
    let diff2 = max(dot(n, l2), 0.0);
    let spec = pow(max(dot(reflect(-l1, n), view_dir), 0.0), 24.0) * v.shell_t;
    let fres = pow(1.0 - max(dot(n, view_dir), 0.0), 2.6) * (0.4 + 0.6 * v.shell_t);

    var col = fur_col * root_ao * (0.18 + diff1 * 1.18 + diff2 * 0.38)
        + vec3<f32>(1.0, 0.88, 0.64) * spec * 0.78
        + vec3<f32>(1.0, 0.48, 0.14) * fres * 0.68;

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
    _p0: u32,
    _p1: u32,
    _p2: u32,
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
    let scale = 0.028 + r2 * 0.045;
    let sp = v.pos * scale;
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
    let l1 = normalize(vec3<f32>(0.0, 0.0, 0.0) - v.world_pos);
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
// Background Non-Blocking NVML Sensor Thread (0.0ms Render Overhead)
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
                                    g.peak_clock_mhz =
                                        Some(g.peak_clock_mhz.map_or(c, |m| m.max(c)));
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
// wgpu 25 Decoupled Offscreen-Render + Fence-Synced Unlocked-FPS Renderer
// ---------------------------------------------------------------------------

struct GpuRenderer {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    api_name: String,
    adapter_name: String,

    // Exact target benchmark offscreen render target (e.g. 1920x1080 or 3840x2160)
    bench_w: u32,
    bench_h: u32,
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

    // Real hardware GPU completion tracker (limits in-flight frames to 2, counts ONLY finished GPU frames)
    submitted_frames: u64,
    completed_frames: Arc<AtomicU64>,
    completed_dts_ms: Arc<Mutex<Vec<f64>>>,
    last_completed_at: Arc<Mutex<Instant>>,
}

impl GpuRenderer {
    fn new(window: Arc<Window>, req_api: &str, bench_w: u32, bench_h: u32) -> Self {
        let backends = match req_api.to_lowercase().as_str() {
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
            let surf2 = inst2
                .create_surface(window.clone())
                .expect("fallback surface");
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

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("Kyrus FurMark Device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::Performance,
                trace: wgpu::Trace::Off,
            },
        ))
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

        // Exact target-resolution offscreen render target (Bgra8Unorm + Depth32Float)
        let offscreen_format = wgpu::TextureFormat::Bgra8Unorm;
        let offscreen_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("bench-offscreen-color"),
            size: wgpu::Extent3d {
                width: bench_w.max(64),
                height: bench_h.max(64),
                depth_or_array_layers: 1,
            },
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
            size: wgpu::Extent3d {
                width: bench_w.max(64),
                height: bench_h.max(64),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let offscreen_depth = depth_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("blit-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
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
            ],
        });
        let blit_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("blit-bg"),
            layout: &blit_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&offscreen_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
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
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            }],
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
            label: Some("bg-raymarch"),
            source: wgpu::ShaderSource::Wgsl(BG_AND_RAYMARCH_WGSL.into()),
        });
        let bg_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("bg-pipeline"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &bg_mod,
                entry_point: Some("vs_full"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &bg_mod,
                entry_point: Some("fs_full"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: offscreen_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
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
            vertex: wgpu::VertexState {
                module: &fur_mod,
                entry_point: Some("vs_fur"),
                buffers: &[mesh_layout.clone()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &fur_mod,
                entry_point: Some("fs_fur"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: offscreen_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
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
            vertex: wgpu::VertexState {
                module: &storm_mod,
                entry_point: Some("vs_storm"),
                buffers: &[mesh_layout],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &storm_mod,
                entry_point: Some("fs_storm"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: offscreen_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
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
            label: Some("blit"),
            source: wgpu::ShaderSource::Wgsl(BLIT_WGSL.into()),
        });
        let blit_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("blit-pl"),
            bind_group_layouts: &[&blit_bgl],
            push_constant_ranges: &[],
        });
        let blit_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("blit-pipeline"),
            layout: Some(&blit_pl),
            vertex: wgpu::VertexState {
                module: &blit_mod,
                entry_point: Some("vs_blit"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &blit_mod,
                entry_point: Some("fs_blit"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: None,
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

        let hud_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hud"),
            source: wgpu::ShaderSource::Wgsl(HUD_WGSL.into()),
        });
        let hud_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("hud-pl"),
            bind_group_layouts: &[],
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
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4],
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

        use wgpu::util::DeviceExt;
        let (dv, di) = build_torus(1.08, 0.44, 128, 64);
        let donut_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("donut-vb"),
            contents: bytemuck::cast_slice(&dv),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let donut_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("donut-ib"),
            contents: bytemuck::cast_slice(&di),
            usage: wgpu::BufferUsages::INDEX,
        });

        let (kv, ki) = build_trefoil_knot(0.32, 220, 48);
        let knot_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("knot-vb"),
            contents: bytemuck::cast_slice(&kv),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let knot_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("knot-ib"),
            contents: bytemuck::cast_slice(&ki),
            usage: wgpu::BufferUsages::INDEX,
        });

        let (cv, ci) = build_octahedron();
        let crystal_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("crystal-vb"),
            contents: bytemuck::cast_slice(&cv),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let crystal_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("crystal-ib"),
            contents: bytemuck::cast_slice(&ci),
            usage: wgpu::BufferUsages::INDEX,
        });

        let hud_vb_cap = 180_000;
        let hud_vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hud-vb"),
            size: (hud_vb_cap * std::mem::size_of::<HudVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            window,
            surface,
            device,
            queue,
            config,
            api_name,
            adapter_name,
            bench_w,
            bench_h,
            offscreen_view,
            offscreen_depth,
            blit_bg,
            uniform_buf,
            uniform_bg,
            bg_pipeline,
            fur_pipeline,
            storm_pipeline,
            blit_pipeline,
            hud_pipeline,
            donut_vb,
            donut_ib,
            donut_idx_count: di.len() as u32,
            knot_vb,
            knot_ib,
            knot_idx_count: ki.len() as u32,
            crystal_vb,
            crystal_ib,
            crystal_idx_count: ci.len() as u32,
            hud_vb,
            hud_vb_cap,
            submitted_frames: 0,
            completed_frames: Arc::new(AtomicU64::new(0)),
            completed_dts_ms: Arc::new(Mutex::new(Vec::with_capacity(16_384))),
            last_completed_at: Arc::new(Mutex::new(Instant::now())),
        }
    }

    fn resize(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 {
            return;
        }
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
    }

    /// Submits ONE real full-resolution 3D benchmark frame to the GPU offscreen target,
    /// keeping max 2 frames in flight and recording true GPU completion timestamps.
    fn submit_benchmark_frame(&mut self, t: f32, scene_idx: usize, shells: u32) {
        // Back-pressure: wait until at most 2 frames are in flight so GPU stays 100% saturated without queue bloat
        while self.submitted_frames.saturating_sub(self.completed_frames.load(Ordering::Acquire)) >= 2 {
            let _ = self.device.poll(wgpu::MaintainBase::Poll);
            std::thread::yield_now();
        }

        let aspect = self.bench_w as f32 / self.bench_h.max(1) as f32;
        let proj = mat4_perspective(48.0f32.to_radians(), aspect, 0.1, 100.0);
        let cam_z = if scene_idx == 3 { -4.4 } else { -3.95 };
        let view_proj = mat4_mul(proj, mat4_translate(0.0, 0.0, cam_z));
        let model = mat4_mul(mat4_rot_y(t * 0.72), mat4_rot_x(t * 0.48 + 0.35));

        let uniforms = SceneUniforms {
            view_proj,
            model,
            time: t,
            shell_count: shells as f32,
            width: self.bench_w as f32,
            height: self.bench_h as f32,
            scene_mode: scene_idx as u32,
            _pad0: 0,
            _pad1: 0,
            _pad2: 0,
        };
        self.queue
            .write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniforms));

        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("offscreen-bench-enc"),
            });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("offscreen-scene-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.offscreen_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.02,
                            g: 0.02,
                            b: 0.025,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.offscreen_depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            pass.set_pipeline(&self.bg_pipeline);
            pass.set_bind_group(0, &self.uniform_bg, &[]);
            pass.draw(0..3, 0..1);

            match scene_idx {
                0 => {
                    pass.set_pipeline(&self.fur_pipeline);
                    pass.set_bind_group(0, &self.uniform_bg, &[]);
                    pass.set_vertex_buffer(0, self.donut_vb.slice(..));
                    pass.set_index_buffer(self.donut_ib.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..self.donut_idx_count, 0, 0..shells);
                }
                1 => {
                    pass.set_pipeline(&self.fur_pipeline);
                    pass.set_bind_group(0, &self.uniform_bg, &[]);
                    pass.set_vertex_buffer(0, self.knot_vb.slice(..));
                    pass.set_index_buffer(self.knot_ib.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..self.knot_idx_count, 0, 0..shells);
                }
                3 => {
                    pass.set_pipeline(&self.storm_pipeline);
                    pass.set_bind_group(0, &self.uniform_bg, &[]);
                    pass.set_vertex_buffer(0, self.crystal_vb.slice(..));
                    pass.set_index_buffer(self.crystal_ib.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..self.crystal_idx_count, 0, 0..48_000);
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
                // Skip initial driver warmup + ignore display-blit pause gaps (> 3x latency) or burst double-callbacks (< 0.4ms)
                if prev_count >= 20 && delta_ms >= 0.4 && delta_ms <= (latency_ms * 2.5).max(35.0) {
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

    /// Blits the latest rendered offscreen benchmark texture + crisp FurMark HUD to the display window.
    fn present_live_preview(&mut self, hud_verts: &[HudVertex]) {
        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            Err(_) => return,
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let count = hud_verts.len().min(self.hud_vb_cap);
        if count > 0 {
            self.queue.write_buffer(
                &self.hud_vb,
                0,
                bytemuck::cast_slice(&hud_verts[..count]),
            );
        }

        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("present-blit-enc"),
            });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("present-blit-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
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
        let frames = r
            .map(|x| x.completed_frames.load(Ordering::Acquire))
            .unwrap_or(0);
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
            let ms1 = sorted[i1].max(0.05);
            let ms01 = sorted[i01].max(0.05);
            let mean = sorted.iter().sum::<f64>() / sorted.len() as f64;
            (
                1000.0 / worst_ms,
                1000.0 / best_ms,
                1000.0 / ms1,
                1000.0 / ms01,
                mean,
            )
        } else {
            (
                avg_fps,
                avg_fps,
                avg_fps,
                avg_fps,
                if avg_fps > 0.0 { 1000.0 / avg_fps } else { 0.0 },
            )
        };

        let w = self.cfg.width;
        let h = self.cfg.height;
        let res_weight = ((w as f64 * h as f64) / (1920.0 * 1080.0)).max(0.45);
        let score = (avg_fps * res_weight * 60.0).round() as u32;

        let s = self.sensors.read().map(|g| g.clone()).unwrap_or_default();
        NativeGpuBenchTick {
            event_type: event_type.into(),
            scene: scene_from_index(self.scene_idx).into(),
            api: r.map(|x| x.api_name.clone()).unwrap_or_else(|| "DX12".into()),
            adapter_name: r
                .map(|x| x.adapter_name.clone())
                .unwrap_or_else(|| "GPU".into()),
            present_mode: "UNLOCKED OFFSCREEN (VSYNC BYPASSED)".into(),
            width: w,
            height: h,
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
        if self.emitted_final {
            return;
        }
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
        if self.emitted_final {
            return;
        }

        // Check thermal cutoff
        let cur_sensor = self.sensors.read().map(|g| g.clone()).unwrap_or_default();
        if let Some(t) = cur_sensor.temp_c {
            if t >= self.cfg.thermal_cutoff_c as f32 {
                self.thermal_tripped = true;
                self.emit_final_once();
                event_loop.exit();
                return;
            }
        }

        // Check timed benchmark completion
        if let Some(dur) = self.cfg.duration_sec {
            if self.started.elapsed().as_secs_f64() >= dur as f64 {
                self.emit_final_once();
                event_loop.exit();
                return;
            }
        }

        let t = self.started.elapsed().as_secs_f32();
        let shells = self.cfg.fur_shells.unwrap_or(48).clamp(16, 80);
        let scene_idx = self.scene_idx;

        if let Some(r) = &mut self.renderer {
            // Render unlocked GPU frames continuously in 22ms bursts so GPU stays at 99% TDP between smooth live preview blits
            let burst_start = Instant::now();
            while burst_start.elapsed() < Duration::from_millis(22) {
                r.submit_benchmark_frame(t + burst_start.elapsed().as_secs_f32(), scene_idx, shells);
            }
        }

        let now = Instant::now();
        let completed_now = self
            .renderer
            .as_ref()
            .map(|r| r.completed_frames.load(Ordering::Acquire))
            .unwrap_or(0);

        let win_s = self.last_fps_win.elapsed().as_secs_f64();
        if win_s >= 0.25 {
            let delta = completed_now.saturating_sub(self.last_win_completed);
            self.smooth_fps = delta as f64 / win_s;
            self.last_win_completed = completed_now;
            self.last_fps_win = now;
        }

        if self.last_graph.elapsed() >= Duration::from_millis(250) {
            self.last_graph = now;
            self.fps_graph.push_back(self.smooth_fps as f32);
            if self.fps_graph.len() > 140 {
                self.fps_graph.pop_front();
            }
            if let Some(tc) = cur_sensor.temp_c {
                self.temp_graph.push_back(tc);
                if self.temp_graph.len() > 140 {
                    self.temp_graph.pop_front();
                }
            }
        }

        if self.last_emit.elapsed() >= Duration::from_millis(450) {
            self.last_emit = now;
            let tick = self.build_tick("tick");
            if let Ok(json) = serde_json::to_string(&tick) {
                println!("{}", json);
            }
        }

        // Blit live 3D frame + FurMark OSD to the display window at ~60 Hz (does NOT cap GPU bench FPS!)
        if self.last_present.elapsed() >= Duration::from_millis(16) {
            self.last_present = now;
            let hud_verts = if self.show_hud {
                let tk = self.build_tick("tick");
                let (sw, sh) = self
                    .renderer
                    .as_ref()
                    .map(|r| (r.config.width, r.config.height))
                    .unwrap_or((self.cfg.width, self.cfg.height));
                build_furmark_osd(
                    sw,
                    sh,
                    &tk,
                    self.cfg.thermal_cutoff_c,
                    self.fps_graph.make_contiguous(),
                    self.temp_graph.make_contiguous(),
                )
            } else {
                Vec::new()
            };
            if let Some(r) = &mut self.renderer {
                r.present_live_preview(&hud_verts);
            }
        }
    }
}

impl ApplicationHandler for BenchApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.renderer.is_some() {
            return;
        }
        let mut attrs = Window::default_attributes()
            .with_title(format!(
                "Kyrus FurMark 3D · {} ({}x{})",
                scene_display_name(scene_from_index(self.scene_idx)),
                self.cfg.width,
                self.cfg.height
            ))
            .with_inner_size(LogicalSize::new(
                self.cfg.width.min(1600),
                self.cfg.height.min(900),
            ));
        if self.fullscreen {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));
        let renderer = GpuRenderer::new(window.clone(), &self.cfg.api, self.cfg.width, self.cfg.height);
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
                                r.window.set_fullscreen(if self.fullscreen {
                                    Some(Fullscreen::Borderless(None))
                                } else {
                                    None
                                });
                            }
                        }
                        PhysicalKey::Code(KeyCode::Digit1) => self.scene_idx = 0,
                        PhysicalKey::Code(KeyCode::Digit2) => self.scene_idx = 1,
                        PhysicalKey::Code(KeyCode::Digit3) => self.scene_idx = 2,
                        PhysicalKey::Code(KeyCode::Digit4) => self.scene_idx = 3,
                        _ => {}
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                self.pump_benchmark_step(event_loop);
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.pump_benchmark_step(event_loop);
    }
}

fn build_furmark_osd(
    w: u32,
    h: u32,
    tk: &NativeGpuBenchTick,
    cutoff_c: u32,
    fps_hist: &[f32],
    temp_hist: &[f32],
) -> Vec<HudVertex> {
    let mut hud = HudBuilder::new(w, h);
    let bg = [0.035, 0.035, 0.045, 0.82];
    let bg_bar = [0.16, 0.16, 0.20, 0.85];
    let ink = [0.96, 0.96, 0.97, 1.0];
    let muted = [0.70, 0.72, 0.76, 1.0];
    let emerald = [0.20, 0.84, 0.60, 1.0];
    let amber = [0.95, 0.64, 0.16, 1.0];
    let red = [0.97, 0.40, 0.40, 1.0];
    let cyan = [0.43, 0.66, 1.0, 1.0];

    let s = (w as f32 / 1440.0).clamp(0.85, 1.5);
    let m = 18.0 * s;

    // 1. Top-Left Main FurMark Telemetry Box
    let tl_w = 570.0 * s;
    let tl_h = 158.0 * s;
    hud.rect(m, m, tl_w, tl_h, bg);
    hud.rect(m, m, 4.0 * s, tl_h, emerald);

    let title = format!(
        "KYRUS FURMARK 3D · {} ({})",
        scene_display_name(&tk.scene).to_uppercase(),
        tk.api
    );
    hud.text(m + 16.0 * s, m + 14.0 * s, 2.0 * s, &title, ink);

    let adapter_short: String = tk.adapter_name.chars().take(36).collect();
    let sub = format!(
        "{} · {}X{} · VSYNC BYPASSED",
        adapter_short, tk.width, tk.height
    );
    hud.text(m + 16.0 * s, m + 38.0 * s, 1.6 * s, &sub, cyan);

    let fps_str = format!("FPS {:>5.1}", tk.fps);
    hud.text(m + 16.0 * s, m + 64.0 * s, 3.6 * s, &fps_str, emerald);

    let stats_line = format!(
        "AVG {:.1}  MIN {:.1}  MAX {:.1}  1%L {:.1}",
        tk.avg_fps, tk.min_fps, tk.max_fps, tk.one_percent_low
    );
    hud.text(m + 245.0 * s, m + 68.0 * s, 1.6 * s, &stats_line, ink);

    let ft_line = format!(
        "FRAME {:.2} MS · FRAMES {} · SCORE {}",
        tk.frame_time_ms, tk.frames, tk.score
    );
    hud.text(m + 245.0 * s, m + 88.0 * s, 1.6 * s, &ft_line, muted);

    let bar_x = m + 16.0 * s;
    let bar_y = m + 124.0 * s;
    let bar_w = tl_w - 32.0 * s;
    hud.rect(bar_x, bar_y, bar_w, 8.0 * s, bg_bar);
    if let Some(dur) = tk.duration_sec {
        let pct = (tk.elapsed_sec / (dur.max(1) as f64)).clamp(0.0, 1.0) as f32;
        hud.rect(bar_x, bar_y, bar_w * pct, 8.0 * s, emerald);
        let t_lbl = format!("BENCHMARK {:.1}S / {}S", tk.elapsed_sec, dur);
        hud.text(bar_x, bar_y + 13.0 * s, 1.5 * s, &t_lbl, muted);
    } else {
        hud.rect(bar_x, bar_y, bar_w, 8.0 * s, amber);
        let t_lbl = format!("CONTINUOUS BURN-IN · {:.1}S ELAPSED", tk.elapsed_sec);
        hud.text(bar_x, bar_y + 13.0 * s, 1.5 * s, &t_lbl, amber);
    }

    // 2. Top-Right Hardware Sensor Telemetry Box
    let tr_w = 355.0 * s;
    let tr_h = 158.0 * s;
    let tr_x = (w as f32 - tr_w - m).max(m + tl_w + 12.0);
    let temp_col = match tk.gpu_temp_c {
        Some(t) if t >= (cutoff_c.saturating_sub(4)) as f32 => red,
        Some(t) if t >= 74.0 => amber,
        _ => emerald,
    };
    hud.rect(tr_x, m, tr_w, tr_h, bg);
    hud.rect(tr_x, m, 4.0 * s, tr_h, temp_col);

    hud.text(tr_x + 16.0 * s, m + 14.0 * s, 1.8 * s, "GPU SENSORS (LIVE)", ink);
    let temp_line = format!(
        "TEMP: {}°C  MAX: {}°C  LIMIT: {}°C",
        tk.gpu_temp_c
            .map(|t| format!("{:.0}", t))
            .unwrap_or_else(|| "-".into()),
        tk.peak_temp_c
            .map(|t| format!("{:.0}", t))
            .unwrap_or_else(|| "-".into()),
        cutoff_c
    );
    hud.text(tr_x + 16.0 * s, m + 42.0 * s, 1.7 * s, &temp_line, temp_col);

    let pwr_line = format!(
        "POWER: {} / {} W  LOAD: {}%",
        tk.power_w
            .map(|p| format!("{:.1}", p))
            .unwrap_or_else(|| "-".into()),
        tk.power_limit_w
            .map(|p| format!("{:.0}", p))
            .unwrap_or_else(|| "-".into()),
        tk.gpu_load_pct
            .map(|l| format!("{:.0}", l))
            .unwrap_or_else(|| "-".into()),
    );
    hud.text(tr_x + 16.0 * s, m + 68.0 * s, 1.7 * s, &pwr_line, ink);

    let clk_line = format!(
        "CORE: {} MHZ  FAN: {}%",
        tk.clock_mhz
            .map(|c| c.to_string())
            .unwrap_or_else(|| "-".into()),
        tk.fan_pct
            .map(|f| f.to_string())
            .unwrap_or_else(|| "-".into()),
    );
    hud.text(tr_x + 16.0 * s, m + 94.0 * s, 1.7 * s, &clk_line, ink);

    let vram_line = format!(
        "VRAM: {} / {} MIB",
        tk.vram_used_mb
            .map(|v| v.to_string())
            .unwrap_or_else(|| "-".into()),
        tk.vram_total_mb
            .map(|v| v.to_string())
            .unwrap_or_else(|| "-".into()),
    );
    hud.text(tr_x + 16.0 * s, m + 120.0 * s, 1.7 * s, &vram_line, muted);

    // 3. Bottom-Left Live Rolling Dual-Trace FPS + Temperature Graph
    let gw = 430.0 * s;
    let gh = 112.0 * s;
    let gy = h as f32 - gh - m;
    hud.rect(m, gy, gw, gh, bg);
    hud.text(
        m + 12.0 * s,
        gy + 10.0 * s,
        1.5 * s,
        "LIVE TRACE · GREEN: FPS   AMBER: GPU TEMP (°C)",
        muted,
    );
    let plot_x = m + 12.0 * s;
    let plot_y = gy + 28.0 * s;
    let plot_w = gw - 24.0 * s;
    let plot_h = gh - 38.0 * s;
    hud.rect(plot_x, plot_y, plot_w, plot_h, [0.07, 0.07, 0.09, 0.72]);
    let fps_max = fps_hist
        .iter()
        .copied()
        .fold(120.0f32, f32::max)
        .max(60.0);
    hud.graph(plot_x, plot_y, plot_w, plot_h, fps_hist, 0.0, fps_max * 1.1, emerald);
    hud.graph(plot_x, plot_y, plot_w, plot_h, temp_hist, 25.0, 100.0, amber);

    // 4. Bottom-Right Controls Strip
    let br_w = 500.0 * s;
    let br_h = 38.0 * s;
    let br_x = (w as f32 - br_w - m).max(m + gw + 12.0);
    let br_y = h as f32 - br_h - m;
    hud.rect(br_x, br_y, br_w, br_h, bg);
    hud.text(
        br_x + 14.0 * s,
        br_y + 13.0 * s,
        1.55 * s,
        "[F11] FULLSCREEN  [1-4] SCENE  [H] HUD  [ESC] STOP",
        ink,
    );

    hud.verts
}

/// Entrypoint executed when `kyrus-manager.exe --gpu-bench <json>` is spawned.
pub fn run_gpu_bench_cli() {
    let args: Vec<String> = std::env::args().collect();
    let cfg: NativeGpuBenchConfig = args
        .windows(2)
        .find(|w| w[0] == "--gpu-bench")
        .and_then(|w| serde_json::from_str(&w[1]).ok())
        .unwrap_or(NativeGpuBenchConfig {
            scene: "furmark-donut".into(),
            width: 1920,
            height: 1080,
            fullscreen: false,
            duration_sec: Some(60),
            api: "auto".into(),
            thermal_cutoff_c: 86,
            fur_shells: Some(48),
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
