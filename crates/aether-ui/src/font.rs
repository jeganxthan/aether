use std::collections::HashMap;
use std::process::Command;

use swash::FontRef;
use swash::scale::{Render, ScaleContext, Source};
use swash::zeno::Format;

use crate::gfx::{Canvas, Color};

pub struct Glyph {
    pub w: i32,
    pub h: i32,
    pub left: i32,
    pub top: i32,
    pub adv: f32,
    pub cov: Vec<u8>,
}

pub struct Fonts {
    data: Vec<&'static [u8]>,
    scale_ctx: ScaleContext,
    cache: HashMap<(u16, char), Option<Glyph>>,
}

impl Default for Fonts {
    fn default() -> Self {
        Self::new()
    }
}

impl Fonts {
    /// Loads the system's Inter font via `fc-match` and leaks its bytes
    /// once for zero-copy `swash::FontRef` rasterization with TrueType hinting.
    pub fn new() -> Self {
        let mut data = Vec::new();

        for pattern in [
            "Inter:weight=medium",
            "Inter",
            "sans-serif:weight=medium",
            "sans-serif",
            "DejaVu Sans",
        ] {
            if let Some(bytes) = load_fc_font(pattern) {
                let leaked: &'static [u8] = Box::leak(bytes.into_boxed_slice());
                if FontRef::from_index(leaked, 0).is_some() {
                    data.push(leaked);
                    break;
                }
            }
        }

        Self {
            data,
            scale_ctx: ScaleContext::new(),
            cache: HashMap::new(),
        }
    }

    fn primary(&self) -> Option<FontRef<'static>> {
        self.data
            .first()
            .and_then(|bytes| FontRef::from_index(bytes, 0))
    }

    pub fn has_font(&self) -> bool {
        self.primary().is_some()
    }

    fn glyph(&mut self, px: u16, ch: char) -> Option<&Glyph> {
        let key = (px, ch);
        if !self.cache.contains_key(&key) {
            let g = self.rasterize(px, ch);
            self.cache.insert(key, g);
        }
        self.cache.get(&key).and_then(|g| g.as_ref())
    }

    fn rasterize(&mut self, px: u16, ch: char) -> Option<Glyph> {
        let font = self.primary()?;
        let gid = font.charmap().map(ch);
        let adv = font.glyph_metrics(&[]).scale(px as f32).advance_width(gid);

        let mut scaler = self
            .scale_ctx
            .builder(font)
            .size(px as f32)
            .hint(true)
            .build();

        let Some(image) = Render::new(&[Source::Outline])
            .format(Format::Alpha)
            .render(&mut scaler, gid)
        else {
            return Some(Glyph {
                w: 0,
                h: 0,
                left: 0,
                top: 0,
                adv,
                cov: Vec::new(),
            });
        };

        let w = image.placement.width as i32;
        let h = image.placement.height as i32;
        if w <= 0 || h <= 0 {
            return Some(Glyph {
                w: 0,
                h: 0,
                left: 0,
                top: 0,
                adv,
                cov: Vec::new(),
            });
        }

        // Apply mild gamma boost so thin anti-aliased light-on-dark stems stay crisp.
        let cov = image
            .data
            .into_iter()
            .map(|a| {
                if a == 0 || a == 255 {
                    a
                } else {
                    ((a as f32 / 255.0).powf(0.82) * 255.0).round() as u8
                }
            })
            .collect();

        Some(Glyph {
            w,
            h,
            left: image.placement.left,
            top: image.placement.top,
            adv,
            cov,
        })
    }

    pub fn measure(&mut self, px: u16, text: &str) -> (i32, i32) {
        let Some(font) = self.primary() else {
            return (0, px as i32);
        };
        let metrics = font.metrics(&[]).scale(px as f32);
        let mut width = 0.0f32;
        for ch in text.chars() {
            if let Some(g) = self.glyph(px, ch) {
                width += g.adv;
            }
        }
        (
            width.ceil() as i32,
            (metrics.ascent + metrics.descent).ceil() as i32,
        )
    }

    pub fn cap_height(&self, px: u16) -> f32 {
        self.primary()
            .map(|f| {
                let m = f.metrics(&[]).scale(px as f32);
                if m.cap_height > 0.0 {
                    m.cap_height
                } else {
                    m.ascent * 0.72
                }
            })
            .unwrap_or(px as f32 * 0.72)
    }

    pub fn draw(
        &mut self,
        cv: &mut Canvas<'_>,
        x: i32,
        baseline_y: i32,
        px: u16,
        color: Color,
        text: &str,
    ) {
        let mut pen_x = x as f32;
        for ch in text.chars() {
            let Some(g) = self.glyph(px, ch) else {
                continue;
            };
            let gx = pen_x.round() as i32 + g.left;
            let gy = baseline_y - g.top;
            let w = g.w;
            let h = g.h;
            for row in 0..h {
                for col in 0..w {
                    let a = g.cov[(row * w + col) as usize];
                    if a > 0 {
                        cv.blend_cov(gx + col, gy + row, color, a);
                    }
                }
            }
            pen_x += g.adv;
        }
    }
}

fn load_fc_font(pattern: &str) -> Option<Vec<u8>> {
    let out = Command::new("fc-match")
        .args(["-f", "%{file}", pattern])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if path.is_empty() {
        return None;
    }
    std::fs::read(path).ok()
}
