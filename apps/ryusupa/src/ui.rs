use std::sync::{Arc, OnceLock};

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CursorIcon, FontFamily, FontId, Frame, Layout, Margin,
    Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui,
};

use crate::app::{Modal, Page, ResultKind, RootTask, RyusupaApp};
use crate::system::{human_size, StaticInfo};
use crate::targets::{self, CleanTarget};
use crate::tuning::{self, Scheduler};

const BG: Color32 = Color32::from_rgb(9, 12, 18);
const SIDEBAR: Color32 = Color32::from_rgb(12, 16, 24);
const CARD: Color32 = Color32::from_rgb(16, 22, 32);
const CARD_HOVER: Color32 = Color32::from_rgb(21, 29, 42);
const INPUT_BG: Color32 = Color32::from_rgb(8, 11, 17);
const BORDER: Color32 = Color32::from_rgb(28, 38, 54);
const BORDER_HOVER: Color32 = Color32::from_rgb(52, 68, 92);
const TEXT: Color32 = Color32::from_rgb(230, 237, 243);
const MUTED: Color32 = Color32::from_rgb(126, 140, 160);
const FAINT: Color32 = Color32::from_rgb(78, 92, 112);
const ACCENT: Color32 = Color32::from_rgb(94, 234, 212);
const ACCENT_HOVER: Color32 = Color32::from_rgb(132, 245, 230);
const GREEN: Color32 = Color32::from_rgb(74, 222, 128);
const YELLOW: Color32 = Color32::from_rgb(251, 191, 36);
const RED: Color32 = Color32::from_rgb(248, 113, 113);

const APP_ICON_SIZE: usize = 256;
const APP_ICON_RGBA: &[u8] = include_bytes!("../packaging/ryusupa-icon.rgba");

pub fn app_icon_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let image = egui::ColorImage::from_rgba_unmultiplied(
        [APP_ICON_SIZE, APP_ICON_SIZE],
        APP_ICON_RGBA,
    );
    ctx.load_texture("ryusupa-icon", image, egui::TextureOptions::LINEAR)
}

fn bold_family() -> FontFamily {
    static BOLD: OnceLock<Arc<str>> = OnceLock::new();
    FontFamily::Name(BOLD.get_or_init(|| "bold".into()).clone())
}

fn reg(size: f32) -> FontId {
    FontId::proportional(size)
}

fn bold(size: f32) -> FontId {
    FontId::new(size, bold_family())
}

fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}

pub fn setup(ctx: &egui::Context) {
    setup_fonts(ctx);
    setup_theme(ctx);
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let regular = std::fs::read("/usr/share/fonts/noto/NotoSans-Regular.ttf").ok();
    let bold_font = std::fs::read("/usr/share/fonts/noto/NotoSans-Bold.ttf").ok();

    if let Some(bytes) = regular {
        fonts.font_data.insert(
            "ryusupa-ui".to_string(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "ryusupa-ui".to_string());
    }

    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let bold_chain = match bold_font {
        Some(bytes) => {
            fonts.font_data.insert(
                "ryusupa-bold".to_string(),
                Arc::new(egui::FontData::from_owned(bytes)),
            );
            vec!["ryusupa-bold".to_string()]
        }
        None => fallback,
    };
    fonts
        .families
        .insert(FontFamily::Name("bold".into()), bold_chain);

    ctx.set_fonts(fonts);
}

fn setup_theme(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
    let mut visuals = egui::Visuals::dark();

    visuals.dark_mode = true;
    visuals.override_text_color = Some(TEXT);
    visuals.panel_fill = BG;
    visuals.window_fill = CARD;
    visuals.window_stroke = Stroke::new(1.0, BORDER_HOVER);
    visuals.window_corner_radius = egui::CornerRadius::same(16);
    visuals.faint_bg_color = CARD;
    visuals.extreme_bg_color = INPUT_BG;
    visuals.hyperlink_color = ACCENT;
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(94, 234, 212, 48);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);

    visuals.widgets.noninteractive.bg_fill = CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(10);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(22, 30, 44);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(22, 30, 44);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(10);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(30, 41, 59);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(30, 41, 59);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDER_HOVER);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(10);
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = Color32::from_rgb(38, 52, 74);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(38, 52, 74);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, BORDER_HOVER);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.active.corner_radius = egui::CornerRadius::same(10);
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.bg_fill = Color32::from_rgb(22, 30, 44);
    visuals.widgets.open.weak_bg_fill = Color32::from_rgb(22, 30, 44);
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.open.corner_radius = egui::CornerRadius::same(10);

    let mut scroll = egui::style::ScrollStyle::floating();
    scroll.floating_width = 4.0;
    scroll.bar_width = 8.0;
    scroll.floating_allocated_width = 14.0;
    scroll.bar_outer_margin = 4.0;
    scroll.handle_min_length = 28.0;
    scroll.dormant_background_opacity = 0.0;
    scroll.dormant_handle_opacity = 0.0;
    scroll.active_background_opacity = 0.22;
    scroll.active_handle_opacity = 0.42;
    scroll.interact_background_opacity = 0.55;
    scroll.interact_handle_opacity = 0.85;

    style.visuals = visuals;
    style.spacing.item_spacing = vec2(10.0, 10.0);
    style.spacing.button_padding = vec2(14.0, 8.0);
    style.spacing.window_margin = Margin::same(18);
    style.spacing.scroll = scroll;
    ctx.set_style_of(egui::Theme::Dark, style);
}

pub fn draw(app: &mut RyusupaApp, root: &mut Ui) {
    let ctx = root.ctx().clone();

    egui::Panel::left("ryusupa-sidebar")
        .exact_size(200.0)
        .resizable(false)
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(SIDEBAR)
                .inner_margin(Margin::symmetric(14, 18)),
        )
        .show(root, |ui| sidebar(ui, app));

    egui::CentralPanel::default()
        .frame(
            Frame::new()
                .fill(BG)
                .inner_margin(Margin::symmetric(24, 20)),
        )
        .show(root, |ui| match app.page {
            Page::Overview => overview_page(ui, app),
            Page::Cleaner => cleaner_page(ui, app),
            Page::Tuning => tuning_page(ui, app),
            Page::Monitor => {
                if matches!(app.modal, Modal::None) {
                    app.monitor.handle_shortcuts(&ctx);
                }
                app.monitor.page(ui);
                app.monitor.dialogs(&ctx);
            }
        });

    modals(&ctx, app);
}

fn sidebar(ui: &mut Ui, app: &mut RyusupaApp) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let (rect, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
        ui.painter().image(
            app.app_logo.id(),
            rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );

        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(RichText::new("ryusupa").font(bold(21.0)).color(TEXT));
            ui.label(
                RichText::new("clean · tune · monitor")
                    .font(reg(10.5))
                    .color(MUTED),
            );
        });
    });

    ui.add_space(28.0);
    ui.label(RichText::new("MENU").font(reg(10.0)).color(FAINT));
    ui.add_space(2.0);

    if nav_item(ui, app.page == Page::Overview, "01", "Overview") {
        app.page = Page::Overview;
    }
    ui.add_space(2.0);
    if nav_item(ui, app.page == Page::Cleaner, "02", "Cleaner") {
        app.page = Page::Cleaner;
    }
    ui.add_space(2.0);
    if nav_item(ui, app.page == Page::Tuning, "03", "Tuning") {
        app.page = Page::Tuning;
    }
    ui.add_space(2.0);
    if nav_item(ui, app.page == Page::Monitor, "04", "Monitor") {
        app.page = Page::Monitor;
    }

    ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
        ui.label(
            RichText::new(format!("v{}  ·  Rust", env!("CARGO_PKG_VERSION")))
                .font(reg(10.5))
                .color(FAINT),
        );
        ui.add_space(6.0);

        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(width, 56.0), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, 12.0, Color32::from_rgb(15, 20, 29));
        painter.rect_stroke(
            rect,
            12.0,
            Stroke::new(1.0, BORDER),
            StrokeKind::Inside,
        );
        painter.text(
            pos2(rect.left() + 13.0, rect.top() + 12.0),
            Align2::LEFT_TOP,
            "Aksi sistem",
            reg(10.5),
            MUTED,
        );
        painter.text(
            pos2(rect.left() + 13.0, rect.top() + 29.0),
            Align2::LEFT_TOP,
            "pakai sudo",
            reg(12.5),
            TEXT,
        );
    });
}

fn nav_item(ui: &mut Ui, selected: bool, index: &str, label: &str) -> bool {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 40.0), Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();

    let bg = if selected {
        Color32::from_rgb(19, 33, 39)
    } else if hovered {
        Color32::from_rgb(19, 26, 38)
    } else {
        Color32::TRANSPARENT
    };
    painter.rect_filled(rect, 10.0, bg);

    if selected {
        let bar = Rect::from_min_size(
            pos2(rect.left() + 1.0, rect.top() + 11.0),
            vec2(3.0, rect.height() - 22.0),
        );
        painter.rect_filled(bar, 2.0, ACCENT);
    }

    let fg = if selected {
        ACCENT
    } else if hovered {
        TEXT
    } else {
        MUTED
    };
    painter.text(
        pos2(rect.left() + 15.0, rect.center().y),
        Align2::LEFT_CENTER,
        index,
        mono(10.5),
        if selected { ACCENT } else { FAINT },
    );
    painter.text(
        pos2(rect.left() + 42.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        reg(14.0),
        fg,
    );

    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    response.clicked()
}

fn page_header(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).font(bold(27.0)).color(TEXT));
    ui.add_space(-2.0);
    ui.label(RichText::new(subtitle).font(reg(12.5)).color(MUTED));
}

fn host_pill(ui: &mut Ui, host: &str, distro: &str) {
    let font = reg(12.5);
    let label = if distro.is_empty() {
        host.to_string()
    } else {
        format!("{host} · {distro}")
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label, font, TEXT);
    let width = galley.size().x + 38.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 14.0, CARD);
    painter.rect_stroke(rect, 14.0, Stroke::new(1.0, BORDER), StrokeKind::Inside);
    painter.circle_filled(pos2(rect.left() + 15.0, rect.center().y), 3.5, GREEN);
    painter.galley(
        pos2(
            rect.left() + 25.0,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        TEXT,
    );
}

fn overview_page(ui: &mut Ui, app: &RyusupaApp) {
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    page_header(
                        ui,
                        "Overview",
                        "Spesifikasi komputer dan kondisi sistem.",
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if app.info_ready {
                        host_pill(ui, &app.info.hostname, &app.info.os);
                    } else {
                        host_pill(ui, "memuat...", "");
                    }
                });
            });

            ui.add_space(16.0);

            specs_card(
                ui,
                &app.info,
                app.info_ready,
                app.live.disk,
                app.live_ready,
                &app.live.failed,
            );
        });
}

fn stat_card(
    ui: &mut Ui,
    label: &str,
    value: &str,
    sub: &str,
    bar: Option<(f32, Color32)>,
) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 108.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 16.0, CARD);
    painter.rect_stroke(rect, 16.0, Stroke::new(1.0, BORDER), StrokeKind::Inside);

    let inner = rect.width() - 32.0;
    let label_fit = fit_text(painter, label, reg(10.5), inner);
    let value_size = fit_value_size(painter, value, 25.0, 15.0, inner);
    let value_fit = fit_text(painter, value, bold(value_size), inner);
    let sub_fit = fit_text(painter, sub, reg(10.5), inner);

    painter.text(
        pos2(rect.left() + 16.0, rect.top() + 14.0),
        Align2::LEFT_TOP,
        label_fit,
        reg(10.5),
        MUTED,
    );
    painter.text(
        pos2(rect.left() + 16.0, rect.top() + 33.0),
        Align2::LEFT_TOP,
        value_fit,
        bold(value_size),
        TEXT,
    );
    painter.text(
        pos2(rect.left() + 16.0, rect.top() + 73.0),
        Align2::LEFT_TOP,
        sub_fit,
        reg(10.5),
        MUTED,
    );

    if let Some((ratio, color)) = bar {
        let track = Rect::from_min_max(
            pos2(rect.left() + 16.0, rect.bottom() - 14.0),
            pos2(rect.right() - 16.0, rect.bottom() - 9.0),
        );
        painter.rect_filled(track, 3.0, Color32::from_rgb(28, 38, 54));
        let ratio = ratio.clamp(0.0, 1.0);
        if ratio > 0.0 {
            let fill = Rect::from_min_size(
                track.min,
                vec2((track.width() * ratio).max(3.0), track.height()),
            );
            painter.rect_filled(fill, 3.0, color);
        }
    }
}

fn specs_card(
    ui: &mut Ui,
    info: &StaticInfo,
    info_ready: bool,
    disk: Option<(u64, u64)>,
    live_ready: bool,
    failed: &[String],
) {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(16.0)
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Spesifikasi").font(bold(15.0)).color(TEXT));
            ui.add_space(6.0);

            let loading = || "memuat...".to_string();
            info_row(
                ui,
                "CPU",
                if info_ready { &info.cpu_model } else { "memuat..." },
            );
            let gpu = if !info_ready {
                "memuat..."
            } else if info.gpu.is_empty() {
                "—"
            } else {
                info.gpu.as_str()
            };
            info_row(ui, "GPU", gpu);
            let cores = if info_ready {
                format!("{} logical", info.cores)
            } else {
                loading()
            };
            info_row(ui, "Core / thread", &cores);
            let ram = if !info_ready {
                loading()
            } else if info.ram_total > 0 {
                human_size(info.ram_total)
            } else {
                "—".to_string()
            };
            info_row(ui, "RAM", &ram);
            let swap = if !info_ready {
                loading()
            } else if info.swap_total > 0 {
                human_size(info.swap_total)
            } else {
                "tidak ada".to_string()
            };
            info_row(ui, "Swap", &swap);
            let disk_text = if !live_ready {
                loading()
            } else {
                match disk {
                    Some((_, total)) => human_size(total),
                    None => "—".to_string(),
                }
            };
            info_row(ui, "Disk /", &disk_text);
            info_row(ui, "Arsitektur", std::env::consts::ARCH);

            ui.add_space(4.0);
            divider(ui);
            ui.add_space(4.0);

            let os = if info_ready { &info.os } else { "memuat..." };
            let kernel = if info_ready {
                &info.kernel
            } else {
                "memuat..."
            };
            let hostname = if info_ready {
                &info.hostname
            } else {
                "memuat..."
            };
            info_row(ui, "OS", os);
            info_row(ui, "Kernel", kernel);
            info_row(ui, "Hostname", hostname);
            let packages = if info_ready {
                format!("{} ({})", info.packages, crate::system::package_manager_label())
            } else {
                loading()
            };
            info_row(ui, "Packages", &packages);

            ui.add_space(8.0);
            divider(ui);
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Failed units").font(reg(11.0)).color(MUTED));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if live_ready {
                        let color = if failed.is_empty() { GREEN } else { RED };
                        ui.label(
                            RichText::new(failed.len().to_string())
                                .font(bold(12.5))
                                .color(color),
                        );
                    } else {
                        ui.label(RichText::new("—").font(bold(12.5)).color(FAINT));
                    }
                });
            });
            ui.add_space(2.0);

            if !live_ready {
                status_line(ui, FAINT, "Memeriksa unit systemd...");
            } else if failed.is_empty() {
                status_line(ui, GREEN, "Semua unit systemd sehat");
            } else {
                for unit in failed.iter().take(3) {
                    status_line(ui, RED, unit);
                }
                if failed.len() > 3 {
                    ui.label(
                        RichText::new(format!("+{} lainnya", failed.len() - 3))
                            .font(reg(11.0))
                            .color(MUTED),
                    );
                }
            }
        });
}

fn info_row(ui: &mut Ui, key: &str, value: &str) {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 25.0), Sense::hover());
    let painter = ui.painter();
    painter.text(
        pos2(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        key,
        reg(12.0),
        MUTED,
    );
    let key_w = painter
        .layout_no_wrap(key.to_string(), reg(12.0), MUTED)
        .size()
        .x;
    let max_value = (rect.width() - key_w - 14.0).max(40.0);
    let value = fit_text(painter, value, reg(12.5), max_value);
    painter.text(
        pos2(rect.right(), rect.center().y),
        Align2::RIGHT_CENTER,
        &value,
        reg(12.5),
        TEXT,
    );
    let _ = response.on_hover_text(value);
}

fn status_line(ui: &mut Ui, color: Color32, text: &str) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 21.0), Sense::hover());
    let painter = ui.painter();
    painter.circle_filled(pos2(rect.left() + 4.0, rect.center().y), 3.0, color);
    let text = fit_text(painter, text, reg(12.0), rect.width() - 16.0);
    painter.text(
        pos2(rect.left() + 14.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        reg(12.0),
        if color == GREEN { MUTED } else { TEXT },
    );
}

fn divider(ui: &mut Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, BORDER);
}

struct TargetSummary {
    name: &'static str,
    size: Option<u64>,
    root: bool,
}

fn cleaner_page(ui: &mut Ui, app: &mut RyusupaApp) {
    let ctx = ui.ctx().clone();

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    page_header(
                        ui,
                        "Cleaner",
                        "Pilih yang mau dibuang. Ukuran dihitung ulang tiap scan.",
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let can_scan = !app.scanning() && !app.cleaning();
                    if secondary_button(ui, "Scan ulang", can_scan).clicked() {
                        app.spawn_scan(&ctx);
                    }
                    if app.scanning() {
                        ui.add(egui::Spinner::new().size(16.0).color(ACCENT));
                    }
                });
            });

            ui.add_space(16.0);

            if app.targets.is_empty() {
                if app.scanning() {
                    Frame::new()
                        .fill(CARD)
                        .stroke(Stroke::new(1.0, BORDER))
                        .corner_radius(16.0)
                        .inner_margin(Margin::same(28))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.add(egui::Spinner::new().size(20.0).color(ACCENT));
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new("Menghitung ukuran cache & paket...")
                                        .font(reg(13.0))
                                        .color(MUTED),
                                );
                            });
                        });
                }
                return;
            }

            let selected_count = app.targets.iter().filter(|t| t.selected).count();
            let selected_total: u64 = app
                .targets
                .iter()
                .filter(|t| t.selected)
                .filter_map(|t| t.size)
                .sum();
            let can_clean = selected_count > 0 && !app.scanning() && !app.cleaning();

            let ask_confirm = Frame::new()
                .fill(CARD)
                .stroke(Stroke::new(1.0, BORDER))
                .corner_radius(18.0)
                .inner_margin(Margin::same(20))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let mut clicked = false;
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Potensi dibebaskan")
                                    .font(reg(11.5))
                                    .color(MUTED),
                            );
                            ui.add_space(2.0);
                            let total_text = if selected_count == 0 {
                                "0 B".to_string()
                            } else {
                                format!("~{}", human_size(selected_total))
                            };
                            ui.label(
                                RichText::new(total_text)
                                    .font(bold(36.0))
                                    .color(if selected_count > 0 { ACCENT } else { MUTED }),
                            );
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(format!(
                                    "{selected_count} dari {} target dipilih",
                                    app.targets.len()
                                ))
                                .font(reg(12.0))
                                .color(MUTED),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if primary_button(ui, "Bersihkan sekarang", can_clean, 190.0).clicked()
                            {
                                clicked = true;
                            }
                        });
                    });
                    clicked
                })
                .inner;

            if ask_confirm {
                let needs_sudo = app
                    .targets
                    .iter()
                    .any(|t| t.selected && t.root)
                    && !targets::sudo_cached();
                app.modal = Modal::Confirm { needs_sudo };
            }

            ui.add_space(16.0);

            let mut select_all = false;
            let mut clear_all = false;
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Target pembersihan")
                        .font(bold(14.0))
                        .color(TEXT),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if text_button(ui, "Kosongkan").clicked() {
                        clear_all = true;
                    }
                    if text_button(ui, "Pilih semua").clicked() {
                        select_all = true;
                    }
                });
            });

            if select_all {
                for target in &mut app.targets {
                    target.selected = true;
                }
            }
            if clear_all {
                for target in &mut app.targets {
                    target.selected = false;
                }
            }

            ui.add_space(2.0);

            let mut toggles: Vec<usize> = Vec::new();
            for (index, target) in app.targets.iter().enumerate() {
                if target_row(ui, target) {
                    toggles.push(index);
                }
            }
            for index in toggles {
                app.targets[index].selected = !app.targets[index].selected;
            }
        });
}

fn target_row(ui: &mut Ui, target: &CleanTarget) -> bool {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 66.0), Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();

    let bg = if hovered {
        CARD_HOVER
    } else if target.selected {
        Color32::from_rgb(17, 25, 35)
    } else {
        CARD
    };
    painter.rect_filled(rect, 14.0, bg);
    let border = if target.selected {
        Color32::from_rgb(34, 62, 66)
    } else {
        BORDER
    };
    painter.rect_stroke(rect, 14.0, Stroke::new(1.0, border), StrokeKind::Inside);

    let checkbox = Rect::from_center_size(
        pos2(rect.left() + 30.0, rect.center().y),
        vec2(20.0, 20.0),
    );
    if target.selected {
        painter.rect_filled(checkbox, 6.0, ACCENT);
        let stroke = Stroke::new(2.0, BG);
        let p1 = pos2(checkbox.left() + 4.8, checkbox.center().y + 0.4);
        let p2 = pos2(checkbox.left() + 8.6, checkbox.bottom() - 5.4);
        let p3 = pos2(checkbox.right() - 4.2, checkbox.top() + 5.2);
        painter.line_segment([p1, p2], stroke);
        painter.line_segment([p2, p3], stroke);
    } else {
        painter.rect_filled(checkbox, 6.0, Color32::from_rgb(11, 16, 24));
        painter.rect_stroke(
            checkbox,
            6.0,
            Stroke::new(1.0, Color32::from_rgb(52, 66, 88)),
            StrokeKind::Inside,
        );
    }

    let text_x = rect.left() + 56.0;
    let right_x = rect.right() - 18.0;

    let name_galley = painter.layout_no_wrap(target.name.to_string(), bold(14.0), TEXT);
    let name_width = name_galley.size().x;
    painter.galley(pos2(text_x, rect.top() + 13.0), name_galley, TEXT);

    if target.root {
        let tag_galley = painter.layout_no_wrap("sudo".to_string(), reg(10.0), YELLOW);
        let tag_width = tag_galley.size().x + 14.0;
        let tag_rect = Rect::from_min_size(
            pos2(text_x + name_width + 10.0, rect.top() + 15.0),
            vec2(tag_width, 18.0),
        );
        painter.rect_filled(
            tag_rect,
            9.0,
            Color32::from_rgba_unmultiplied(251, 191, 36, 22),
        );
        painter.galley(
            pos2(
                tag_rect.left() + 7.0,
                tag_rect.center().y - tag_galley.size().y / 2.0,
            ),
            tag_galley,
            YELLOW,
        );
    }

    let max_desc = (right_x - 112.0 - text_x).max(60.0);
    let desc = fit_text(painter, target.desc, reg(12.0), max_desc);
    let desc_color = if target.size == Some(0) { FAINT } else { MUTED };
    painter.text(
        pos2(text_x, rect.top() + 37.0),
        Align2::LEFT_TOP,
        desc,
        reg(12.0),
        desc_color,
    );

    let size_text = match target.size {
        Some(value) => human_size(value),
        None => "—".to_string(),
    };
    let size_color = match target.size {
        Some(0) => MUTED,
        None => MUTED,
        _ => TEXT,
    };
    painter.text(
        pos2(right_x, rect.top() + 14.0),
        Align2::RIGHT_TOP,
        size_text,
        bold(15.5),
        size_color,
    );
    painter.text(
        pos2(right_x, rect.top() + 39.0),
        Align2::RIGHT_TOP,
        &target.detail,
        reg(11.0),
        MUTED,
    );

    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    response.clicked()
}

fn tuning_page(ui: &mut Ui, app: &mut RyusupaApp) {
    let state = app.tuning.clone();
    let mut pending = app.tuning_pending.clone();
    let busy = app.scanning() || app.cleaning() || app.tuning_busy();
    let plan = tuning::plan(&state, &pending);
    let mut refresh = false;
    let mut apply_clicked = false;

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    page_header(
                        ui,
                        "Tuning",
                        "Optimasi esensial ala CachyOS, aman untuk Arch Linux vanilla.",
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if secondary_button(ui, "Refresh", !busy).clicked() {
                        refresh = true;
                    }
                });
            });

            ui.add_space(16.0);

            let plan_names = plan
                .iter()
                .map(|action| action.short_name())
                .collect::<Vec<_>>()
                .join(" · ");
            let can_apply = !plan.is_empty() && !busy;
            let summary_text = if plan.is_empty() {
                "Sistem sudah sesuai pilihan".to_string()
            } else {
                format!("{} aksi: {plan_names}", plan.len())
            };
            let value_text = if plan.is_empty() {
                "Siap".to_string()
            } else {
                format!("{} aksi", plan.len())
            };

            let clicked = Frame::new()
                .fill(CARD)
                .stroke(Stroke::new(1.0, BORDER))
                .corner_radius(18.0)
                .inner_margin(Margin::same(20))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let mut clicked = false;
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Perubahan tertunda")
                                    .font(reg(11.5))
                                    .color(MUTED),
                            );
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(value_text)
                                    .font(bold(32.0))
                                    .color(if can_apply { ACCENT } else { MUTED }),
                            );
                            ui.add_space(2.0);
                            ui.label(RichText::new(summary_text).font(reg(12.0)).color(MUTED));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if primary_button(ui, "Terapkan tuning", can_apply, 190.0).clicked() {
                                clicked = true;
                            }
                        });
                    });
                    clicked
                })
                .inner;
            if clicked {
                apply_clicked = true;
            }

            ui.add_space(14.0);

            let kernel_sub = if state.bore {
                "BORE aktif"
            } else {
                "kernel bawaan"
            };
            let sched_sub = if state.sched_ext_enabled {
                "sched_ext aktif"
            } else if state.sched_ext_supported {
                "sched_ext siap"
            } else {
                "sched_ext tidak didukung"
            };
            let zram_value = if state.zram_active {
                human_size(state.zram_size)
            } else {
                "Off".to_string()
            };
            let zram_sub = if state.zram_active {
                format!("{} swap", state.zram_alg)
            } else if state.zram_conf {
                "terkonfigurasi".to_string()
            } else {
                "belum aktif".to_string()
            };
            let active_label = state.active_label();

            ui.columns(4, |cols| {
                stat_card(
                    &mut cols[0],
                    "KERNEL",
                    &state.kernel_short,
                    kernel_sub,
                    None,
                );
                stat_card(
                    &mut cols[1],
                    "SCHEDULER",
                    &active_label,
                    sched_sub,
                    None,
                );
                let governor_sub = if state.governor_managed.is_some() {
                    "diatur Ryusupa"
                } else {
                    "CPU scaling"
                };
                stat_card(
                    &mut cols[2],
                    "GOVERNOR",
                    &state.governor,
                    governor_sub,
                    None,
                );
                stat_card(&mut cols[3], "ZRAM", &zram_value, &zram_sub, None);
            });

            ui.add_space(14.0);

            Frame::new()
                .fill(CARD)
                .stroke(Stroke::new(1.0, BORDER))
                .corner_radius(16.0)
                .inner_margin(Margin::same(18))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("CPU Scheduler").font(bold(15.0)).color(TEXT));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new("sched_ext").font(reg(11.0)).color(FAINT));
                        });
                    });
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(
                            "Ryusupa atur /etc/default/scx + scx.service. scx-scheds diinstall otomatis kalau belum ada.",
                        )
                        .font(reg(11.5))
                        .color(MUTED),
                    );

                    if !state.sched_ext_supported {
                        ui.add_space(8.0);
                        warning_box(
                            ui,
                            "Kernel belum mendukung sched_ext (butuh kernel >= 6.12 dengan CONFIG_SCHED_CLASS_EXT).",
                        );
                    }

                    ui.add_space(10.0);
                    for sched in Scheduler::CHOICES {
                        let disabled =
                            !state.sched_ext_supported && sched != Scheduler::Default;
                        let active = state.scheduler_active == sched
                            && state.scheduler_active_other.is_none();
                        if choice_row(ui, sched, pending.scheduler == sched, active, disabled) {
                            pending.scheduler = sched;
                        }
                        ui.add_space(4.0);
                    }

                    if !state.scx_installed {
                        ui.label(
                            RichText::new(
                                "scx-scheds belum terpasang - akan diunduh otomatis (butuh internet) saat diterapkan.",
                            )
                            .font(reg(11.0))
                            .color(FAINT),
                        );
                    }
                });

            ui.add_space(12.0);

            Frame::new()
                .fill(CARD)
                .stroke(Stroke::new(1.0, BORDER))
                .corner_radius(16.0)
                .inner_margin(Margin::same(18))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("CPU Governor").font(bold(15.0)).color(TEXT));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new("cpufreq").font(reg(11.0)).color(FAINT));
                        });
                    });
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(
                            "Atur scaling governor semua core lewat service oneshot supaya tetap berlaku setelah reboot.",
                        )
                        .font(reg(11.5))
                        .color(MUTED),
                    );
                    ui.add_space(10.0);
                    let choices = tuning::governor_choices(&state.governor_available);
                    if choices.is_empty() {
                        ui.label(
                            RichText::new("CPU ini tidak menyediakan cpufreq scaling governor.")
                                .font(reg(11.5))
                                .color(FAINT),
                        );
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                            if option_chip(ui, "Bawaan", pending.governor.is_none()) {
                                pending.governor = None;
                            }
                            for gov in &choices {
                                if option_chip(
                                    ui,
                                    gov,
                                    pending.governor.as_deref() == Some(gov.as_str()),
                                ) {
                                    pending.governor = Some(gov.clone());
                                }
                            }
                        });
                        ui.add_space(8.0);
                        let managed = match &state.governor_managed {
                            Some(g) => format!("diatur Ryusupa: {g}"),
                            None => "tidak diatur Ryusupa".to_string(),
                        };
                        ui.label(
                            RichText::new(format!(
                                "Aktif sekarang: {} · {}. Pilihan Bawaan melepas aturan Ryusupa (governor tetap sampai reboot).",
                                state.governor, managed
                            ))
                            .font(reg(11.0))
                            .color(FAINT),
                        );
                    }
                });

            ui.add_space(12.0);

            Frame::new()
                .fill(CARD)
                .stroke(Stroke::new(1.0, BORDER))
                .corner_radius(16.0)
                .inner_margin(Margin::same(18))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Tuning sistem & I/O").font(bold(15.0)).color(TEXT));
                    ui.add_space(10.0);
                    if toggle_row(
                        ui,
                        "Profil sysctl desktop",
                        "swappiness, dirty bytes, vfs cache, CFS, BBR + fq, TCP low-latency",
                        pending.sysctl,
                    ) {
                        pending.sysctl = !pending.sysctl;
                    }
                    ui.add_space(4.0);
                    if toggle_row(
                        ui,
                        "I/O scheduler otomatis",
                        "NVMe none, SSD mq-deadline, HDD BFQ + read-ahead",
                        pending.io,
                    ) {
                        pending.io = !pending.io;
                    }
                    ui.add_space(4.0);
                    if toggle_row(
                        ui,
                        "Batasi log journald",
                        "SystemMaxUse 200M, RuntimeMaxUse 64M",
                        pending.journald,
                    ) {
                        pending.journald = !pending.journald;
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!(
                            "Scheduler disk sekarang: {}",
                            state.io_summary()
                        ))
                        .font(reg(11.0))
                        .color(FAINT),
                    );
                });

            ui.add_space(12.0);

            Frame::new()
                .fill(CARD)
                .stroke(Stroke::new(1.0, BORDER))
                .corner_radius(16.0)
                .inner_margin(Margin::same(18))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("ZRAM swap").font(bold(15.0)).color(TEXT));
                    ui.add_space(10.0);
                    if state.zram_active {
                        let width = ui.available_width();
                        let (rect, _) = ui.allocate_exact_size(vec2(width, 22.0), Sense::hover());
                        let painter = ui.painter();
                        painter.circle_filled(
                            pos2(rect.left() + 4.0, rect.center().y),
                            3.5,
                            GREEN,
                        );
                        painter.text(
                            pos2(rect.left() + 14.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            "ZRAM aktif",
                            reg(13.0),
                            TEXT,
                        );
                        painter.text(
                            pos2(rect.right(), rect.center().y),
                            Align2::RIGHT_CENTER,
                            format!("{} · {}", human_size(state.zram_size), state.zram_alg),
                            reg(12.0),
                            GREEN,
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(
                                "Swap terkompresi di RAM (zram-generator, setengah RAM, zstd).",
                            )
                            .font(reg(11.5))
                            .color(MUTED),
                        );
                    } else {
                        if toggle_row(
                            ui,
                            "Aktifkan ZRAM swap",
                            "Swap terkompresi di RAM (zstd, ukuran setengah RAM)",
                            pending.zram,
                        ) {
                            pending.zram = !pending.zram;
                        }
                        ui.add_space(6.0);
                        let hint = if state.zram_conf {
                            "Konfigurasi zram-generator sudah ada, tinggal diaktifkan."
                        } else if !state.zram_pkg {
                            "zram-generator akan diunduh otomatis (butuh internet) saat diaktifkan."
                        } else {
                            "zram-generator siap dipakai."
                        };
                        ui.label(RichText::new(hint).font(reg(11.0)).color(FAINT));
                    }
                });

            ui.add_space(10.0);
            ui.label(
                RichText::new("Semua perubahan pakai sudo. Password diminta sekali saat diterapkan.")
                    .font(reg(11.0))
                    .color(FAINT),
            );
        });

    app.tuning_pending = pending;
    if refresh {
        app.refresh_tuning();
    }
    if apply_clicked && !busy {
        let plan = tuning::plan(&app.tuning, &app.tuning_pending);
        if !plan.is_empty() {
            let needs_sudo = !targets::sudo_cached();
            app.modal = Modal::TuneConfirm { needs_sudo };
        }
    }
}

fn warning_box(ui: &mut Ui, text: &str) {
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(251, 191, 36, 16))
        .stroke(Stroke::new(
            1.0,
            Color32::from_rgba_unmultiplied(251, 191, 36, 50),
        ))
        .corner_radius(10.0)
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(text).font(reg(12.0)).color(YELLOW));
        });
}

fn choice_row(
    ui: &mut Ui,
    sched: Scheduler,
    selected: bool,
    active: bool,
    disabled: bool,
) -> bool {
    let width = ui.available_width();
    let sense = if disabled {
        Sense::hover()
    } else {
        Sense::click()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, 54.0), sense);
    let hovered = !disabled && response.hovered();
    let painter = ui.painter();

    let bg = if selected && !disabled {
        Color32::from_rgb(17, 25, 35)
    } else if hovered {
        CARD_HOVER
    } else {
        Color32::from_rgb(13, 18, 27)
    };
    painter.rect_filled(rect, 12.0, bg);
    let border = if selected && !disabled {
        Color32::from_rgb(34, 62, 66)
    } else {
        BORDER
    };
    painter.rect_stroke(rect, 12.0, Stroke::new(1.0, border), StrokeKind::Inside);

    let radio_center = pos2(rect.left() + 24.0, rect.center().y);
    if selected && !disabled {
        painter.circle_filled(radio_center, 8.0, ACCENT);
        painter.circle_filled(radio_center, 3.2, BG);
    } else {
        painter.circle_stroke(
            radio_center,
            7.5,
            Stroke::new(1.5, if disabled { FAINT } else { BORDER_HOVER }),
        );
    }

    let title_color = if disabled { FAINT } else { TEXT };
    let desc_color = if disabled { FAINT } else { MUTED };
    let text_x = rect.left() + 44.0;
    let right_space = if active { 66.0 } else { 14.0 };
    let max_text = (rect.right() - right_space - text_x).max(60.0);

    painter.text(
        pos2(text_x, rect.top() + 9.0),
        Align2::LEFT_TOP,
        sched.label(),
        bold(13.5),
        title_color,
    );
    let desc = fit_text(painter, sched.desc(), reg(11.5), max_text);
    painter.text(
        pos2(text_x, rect.top() + 29.0),
        Align2::LEFT_TOP,
        desc,
        reg(11.5),
        desc_color,
    );

    if active {
        let badge_galley = painter.layout_no_wrap("aktif".to_string(), reg(10.0), GREEN);
        let badge_w = badge_galley.size().x + 14.0;
        let badge_rect = Rect::from_min_size(
            pos2(rect.right() - 14.0 - badge_w, rect.center().y - 9.0),
            vec2(badge_w, 18.0),
        );
        painter.rect_filled(
            badge_rect,
            9.0,
            Color32::from_rgba_unmultiplied(74, 222, 128, 22),
        );
        painter.galley(
            pos2(
                badge_rect.left() + 7.0,
                badge_rect.center().y - badge_galley.size().y / 2.0,
            ),
            badge_galley,
            GREEN,
        );
    }

    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    response.clicked() && !disabled
}

fn option_chip(ui: &mut Ui, label: &str, selected: bool) -> bool {
    let font = if selected { bold(12.0) } else { reg(12.0) };
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, TEXT);
    let width = galley.size().x + 28.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, 32.0), Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();
    let fill = if selected {
        Color32::from_rgba_unmultiplied(94, 234, 212, 26)
    } else if hovered {
        CARD_HOVER
    } else {
        Color32::from_rgb(13, 18, 27)
    };
    painter.rect_filled(rect, 9.0, fill);
    let border = if selected {
        Color32::from_rgb(34, 90, 86)
    } else {
        BORDER
    };
    painter.rect_stroke(rect, 9.0, Stroke::new(1.0, border), StrokeKind::Inside);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        if selected { bold(12.0) } else { reg(12.0) },
        if selected { ACCENT } else { TEXT },
    );
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    response.clicked()
}

fn toggle_row(ui: &mut Ui, title: &str, desc: &str, checked: bool) -> bool {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 58.0), Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();

    let bg = if hovered { CARD_HOVER } else { CARD };
    painter.rect_filled(rect, 12.0, bg);
    let border = if checked {
        Color32::from_rgb(34, 62, 66)
    } else {
        BORDER
    };
    painter.rect_stroke(rect, 12.0, Stroke::new(1.0, border), StrokeKind::Inside);

    let text_x = rect.left() + 16.0;
    let max_text = (rect.width() - 16.0 - 64.0).max(60.0);
    painter.text(
        pos2(text_x, rect.top() + 10.0),
        Align2::LEFT_TOP,
        title,
        bold(13.5),
        TEXT,
    );
    let desc = fit_text(painter, desc, reg(11.5), max_text);
    painter.text(
        pos2(text_x, rect.top() + 30.0),
        Align2::LEFT_TOP,
        desc,
        reg(11.5),
        MUTED,
    );

    let track = Rect::from_center_size(
        pos2(rect.right() - 32.0, rect.center().y),
        vec2(38.0, 20.0),
    );
    if checked {
        painter.rect_filled(track, 10.0, ACCENT);
        painter.circle_filled(
            pos2(track.right() - 10.0, track.center().y),
            7.0,
            BG,
        );
    } else {
        painter.rect_filled(track, 10.0, Color32::from_rgb(11, 16, 24));
        painter.rect_stroke(
            track,
            10.0,
            Stroke::new(1.0, Color32::from_rgb(52, 66, 88)),
            StrokeKind::Inside,
        );
        painter.circle_filled(
            pos2(track.left() + 10.0, track.center().y),
            6.0,
            MUTED,
        );
    }

    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    response.clicked()
}

fn primary_button(ui: &mut Ui, text: &str, enabled: bool, min_width: f32) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), bold(13.5), BG);
    let width = (galley.size().x + 44.0).max(min_width);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, 42.0), sense);
    let hovered = enabled && response.hovered();
    let painter = ui.painter();
    let fill = if !enabled {
        Color32::from_rgb(26, 44, 46)
    } else if hovered {
        ACCENT_HOVER
    } else {
        ACCENT
    };
    painter.rect_filled(rect, 12.0, fill);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        bold(13.5),
        if enabled {
            BG
        } else {
            Color32::from_rgb(84, 110, 112)
        },
    );
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    response
}

fn secondary_button(ui: &mut Ui, text: &str, enabled: bool) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), reg(13.0), TEXT);
    let width = (galley.size().x + 30.0).max(104.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, 36.0), sense);
    let hovered = enabled && response.hovered();
    let painter = ui.painter();
    let fill = if !enabled {
        Color32::from_rgb(14, 19, 28)
    } else if hovered {
        Color32::from_rgb(30, 41, 59)
    } else {
        CARD
    };
    painter.rect_filled(rect, 10.0, fill);
    painter.rect_stroke(
        rect,
        10.0,
        Stroke::new(1.0, if hovered { BORDER_HOVER } else { BORDER }),
        StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        reg(13.0),
        if enabled { TEXT } else { FAINT },
    );
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    response
}

fn text_button(ui: &mut Ui, text: &str) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), reg(12.0), MUTED);
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x + 14.0, 24.0), Sense::click());
    let hovered = response.hovered();
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        reg(12.0),
        if hovered { ACCENT } else { MUTED },
    );
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    response
}

fn modal_frame() -> Frame {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, Color32::from_rgb(38, 51, 72)))
        .corner_radius(18.0)
        .inner_margin(Margin::same(22))
        .shadow(egui::Shadow {
            offset: [0, 12],
            blur: 32,
            spread: 0,
            color: Color32::from_black_alpha(140),
        })
}

fn modals(ctx: &egui::Context, app: &mut RyusupaApp) {
    let summary: Vec<TargetSummary> = if matches!(app.modal, Modal::Confirm { .. }) {
        app.targets
            .iter()
            .filter(|t| t.selected)
            .map(|t| TargetSummary {
                name: t.name,
                size: t.size,
                root: t.root,
            })
            .collect()
    } else {
        Vec::new()
    };
    let summary_total: u64 = summary.iter().filter_map(|t| t.size).sum();
    let tune_plan = if matches!(app.modal, Modal::TuneConfirm { .. }) {
        tuning::plan(&app.tuning, &app.tuning_pending)
    } else {
        Vec::new()
    };

    let mut replace: Option<Modal> = None;
    let mut start_clean = false;
    let mut start_tune = false;
    let mut start_auth: Option<String> = None;

    match &mut app.modal {
        Modal::None => {}
        Modal::Confirm { needs_sudo } => {
            let needs_sudo = *needs_sudo;
            let mut action = 0u8;
            let response = egui::Modal::new(egui::Id::unique("ryusupa-confirm"))
                .backdrop_color(Color32::from_black_alpha(140))
                .frame(modal_frame())
                .show(ctx, |ui| {
                    ui.set_width(430.0);
                    ui.label(
                        RichText::new("Bersihkan sekarang?")
                            .font(bold(20.0))
                            .color(TEXT),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new("Target berikut akan dibersihkan permanen:")
                            .font(reg(13.0))
                            .color(MUTED),
                    );
                    ui.add_space(10.0);

                    for item in &summary {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(item.name).font(reg(13.0)).color(TEXT));
                            if item.root {
                                Frame::new()
                                    .fill(Color32::from_rgba_unmultiplied(251, 191, 36, 22))
                                    .corner_radius(8.0)
                                    .inner_margin(Margin::symmetric(7, 2))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new("sudo").font(reg(10.0)).color(YELLOW),
                                        );
                                    });
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let size = item
                                    .size
                                    .map(human_size)
                                    .unwrap_or_else(|| "—".to_string());
                                ui.label(RichText::new(size).font(reg(12.5)).color(MUTED));
                            });
                        });
                    }

                    ui.add_space(6.0);
                    divider(ui);
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("~{}", human_size(summary_total)))
                                .font(bold(16.0))
                                .color(ACCENT),
                        );
                        ui.label(
                            RichText::new("akan dibebaskan")
                                .font(reg(12.0))
                                .color(MUTED),
                        );
                    });

                    if needs_sudo {
                        ui.add_space(10.0);
                        Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(251, 191, 36, 16))
                            .stroke(Stroke::new(
                                1.0,
                                Color32::from_rgba_unmultiplied(251, 191, 36, 50),
                            ))
                            .corner_radius(10.0)
                            .inner_margin(Margin::symmetric(12, 9))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new("Aksi sistem butuh password sudo.")
                                        .font(reg(12.0))
                                        .color(YELLOW),
                                );
                            });
                    }

                    ui.add_space(14.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary_button(ui, "Bersihkan", !summary.is_empty(), 130.0).clicked() {
                            action = 1;
                        }
                        if secondary_button(ui, "Batal", true).clicked() {
                            action = 2;
                        }
                    });
                });

            if response.backdrop_response.clicked()
                || ctx.input(|i| i.key_pressed(egui::Key::Escape))
            {
                action = 2;
            } else if action == 0 && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                action = 1;
            }

            if action == 1 {
                if needs_sudo {
                    replace = Some(Modal::Password {
                        password: String::new(),
                        error: None,
                        next: RootTask::Clean,
                    });
                } else {
                    start_clean = true;
                }
            } else if action == 2 {
                replace = Some(Modal::None);
            }
        }
        Modal::TuneConfirm { needs_sudo } => {
            let needs_sudo = *needs_sudo;
            let mut action = 0u8;
            let response = egui::Modal::new(egui::Id::unique("ryusupa-tune-confirm"))
                .backdrop_color(Color32::from_black_alpha(140))
                .frame(modal_frame())
                .show(ctx, |ui| {
                    ui.set_width(430.0);
                    ui.label(
                        RichText::new("Terapkan tuning?")
                            .font(bold(20.0))
                            .color(TEXT),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new("Perubahan berikut bakal diterapkan ke sistem:")
                            .font(reg(13.0))
                            .color(MUTED),
                    );
                    ui.add_space(10.0);

                    for action in &tune_plan {
                        ui.label(
                            RichText::new(action.name())
                                .font(bold(13.0))
                                .color(TEXT),
                        );
                        ui.label(
                            RichText::new(action.detail())
                                .font(reg(11.5))
                                .color(MUTED),
                        );
                        ui.add_space(6.0);
                    }

                    if needs_sudo {
                        ui.add_space(10.0);
                        warning_box(
                            ui,
                            "Aksi sistem butuh password sudo — cukup diminta sekali untuk semua perubahan.",
                        );
                    }

                    ui.add_space(14.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary_button(ui, "Terapkan", !tune_plan.is_empty(), 130.0).clicked() {
                            action = 1;
                        }
                        if secondary_button(ui, "Batal", true).clicked() {
                            action = 2;
                        }
                    });
                });

            if response.backdrop_response.clicked()
                || ctx.input(|i| i.key_pressed(egui::Key::Escape))
            {
                action = 2;
            } else if action == 0 && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                action = 1;
            }

            if action == 1 {
                if needs_sudo {
                    replace = Some(Modal::Password {
                        password: String::new(),
                        error: None,
                        next: RootTask::Tune,
                    });
                } else {
                    start_tune = true;
                }
            } else if action == 2 {
                replace = Some(Modal::None);
            }
        }
        Modal::Password {
            password,
            error,
            next,
        } => {
            let next = *next;
            let mut submit = false;
            let mut cancel = false;

            let response = egui::Modal::new(egui::Id::unique("ryusupa-password"))
                .backdrop_color(Color32::from_black_alpha(140))
                .frame(modal_frame())
                .show(ctx, |ui| {
                    ui.set_width(390.0);
                    ui.label(
                        RichText::new("Butuh akses root")
                            .font(bold(20.0))
                            .color(TEXT),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(match next {
                            RootTask::Tune => {
                                "Masukkan password sudo sekali untuk menjalankan semua perubahan tuning."
                            }
                            RootTask::Clean => {
                                "Masukkan password sudo untuk menjalankan aksi sistem."
                            }
                        })
                        .font(reg(12.5))
                        .color(MUTED),
                    );
                    ui.add_space(12.0);

                    let edit_response = Frame::new()
                        .fill(INPUT_BG)
                        .stroke(Stroke::new(1.0, BORDER_HOVER))
                        .corner_radius(10.0)
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::singleline(password)
                                    .password(true)
                                    .hint_text(RichText::new("Password sudo").color(FAINT))
                                    .desired_width(f32::INFINITY)
                                    .frame(Frame::new())
                                    .font(reg(13.5)),
                            )
                        })
                        .inner;
                    edit_response.request_focus();

                    if let Some(err) = error.as_deref() {
                        ui.add_space(8.0);
                        ui.label(RichText::new(err).font(reg(12.0)).color(RED));
                    }

                    ui.add_space(14.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary_button(ui, "Lanjut", !password.is_empty(), 120.0).clicked() {
                            submit = true;
                        }
                        if secondary_button(ui, "Batal", true).clicked() {
                            cancel = true;
                        }
                    });
                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) && !password.is_empty() {
                        submit = true;
                    }
                });

            if response.backdrop_response.clicked()
                || ctx.input(|i| i.key_pressed(egui::Key::Escape))
            {
                cancel = true;
            }

            if cancel {
                password.clear();
                replace = Some(Modal::None);
            } else if submit && !password.is_empty() {
                match targets::authenticate(password) {
                    Ok(()) => {
                        let pw = std::mem::take(password);
                        start_auth = Some(pw);
                        match next {
                            RootTask::Clean => start_clean = true,
                            RootTask::Tune => start_tune = true,
                        }
                    }
                    Err(err) => {
                        password.clear();
                        *error = Some(err);
                    }
                }
            }
        }
        Modal::Cleaning { progress, tuning } => {
            let tuning = *tuning;
            egui::Modal::new(egui::Id::unique("ryusupa-cleaning"))
                .backdrop_color(Color32::from_black_alpha(140))
                .frame(modal_frame())
                .show(ctx, |ui| {
                    ui.set_width(410.0);
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().size(24.0).color(ACCENT));
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(if tuning {
                                    "Menerapkan tuning..."
                                } else {
                                    "Membersihkan..."
                                })
                                .font(bold(16.0))
                                .color(TEXT),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(progress.as_str()).font(reg(12.0)).color(MUTED),
                                )
                                .wrap(),
                            );
                        });
                    });
                    if tuning {
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(
                                "Jangan tutup jendela. Kalau paket belum terpasang (scx-scheds / zram-generator), Ryusupa mengunduh dulu — bisa agak lama kalau internet lambat.",
                            )
                            .font(reg(11.0))
                            .color(FAINT),
                        );
                    }
                });
        }
        Modal::Results { outcomes, kind } => {
            let kind = *kind;
            let total_freed: u64 = outcomes
                .iter()
                .filter(|o| o.error.is_none())
                .map(|o| o.freed)
                .sum();
            let has_error = outcomes.iter().any(|o| o.error.is_some());
            let mut close = false;
            let title = match (kind, has_error) {
                (_, true) => "Selesai dengan catatan",
                (ResultKind::Clean, false) => "Pembersihan selesai",
                (ResultKind::Tune, false) => "Optimasi diterapkan",
            };

            let response = egui::Modal::new(egui::Id::unique("ryusupa-results"))
                .backdrop_color(Color32::from_black_alpha(140))
                .frame(modal_frame())
                .show(ctx, |ui| {
                    ui.set_width(430.0);
                    ui.label(RichText::new(title).font(bold(20.0)).color(TEXT));
                    if kind == ResultKind::Clean {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!("~{} dibebaskan", human_size(total_freed)))
                                .font(bold(27.0))
                                .color(ACCENT),
                        );
                    } else {
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new("Status sistem sudah di-refresh.")
                                .font(reg(12.0))
                                .color(MUTED),
                        );
                    }
                    ui.add_space(12.0);

                    for outcome in outcomes.iter() {
                        match &outcome.error {
                            None => {
                                ui.horizontal(|ui| {
                                    dot(ui, GREEN);
                                    ui.label(
                                        RichText::new(outcome.name).font(reg(13.0)).color(TEXT),
                                    );
                                    ui.with_layout(
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            match kind {
                                                ResultKind::Clean => {
                                                    ui.label(
                                                        RichText::new(human_size(outcome.freed))
                                                            .font(reg(12.5))
                                                            .color(if outcome.freed > 0 {
                                                                GREEN
                                                            } else {
                                                                MUTED
                                                            }),
                                                    );
                                                }
                                                ResultKind::Tune => {
                                                    ui.label(
                                                        RichText::new("ok")
                                                            .font(reg(12.5))
                                                            .color(GREEN),
                                                    );
                                                }
                                            }
                                        },
                                    );
                                });
                                if let Some(detail) = outcome.detail.as_deref() {
                                    ui.label(
                                        RichText::new(detail).font(reg(11.5)).color(MUTED),
                                    );
                                    ui.add_space(3.0);
                                }
                            }
                            Some(err) => {
                                ui.horizontal(|ui| {
                                    dot(ui, RED);
                                    ui.label(
                                        RichText::new(outcome.name).font(reg(13.0)).color(TEXT),
                                    );
                                    ui.with_layout(
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new("gagal").font(reg(12.5)).color(RED),
                                            );
                                        },
                                    );
                                });
                                ui.label(
                                    RichText::new(err.as_str()).font(reg(11.5)).color(RED),
                                );
                                ui.add_space(4.0);
                            }
                        }
                    }

                    ui.add_space(12.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary_button(ui, "Selesai", true, 120.0).clicked() {
                            close = true;
                        }
                    });
                });

            if response.backdrop_response.clicked()
                || ctx.input(|i| i.key_pressed(egui::Key::Escape))
                || ctx.input(|i| i.key_pressed(egui::Key::Enter))
            {
                close = true;
            }
            if close {
                replace = Some(Modal::None);
            }
        }
    }

    if let Some(modal) = replace {
        app.modal = modal;
    }
    let mut start_auth = start_auth;
    if start_clean {
        app.start_clean(ctx, start_auth.take());
    } else if start_tune {
        app.start_tune(ctx, start_auth.take());
    }
}

fn dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.5, color);
}

fn fit_value_size(
    painter: &egui::Painter,
    text: &str,
    start: f32,
    min: f32,
    max_width: f32,
) -> f32 {
    let mut size = start;
    while size > min {
        let galley = painter.layout_no_wrap(text.to_string(), bold(size), TEXT);
        if galley.size().x <= max_width {
            break;
        }
        size -= 1.0;
    }
    size
}

fn fit_text_with<F: Fn(&str) -> f32>(text: &str, max_width: f32, measure: F) -> String {
    if max_width <= 0.0 || text.is_empty() {
        return String::new();
    }
    if measure(text) <= max_width {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= 1 {
        return "…".to_string();
    }
    // Binary search the largest prefix that still fits with the ellipsis.
    let mut lo = 0usize;
    let mut hi = chars.len() - 1;
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let candidate: String = chars[..mid].iter().collect::<String>() + "…";
        if measure(&candidate) <= max_width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if lo == 0 {
        "…".to_string()
    } else {
        chars[..lo].iter().collect::<String>() + "…"
    }
}

fn fit_text(painter: &egui::Painter, text: &str, font: FontId, max_width: f32) -> String {
    fit_text_with(text, max_width, |candidate| {
        painter
            .layout_no_wrap(candidate.to_string(), font.clone(), TEXT)
            .size()
            .x
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_text_binary_search_keeps_prefix_and_ellipsis() {
        let measure = |s: &str| s.chars().count() as f32;
        assert_eq!(fit_text_with("abcdef", 10.0, measure), "abcdef");
        assert_eq!(fit_text_with("abcdef", 4.0, measure), "abc…");
        assert_eq!(fit_text_with("abcdef", 1.0, measure), "…");
        assert_eq!(fit_text_with("abc", 2.0, measure), "a…");
        assert_eq!(fit_text_with("", 5.0, measure), "");
        assert_eq!(fit_text_with("abc", 0.0, measure), "");
        assert_eq!(fit_text_with("日本語テスト", 4.0, measure), "日本語…");
    }
}

