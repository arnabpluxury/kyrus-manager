//! Clivne-Grade Smoked Obsidian Rounded SDF + TrueType Anti-Aliased GPU HUD Renderer.
//!
//! Renders museum-grade rounded frosted-obsidian HUD cards, hairline inner highlights, pill badges,
//! smooth anti-aliased Segoe UI / Consolas TrueType typography (rasterized via `ab_glyph` into an R8 atlas),
//! and a shaded dual-trace FPS/Temperature telemetry graph directly on the GPU inside the 3D window.

use ab_glyph::{Font, FontRef, GlyphId, PxScale, ScaleFont};
use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct HudVertex {
    pub pos: [f32; 2],   // NDC -1..1
    pub uv: [f32; 2],    // glyph atlas UV, or local rect uv (0..1) for rounded SDF rects
    pub color: [f32; 4], // RGBA
    pub params: [f32; 4], // mode (0=solid/line, 1=glyph, 2=rounded_rect), rect_w_px, rect_h_px, radius_px
}

pub const HUD_WGSL: &str = r#"
@group(0) @binding(0) var t_atlas: texture_2d<f32>;
@group(0) @binding(1) var s_atlas: sampler;

struct Vin {
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) params: vec4<f32>,
};

struct Vout {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) params: vec4<f32>,
};

@vertex
fn vs_hud(v: Vin) -> Vout {
    var o: Vout;
    o.clip = vec4<f32>(v.pos, 0.0, 1.0);
    o.uv = v.uv;
    o.color = v.color;
    o.params = v.params;
    return o;
}

fn sd_rounded_box(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + vec2<f32>(r, r);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0, 0.0))) - r;
}

@fragment
fn fs_hud(v: Vout) -> @location(0) vec4<f32> {
    let mode = v.params.x;
    // Mode 1: Anti-aliased TrueType glyph from R8 font atlas
    if (mode > 0.5 && mode < 1.5) {
        let cov = textureSample(t_atlas, s_atlas, v.uv).r;
        if (cov < 0.01) { discard; }
        return vec4<f32>(v.color.rgb, v.color.a * cov);
    }
    // Mode 2: Smooth SDF Rounded Card / Pill with subtle top hairline sheen
    if (mode > 1.5) {
        let size = vec2<f32>(v.params.y, v.params.z);
        let radius = min(v.params.w, min(size.x, size.y) * 0.5);
        let local_p = (v.uv - vec2<f32>(0.5, 0.5)) * size;
        let d = sd_rounded_box(local_p, size * 0.5, radius);
        let aa = clamp(0.5 - d, 0.0, 1.0);
        if (aa < 0.01) { discard; }
        // Whisper 1px inner border rim for premium Clivne glass feel
        let rim = smoothstep(-1.6, -0.4, d) * (1.0 - smoothstep(-0.4, 0.4, d));
        let col = v.color.rgb + vec3<f32>(0.09, 0.09, 0.11) * rim;
        return vec4<f32>(col, v.color.a * aa);
    }
    // Mode 0: Solid quad / anti-aliased graph stroke
    return v.color;
}
"#;

#[derive(Clone, Copy)]
struct AtlasGlyph {
    u0: f32,
    v0: f32,
    u1: f32,
    v1: f32,
    w: f32,
    h: f32,
    ox: f32,
    oy: f32,
    advance: f32,
}

pub struct FontAtlas {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    glyphs: HashMap<(char, u16), AtlasGlyph>,
    ascents: HashMap<u16, f32>,
}

impl FontAtlas {
    /// Builds a crisp multi-size TrueType font atlas from Windows' native Segoe UI Semibold.
    pub fn build() -> Self {
        let width: u32 = 1024;
        let height: u32 = 512;
        let mut pixels = vec![0u8; (width * height) as usize];
        let mut glyphs = HashMap::new();
        let mut ascents = HashMap::new();

        // Load crisp native Windows system UI TrueType font (zero installer bloat!)
        let font_bytes = [
            "C:\\Windows\\Fonts\\seguisb.ttf",
            "C:\\Windows\\Fonts\\segoeui.ttf",
            "C:\\Windows\\Fonts\\arial.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok());

        if let Some(bytes) = font_bytes {
            if let Ok(font) = FontRef::try_from_slice(&bytes) {
                let sizes: [u16; 3] = [14, 18, 38];
                let chars: Vec<char> = (32u8..=126u8)
                    .map(|b| b as char)
                    .chain(['°', '·', '×', '—', '•'].into_iter())
                    .collect();

                let mut pen_x = 2u32;
                let mut pen_y = 2u32;
                let mut row_h = 0u32;

                for sz in sizes {
                    let scale = PxScale::from(sz as f32);
                    let scaled = font.as_scaled(scale);
                    ascents.insert(sz, scaled.ascent());

                    for &ch in &chars {
                        let gid: GlyphId = font.glyph_id(ch);
                        let advance = scaled.h_advance(gid);
                        let glyph = gid.with_scale_and_position(scale, ab_glyph::point(0.0, 0.0));
                        if let Some(outlined) = font.outline_glyph(glyph) {
                            let bb = outlined.px_bounds();
                            let gw = (bb.width().ceil() as u32).max(1);
                            let gh = (bb.height().ceil() as u32).max(1);
                            if pen_x + gw + 2 >= width {
                                pen_x = 2;
                                pen_y += row_h + 2;
                                row_h = 0;
                            }
                            if pen_y + gh + 2 >= height {
                                continue;
                            }
                            outlined.draw(|gx, gy, cov| {
                                let px = pen_x + gx;
                                let py = pen_y + gy;
                                if px < width && py < height {
                                    pixels[(py * width + px) as usize] =
                                        (cov.clamp(0.0, 1.0) * 255.0) as u8;
                                }
                            });
                            glyphs.insert(
                                (ch, sz),
                                AtlasGlyph {
                                    u0: pen_x as f32 / width as f32,
                                    v0: pen_y as f32 / height as f32,
                                    u1: (pen_x + gw) as f32 / width as f32,
                                    v1: (pen_y + gh) as f32 / height as f32,
                                    w: gw as f32,
                                    h: gh as f32,
                                    ox: bb.min.x,
                                    oy: bb.min.y,
                                    advance,
                                },
                            );
                            pen_x += gw + 2;
                            row_h = row_h.max(gh);
                        } else {
                            glyphs.insert(
                                (ch, sz),
                                AtlasGlyph {
                                    u0: 0.0,
                                    v0: 0.0,
                                    u1: 0.0,
                                    v1: 0.0,
                                    w: 0.0,
                                    h: 0.0,
                                    ox: 0.0,
                                    oy: 0.0,
                                    advance,
                                },
                            );
                        }
                    }
                }
            }
        }

        Self {
            width,
            height,
            pixels,
            glyphs,
            ascents,
        }
    }

    pub fn measure(&self, text: &str, size_bucket: u16, scale: f32) -> f32 {
        let mut w = 0.0f32;
        for ch in text.chars() {
            if let Some(g) = self.glyphs.get(&(ch, size_bucket)) {
                w += g.advance * scale;
            } else {
                w += (size_bucket as f32 * 0.5) * scale;
            }
        }
        w
    }
}

pub struct HudBuilder<'a> {
    pub verts: Vec<HudVertex>,
    w: f32,
    h: f32,
    atlas: &'a FontAtlas,
}

impl<'a> HudBuilder<'a> {
    pub fn new(width: u32, height: u32, atlas: &'a FontAtlas) -> Self {
        Self {
            verts: Vec::with_capacity(24_000),
            w: width.max(1) as f32,
            h: height.max(1) as f32,
            atlas,
        }
    }

    #[inline]
    fn to_ndc(&self, x: f32, y: f32) -> [f32; 2] {
        [(x / self.w) * 2.0 - 1.0, 1.0 - (y / self.h) * 2.0]
    }

    pub fn rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: [f32; 4]) {
        let p0 = self.to_ndc(x, y);
        let p1 = self.to_ndc(x + w, y);
        let p2 = self.to_ndc(x + w, y + h);
        let p3 = self.to_ndc(x, y + h);
        let params = [2.0, w, h, radius];
        self.verts.extend_from_slice(&[
            HudVertex { pos: p0, uv: [0.0, 0.0], color, params },
            HudVertex { pos: p1, uv: [1.0, 0.0], color, params },
            HudVertex { pos: p2, uv: [1.0, 1.0], color, params },
            HudVertex { pos: p0, uv: [0.0, 0.0], color, params },
            HudVertex { pos: p2, uv: [1.0, 1.0], color, params },
            HudVertex { pos: p3, uv: [0.0, 1.0], color, params },
        ]);
    }

    pub fn pill(&mut self, x: f32, y: f32, text: &str, bg: [f32; 4], fg: [f32; 4], scale: f32) -> f32 {
        let tw = self.atlas.measure(text, 14, scale);
        let pad_x = 10.0 * scale;
        let pw = tw + pad_x * 2.0;
        let ph = 24.0 * scale;
        self.rounded_rect(x, y, pw, ph, ph * 0.5, bg);
        self.text(x + pad_x, y + 5.0 * scale, 14, scale, text, fg);
        pw
    }

    pub fn text(&mut self, x: f32, y: f32, size_bucket: u16, scale: f32, text: &str, color: [f32; 4]) {
        let ascent = self.atlas.ascents.get(&size_bucket).copied().unwrap_or(size_bucket as f32 * 0.8);
        let baseline = y + ascent * scale;
        let mut cx = x;
        let params = [1.0, 0.0, 0.0, 0.0];
        for ch in text.chars() {
            if let Some(g) = self.atlas.glyphs.get(&(ch, size_bucket)) {
                if g.w > 0.0 && g.h > 0.0 {
                    let gx = cx + g.ox * scale;
                    let gy = baseline + g.oy * scale;
                    let gw = g.w * scale;
                    let gh = g.h * scale;
                    let p0 = self.to_ndc(gx, gy);
                    let p1 = self.to_ndc(gx + gw, gy);
                    let p2 = self.to_ndc(gx + gw, gy + gh);
                    let p3 = self.to_ndc(gx, gy + gh);
                    self.verts.extend_from_slice(&[
                        HudVertex { pos: p0, uv: [g.u0, g.v0], color, params },
                        HudVertex { pos: p1, uv: [g.u1, g.v0], color, params },
                        HudVertex { pos: p2, uv: [g.u1, g.v1], color, params },
                        HudVertex { pos: p0, uv: [g.u0, g.v0], color, params },
                        HudVertex { pos: p2, uv: [g.u1, g.v1], color, params },
                        HudVertex { pos: p3, uv: [g.u0, g.v1], color, params },
                    ]);
                }
                cx += g.advance * scale;
            }
        }
    }

    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, thickness: f32, color: [f32; 4]) {
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len = (dx * dx + dy * dy).sqrt().max(0.001);
        let nx = -dy / len * (thickness * 0.5);
        let ny = dx / len * (thickness * 0.5);
        let a = self.to_ndc(x0 + nx, y0 + ny);
        let b = self.to_ndc(x1 + nx, y1 + ny);
        let c = self.to_ndc(x1 - nx, y1 - ny);
        let d = self.to_ndc(x0 - nx, y0 - ny);
        let params = [0.0; 4];
        self.verts.extend_from_slice(&[
            HudVertex { pos: a, uv: [0.0, 0.0], color, params },
            HudVertex { pos: b, uv: [0.0, 0.0], color, params },
            HudVertex { pos: c, uv: [0.0, 0.0], color, params },
            HudVertex { pos: a, uv: [0.0, 0.0], color, params },
            HudVertex { pos: c, uv: [0.0, 0.0], color, params },
            HudVertex { pos: d, uv: [0.0, 0.0], color, params },
        ]);
    }

    pub fn area_graph(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        values: &[f32],
        min_v: f32,
        max_v: f32,
        color: [f32; 4],
        fill_alpha: f32,
    ) {
        if values.len() < 2 {
            return;
        }
        let span = (max_v - min_v).max(1.0);
        let step = w / (values.len().saturating_sub(1).max(1)) as f32;
        let base_y = y + h;
        let top_fill = [color[0], color[1], color[2], fill_alpha];
        let bot_fill = [color[0], color[1], color[2], 0.01];
        let params = [0.0; 4];

        for i in 0..values.len() - 1 {
            let v0 = ((values[i] - min_v) / span).clamp(0.0, 1.0);
            let v1 = ((values[i + 1] - min_v) / span).clamp(0.0, 1.0);
            let x0 = x + i as f32 * step;
            let y0 = base_y - v0 * h;
            let x1 = x + (i + 1) as f32 * step;
            let y1 = base_y - v1 * h;

            // Translucent gradient area fill underneath curve
            if fill_alpha > 0.005 {
                let p0 = self.to_ndc(x0, y0);
                let p1 = self.to_ndc(x1, y1);
                let p2 = self.to_ndc(x1, base_y);
                let p3 = self.to_ndc(x0, base_y);
                self.verts.extend_from_slice(&[
                    HudVertex { pos: p0, uv: [0.0, 0.0], color: top_fill, params },
                    HudVertex { pos: p1, uv: [0.0, 0.0], color: top_fill, params },
                    HudVertex { pos: p2, uv: [0.0, 0.0], color: bot_fill, params },
                    HudVertex { pos: p0, uv: [0.0, 0.0], color: top_fill, params },
                    HudVertex { pos: p2, uv: [0.0, 0.0], color: bot_fill, params },
                    HudVertex { pos: p3, uv: [0.0, 0.0], color: bot_fill, params },
                ]);
            }
            self.line(x0, y0, x1, y1, 2.2, color);
        }
    }
}
