use std::collections::HashMap;

use ab_glyph::{Font, FontRef, GlyphId, PxScale, ScaleFont, point};
use unicode_width::UnicodeWidthChar;

use crate::config::{Config, CursorShape, SEARCH_BG, SEARCH_FG};
use crate::graphics::{Image, Placement};
use crate::term::{
    FLAG_BOLD, FLAG_DIM, FLAG_HIDDEN, FLAG_ITALIC, FLAG_REVERSE, FLAG_STRIKE, FLAG_UNDERLINE,
    Terminal,
};

const FAST_SIZE: usize = 2048;
const MAX_GLYPHS: usize = 4096;
const MAX_FALLBACK_FONTS: usize = 8;
const MAX_RESOLVED: usize = 16 * 1024;
const MAX_GLYPH_ARENA: usize = 8 * 1024 * 1024;
const GLYPH_ARENA_RETAIN: usize = 512 * 1024;
const OVERLAY_BG: u32 = 0x313244;

#[derive(Clone, Copy)]
struct CachedGlyph {
    left: i32,
    top: i32,
    width: usize,
    height: usize,
    offset: usize,
}

#[derive(Clone, Copy, Default)]
struct FastSlot {
    ch: u32,
    style: u8,
    idx: u32,
    valid: bool,
}

struct FontMapping {
    ptr: *mut u8,
    len: usize,
}

impl FontMapping {
    fn release_pages(&self) {
        if self.len > 0 {
            unsafe {
                libc::madvise(self.ptr as *mut libc::c_void, self.len, libc::MADV_DONTNEED);
            }
        }
    }
}

impl Drop for FontMapping {
    fn drop(&mut self) {
        if self.len > 0 {
            unsafe {
                libc::munmap(self.ptr as *mut libc::c_void, self.len);
            }
        }
    }
}

struct FontEntry {
    font: FontRef<'static>,
    // Keeps the mmap alive for as long as FontRef borrows it (dropped after font).
    _data: FontMapping,
    path: String,
    index: u32,
}

pub struct Renderer {
    fonts: Vec<FontEntry>,
    bold_font: Option<usize>,
    italic_font: Option<usize>,
    bold_italic_font: Option<usize>,
    bold_custom: Option<String>,
    italic_custom: Option<String>,
    bold_italic_custom: Option<String>,
    bold_pattern: String,
    italic_pattern: String,
    bold_italic_pattern: String,
    bold_loaded: bool,
    italic_loaded: bool,
    bold_italic_loaded: bool,
    fallback_count: usize,
    scale: PxScale,
    scale_factor: f32,
    font_size: f32,
    initial_font_size: f32,
    font_fallbacks: Vec<String>,
    line_height: f32,
    letter_spacing: f32,
    pad_top: f32,
    pad_bottom: f32,
    pad_left: f32,
    pad_right: f32,
    opacity: f32,
    cursor_blink_visible: bool,
    pub cell_w: usize,
    pub cell_h: usize,
    baseline: i32,
    glyphs: Vec<CachedGlyph>,
    glyph_index: HashMap<(u16, u16), usize>,
    resolved: HashMap<(char, u8), (u16, u16)>,
    fast: Vec<FastSlot>,
    arena: Vec<u8>,
}

fn cell_metrics(
    advance: f32,
    ascent: f32,
    descent: f32,
    line_gap: f32,
    line_height: f32,
    letter_spacing: f32,
) -> (usize, usize, i32) {
    // Round advance kayak foot biar sel nggak membengkak 1px, dan bulatkan
    // ascent/descent terpisah supaya tinggi baris rapat kayak foot.
    let cell_w = (advance + letter_spacing).round().max(1.0) as usize;
    let base_h = (ascent.ceil() - descent.floor() + line_gap.max(0.0)).max(1.0);
    let cell_h = (base_h * line_height.max(0.5)).ceil().max(1.0) as usize;
    let extra_y = ((cell_h as f32 - base_h) * 0.5).max(0.0) as i32;
    (cell_w, cell_h, ascent.ceil() as i32 + extra_y)
}

fn compute_metrics<F: Font>(
    font: &F,
    scale: PxScale,
    line_height: f32,
    letter_spacing: f32,
) -> (usize, usize, i32) {
    let scaled = font.as_scaled(scale);
    cell_metrics(
        scaled.h_advance(font.glyph_id('M')),
        scaled.ascent(),
        scaled.descent(),
        scaled.line_gap(),
        line_height,
        letter_spacing,
    )
}

fn font_variant_pattern(base: &str, weight: Option<&str>, italic: bool) -> String {
    let mut pattern = base
        .split(':')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .filter(|part| {
            let key = part.split('=').next().unwrap_or("").trim();
            !(weight.is_some() && key.eq_ignore_ascii_case("weight"))
                && !key.eq_ignore_ascii_case("slant")
                && !key.eq_ignore_ascii_case("style")
        })
        .collect::<Vec<_>>()
        .join(":");
    if let Some(weight) = weight {
        if !pattern.is_empty() {
            pattern.push(':');
        }
        pattern.push_str("weight=");
        pattern.push_str(weight);
    }
    if italic {
        if !pattern.is_empty() {
            pattern.push(':');
        }
        pattern.push_str("slant=italic");
    }
    pattern
}

impl Renderer {
    pub fn new(cfg: &Config) -> Result<Self, String> {
        let regular = match load_font(&cfg.font_pattern) {
            Ok(font) => font,
            Err(primary_err) => load_font("monospace").map_err(|_| primary_err)?,
        };
        let fonts = vec![regular];
        let bold_pattern = font_variant_pattern(&cfg.font_pattern, Some("bold"), false);
        let italic_pattern = font_variant_pattern(&cfg.font_pattern, None, true);
        let bold_italic_pattern = font_variant_pattern(&cfg.font_pattern, Some("bold"), true);
        let scale = PxScale::from(cfg.font_size);
        let (cell_w, cell_h, baseline) =
            compute_metrics(&fonts[0].font, scale, cfg.line_height, cfg.letter_spacing);

        Ok(Self {
            fonts,
            bold_font: None,
            italic_font: None,
            bold_italic_font: None,
            bold_custom: cfg.font_bold.clone(),
            italic_custom: cfg.font_italic.clone(),
            bold_italic_custom: cfg.font_bold_italic.clone(),
            bold_pattern,
            italic_pattern,
            bold_italic_pattern,
            bold_loaded: false,
            italic_loaded: false,
            bold_italic_loaded: false,
            fallback_count: 0,
            scale,
            scale_factor: 1.0,
            font_size: cfg.font_size,
            initial_font_size: cfg.font_size,
            font_fallbacks: cfg.font_fallbacks.clone(),
            line_height: cfg.line_height,
            letter_spacing: cfg.letter_spacing,
            pad_top: cfg.padding_top,
            pad_bottom: cfg.padding_bottom,
            pad_left: cfg.padding_left,
            pad_right: cfg.padding_right,
            opacity: cfg.opacity,
            cursor_blink_visible: true,
            cell_w,
            cell_h,
            baseline,
            glyphs: Vec::new(),
            glyph_index: HashMap::new(),
            resolved: HashMap::new(),
            fast: vec![FastSlot::default(); FAST_SIZE],
            arena: Vec::new(),
        })
    }

    pub fn cell_w_logical(&self) -> f64 {
        self.cell_w as f64 / self.scale_factor as f64
    }

    pub fn cell_h_logical(&self) -> f64 {
        self.cell_h as f64 / self.scale_factor as f64
    }

    pub fn pad_left_logical(&self) -> f64 {
        self.pad_left as f64
    }

    pub fn pad_right_logical(&self) -> f64 {
        self.pad_right as f64
    }

    pub fn pad_top_logical(&self) -> f64 {
        self.pad_top as f64
    }

    pub fn pad_bottom_logical(&self) -> f64 {
        self.pad_bottom as f64
    }

    pub fn pad_left_px(&self) -> usize {
        (self.pad_left * self.scale_factor).round().max(0.0) as usize
    }

    pub fn pad_right_px(&self) -> usize {
        (self.pad_right * self.scale_factor).round().max(0.0) as usize
    }

    pub fn pad_top_px(&self) -> usize {
        (self.pad_top * self.scale_factor).round().max(0.0) as usize
    }

    pub fn pad_bottom_px(&self) -> usize {
        (self.pad_bottom * self.scale_factor).round().max(0.0) as usize
    }

    pub fn opacity(&self) -> f32 {
        self.opacity
    }

    pub fn set_cursor_blink_visible(&mut self, visible: bool) {
        self.cursor_blink_visible = visible;
    }

    pub fn release_font_pages(&self) {
        for entry in &self.fonts {
            entry._data.release_pages();
        }
    }

    pub fn apply_alpha_rows(&self, buf: &mut [u32], width: usize, y0: usize, y1: usize) {
        let a = (self.opacity * 255.0).round() as u32;
        if a >= 255 || width == 0 {
            return;
        }
        let a = a.max(1);
        let start = (y0.saturating_mul(width)).min(buf.len());
        let end = (y1.saturating_mul(width)).min(buf.len());
        for px in &mut buf[start..end] {
            let c = *px;
            if (c >> 24) != 0 {
                continue;
            }
            let r = (((c >> 16) & 0xff) * a) / 255;
            let g = (((c >> 8) & 0xff) * a) / 255;
            let b = ((c & 0xff) * a) / 255;
            *px = (a << 24) | (r << 16) | (g << 8) | b;
        }
    }

    pub fn set_font_size(&mut self, size: f32) -> bool {
        let size = size.clamp(6.0, 48.0);
        if (size - self.font_size).abs() < 0.01 {
            return false;
        }
        self.font_size = size;
        self.recalc();
        true
    }

    pub fn zoom(&mut self, dir: i8) -> bool {
        let next = if dir == 0 {
            self.initial_font_size
        } else {
            self.font_size + dir as f32
        };
        self.set_font_size(next)
    }

    pub fn set_output_scale(&mut self, scale: f64) -> bool {
        let s = (scale as f32).clamp(0.25, 4.0);
        if (s - self.scale_factor).abs() < 0.0005 {
            return false;
        }
        self.scale_factor = s;
        self.recalc();
        true
    }

    fn recalc(&mut self) {
        self.scale = PxScale::from(self.font_size * self.scale_factor);
        let spacing = self.letter_spacing * self.scale_factor;
        let (cw, ch, baseline) =
            compute_metrics(&self.fonts[0].font, self.scale, self.line_height, spacing);
        self.cell_w = cw;
        self.cell_h = ch;
        self.baseline = baseline;
        self.clear_glyph_cache();
        self.resolved.clear();
    }

    fn clear_glyph_cache(&mut self) {
        self.glyphs.clear();
        self.glyph_index.clear();
        self.fast.fill(FastSlot::default());
        crate::util::clear_release(&mut self.arena, GLYPH_ARENA_RETAIN);
    }

    fn load_fallback(&mut self, ch: char) -> Option<usize> {
        if self.fallback_count >= MAX_FALLBACK_FONTS {
            return None;
        }
        let hex = format!("{:x}", ch as u32);
        let fallbacks = self.font_fallbacks.clone();
        for base in fallbacks {
            let pattern = format!("{base}:charset={hex}:color=false");
            let Ok(entry) = load_font(&pattern) else {
                continue;
            };
            if self
                .fonts
                .iter()
                .any(|f| f.path == entry.path && f.index == entry.index)
            {
                continue;
            }
            let id = entry.font.glyph_id(ch);
            if id.0 == 0 {
                continue;
            }
            let glyph = id.with_scale_and_position(self.scale, point(0.0, 0.0));
            if entry.font.outline_glyph(glyph).is_none() {
                continue;
            }
            self.fonts.push(entry);
            self.fallback_count += 1;
            return Some(self.fonts.len() - 1);
        }
        None
    }

    fn ensure_bold(&mut self) {
        if self.bold_loaded {
            return;
        }
        self.bold_loaded = true;
        let pattern = self.bold_pattern.clone();
        self.bold_font = add_variant_or(&mut self.fonts, self.bold_custom.as_deref(), &pattern);
    }

    fn ensure_italic(&mut self) {
        if self.italic_loaded {
            return;
        }
        self.italic_loaded = true;
        let pattern = self.italic_pattern.clone();
        self.italic_font = add_variant_or(&mut self.fonts, self.italic_custom.as_deref(), &pattern);
    }

    fn ensure_bold_italic(&mut self) {
        if self.bold_italic_loaded {
            return;
        }
        self.bold_italic_loaded = true;
        let pattern = self.bold_italic_pattern.clone();
        self.bold_italic_font = add_variant_or(
            &mut self.fonts,
            self.bold_italic_custom.as_deref(),
            &pattern,
        );
    }

    fn resolve(&mut self, ch: char, style: u8) -> (u16, u16) {
        if let Some(&v) = self.resolved.get(&(ch, style)) {
            return v;
        }
        match style {
            1 => self.ensure_bold(),
            2 => self.ensure_italic(),
            3 => {
                self.ensure_bold_italic();
                self.ensure_italic();
                self.ensure_bold();
            }
            _ => {}
        }
        let mut found: Option<(usize, GlyphId)> = None;
        let candidates = match style {
            3 => [self.bold_italic_font, self.italic_font, self.bold_font],
            2 => [self.italic_font, None, None],
            1 => [self.bold_font, None, None],
            _ => [None, None, None],
        };
        for fi in candidates.into_iter().flatten() {
            let id = self.fonts[fi].font.glyph_id(ch);
            if id.0 != 0 {
                found = Some((fi, id));
                break;
            }
        }
        if found.is_none() {
            let id = self.fonts[0].font.glyph_id(ch);
            if id.0 != 0 {
                found = Some((0, id));
            }
        }
        if found.is_none() {
            for (i, entry) in self.fonts.iter().enumerate().skip(1) {
                let id = entry.font.glyph_id(ch);
                if id.0 != 0 {
                    found = Some((i, id));
                    break;
                }
            }
        }
        if found.is_none() {
            if let Some(i) = self.load_fallback(ch) {
                let id = self.fonts[i].font.glyph_id(ch);
                if id.0 != 0 {
                    found = Some((i, id));
                }
            }
        }
        let (fi, gid) = match found {
            Some((fi, id)) => (fi as u16, id.0),
            None => (0, self.fonts[0].font.glyph_id(ch).0),
        };
        let v = (fi, gid);
        if self.resolved.len() >= MAX_RESOLVED {
            self.resolved.clear();
        }
        self.resolved.insert((ch, style), v);
        v
    }

    fn glyph_index(&mut self, ch: char, style: u8) -> Option<usize> {
        let slot_i = ((ch as usize) * 4 + style as usize) & (FAST_SIZE - 1);
        let slot = self.fast[slot_i];
        let ch_u32 = ch as u32;
        if slot.valid && slot.ch == ch_u32 && slot.style == style {
            return Some(slot.idx as usize);
        }
        let (fi, gid) = self.resolve(ch, style);
        let key = (fi, gid);
        if let Some(&idx) = self.glyph_index.get(&key) {
            self.fast[slot_i] = FastSlot {
                ch: ch_u32,
                style,
                idx: idx as u32,
                valid: true,
            };
            return Some(idx);
        }
        if self.glyphs.len() >= MAX_GLYPHS || self.arena.len() >= MAX_GLYPH_ARENA {
            self.clear_glyph_cache();
        }
        let cg = {
            let font = &self.fonts[fi as usize].font;
            rasterize(font, GlyphId(gid), self.scale, &mut self.arena)
        };
        let idx = self.glyphs.len();
        self.glyphs.push(cg);
        self.glyph_index.insert(key, idx);
        self.fast[slot_i] = FastSlot {
            ch: ch_u32,
            style,
            idx: idx as u32,
            valid: true,
        };
        Some(idx)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_char(
        &mut self,
        buf: &mut [u32],
        width: usize,
        height: usize,
        ch: char,
        style: u8,
        x: i32,
        baseline_y: i32,
        color: u32,
    ) {
        if let Some(gi) = self.glyph_index(ch, style) {
            let g = self.glyphs[gi];
            if g.width > 0 && g.height > 0 {
                let start = g.offset;
                let end = start + g.width * g.height;
                if end <= self.arena.len() {
                    draw_glyph(
                        buf,
                        width,
                        height,
                        x + g.left,
                        baseline_y + g.top,
                        &self.arena[start..end],
                        g.width,
                        g.height,
                        color,
                    );
                }
            }
        }
    }

    pub fn render_row(
        &mut self,
        term: &Terminal,
        buf: &mut [u32],
        width: usize,
        height: usize,
        row: usize,
    ) {
        if width == 0 || height == 0 || buf.len() < width * height {
            return;
        }
        let cw = self.cell_w;
        let chh = self.cell_h;
        let baseline = self.baseline;
        if cw == 0 || chh == 0 {
            return;
        }
        let pad_l = self.pad_left_px();
        let pad_t = self.pad_top_px();
        let y0 = pad_t + row.saturating_mul(chh);
        if y0 >= height {
            return;
        }
        let y1 = (y0 + chh).min(height);
        let theme = term.theme();
        let theme_fg = theme.fg;
        let theme_bg = theme.bg;
        let theme_cursor = theme.cursor;
        let sel_bg = theme.selection_bg;
        let sel_fg = theme.selection_fg;
        let bg_alpha = if self.opacity < 0.999 { 0 } else { 0xff00_0000 };
        let default_bg = bg_alpha | theme_bg;
        buf[y0 * width..y1 * width].fill(default_bg);

        let rows = term.rows();
        let cols = term.cols();
        if row >= rows {
            return;
        }
        let sel_range = term.selection_row_range(row);
        let search_spans = term.search_row_matches(row);
        let mut search_i = 0usize;
        if let Some(line) = term.visible_line(row) {
            for col in 0..cols.min(line.len()) {
                let x = pad_l + col * cw;
                if x >= width {
                    break;
                }
                let cell = line[col];
                let flags = cell.flags();
                let selected = sel_range.is_some_and(|(a, b)| col >= a && col <= b);
                while search_i < search_spans.len() && search_spans[search_i].end < col {
                    search_i += 1;
                }
                let search_hit = !selected
                    && search_i < search_spans.len()
                    && col >= search_spans[search_i].start;
                if selected == false
                    && !search_hit
                    && flags == 0
                    && cell.ch == ' '
                    && cell.bg() == theme_bg
                {
                    continue;
                }
                let reverse = flags & FLAG_REVERSE != 0;
                let (mut fg, mut bg) = if reverse {
                    (cell.bg(), cell.fg)
                } else {
                    (cell.fg, cell.bg())
                };
                if selected {
                    fg = sel_fg;
                    bg = sel_bg;
                } else if search_hit {
                    fg = SEARCH_FG;
                    bg = SEARCH_BG;
                }
                if flags & FLAG_DIM != 0 && !selected && !search_hit {
                    fg = dim_color(fg, bg);
                }
                if bg != theme_bg {
                    fill_rect(buf, width, height, x as i32, y0 as i32, cw, chh, bg);
                }
                if cell.ch == '\0' {
                    continue;
                }
                let hidden = flags & FLAG_HIDDEN != 0;
                if !hidden && cell.ch != ' ' {
                    let mut style = 0u8;
                    if flags & FLAG_BOLD != 0 {
                        style |= 1;
                    }
                    if flags & FLAG_ITALIC != 0 {
                        style |= 2;
                    }
                    self.draw_char(
                        buf,
                        width,
                        height,
                        cell.ch,
                        style,
                        x as i32,
                        y0 as i32 + baseline,
                        fg,
                    );
                }
                if flags & FLAG_UNDERLINE != 0 && !hidden {
                    let uy = y0 as i32 + chh as i32 - 1;
                    fill_rect(buf, width, height, x as i32, uy, cw, 1, fg);
                }
                if flags & FLAG_STRIKE != 0 && !hidden {
                    let sy = y0 as i32 + (chh as i32) / 2;
                    fill_rect(buf, width, height, x as i32, sy, cw, 1, fg);
                }
            }
        }

        let preedit = term.preedit();
        if !preedit.is_empty() {
            let (cr, mut col) = term.cursor();
            let mut prow = cr;
            for ch in preedit.chars() {
                let w = UnicodeWidthChar::width(ch).unwrap_or(0);
                if w == 0 {
                    continue;
                }
                if col + w > cols {
                    col = 0;
                    prow += 1;
                    if prow >= rows {
                        break;
                    }
                }
                if prow == row {
                    let x = pad_l + col * cw;
                    let y = pad_t + prow * chh;
                    if x < width && y < height {
                        fill_rect(
                            buf,
                            width,
                            height,
                            x as i32,
                            y as i32,
                            w * cw,
                            chh,
                            theme_bg,
                        );
                        self.draw_char(
                            buf,
                            width,
                            height,
                            ch,
                            0,
                            x as i32,
                            y as i32 + baseline,
                            theme_fg,
                        );
                        fill_rect(
                            buf,
                            width,
                            height,
                            x as i32,
                            y as i32 + chh as i32 - 1,
                            w * cw,
                            1,
                            theme_fg,
                        );
                    }
                }
                col += w;
            }
        }

        if preedit.is_empty() && term.cursor_visible() && self.cursor_blink_visible {
            let (cr, cc) = term.cursor();
            let shape = term.cursor_shape();
            if cr == row && cr < rows && cc < cols && shape != CursorShape::Hidden {
                let x = pad_l + cc * cw;
                let y = pad_t + cr * chh;
                if x < width && y < height {
                    let cursor_bg = 0xff00_0000 | theme_cursor;
                    match shape {
                        CursorShape::Block => {
                            fill_rect(buf, width, height, x as i32, y as i32, cw, chh, cursor_bg);
                            if let Some(line) = term.visible_line(cr) {
                                if let Some(cell) = line.get(cc) {
                                    if cell.ch != ' ' && cell.ch != '\0' {
                                        let f = cell.flags();
                                        let mut style = 0u8;
                                        if f & FLAG_BOLD != 0 {
                                            style |= 1;
                                        }
                                        if f & FLAG_ITALIC != 0 {
                                            style |= 2;
                                        }
                                        self.draw_char(
                                            buf,
                                            width,
                                            height,
                                            cell.ch,
                                            style,
                                            x as i32,
                                            y as i32 + baseline,
                                            cell.bg(),
                                        );
                                    }
                                }
                            }
                        }
                        CursorShape::Underline => {
                            let bh = (chh / 8).clamp(1, 3);
                            fill_rect(
                                buf,
                                width,
                                height,
                                x as i32,
                                (y + chh - bh) as i32,
                                cw,
                                bh,
                                cursor_bg,
                            );
                        }
                        CursorShape::Beam => {
                            let bw = (cw / 8).clamp(1, 3);
                            fill_rect(buf, width, height, x as i32, y as i32, bw, chh, cursor_bg);
                        }
                        CursorShape::HollowBlock => {
                            let bw = (cw / 10).clamp(1, 2);
                            let bh = (chh / 10).clamp(1, 2);
                            fill_rect(buf, width, height, x as i32, y as i32, cw, bh, cursor_bg);
                            fill_rect(
                                buf,
                                width,
                                height,
                                x as i32,
                                (y + chh - bh) as i32,
                                cw,
                                bh,
                                cursor_bg,
                            );
                            fill_rect(buf, width, height, x as i32, y as i32, bw, chh, cursor_bg);
                            fill_rect(
                                buf,
                                width,
                                height,
                                (x + cw - bw) as i32,
                                y as i32,
                                bw,
                                chh,
                                cursor_bg,
                            );
                        }
                        CursorShape::Hidden => {}
                    }
                }
            }
        }

        if row == rows.saturating_sub(1) && term.search_active() {
            let query = term.search_query();
            let (cur, total) = term.search_counts();
            let status = if query.is_empty() {
                String::new()
            } else if total == 0 {
                " [no match]".to_string()
            } else {
                format!(" [{}/{}]", cur, total)
            };
            let text = format!("/{}{}", query, status);
            let y = pad_t + row * chh;
            let overlay_bg = 0xff00_0000 | OVERLAY_BG;
            let overlay_fg = 0xff00_0000 | theme_fg;
            let mut col = 0usize;
            for ch in text.chars() {
                let w = UnicodeWidthChar::width(ch).unwrap_or(1).max(1);
                if col + w > cols {
                    break;
                }
                let x = pad_l + col * cw;
                fill_rect(
                    buf,
                    width,
                    height,
                    x as i32,
                    y as i32,
                    w * cw,
                    chh,
                    overlay_bg,
                );
                if ch != ' ' {
                    self.draw_char(
                        buf,
                        width,
                        height,
                        ch,
                        0,
                        x as i32,
                        y as i32 + baseline,
                        overlay_fg,
                    );
                }
                col += w;
            }
        }

        let (view_offset, scrollback) = term.scroll_offset();
        if view_offset > 0 && scrollback > 0 && width > 16 {
            let sbw = ((self.scale_factor * 3.0).round() as usize).clamp(2, 6);
            let track = height as f64;
            let total = (scrollback + rows) as f64;
            let thumb_h = (track * (rows as f64 / total))
                .max((chh as f64) * 0.6)
                .min(track);
            let frac = (scrollback - view_offset) as f64 / scrollback as f64;
            let thumb_y = frac * (track - thumb_h);
            let top = thumb_y.max(y0 as f64);
            let bottom = (thumb_y + thumb_h).min(y1 as f64);
            if bottom > top && width >= sbw {
                let h = (bottom - top).ceil().max(1.0) as usize;
                fill_rect(
                    buf,
                    width,
                    height,
                    (width - sbw) as i32,
                    top.round() as i32,
                    sbw,
                    h,
                    sel_bg,
                );
            }
        }

        if term.bell_active() {
            for px in &mut buf[y0 * width..y1 * width] {
                *px ^= 0x00ff_ffff;
            }
        }
    }

    pub fn render_images(
        &mut self,
        term: &Terminal,
        buf: &mut [u32],
        width: usize,
        height: usize,
        y_min: usize,
        y_max: usize,
    ) {
        if width == 0 || height == 0 || buf.len() < width * height {
            return;
        }
        let gfx = term.graphics();
        if !gfx.has_placements() || self.cell_w == 0 || self.cell_h == 0 {
            return;
        }
        let y_min = y_min.min(height);
        let y_max = y_max.min(height);
        if y_min >= y_max {
            return;
        }
        let cw = self.cell_w as i64;
        let chh = self.cell_h as i64;
        let pad_l = self.pad_left_px() as i64;
        let pad_t = self.pad_top_px() as i64;
        struct DrawImg<'a> {
            p: &'a Placement,
            img: &'a Image,
            x: i64,
            y: i64,
            w: i64,
            h: i64,
        }
        let mut items: Vec<DrawImg<'_>> = Vec::with_capacity(gfx.placements.len());
        for p in &gfx.placements {
            let Some(view_row) = term.placement_view_row(p) else {
                continue;
            };
            let Some(img) = gfx.image(p.image_id) else {
                continue;
            };
            let iw = img.width as i64;
            let ih = img.height as i64;
            if iw <= 0 || ih <= 0 || img.pixels.len() < (iw as usize) * (ih as usize) {
                continue;
            }
            let (dw, dh) = match (p.cols, p.rows) {
                (Some(cols), Some(rows)) => {
                    let box_w = cols.max(1) as i64 * cw;
                    let box_h = rows.max(1) as i64 * chh;
                    if box_w.saturating_mul(ih) <= box_h.saturating_mul(iw) {
                        (box_w, (box_w.saturating_mul(ih) / iw).max(1))
                    } else {
                        ((box_h.saturating_mul(iw) / ih).max(1), box_h)
                    }
                }
                (Some(cols), None) => {
                    let bw = cols.max(1) as i64 * cw;
                    (bw, (bw.saturating_mul(ih) / iw).max(1))
                }
                (None, Some(rows)) => {
                    let bh = rows.max(1) as i64 * chh;
                    ((bh.saturating_mul(iw) / ih).max(1), bh)
                }
                (None, None) => (iw, ih),
            };
            let x = pad_l + p.col as i64 * cw + p.x_off as i64;
            let y = pad_t + view_row.saturating_mul(chh) + p.y_off as i64;
            if x + dw <= 0 || x >= width as i64 || y + dh <= y_min as i64 || y >= y_max as i64 {
                continue;
            }
            items.push(DrawImg { p, img, x, y, w: dw, h: dh });
        }
        items.sort_by_key(|d| d.p.z);
        for d in items {
            blit_image(buf, width, d.img, d.x, d.y, d.w, d.h, y_min, y_max);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn blit_image(
    buf: &mut [u32],
    width: usize,
    img: &Image,
    x: i64,
    y: i64,
    dw: i64,
    dh: i64,
    y_min: usize,
    y_max: usize,
) {
    if dw <= 0 || dh <= 0 {
        return;
    }
    let iw = img.width as i64;
    let ih = img.height as i64;
    let dx0 = x.max(0);
    let dx1 = (x.saturating_add(dw)).min(width as i64);
    let dy0 = y.max(y_min as i64);
    let dy1 = (y.saturating_add(dh)).min(y_max as i64);
    if dx0 >= dx1 || dy0 >= dy1 {
        return;
    }
    let iw_u = iw as u128;
    let ih_u = ih as u128;
    let dw_u = dw as u128;
    let dh_u = dh as u128;
    let start_x = (dx0 - x) as u128;
    let start_y = (dy0 - y) as u128;
    let sx_start = (start_x * iw_u / dw_u) as usize;
    let sx_rem_start = (start_x * iw_u) % dw_u;
    let mut sy = (start_y * ih_u / dh_u) as usize;
    let mut sy_rem = (start_y * ih_u) % dh_u;
    let step_x = iw_u / dw_u;
    let frac_x = iw_u % dw_u;
    let step_y = ih_u / dh_u;
    let frac_y = ih_u % dh_u;
    let max_x = iw as usize;
    let max_y = ih as usize;
    for py in dy0..dy1 {
        if sy >= max_y {
            break;
        }
        let src_row = &img.pixels[sy * max_x..(sy + 1) * max_x];
        let dst_row = &mut buf[py as usize * width..(py as usize + 1) * width];
        let mut sx = sx_start;
        let mut sx_rem = sx_rem_start;
        for px in dx0..dx1 {
            if sx >= max_x {
                break;
            }
            let src = src_row[sx];
            let a = src >> 24;
            if a != 0 {
                let dst = &mut dst_row[px as usize];
                *dst = blend_pixel(*dst, src & 0x00ff_ffff, a);
            }
            sx += step_x as usize;
            sx_rem += frac_x;
            if sx_rem >= dw_u {
                sx_rem -= dw_u;
                sx += 1;
            }
        }
        sy += step_y as usize;
        sy_rem += frac_y;
        if sy_rem >= dh_u {
            sy_rem -= dh_u;
            sy += 1;
        }
    }
}

fn add_variant_or(
    fonts: &mut Vec<FontEntry>,
    custom: Option<&str>,
    fallback: &str,
) -> Option<usize> {
    if let Some(pat) = custom {
        if let Some(idx) = add_variant(fonts, pat) {
            return Some(idx);
        }
    }
    add_variant(fonts, fallback)
}

fn add_variant(fonts: &mut Vec<FontEntry>, pattern: &str) -> Option<usize> {
    let entry = load_font(pattern).ok()?;
    if fonts
        .iter()
        .any(|f| f.path == entry.path && f.index == entry.index)
    {
        return None;
    }
    fonts.push(entry);
    Some(fonts.len() - 1)
}

fn dim_color(fg: u32, bg: u32) -> u32 {
    let f = |shift: u32| -> u32 { (((fg >> shift) & 0xff) + ((bg >> shift) & 0xff)) / 2 };
    (f(16) << 16) | (f(8) << 8) | f(0)
}

fn load_font(pattern: &str) -> Result<FontEntry, String> {
    let out = std::process::Command::new("fc-match")
        .args(["-f", "%{file}\t%{index}", pattern])
        .output()
        .map_err(|e| format!("fc-match: {e}"))?;
    if !out.status.success() {
        return Err(format!("fc-match failed for {pattern}"));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut parts = text.trim().splitn(2, '\t');
    let path = parts
        .next()
        .filter(|p| !p.is_empty())
        .ok_or("fc-match returned no file")?
        .to_string();
    let index = parts
        .next()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);
    let file = std::fs::File::open(&path).map_err(|e| format!("open {path}: {e}"))?;
    let len = file
        .metadata()
        .map_err(|e| format!("stat {path}: {e}"))?
        .len() as usize;
    if len == 0 {
        return Err(format!("empty font {path}"));
    }
    let ptr = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            len,
            libc::PROT_READ,
            libc::MAP_PRIVATE,
            std::os::fd::AsRawFd::as_raw_fd(&file),
            0,
        )
    };
    if ptr == libc::MAP_FAILED {
        return Err(format!("mmap {path}: {}", std::io::Error::last_os_error()));
    }
    let data = FontMapping {
        ptr: ptr as *mut u8,
        len,
    };
    let slice: &'static [u8] = unsafe { std::slice::from_raw_parts(data.ptr, len) };
    let font = FontRef::try_from_slice_and_index(slice, index)
        .map_err(|_| format!("invalid font {path}"))?;
    Ok(FontEntry {
        font,
        _data: data,
        path,
        index,
    })
}

fn rasterize<F: Font>(font: &F, id: GlyphId, scale: PxScale, arena: &mut Vec<u8>) -> CachedGlyph {
    let glyph = id.with_scale_and_position(scale, point(0.0, 0.0));
    let Some(outlined) = font.outline_glyph(glyph) else {
        return CachedGlyph {
            left: 0,
            top: 0,
            width: 0,
            height: 0,
            offset: 0,
        };
    };
    let bounds = outlined.px_bounds();
    let width = bounds.width() as usize;
    let height = bounds.height() as usize;
    let offset = arena.len();
    if width > 0 && height > 0 {
        arena.resize(offset + width * height, 0);
        let slice = &mut arena[offset..offset + width * height];
        outlined.draw(|x, y, coverage| {
            let idx = y as usize * width + x as usize;
            if idx < slice.len() {
                slice[idx] = (coverage.clamp(0.0, 1.0) * 255.0) as u8;
            }
        });
    }
    CachedGlyph {
        left: bounds.min.x as i32,
        top: bounds.min.y as i32,
        width,
        height,
        offset,
    }
}

#[inline]
fn blend_pixel(dst: u32, src: u32, alpha: u32) -> u32 {
    if alpha == 0 {
        return dst;
    }
    if alpha >= 255 {
        return 0xff00_0000 | src;
    }
    let inv = 255 - alpha;
    let r = (((src >> 16) & 0xff) * alpha + ((dst >> 16) & 0xff) * inv) / 255;
    let g = (((src >> 8) & 0xff) * alpha + ((dst >> 8) & 0xff) * inv) / 255;
    let b = ((src & 0xff) * alpha + (dst & 0xff) * inv) / 255;
    0xff00_0000 | (r << 16) | (g << 8) | b
}

#[allow(clippy::too_many_arguments)]
fn draw_glyph(
    buf: &mut [u32],
    buf_w: usize,
    buf_h: usize,
    x: i32,
    y: i32,
    bitmap: &[u8],
    gw: usize,
    gh: usize,
    color: u32,
) {
    if gw == 0 || gh == 0 || bitmap.len() < gw * gh {
        return;
    }
    let y0 = y.max(0) as usize;
    let y1 = (y as i64 + gh as i64).clamp(0, buf_h as i64) as usize;
    let x0 = x.max(0) as usize;
    let x1 = (x as i64 + gw as i64).clamp(0, buf_w as i64) as usize;
    if y0 >= y1 || x0 >= x1 {
        return;
    }
    let gx0 = (x0 as i64 - x as i64) as usize;
    let gy0 = (y0 as i64 - y as i64) as usize;
    let width = x1 - x0;
    for py in y0..y1 {
        let gy = gy0 + (py - y0);
        let g_row = gy * gw + gx0;
        let bitmap_row = &bitmap[g_row..g_row + width];
        let row_off = py * buf_w + x0;
        let dst_row = &mut buf[row_off..row_off + width];
        for (dst, &alpha) in dst_row.iter_mut().zip(bitmap_row.iter()) {
            if alpha != 0 {
                *dst = blend_pixel(*dst, color, alpha as u32);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn fill_rect(
    buf: &mut [u32],
    buf_w: usize,
    buf_h: usize,
    x: i32,
    y: i32,
    w: usize,
    h: usize,
    color: u32,
) {
    let x0 = x.max(0) as usize;
    let y0 = y.max(0) as usize;
    let x1 = ((x + w as i32).min(buf_w as i32)).max(0) as usize;
    let y1 = ((y + h as i32).min(buf_h as i32)).max(0) as usize;
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let color = 0xff00_0000 | (color & 0x00ff_ffff);
    for py in y0..y1 {
        let row = &mut buf[py * buf_w..py * buf_w + buf_w];
        row[x0..x1].fill(color);
    }
}

#[cfg(test)]
mod tests {
    use super::{cell_metrics, font_variant_pattern};

    #[test]
    fn cell_metrics_match_foot_density() {
        // JetBrains Mono di font_size 20: advance 9.09, ascent 15.45, descent -4.55.
        let (w, h, baseline) = cell_metrics(9.09, 15.45, -4.55, 0.0, 1.0, 0.0);
        assert_eq!((w, h, baseline), (9, 21, 16));
        assert_eq!(cell_metrics(9.0, 15.0, -4.5, 0.0, 1.2, 0.0).1, 24);
        assert_eq!(cell_metrics(9.0, 15.0, -4.5, 0.0, 1.0, 2.0).0, 11);
        assert_eq!(cell_metrics(0.1, 15.0, -4.5, 0.0, 1.0, 0.0).0, 1);
    }

    #[test]
    fn variant_pattern_overrides_weight_and_slant() {
        let base = "JetBrainsMono Nerd Font Mono:weight=medium";
        assert_eq!(
            font_variant_pattern(base, Some("bold"), false),
            "JetBrainsMono Nerd Font Mono:weight=bold"
        );
        assert_eq!(
            font_variant_pattern(base, None, true),
            "JetBrainsMono Nerd Font Mono:weight=medium:slant=italic"
        );
        assert_eq!(
            font_variant_pattern(base, Some("bold"), true),
            "JetBrainsMono Nerd Font Mono:weight=bold:slant=italic"
        );
        assert_eq!(
            font_variant_pattern("monospace", Some("bold"), false),
            "monospace:weight=bold"
        );
    }
}
