use tiny_skia::{Paint, Pixmap, Rect as SkRect, Transform};

use crate::config::{Config, Rgba};
use crate::font::Fonts;
use crate::mango::Tag;

pub const ICON_RAM: &str = "\u{f035b}";
pub const ICON_KERNEL: &str = "\u{f17c}";
pub const ICON_WINDOW: &str = "\u{f2d0}";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

#[derive(Clone, Debug, Default)]
pub struct BarLayout {
    pub tag_rects: Vec<Rect>,
}

pub struct BarView<'a> {
    pub tags: &'a [Tag],
    pub title: &'a str,
    pub userhost: &'a str,
    pub ram: &'a str,
    pub kernel: &'a str,
    pub clock: &'a str,
    pub hovered_tag: Option<usize>,
}

fn fill_rect(pixmap: &mut Pixmap, scale: f32, x: f32, y: f32, w: f32, h: f32, color: Rgba) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    // Snap ke tepi pixel device biar kotak/underline nggak bolong 1px di ujung.
    let x0 = (x * scale).round();
    let y0 = (y * scale).round();
    let x1 = ((x + w) * scale).round();
    let y1 = ((y + h) * scale).round();
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let Some(rect) = SkRect::from_xywh(x0, y0, x1 - x0, y1 - y0) else {
        return;
    };
    let mut paint = Paint::default();
    paint.anti_alias = false;
    paint.set_color(color.to_color());
    pixmap.fill_rect(rect, &paint, Transform::identity(), None);
}

fn draw_text(
    fonts: &Fonts,
    pixmap: &mut Pixmap,
    scale: f32,
    x: f32,
    baseline: f32,
    text: &str,
    size: f32,
    bold: bool,
    color: Rgba,
) {
    if text.is_empty() {
        return;
    }
    fonts.draw_text(
        pixmap,
        x * scale,
        baseline * scale,
        text,
        size * scale,
        bold,
        color,
    );
}

struct Widget {
    text: String,
    color: Rgba,
    underline: Rgba,
}

fn limit_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn baseline_for(fonts: &Fonts, size: f32, height: f32) -> f32 {
    let (ascent, descent) = fonts.line_metrics(size);
    height / 2.0 + (ascent + descent) / 2.0
}

pub fn draw_bar(
    pixmap: &mut Pixmap,
    scale: f32,
    width: u32,
    height: u32,
    fonts: &Fonts,
    cfg: &Config,
    view: &BarView<'_>,
) -> BarLayout {
    let w = width as f32;
    let h = height as f32;
    let colors = &cfg.colors;
    let fs = cfg.font.size;
    let bold = cfg.font.bold;
    let sep_size = cfg.font.separator_size;
    let pad = cfg.bar.padding as f32;
    let sep = cfg.bar.separator.as_str();
    let sep_pad = cfg.bar.separator_padding as f32;
    let sep_w = fonts.width(sep, sep_size, false);
    let sep_total = sep_w + 2.0 * sep_pad;
    let ul_h = cfg.bar.underline_height as f32;
    let underline_y = h - ul_h;
    let widget_pad = cfg.bar.widget_padding as f32;
    let host_pad = cfg.bar.host_padding as f32;

    pixmap.fill(colors.background.to_color());

    let baseline = baseline_for(fonts, fs, h);
    let sep_baseline = baseline_for(fonts, sep_size, h);

    // Widget kanan dihitung dulu biar title di kiri tahu sisa ruangnya.
    let mut widgets: Vec<Widget> = Vec::with_capacity(3);
    if cfg.bar.show_clock && !view.clock.is_empty() {
        widgets.push(Widget {
            text: view.clock.to_string(),
            color: colors.clock,
            underline: colors.clock_underline,
        });
    }
    if cfg.bar.show_kernel && !view.kernel.is_empty() {
        widgets.push(Widget {
            text: format!("{ICON_KERNEL} {}", view.kernel),
            color: colors.cpu,
            underline: colors.cpu_underline,
        });
    }
    if cfg.bar.show_ram && !view.ram.is_empty() {
        widgets.push(Widget {
            text: format!("{ICON_RAM} {}", view.ram),
            color: colors.ram,
            underline: colors.ram_underline,
        });
    }
    let mut right_total = 0.0;
    for (i, widget) in widgets.iter().enumerate() {
        if i > 0 {
            right_total += sep_total;
        }
        right_total += fonts.width(&widget.text, fs, bold) + 2.0 * widget_pad;
    }
    let right_limit = (w - pad - right_total - 8.0).max(pad);

    let mut layout = BarLayout {
        tag_rects: Vec::with_capacity(view.tags.len()),
    };
    let mut x = pad;
    let mut has_left = false;

    let draw_sep = |pixmap: &mut Pixmap, sep_x: f32| {
        draw_text(
            fonts,
            pixmap,
            scale,
            sep_x + sep_pad,
            sep_baseline,
            sep,
            sep_size,
            false,
            colors.separator,
        );
    };

    // 1. Workspaces / tags: kotak rapat tanpa gap, label di tengah (ala ironbar).
    for (i, tag) in view.tags.iter().enumerate() {
        let number = if tag.index > 0 {
            tag.index
        } else {
            (i + 1) as i32
        };
        let label = number.to_string();
        let tag_bold = bold || tag.is_active;
        let tw = fonts.width(&label, fs, tag_bold);
        let box_w = (tw + 2.0 * cfg.bar.tag_padding_x as f32).max(cfg.bar.tag_min_width as f32);
        let hovered = view.hovered_tag == Some(i);

        if hovered {
            fill_rect(pixmap, scale, x, 0.0, box_w, h, colors.hover_background);
        }

        let color = if tag.is_urgent {
            colors.urgent
        } else if tag.is_active {
            colors.active
        } else if hovered {
            colors.hover_text
        } else if tag.client_count > 0 {
            colors.occupied
        } else {
            colors.inactive
        };
        let text_x = x + (box_w - tw) / 2.0;
        draw_text(
            fonts, pixmap, scale, text_x, baseline, &label, fs, tag_bold, color,
        );
        if tag.is_active {
            let ul = if tag.is_urgent {
                colors.urgent
            } else {
                colors.active
            };
            fill_rect(pixmap, scale, x, underline_y, box_w, ul_h, ul);
        }
        layout.tag_rects.push(Rect {
            x,
            y: 0.0,
            w: box_w,
            h,
        });
        x += box_w;
        if i + 1 < view.tags.len() {
            x += cfg.bar.tag_gap as f32;
        }
        has_left = true;
    }

    // 2. user@host ~ (statis, gaya ironbar)
    if cfg.bar.show_host && !view.userhost.is_empty() {
        if has_left {
            draw_sep(pixmap, x);
            x += sep_total;
        }
        let host_w = fonts.width(view.userhost, fs, bold);
        let box_w = host_w + 2.0 * host_pad;
        let text_x = x + host_pad;
        draw_text(
            fonts,
            pixmap,
            scale,
            text_x,
            baseline,
            view.userhost,
            fs,
            bold,
            colors.host,
        );
        if cfg.bar.host_underline {
            fill_rect(
                pixmap,
                scale,
                text_x,
                underline_y,
                host_w,
                ul_h,
                colors.host_underline,
            );
        }
        x += box_w;
        has_left = true;
    }

    // 3. Window aktif: appid/title, tanpa ikon secara default (gaya ironbar).
    if cfg.bar.show_title && !view.title.is_empty() {
        let icon_prefix = if cfg.bar.show_window_icon {
            format!("{ICON_WINDOW} ")
        } else {
            String::new()
        };
        let prefix_w = if icon_prefix.is_empty() {
            0.0
        } else {
            fonts.width(&icon_prefix, fs, bold)
        };
        let sep_needed = if has_left { sep_total } else { 0.0 };
        // Jarak setelah separator sebelum teks window (ala padding widget ironbar).
        let start_x = x + sep_needed + 5.0;
        let avail = (right_limit - start_x).max(0.0);
        if avail > prefix_w + 8.0 {
            if has_left {
                draw_sep(pixmap, x);
            }
            let limited = limit_chars(view.title, cfg.bar.title_max_chars);
            let fitted = fonts.truncate_to_width(&limited, fs, bold, avail - prefix_w);
            if !icon_prefix.is_empty() {
                draw_text(
                    fonts,
                    pixmap,
                    scale,
                    start_x,
                    baseline,
                    &icon_prefix,
                    fs,
                    bold,
                    colors.active,
                );
            }
            draw_text(
                fonts,
                pixmap,
                scale,
                start_x + prefix_w,
                baseline,
                &fitted,
                fs,
                bold,
                colors.title,
            );
            x = start_x + prefix_w + fonts.width(&fitted, fs, bold);
            has_left = true;
        }
    }

    // 4. Right cluster: ram | kernel | clock, padding penuh + underline full box.
    let mut cursor = w - pad;
    let min_x = if has_left { x + 8.0 } else { pad };
    for (i, widget) in widgets.iter().enumerate() {
        let tw = fonts.width(&widget.text, fs, bold);
        let box_w = tw + 2.0 * widget_pad;
        let box_x = if i == 0 {
            cursor - box_w
        } else {
            cursor - sep_total - box_w
        };
        if box_x < min_x {
            break;
        }
        if i > 0 {
            draw_sep(pixmap, cursor - sep_total);
        }
        draw_text(
            fonts,
            pixmap,
            scale,
            box_x + widget_pad,
            baseline,
            &widget.text,
            fs,
            bold,
            widget.color,
        );
        fill_rect(
            pixmap,
            scale,
            box_x,
            underline_y,
            box_w,
            ul_h,
            widget.underline,
        );
        cursor = box_x;
    }

    layout
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_hit_testing() {
        let r = Rect {
            x: 10.0,
            y: 2.0,
            w: 20.0,
            h: 20.0,
        };
        assert!(r.contains(10.0, 2.0));
        assert!(r.contains(29.9, 21.9));
        assert!(!r.contains(30.0, 2.0));
        assert!(!r.contains(10.0, 22.0));
    }

    #[test]
    fn limits_chars_with_ellipsis() {
        assert_eq!(limit_chars("hello", 10), "hello");
        assert_eq!(limit_chars("hello world", 6), "hello…");
    }

    #[test]
    fn bar_layout_matches_ironbar_geometry_when_font_available() {
        let cfg = Config::default();
        let Ok(fonts) = crate::font::Fonts::load(&cfg.font) else {
            return;
        };
        let tags: Vec<Tag> = (1..=9)
            .map(|index| Tag {
                index,
                is_active: index == 1,
                is_urgent: false,
                client_count: 0,
            })
            .collect();
        let view = BarView {
            tags: &tags,
            title: "librewolf",
            userhost: "topi@malas ~",
            ram: "4.21/7.71G",
            kernel: "4.7.0-273-tkg-bore",
            clock: "28 Dec 2026 18:43",
            hovered_tag: None,
        };
        let (w, h) = (1366u32, cfg.bar.height);
        let mut pm = Pixmap::new(w, h).unwrap();
        let layout = draw_bar(&mut pm, 1.0, w, h, &fonts, &cfg, &view);

        // Tag boxes 22px rapat mulai dari tepi kiri (gaya ironbar).
        assert_eq!(layout.tag_rects.len(), 9);
        for (i, rect) in layout.tag_rects.iter().enumerate() {
            assert!((rect.x - i as f32 * 22.0).abs() < 0.01);
            assert!((rect.w - 22.0).abs() < 0.01);
        }
        // Underline aksen nempel di tepi kiri & kanan bar.
        let px = |x: u32, y: u32| -> (u8, u8, u8, u8) {
            let i = ((y * w + x) * 4) as usize;
            let d = pm.data();
            (d[i], d[i + 1], d[i + 2], d[i + 3])
        };
        let active = cfg.colors.active;
        assert_eq!(px(0, h - 1), (active.r, active.g, active.b, active.a));
        let clock_ul = cfg.colors.clock_underline;
        assert_eq!(
            px(w - 1, h - 1),
            (clock_ul.r, clock_ul.g, clock_ul.b, clock_ul.a)
        );
        // Host tanpa underline default: baris underline di bawah host = background.
        let bg = cfg.colors.background;
        assert_eq!(
            px(230, h - 1),
            (bg.r, bg.g, bg.b, bg.a),
            "host_underline default harus false"
        );
    }
}
