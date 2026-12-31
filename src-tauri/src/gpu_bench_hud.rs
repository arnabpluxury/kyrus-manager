//! GPU-drawn FurMark-class On-Screen Display (OSD) overlay:
//! crisp bitmap text, translucent obsidian HUD cards, progress bars, and live scrolling FPS/Temp graph.

use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct HudVertex {
    pub pos: [f32; 2],   // NDC -1..1
    pub color: [f32; 4], // RGBA
}

pub const HUD_WGSL: &str = r#"
struct Vin {
    @location(0) pos: vec2<f32>,
    @location(1) color: vec4<f32>,
};
struct Vout {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_hud(v: Vin) -> Vout {
    var o: Vout;
    o.clip = vec4<f32>(v.pos, 0.0, 1.0);
    o.color = v.color;
    return o;
}

@fragment
fn fs_hud(v: Vout) -> @location(0) vec4<f32> {
    return v.color;
}
"#;

/// Compact crisp 5x7 uppercase/numeric/symbol bitmap glyph table (MSB = left pixel).
fn glyph_rows(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x12, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1F],
        '3' => [0x1E, 0x01, 0x01, 0x0E, 0x01, 0x01, 0x1E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x0E, 0x10, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x01, 0x0E],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x04, 0x04, 0x08],
        ':' => [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x0C, 0x00],
        '/' => [0x01, 0x01, 0x02, 0x04, 0x08, 0x10, 0x10],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '+' => [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00],
        '%' => [0x19, 0x19, 0x02, 0x04, 0x08, 0x13, 0x13],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        '[' => [0x0E, 0x08, 0x08, 0x08, 0x08, 0x08, 0x0E],
        ']' => [0x0E, 0x02, 0x02, 0x02, 0x02, 0x02, 0x0E],
        '|' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        '°' => [0x06, 0x09, 0x09, 0x06, 0x00, 0x00, 0x00],
        '·' => [0x00, 0x00, 0x00, 0x06, 0x06, 0x00, 0x00],
        _ => [0x00; 7],
    }
}

pub struct HudBuilder {
    pub verts: Vec<HudVertex>,
    w: f32,
    h: f32,
}

impl HudBuilder {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            verts: Vec::with_capacity(16_384),
            w: width.max(1) as f32,
            h: height.max(1) as f32,
        }
    }

    #[inline]
    fn to_ndc(&self, x: f32, y: f32) -> [f32; 2] {
        [(x / self.w) * 2.0 - 1.0, 1.0 - (y / self.h) * 2.0]
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
        let p0 = self.to_ndc(x, y);
        let p1 = self.to_ndc(x + w, y);
        let p2 = self.to_ndc(x + w, y + h);
        let p3 = self.to_ndc(x, y + h);
        self.verts.extend_from_slice(&[
            HudVertex { pos: p0, color },
            HudVertex { pos: p1, color },
            HudVertex { pos: p2, color },
            HudVertex { pos: p0, color },
            HudVertex { pos: p2, color },
            HudVertex { pos: p3, color },
        ]);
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
        self.verts.extend_from_slice(&[
            HudVertex { pos: a, color },
            HudVertex { pos: b, color },
            HudVertex { pos: c, color },
            HudVertex { pos: a, color },
            HudVertex { pos: c, color },
            HudVertex { pos: d, color },
        ]);
    }

    pub fn text(&mut self, x: f32, y: f32, scale: f32, text: &str, color: [f32; 4]) {
        let mut cx = x;
        for ch in text.chars() {
            let rows = glyph_rows(ch);
            for (r, bits) in rows.iter().enumerate() {
                if *bits == 0 {
                    continue;
                }
                for col in 0..5 {
                    if (bits & (1 << (4 - col))) != 0 {
                        self.rect(
                            cx + col as f32 * scale,
                            y + r as f32 * scale,
                            scale,
                            scale,
                            color,
                        );
                    }
                }
            }
            cx += 6.0 * scale;
        }
    }

    pub fn graph(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        values: &[f32],
        min_v: f32,
        max_v: f32,
        color: [f32; 4],
    ) {
        if values.len() < 2 {
            return;
        }
        let span = (max_v - min_v).max(1.0);
        let step = w / (values.len().saturating_sub(1).max(1)) as f32;
        for i in 0..values.len() - 1 {
            let v0 = ((values[i] - min_v) / span).clamp(0.0, 1.0);
            let v1 = ((values[i + 1] - min_v) / span).clamp(0.0, 1.0);
            let x0 = x + i as f32 * step;
            let y0 = y + h - v0 * h;
            let x1 = x + (i + 1) as f32 * step;
            let y1 = y + h - v1 * h;
            self.line(x0, y0, x1, y1, 2.2, color);
        }
    }
}
