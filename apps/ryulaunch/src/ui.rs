use std::collections::{HashMap, HashSet};
use std::ffi::{c_char, c_int, c_void, CString};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::ptr;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;

use crate::config::Config;
use crate::desktop;
use crate::ffi::*;
use crate::model::State;
use crate::types::{category_glyph, App, ResultItem};

const PI: f64 = std::f64::consts::PI;

const FOOTER_HINTS: &str =
    "↑↓ pilih  ·  Enter buka  ·  Tab kategori  ·  Ctrl+D favorit  ·  Esc tutup";
const FOOTER_HINTS_DMENU: &str = "↑↓ pilih  ·  Enter pilih  ·  Esc batal";
const FOOTER_HINTS_DMENU_CATEGORIES: &str =
    "↑↓ pilih  ·  Enter pilih  ·  Tab kategori  ·  Esc batal";
const FOOTER_HINTS_GRID: &str = "←↑↓→ pilih  ·  Enter pilih  ·  Esc batal";

const GRID_CARD_W: i32 = 216;
const GRID_CARD_H: i32 = 154;
const GRID_THUMB_W: i32 = GRID_CARD_W - 8;
const GRID_THUMB_H: i32 = 117;
const GRID_GAP: i32 = 10;

#[derive(Clone, Copy, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    fn contains(&self, px: i32, py: i32) -> bool {
        self.w > 0
            && self.h > 0
            && px >= self.x
            && px < self.x + self.w
            && py >= self.y
            && py < self.y + self.h
    }
}

#[allow(dead_code)]
#[derive(Clone, Copy, Default)]
pub struct Metrics {
    pub width: i32,
    pub height: i32,
    pub pad_x: i32,
    pub pad_y: i32,
    pub char_w: i32,
    pub font_h: i32,
    pub small_h: i32,
    pub search_y: i32,
    pub search_h: i32,
    pub chips_y: i32,
    pub chips_h: i32,
    pub list_y: i32,
    pub row_h: i32,
    pub list_h: i32,
    pub footer_y: i32,
    pub footer_h: i32,
    pub icon_size: i32,
    pub card_w: i32,
    pub card_h: i32,
    pub thumb_h: i32,
    pub gap: i32,
    pub grid_cols: i32,
    pub grid_rows: i32,
}

pub struct Layout {
    pub metrics: Metrics,
    pub chips: [Rect; 12],
    chip_label_w: [i32; 12],
    chip_label_h: [i32; 12],
    chip_count: usize,
    prompt_w: i32,
    prompt_h: i32,
    hint_h: i32,
}

impl Default for Layout {
    fn default() -> Self {
        Layout {
            metrics: Metrics::default(),
            chips: [Rect::default(); 12],
            chip_label_w: [0; 12],
            chip_label_h: [0; 12],
            chip_count: 0,
            prompt_w: 0,
            prompt_h: 0,
            hint_h: 0,
        }
    }
}

#[derive(Clone, Copy)]
struct TextSize {
    w: i32,
    h: i32,
}

#[allow(dead_code)]
struct TextBox {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

#[derive(Clone, Copy)]
struct TextStyle {
    font: *mut PangoFontDescription,
    color: u32,
    max_w: i32,
    ellipsize: bool,
    bold: bool,
    mask: u64,
    mask_color: u32,
}

impl TextStyle {
    fn new(font: *mut PangoFontDescription, color: u32) -> TextStyle {
        TextStyle {
            font,
            color,
            max_w: 0,
            ellipsize: false,
            bold: false,
            mask: 0,
            mask_color: 0,
        }
    }

    fn bold_if(mut self, on: bool) -> TextStyle {
        self.bold = on;
        self
    }

    fn limited(mut self, max_w: i32, ellipsize: bool) -> TextStyle {
        self.max_w = max_w;
        self.ellipsize = ellipsize;
        self
    }

    fn masked(mut self, mask: u64, color: u32) -> TextStyle {
        self.mask = mask;
        self.mask_color = color;
        self
    }
}

struct IconSurface(*mut cairo_surface_t);
unsafe impl Send for IconSurface {}

struct IconRequest {
    id: String,
    app: App,
}

struct IconResult {
    id: String,
    surf: Option<IconSurface>,
}

struct IconLoader {
    tx: Option<Sender<IconRequest>>,
    rx: Receiver<IconResult>,
    wake_fd: Arc<OwnedFd>,
}

impl IconLoader {
    fn new(size: i32, radius: i32) -> Result<IconLoader, &'static str> {
        let raw = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
        if raw < 0 {
            return Err("EventFdFailed");
        }
        let wake_fd = Arc::new(unsafe { OwnedFd::from_raw_fd(raw) });
        let (tx, req_rx) = mpsc::channel::<IconRequest>();
        let (res_tx, rx) = mpsc::channel::<IconResult>();
        let worker_fd = wake_fd.clone();
        thread::Builder::new()
            .name("ryulaunch-icons".to_string())
            .spawn(move || {
                let wake = || {
                    let one: u64 = 1;
                    unsafe {
                        let _ = libc::write(
                            worker_fd.as_raw_fd(),
                            &one as *const u64 as *const c_void,
                            std::mem::size_of::<u64>(),
                        );
                    }
                };
                let load = |req: IconRequest| {
                    let mut app = req.app;
                    let surf = desktop::resolve_icon(&mut app)
                        .map(|p| p.to_string())
                        .and_then(|path| Renderer::load_icon_surface(&path, size, radius))
                        .map(IconSurface);
                    IconResult { id: req.id, surf }
                };
                while let Ok(first) = req_rx.recv() {
                    if res_tx.send(load(first)).is_err() {
                        break;
                    }
                    while let Ok(req) = req_rx.try_recv() {
                        if res_tx.send(load(req)).is_err() {
                            return;
                        }
                    }
                    wake();
                }
            })
            .map_err(|_| "IconThreadFailed")?;
        Ok(IconLoader {
            tx: Some(tx),
            rx,
            wake_fd,
        })
    }

    fn wake_fd(&self) -> c_int {
        self.wake_fd.as_raw_fd()
    }

    fn take_wakeup(&self) -> bool {
        let mut value: u64 = 0;
        let n = unsafe {
            libc::read(
                self.wake_fd.as_raw_fd(),
                &mut value as *mut u64 as *mut c_void,
                std::mem::size_of::<u64>(),
            )
        };
        n == std::mem::size_of::<u64>() as isize
    }
}

struct PreviewRequest {
    path: String,
}

struct PreviewResult {
    path: String,
    surf: Option<IconSurface>,
}

struct PreviewLoader {
    tx: Option<Sender<PreviewRequest>>,
    rx: Receiver<PreviewResult>,
    wake_fd: Arc<OwnedFd>,
}

impl PreviewLoader {
    fn new(width: i32, height: i32, radius: i32) -> Result<PreviewLoader, &'static str> {
        let raw = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
        if raw < 0 {
            return Err("EventFdFailed");
        }
        let wake_fd = Arc::new(unsafe { OwnedFd::from_raw_fd(raw) });
        let (tx, req_rx) = mpsc::channel::<PreviewRequest>();
        let (res_tx, rx) = mpsc::channel::<PreviewResult>();
        let worker_fd = wake_fd.clone();
        thread::Builder::new()
            .name("ryulaunch-previews".to_string())
            .spawn(move || {
                let wake = || {
                    let one: u64 = 1;
                    unsafe {
                        let _ = libc::write(
                            worker_fd.as_raw_fd(),
                            &one as *const u64 as *const c_void,
                            std::mem::size_of::<u64>(),
                        );
                    }
                };
                let load = |req: PreviewRequest| PreviewResult {
                    path: req.path.clone(),
                    surf: Renderer::load_preview_surface(&req.path, width, height, radius)
                        .map(IconSurface),
                };
                while let Ok(first) = req_rx.recv() {
                    if res_tx.send(load(first)).is_err() {
                        break;
                    }
                    while let Ok(req) = req_rx.try_recv() {
                        if res_tx.send(load(req)).is_err() {
                            return;
                        }
                    }
                    wake();
                }
            })
            .map_err(|_| "PreviewThreadFailed")?;
        Ok(PreviewLoader {
            tx: Some(tx),
            rx,
            wake_fd,
        })
    }

    fn wake_fd(&self) -> c_int {
        self.wake_fd.as_raw_fd()
    }

    fn take_wakeup(&self) -> bool {
        let mut value: u64 = 0;
        let n = unsafe {
            libc::read(
                self.wake_fd.as_raw_fd(),
                &mut value as *mut u64 as *mut c_void,
                std::mem::size_of::<u64>(),
            )
        };
        n == std::mem::size_of::<u64>() as isize
    }
}

pub struct Renderer {
    cfg: Config,
    dmenu: bool,
    font_base: *mut PangoFontDescription,
    font_small: *mut PangoFontDescription,
    font_chip: *mut PangoFontDescription,
    font_icon: *mut PangoFontDescription,
    measure_surface: *mut cairo_surface_t,
    measure_cr: *mut cairo_t,
    pango_ctx: *mut PangoContext,
    measure_layout: *mut PangoLayout,
    draw_layout: *mut PangoLayout,
    icons: HashMap<String, Option<*mut cairo_surface_t>>,
    pending_icons: HashSet<String>,
    icon_loader: IconLoader,
    previews: HashMap<String, Option<*mut cairo_surface_t>>,
    pending_previews: HashSet<String>,
    preview_loader: Option<PreviewLoader>,
    layout: Layout,
}

impl Renderer {
    fn footer_hints(&self) -> &'static str {
        if self.cfg.grid {
            return FOOTER_HINTS_GRID;
        }
        if self.cfg.categories_enabled {
            if self.dmenu {
                FOOTER_HINTS_DMENU_CATEGORIES
            } else {
                FOOTER_HINTS
            }
        } else {
            FOOTER_HINTS_DMENU
        }
    }

    pub fn new(cfg: Config, labels: &[String], dmenu: bool) -> Result<Renderer, &'static str> {
        if cfg.font.len() >= 256 {
            return Err("FontNameTooLong");
        }
        let font_c = CString::new(cfg.font.as_str()).map_err(|_| "FontNameTooLong")?;
        unsafe {
            let base = pango_font_description_from_string(font_c.as_ptr());
            if base.is_null() {
                return Err("FontInitFailed");
            }
            let mut base_size = pango_font_description_get_size(base);
            if base_size <= 0 {
                base_size = 12 * PANGO_SCALE;
                pango_font_description_set_size(base, base_size);
            }
            let base_abs = pango_font_description_get_size_is_absolute(base) != 0;

            let small = pango_font_description_copy(base);
            if small.is_null() {
                pango_font_description_free(base);
                return Err("FontInitFailed");
            }
            let small_size = (base_size as f32 * 0.86) as c_int;
            if base_abs {
                pango_font_description_set_absolute_size(small, small_size as f64);
            } else {
                pango_font_description_set_size(small, small_size);
            }

            let chip = pango_font_description_copy(small);
            if chip.is_null() {
                pango_font_description_free(small);
                pango_font_description_free(base);
                return Err("FontInitFailed");
            }
            pango_font_description_set_weight(chip, PANGO_WEIGHT_MEDIUM);

            let icon = pango_font_description_copy(base);
            if icon.is_null() {
                pango_font_description_free(chip);
                pango_font_description_free(small);
                pango_font_description_free(base);
                return Err("FontInitFailed");
            }
            let icon_size = (base_size as f32 * 1.55) as c_int;
            if base_abs {
                pango_font_description_set_absolute_size(icon, icon_size as f64);
            } else {
                pango_font_description_set_size(icon, icon_size);
            }

            let msurf = cairo_image_surface_create(CAIRO_FORMAT_ARGB32, 8, 8);
            if msurf.is_null() {
                pango_font_description_free(icon);
                pango_font_description_free(chip);
                pango_font_description_free(small);
                pango_font_description_free(base);
                return Err("CairoInitFailed");
            }
            let mcr = cairo_create(msurf);
            if mcr.is_null() {
                cairo_surface_destroy(msurf);
                pango_font_description_free(icon);
                pango_font_description_free(chip);
                pango_font_description_free(small);
                pango_font_description_free(base);
                return Err("CairoInitFailed");
            }
            let pctx = pango_cairo_create_context(mcr);
            if pctx.is_null() {
                cairo_destroy(mcr);
                cairo_surface_destroy(msurf);
                pango_font_description_free(icon);
                pango_font_description_free(chip);
                pango_font_description_free(small);
                pango_font_description_free(base);
                return Err("PangoInitFailed");
            }
            let mlayout = pango_layout_new(pctx);
            if mlayout.is_null() {
                g_object_unref(pctx as *mut c_void);
                cairo_destroy(mcr);
                cairo_surface_destroy(msurf);
                pango_font_description_free(icon);
                pango_font_description_free(chip);
                pango_font_description_free(small);
                pango_font_description_free(base);
                return Err("PangoInitFailed");
            }
            let dlayout = pango_layout_new(pctx);
            if dlayout.is_null() {
                g_object_unref(mlayout as *mut c_void);
                g_object_unref(pctx as *mut c_void);
                cairo_destroy(mcr);
                cairo_surface_destroy(msurf);
                pango_font_description_free(icon);
                pango_font_description_free(chip);
                pango_font_description_free(small);
                pango_font_description_free(base);
                return Err("PangoInitFailed");
            }

            let icon_radius = if cfg.radius > 0 { 7 } else { 0 };
            let icon_loader = match IconLoader::new(30, icon_radius) {
                Ok(loader) => loader,
                Err(e) => {
                    g_object_unref(dlayout as *mut c_void);
                    g_object_unref(mlayout as *mut c_void);
                    g_object_unref(pctx as *mut c_void);
                    cairo_destroy(mcr);
                    cairo_surface_destroy(msurf);
                    pango_font_description_free(icon);
                    pango_font_description_free(chip);
                    pango_font_description_free(small);
                    pango_font_description_free(base);
                    return Err(e);
                }
            };

            let preview_loader = if cfg.grid {
                let radius = if cfg.radius > 0 { 6 } else { 0 };
                match PreviewLoader::new(GRID_THUMB_W, GRID_THUMB_H, radius) {
                    Ok(loader) => Some(loader),
                    Err(e) => {
                        g_object_unref(dlayout as *mut c_void);
                        g_object_unref(mlayout as *mut c_void);
                        g_object_unref(pctx as *mut c_void);
                        cairo_destroy(mcr);
                        cairo_surface_destroy(msurf);
                        pango_font_description_free(icon);
                        pango_font_description_free(chip);
                        pango_font_description_free(small);
                        pango_font_description_free(base);
                        return Err(e);
                    }
                }
            } else {
                None
            };

            let mut r = Renderer {
                cfg,
                dmenu,
                font_base: base,
                font_small: small,
                font_chip: chip,
                font_icon: icon,
                measure_surface: msurf,
                measure_cr: mcr,
                pango_ctx: pctx,
                measure_layout: mlayout,
                draw_layout: dlayout,
                icons: HashMap::new(),
                pending_icons: HashSet::new(),
                icon_loader,
                previews: HashMap::new(),
                pending_previews: HashSet::new(),
                preview_loader,
                layout: Layout::default(),
            };
            r.layout = r.compute_layout(labels);
            Ok(r)
        }
    }

    fn measure_text(&self, text: &[u8], font: *mut PangoFontDescription) -> TextSize {
        if text.is_empty() {
            return TextSize { w: 0, h: 0 };
        }
        unsafe {
            let layout = self.measure_layout;
            pango_layout_set_font_description(layout, font);
            pango_layout_set_text(layout, text.as_ptr() as *const c_char, text.len() as c_int);
            pango_layout_set_single_paragraph_mode(layout, 1);
            let mut ink = PangoRectangle::default();
            let mut logical = PangoRectangle::default();
            pango_layout_get_pixel_extents(layout, &mut ink, &mut logical);
            TextSize {
                w: logical.width,
                h: logical.height,
            }
        }
    }

    fn compute_layout(&self, labels: &[String]) -> Layout {
        let font_h = self
            .measure_text(b"Ag", self.font_base)
            .h
            .max(16);
        let small_h = self
            .measure_text(b"Ag", self.font_small)
            .h
            .max(13);
        let char_w = (self.measure_text(b"MMMMMMMMMM", self.font_base).w / 10).max(6);

        let pad_x = self.cfg.horizontal_pad.max(12);
        let pad_y = self.cfg.vertical_pad.max(8);
        let grid_cols = self.cfg.grid_cols.clamp(1, 6) as i32;
        let grid_rows = self.cfg.grid_rows.clamp(1, 4) as i32;
        let min_w = if self.cfg.categories_enabled { 720 } else { 560 };
        let width_px = self.cfg.width_chars as i32 * char_w + 2 * pad_x;
        let panel_w = if self.cfg.grid {
            2 * pad_x + grid_cols * GRID_CARD_W + (grid_cols - 1) * GRID_GAP
        } else {
            width_px.clamp(min_w, 1480)
        };

        let search_h = font_h + 14;
        let chips_h = if self.cfg.categories_enabled && !self.cfg.grid {
            small_h + 12
        } else {
            0
        };
        let icon_size = 30;
        let row_h = if self.cfg.grid { GRID_CARD_H } else { 46 };
        let rows = if self.cfg.grid {
            grid_rows
        } else {
            self.cfg.lines.max(1) as i32
        };
        let list_h = if self.cfg.grid {
            rows * GRID_CARD_H + (rows - 1) * GRID_GAP
        } else {
            row_h * rows
        };
        let footer_h = small_h + 10;

        let search_y = pad_y;
        let chips_y = search_y + search_h + 7;
        let list_y = if self.cfg.categories_enabled {
            chips_y + chips_h + 6
        } else {
            search_y + search_h + 9
        };
        let footer_y = list_y + list_h + 5;
        let panel_h = footer_y + footer_h + pad_y - 4;
        let prompt_sz = self.measure_text(self.cfg.prompt.as_bytes(), self.font_base);
        let hint_sz = self.measure_text(self.footer_hints().as_bytes(), self.font_small);

        let metrics = Metrics {
            width: panel_w,
            height: panel_h,
            pad_x,
            pad_y,
            char_w,
            font_h,
            small_h,
            search_y,
            search_h,
            chips_y,
            chips_h,
            list_y,
            row_h,
            list_h,
            footer_y,
            footer_h,
            icon_size,
            card_w: GRID_CARD_W,
            card_h: GRID_CARD_H,
            thumb_h: GRID_THUMB_H,
            gap: GRID_GAP,
            grid_cols,
            grid_rows,
        };

        let mut layout = Layout {
            metrics,
            prompt_w: prompt_sz.w,
            prompt_h: prompt_sz.h,
            hint_h: hint_sz.h,
            ..Layout::default()
        };
        if !self.cfg.categories_enabled || self.cfg.grid {
            return layout;
        }

        let avail = panel_w - 2 * pad_x;
        let count = labels.len().min(12);
        for (i, label) in labels.iter().take(count).enumerate() {
            let sz = self.measure_text(label.as_bytes(), self.font_chip);
            layout.chip_label_w[i] = sz.w;
            layout.chip_label_h[i] = sz.h;
        }
        let calc_total = |cp: i32, g: i32| -> i32 {
            let mut t = 0;
            for i in 0..count {
                t += layout.chip_label_w[i] + 2 * cp;
                if i + 1 < count {
                    t += g;
                }
            }
            t
        };
        let mut chip_pad = 9;
        let mut gap = 6;
        if calc_total(chip_pad, gap) > avail {
            chip_pad = 6;
            gap = 3;
        }
        let mut x = pad_x;
        layout.chip_count = count;
        for i in 0..count {
            let w = layout.chip_label_w[i] + 2 * chip_pad;
            if x + w <= panel_w - pad_x {
                layout.chips[i] = Rect {
                    x,
                    y: chips_y,
                    w,
                    h: chips_h,
                };
                x += w + gap;
            } else {
                layout.chips[i] = Rect::default();
            }
        }
        layout
    }

    pub fn width(&self) -> i32 {
        self.layout.metrics.width
    }

    pub fn height(&self) -> i32 {
        self.layout.metrics.height
    }

    pub fn chip_at(&self, px: i32, py: i32) -> Option<usize> {
        for (i, rect) in self.layout.chips[..self.layout.chip_count].iter().enumerate() {
            if rect.contains(px, py) {
                return Some(i);
            }
        }
        None
    }

    pub fn row_at(&self, px: i32, py: i32) -> Option<usize> {
        let m = self.layout.metrics;
        if px < m.pad_x || px >= m.width - m.pad_x {
            return None;
        }
        if py < m.list_y || py >= m.list_y + m.list_h {
            return None;
        }
        if self.cfg.grid {
            let rel_x = px - m.pad_x;
            let rel_y = py - m.list_y;
            let step_x = m.card_w + m.gap;
            let step_y = m.card_h + m.gap;
            let col = rel_x / step_x;
            let row = rel_y / step_y;
            if col >= m.grid_cols || row >= m.grid_rows {
                return None;
            }
            if rel_x % step_x >= m.card_w || rel_y % step_y >= m.card_h {
                return None;
            }
            return Some((row * m.grid_cols + col) as usize);
        }
        let row = ((py - m.list_y) / m.row_h) as usize;
        if row >= self.cfg.lines as usize {
            return None;
        }
        Some(row)
    }

    fn set_source(cr: *mut cairo_t, argb: u32) {
        let a = ((argb >> 24) & 0xFF) as f64 / 255.0;
        let r = ((argb >> 16) & 0xFF) as f64 / 255.0;
        let g = ((argb >> 8) & 0xFF) as f64 / 255.0;
        let b = (argb & 0xFF) as f64 / 255.0;
        unsafe {
            cairo_set_source_rgba(cr, r, g, b, a);
        }
    }

    fn with_alpha(argb: u32, scale: f64) -> u32 {
        let a = ((argb >> 24) & 0xFF) as f64;
        let na = (a * scale).clamp(0.0, 255.0) as u32;
        (na << 24) | (argb & 0x00FF_FFFF)
    }

    fn rounded_path(cr: *mut cairo_t, x: f64, y: f64, w: f64, h: f64, radius: f64) {
        let r = radius.max(0.0).min(w.min(h) / 2.0);
        unsafe {
            cairo_new_sub_path(cr);
            if r <= 0.01 {
                cairo_rectangle(cr, x, y, w, h);
            } else {
                cairo_arc(cr, x + w - r, y + r, r, -PI / 2.0, 0.0);
                cairo_arc(cr, x + w - r, y + h - r, r, 0.0, PI / 2.0);
                cairo_arc(cr, x + r, y + h - r, r, PI / 2.0, PI);
                cairo_arc(cr, x + r, y + r, r, PI, 3.0 * PI / 2.0);
            }
            cairo_close_path(cr);
        }
    }

    fn fill_round(cr: *mut cairo_t, x: i32, y: i32, w: i32, h: i32, radius: i32, argb: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        Self::rounded_path(cr, x as f64, y as f64, w as f64, h as f64, radius as f64);
        Self::set_source(cr, argb);
        unsafe {
            cairo_fill(cr);
        }
    }

    fn fill_rect(cr: *mut cairo_t, x: i32, y: i32, w: i32, h: i32, argb: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        unsafe {
            cairo_rectangle(cr, x as f64, y as f64, w as f64, h as f64);
        }
        Self::set_source(cr, argb);
        unsafe {
            cairo_fill(cr);
        }
    }

    fn chan16(v: u32) -> u16 {
        ((v & 0xFF) * 257) as u16
    }

    fn build_layout(&self, text: &[u8], style: &TextStyle) -> Option<*mut PangoLayout> {
        if text.is_empty() {
            return None;
        }
        unsafe {
            let layout = self.draw_layout;
            pango_layout_set_font_description(layout, style.font);
            pango_layout_set_text(layout, text.as_ptr() as *const c_char, text.len() as c_int);
            pango_layout_set_single_paragraph_mode(layout, 1);
            pango_layout_set_width(layout, -1);
            pango_layout_set_ellipsize(layout, PANGO_ELLIPSIZE_NONE);
            pango_layout_set_attributes(layout, ptr::null_mut());
            if style.max_w > 0 {
                pango_layout_set_width(layout, style.max_w * PANGO_SCALE);
                if style.ellipsize {
                    pango_layout_set_ellipsize(layout, PANGO_ELLIPSIZE_END);
                }
            }

            if style.bold || (style.mask != 0 && style.mask_color != 0) {
                let attrs = pango_attr_list_new();
                if attrs.is_null() {
                    return Some(layout);
                }
                if style.bold {
                    let wattr = pango_attr_weight_new(PANGO_WEIGHT_SEMIBOLD);
                    if !wattr.is_null() {
                        (*wattr).start_index = 0;
                        (*wattr).end_index = text.len() as u32;
                        pango_attr_list_insert(attrs, wattr);
                    }
                }
                if style.mask != 0 && style.mask_color != 0 {
                    let hr = Self::chan16((style.mask_color >> 16) & 0xFF);
                    let hg = Self::chan16((style.mask_color >> 8) & 0xFF);
                    let hb = Self::chan16(style.mask_color & 0xFF);
                    let limit = text.len().min(64);
                    let mut i = 0usize;
                    while i < limit {
                        let is_hit = ((style.mask >> i) & 1) != 0;
                        if !is_hit {
                            i += 1;
                            continue;
                        }
                        let start = i;
                        while i < limit && ((style.mask >> i) & 1) != 0 {
                            i += 1;
                        }
                        let fattr = pango_attr_foreground_new(hr, hg, hb);
                        if !fattr.is_null() {
                            (*fattr).start_index = start as u32;
                            (*fattr).end_index = i as u32;
                            pango_attr_list_insert(attrs, fattr);
                        }
                    }
                }
                pango_layout_set_attributes(layout, attrs);
                pango_attr_list_unref(attrs);
            }
            Some(layout)
        }
    }

    fn draw_text(
        &self,
        cr: *mut cairo_t,
        text: &[u8],
        x: i32,
        y: i32,
        style: &TextStyle,
    ) -> TextBox {
        let Some(layout) = self.build_layout(text, style) else {
            return TextBox {
                x,
                y,
                w: 0,
                h: 0,
            };
        };
        unsafe {
            let mut ink = PangoRectangle::default();
            let mut logical = PangoRectangle::default();
            pango_layout_get_pixel_extents(layout, &mut ink, &mut logical);
            cairo_move_to(cr, x as f64, y as f64);
            Self::set_source(cr, style.color);
            pango_cairo_show_layout(cr, layout);
            let mut w = logical.width;
            if style.max_w > 0 && w > style.max_w {
                w = style.max_w;
            }
            TextBox {
                x,
                y,
                w,
                h: logical.height,
            }
        }
    }

    fn draw_centered_text(
        &self,
        cr: *mut cairo_t,
        text: &[u8],
        cx: i32,
        y: i32,
        style: &TextStyle,
    ) -> TextBox {
        let sz = self.measure_text(text, style.font);
        self.draw_text(cr, text, cx - sz.w / 2, y, style)
    }

    fn load_icon_surface(
        path: &str,
        size: i32,
        radius: i32,
    ) -> Option<*mut cairo_surface_t> {
        if size <= 0 {
            return None;
        }
        let Ok(cpath) = CString::new(path) else {
            return None;
        };
        unsafe {
            let surf = cairo_image_surface_create(CAIRO_FORMAT_ARGB32, size, size);
            if surf.is_null() {
                return None;
            }
            let cr = cairo_create(surf);
            if cr.is_null() {
                cairo_surface_destroy(surf);
                return None;
            }
            if radius > 0 {
                Self::rounded_path(cr, 0.0, 0.0, size as f64, size as f64, radius as f64);
                cairo_clip(cr);
            }
            let mut ok = false;
            if path.ends_with(".svg") {
                let mut err: *mut GError = ptr::null_mut();
                let handle = rsvg_handle_new_from_file(cpath.as_ptr(), &mut err);
                if !handle.is_null() {
                    let viewport = RsvgRectangle {
                        x: 0.0,
                        y: 0.0,
                        width: size as f64,
                        height: size as f64,
                    };
                    ok = rsvg_handle_render_document(handle, cr, &viewport, &mut err) != 0;
                    g_object_unref(handle as *mut c_void);
                }
                if !err.is_null() {
                    g_error_free(err);
                }
            } else if path.ends_with(".png") {
                let src = cairo_image_surface_create_from_png(cpath.as_ptr());
                if !src.is_null() {
                    if cairo_surface_status(src) == CAIRO_STATUS_SUCCESS {
                        let sw = cairo_image_surface_get_width(src);
                        let sh = cairo_image_surface_get_height(src);
                        if sw > 0 && sh > 0 {
                            let sf = size as f64;
                            let scale = (sf / sw as f64).min(sf / sh as f64);
                            let dw = sw as f64 * scale;
                            let dh = sh as f64 * scale;
                            cairo_translate(cr, (sf - dw) / 2.0, (sf - dh) / 2.0);
                            cairo_scale(cr, scale, scale);
                            cairo_set_source_surface(cr, src, 0.0, 0.0);
                            let pat = cairo_get_source(cr);
                            if !pat.is_null() {
                                cairo_pattern_set_filter(pat, CAIRO_FILTER_GOOD);
                            }
                            cairo_paint(cr);
                            ok = true;
                        }
                    }
                    cairo_surface_destroy(src);
                }
            }
            cairo_destroy(cr);
            if !ok {
                cairo_surface_destroy(surf);
                return None;
            }
            Some(surf)
        }
    }

    fn load_preview_surface(
        path: &str,
        w: i32,
        h: i32,
        radius: i32,
    ) -> Option<*mut cairo_surface_t> {
        if w <= 0 || h <= 0 {
            return None;
        }
        let Ok(cpath) = CString::new(path) else {
            return None;
        };
        unsafe {
            let mut err: *mut GError = ptr::null_mut();
            let pix = gdk_pixbuf_new_from_file_at_scale(
                cpath.as_ptr(),
                w * 2,
                h * 2,
                1,
                &mut err,
            );
            if !err.is_null() {
                g_error_free(err);
            }
            if pix.is_null() {
                return None;
            }
            let pw = gdk_pixbuf_get_width(pix);
            let ph = gdk_pixbuf_get_height(pix);
            let nch = gdk_pixbuf_get_n_channels(pix);
            let stride = gdk_pixbuf_get_rowstride(pix);
            let pixels = gdk_pixbuf_get_pixels(pix);
            if pw <= 0 || ph <= 0 || nch < 3 || pixels.is_null() {
                g_object_unref(pix as *mut c_void);
                return None;
            }
            let src = cairo_image_surface_create(CAIRO_FORMAT_ARGB32, pw, ph);
            if src.is_null() {
                g_object_unref(pix as *mut c_void);
                return None;
            }
            let dst = cairo_image_surface_get_data(src);
            let dst_stride = cairo_image_surface_get_stride(src) as usize;
            if dst.is_null() || dst_stride == 0 {
                cairo_surface_destroy(src);
                g_object_unref(pix as *mut c_void);
                return None;
            }
            let src_stride = stride as usize;
            for y in 0..ph as usize {
                let srow = std::slice::from_raw_parts(
                    pixels.add(y * src_stride),
                    pw as usize * nch as usize,
                );
                let drow = std::slice::from_raw_parts_mut(
                    dst.add(y * dst_stride) as *mut u32,
                    pw as usize,
                );
                for x in 0..pw as usize {
                    let i = x * nch as usize;
                    let mut r = srow[i] as u32;
                    let mut g = srow[i + 1] as u32;
                    let mut b = srow[i + 2] as u32;
                    let a = if nch >= 4 { srow[i + 3] as u32 } else { 255 };
                    if a < 255 {
                        r = (r * a + 127) / 255;
                        g = (g * a + 127) / 255;
                        b = (b * a + 127) / 255;
                    }
                    drow[x] = (a << 24) | (r << 16) | (g << 8) | b;
                }
            }
            cairo_surface_mark_dirty(src);
            g_object_unref(pix as *mut c_void);

            let surf = cairo_image_surface_create(CAIRO_FORMAT_ARGB32, w, h);
            if surf.is_null() {
                cairo_surface_destroy(src);
                return None;
            }
            let cr = cairo_create(surf);
            if cr.is_null() {
                cairo_surface_destroy(surf);
                cairo_surface_destroy(src);
                return None;
            }
            if radius > 0 {
                Self::rounded_path(cr, 0.0, 0.0, w as f64, h as f64, radius as f64);
                cairo_clip(cr);
            }
            let scale = (w as f64 / pw as f64).max(h as f64 / ph as f64);
            let dw = pw as f64 * scale;
            let dh = ph as f64 * scale;
            cairo_translate(cr, (w as f64 - dw) / 2.0, (h as f64 - dh) / 2.0);
            cairo_scale(cr, scale, scale);
            cairo_set_source_surface(cr, src, 0.0, 0.0);
            let pat = cairo_get_source(cr);
            if !pat.is_null() {
                cairo_pattern_set_filter(pat, CAIRO_FILTER_GOOD);
            }
            cairo_paint(cr);
            cairo_destroy(cr);
            cairo_surface_destroy(src);
            Some(surf)
        }
    }

    fn request_preview(&mut self, path: &str) {
        if self.previews.contains_key(path) || self.pending_previews.contains(path) {
            return;
        }
        let sent = self
            .preview_loader
            .as_ref()
            .and_then(|l| l.tx.as_ref())
            .map(|tx| tx.send(PreviewRequest { path: path.to_string() }).is_ok())
            .unwrap_or(false);
        if sent {
            self.pending_previews.insert(path.to_string());
        } else {
            self.previews.insert(path.to_string(), None);
        }
    }

    pub fn prefetch_previews(&mut self, apps: &[App]) {
        if !self.cfg.grid {
            return;
        }
        for app in apps {
            if app.icon.starts_with('/') {
                self.request_preview(&app.icon);
            }
        }
    }

    pub fn preview_wake_fd(&self) -> c_int {
        self.preview_loader
            .as_ref()
            .map(|l| l.wake_fd())
            .unwrap_or(-1)
    }

    pub fn take_preview_wakeup(&self) -> bool {
        self.preview_loader
            .as_ref()
            .map(|l| l.take_wakeup())
            .unwrap_or(false)
    }

    pub fn poll_previews(&mut self) -> usize {
        let mut count = 0usize;
        if let Some(loader) = self.preview_loader.as_ref() {
            while let Ok(result) = loader.rx.try_recv() {
                self.pending_previews.remove(&result.path);
                self.previews.insert(result.path, result.surf.map(|s| s.0));
                count += 1;
            }
        }
        count
    }

    fn request_icon(&mut self, app: &App) {
        if self.cfg.grid && app.icon.starts_with('/') {
            return;
        }
        if self.icons.contains_key(&app.id) || self.pending_icons.contains(&app.id) {
            return;
        }
        let sent = self
            .icon_loader
            .tx
            .as_ref()
            .map(|tx| {
                tx.send(IconRequest {
                    id: app.id.clone(),
                    app: app.clone(),
                })
                .is_ok()
            })
            .unwrap_or(false);
        if sent {
            self.pending_icons.insert(app.id.clone());
        } else {
            self.icons.insert(app.id.clone(), None);
        }
    }

    pub fn prefetch_icons(&mut self, apps: &[App]) {
        for app in apps {
            self.request_icon(app);
        }
    }

    pub fn icon_wake_fd(&self) -> c_int {
        self.icon_loader.wake_fd()
    }

    pub fn take_icon_wakeup(&self) -> bool {
        self.icon_loader.take_wakeup()
    }

    pub fn poll_icons(&mut self) -> usize {
        let mut count = 0usize;
        while let Ok(result) = self.icon_loader.rx.try_recv() {
            self.pending_icons.remove(&result.id);
            self.icons.insert(result.id, result.surf.map(|s| s.0));
            count += 1;
        }
        count
    }

    fn draw_icon(
        &mut self,
        cr: *mut cairo_t,
        app: &App,
        x: i32,
        y: i32,
        size: i32,
    ) {
        let surf = match self.icons.get(&app.id) {
            Some(entry) => *entry,
            None => {
                self.request_icon(app);
                None
            }
        };
        if let Some(surf) = surf {
            unsafe {
                cairo_set_source_surface(cr, surf, x as f64, y as f64);
                let pat = cairo_get_source(cr);
                if !pat.is_null() {
                    cairo_pattern_set_filter(pat, CAIRO_FILTER_NEAREST);
                }
                cairo_paint(cr);
            }
            return;
        }
        let radius = if self.cfg.radius > 0 { 7 } else { 0 };
        Self::fill_round(
            cr,
            x,
            y,
            size,
            size,
            radius,
            self.cfg.palette.selection,
        );
        let glyph = category_glyph(app.group);
        let sz = self.measure_text(glyph.as_bytes(), self.font_base);
        let style = TextStyle::new(self.font_base, self.cfg.palette.prompt);
        self.draw_text(
            cr,
            glyph.as_bytes(),
            x + (size - sz.w) / 2,
            y + (size - sz.h) / 2,
            &style,
        );
    }

    fn draw_panel(&self, cr: *mut cairo_t) {
        let m = &self.layout.metrics;
        let w = m.width as f64;
        let h = m.height as f64;
        unsafe {
            cairo_set_operator(cr, CAIRO_OPERATOR_SOURCE);
            cairo_set_source_rgba(cr, 0.0, 0.0, 0.0, 0.0);
            cairo_paint(cr);
            cairo_set_operator(cr, CAIRO_OPERATOR_OVER);
        }
        Self::rounded_path(cr, 0.0, 0.0, w, h, self.cfg.radius.max(0) as f64);
        Self::set_source(cr, self.cfg.palette.background);
        unsafe {
            cairo_fill(cr);
        }
        if self.cfg.border_width > 0 {
            let bw = self.cfg.border_width as f64;
            let inset = bw / 2.0;
            let r = (self.cfg.radius as f64 - inset).max(0.0);
            Self::rounded_path(cr, inset, inset, w - bw, h - bw, r);
            Self::set_source(cr, self.cfg.palette.border);
            unsafe {
                cairo_set_line_width(cr, bw);
                cairo_stroke(cr);
            }
        }
    }

    fn draw_search(&self, cr: *mut cairo_t, state: &State) {
        let m = &self.layout.metrics;
        let pal = &self.cfg.palette;
        let query = state.query();

        let counter = if state.visible.is_empty() {
            "0/0".to_string()
        } else {
            format!("{}/{}", state.selected + 1, state.visible.len())
        };
        let counter_sz = self.measure_text(counter.as_bytes(), self.font_small);
        let counter_x = m.width - m.pad_x - counter_sz.w;
        let counter_y = m.search_y + (m.search_h - counter_sz.h) / 2;

        let prompt_y = m.search_y + (m.search_h - self.layout.prompt_h) / 2;
        let prompt_style = TextStyle::new(self.font_base, pal.prompt).bold_if(true);
        self.draw_text(
            cr,
            self.cfg.prompt.as_bytes(),
            m.pad_x,
            prompt_y,
            &prompt_style,
        );

        let input_x = m.pad_x + self.layout.prompt_w + 10;
        let input_right = counter_x - 14;
        let input_max = (input_right - input_x).max(20);
        let input_y = m.search_y + (m.search_h - m.font_h) / 2;

        if !query.is_empty() {
            let style =
                TextStyle::new(self.font_base, pal.input).limited(input_max, true);
            self.draw_text(cr, query, input_x, input_y, &style);
        } else {
            let style = TextStyle::new(self.font_base, pal.placeholder)
                .limited(input_max, true);
            self.draw_text(
                cr,
                self.cfg.placeholder.as_bytes(),
                input_x,
                input_y,
                &style,
            );
        }

        let prefix = &query[..state.cursor.min(query.len())];
        let prefix_w = self.measure_text(prefix, self.font_base).w;
        let mut caret_x = input_x + prefix_w;
        if caret_x > input_right - 2 {
            caret_x = input_right - 2;
        }
        let caret_y = m.search_y + (m.search_h - m.font_h) / 2 + 2;
        Self::fill_round(
            cr,
            caret_x,
            caret_y,
            2,
            (m.font_h - 4).max(8),
            1,
            pal.prompt,
        );

        let counter_style = TextStyle::new(self.font_small, pal.counter);
        self.draw_text(
            cr,
            counter.as_bytes(),
            counter_x,
            counter_y,
            &counter_style,
        );

        Self::fill_rect(
            cr,
            m.pad_x,
            m.search_y + m.search_h + 2,
            m.width - 2 * m.pad_x,
            1,
            Self::with_alpha(pal.border, 0.55),
        );
    }

    fn draw_chips(&self, cr: *mut cairo_t, state: &State) {
        if !self.cfg.categories_enabled {
            return;
        }
        let pal = &self.cfg.palette;
        for (i, label) in state.category_labels.iter().take(12).enumerate() {
            let rect = self.layout.chips[i];
            if rect.w <= 0 {
                continue;
            }
            let active = state.is_active_category_index(i);
            let hovered = state.hover_chip == Some(i);
            let radius = if self.cfg.radius > 0 { 7 } else { 0 };
            if active {
                Self::fill_round(
                    cr,
                    rect.x,
                    rect.y,
                    rect.w,
                    rect.h,
                    radius,
                    pal.selection,
                );
            } else if hovered {
                Self::fill_round(
                    cr,
                    rect.x,
                    rect.y,
                    rect.w,
                    rect.h,
                    radius,
                    Self::with_alpha(pal.selection, 0.55),
                );
            }
            let ty = rect.y + (rect.h - self.layout.chip_label_h[i]) / 2;
            let color = if active {
                pal.selection_match
            } else if hovered {
                pal.text
            } else {
                pal.message
            };
            let style = TextStyle::new(self.font_chip, color);
            self.draw_text(cr, label.as_bytes(), rect.x + 9, ty, &style);
        }
    }

    fn draw_row(
        &mut self,
        cr: *mut cairo_t,
        app: &mut App,
        res: ResultItem,
        row_y: i32,
        selected: bool,
    ) {
        let m = self.layout.metrics;
        let pal = self.cfg.palette;
        let sel_x = 6;
        let sel_w = m.width - 12;
        let sel_radius = if self.cfg.radius > 0 {
            self.cfg.selection_radius.max(0)
        } else {
            0
        };

        if selected {
            Self::fill_round(
                cr,
                sel_x,
                row_y + 2,
                sel_w,
                m.row_h - 4,
                sel_radius,
                pal.selection,
            );
            if sel_radius > 0 {
                Self::fill_round(
                    cr,
                    sel_x + 5,
                    row_y + 11,
                    3,
                    m.row_h - 22,
                    1,
                    pal.prompt,
                );
            } else {
                Self::fill_rect(cr, sel_x, row_y + 8, 3, m.row_h - 16, pal.prompt);
            }
        }

        let icon_x = m.pad_x + 4;
        let icon_y = row_y + (m.row_h - m.icon_size) / 2;
        if self.cfg.icons_enabled {
            self.draw_icon(cr, app, icon_x, icon_y, m.icon_size);
        }

        let text_x = if self.cfg.icons_enabled {
            icon_x + m.icon_size + 12
        } else {
            m.pad_x + 14
        };
        let inner_right = m.width - m.pad_x;
        let star_reserve = if app.favorite { 24 } else { 0 };
        let content_right = inner_right - star_reserve;

        let name_color = if selected {
            pal.selection_text
        } else {
            pal.text
        };
        let match_color = if selected {
            pal.selection_match
        } else {
            pal.match_color
        };

        let comment: &[u8] = if app.comment.is_empty() {
            app.generic.as_bytes()
        } else {
            app.comment.as_bytes()
        };
        let name_style = TextStyle::new(self.font_base, name_color)
            .bold_if(selected)
            .masked(res.mask, match_color);
        let name_layout = self.build_layout(app.name.as_bytes(), &name_style);
        let mut natural_w = 0;
        if let Some(nl) = name_layout {
            unsafe {
                let mut nink = PangoRectangle::default();
                let mut nlogical = PangoRectangle::default();
                pango_layout_get_pixel_extents(nl, &mut nink, &mut nlogical);
                natural_w = nlogical.width;
            }
        }
        let avail_name = content_right - text_x;
        let mut show_comment =
            self.cfg.show_comments && !comment.is_empty() && avail_name > 260 && natural_w + 110 < avail_name;
        if show_comment && avail_name - natural_w < 110 {
            show_comment = false;
        }

        let mut name_max = avail_name;
        if show_comment {
            let limit_for_name = (avail_name * 54 / 100).max(130);
            if natural_w > limit_for_name {
                name_max = limit_for_name;
            } else {
                name_max = 0;
            }
        } else if natural_w <= avail_name {
            name_max = 0;
        }

        let name_y = row_y + (m.row_h - m.font_h) / 2;
        let mut name_w = 0;
        if let Some(nl) = name_layout {
            unsafe {
                if name_max > 0 {
                    pango_layout_set_width(nl, name_max * PANGO_SCALE);
                    pango_layout_set_ellipsize(nl, PANGO_ELLIPSIZE_END);
                    let mut eink = PangoRectangle::default();
                    let mut elogical = PangoRectangle::default();
                    pango_layout_get_pixel_extents(nl, &mut eink, &mut elogical);
                    name_w = elogical.width.min(name_max);
                } else {
                    name_w = natural_w;
                }
                cairo_move_to(cr, text_x as f64, name_y as f64);
                Self::set_source(cr, name_color);
                pango_cairo_show_layout(cr, nl);
            }
        }

        if show_comment {
            let dot_x = text_x + name_w + 10;
            let dot_color = if selected {
                Self::with_alpha(pal.selection_text, 0.6)
            } else {
                Self::with_alpha(pal.message, 0.75)
            };
            let dot_style = TextStyle::new(self.font_small, dot_color);
            let dot_box = self.draw_text(cr, "·".as_bytes(), dot_x, name_y + 1, &dot_style);
            let comment_x = dot_box.x + dot_box.w.max(4) + 8;
            let comment_max = content_right - comment_x;
            if comment_max > 24 {
                let comment_y = row_y + (m.row_h - m.small_h) / 2 + 1;
                let comment_color = if selected {
                    Self::with_alpha(pal.selection_text, 0.72)
                } else {
                    pal.message
                };
                let style = TextStyle::new(self.font_small, comment_color)
                    .limited(comment_max, true);
                self.draw_text(cr, comment, comment_x, comment_y, &style);
            }
        }

        if app.favorite {
            let star = "\u{f005}";
            let star_sz = self.measure_text(star.as_bytes(), self.font_small);
            let star_color = if selected {
                pal.selection_match
            } else {
                pal.prompt
            };
            let style = TextStyle::new(self.font_small, star_color);
            self.draw_text(
                cr,
                star.as_bytes(),
                inner_right - star_sz.w,
                row_y + (m.row_h - star_sz.h) / 2,
                &style,
            );
        }
    }

    fn draw_empty(&self, cr: *mut cairo_t, state: &State) {
        let m = &self.layout.metrics;
        let pal = &self.cfg.palette;
        let cx = m.width / 2;
        let cy = m.list_y + m.list_h / 2;

        let favorites = state.is_favorites_category();
        let glyph = if favorites {
            "\u{f005}"
        } else {
            "\u{f002}"
        };
        let gsz = self.measure_text(glyph.as_bytes(), self.font_icon);
        let glyph_style =
            TextStyle::new(self.font_icon, Self::with_alpha(pal.prompt, 0.8));
        self.draw_text(
            cr,
            glyph.as_bytes(),
            cx - gsz.w / 2,
            cy - 62,
            &glyph_style,
        );

        let empty_query = state.query().is_empty();
        let title = if favorites && empty_query {
            "Belum ada favorit"
        } else if !empty_query {
            "Nggak ada yang cocok"
        } else {
            "Kategori ini kosong"
        };
        let subtitle = if favorites && empty_query {
            "Pilih aplikasi lalu tekan Ctrl+D buat pin di sini."
        } else if !empty_query {
            "Coba kata kunci lain atau ganti kategori (Tab)."
        } else {
            "Tekan Tab buat lihat kategori lain."
        };

        let title_style = TextStyle::new(self.font_base, pal.text).bold_if(true);
        self.draw_centered_text(cr, title.as_bytes(), cx, cy - 8, &title_style);
        let sub_style = TextStyle::new(self.font_small, pal.message);
        self.draw_centered_text(cr, subtitle.as_bytes(), cx, cy + 22, &sub_style);
    }

    fn draw_grid_card(
        &mut self,
        cr: *mut cairo_t,
        app: &App,
        res: ResultItem,
        x: i32,
        y: i32,
        selected: bool,
    ) {
        let m = self.layout.metrics;
        let pal = self.cfg.palette;
        let card_radius = if self.cfg.radius > 0 {
            self.cfg.selection_radius.max(6)
        } else {
            0
        };
        if selected {
            Self::fill_round(
                cr,
                x,
                y,
                m.card_w,
                m.card_h,
                card_radius,
                pal.selection,
            );
        }
        let tx = x + 4;
        let ty = y + 4;
        let tw = m.card_w - 8;
        let th = m.thumb_h;
        let thumb_radius = if self.cfg.radius > 0 { 6.0 } else { 0.0 };
        unsafe {
            cairo_save(cr);
            if thumb_radius > 0.0 {
                Self::rounded_path(
                    cr,
                    tx as f64,
                    ty as f64,
                    tw as f64,
                    th as f64,
                    thumb_radius,
                );
            } else {
                cairo_rectangle(cr, tx as f64, ty as f64, tw as f64, th as f64);
            }
            cairo_clip(cr);
        }

        let preview_path = if app.icon.starts_with('/') {
            Some(app.icon.as_str())
        } else {
            None
        };
        let mut drew_preview = false;
        if let Some(path) = preview_path {
            let surf = match self.previews.get(path) {
                Some(entry) => *entry,
                None => {
                    self.request_preview(path);
                    None
                }
            };
            if let Some(surf) = surf {
                unsafe {
                    cairo_set_source_surface(cr, surf, tx as f64, ty as f64);
                    let pat = cairo_get_source(cr);
                    if !pat.is_null() {
                        cairo_pattern_set_filter(pat, CAIRO_FILTER_GOOD);
                    }
                    cairo_paint(cr);
                }
                drew_preview = true;
            }
        }
        if !drew_preview {
            Self::fill_rect(
                cr,
                tx,
                ty,
                tw,
                th,
                Self::with_alpha(pal.selection, 0.65),
            );
            if preview_path.is_some() {
                let glyph = category_glyph(app.group);
                let gsz = self.measure_text(glyph.as_bytes(), self.font_icon);
                let style =
                    TextStyle::new(self.font_icon, Self::with_alpha(pal.prompt, 0.75));
                self.draw_text(
                    cr,
                    glyph.as_bytes(),
                    tx + (tw - gsz.w) / 2,
                    ty + (th - gsz.h) / 2,
                    &style,
                );
            } else {
                let sz = 30;
                self.draw_icon(cr, app, tx + (tw - sz) / 2, ty + (th - sz) / 2, sz);
            }
        }
        unsafe {
            cairo_restore(cr);
        }
        if selected {
            unsafe {
                if thumb_radius > 0.0 {
                    Self::rounded_path(
                        cr,
                        tx as f64,
                        ty as f64,
                        tw as f64,
                        th as f64,
                        thumb_radius,
                    );
                } else {
                    cairo_rectangle(cr, tx as f64, ty as f64, tw as f64, th as f64);
                }
                Self::set_source(cr, pal.prompt);
                cairo_set_line_width(cr, 2.0);
                cairo_stroke(cr);
            }
        }

        let label_y = ty + th + 5;
        let color = if selected {
            pal.selection_text
        } else {
            pal.text
        };
        let match_color = if selected {
            pal.selection_match
        } else {
            pal.match_color
        };
        let style = TextStyle::new(self.font_base, color)
            .bold_if(selected)
            .masked(res.mask, match_color)
            .limited(tw - 4, true);
        self.draw_text(cr, app.name.as_bytes(), tx + 2, label_y, &style);
    }

    fn draw_list(&mut self, cr: *mut cairo_t, state: &mut State) {
        if state.visible.is_empty() {
            self.draw_empty(cr, state);
            return;
        }
        let m = self.layout.metrics;
        if self.cfg.grid {
            let cols = m.grid_cols.max(1) as usize;
            let rows = m.grid_rows.max(1) as usize;
            let start = state.view_start;
            let end = state.visible.len().min(start + cols * rows);
            let mut vi = start;
            for row in 0..rows {
                for col in 0..cols {
                    if vi >= end {
                        return;
                    }
                    let res = state.visible[vi];
                    let x = m.pad_x + col as i32 * (m.card_w + m.gap);
                    let y = m.list_y + row as i32 * (m.card_h + m.gap);
                    let selected = vi == state.selected;
                    let app_index = res.app_index;
                    if app_index < state.apps.len() {
                        self.draw_grid_card(
                            cr,
                            &state.apps[app_index],
                            res,
                            x,
                            y,
                            selected,
                        );
                    }
                    vi += 1;
                }
            }
            return;
        }
        let rows = self.cfg.lines.max(1) as usize;
        let start = state.view_start;
        let end = state.visible.len().min(start + rows);
        let mut vi = start;
        let mut row = 0usize;
        while vi < end {
            let res = state.visible[vi];
            let row_y = m.list_y + row as i32 * m.row_h;
            let selected = vi == state.selected;
            let app_index = res.app_index;
            if app_index < state.apps.len() {
                self.draw_row(cr, &mut state.apps[app_index], res, row_y, selected);
            }
            vi += 1;
            row += 1;
        }
    }

    fn draw_footer(&self, cr: *mut cairo_t) {
        let m = &self.layout.metrics;
        let pal = &self.cfg.palette;
        Self::fill_rect(
            cr,
            m.pad_x,
            m.footer_y - 4,
            m.width - 2 * m.pad_x,
            1,
            Self::with_alpha(pal.border, 0.45),
        );
        let y = m.footer_y + (m.footer_h - self.layout.hint_h) / 2;
        let style = TextStyle::new(
            self.font_small,
            Self::with_alpha(pal.counter, 0.9),
        )
        .limited(m.width - 2 * m.pad_x, true);
        self.draw_text(cr, self.footer_hints().as_bytes(), m.pad_x, y, &style);
    }

    pub fn render(&mut self, cr: *mut cairo_t, state: &mut State) {
        self.draw_panel(cr);
        self.draw_search(cr, state);
        self.draw_chips(cr, state);
        self.draw_list(cr, state);
        self.draw_footer(cr);
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            for (_, surf) in self.icons.drain() {
                if let Some(s) = surf {
                    cairo_surface_destroy(s);
                }
            }
            for (_, surf) in self.previews.drain() {
                if let Some(s) = surf {
                    cairo_surface_destroy(s);
                }
            }
            g_object_unref(self.draw_layout as *mut c_void);
            g_object_unref(self.measure_layout as *mut c_void);
            g_object_unref(self.pango_ctx as *mut c_void);
            cairo_destroy(self.measure_cr);
            cairo_surface_destroy(self.measure_surface);
            pango_font_description_free(self.font_base);
            pango_font_description_free(self.font_small);
            pango_font_description_free(self.font_chip);
            pango_font_description_free(self.font_icon);
        }
    }
}
