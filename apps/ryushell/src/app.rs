use std::num::NonZeroU32;
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::registry_handlers;
use smithay_client_toolkit::seat::pointer::{
    AxisScroll, BTN_LEFT, PointerEvent, PointerEventKind, PointerHandler,
};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{
    Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
    LayerSurfaceConfigure,
};
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{
    delegate_compositor, delegate_layer, delegate_output, delegate_pointer, delegate_registry,
    delegate_seat, delegate_shm,
};
use tiny_skia::Pixmap;
use wayland_client::globals::GlobalList;
use wayland_client::protocol::{wl_output, wl_pointer, wl_seat, wl_shm, wl_surface};
use wayland_client::{Connection, QueueHandle};

use crate::config::{Config, WindowLabel};
use crate::font::Fonts;
use crate::mango::{self, ClientInfo, Ipc, IpcEvent, Monitor, Tag};
use crate::render::{self, BarLayout, BarView};
use crate::sysinfo::{SysInfo, format_clock};
use crate::theme::{self, Palette};

const BAR_NS: &str = "ryushell";

struct Bar {
    output: wl_output::WlOutput,
    layer: LayerSurface,
    monitor_name: String,
    width: u32,
    height: u32,
    scale: u32,
    configured: bool,
    dirty: bool,
    hovered_tag: Option<usize>,
    layout: BarLayout,
}

pub struct App {
    registry_state: RegistryState,
    output_state: OutputState,
    seat_state: SeatState,
    compositor: CompositorState,
    layer_shell: LayerShell,
    shm: Shm,
    pool: SlotPool,
    pointer: Option<wl_pointer::WlPointer>,

    bars: Vec<Bar>,

    config: Config,
    config_path: PathBuf,
    config_mtime: Option<SystemTime>,
    palette_mtime: Option<SystemTime>,
    fonts: Fonts,

    monitors: Vec<Monitor>,
    active_client: ClientInfo,
    focused: ClientInfo,

    sys: SysInfo,
    ram_text: String,
    clock_text: String,

    ipc: Ipc,
    debug: bool,
    exit: bool,
    last_tick: Instant,
    last_scroll: Option<Instant>,
}

impl App {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        globals: &GlobalList,
        qh: &QueueHandle<Self>,
        config: Config,
        config_path: PathBuf,
        config_mtime: Option<SystemTime>,
        palette_mtime: Option<SystemTime>,
        fonts: Fonts,
        ipc: Ipc,
        debug: bool,
    ) -> Result<Self, String> {
        let registry_state = RegistryState::new(globals);
        let output_state = OutputState::new(globals, qh);
        let seat_state = SeatState::new(globals, qh);
        let compositor = CompositorState::bind(globals, qh)
            .map_err(|e| format!("wl_compositor nggak tersedia: {e}"))?;
        let layer_shell = LayerShell::bind(globals, qh).map_err(|e| {
            format!(
                "zwlr_layer_shell_v1 nggak tersedia (compositor wajib support wlr-layer-shell): {e}"
            )
        })?;
        let shm = Shm::bind(globals, qh).map_err(|e| format!("wl_shm nggak tersedia: {e}"))?;
        let pool =
            SlotPool::new(64 * 1024, &shm).map_err(|e| format!("gagal bikin shm pool: {e}"))?;

        let sys = SysInfo::new();
        let ram_text = sys.ram_text(&config.bar.ram_format);
        let clock_text = format_clock(&config.bar.clock_format);

        Ok(Self {
            registry_state,
            output_state,
            seat_state,
            compositor,
            layer_shell,
            shm,
            pool,
            pointer: None,
            bars: Vec::new(),
            config,
            config_path,
            config_mtime,
            palette_mtime,
            fonts,
            monitors: Vec::new(),
            active_client: ClientInfo::default(),
            focused: ClientInfo::default(),
            sys,
            ram_text,
            clock_text,
            ipc,
            debug,
            exit: false,
            last_tick: Instant::now(),
            last_scroll: None,
        })
    }

    pub fn should_exit(&self) -> bool {
        self.exit
    }

    pub fn request_exit(&mut self) {
        self.exit = true;
    }

    pub fn socket_path(&self) -> Option<PathBuf> {
        self.ipc.socket_path()
    }

    pub fn bar_count(&self) -> usize {
        self.bars.len()
    }

    pub fn reload_config(&mut self, qh: &QueueHandle<Self>) {
        // Paksa cek walau mtime sama (dipanggil dari SIGHUP/SIGUSR1).
        self.config_mtime = None;
        self.palette_mtime = None;
        self.reload_config_if_changed(qh);
    }

    pub fn drain_ipc(&mut self) {
        while let Ok(event) = self.ipc.rx.try_recv() {
            match event {
                IpcEvent::Monitors(line) => {
                    if let Some(payload) = mango::parse_monitors(&line) {
                        self.monitors = payload.monitors;
                        let active = self
                            .monitors
                            .iter()
                            .find(|m| m.active)
                            .or_else(|| self.monitors.first());
                        self.active_client =
                            active.map(Monitor::active_client_info).unwrap_or_default();
                        // Watch focusing-client bisa mati/restart; all-monitors jadi sumber fallback
                        // sekaligus pembersih title basi kalau window aktif ditutup.
                        self.focused = self.active_client.clone();
                        self.mark_bars_dirty();
                    } else if self.debug {
                        eprintln!("[ryushell] abaikan payload all-monitors yang nggak valid");
                    }
                }
                IpcEvent::Focus(line) => {
                    if let Some(info) = mango::parse_focus(&line) {
                        if info.is_empty() {
                            self.active_client = ClientInfo::default();
                        }
                        if info != self.focused || self.active_client.is_empty() {
                            self.focused = info;
                            self.mark_bars_dirty();
                        }
                    } else if self.debug {
                        eprintln!("[ryushell] abaikan payload focusing-client yang nggak valid");
                    }
                }
            }
        }
    }

    pub fn tick_if_due(&mut self, qh: &QueueHandle<Self>) {
        let now = Instant::now();
        if now.duration_since(self.last_tick) < Duration::from_secs(1) {
            return;
        }
        self.last_tick = now;
        self.sys.tick();

        let clock = format_clock(&self.config.bar.clock_format);
        let ram = self.sys.ram_text(&self.config.bar.ram_format);
        let mut changed = false;
        if clock != self.clock_text {
            self.clock_text = clock;
            changed = true;
        }
        if ram != self.ram_text {
            self.ram_text = ram;
            changed = true;
        }
        if changed {
            self.mark_bars_dirty();
        }
        self.reload_config_if_changed(qh);
    }

    pub fn flush_redraws(&mut self, qh: &QueueHandle<Self>) {
        let bar_count = self.bars.len();
        for idx in 0..bar_count {
            let ready = self.bars.get(idx).is_some_and(|b| b.configured && b.dirty);
            if !ready {
                continue;
            }
            if let Some(bar) = self.bars.get_mut(idx) {
                bar.dirty = false;
            }
            if let Err(err) = self.render_bar(qh, idx) {
                if self.debug {
                    eprintln!("[ryushell] gagal render bar: {err}");
                }
            }
        }
    }

    fn mark_bars_dirty(&mut self) {
        for bar in &mut self.bars {
            bar.dirty = true;
        }
    }

    fn current_title(&self) -> String {
        let chosen = if !self.focused.is_empty() {
            &self.focused
        } else {
            &self.active_client
        };
        let (primary, fallback) = match self.config.bar.window_label {
            WindowLabel::Appid => (&chosen.appid, &chosen.title),
            WindowLabel::Title => (&chosen.title, &chosen.appid),
        };
        if !primary.is_empty() {
            primary.clone()
        } else {
            fallback.clone()
        }
    }

    fn monitor_for_output(&self, output_name: &str) -> Option<&Monitor> {
        if !output_name.is_empty() {
            if let Some(found) = self.monitors.iter().find(|m| m.name() == output_name) {
                return Some(found);
            }
        }
        self.monitors
            .iter()
            .find(|m| m.active)
            .or_else(|| self.monitors.first())
    }

    fn monitor_tags_for_bar(&self, bar_idx: usize) -> Vec<Tag> {
        let Some(bar) = self.bars.get(bar_idx) else {
            return Vec::new();
        };
        self.monitor_for_output(&bar.monitor_name)
            .map(|m| m.tags.clone())
            .unwrap_or_default()
    }

    fn sync_output(&mut self, qh: &QueueHandle<Self>, output: &wl_output::WlOutput) {
        let info = self.output_state.info(output);

        if let Some(bar) = self.bars.iter_mut().find(|b| &b.output == output) {
            if let Some(info) = info {
                if let Some(name) = info.name.as_deref().filter(|n| !n.is_empty()) {
                    if bar.monitor_name != name {
                        bar.monitor_name = name.to_string();
                        bar.dirty = true;
                    }
                }
                let scale = info.scale_factor.max(1) as u32;
                if bar.scale != scale {
                    bar.scale = scale;
                    let _ = bar.layer.set_buffer_scale(scale);
                    bar.dirty = true;
                }
            }
            return;
        }

        let Some(info) = info else {
            // Info output belum lengkap; update_output berikutnya bakal manggil lagi.
            return;
        };
        let scale = info.scale_factor.max(1) as u32;
        let init_width = info
            .logical_size
            .map(|(w, _)| w.max(1) as u32)
            .unwrap_or(1366);
        let height = self.config.bar.height;
        let monitor_name = info.name.clone().unwrap_or_default();

        let surface = self.compositor.create_surface(qh);
        let layer = self.layer_shell.create_layer_surface(
            qh,
            surface,
            Layer::Top,
            Some(BAR_NS),
            Some(output),
        );
        layer.set_anchor(Anchor::TOP | Anchor::LEFT | Anchor::RIGHT);
        layer.set_size(0, height);
        layer.set_exclusive_zone(height as i32);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        let _ = layer.set_buffer_scale(scale);
        layer.commit();

        self.bars.push(Bar {
            output: output.clone(),
            layer,
            monitor_name,
            width: init_width,
            height,
            scale,
            configured: false,
            dirty: true,
            hovered_tag: None,
            layout: BarLayout::default(),
        });
        if self.debug {
            eprintln!("[ryushell] bar dibuat untuk output {:?}", info.name);
        }
    }

    fn remove_output(&mut self, output: &wl_output::WlOutput) {
        let before = self.bars.len();
        self.bars.retain(|b| &b.output != output);
        if self.bars.len() != before && self.debug {
            eprintln!("[ryushell] output dicabut, bar dihapus");
        }
    }

    fn render_bar(&mut self, _qh: &QueueHandle<Self>, idx: usize) -> Result<(), String> {
        let Some(bar) = self.bars.get(idx) else {
            return Ok(());
        };
        if !bar.configured || bar.width == 0 || bar.height == 0 {
            return Ok(());
        }
        let width = bar.width;
        let height = bar.height;
        let scale = bar.scale.max(1);
        let hovered_tag = bar.hovered_tag;

        let tags = self.monitor_tags_for_bar(idx);
        let title = self.current_title();
        let ram = self.ram_text.clone();
        let clock = self.clock_text.clone();
        let kernel = self.sys.kernel.clone();
        let userhost = self.sys.userhost.clone();

        let view = BarView {
            tags: &tags,
            title: &title,
            userhost: &userhost,
            ram: &ram,
            kernel: &kernel,
            clock: &clock,
            hovered_tag,
        };

        let px_w = width
            .checked_mul(scale)
            .filter(|w| *w <= i32::MAX as u32)
            .ok_or_else(|| "ukuran bar kegedean".to_string())?;
        let px_h = height
            .checked_mul(scale)
            .filter(|h| *h <= i32::MAX as u32)
            .ok_or_else(|| "tinggi bar kegedean".to_string())?;
        let mut pixmap =
            Pixmap::new(px_w, px_h).ok_or_else(|| "gagal alokasi pixmap bar".to_string())?;
        let layout = render::draw_bar(
            &mut pixmap,
            scale as f32,
            width,
            height,
            &self.fonts,
            &self.config,
            &view,
        );
        let (buffer, damage_w, damage_h) = self.upload(pixmap, px_w, px_h)?;
        {
            let layer = &self.bars[idx].layer;
            buffer
                .attach_to(layer.wl_surface())
                .map_err(|e| format!("attach buffer bar: {e}"))?;
            layer.wl_surface().damage_buffer(0, 0, damage_w, damage_h);
            layer.commit();
        }
        drop(buffer);
        if let Some(bar) = self.bars.get_mut(idx) {
            bar.layout = layout;
        }
        Ok(())
    }

    fn upload(
        &mut self,
        pixmap: Pixmap,
        px_w: u32,
        px_h: u32,
    ) -> Result<(Buffer, i32, i32), String> {
        let stride = (px_w as i32)
            .checked_mul(4)
            .ok_or_else(|| "stride buffer overflow".to_string())?;
        let (buffer, canvas) = self
            .pool
            .create_buffer(px_w as i32, px_h as i32, stride, wl_shm::Format::Argb8888)
            .map_err(|e| format!("gagal bikin shm buffer: {e}"))?;
        blit_rgba_to_argb(&pixmap, canvas);
        Ok((buffer, px_w as i32, px_h as i32))
    }

    fn bar_index_for_surface(&self, surface: &wl_surface::WlSurface) -> Option<usize> {
        self.bars
            .iter()
            .position(|b| b.layer.wl_surface() == surface)
    }

    fn update_hover(&mut self, idx: usize, pos: (f64, f64)) {
        let (x, y) = (pos.0 as f32, pos.1 as f32);
        let tag = self
            .bars
            .get(idx)
            .and_then(|bar| bar.layout.tag_rects.iter().position(|r| r.contains(x, y)));
        for (i, bar) in self.bars.iter_mut().enumerate() {
            let new_tag = if i == idx { tag } else { None };
            if bar.hovered_tag != new_tag {
                bar.hovered_tag = new_tag;
                bar.dirty = true;
            }
        }
    }

    fn clear_hover(&mut self) {
        for bar in &mut self.bars {
            if bar.hovered_tag.is_some() {
                bar.hovered_tag = None;
                bar.dirty = true;
            }
        }
    }

    fn handle_press(&mut self, idx: usize, pos: (f64, f64)) {
        let (x, y) = (pos.0 as f32, pos.1 as f32);
        let tag_idx = self
            .bars
            .get(idx)
            .and_then(|bar| bar.layout.tag_rects.iter().position(|r| r.contains(x, y)));

        if let Some(tag_idx) = tag_idx {
            let tags = self.monitor_tags_for_bar(idx);
            if let Some(tag) = tags.get(tag_idx) {
                let number = if tag.index > 0 {
                    tag.index
                } else {
                    (tag_idx + 1) as i32
                };
                self.ipc.dispatch(&format!("view,{number}"));
            }
        }
    }

    fn handle_axis(&mut self, idx: usize, pos: (f64, f64), vertical: AxisScroll) {
        if vertical.stop {
            return;
        }
        let delta = vertical.absolute + vertical.value120 as f64 / 120.0 + vertical.discrete as f64;
        if delta == 0.0 {
            return;
        }
        let (x, y) = (pos.0 as f32, pos.1 as f32);
        let over_tags = self
            .bars
            .get(idx)
            .is_some_and(|bar| bar.layout.tag_rects.iter().any(|r| r.contains(x, y)));
        if !over_tags {
            return;
        }
        let now = Instant::now();
        if self
            .last_scroll
            .is_some_and(|last| now.duration_since(last) < Duration::from_millis(70))
        {
            return;
        }
        self.last_scroll = Some(now);
        if delta < 0.0 {
            self.ipc.dispatch("viewtoleft_have_client");
        } else {
            self.ipc.dispatch("viewtoright_have_client");
        }
    }

    fn reload_config_if_changed(&mut self, qh: &QueueHandle<Self>) {
        let disk_cfg_mtime = theme::file_mtime(&self.config_path);
        let watched_palette = theme::active_palette_path(&self.config);
        let disk_palette_mtime = watched_palette.as_deref().and_then(theme::file_mtime);
        let config_changed = disk_cfg_mtime != self.config_mtime;
        let palette_changed = disk_palette_mtime != self.palette_mtime;
        if !config_changed && !palette_changed {
            return;
        }

        // Selalu baca ulang config dasar biar warna yang dihapus dari palette.conf
        // balik ke nilai [colors] di config.toml.
        let mut new_cfg = if self.config_path.exists() {
            match Config::load(&self.config_path) {
                Ok(cfg) => {
                    self.config_mtime = disk_cfg_mtime;
                    cfg
                }
                Err(err) => {
                    self.config_mtime = disk_cfg_mtime;
                    self.palette_mtime = disk_palette_mtime;
                    if self.debug {
                        eprintln!("[ryushell] reload config gagal, pakai config lama: {err}");
                    }
                    return;
                }
            }
        } else {
            self.config_mtime = disk_cfg_mtime;
            self.palette_mtime = disk_palette_mtime;
            if config_changed && self.debug {
                eprintln!(
                    "[ryushell] {} nggak ada, tetap pakai config lama",
                    self.config_path.display()
                );
            }
            return;
        };

        let new_palette_path = theme::active_palette_path(&new_cfg);
        let new_palette_mtime = new_palette_path.as_deref().and_then(theme::file_mtime);
        let mut palette_applied = false;
        if let Some(path) = &new_palette_path {
            match Palette::load(path) {
                Ok(palette) => {
                    palette.apply(&mut new_cfg.colors);
                    self.palette_mtime = new_palette_mtime;
                    palette_applied = true;
                }
                Err(err) => {
                    // File yang ada tapi belum valid dibiarkan di-retry tick berikutnya
                    // (misal lagi ditulis editor/set-wallpaper); yang nggak ada = off.
                    if !path.exists() {
                        self.palette_mtime = None;
                    }
                    if self.debug && path.exists() {
                        eprintln!(
                            "[ryushell] palet {} gagal dibaca, pakai warna config: {err}",
                            path.display()
                        );
                    }
                }
            }
        } else {
            self.palette_mtime = None;
        }

        let font_changed = new_cfg.font != self.config.font;
        let new_fonts = if font_changed {
            match Fonts::load(&new_cfg.font) {
                Ok(fonts) => Some(fonts),
                Err(err) => {
                    if self.debug {
                        eprintln!("[ryushell] reload font gagal, pakai font lama: {err}");
                    }
                    return;
                }
            }
        } else {
            None
        };

        let old_height = self.config.bar.height;
        self.config = new_cfg;
        if let Some(fonts) = new_fonts {
            self.fonts = fonts;
        }
        self.apply_config(qh, old_height);
        if self.debug {
            if palette_applied && palette_changed {
                if let Some(path) = &new_palette_path {
                    eprintln!("[ryushell] tema disinkronkan dari {}", path.display());
                }
            }
            eprintln!(
                "[ryushell] config di-reload: {}",
                self.config_path.display()
            );
        }
    }

    fn apply_config(&mut self, qh: &QueueHandle<Self>, old_height: u32) {
        let _ = qh;
        let new_height = self.config.bar.height;
        if old_height != new_height {
            for bar in &mut self.bars {
                bar.layer.set_size(0, new_height);
                bar.layer.set_exclusive_zone(new_height as i32);
                bar.layer.commit();
                bar.dirty = true;
            }
        }

        self.clock_text = format_clock(&self.config.bar.clock_format);
        self.ram_text = self.sys.ram_text(&self.config.bar.ram_format);
        self.mark_bars_dirty();
    }
}

fn blit_rgba_to_argb(pixmap: &Pixmap, canvas: &mut [u8]) {
    // tiny-skia = RGBA8888 premultiplied; wl_shm ARGB8888 di little-endian = byte B,G,R,A.
    for (src, dst) in pixmap
        .data()
        .chunks_exact(4)
        .zip(canvas.chunks_exact_mut(4))
    {
        dst[0] = src[2];
        dst[1] = src[1];
        dst[2] = src[0];
        dst[3] = src[3];
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        new_factor: i32,
    ) {
        let scale = new_factor.max(1) as u32;
        for bar in &mut self.bars {
            if bar.layer.wl_surface() == surface && bar.scale != scale {
                bar.scale = scale;
                let _ = bar.layer.set_buffer_scale(scale);
                bar.dirty = true;
            }
        }
    }

    fn transform_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_transform: wl_output::Transform,
    ) {
    }

    fn frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _time: u32,
    ) {
    }

    fn surface_enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        output: wl_output::WlOutput,
    ) {
        self.sync_output(qh, &output);
    }

    fn update_output(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        output: wl_output::WlOutput,
    ) {
        self.sync_output(qh, &output);
    }

    fn output_destroyed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        output: wl_output::WlOutput,
    ) {
        self.remove_output(&output);
    }
}

impl LayerShellHandler for App {
    fn closed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, layer: &LayerSurface) {
        let before = self.bars.len();
        self.bars.retain(|b| b.layer != *layer);
        if self.bars.len() != before && self.debug {
            eprintln!("[ryushell] layer bar ditutup compositor");
        }
    }

    fn configure(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        let (new_w, new_h) = configure.new_size;
        let fallback_height = self.config.bar.height;
        if let Some(idx) = self.bars.iter().position(|b| b.layer == *layer) {
            let bar = &mut self.bars[idx];
            bar.width = NonZeroU32::new(new_w)
                .map(NonZeroU32::get)
                .unwrap_or(bar.width.max(1));
            bar.height = NonZeroU32::new(new_h)
                .map(NonZeroU32::get)
                .unwrap_or(fallback_height);
            bar.configured = true;
            bar.dirty = true;
        }
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }

    fn new_seat(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _seat: wl_seat::WlSeat) {}

    fn new_capability(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer && self.pointer.is_none() {
            match self.seat_state.get_pointer(qh, &seat) {
                Ok(pointer) => self.pointer = Some(pointer),
                Err(err) => {
                    if self.debug {
                        eprintln!("[ryushell] gagal ambil pointer: {err}");
                    }
                }
            }
        }
    }

    fn remove_capability(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer {
            if let Some(pointer) = self.pointer.take() {
                pointer.release();
            }
            self.clear_hover();
        }
    }

    fn remove_seat(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _seat: wl_seat::WlSeat) {
    }
}

impl PointerHandler for App {
    fn pointer_frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _pointer: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        for event in events {
            let Some(idx) = self.bar_index_for_surface(&event.surface) else {
                continue;
            };
            match &event.kind {
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                    self.update_hover(idx, event.position);
                }
                PointerEventKind::Leave { .. } => {
                    self.clear_hover();
                }
                PointerEventKind::Press { button, .. } if *button == BTN_LEFT => {
                    self.handle_press(idx, event.position);
                }
                PointerEventKind::Axis { vertical, .. } => {
                    self.handle_axis(idx, event.position, *vertical);
                }
                _ => {}
            }
        }
    }
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

delegate_compositor!(App);
delegate_output!(App);
delegate_shm!(App);
delegate_seat!(App);
delegate_pointer!(App);
delegate_layer!(App);
delegate_registry!(App);

/// Jalankan event loop Wayland + IPC Mango + timer.
pub fn run(
    mut app: App,
    mut event_queue: wayland_client::EventQueue<App>,
    qh: QueueHandle<App>,
    signal_fd: Arc<std::os::fd::OwnedFd>,
) -> Result<(), String> {
    // Roundtrip awal: ambil info output, bikin bar surface, tunggu configure.
    event_queue
        .roundtrip(&mut app)
        .map_err(|e| format!("roundtrip Wayland awal gagal: {e}"))?;
    if app.debug {
        eprintln!(
            "[ryushell] siap: {} bar, socket={:?}",
            app.bar_count(),
            app.socket_path()
        );
    }

    loop {
        event_queue
            .dispatch_pending(&mut app)
            .map_err(|e| format!("dispatch Wayland gagal: {e}"))?;
        app.flush_redraws(&qh);
        if app.should_exit() {
            break;
        }
        event_queue
            .flush()
            .map_err(|e| format!("flush Wayland gagal: {e}"))?;
        let Some(guard) = event_queue.prepare_read() else {
            continue;
        };
        let wl_fd = guard.connection_fd().as_raw_fd();
        let ipc_fd = app.ipc.wake.as_raw_fd();
        let sig_fd = signal_fd.as_raw_fd();
        let mut fds = [
            libc::pollfd {
                fd: wl_fd,
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: ipc_fd,
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: sig_fd,
                events: libc::POLLIN,
                revents: 0,
            },
        ];

        // Bangun tiap awal detik biar clock/statistik update pas; poll tetap bisa dibangunin IPC/wayland.
        let timeout_ms: i32 = 1000;
        let ret = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, timeout_ms) };
        if ret < 0 {
            let err = std::io::Error::last_os_error();
            drop(guard);
            if err.kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return Err(format!("poll gagal: {err}"));
        }

        if fds[0].revents & libc::POLLIN != 0 {
            guard
                .read()
                .map_err(|e| format!("baca event Wayland gagal: {e}"))?;
        } else {
            drop(guard);
        }

        if fds[1].revents & libc::POLLIN != 0 {
            crate::wake::drain(&app.ipc.wake);
            app.drain_ipc();
        }
        if fds[2].revents & libc::POLLIN != 0 {
            crate::wake::drain(&signal_fd);
            let sig = crate::signals::take_pending();
            match sig {
                libc::SIGHUP | libc::SIGUSR1 => app.reload_config(&qh),
                libc::SIGINT | libc::SIGTERM => {
                    app.request_exit();
                }
                _ => {}
            }
        }
        app.tick_if_due(&qh);
    }
    Ok(())
}
