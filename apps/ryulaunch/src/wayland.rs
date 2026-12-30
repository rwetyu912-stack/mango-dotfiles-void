use std::ffi::{c_char, c_int, c_void};
use std::io::Write;
use std::os::fd::{AsRawFd, BorrowedFd};
use std::ptr;

use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_keyboard, wl_pointer, wl_registry, wl_seat, wl_shm, wl_shm_pool,
    wl_surface,
};
use wayland_client::{
    delegate_noop, Connection, Dispatch, Proxy, QueueHandle, WEnum,
};
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};

use crate::desktop;
use crate::ffi::*;
use crate::model::State;
use crate::ui::Renderer;

const XKB_MOD_NAME_CTRL: &[u8] = b"Control\0";
const XKB_MOD_NAME_ALT: &[u8] = b"Mod1\0";
const XKB_MOD_NAME_SHIFT: &[u8] = b"Shift\0";
const XKB_MOD_NAME_LOGO: &[u8] = b"Mod4\0";

const KEY_ESCAPE: u32 = 0xff1b;
const KEY_RETURN: u32 = 0xff0d;
const KEY_KP_ENTER: u32 = 0xff8d;
const KEY_UP: u32 = 0xff52;
const KEY_DOWN: u32 = 0xff54;
const KEY_PAGE_UP: u32 = 0xff55;
const KEY_PAGE_DOWN: u32 = 0xff56;
const KEY_TAB: u32 = 0xff09;
const KEY_ISO_LEFT_TAB: u32 = 0xfe20;
const KEY_BACKSPACE: u32 = 0xff08;
const KEY_DELETE: u32 = 0xffff;
const KEY_LEFT: u32 = 0xff51;
const KEY_RIGHT: u32 = 0xff53;
const KEY_HOME: u32 = 0xff50;
const KEY_END: u32 = 0xff57;

const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;

struct ShmBuf {
    buffer: Option<wl_buffer::WlBuffer>,
    data: *mut u8,
    surface: *mut cairo_surface_t,
    size: usize,
    busy: bool,
}

struct Ctx {
    state: State,
    renderer: Renderer,
    debug: bool,
    dmenu: bool,

    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    layer_shell: Option<zwlr_layer_shell_v1::ZwlrLayerShellV1>,
    seat: Option<wl_seat::WlSeat>,
    surface: Option<wl_surface::WlSurface>,
    layer_surface: Option<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,

    xkb_ctx: *mut xkb_context,
    xkb_keymap: *mut xkb_keymap,
    xkb_state: *mut xkb_state,

    bufs: Vec<ShmBuf>,
    configured: bool,
    running: bool,
    dirty: bool,
    pending_render: bool,
    surface_w: u32,
    surface_h: u32,
    pointer_x: f64,
    pointer_y: f64,
    scroll_accum: f64,
    hover_chip: Option<usize>,
    hover_row: Option<usize>,
    started: std::time::Instant,
    debug_frame: u64,
}

impl Ctx {
    fn dbg(&self, msg: &str) {
        if !self.debug {
            return;
        }
        eprintln!("ryulaunch: {}", msg);
    }

    fn destroy_buffers(&mut self) {
        for b in self.bufs.drain(..) {
            unsafe {
                if !b.surface.is_null() {
                    cairo_surface_destroy(b.surface);
                }
            }
            if let Some(buf) = b.buffer {
                buf.destroy();
            }
            if !b.data.is_null() && b.size > 0 {
                unsafe {
                    libc::munmap(b.data as *mut c_void, b.size);
                }
            }
        }
    }

    fn ensure_buffers(&mut self, qh: &QueueHandle<Ctx>) -> bool {
        if self.surface_w == 0 || self.surface_h == 0 {
            return false;
        }
        let w = self.surface_w;
        let h = self.surface_h;
        let size = w as usize * h as usize * 4;
        if self.bufs.len() == 3 && self.bufs[0].size == size {
            return true;
        }

        self.destroy_buffers();
        let stride = (w * 4) as i32;
        let Some(shm) = self.shm.clone() else {
            return false;
        };
        for idx in 0..3usize {
            unsafe {
                let fd = libc::memfd_create(
                    b"ryulaunch-shm\0".as_ptr() as *const c_char,
                    libc::MFD_CLOEXEC,
                );
                if fd < 0 {
                    return false;
                }
                if libc::ftruncate(fd, size as i64) < 0 {
                    libc::close(fd);
                    return false;
                }
                let raw = libc::mmap(
                    ptr::null_mut(),
                    size,
                    libc::PROT_READ | libc::PROT_WRITE,
                    libc::MAP_SHARED,
                    fd,
                    0,
                );
                if raw == libc::MAP_FAILED {
                    libc::close(fd);
                    return false;
                }
                let data = raw as *mut u8;
                let pool = shm.create_pool(
                    BorrowedFd::borrow_raw(fd),
                    size as i32,
                    qh,
                    (),
                );
                let buffer = pool.create_buffer(
                    0,
                    w as i32,
                    h as i32,
                    stride,
                    wl_shm::Format::Argb8888,
                    qh,
                    idx,
                );
                pool.destroy();
                libc::close(fd);
                let surf = cairo_image_surface_create_for_data(
                    data,
                    CAIRO_FORMAT_ARGB32,
                    w as c_int,
                    h as c_int,
                    stride as c_int,
                );
                if surf.is_null() {
                    buffer.destroy();
                    libc::munmap(data as *mut c_void, size);
                    return false;
                }
                self.bufs.push(ShmBuf {
                    buffer: Some(buffer),
                    data,
                    surface: surf,
                    size,
                    busy: false,
                });
            }
        }
        true
    }

    fn request_render(&mut self) {
        if self.configured && self.running {
            self.dirty = true;
        }
    }

    fn drain_icon_results(&mut self) {
        let mut count = 0usize;
        if self.renderer.take_icon_wakeup() {
            count += self.renderer.poll_icons();
        }
        if self.renderer.take_preview_wakeup() {
            count += self.renderer.poll_previews();
        }
        if count > 0 {
            self.dirty = true;
        }
    }

    fn render_now(&mut self, qh: &QueueHandle<Ctx>) {
        if !self.configured || !self.running {
            return;
        }
        if !self.ensure_buffers(qh) {
            self.dirty = false;
            return;
        }
        let Some(surface) = self.surface.clone() else {
            self.dirty = false;
            return;
        };
        let mut chosen: Option<usize> = None;
        for (i, b) in self.bufs.iter().enumerate() {
            if !b.busy && b.buffer.is_some() {
                chosen = Some(i);
                break;
            }
        }
        let Some(idx) = chosen else {
            self.pending_render = true;
            return;
        };
        let Some(buffer) = self.bufs[idx].buffer.clone() else {
            self.pending_render = true;
            return;
        };
        let surf = self.bufs[idx].surface;
        if surf.is_null() {
            self.pending_render = true;
            return;
        }
        let t_render = std::time::Instant::now();
        unsafe {
            let cr = cairo_create(surf);
            if cr.is_null() {
                self.dirty = false;
                return;
            }
            self.renderer.render(cr, &mut self.state);
            cairo_destroy(cr);
            cairo_surface_flush(surf);
        }
        surface.attach(Some(&buffer), 0, 0);
        surface.damage(0, 0, self.surface_w as i32, self.surface_h as i32);
        surface.commit();
        self.bufs[idx].busy = true;
        self.dirty = false;
        self.pending_render = false;
        if self.debug {
            self.debug_frame += 1;
            let elapsed = self.started.elapsed().as_micros();
            let render_us = t_render.elapsed().as_micros();
            self.dbg(&format!(
                "frame={} render={}us total={}us",
                self.debug_frame, render_us, elapsed
            ));
        }
    }

    fn launch_index(&mut self, app_index: usize) {
        if app_index >= self.state.apps.len() {
            return;
        }
        if self.dmenu {
            let name = self.state.apps[app_index].name.clone();
            let mut out = std::io::stdout().lock();
            let _ = writeln!(out, "{}", name);
            let _ = out.flush();
            self.running = false;
            return;
        }
        match desktop::launch(&self.state.apps[app_index], &self.state.cfg.terminal) {
            Ok(()) => {
                self.state.record_launch(app_index);
                self.running = false;
            }
            Err(err) => {
                self.dbg(&format!("gagal launch: {}", err));
            }
        }
    }

    fn finish_action(&mut self) {
        if let Some(idx) = self.state.take_pending_launch() {
            self.launch_index(idx);
        }
    }

    fn update_hover(&mut self, px: i32, py: i32) {
        let chip = self.renderer.chip_at(px, py);
        let row = if chip.is_none() {
            self.renderer.row_at(px, py)
        } else {
            None
        };
        let mut changed = false;

        if self.hover_chip != chip {
            self.hover_chip = chip;
            let c = self.state.set_hover_chip(chip);
            changed |= c;
        }
        if self.hover_row != row {
            self.hover_row = row;
            let c = self.state.set_hover_row(row);
            changed |= c;
        }
        if let Some(r) = row {
            let c = self.state.select_row(r);
            changed |= c;
        }
        if changed {
            self.request_render();
        }
    }

    fn handle_key(
        &mut self,
        sym: u32,
        text: &[u8],
        ctrl_in: bool,
        alt: bool,
        shift: bool,
        logo: bool,
    ) {
        let ctrl = ctrl_in;
        let mut changed = false;
        let plain = !ctrl && !alt && !logo;
        let grid = self.state.cfg.grid;
        let cols = self.state.cfg.grid_cols.clamp(1, 8) as i32;
        let grid_rows = self.state.cfg.grid_rows.clamp(1, 6) as i32;
        let grid_page = cols * grid_rows;

        if sym == KEY_ESCAPE || (ctrl && (sym == 'c' as u32 || sym == 'q' as u32)) {
            self.running = false;
            return;
        }
        if logo && !ctrl && !alt && sym == 0x20 {
            self.running = false;
            return;
        }
        if sym == KEY_RETURN || sym == KEY_KP_ENTER {
            self.state.activate_selected();
            self.finish_action();
            if !self.running {
                return;
            }
            changed = true;
        } else if sym == KEY_UP || (ctrl && sym == 'p' as u32) {
            changed = self.state.move_selection(if grid { -cols } else { -1 });
        } else if sym == KEY_DOWN || (ctrl && sym == 'n' as u32) {
            changed = self.state.move_selection(if grid { cols } else { 1 });
        } else if sym == KEY_PAGE_UP {
            let page = if grid {
                grid_page
            } else if self.state.cfg.lines > 1 {
                (self.state.cfg.lines - 1) as i32
            } else {
                1
            };
            changed = self.state.move_selection(-page);
        } else if sym == KEY_PAGE_DOWN {
            let page = if grid {
                grid_page
            } else if self.state.cfg.lines > 1 {
                (self.state.cfg.lines - 1) as i32
            } else {
                1
            };
            changed = self.state.move_selection(page);
        } else if (sym == KEY_TAB || sym == KEY_ISO_LEFT_TAB)
            && self.state.cfg.categories_enabled
        {
            if !alt && !logo {
                let reverse = shift || sym == KEY_ISO_LEFT_TAB;
                changed = self
                    .state
                    .cycle_category(if reverse { -1 } else { 1 });
            }
        } else if ctrl && digit_index(sym).is_some() && self.state.cfg.categories_enabled {
            if let Some(idx) = digit_index(sym) {
                changed = self.state.set_category_index(idx);
            }
        } else if alt && !ctrl && !logo && digit_index(sym).is_some() {
            if let Some(idx) = digit_index(sym) {
                let row = self.state.view_start + idx;
                if row < self.state.visible.len() {
                    self.state.selected = row;
                    self.state.ensure_visible();
                    self.state.activate_selected();
                    self.finish_action();
                    if !self.running {
                        return;
                    }
                    changed = true;
                }
            }
        } else if ctrl && sym == 'd' as u32 && self.state.cfg.categories_enabled {
            changed = self.state.toggle_favorite_selected();
        } else if ctrl && sym == 'u' as u32 {
            changed = self.state.clear_query();
        } else if ctrl && sym == 'k' as u32 {
            changed = self.state.kill_to_end();
        } else if ctrl && sym == 'w' as u32 {
            changed = self.state.delete_word_back();
        } else if ctrl && sym == 'a' as u32 {
            changed = self.state.cursor_home();
        } else if ctrl && sym == 'e' as u32 {
            changed = self.state.cursor_end();
        } else if sym == KEY_BACKSPACE {
            changed = if ctrl {
                self.state.delete_word_back()
            } else {
                self.state.backspace()
            };
        } else if sym == KEY_DELETE {
            changed = self.state.delete_forward();
        } else if sym == KEY_LEFT {
            changed = if grid {
                self.state.move_selection(-1)
            } else {
                self.state.cursor_left()
            };
        } else if sym == KEY_RIGHT {
            changed = if grid {
                self.state.move_selection(1)
            } else {
                self.state.cursor_right()
            };
        } else if sym == KEY_HOME {
            changed = self.state.cursor_home();
        } else if sym == KEY_END {
            changed = self.state.cursor_end();
        } else if plain && !text.is_empty() && text[0] >= 0x20 && text[0] != 0x7f {
            changed = self.state.insert_text(text);
        }

        if changed && self.running {
            self.request_render();
        }
    }
}

impl Drop for Ctx {
    fn drop(&mut self) {
        for b in self.bufs.drain(..) {
            unsafe {
                if !b.surface.is_null() {
                    cairo_surface_destroy(b.surface);
                }
            }
            if !b.data.is_null() && b.size > 0 {
                unsafe {
                    libc::munmap(b.data as *mut c_void, b.size);
                }
            }
        }
        unsafe {
            if !self.xkb_state.is_null() {
                xkb_state_unref(self.xkb_state);
                self.xkb_state = ptr::null_mut();
            }
            if !self.xkb_keymap.is_null() {
                xkb_keymap_unref(self.xkb_keymap);
                self.xkb_keymap = ptr::null_mut();
            }
            if !self.xkb_ctx.is_null() {
                xkb_context_unref(self.xkb_ctx);
                self.xkb_ctx = ptr::null_mut();
            }
        }
    }
}

fn digit_index(sym: u32) -> Option<usize> {
    if (b'1' as u32..=b'9' as u32).contains(&sym) {
        Some((sym - b'1' as u32) as usize)
    } else {
        None
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for Ctx {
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
                    if state.compositor.is_none() {
                        state.compositor = Some(registry.bind::<wl_compositor::WlCompositor, _, _>(
                            name,
                            version.min(4),
                            qh,
                            (),
                        ));
                    }
                }
                "wl_shm" => {
                    if state.shm.is_none() {
                        state.shm = Some(registry.bind::<wl_shm::WlShm, _, _>(
                            name,
                            1,
                            qh,
                            (),
                        ));
                    }
                }
                "zwlr_layer_shell_v1" => {
                    if state.layer_shell.is_none() {
                        state.layer_shell = Some(
                            registry.bind::<zwlr_layer_shell_v1::ZwlrLayerShellV1, _, _>(
                                name,
                                version.min(4),
                                qh,
                                (),
                            ),
                        );
                    }
                }
                "wl_seat" => {
                    if state.seat.is_none() {
                        state.seat = Some(registry.bind::<wl_seat::WlSeat, _, _>(
                            name,
                            version.min(5),
                            qh,
                            (),
                        ));
                    }
                }
                _ => {}
            }
        }
    }
}

delegate_noop!(Ctx: ignore wl_compositor::WlCompositor);
delegate_noop!(Ctx: ignore wl_surface::WlSurface);
delegate_noop!(Ctx: ignore wl_shm::WlShm);
delegate_noop!(Ctx: ignore wl_shm_pool::WlShmPool);
delegate_noop!(Ctx: ignore zwlr_layer_shell_v1::ZwlrLayerShellV1);

impl Dispatch<wl_buffer::WlBuffer, usize> for Ctx {
    fn event(
        state: &mut Self,
        _: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        udata: &usize,
        _: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let wl_buffer::Event::Release = event {
            let idx = *udata;
            if idx < state.bufs.len() {
                state.bufs[idx].busy = false;
            }
            if state.pending_render {
                state.pending_render = false;
            }
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for Ctx {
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
            if caps.contains(wl_seat::Capability::Keyboard) {
                if state.keyboard.is_none() {
                    state.keyboard = Some(seat.get_keyboard(qh, ()));
                }
            } else if let Some(k) = state.keyboard.take() {
                if k.version() >= 3 {
                    k.release();
                }
            }
            if caps.contains(wl_seat::Capability::Pointer) {
                if state.pointer.is_none() {
                    state.pointer = Some(seat.get_pointer(qh, ()));
                }
            } else if let Some(p) = state.pointer.take() {
                if p.version() >= 3 {
                    p.release();
                }
                let mut changed = false;
                if state.hover_chip.is_some() {
                    state.hover_chip = None;
                    let c = state.state.set_hover_chip(None);
                    changed |= c;
                }
                if state.hover_row.is_some() {
                    state.hover_row = None;
                    let c = state.state.set_hover_row(None);
                    changed |= c;
                }
                if changed {
                    state.request_render();
                }
            }
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Ctx {
    fn event(
        state: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Keymap { format, fd, size } => {
                if format != WEnum::Value(wl_keyboard::KeymapFormat::XkbV1) || size == 0 {
                    return;
                }
                if state.xkb_ctx.is_null() {
                    return;
                }
                let len = size as usize;
                let raw = unsafe {
                    libc::mmap(
                        ptr::null_mut(),
                        len,
                        libc::PROT_READ,
                        libc::MAP_PRIVATE,
                        fd.as_raw_fd(),
                        0,
                    )
                };
                if raw == libc::MAP_FAILED {
                    return;
                }
                let keymap = unsafe {
                    xkb_keymap_new_from_buffer(
                        state.xkb_ctx,
                        raw as *const c_char,
                        len,
                        XKB_KEYMAP_FORMAT_TEXT_V1,
                        XKB_KEYMAP_COMPILE_NO_FLAGS,
                    )
                };
                unsafe {
                    libc::munmap(raw, len);
                }
                if keymap.is_null() {
                    return;
                }
                let xkb_state = unsafe { xkb_state_new(keymap) };
                if xkb_state.is_null() {
                    unsafe {
                        xkb_keymap_unref(keymap);
                    }
                    return;
                }
                unsafe {
                    if !state.xkb_state.is_null() {
                        xkb_state_unref(state.xkb_state);
                    }
                    if !state.xkb_keymap.is_null() {
                        xkb_keymap_unref(state.xkb_keymap);
                    }
                }
                state.xkb_keymap = keymap;
                state.xkb_state = xkb_state;
            }
            wl_keyboard::Event::Key {
                key, state: key_state, ..
            } => {
                if key_state != WEnum::Value(wl_keyboard::KeyState::Pressed) {
                    return;
                }
                let xkb_state = state.xkb_state;
                if xkb_state.is_null() {
                    return;
                }
                let keycode = key + 8;
                let sym = unsafe { xkb_state_key_get_one_sym(xkb_state, keycode) };
                let ctrl = unsafe {
                    xkb_state_mod_name_is_active(
                        xkb_state,
                        XKB_MOD_NAME_CTRL.as_ptr() as *const c_char,
                        XKB_STATE_MODS_EFFECTIVE,
                    ) > 0
                };
                let alt = unsafe {
                    xkb_state_mod_name_is_active(
                        xkb_state,
                        XKB_MOD_NAME_ALT.as_ptr() as *const c_char,
                        XKB_STATE_MODS_EFFECTIVE,
                    ) > 0
                };
                let shift = unsafe {
                    xkb_state_mod_name_is_active(
                        xkb_state,
                        XKB_MOD_NAME_SHIFT.as_ptr() as *const c_char,
                        XKB_STATE_MODS_EFFECTIVE,
                    ) > 0
                };
                let logo = unsafe {
                    xkb_state_mod_name_is_active(
                        xkb_state,
                        XKB_MOD_NAME_LOGO.as_ptr() as *const c_char,
                        XKB_STATE_MODS_EFFECTIVE,
                    ) > 0
                };
                let mut buf = [0u8; 32];
                let n = unsafe {
                    xkb_state_key_get_utf8(
                        xkb_state,
                        keycode,
                        buf.as_mut_ptr() as *mut c_char,
                        buf.len(),
                    )
                };
                let text: &[u8] = if n > 0 {
                    let len = (n as usize).min(buf.len());
                    &buf[..len]
                } else {
                    &[]
                };
                state.handle_key(sym, text, ctrl, alt, shift, logo);
            }
            wl_keyboard::Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => {
                let xkb_state = state.xkb_state;
                if xkb_state.is_null() {
                    return;
                }
                unsafe {
                    xkb_state_update_mask(
                        xkb_state,
                        mods_depressed,
                        mods_latched,
                        mods_locked,
                        0,
                        0,
                        group,
                    );
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for Ctx {
    fn event(
        state: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter {
                surface_x,
                surface_y,
                ..
            } => {
                // Simpan posisi awal saja; jangan pilih baris berdasarkan posisi
                // kursor saat panel baru muncul supaya standby tetap di baris atas.
                state.pointer_x = surface_x;
                state.pointer_y = surface_y;
            }
            wl_pointer::Event::Leave { .. } => {
                let mut changed = false;
                if state.hover_chip.is_some() {
                    state.hover_chip = None;
                    let c = state.state.set_hover_chip(None);
                    changed |= c;
                }
                if state.hover_row.is_some() {
                    state.hover_row = None;
                    let c = state.state.set_hover_row(None);
                    changed |= c;
                }
                if changed {
                    state.request_render();
                }
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                let old_px = state.pointer_x as i32;
                let old_py = state.pointer_y as i32;
                state.pointer_x = surface_x;
                state.pointer_y = surface_y;
                let px = state.pointer_x as i32;
                let py = state.pointer_y as i32;
                if px != old_px || py != old_py {
                    state.update_hover(px, py);
                }
            }
            wl_pointer::Event::Button { button, state: btn_state, .. } => {
                if btn_state != WEnum::Value(wl_pointer::ButtonState::Pressed) {
                    return;
                }
                let px = state.pointer_x as i32;
                let py = state.pointer_y as i32;
                if button == BTN_LEFT {
                    if let Some(chip) = state.renderer.chip_at(px, py) {
                        if state.state.set_category_index(chip) {
                            state.request_render();
                        }
                        return;
                    }
                    if let Some(row) = state.renderer.row_at(px, py) {
                        let _ = state.state.select_row(row);
                        state.state.activate_selected();
                        state.finish_action();
                        if state.running {
                            state.request_render();
                        }
                    }
                } else if button == BTN_RIGHT && state.state.cfg.categories_enabled {
                    if let Some(row) = state.renderer.row_at(px, py) {
                        let _ = state.state.select_row(row);
                        if state.state.toggle_favorite_selected() {
                            state.request_render();
                        }
                    }
                }
            }
            wl_pointer::Event::Axis { axis, value, .. } => {
                if axis != WEnum::Value(wl_pointer::Axis::VerticalScroll) {
                    return;
                }
                let delta = value;
                if delta == 0.0 {
                    return;
                }
                if (delta > 0.0) != (state.scroll_accum > 0.0) {
                    state.scroll_accum = 0.0;
                }
                state.scroll_accum += delta;
                let notch = 15.0;
                if state.scroll_accum.abs() < notch {
                    return;
                }
                let whole = (state.scroll_accum / notch).trunc();
                state.scroll_accum -= whole * notch;
                let steps = whole.clamp(-3.0, 3.0) as i32;
                if steps == 0 {
                    return;
                }
                if !state.state.scroll_view(steps) {
                    return;
                }
                let px = state.pointer_x as i32;
                let py = state.pointer_y as i32;
                if let Some(row) = state.renderer.row_at(px, py) {
                    state.hover_row = Some(row);
                    let _ = state.state.select_row(row);
                }
                state.request_render();
            }
            wl_pointer::Event::AxisStop { axis, .. } => {
                if axis == WEnum::Value(wl_pointer::Axis::VerticalScroll) {
                    state.scroll_accum = 0.0;
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, ()> for Ctx {
    fn event(
        state: &mut Self,
        layer: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        _: &(),
        _: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_layer_surface_v1::Event::Configure {
                serial,
                width,
                height,
            } => {
                layer.ack_configure(serial);
                let new_w = if width > 0 {
                    width
                } else {
                    state.renderer.width() as u32
                };
                let new_h = if height > 0 {
                    height
                } else {
                    state.renderer.height() as u32
                };
                let changed = !state.configured
                    || state.surface_w != new_w
                    || state.surface_h != new_h;
                state.surface_w = new_w;
                state.surface_h = new_h;
                state.configured = true;
                if state.debug && changed {
                    state.dbg(&format!(
                        "timing configure={}us size={}x{}",
                        state.started.elapsed().as_micros(),
                        new_w,
                        new_h
                    ));
                }
                if changed {
                    state.request_render();
                }
            }
            zwlr_layer_surface_v1::Event::Closed => {
                state.running = false;
            }
            _ => {}
        }
    }
}

pub fn run(
    state: State,
    renderer: Renderer,
    debug: bool,
    started: std::time::Instant,
    dmenu: bool,
) -> Result<(), &'static str> {
    let conn = Connection::connect_to_env().map_err(|_| "WaylandConnectFailed")?;
    let mut queue = conn.new_event_queue();
    let qh = queue.handle();
    let _registry = conn.display().get_registry(&qh, ());

    let xkb_ctx = unsafe { xkb_context_new(XKB_CONTEXT_NO_FLAGS) };
    if xkb_ctx.is_null() {
        return Err("XkbInitFailed");
    }

    let mut ctx = Ctx {
        state,
        renderer,
        debug,
        dmenu,
        compositor: None,
        shm: None,
        layer_shell: None,
        seat: None,
        surface: None,
        layer_surface: None,
        keyboard: None,
        pointer: None,
        xkb_ctx,
        xkb_keymap: ptr::null_mut(),
        xkb_state: ptr::null_mut(),
        bufs: Vec::new(),
        configured: false,
        running: true,
        dirty: false,
        pending_render: false,
        surface_w: 0,
        surface_h: 0,
        pointer_x: 0.0,
        pointer_y: 0.0,
        scroll_accum: 0.0,
        hover_chip: None,
        hover_row: None,
        started,
        debug_frame: 0,
    };

    queue
        .roundtrip(&mut ctx)
        .map_err(|_| "WaylandRoundtripFailed")?;
    if debug {
        ctx.dbg(&format!(
            "timing wayland_connect_rt1={}us",
            started.elapsed().as_micros()
        ));
    }

    if ctx.compositor.is_none() {
        return Err("NoWlCompositor");
    }
    if ctx.shm.is_none() {
        return Err("NoWlShm");
    }
    if ctx.layer_shell.is_none() {
        return Err("NoLayerShell");
    }

    queue
        .roundtrip(&mut ctx)
        .map_err(|_| "WaylandRoundtripFailed")?;
    if debug {
        ctx.dbg(&format!(
            "timing wayland_rt2={}us",
            started.elapsed().as_micros()
        ));
    }

    let Some(compositor) = ctx.compositor.clone() else {
        return Err("NoWlCompositor");
    };
    let surface = compositor.create_surface(&qh, ());
    let Some(layer_shell) = ctx.layer_shell.clone() else {
        return Err("NoLayerShell");
    };
    let layer_surface = layer_shell.get_layer_surface(
        &surface,
        None,
        zwlr_layer_shell_v1::Layer::Overlay,
        "ryulaunch".to_string(),
        &qh,
        (),
    );
    ctx.surface = Some(surface.clone());
    ctx.layer_surface = Some(layer_surface.clone());

    let w = ctx.renderer.width() as u32;
    let h = ctx.renderer.height() as u32;
    layer_surface.set_size(w, h);
    layer_surface.set_anchor(
        zwlr_layer_surface_v1::Anchor::Top
            | zwlr_layer_surface_v1::Anchor::Bottom
            | zwlr_layer_surface_v1::Anchor::Left
            | zwlr_layer_surface_v1::Anchor::Right,
    );
    layer_surface.set_exclusive_zone(0);
    layer_surface.set_keyboard_interactivity(
        zwlr_layer_surface_v1::KeyboardInteractivity::Exclusive,
    );
    surface.commit();

    while ctx.running {
        if queue.dispatch_pending(&mut ctx).is_err() {
            if ctx.running {
                return Err("WaylandDispatchFailed");
            }
            break;
        }
        ctx.drain_icon_results();

        if ctx.dirty && !ctx.pending_render && ctx.running {
            ctx.render_now(&qh);
        }
        if !ctx.running {
            break;
        }

        if conn.flush().is_err() {
            if ctx.running {
                return Err("WaylandFlushFailed");
            }
            break;
        }

        let Some(guard) = conn.prepare_read() else {
            continue;
        };
        let mut fds = [
            libc::pollfd {
                fd: guard.connection_fd().as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: ctx.renderer.icon_wake_fd(),
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: ctx.renderer.preview_wake_fd(),
                events: libc::POLLIN,
                revents: 0,
            },
        ];
        let ready = loop {
            let r = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, -1) };
            if r < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            break r;
        };
        if ready < 0 {
            drop(guard);
            if ctx.running {
                return Err("WaylandPollFailed");
            }
            break;
        }
        if fds[0].revents != 0 {
            match guard.read() {
                Ok(_) => {}
                Err(wayland_client::backend::WaylandError::Io(e))
                    if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(_) => {
                    if ctx.running {
                        return Err("WaylandDispatchFailed");
                    }
                    break;
                }
            }
        } else {
            drop(guard);
        }
    }
    Ok(())
}
