use std::io::Write;
use std::os::fd::{AsFd, AsRawFd, FromRawFd, OwnedFd};
use std::path::Path;
use std::process::{Child, Command, Stdio};

use std::ptr::null_mut;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use wayland_client::event_created_child;
use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_data_device, wl_data_device_manager, wl_data_offer,
    wl_data_source, wl_keyboard, wl_pointer, wl_registry, wl_seat, wl_shm, wl_shm_pool, wl_surface,
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1, wp_cursor_shape_manager_v1,
};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1, wp_fractional_scale_v1,
};
use wayland_protocols::wp::primary_selection::zv1::client::{
    zwp_primary_selection_device_manager_v1, zwp_primary_selection_device_v1,
    zwp_primary_selection_offer_v1, zwp_primary_selection_source_v1,
};
use wayland_protocols::wp::text_input::zv3::client::{
    zwp_text_input_manager_v3, zwp_text_input_v3,
};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};
use xkbcommon::xkb;
use xkbcommon::xkb::keysyms as ks;

use crate::config::Config;
use crate::control::{self, ControlServer, Request};
use crate::keyboard::Keyboard;
use crate::pty::Pty;
use crate::render::Renderer;
use crate::term::Emulator;

const TEXT_MIMES: [&str; 5] = [
    "text/plain;charset=utf-8",
    "text/plain",
    "UTF8_STRING",
    "STRING",
    "TEXT",
];
const MAX_PASTE_BYTES: usize = 4 * 1024 * 1024;
const MAX_DROP_BYTES: usize = 8 * 1024 * 1024;
const MAX_INPUT_QUEUE: usize = 8 * 1024 * 1024;
const READ_BUDGET: usize = 512 * 1024;
const BUFFER_RETAIN: usize = 64 * 1024;

pub fn probe() -> bool {
    Connection::connect_to_env().is_ok()
}

struct ShmBuffer {
    buffer: wl_buffer::WlBuffer,
    fd: OwnedFd,
    width: u32,
    height: u32,
    argb: bool,
    busy: Arc<AtomicBool>,
    valid: bool,
}

impl Drop for ShmBuffer {
    fn drop(&mut self) {
        if self.busy.load(Ordering::Acquire) {
            // Still held by the compositor; let process teardown reclaim it.
            return;
        }
        if self.buffer.is_alive() {
            self.buffer.destroy();
        }
    }
}

struct ShmMapping {
    ptr: *mut u32,
    len: usize,
}

impl ShmMapping {
    fn new(fd: &OwnedFd, pixels: usize) -> Result<Self, String> {
        let len = pixels * 4;
        let ptr = unsafe {
            libc::mmap(
                null_mut(),
                len,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                fd.as_raw_fd(),
                0,
            )
        };
        if ptr == libc::MAP_FAILED {
            return Err(format!("mmap: {}", std::io::Error::last_os_error()));
        }
        Ok(Self {
            ptr: ptr as *mut u32,
            len,
        })
    }

    fn slice(&mut self, pixels: usize) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.ptr, pixels) }
    }
}

impl Drop for ShmMapping {
    fn drop(&mut self) {
        unsafe {
            libc::munmap(self.ptr as *mut libc::c_void, self.len);
        }
    }
}

struct App {
    conn: Connection,
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    wm_base: Option<xdg_wm_base::XdgWmBase>,
    surface: Option<wl_surface::WlSurface>,
    xdg_surface: Option<xdg_surface::XdgSurface>,
    toplevel: Option<xdg_toplevel::XdgToplevel>,
    shm_xrgb: bool,
    shm_argb: bool,
    configured: bool,
    pending_size: Option<(u32, u32)>,
    width: u32,
    height: u32,
    initial_size: (u32, u32),
    buffers: Vec<ShmBuffer>,
    keyboard: Keyboard,
    wl_seat: Option<wl_seat::WlSeat>,
    wl_keyboard: Option<wl_keyboard::WlKeyboard>,
    wl_pointer: Option<wl_pointer::WlPointer>,
    cursor_mgr: Option<wp_cursor_shape_manager_v1::WpCursorShapeManagerV1>,
    cursor_dev: Option<wp_cursor_shape_device_v1::WpCursorShapeDeviceV1>,
    data_mgr: Option<wl_data_device_manager::WlDataDeviceManager>,
    data_device: Option<wl_data_device::WlDataDevice>,
    data_offer: Option<wl_data_offer::WlDataOffer>,
    data_source: Option<wl_data_source::WlDataSource>,
    offer_mimes: Vec<String>,
    pending_offer: Option<wl_data_offer::WlDataOffer>,
    pending_mimes: Vec<String>,
    drag_offer: Option<wl_data_offer::WlDataOffer>,
    drag_mimes: Vec<String>,
    drag_serial: u32,
    drag_active: bool,
    drop_offer: Option<wl_data_offer::WlDataOffer>,
    drop_fd: Option<OwnedFd>,
    drop_buf: Vec<u8>,
    drop_is_uri: bool,
    primary_mgr:
        Option<zwp_primary_selection_device_manager_v1::ZwpPrimarySelectionDeviceManagerV1>,
    primary_device: Option<zwp_primary_selection_device_v1::ZwpPrimarySelectionDeviceV1>,
    primary_offer: Option<zwp_primary_selection_offer_v1::ZwpPrimarySelectionOfferV1>,
    primary_source: Option<zwp_primary_selection_source_v1::ZwpPrimarySelectionSourceV1>,
    primary_mimes: Vec<String>,
    clipboard_text: String,
    primary_text: String,
    owns_clipboard: bool,
    owns_primary: bool,
    ti_mgr: Option<zwp_text_input_manager_v3::ZwpTextInputManagerV3>,
    ti: Option<zwp_text_input_v3::ZwpTextInputV3>,
    ti_commit: String,
    ti_preedit: String,
    ti_delete_before: u32,
    ti_enabled: bool,
    ti_cursor: (usize, usize),
    last_serial: u32,
    pointer_x: f64,
    pointer_y: f64,
    pointer_down: Option<u8>,
    reported_btn: Option<u8>,
    drag_select: bool,
    click_time: Instant,
    click_btn: u8,
    click_col: usize,
    click_row: usize,
    click_count: u32,
    paste_fd: Option<OwnedFd>,
    paste_buf: Vec<u8>,
    paste_response: Option<u8>,
    input_buf: Vec<u8>,
    input_off: usize,
    emu: Emulator,
    pty: Pty,
    renderer: Renderer,
    fractional_mgr: Option<wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1>,
    viewporter: Option<wp_viewporter::WpViewporter>,
    fractional: Option<wp_fractional_scale_v1::WpFractionalScaleV1>,
    viewport: Option<wp_viewport::WpViewport>,
    scale: f64,
    compositor_scale: f64,
    manual_scale: Option<f64>,
    bell_deadline: Option<Instant>,
    repeat_rate: i32,
    repeat_delay: i32,
    repeat_key: Option<u32>,
    repeat_deadline: Option<Instant>,
    blink_enabled: bool,
    blink_interval: Duration,
    blink_on: bool,
    blink_deadline: Option<Instant>,
    dirty: bool,
    damage_all: bool,
    damage_rows: Vec<usize>,
    frame_waiting: bool,
    last_geometry: (i32, i32, i32, i32),
    last_destination: (i32, i32),
    running: bool,
    control_server: Option<ControlServer>,
    initial_title: Option<String>,
    control_title: Option<String>,
    last_title: String,
    theme_override: Option<String>,
    notif_children: Vec<Child>,
}

impl App {
    fn queue_input(&mut self, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        if self.input_off == self.input_buf.len() {
            crate::util::clear_release(&mut self.input_buf, BUFFER_RETAIN);
            self.input_off = 0;
        } else if self.input_off >= 64 * 1024 && self.input_off * 2 >= self.input_buf.len() {
            self.input_buf.drain(..self.input_off);
            self.input_off = 0;
        }
        let pending = self.input_buf.len() - self.input_off;
        let room = MAX_INPUT_QUEUE.saturating_sub(pending);
        let take = data.len().min(room);
        if take > 0 {
            self.input_buf.extend_from_slice(&data[..take]);
        }
        self.flush_input();
    }

    fn has_pending_input(&self) -> bool {
        self.input_off < self.input_buf.len()
    }

    fn flush_input(&mut self) {
        while self.input_off < self.input_buf.len() {
            match self.pty.write(&self.input_buf[self.input_off..]) {
                Ok(0) => break,
                Ok(n) => self.input_off += n,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => {
                    self.input_off = self.input_buf.len();
                    break;
                }
            }
        }
        if self.input_off >= self.input_buf.len() {
            crate::util::clear_release(&mut self.input_buf, BUFFER_RETAIN);
            self.input_off = 0;
        }
    }

    fn key_press(&mut self, keycode: u32, qh: &QueueHandle<Self>) {
        if self.blink_enabled {
            if !self.blink_on {
                self.blink_on = true;
                self.renderer.set_cursor_blink_visible(true);
                self.dirty = true;
                let (row, _) = self.emu.term.cursor();
                if !self.damage_all && row < self.emu.term.rows() {
                    self.damage_rows.push(row);
                }
            }
            self.blink_deadline = Some(Instant::now() + self.blink_interval);
        }
        let ctrl = self.keyboard.mod_active("Control");
        let shift = self.keyboard.mod_active("Shift");
        let alt = self.keyboard.mod_active("Mod1");
        let sym = self.keyboard.key_sym(keycode);
        if ctrl && shift && !alt && sym == ks::KEY_R {
            self.reload_config(qh);
            return;
        }
        if self.emu.term.search_active() {
            match sym {
                ks::KEY_Escape => self.emu.term.search_cancel(),
                ks::KEY_Return | ks::KEY_KP_Enter => {
                    self.emu.term.search_next(shift);
                }
                ks::KEY_BackSpace => self.emu.term.search_backspace(),
                _ => {
                    if let Some(text) = self.keyboard.text(keycode) {
                        self.emu.term.search_push(&text);
                    }
                }
            }
            return;
        }
        if ctrl && shift && !alt && sym == ks::KEY_F {
            self.emu.term.search_start();
            return;
        }
        if ctrl && shift && !alt && sym == ks::KEY_A {
            self.emu.term.select_all();
            return;
        }
        if ctrl && shift && !alt && (sym == ks::KEY_Up || sym == ks::KEY_Down) {
            self.emu.term.jump_prompt(sym == ks::KEY_Up);
            return;
        }
        if ctrl && shift && !alt && sym == ks::KEY_C {
            self.copy_selection(qh);
            return;
        }
        if ((ctrl && shift && !alt) || (shift && sym == ks::KEY_Insert))
            && (sym == ks::KEY_V || sym == ks::KEY_Insert)
        {
            self.start_paste(false);
            return;
        }
        if let Some(dir) = self.keyboard.zoom_action(keycode) {
            self.zoom(dir);
            return;
        }
        if let Some(up) = self.keyboard.scroll_dir(keycode) {
            if !self.emu.term.alternate_screen() {
                let page = self.emu.term.rows().saturating_sub(1).max(1);
                if up {
                    self.emu.term.scroll_view_up(page);
                } else {
                    self.emu.term.scroll_view_down(page);
                }
            }
        } else if let Some(bytes) = self
            .keyboard
            .encode(keycode, self.emu.term.cursor_keys_app())
        {
            self.emu.term.scroll_view_reset();
            self.queue_input(&bytes);
        }
    }

    fn setup_cursor(&mut self, qh: &QueueHandle<Self>) {
        if self.cursor_dev.is_some() {
            return;
        }
        if let (Some(mgr), Some(pointer)) = (self.cursor_mgr.as_ref(), self.wl_pointer.as_ref()) {
            self.cursor_dev = Some(mgr.get_pointer(pointer, qh, ()));
        }
    }

    fn setup_inputs(&mut self, qh: &QueueHandle<Self>) {
        if let (Some(dm), Some(seat)) = (self.data_mgr.as_ref(), self.wl_seat.as_ref()) {
            if self.data_device.is_none() {
                self.data_device = Some(dm.get_data_device(seat, qh, ()));
            }
        }
        if let (Some(pm), Some(seat)) = (self.primary_mgr.as_ref(), self.wl_seat.as_ref()) {
            if self.primary_device.is_none() {
                self.primary_device = Some(pm.get_device(seat, qh, ()));
            }
        }
        if let (Some(tm), Some(seat)) = (self.ti_mgr.as_ref(), self.wl_seat.as_ref()) {
            if self.ti.is_none() {
                self.ti = Some(tm.get_text_input(seat, qh, ()));
            }
        }
    }

    fn use_argb(&self) -> bool {
        self.renderer.opacity() < 0.999 && self.shm_argb
    }

    fn computed_title(&self) -> String {
        let raw = if let Some(title) = self.control_title.as_deref() {
            title.trim().to_string()
        } else if !self.emu.term.title.trim().is_empty() {
            self.emu.term.title.trim().to_string()
        } else if let Some(title) = self.initial_title.as_deref() {
            title.trim().to_string()
        } else if let Some(cwd) = self.emu.term.cwd() {
            Path::new(cwd)
                .file_name()
                .and_then(|name| name.to_str())
                .filter(|name| !name.is_empty())
                .map(|name| format!("{name} — ryuway"))
                .unwrap_or_else(|| "ryuway".to_string())
        } else {
            "ryuway".to_string()
        };
        let clean: String = raw.chars().filter(|c| !c.is_control()).take(512).collect();
        if clean.is_empty() {
            "ryuway".to_string()
        } else {
            clean
        }
    }

    fn refresh_title(&mut self) {
        let title = self.computed_title();
        if title != self.last_title {
            if let Some(toplevel) = self.toplevel.as_ref() {
                toplevel.set_title(title.clone());
            }
            self.last_title = title;
        }
    }

    fn dispatch_notification(&mut self, title: String, body: String) {
        let summary = if title.trim().is_empty() {
            "ryuway".to_string()
        } else {
            title
        };
        let mut cmd = Command::new("notify-send");
        cmd.arg("-a")
            .arg("ryuway")
            .arg("-i")
            .arg("utilities-terminal")
            .arg("--")
            .arg(&summary);
        if !body.is_empty() {
            cmd.arg(&body);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Ok(child) = cmd.spawn() {
            if self.notif_children.len() >= 8 {
                let mut old = self.notif_children.remove(0);
                let _ = old.kill();
                let _ = old.wait();
            }
            self.notif_children.push(child);
        }
    }

    fn reap_notifications(&mut self) {
        self.notif_children
            .retain_mut(|child| matches!(child.try_wait(), Ok(None)));
    }

    fn init_window(&mut self, qh: &QueueHandle<Self>) -> Result<(), String> {
        if !self.shm_xrgb && !self.shm_argb {
            return Err("compositor does not support wl_shm Xrgb8888/Argb8888".to_string());
        }
        let comp = self
            .compositor
            .as_ref()
            .ok_or("wl_compositor global missing")?;
        let wm_base = self.wm_base.as_ref().ok_or("xdg_wm_base global missing")?;
        let surface = comp.create_surface(qh, ());
        let xdg_surface = wm_base.get_xdg_surface(&surface, qh, ());
        let toplevel = xdg_surface.get_toplevel(qh, ());
        toplevel.set_app_id("ryuway".to_string());
        if let Some(vp) = self.viewporter.as_ref() {
            self.viewport = Some(vp.get_viewport(&surface, qh, ()));
        }
        if self.manual_scale.is_none() {
            if let Some(mgr) = self.fractional_mgr.as_ref() {
                self.fractional = Some(mgr.get_fractional_scale(&surface, qh, ()));
            }
        }
        surface.commit();
        self.surface = Some(surface);
        self.xdg_surface = Some(xdg_surface);
        self.toplevel = Some(toplevel);
        self.refresh_title();
        if let Some(ms) = self.manual_scale {
            self.set_scale(ms);
        }
        Ok(())
    }

    fn handle_control(&mut self, qh: &QueueHandle<Self>) {
        for _ in 0..16 {
            let accepted = match self.control_server.as_ref() {
                Some(server) => server.accept(),
                None => break,
            };
            match accepted {
                Ok(stream) => {
                    let response = match control::read_request(&stream) {
                        Ok(req) => self.apply_control(req, qh),
                        Err(e) => format!("err {}\n", e.replace(['\r', '\n'], " ")),
                    };
                    control::write_response(&stream, &response);
                    if !self.running {
                        break;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
    }

    fn apply_control(&mut self, req: Request, qh: &QueueHandle<Self>) -> String {
        match req {
            Request::Ping => format!(
                "pong {} {}\n",
                env!("CARGO_PKG_VERSION"),
                std::process::id()
            ),
            Request::Info => {
                let one_line = |s: &str| -> String {
                    s.chars()
                        .map(|c| if c.is_control() { ' ' } else { c })
                        .collect::<String>()
                        .trim()
                        .to_string()
                };
                let title = one_line(&self.computed_title());
                let cwd = one_line(self.emu.term.cwd().unwrap_or("-"));
                format!(
                    "pid={}\nversion={}\ntitle={}\ncwd={}\ncols={}\nrows={}\nscale={:.3}\nalternate_screen={}\n",
                    std::process::id(),
                    env!("CARGO_PKG_VERSION"),
                    title,
                    cwd,
                    self.emu.term.cols(),
                    self.emu.term.rows(),
                    self.scale,
                    self.emu.term.alternate_screen(),
                )
            }
            Request::SetTitle(text) => {
                self.control_title = if text.trim().is_empty() {
                    None
                } else {
                    Some(text.trim().to_string())
                };
                self.refresh_title();
                "ok\n".to_string()
            }
            Request::SendText(text) => {
                let mut bytes = Vec::with_capacity(text.len());
                let mut prev_cr = false;
                for ch in text.chars() {
                    if ch == '\r' {
                        bytes.push(b'\r');
                        prev_cr = true;
                    } else if ch == '\n' {
                        if !prev_cr {
                            bytes.push(b'\r');
                        }
                        prev_cr = false;
                    } else {
                        let mut buf = [0u8; 4];
                        bytes.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        prev_cr = false;
                    }
                }
                self.emu.term.scroll_view_reset();
                self.queue_input(&bytes);
                "ok\n".to_string()
            }
            Request::SendKeys(keys) => {
                let mut bytes = Vec::new();
                for key in keys {
                    if let Some(seq) = control::key_bytes(&key) {
                        bytes.extend_from_slice(&seq);
                    }
                }
                self.emu.term.scroll_view_reset();
                self.queue_input(&bytes);
                "ok\n".to_string()
            }
            Request::ReloadConfig => {
                self.reload_config(qh);
                "ok\n".to_string()
            }
            Request::Close => {
                self.running = false;
                "ok\n".to_string()
            }
            Request::Zoom(dir) => {
                self.zoom(dir);
                "ok\n".to_string()
            }
            Request::ScrollPrompt(backwards) => {
                self.emu.term.jump_prompt(backwards);
                "ok\n".to_string()
            }
        }
    }

    fn buffer_size(&self) -> (u32, u32) {
        let bw = ((self.width as f64) * self.scale).round().max(1.0) as u32;
        let bh = ((self.height as f64) * self.scale).round().max(1.0) as u32;
        (bw.max(1), bh.max(1))
    }

    fn set_scale(&mut self, scale: f64) {
        let effective = if self.viewport.is_some() {
            scale.clamp(0.25, 4.0)
        } else {
            1.0
        };
        if (effective - self.scale).abs() < 0.0005 {
            return;
        }
        self.scale = effective;
        let _ = self.renderer.set_output_scale(effective);
        let (w, h) = (self.width, self.height);
        if w > 0 && h > 0 {
            self.apply_size(w, h);
        }
        self.ti_cursor = (usize::MAX, usize::MAX);
    }

    fn reload_config(&mut self, qh: &QueueHandle<Self>) {
        let cfg = match crate::config::load_checked() {
            Ok(mut cfg) => {
                if let Some(theme) = self.theme_override.as_deref() {
                    let _ = crate::config::apply_theme(theme, &mut cfg.theme);
                }
                cfg
            }
            Err(e) => {
                eprintln!("ryuway: reload config: {e}");
                return;
            }
        };
        let mut new_renderer = match Renderer::new(&cfg) {
            Ok(renderer) => renderer,
            Err(e) => {
                eprintln!("ryuway: reload config: {e}");
                return;
            }
        };
        if self.viewport.is_some() {
            new_renderer.set_output_scale(self.scale);
        }
        self.renderer = new_renderer;
        self.emu.term.apply_config(&cfg);
        self.blink_enabled = cfg.cursor_blink;
        self.blink_interval = Duration::from_millis(cfg.cursor_blink_interval.max(100));
        self.blink_on = true;
        self.renderer.set_cursor_blink_visible(true);
        self.blink_deadline = if self.blink_enabled {
            Some(Instant::now() + self.blink_interval)
        } else {
            None
        };
        self.manual_scale = cfg.scale;
        if self.manual_scale.is_none() && self.fractional.is_none() {
            if let (Some(mgr), Some(surface)) =
                (self.fractional_mgr.as_ref(), self.surface.as_ref())
            {
                let mgr = mgr.clone();
                let surface = surface.clone();
                self.fractional = Some(mgr.get_fractional_scale(&surface, qh, ()));
            }
        }
        match self.manual_scale {
            Some(s) => self.set_scale(s),
            None => self.set_scale(self.compositor_scale),
        }
        let (w, h) = (self.width, self.height);
        if w > 0 && h > 0 {
            self.apply_size(w, h);
        }
        self.ti_cursor = (usize::MAX, usize::MAX);
        self.damage_all = true;
        self.damage_rows.clear();
        self.dirty = true;
    }

    fn zoom(&mut self, dir: i8) {
        if self.renderer.zoom(dir) {
            let (w, h) = (self.width, self.height);
            if w > 0 && h > 0 {
                self.apply_size(w, h);
            }
            self.ti_cursor = (usize::MAX, usize::MAX);
        }
    }

    fn apply_size(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 {
            return;
        }
        self.width = w;
        self.height = h;
        let cw_logical = self.renderer.cell_w_logical().max(1.0);
        let ch_logical = self.renderer.cell_h_logical().max(1.0);
        let avail_w = (self.width as f64
            - self.renderer.pad_left_logical()
            - self.renderer.pad_right_logical())
        .max(1.0);
        let avail_h = (self.height as f64
            - self.renderer.pad_top_logical()
            - self.renderer.pad_bottom_logical())
        .max(1.0);
        let cols = ((avail_w / cw_logical).floor() as usize).max(1);
        let rows = ((avail_h / ch_logical).floor() as usize).max(1);
        let cw_cells = cw_logical.round().max(1.0) as usize;
        let ch_cells = ch_logical.round().max(1.0) as usize;
        self.emu.term.set_cell_size(cw_cells, ch_cells);
        let px_w = (cols * self.renderer.cell_w).min(u16::MAX as usize) as u16;
        let px_h = (rows * self.renderer.cell_h).min(u16::MAX as usize) as u16;
        if cols != self.emu.term.cols() || rows != self.emu.term.rows() {
            self.emu.term.resize(cols, rows, px_w, px_h);
            let _ = self.pty.resize(cols, rows, px_w, px_h);
        } else {
            self.emu.term.set_pixel_size(px_w, px_h);
        }
        self.damage_all = true;
        self.dirty = true;
    }

    fn create_buffer(&mut self, w: u32, h: u32, qh: &QueueHandle<Self>) -> Result<usize, String> {
        let len = w as usize * h as usize * 4;
        let raw_fd = unsafe {
            libc::memfd_create(
                b"ryuway\0".as_ptr() as *const libc::c_char,
                libc::MFD_CLOEXEC,
            )
        };
        if raw_fd < 0 {
            return Err(format!("memfd_create: {}", std::io::Error::last_os_error()));
        }
        let fd = unsafe { OwnedFd::from_raw_fd(raw_fd) };
        if unsafe { libc::ftruncate(fd.as_raw_fd(), len as libc::off_t) } < 0 {
            return Err(format!("ftruncate: {}", std::io::Error::last_os_error()));
        }
        let busy = Arc::new(AtomicBool::new(true));
        let argb = self.use_argb();
        let shm = self.shm.as_ref().ok_or("wl_shm global missing")?;
        let pool = shm.create_pool(fd.as_fd(), len as i32, qh, ());
        let buffer = pool.create_buffer(
            0,
            w as i32,
            h as i32,
            (w * 4) as i32,
            if argb {
                wl_shm::Format::Argb8888
            } else {
                wl_shm::Format::Xrgb8888
            },
            qh,
            busy.clone(),
        );
        pool.destroy();
        self.buffers.push(ShmBuffer {
            buffer,
            fd,
            width: w,
            height: h,
            argb,
            busy,
            valid: false,
        });
        Ok(self.buffers.len() - 1)
    }

    fn draw(&mut self, qh: &QueueHandle<Self>) -> Result<(), String> {
        let (w, h) = self.buffer_size();
        if self.width == 0 || self.height == 0 {
            self.dirty = false;
            return Ok(());
        }
        let damage_all = std::mem::take(&mut self.damage_all);
        let mut damage_rows = std::mem::take(&mut self.damage_rows);
        damage_rows.sort_unstable();
        damage_rows.dedup();
        let want_argb = self.use_argb();
        // Reclaim buffers from older sizes/formats once compositor releases them.
        self.buffers.retain(|b| {
            let keep = b.width == w && b.height == h && b.argb == want_argb;
            keep || b.busy.load(Ordering::Acquire)
        });
        let mut chosen: Option<usize> = None;
        let mut matching = 0usize;
        for (i, b) in self.buffers.iter().enumerate() {
            if b.width == w && b.height == h && b.argb == want_argb {
                matching += 1;
                if !b.busy.load(Ordering::Acquire) {
                    chosen = Some(i);
                    break;
                }
            }
        }
        let idx = match chosen {
            Some(i) => i,
            None => {
                if matching >= 1 {
                    // Keep the damage pending until the compositor releases the buffer.
                    self.damage_all = damage_all;
                    self.damage_rows = damage_rows;
                    self.dirty = true;
                    return Ok(());
                }
                self.create_buffer(w, h, qh)?
            }
        };
        let full = damage_all || !self.buffers[idx].valid;
        if !full && damage_rows.is_empty() {
            self.dirty = false;
            return Ok(());
        }
        {
            let Self {
                buffers,
                renderer,
                emu,
                shm_argb,
                ..
            } = self;
            let b = &mut buffers[idx];
            let pixels = (w as usize) * (h as usize);
            let mut mapping = ShmMapping::new(&b.fd, pixels)?;
            let slice = mapping.slice(pixels);
            let rows = emu.term.rows();
            let use_alpha = renderer.opacity() < 0.999 && *shm_argb;
            if full {
                let bg = if use_alpha {
                    emu.term.theme().bg
                } else {
                    0xff00_0000 | emu.term.theme().bg
                };
                let pad_t = renderer.pad_top_px().min(h as usize);
                let grid_bottom = (pad_t
                    + rows.saturating_mul(renderer.cell_h))
                .min(h as usize);
                if pad_t > 0 {
                    slice[..pad_t * w as usize].fill(bg);
                }
                if grid_bottom < h as usize {
                    slice[grid_bottom * w as usize..].fill(bg);
                }
                for row in 0..rows {
                    renderer.render_row(&emu.term, slice, w as usize, h as usize, row);
                }
                renderer.render_images(&emu.term, slice, w as usize, h as usize, 0, h as usize);
                if use_alpha {
                    renderer.apply_alpha_rows(slice, w as usize, 0, h as usize);
                }
            } else {
                let chh = renderer.cell_h;
                let pad_t = renderer.pad_top_px();
                let mut i = 0usize;
                while i < damage_rows.len() {
                    let start = damage_rows[i];
                    let mut end = start;
                    let mut j = i + 1;
                    while j < damage_rows.len() && damage_rows[j] == end + 1 {
                        end = damage_rows[j];
                        j += 1;
                    }
                    i = j;
                    if start >= rows || chh == 0 {
                        continue;
                    }
                    let end = end.min(rows - 1);
                    for row in start..=end {
                        renderer.render_row(&emu.term, slice, w as usize, h as usize, row);
                    }
                    let y0 = pad_t + start.saturating_mul(chh);
                    if y0 >= h as usize {
                        continue;
                    }
                    let y1 = (pad_t + (end + 1).saturating_mul(chh)).min(h as usize);
                    renderer.render_images(
                        &emu.term,
                        slice,
                        w as usize,
                        h as usize,
                        y0,
                        y1,
                    );
                    if use_alpha {
                        renderer.apply_alpha_rows(slice, w as usize, y0, y1);
                    }
                }
            }
            b.valid = true;
            b.busy.store(true, Ordering::Release);
        }
        let buffer = self.buffers[idx].buffer.clone();
        let surface = self.surface.as_ref().ok_or("no wl_surface")?;
        let xdg_surface = self.xdg_surface.as_ref().ok_or("no xdg_surface")?;
        let geom = (0, 0, self.width as i32, self.height as i32);
        if self.last_geometry != geom {
            xdg_surface.set_window_geometry(geom.0, geom.1, geom.2, geom.3);
            self.last_geometry = geom;
        }
        surface.attach(Some(&buffer), 0, 0);
        if full {
            surface.damage_buffer(0, 0, w as i32, h as i32);
        } else {
            let pad_t = self.renderer.pad_top_px();
            let chh = self.renderer.cell_h;
            let rows = self.emu.term.rows();
            let mut i = 0usize;
            while i < damage_rows.len() {
                let start = damage_rows[i];
                let mut end = start;
                let mut j = i + 1;
                while j < damage_rows.len() && damage_rows[j] == end + 1 {
                    end = damage_rows[j];
                    j += 1;
                }
                i = j;
                if start >= rows || chh == 0 {
                    continue;
                }
                let end = end.min(rows - 1);
                let y = pad_t + start.saturating_mul(chh);
                if y >= h as usize {
                    continue;
                }
                let y1 = (pad_t + (end + 1).saturating_mul(chh)).min(h as usize);
                surface.damage_buffer(0, y as i32, w as i32, (y1 - y) as i32);
            }
        }
        if let Some(viewport) = self.viewport.as_ref() {
            let dest = (self.width as i32, self.height as i32);
            if self.last_destination != dest {
                viewport.set_destination(dest.0, dest.1);
                self.last_destination = dest;
            }
        }
        let _cb = surface.frame(qh, ());
        self.frame_waiting = true;
        surface.commit();
        self.dirty = false;
        damage_rows.clear();
        self.damage_rows = damage_rows;
        Ok(())
    }

    fn set_clipboard_source(&mut self, qh: &QueueHandle<Self>, primary: bool) {
        if primary {
            let Some(mgr) = self.primary_mgr.clone() else {
                return;
            };
            if let Some(old) = self.primary_source.take() {
                if old.is_alive() {
                    old.destroy();
                }
            }
            let source = mgr.create_source(qh, ());
            for mime in TEXT_MIMES {
                source.offer(mime.to_string());
            }
            if let Some(dev) = self.primary_device.as_ref() {
                dev.set_selection(Some(&source), self.last_serial);
            }
            self.primary_source = Some(source);
            self.owns_primary = true;
        } else {
            let Some(mgr) = self.data_mgr.clone() else {
                return;
            };
            if let Some(old) = self.data_source.take() {
                if old.is_alive() {
                    old.destroy();
                }
            }
            let source = mgr.create_data_source(qh, ());
            for mime in TEXT_MIMES {
                source.offer(mime.to_string());
            }
            if let Some(dev) = self.data_device.as_ref() {
                dev.set_selection(Some(&source), self.last_serial);
            }
            self.data_source = Some(source);
            self.owns_clipboard = true;
        }
    }

    fn copy_selection(&mut self, qh: &QueueHandle<Self>) {
        let Some(text) = self.emu.term.selection_text() else {
            return;
        };
        if text.is_empty() {
            return;
        }
        self.clipboard_text = text.clone();
        self.primary_text = text;
        self.set_clipboard_source(qh, false);
        self.set_clipboard_source(qh, true);
    }

    fn set_primary_selection(&mut self, qh: &QueueHandle<Self>) {
        let Some(text) = self.emu.term.selection_text() else {
            return;
        };
        if text.is_empty() {
            return;
        }
        self.primary_text = text;
        self.set_clipboard_source(qh, true);
    }

    fn pick_mime(mimes: &[String]) -> String {
        for want in TEXT_MIMES {
            if mimes.iter().any(|m| m == want) {
                return want.to_string();
            }
        }
        mimes
            .first()
            .cloned()
            .unwrap_or_else(|| "text/plain;charset=utf-8".to_string())
    }

    fn pick_drag_mime(mimes: &[String]) -> Option<String> {
        if mimes.iter().any(|m| m == "text/uri-list") {
            return Some("text/uri-list".to_string());
        }
        for want in TEXT_MIMES {
            if mimes.iter().any(|m| m == want) {
                return Some(want.to_string());
            }
        }
        None
    }

    fn finish_drop(&mut self) {
        self.drop_fd = None;
        if let Some(offer) = self.drop_offer.take() {
            if offer.is_alive() {
                offer.finish();
                offer.destroy();
            }
        }
        let raw = String::from_utf8_lossy(&self.drop_buf).into_owned();
        crate::util::clear_release(&mut self.drop_buf, BUFFER_RETAIN);
        let uri = std::mem::take(&mut self.drop_is_uri);
        let text = crate::drop_text_to_paste(&raw, uri);
        if text.is_empty() {
            return;
        }
        let bytes = self.emu.term.paste_bytes(&text);
        self.queue_input(&bytes);
    }

    fn set_clipboard_text(&mut self, qh: &QueueHandle<Self>, primary: bool, text: String) {
        if primary {
            self.primary_text = text;
        } else {
            self.clipboard_text = text;
        }
        self.set_clipboard_source(qh, primary);
    }

    fn own_selection_text(&self, primary: bool) -> Option<String> {
        if primary && self.owns_primary && self.primary_offer.is_none() {
            Some(self.primary_text.clone())
        } else if !primary && self.owns_clipboard && self.data_offer.is_none() {
            Some(self.clipboard_text.clone())
        } else {
            None
        }
    }

    fn start_read_selection(&mut self, primary: bool, response: Option<u8>) -> bool {
        let mimes = if primary {
            &self.primary_mimes
        } else {
            &self.offer_mimes
        };
        let mime = Self::pick_mime(mimes);
        let mut fds = [0 as libc::c_int; 2];
        if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } < 0 {
            return false;
        }
        let rfd = unsafe { OwnedFd::from_raw_fd(fds[0]) };
        let wfd = unsafe { OwnedFd::from_raw_fd(fds[1]) };
        let started = if primary {
            if let Some(offer) = self.primary_offer.as_ref() {
                offer.receive(mime, wfd.as_fd());
                true
            } else {
                false
            }
        } else if let Some(offer) = self.data_offer.as_ref() {
            offer.receive(mime, wfd.as_fd());
            true
        } else {
            false
        };
        drop(wfd);
        if started {
            self.paste_fd = Some(rfd);
            crate::util::clear_release(&mut self.paste_buf, BUFFER_RETAIN);
            self.paste_response = response;
        }
        started
    }

    fn start_paste(&mut self, primary: bool) {
        if let Some(text) = self.own_selection_text(primary) {
            let bytes = self.emu.term.paste_bytes(&text);
            self.queue_input(&bytes);
            return;
        }
        let _ = self.start_read_selection(primary, None);
    }

    fn start_osc52_load(&mut self, primary: bool, selector: u8) {
        if let Some(text) = self.own_selection_text(primary) {
            self.emu.term.respond_clipboard(selector, &text);
            return;
        }
        if !self.start_read_selection(primary, Some(selector)) {
            self.emu.term.respond_clipboard(selector, "");
        }
    }

    fn finish_paste(&mut self) {
        self.paste_fd = None;
        let text = String::from_utf8_lossy(&self.paste_buf).into_owned();
        crate::util::clear_release(&mut self.paste_buf, BUFFER_RETAIN);
        if let Some(selector) = self.paste_response.take() {
            self.emu.term.respond_clipboard(selector, &text);
            return;
        }
        if text.is_empty() {
            return;
        }
        let bytes = self.emu.term.paste_bytes(&text);
        self.queue_input(&bytes);
    }

    fn cell_at(&self, x: f64, y: f64) -> (usize, usize) {
        let cols = self.emu.term.cols();
        let rows = self.emu.term.rows();
        let cw = self.renderer.cell_w_logical().max(1.0);
        let ch = self.renderer.cell_h_logical().max(1.0);
        let x = x - self.renderer.pad_left_logical();
        let y = y - self.renderer.pad_top_logical();
        let col = (((x.max(0.0)) / cw).floor() as usize).min(cols - 1);
        let row = (((y.max(0.0)) / ch).floor() as usize).min(rows - 1);
        (row, col)
    }

    fn pointer_button(&mut self, btn: u8, pressed: bool) {
        let (row, col) = self.cell_at(self.pointer_x, self.pointer_y);
        let shift = self.keyboard.mod_active("Shift");
        let ctrl = self.keyboard.mod_active("Control");
        let mods = self.keyboard.mouse_mods();
        if pressed {
            if btn == 1 && ctrl && !shift {
                if let Some(url) = self.emu.term.url_at(row, col) {
                    crate::open_url(&url);
                    return;
                }
            }
            if self.emu.term.mouse_reporting() && !shift {
                if self.emu.term.mouse_button(btn, true, col, row, mods) {
                    self.reported_btn = Some(btn);
                    self.pointer_down = Some(btn);
                }
                return;
            }
            if btn == 2 {
                self.start_paste(true);
                return;
            }
            if btn == 1 {
                let now = Instant::now();
                if self.click_btn == 1
                    && self.click_col == col
                    && self.click_row == row
                    && now.duration_since(self.click_time) < Duration::from_millis(400)
                {
                    self.click_count = (self.click_count + 1).min(3);
                } else {
                    self.click_count = 1;
                }
                self.click_btn = 1;
                self.click_col = col;
                self.click_row = row;
                self.click_time = now;
                match self.click_count {
                    2 => {
                        self.emu.term.select_word(row, col);
                        self.drag_select = false;
                    }
                    3 => {
                        self.emu.term.select_line(row);
                        self.drag_select = false;
                    }
                    _ => {
                        self.emu.term.start_selection(row, col);
                        self.drag_select = true;
                    }
                }
                self.pointer_down = Some(1);
            } else {
                self.emu.term.clear_selection();
            }
        } else {
            if self.reported_btn == Some(btn) {
                self.emu.term.mouse_button(btn, false, col, row, mods);
                self.reported_btn = None;
            } else if self.drag_select && btn == 1 {
                self.drag_select = false;
            }
            if self.pointer_down == Some(btn) {
                self.pointer_down = None;
            }
        }
    }

    fn pointer_motion(&mut self, x: f64, y: f64, qh: &QueueHandle<Self>) {
        self.pointer_x = x;
        self.pointer_y = y;
        let (row, col) = self.cell_at(x, y);
        let mods = self.keyboard.mouse_mods();
        if self.drag_select {
            if self.pointer_down == Some(1) {
                let ch = self.renderer.cell_h_logical().max(1.0);
                let rows = self.emu.term.rows();
                let top_edge = self.renderer.pad_top_logical() + ch;
                let bottom_edge = self.height as f64 - self.renderer.pad_bottom_logical() - ch;
                if y < top_edge {
                    self.emu.term.scroll_view_up(1);
                    self.emu.term.update_selection(0, col);
                } else if y >= bottom_edge {
                    self.emu.term.scroll_view_down(1);
                    self.emu.term.update_selection(rows.saturating_sub(1), col);
                } else {
                    self.emu.term.update_selection(row, col);
                }
            }
            return;
        }
        if self.emu.term.mouse_reporting() && !self.keyboard.mod_active("Shift") {
            let held = self.pointer_down;
            if held.is_some() || self.emu.term.mouse_reporting() {
                self.emu.term.mouse_motion(col, row, held, mods);
            }
        }
        let _ = qh;
    }

    fn pointer_axis(&mut self, axis: WEnum<wl_pointer::Axis>, value: f64) {
        if value == 0.0 {
            return;
        }
        let (row, col) = self.cell_at(self.pointer_x, self.pointer_y);
        let vertical = matches!(axis, WEnum::Value(wl_pointer::Axis::VerticalScroll));
        if !vertical {
            return;
        }
        let up = value < 0.0;
        let mods = self.keyboard.mouse_mods();
        if self.emu.term.mouse_reporting() && !self.keyboard.mod_active("Shift") {
            self.emu.term.mouse_wheel(up, col, row, mods);
            return;
        }
        let steps = ((value.abs() / 15.0).round() as usize).max(1);
        if self.emu.term.alternate_screen() {
            if self.emu.term.alt_scroll_enabled() {
                let seq: &[u8] = if up {
                    if self.emu.term.cursor_keys_app() {
                        b"\x1bOA"
                    } else {
                        b"\x1b[A"
                    }
                } else if self.emu.term.cursor_keys_app() {
                    b"\x1bOB"
                } else {
                    b"\x1b[B"
                };
                for _ in 0..steps.min(3) {
                    self.queue_input(seq);
                }
            }
        } else {
            if up {
                self.emu.term.scroll_view_up(3 * steps);
            } else {
                self.emu.term.scroll_view_down(3 * steps);
            }
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for App {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_compositor" => {
                    state.compositor = Some(registry.bind::<wl_compositor::WlCompositor, _, _>(
                        name,
                        version.min(4),
                        qh,
                        (),
                    ));
                }
                "wl_shm" => {
                    state.shm =
                        Some(registry.bind::<wl_shm::WlShm, _, _>(name, version.min(1), qh, ()));
                }
                "xdg_wm_base" => {
                    state.wm_base = Some(registry.bind::<xdg_wm_base::XdgWmBase, _, _>(
                        name,
                        version.min(2),
                        qh,
                        (),
                    ));
                }
                "wl_seat" => {
                    let seat = registry.bind::<wl_seat::WlSeat, _, _>(name, version.min(7), qh, ());
                    state.wl_seat = Some(seat);
                    state.setup_inputs(qh);
                }
                "wp_cursor_shape_manager_v1" => {
                    state.cursor_mgr = Some(
                        registry.bind::<wp_cursor_shape_manager_v1::WpCursorShapeManagerV1, _, _>(
                            name,
                            version.min(1),
                            qh,
                            (),
                        ),
                    );
                    state.setup_cursor(qh);
                }
                "wl_data_device_manager" => {
                    state.data_mgr = Some(
                        registry.bind::<wl_data_device_manager::WlDataDeviceManager, _, _>(
                            name,
                            version.min(3),
                            qh,
                            (),
                        ),
                    );
                    state.setup_inputs(qh);
                }
                "zwp_primary_selection_device_manager_v1" => {
                    state.primary_mgr = Some(registry.bind::<
                        zwp_primary_selection_device_manager_v1::ZwpPrimarySelectionDeviceManagerV1,
                        _,
                        _,
                    >(name, version.min(1), qh, ()));
                    state.setup_inputs(qh);
                }
                "zwp_text_input_manager_v3" => {
                    state.ti_mgr = Some(
                        registry.bind::<zwp_text_input_manager_v3::ZwpTextInputManagerV3, _, _>(
                            name,
                            version.min(1),
                            qh,
                            (),
                        ),
                    );
                    state.setup_inputs(qh);
                }
                "wp_fractional_scale_manager_v1" => {
                    state.fractional_mgr = Some(registry.bind::<
                        wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
                        _,
                        _,
                    >(name, version.min(1), qh, ()));
                }
                "wp_viewporter" => {
                    state.viewporter = Some(registry.bind::<wp_viewporter::WpViewporter, _, _>(
                        name,
                        version.min(1),
                        qh,
                        (),
                    ));
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_shm::WlShm, ()> for App {
    fn event(
        state: &mut Self,
        _: &wl_shm::WlShm,
        event: wl_shm::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_shm::Event::Format {
            format: WEnum::Value(f),
        } = event
        {
            if f == wl_shm::Format::Xrgb8888 {
                state.shm_xrgb = true;
            } else if f == wl_shm::Format::Argb8888 {
                state.shm_argb = true;
            }
        }
    }
}

impl Dispatch<wl_buffer::WlBuffer, Arc<AtomicBool>> for App {
    fn event(
        _: &mut Self,
        _: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        data: &Arc<AtomicBool>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_buffer::Event::Release = event {
            data.store(false, Ordering::Release);
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for App {
    fn event(
        state: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(caps),
        } = event
        {
            if caps.contains(wl_seat::Capability::Keyboard) && state.wl_keyboard.is_none() {
                state.wl_keyboard = Some(seat.get_keyboard(qh, ()));
            }
            if caps.contains(wl_seat::Capability::Pointer) && state.wl_pointer.is_none() {
                state.wl_pointer = Some(seat.get_pointer(qh, ()));
                state.setup_cursor(qh);
            }
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for App {
    fn event(
        state: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Keymap {
                format: WEnum::Value(fmt),
                fd,
                size,
            } => {
                if fmt == wl_keyboard::KeymapFormat::XkbV1 {
                    state
                        .keyboard
                        .set_keymap_fd(fd, size as usize, xkb::KEYMAP_FORMAT_TEXT_V1);
                }
            }
            wl_keyboard::Event::Enter { serial, .. } => {
                state.last_serial = serial;
                state.emu.term.focus_report(true);
            }
            wl_keyboard::Event::Leave { .. } => {
                state.keyboard.set_mask(0, 0, 0, 0);
                state.repeat_key = None;
                state.repeat_deadline = None;
                state.emu.term.focus_report(false);
            }
            wl_keyboard::Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => {
                state
                    .keyboard
                    .set_mask(mods_depressed, mods_latched, mods_locked, group);
            }
            wl_keyboard::Event::Key {
                serial,
                key,
                state: WEnum::Value(key_state),
                ..
            } => {
                if serial != 0 {
                    state.last_serial = serial;
                }
                let keycode = key + 8;
                if key_state == wl_keyboard::KeyState::Pressed {
                    state.key_press(keycode, qh);
                    state.repeat_key = Some(keycode);
                    if state.repeat_rate > 0 {
                        let delay = state.repeat_delay.max(1) as u64;
                        state.repeat_deadline = Some(Instant::now() + Duration::from_millis(delay));
                    } else {
                        state.repeat_deadline = None;
                    }
                } else if state.repeat_key == Some(keycode) {
                    state.repeat_key = None;
                    state.repeat_deadline = None;
                }
            }
            wl_keyboard::Event::RepeatInfo { rate, delay } => {
                state.repeat_rate = rate.max(0);
                state.repeat_delay = delay.max(1);
                if state.repeat_rate == 0 {
                    state.repeat_deadline = None;
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for App {
    fn event(
        state: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter {
                serial,
                surface_x,
                surface_y,
                ..
            } => {
                state.last_serial = serial;
                state.pointer_x = surface_x;
                state.pointer_y = surface_y;
                if let Some(dev) = state.cursor_dev.as_ref() {
                    dev.set_shape(serial, wp_cursor_shape_device_v1::Shape::Text);
                }
            }
            wl_pointer::Event::Leave { .. } => {
                state.drag_select = false;
                state.pointer_down = None;
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                state.pointer_motion(surface_x, surface_y, qh);
            }
            wl_pointer::Event::Button {
                serial,
                button,
                state: WEnum::Value(btn_state),
                ..
            } => {
                state.last_serial = serial;
                let pressed = btn_state == wl_pointer::ButtonState::Pressed;
                let mapped = match button {
                    0x110 => Some(1u8),
                    0x112 => Some(2u8),
                    0x111 => Some(3u8),
                    _ => None,
                };
                if let Some(btn) = mapped {
                    let was_reported = state.reported_btn;
                    state.pointer_button(btn, pressed);
                    if !pressed
                        && btn == 1
                        && was_reported.is_none()
                        && state.emu.term.has_selection()
                    {
                        state.set_primary_selection(qh);
                    }
                }
            }
            wl_pointer::Event::Axis { axis, value, .. } => {
                state.pointer_axis(axis, value);
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_data_device_manager::WlDataDeviceManager, ()> for App {
    fn event(
        _: &mut Self,
        _: &wl_data_device_manager::WlDataDeviceManager,
        _: wl_data_device_manager::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_data_device::WlDataDevice, ()> for App {
    event_created_child!(App, wl_data_device::WlDataDevice, [
        0 => (wl_data_offer::WlDataOffer, ()),
    ]);

    fn event(
        state: &mut Self,
        _: &wl_data_device::WlDataDevice,
        event: wl_data_device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_device::Event::DataOffer { id } => {
                if let Some(old) = state.pending_offer.take() {
                    if old.id() != id.id() && old.is_alive() {
                        old.destroy();
                    }
                }
                state.pending_mimes.clear();
                state.pending_offer = Some(id);
            }
            wl_data_device::Event::Enter { serial, id, .. } => {
                if let Some(old) = state.drag_offer.take() {
                    if old.is_alive() {
                        old.destroy();
                    }
                }
                state.drag_mimes = std::mem::take(&mut state.pending_mimes);
                if let Some(p) = state.pending_offer.take() {
                    let same = id.as_ref().map(|i| i.id() == p.id()).unwrap_or(false);
                    if !same && p.is_alive() {
                        p.destroy();
                    }
                }
                state.drag_offer = id;
                state.drag_serial = serial;
                state.drag_active = true;
                if let Some(offer) = state.drag_offer.as_ref() {
                    if let Some(mime) = Self::pick_drag_mime(&state.drag_mimes) {
                        offer.set_actions(
                            wl_data_device_manager::DndAction::Copy,
                            wl_data_device_manager::DndAction::Copy,
                        );
                        offer.accept(serial, Some(mime));
                    }
                }
            }
            wl_data_device::Event::Leave { .. } => {
                state.drag_active = false;
                state.drag_mimes.clear();
                if let Some(old) = state.drag_offer.take() {
                    if old.is_alive() {
                        old.destroy();
                    }
                }
            }
            wl_data_device::Event::Motion { .. } => {}
            wl_data_device::Event::Drop { .. } => {
                state.drag_active = false;
                let Some(offer) = state.drag_offer.take() else {
                    return;
                };
                let Some(mime) = Self::pick_drag_mime(&state.drag_mimes) else {
                    if offer.is_alive() {
                        offer.destroy();
                    }
                    return;
                };
                let mut fds = [0 as libc::c_int; 2];
                if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } < 0
                {
                    if offer.is_alive() {
                        offer.destroy();
                    }
                    return;
                }
                let rfd = unsafe { OwnedFd::from_raw_fd(fds[0]) };
                let wfd = unsafe { OwnedFd::from_raw_fd(fds[1]) };
                let is_uri = mime == "text/uri-list";
                offer.accept(state.drag_serial, Some(mime.clone()));
                offer.set_actions(
                    wl_data_device_manager::DndAction::Copy,
                    wl_data_device_manager::DndAction::Copy,
                );
                offer.receive(mime, wfd.as_fd());
                drop(wfd);
                state.drop_fd = Some(rfd);
                crate::util::clear_release(&mut state.drop_buf, BUFFER_RETAIN);
                state.drop_is_uri = is_uri;
                state.drop_offer = Some(offer);
            }
            wl_data_device::Event::Selection { id } => {
                if let Some(old) = state.data_offer.take() {
                    if old.is_alive() {
                        old.destroy();
                    }
                }
                state.offer_mimes = std::mem::take(&mut state.pending_mimes);
                match id {
                    Some(id) => {
                        if let Some(p) = state.pending_offer.take() {
                            if p.id() != id.id() && p.is_alive() {
                                p.destroy();
                            }
                        }
                        state.data_offer = Some(id);
                        state.owns_clipboard = false;
                    }
                    None => {
                        if let Some(p) = state.pending_offer.take() {
                            if p.is_alive() {
                                p.destroy();
                            }
                        }
                        state.offer_mimes.clear();
                    }
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_data_offer::WlDataOffer, ()> for App {
    fn event(
        state: &mut Self,
        offer: &wl_data_offer::WlDataOffer,
        event: wl_data_offer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_data_offer::Event::Offer { mime_type } = event {
            let target = if state
                .pending_offer
                .as_ref()
                .map(|o| o.id() == offer.id())
                .unwrap_or(false)
            {
                &mut state.pending_mimes
            } else if state
                .drag_offer
                .as_ref()
                .map(|o| o.id() == offer.id())
                .unwrap_or(false)
            {
                &mut state.drag_mimes
            } else {
                &mut state.offer_mimes
            };
            if !target.contains(&mime_type) {
                target.push(mime_type);
            }
        }
    }
}

impl Dispatch<wl_data_source::WlDataSource, ()> for App {
    fn event(
        state: &mut Self,
        source: &wl_data_source::WlDataSource,
        event: wl_data_source::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_source::Event::Send { mime_type, fd } => {
                let _ = mime_type;
                let mut file = std::fs::File::from(fd);
                let _ = file.write_all(state.clipboard_text.as_bytes());
            }
            wl_data_source::Event::Cancelled => {
                if state
                    .data_source
                    .as_ref()
                    .map(|s| s.id() == source.id())
                    .unwrap_or(false)
                {
                    state.data_source = None;
                    state.owns_clipboard = false;
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<zwp_primary_selection_device_manager_v1::ZwpPrimarySelectionDeviceManagerV1, ()>
    for App
{
    fn event(
        _: &mut Self,
        _: &zwp_primary_selection_device_manager_v1::ZwpPrimarySelectionDeviceManagerV1,
        _: zwp_primary_selection_device_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<zwp_primary_selection_device_v1::ZwpPrimarySelectionDeviceV1, ()> for App {
    event_created_child!(App, zwp_primary_selection_device_v1::ZwpPrimarySelectionDeviceV1, [
        0 => (zwp_primary_selection_offer_v1::ZwpPrimarySelectionOfferV1, ()),
    ]);

    fn event(
        state: &mut Self,
        _: &zwp_primary_selection_device_v1::ZwpPrimarySelectionDeviceV1,
        event: zwp_primary_selection_device_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_primary_selection_device_v1::Event::DataOffer { offer } => {
                if let Some(old) = state.primary_offer.take() {
                    if old.id() != offer.id() && old.is_alive() {
                        old.destroy();
                    }
                }
                state.primary_mimes.clear();
                state.primary_offer = Some(offer);
                state.owns_primary = false;
            }
            zwp_primary_selection_device_v1::Event::Selection { id } => {
                if id.is_some() {
                    state.owns_primary = false;
                } else {
                    state.primary_mimes.clear();
                    if let Some(old) = state.primary_offer.take() {
                        if old.is_alive() {
                            old.destroy();
                        }
                    }
                }
                state.primary_offer = id;
            }
            _ => {}
        }
    }
}

impl Dispatch<zwp_primary_selection_offer_v1::ZwpPrimarySelectionOfferV1, ()> for App {
    fn event(
        state: &mut Self,
        _: &zwp_primary_selection_offer_v1::ZwpPrimarySelectionOfferV1,
        event: zwp_primary_selection_offer_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwp_primary_selection_offer_v1::Event::Offer { mime_type } = event {
            if !state.primary_mimes.contains(&mime_type) {
                state.primary_mimes.push(mime_type);
            }
        }
    }
}

impl Dispatch<zwp_primary_selection_source_v1::ZwpPrimarySelectionSourceV1, ()> for App {
    fn event(
        state: &mut Self,
        source: &zwp_primary_selection_source_v1::ZwpPrimarySelectionSourceV1,
        event: zwp_primary_selection_source_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_primary_selection_source_v1::Event::Send { mime_type, fd } => {
                let _ = mime_type;
                let mut file = std::fs::File::from(fd);
                let _ = file.write_all(state.primary_text.as_bytes());
            }
            zwp_primary_selection_source_v1::Event::Cancelled => {
                if state
                    .primary_source
                    .as_ref()
                    .map(|s| s.id() == source.id())
                    .unwrap_or(false)
                {
                    state.primary_source = None;
                    state.owns_primary = false;
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<zwp_text_input_manager_v3::ZwpTextInputManagerV3, ()> for App {
    fn event(
        _: &mut Self,
        _: &zwp_text_input_manager_v3::ZwpTextInputManagerV3,
        _: zwp_text_input_manager_v3::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<zwp_text_input_v3::ZwpTextInputV3, ()> for App {
    fn event(
        state: &mut Self,
        ti: &zwp_text_input_v3::ZwpTextInputV3,
        event: zwp_text_input_v3::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_text_input_v3::Event::Enter { .. } => {
                let (row, col) = state.emu.term.cursor();
                let cw = state.renderer.cell_w_logical();
                let ch = state.renderer.cell_h_logical();
                let x = (state.renderer.pad_left_logical() + col as f64 * cw).round() as i32;
                let y = (state.renderer.pad_top_logical() + row as f64 * ch).round() as i32;
                ti.enable();
                ti.set_cursor_rectangle(
                    x,
                    y,
                    cw.round().max(1.0) as i32,
                    ch.round().max(1.0) as i32,
                );
                ti.commit();
                state.ti_enabled = true;
                state.ti_cursor = (row, col);
            }
            zwp_text_input_v3::Event::Leave { .. } => {
                ti.disable();
                ti.commit();
                state.ti_enabled = false;
                state.ti_preedit.clear();
                state.emu.term.set_preedit(String::new());
            }
            zwp_text_input_v3::Event::PreeditString { text, .. } => {
                state.ti_preedit = text.unwrap_or_default();
            }
            zwp_text_input_v3::Event::CommitString { text } => {
                if let Some(t) = text {
                    state.ti_commit.push_str(&t);
                }
            }
            zwp_text_input_v3::Event::DeleteSurroundingText {
                before_length,
                after_length,
            } => {
                let _ = after_length;
                state.ti_delete_before = state.ti_delete_before.saturating_add(before_length);
            }
            zwp_text_input_v3::Event::Done { serial } => {
                let _ = serial;
                if state.ti_delete_before > 0 {
                    let n = (state.ti_delete_before as usize).min(256);
                    let bytes = [0x7f; 256];
                    state.queue_input(&bytes[..n]);
                    state.ti_delete_before = 0;
                }
                if !state.ti_commit.is_empty() {
                    let text = std::mem::take(&mut state.ti_commit);
                    state.queue_input(text.as_bytes());
                }
                let preedit = std::mem::take(&mut state.ti_preedit);
                state.emu.term.set_preedit(preedit);
            }
            _ => {}
        }
    }
}

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for App {
    fn event(
        _: &mut Self,
        wm_base: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            wm_base.pong(serial);
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, ()> for App {
    fn event(
        state: &mut Self,
        xdg_surface: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            xdg_surface.ack_configure(serial);
            let (w, h) = match state.pending_size.take() {
                Some((w, h)) if w > 0 && h > 0 => (w as u32, h as u32),
                _ => {
                    if state.width > 0 && state.height > 0 {
                        (state.width, state.height)
                    } else {
                        state.initial_size
                    }
                }
            };
            state.configured = true;
            state.apply_size(w, h);
            state.damage_all = true;
            state.dirty = true;
        }
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, ()> for App {
    fn event(
        state: &mut Self,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_toplevel::Event::Configure { width, height, .. } => {
                state.pending_size = Some((width.max(0) as u32, height.max(0) as u32));
            }
            xdg_toplevel::Event::Close => {
                state.running = false;
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_callback::WlCallback, ()> for App {
    fn event(
        state: &mut Self,
        _callback: &wl_callback::WlCallback,
        event: wl_callback::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_callback::Event::Done { .. } = event {
            state.frame_waiting = false;
            if state.dirty {
                // Wake the main loop; pending damage is already recorded.
            }
        }
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for App {
    fn event(
        state: &mut Self,
        _: &wl_surface::WlSurface,
        event: wl_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_surface::Event::PreferredBufferScale { factor } = event {
            if state.fractional.is_none() {
                state.compositor_scale = factor as f64;
                if state.manual_scale.is_none() {
                    state.set_scale(factor as f64);
                }
            }
        }
    }
}

impl Dispatch<wp_fractional_scale_v1::WpFractionalScaleV1, ()> for App {
    fn event(
        state: &mut Self,
        _: &wp_fractional_scale_v1::WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            let scale = scale as f64 / 120.0;
            state.compositor_scale = scale;
            if state.manual_scale.is_none() {
                state.set_scale(scale);
            }
        }
    }
}

delegate_noop!(App: ignore wl_compositor::WlCompositor);
delegate_noop!(App: ignore wl_shm_pool::WlShmPool);
delegate_noop!(App: ignore wp_cursor_shape_manager_v1::WpCursorShapeManagerV1);
delegate_noop!(App: ignore wp_cursor_shape_device_v1::WpCursorShapeDeviceV1);
delegate_noop!(App: ignore wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1);
delegate_noop!(App: ignore wp_viewporter::WpViewporter);
delegate_noop!(App: ignore wp_viewport::WpViewport);

pub fn run(
    emu: Emulator,
    pty: Pty,
    renderer: Renderer,
    init_w: u16,
    init_h: u16,
    cfg: &Config,
    initial_title: Option<String>,
    theme_override: Option<String>,
) -> Result<(), String> {
    let manual_scale = cfg.scale;
    let blink_enabled = cfg.cursor_blink;
    let blink_interval = Duration::from_millis(cfg.cursor_blink_interval.max(100));
    let conn = Connection::connect_to_env().map_err(|e| format!("wayland connect: {e}"))?;
    let mut queue = conn.new_event_queue::<App>();
    let qh = queue.handle();
    conn.display().get_registry(&qh, ());
    let mut app = App {
        conn,
        compositor: None,
        shm: None,
        wm_base: None,
        surface: None,
        xdg_surface: None,
        toplevel: None,
        shm_xrgb: false,
        shm_argb: false,
        configured: false,
        pending_size: None,
        width: init_w as u32,
        height: init_h as u32,
        initial_size: (init_w as u32, init_h as u32),
        buffers: Vec::new(),
        keyboard: Keyboard::new_empty(),
        wl_seat: None,
        wl_keyboard: None,
        wl_pointer: None,
        cursor_mgr: None,
        cursor_dev: None,
        data_mgr: None,
        data_device: None,
        data_offer: None,
        data_source: None,
        offer_mimes: Vec::new(),
        primary_mgr: None,
        primary_device: None,
        primary_offer: None,
        primary_source: None,
        primary_mimes: Vec::new(),
        clipboard_text: String::new(),
        primary_text: String::new(),
        owns_clipboard: false,
        owns_primary: false,
        ti_mgr: None,
        ti: None,
        ti_commit: String::new(),
        ti_preedit: String::new(),
        ti_delete_before: 0,
        ti_enabled: false,
        ti_cursor: (usize::MAX, usize::MAX),
        last_serial: 0,
        pointer_x: 0.0,
        pointer_y: 0.0,
        pointer_down: None,
        reported_btn: None,
        drag_select: false,
        click_time: Instant::now(),
        click_btn: 0,
        click_col: usize::MAX,
        click_row: usize::MAX,
        click_count: 0,
        paste_fd: None,
        paste_buf: Vec::new(),
        paste_response: None,
        input_buf: Vec::new(),
        input_off: 0,
        pending_offer: None,
        pending_mimes: Vec::new(),
        drag_offer: None,
        drag_mimes: Vec::new(),
        drag_serial: 0,
        drag_active: false,
        drop_offer: None,
        drop_fd: None,
        drop_buf: Vec::new(),
        drop_is_uri: false,
        emu,
        pty,
        renderer,
        fractional_mgr: None,
        viewporter: None,
        fractional: None,
        viewport: None,
        scale: 1.0,
        compositor_scale: 1.0,
        manual_scale,
        bell_deadline: None,
        repeat_rate: 0,
        repeat_delay: 400,
        repeat_key: None,
        repeat_deadline: None,
        blink_enabled,
        blink_interval,
        blink_on: true,
        blink_deadline: if blink_enabled {
            Some(Instant::now() + blink_interval)
        } else {
            None
        },
        dirty: true,
        damage_all: true,
        damage_rows: Vec::new(),
        frame_waiting: false,
        last_geometry: (0, 0, 0, 0),
        last_destination: (0, 0),
        running: true,
        control_server: ControlServer::bind().ok(),
        initial_title,
        control_title: None,
        last_title: String::new(),
        theme_override,
        notif_children: Vec::new(),
    };
    queue.roundtrip(&mut app).map_err(|e| e.to_string())?;
    // Second roundtrip: requests emitted while handling the first globals
    // (wl_shm formats, seat capabilities, keymap) are processed now.
    queue.roundtrip(&mut app).map_err(|e| e.to_string())?;
    app.init_window(&qh)?;

    let wl_fd = app.conn.backend().poll_fd().as_raw_fd();
    let pty_fd = app.pty.fd();
    let mut pty_buf = [0u8; 65536];
    let mut paste_tmp = [0u8; 8192];
    let mut rows: Vec<usize> = Vec::new();

    while app.running {
        if let Some(deadline) = app.repeat_deadline {
            if Instant::now() >= deadline {
                if let Some(keycode) = app.repeat_key {
                    app.key_press(keycode, &qh);
                }
                if app.repeat_rate > 0 {
                    let ms = (1000.0 / app.repeat_rate as f64).max(1.0);
                    app.repeat_deadline = Some(Instant::now() + Duration::from_millis(ms as u64));
                } else {
                    app.repeat_deadline = None;
                }
            }
        }
        if let Some(deadline) = app.blink_deadline {
            if Instant::now() >= deadline {
                app.blink_on = !app.blink_on;
                app.renderer.set_cursor_blink_visible(app.blink_on);
                let (row, _) = app.emu.term.cursor();
                if !app.damage_all && row < app.emu.term.rows() {
                    app.damage_rows.push(row);
                }
                app.dirty = true;
                app.blink_deadline = Some(Instant::now() + app.blink_interval);
            }
        }
        if app.emu.term.take_bell() {
            app.bell_deadline = Some(Instant::now() + Duration::from_millis(90));
        }
        if let Some(deadline) = app.bell_deadline {
            if Instant::now() >= deadline {
                app.bell_deadline = None;
                app.emu.term.clear_bell();
            }
        }
        if app.emu.term.take_title().is_some() {
            app.refresh_title();
        }
        while let Some((title, body)) = app.emu.term.take_notification() {
            app.dispatch_notification(title, body);
        }
        app.reap_notifications();
        if let Some((primary, text)) = app.emu.term.take_clipboard_store() {
            app.set_clipboard_text(&qh, primary, text);
        }
        if let Some((primary, selector)) = app.emu.term.take_clipboard_load() {
            app.start_osc52_load(primary, selector);
        }
        let response = app.emu.term.take_response();
        if !response.is_empty() {
            app.queue_input(&response);
        }
        if app.emu.term.take_damage(&mut rows) {
            app.dirty = true;
            if !app.damage_all {
                app.damage_rows.extend_from_slice(&rows);
            }
        }
        if app.ti_enabled {
            let (row, col) = app.emu.term.cursor();
            if (row, col) != app.ti_cursor {
                if let Some(ti) = app.ti.as_ref() {
                    let cw = app.renderer.cell_w_logical();
                    let ch = app.renderer.cell_h_logical();
                    let x = (app.renderer.pad_left_logical() + col as f64 * cw).round() as i32;
                    let y = (app.renderer.pad_top_logical() + row as f64 * ch).round() as i32;
                    ti.set_cursor_rectangle(
                        x,
                        y,
                        cw.round().max(1.0) as i32,
                        ch.round().max(1.0) as i32,
                    );
                    ti.commit();
                }
                app.ti_cursor = (row, col);
            }
        }
        if app.configured && app.dirty && !app.frame_waiting {
            app.draw(&qh)?;
            app.renderer.release_font_pages();
            unsafe { libc::malloc_trim(0); }
        }
        app.conn.flush().map_err(|e| e.to_string())?;

        let paste_raw = app.paste_fd.as_ref().map(|f| f.as_raw_fd());
        let drop_raw = app.drop_fd.as_ref().map(|f| f.as_raw_fd());
        let control_raw = app.control_server.as_ref().map(|s| s.fd());
        let pty_events = if app.has_pending_input() {
            libc::POLLIN | libc::POLLOUT
        } else {
            libc::POLLIN
        };
        let mut fds = [
            libc::pollfd {
                fd: wl_fd,
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: pty_fd,
                events: pty_events,
                revents: 0,
            },
            libc::pollfd {
                fd: paste_raw.unwrap_or(-1),
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: drop_raw.unwrap_or(-1),
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: control_raw.unwrap_or(-1),
                events: libc::POLLIN,
                revents: 0,
            },
        ];
        let count = 5;
        let mut next_deadline: Option<Instant> = None;
        for d in [app.bell_deadline, app.repeat_deadline, app.blink_deadline]
            .into_iter()
            .flatten()
        {
            next_deadline = Some(match next_deadline {
                Some(cur) if cur <= d => cur,
                _ => d,
            });
        }
        let timeout = next_deadline
            .map(|d| {
                d.saturating_duration_since(Instant::now())
                    .as_millis()
                    .min(i32::MAX as u128) as i32
            })
            .unwrap_or(-1);
        let r = unsafe { libc::poll(fds.as_mut_ptr(), count, timeout) };
        if r < 0 {
            let e = std::io::Error::last_os_error();
            if e.raw_os_error() == Some(libc::EINTR) {
                continue;
            }
            return Err(e.to_string());
        }

        if fds[0].revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0 {
            if let Some(guard) = app.conn.prepare_read() {
                match guard.read() {
                    Ok(_) => {}
                    Err(wayland_client::backend::WaylandError::Io(ref e))
                        if e.kind() == std::io::ErrorKind::WouldBlock => {}
                    Err(e) => return Err(format!("wayland read: {e}")),
                }
            }
            queue
                .dispatch_pending(&mut app)
                .map_err(|e| e.to_string())?;
        }

        if fds[1].revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0 {
            let mut budget = READ_BUDGET;
            while budget > 0 {
                let want = budget.min(pty_buf.len());
                match app.pty.read(&mut pty_buf[..want]) {
                    Ok(Some(0)) => {
                        app.running = false;
                        break;
                    }
                    Ok(Some(n)) => {
                        app.emu.feed(&pty_buf[..n]);
                        budget = budget.saturating_sub(n);
                    }
                    Ok(None) => break,
                    Err(_) => {
                        app.running = false;
                        break;
                    }
                }
            }
        }
        if app.running && fds[1].revents & libc::POLLOUT != 0 {
            app.flush_input();
        }

        if fds[2].revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0 {
            let mut eof = false;
            let mut budget = READ_BUDGET;
            if let Some(fd) = app.paste_fd.as_ref() {
                let raw = fd.as_raw_fd();
                while budget > 0 {
                    let want = budget.min(paste_tmp.len());
                    let n = unsafe {
                        libc::read(
                            raw,
                            paste_tmp.as_mut_ptr() as *mut libc::c_void,
                            want,
                        )
                    };
                    if n > 0 {
                        let n = n as usize;
                        budget = budget.saturating_sub(n);
                        if app.paste_buf.len() + n > MAX_PASTE_BYTES {
                            let room = MAX_PASTE_BYTES.saturating_sub(app.paste_buf.len());
                            if room > 0 {
                                app.paste_buf.extend_from_slice(&paste_tmp[..room]);
                            }
                            eof = true;
                            break;
                        }
                        app.paste_buf.extend_from_slice(&paste_tmp[..n]);
                        continue;
                    }
                    if n == 0 {
                        eof = true;
                        break;
                    }
                    let err = std::io::Error::last_os_error();
                    match err.raw_os_error() {
                        Some(libc::EINTR) => continue,
                        Some(libc::EAGAIN) => break,
                        _ => {
                            eof = true;
                            break;
                        }
                    }
                }
            }
            if eof {
                app.finish_paste();
            }
        }

        if fds[3].revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0 {
            let mut eof = false;
            let mut budget = READ_BUDGET;
            if let Some(fd) = app.drop_fd.as_ref() {
                let raw = fd.as_raw_fd();
                while budget > 0 {
                    let want = budget.min(paste_tmp.len());
                    let n = unsafe {
                        libc::read(
                            raw,
                            paste_tmp.as_mut_ptr() as *mut libc::c_void,
                            want,
                        )
                    };
                    if n > 0 {
                        let n = n as usize;
                        budget = budget.saturating_sub(n);
                        if app.drop_buf.len() + n > MAX_DROP_BYTES {
                            let room = MAX_DROP_BYTES.saturating_sub(app.drop_buf.len());
                            if room > 0 {
                                app.drop_buf.extend_from_slice(&paste_tmp[..room]);
                            }
                            eof = true;
                            break;
                        }
                        app.drop_buf.extend_from_slice(&paste_tmp[..n]);
                        continue;
                    }
                    if n == 0 {
                        eof = true;
                        break;
                    }
                    let err = std::io::Error::last_os_error();
                    match err.raw_os_error() {
                        Some(libc::EINTR) => continue,
                        Some(libc::EAGAIN) => break,
                        _ => {
                            eof = true;
                            break;
                        }
                    }
                }
            }
            if eof {
                app.finish_drop();
            }
        }
        if fds[4].revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0 {
            app.handle_control(&qh);
        }
    }
    Ok(())
}
