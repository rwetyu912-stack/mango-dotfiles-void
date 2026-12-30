use ab_glyph::{Font, FontVec, PxScale, ScaleFont, point};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tiny_skia::Pixmap;

use crate::config::{FontConfig, Rgba};

struct Face {
    font: FontVec,
    em_scale: f32,
}

pub struct Fonts {
    faces: Vec<Face>,
    regular: usize,
    bold: usize,
}

impl Fonts {
    pub fn load(cfg: &FontConfig) -> Result<Self, String> {
        let family = cfg.family.trim();
        let regular_path = resolve_font(family, "Regular")
            .ok_or_else(|| format!("font '{family}' nggak ketemu (cek fc-match / fontconfig)"))?;
        let regular = load_face(&regular_path)
            .ok_or_else(|| format!("gagal load font {}", regular_path.display()))?;
        let bold = resolve_font(family, "Bold")
            .and_then(|p| load_face(&p))
            .or_else(|| load_face(&regular_path))
            .ok_or_else(|| format!("gagal load font bold untuk '{family}'"))?;

        let mut faces = vec![regular, bold];
        for fam in &cfg.fallbacks {
            let fam = fam.trim();
            if fam.is_empty() {
                continue;
            }
            if let Some(path) = resolve_font(fam, "Regular") {
                if let Some(face) = load_face(&path) {
                    faces.push(face);
                }
            }
        }
        Ok(Self {
            faces,
            regular: 0,
            bold: 1,
        })
    }

    fn face_for(&self, ch: char, bold: bool) -> usize {
        let primary = if bold { self.bold } else { self.regular };
        if self.faces[primary].font.glyph_id(ch).0 != 0 {
            return primary;
        }
        for (i, face) in self.faces.iter().enumerate().skip(2) {
            if face.font.glyph_id(ch).0 != 0 {
                return i;
            }
        }
        primary
    }

    fn scale_for(&self, face_idx: usize, size_px: f32) -> PxScale {
        let px = size_px * self.faces[face_idx].em_scale;
        PxScale::from(px)
    }

    pub fn line_metrics(&self, size_px: f32) -> (f32, f32) {
        let face = &self.faces[self.regular];
        let scaled = face.font.as_scaled(self.scale_for(self.regular, size_px));
        (scaled.ascent(), scaled.descent())
    }

    fn char_advance(&self, ch: char, size_px: f32, bold: bool) -> f32 {
        let idx = self.face_for(ch, bold);
        let face = &self.faces[idx];
        let scaled = face.font.as_scaled(self.scale_for(idx, size_px));
        scaled.h_advance(scaled.glyph_id(ch))
    }

    pub fn width(&self, text: &str, size_px: f32, bold: bool) -> f32 {
        text.chars()
            .map(|ch| self.char_advance(ch, size_px, bold))
            .sum()
    }

    pub fn truncate_to_width(
        &self,
        text: &str,
        size_px: f32,
        bold: bool,
        max_width: f32,
    ) -> String {
        if max_width <= 0.0 {
            return String::new();
        }
        if self.width(text, size_px, bold) <= max_width {
            return text.to_string();
        }
        let ellipsis_w = self.char_advance('…', size_px, bold);
        let mut out = String::new();
        let mut used = 0.0;
        for ch in text.chars() {
            let w = self.char_advance(ch, size_px, bold);
            if used + w + ellipsis_w > max_width {
                break;
            }
            out.push(ch);
            used += w;
        }
        out.push('…');
        out
    }

    /// Gambar teks ke pixmap RGBA premultiplied. Koordinat & ukuran dalam pixel fisik.
    pub fn draw_text(
        &self,
        pixmap: &mut Pixmap,
        x: f32,
        baseline: f32,
        text: &str,
        size_px: f32,
        bold: bool,
        color: Rgba,
    ) -> f32 {
        let mut pen_x = x;
        let pm_w = pixmap.width() as i32;
        let pm_h = pixmap.height() as i32;
        let alpha = color.a as f32 / 255.0;
        let data = pixmap.data_mut();

        for ch in text.chars() {
            let idx = self.face_for(ch, bold);
            let face = &self.faces[idx];
            let scaled = face.font.as_scaled(self.scale_for(idx, size_px));
            let id = scaled.glyph_id(ch);
            let advance = scaled.h_advance(id);
            let glyph = id.with_scale_and_position(scaled.scale(), point(pen_x, baseline));
            if let Some(rendered) = face.font.outline_glyph(glyph) {
                let bounds = rendered.px_bounds();
                rendered.draw(|gx, gy, cov| {
                    let px = bounds.min.x as i32 + gx as i32;
                    let py = bounds.min.y as i32 + gy as i32;
                    if px < 0 || py < 0 || px >= pm_w || py >= pm_h || cov <= 0.0 {
                        return;
                    }
                    let sa = (cov * alpha).clamp(0.0, 1.0);
                    let inv = 1.0 - sa;
                    let i = ((py * pm_w + px) * 4) as usize;
                    let dst = &mut data[i..i + 4];
                    let r = (dst[0] as f32 * inv + color.r as f32 * sa + 0.5).min(255.0) as u8;
                    let g = (dst[1] as f32 * inv + color.g as f32 * sa + 0.5).min(255.0) as u8;
                    let b = (dst[2] as f32 * inv + color.b as f32 * sa + 0.5).min(255.0) as u8;
                    // dst alpha premultiplied; source alpha premultiplied = color.a * coverage.
                    let a = (dst[3] as f32 * inv + color.a as f32 * cov.clamp(0.0, 1.0) + 0.5)
                        .min(255.0) as u8;
                    dst[0] = r;
                    dst[1] = g;
                    dst[2] = b;
                    dst[3] = a;
                });
            }
            pen_x += advance;
        }
        pen_x - x
    }
}

fn load_face(path: &Path) -> Option<Face> {
    let data = fs::read(path).ok()?;
    let font = FontVec::try_from_vec(data).ok()?;
    let upem = font.units_per_em().unwrap_or(1000.0).max(1.0);
    let em_scale = font.height_unscaled() / upem;
    Some(Face { font, em_scale })
}

fn resolve_font(family: &str, style: &str) -> Option<PathBuf> {
    if let Ok(output) = Command::new("fc-match")
        .args(["-f", "%{file}", &format!("{family}:style={style}")])
        .output()
    {
        if output.status.success() {
            let path = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
            if path.is_file() {
                return Some(path);
            }
        }
    }
    let file = if style.eq_ignore_ascii_case("Bold") {
        "JetBrainsMonoNerdFont-Bold.ttf"
    } else {
        "JetBrainsMonoNerdFont-Regular.ttf"
    };
    if family.eq_ignore_ascii_case("JetBrainsMono Nerd Font")
        || family.eq_ignore_ascii_case("JetBrainsMono Nerd Font Mono")
    {
        for dir in ["/usr/share/fonts/TTF", "/usr/share/fonts/OTF"] {
            let path = PathBuf::from(dir).join(file);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::Color;

    #[test]
    fn font_smoke_test_when_available() {
        let cfg = FontConfig::default();
        let Ok(fonts) = Fonts::load(&cfg) else {
            return;
        };
        assert!(fonts.width("hello", 13.0, false) > 0.0);
        assert!(fonts.width("hello", 13.0, true) > 0.0);
        assert!(
            fonts.width("\u{f035b}", 13.0, false) > 0.0,
            "icon Nerd Font harus ke-render"
        );

        let full = fonts.truncate_to_width("hello world", 13.0, false, 1000.0);
        assert_eq!(full, "hello world");
        let cut = fonts.truncate_to_width("hello world yang panjang banget", 13.0, false, 50.0);
        assert!(cut.ends_with('…'));
        assert!(fonts.width(&cut, 13.0, false) <= 50.0 + 0.01);

        let (ascent, descent) = fonts.line_metrics(13.0);
        assert!(ascent > 0.0);
        assert!(descent < 0.0);

        let mut pm = Pixmap::new(120, 24).unwrap();
        pm.fill(Color::from_rgba8(0, 0, 0, 255));
        let before = pm.data().to_vec();
        let adv = fonts.draw_text(
            &mut pm,
            4.0,
            17.0,
            "A",
            13.0,
            false,
            Rgba {
                r: 255,
                g: 255,
                b: 255,
                a: 255,
            },
        );
        assert!(adv > 0.0);
        assert_ne!(pm.data(), before.as_slice());
    }
}
