mod backend;
mod exec;
mod parsers;

use gtk4 as gtk;
use gtk::prelude::*;
use gtk::{glib, pango};
use parsers::{Category, Pkg, Source, Update, CATEGORIES};
use std::cell::{Ref, RefCell, RefMut};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

const PAGE_COUNT: usize = 7;
const PACMAN_LOCK_PATH: &str = "/var/lib/pacman/db.lck";
const SUDO_PROMPT: &str = "RyuMart membutuhkan kata sandi sudo:";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Catalog,
    Aur,
    Installed,
    Instalasi,
    Updates,
    Log,
    About,
}

impl Page {
    fn index(self) -> usize {
        match self {
            Page::Catalog => 0,
            Page::Aur => 1,
            Page::Installed => 2,
            Page::Instalasi => 3,
            Page::Updates => 4,
            Page::Log => 5,
            Page::About => 6,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActionKind {
    Install,
    Remove,
    UpdateOne,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TaskKind {
    RefreshCatalog,
    RefreshInstalledRepo,
    RefreshInstalledAur,
    RefreshUpdatesRepo,
    RefreshUpdatesAur,
    AurSearch,
    Install,
    Remove,
    UpdateOne,
    UpdateAllRepo,
    UpdateAllAur,
    CleanLock,
}

struct TaskCtx {
    kind: TaskKind,
    seq: u32,
    name: Option<String>,
}

enum ConfirmAction {
    UpdateAll,
    Remove { source: Source, name: String },
}

enum PendingOp {
    Install { source: Source, name: String },
    Remove { source: Source, name: String },
    UpdateOne { source: Source, name: String },
    UpdateAll,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LockState {
    None,
    Stale,
    Active,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Importance {
    None,
    SessionRestart,
    Reboot,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProgressPhase {
    Idle,
    Prepare,
    Downloading,
    Installing,
    Done,
    Failed,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProgressOp {
    Update,
    Install,
    Remove,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProgressStatus {
    Pending,
    Downloading,
    Installing,
    Done,
    Failed,
}

struct ProgressItem {
    name: String,
    important: Importance,
    status: ProgressStatus,
    percent: u8,
    bar: Option<gtk::ProgressBar>,
    state_label: Option<gtk::Label>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TxnKind {
    Install,
    Remove,
    UpdateOne,
    UpdateAll,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TxnStatus {
    Running,
    Done,
    Failed,
}

struct Txn {
    kind: TxnKind,
    name: String,
    status: TxnStatus,
    detail: Option<String>,
}

struct Data {
    page: Page,
    category: Category,
    query: String,
    aur_timer: Option<glib::SourceId>,
    aur_seq: u32,
    aur_loading: bool,
    aur_error: Option<String>,

    repo_pkgs: Vec<Pkg>,
    aur_pkgs: Vec<Pkg>,
    installed_repo: Vec<Pkg>,
    installed_aur: Vec<Pkg>,
    updates_repo: Vec<Update>,
    updates_aur: Vec<Update>,
    installed_map: HashMap<String, Source>,

    pending_refresh: u32,
    busy: bool,
    pending_update_aur: bool,
    logs: Vec<String>,
    confirm_win: Option<gtk::Window>,
    pending_confirm: Option<ConfirmAction>,
    pending_after_lock: Option<PendingOp>,

    progress_items: Vec<ProgressItem>,
    progress_phase: ProgressPhase,
    progress_op: ProgressOp,
    progress_total: usize,
    progress_percent: u8,
    progress_line: Vec<u8>,
    progress_in_pkg_list: bool,
    txns: Vec<Txn>,
    active_txn: Option<usize>,

    tasks: HashMap<u64, TaskCtx>,

    restart_required: bool,
    restart_reboot: bool,
    restart_reasons: Vec<String>,
}

impl Data {
    fn new() -> Self {
        Self {
            page: Page::Catalog,
            category: Category::All,
            query: String::new(),
            aur_timer: None,
            aur_seq: 0,
            aur_loading: false,
            aur_error: None,
            repo_pkgs: Vec::new(),
            aur_pkgs: Vec::new(),
            installed_repo: Vec::new(),
            installed_aur: Vec::new(),
            updates_repo: Vec::new(),
            updates_aur: Vec::new(),
            installed_map: HashMap::new(),
            pending_refresh: 0,
            busy: false,
            pending_update_aur: false,
            logs: Vec::new(),
            confirm_win: None,
            pending_confirm: None,
            pending_after_lock: None,
            progress_items: Vec::new(),
            progress_phase: ProgressPhase::Idle,
            progress_op: ProgressOp::Update,
            progress_total: 0,
            progress_percent: 0,
            progress_line: Vec::new(),
            progress_in_pkg_list: false,
            txns: Vec::new(),
            active_txn: None,
            tasks: HashMap::new(),
            restart_required: false,
            restart_reboot: false,
            restart_reasons: Vec::new(),
        }
    }

    fn query(&self) -> &str {
        &self.query
    }

    fn is_refreshing(&self) -> bool {
        self.pending_refresh > 0
    }

    fn is_locked(&self) -> bool {
        self.busy || self.is_refreshing()
    }
}

struct App {
    window: gtk::ApplicationWindow,
    nav_buttons: Vec<gtk::Button>,
    search_entry: gtk::SearchEntry,
    refresh_btn: gtk::Button,
    update_all_btn: gtk::Button,
    counts_label: gtk::Label,
    notice_bar: gtk::Box,
    notice_label: gtk::Label,
    progress_card: gtk::Box,
    progress_title: gtk::Label,
    progress_pct: gtk::Label,
    progress_bar: gtk::ProgressBar,
    progress_status: gtk::Label,
    progress_list: gtk::Box,
    page_title: gtk::Label,
    page_subtitle: gtk::Label,
    chips_flow: gtk::FlowBox,
    chip_buttons: Vec<gtk::Button>,
    list_scroll: gtk::ScrolledWindow,
    status_label: gtk::Label,
    data: RefCell<Data>,
}

impl App {
    fn data(&self) -> Ref<'_, Data> {
        self.data.borrow()
    }

    fn data_mut(&self) -> RefMut<'_, Data> {
        self.data.borrow_mut()
    }
}

thread_local! {
    static APP: RefCell<Option<Rc<App>>> = RefCell::new(None);
}

static NEXT_TASK: AtomicU64 = AtomicU64::new(1);

fn with_app<F: FnOnce(&Rc<App>)>(f: F) {
    let app = APP.with(|cell| cell.borrow().as_ref().cloned());
    if let Some(app) = app {
        f(&app);
    }
}

fn on_chunk_msg(task_id: u64, chunk: String) {
    with_app(|app| app.on_task_chunk(task_id, chunk));
}

fn on_done_msg(task_id: u64, code: i32, out: String) {
    with_app(|app| app.on_task_done(task_id, code, out));
}

const CSS: &str = r#"
* { font-family: "JetBrainsMono Nerd Font", "Noto Sans", sans-serif; font-size: 13px; }
window, .root { background-color: #202030; color: #A6ADC8; }
.sidebar { background-color: #1B1D2E; border-right: 1px solid #46485A; padding: 14px 10px; }
.brand { font-size: 19px; font-weight: 700; color: #E8C07D; padding: 4px 8px 12px 8px; }
.brand-sub { font-size: 11px; color: #A6ADC8; padding: 0 8px 12px 8px; }
.nav-btn { background-image: none; background-color: transparent; color: #A6ADC8; border: 1px solid transparent; border-radius: 5px; padding: 9px 12px; min-height: 0; box-shadow: none; font-weight: 500; }
.nav-btn:hover { background-image: none; background-color: #2A2A3E; color: #CDD6F4; }
.nav-btn.active { background-image: none; background-color: #2A2A3E; color: #E8C07D; border-color: #46485A; }
.sidebar-sep { background-color: #46485A; min-height: 1px; margin: 6px 0; }
.counts { color: #A6ADC8; font-size: 11px; padding: 8px 6px; }
.side-foot { color: #A6ADC8; font-size: 11px; padding: 2px 6px; }
.content-area { background-color: #202030; }
.topbar { background-color: #202030; border-bottom: 1px solid #46485A; padding: 10px 14px; }
.topbar entry, .topbar searchentry { background-image: none; background-color: #1B1D2E; color: #CDD6F4; border: 1px solid #46485A; border-radius: 5px; padding: 7px 10px; min-height: 0; }
.topbar entry:focus, .topbar entry:focus-within, .topbar searchentry:focus, .topbar searchentry:focus-within { border-color: #E8C07D; outline: none; box-shadow: none; }
.topbar entry placeholder, .topbar entry image { color: #A6ADC8; }
button { border-radius: 4px; padding: 6px 11px; min-height: 0; box-shadow: none; background-image: none; border: 1px solid #46485A; background-color: #2A2A3E; color: #CDD6F4; font-weight: 500; }
button:hover { background-image: none; background-color: #34354D; }
button:disabled { background-image: none; background-color: #202030; color: #A6ADC8; border-color: #46485A; }
.topbar button.suggested-action, button.suggested { background-image: none; background-color: #E8C07D; color: #202030; border-color: #E8C07D; font-weight: 700; }
.topbar button.suggested-action:hover, button.suggested:hover { background-image: none; background-color: #F0CE91; border-color: #F0CE91; }
.topbar button.suggested-action:disabled { background-image: none; background-color: #2A2A3E; color: #A6ADC8; border-color: #46485A; }
button.danger { background-image: none; background-color: #3A2530; color: #FAB387; border-color: #6E443A; }
button.danger:hover { background-image: none; background-color: #46303A; }
.notice { background-color: #2A2A3E; border: 1px solid #E8C07D; border-radius: 5px; margin: 10px 14px 0 14px; padding: 9px 12px; color: #F0D9A0; }
.page-head { padding: 14px 14px 6px 14px; }
.page-title { font-size: 18px; font-weight: 700; color: #CDD6F4; }
.page-sub { font-size: 12px; color: #A6ADC8; }
.chips-flow { background: transparent; padding: 8px 14px 4px 14px; }
flowboxchild { padding: 0; margin: 0; background: transparent; border: none; outline: none; min-width: 0; min-height: 0; }
button.chip { background-image: none; background-color: #2A2A3E; color: #A6ADC8; border: 1px solid #46485A; border-radius: 5px; padding: 5px 10px; font-size: 12px; font-weight: 500; }
button.chip:hover { background-image: none; color: #CDD6F4; background-color: #34354D; }
button.chip.active { background-color: #E8C07D; background-image: none; color: #202030; border-color: #E8C07D; font-weight: 700; }
.rows-scroll { background: transparent; border: none; }
.rows-box { padding: 4px 14px 12px 14px; }
.pkg-row { background-color: #2A2A3E; border: 1px solid #46485A; border-radius: 5px; padding: 9px 11px; }
.pkg-row:hover { border-color: #5A5E75; background-color: #2E2F45; }
.badge { border-radius: 3px; padding: 2px 7px; font-size: 10px; font-weight: 700; background-color: #1B1D2E; color: #A6ADC8; border: 1px solid #46485A; }
.badge.repo { color: #A0CAFD; border-color: #465A78; }
.badge.aur { color: #E8C07D; border-color: #6E5A32; }
.badge.installed { color: #A6C8A0; border-color: #3C5A3A; }
.badge.important { color: #FAB387; border-color: #6E443A; }
.pkg-name { font-size: 14px; font-weight: 700; color: #CDD6F4; }
.pkg-ver { font-size: 11px; color: #A6ADC8; }
.pkg-desc { font-size: 12px; color: #A6ADC8; }
.empty-box { padding: 42px 20px; color: #A6ADC8; }
.empty-title { font-size: 15px; font-weight: 700; color: #CDD6F4; }
.status { background-color: #1B1D2E; border-top: 1px solid #46485A; padding: 6px 14px; color: #A6ADC8; font-size: 11px; }
.log-line { background-color: #2A2A3E; border: 1px solid #46485A; border-radius: 4px; padding: 7px 10px; font-size: 12px; color: #A6ADC8; }
.about-card { background-color: #2A2A3E; border: 1px solid #46485A; border-radius: 6px; padding: 18px; }
.about-title { font-size: 20px; font-weight: 700; color: #E8C07D; }
.dialog-win { background-color: #202030; color: #A6ADC8; }
.dialog-title { font-size: 16px; font-weight: 700; color: #CDD6F4; }
.dialog-msg { color: #A6ADC8; }
.update-warn { background-color: #2A2A3E; border: 1px solid #E8C07D; border-radius: 5px; padding: 9px 12px; color: #F0D9A0; font-size: 12px; }
.progress-card { background-color: #2A2A3E; border: 1px solid #46485A; border-radius: 6px; margin: 10px 14px 0 14px; padding: 10px 12px; }
.progress-title { font-size: 14px; font-weight: 700; color: #CDD6F4; }
.progress-pct { font-size: 13px; font-weight: 700; color: #E8C07D; }
.progress-status { font-size: 12px; color: #A6ADC8; }
.progress-row { padding: 1px 0; min-height: 20px; }
.progress-name { font-size: 12px; color: #CDD6F4; }
.progress-state { font-size: 11px; color: #A6ADC8; }
.progress-scroll { background: transparent; border: none; }
progressbar { min-height: 8px; }
progressbar trough { background-image: none; background-color: #1B1D2E; border: 1px solid #46485A; border-radius: 4px; min-height: 8px; }
progressbar progress { background-image: none; background-color: #E8C07D; border-radius: 4px; min-height: 8px; }
progressbar.important progress { background-color: #FAB387; }
.progress-item { min-height: 8px; }
.progress-item.important progress { background-color: #FAB387; }
"#;

fn set_margins(w: &impl IsA<gtk::Widget>, top: i32, bottom: i32, start: i32, end: i32) {
    w.set_margin_top(top);
    w.set_margin_bottom(bottom);
    w.set_margin_start(start);
    w.set_margin_end(end);
}

fn make_label(text: &str, class_name: Option<&str>) -> gtk::Label {
    let w = gtk::Label::new(Some(text));
    if let Some(cl) = class_name {
        w.add_css_class(cl);
    }
    w
}

fn make_button(text: &str, class_name: Option<&str>) -> gtk::Button {
    let w = gtk::Button::with_label(text);
    if let Some(cl) = class_name {
        w.add_css_class(cl);
    }
    w
}

fn make_box(orientation: gtk::Orientation, spacing: i32, class_name: Option<&str>) -> gtk::Box {
    let w = gtk::Box::new(orientation, spacing);
    if let Some(cl) = class_name {
        w.add_css_class(cl);
    }
    w
}

fn make_badge(text: &str, class_name: Option<&str>) -> gtk::Label {
    let w = make_label(text, Some("badge"));
    if let Some(cl) = class_name {
        w.add_css_class(cl);
    }
    w.set_valign(gtk::Align::Center);
    w
}

fn make_empty(box_: &gtk::Box, title_text: &str, subtitle: &str) {
    let wrap = make_box(gtk::Orientation::Vertical, 6, Some("empty-box"));
    wrap.set_halign(gtk::Align::Center);
    wrap.set_valign(gtk::Align::Center);
    wrap.set_vexpand(true);
    let tl = make_label(title_text, Some("empty-title"));
    let sl = make_label(subtitle, Some("pkg-desc"));
    sl.set_wrap(true);
    sl.set_justify(gtk::Justification::Center);
    wrap.append(&tl);
    wrap.append(&sl);
    box_.append(&wrap);
}

fn add_warn_card(box_: &gtk::Box, text: &str) {
    let l = make_label(text, Some("update-warn"));
    l.set_xalign(0.0);
    l.set_wrap(true);
    l.set_max_width_chars(86);
    box_.append(&l);
}

fn is_kernel_pkg(name: &str) -> bool {
    if name == "linux" {
        return true;
    }
    if !name.starts_with("linux-") {
        return false;
    }
    const SKIP: &[&str] = &[
        "linux-headers",
        "linux-tools",
        "linux-docs",
        "linux-man",
        "linux-api-headers",
    ];
    !SKIP.iter().any(|s| name.starts_with(s))
}

fn package_importance(name: &str) -> Importance {
    if is_kernel_pkg(name) {
        return Importance::Reboot;
    }
    const REBOOT_EXACT: &[&str] = &[
        "amd-ucode",
        "intel-ucode",
        "glibc",
        "polkit",
        "shadow",
        "util-linux",
        "pam",
    ];
    if REBOOT_EXACT.contains(&name) {
        return Importance::Reboot;
    }
    const REBOOT_PREFIX: &[&str] = &["systemd", "dbus"];
    if REBOOT_PREFIX.iter().any(|pre| name.starts_with(pre)) {
        return Importance::Reboot;
    }
    if name.starts_with("nvidia") || name == "mesa" {
        return Importance::SessionRestart;
    }
    const SESSION_PREFIX: &[&str] = &["mesa-", "vulkan-", "xf86-video-"];
    if SESSION_PREFIX.iter().any(|pre| name.starts_with(pre)) {
        return Importance::SessionRestart;
    }
    Importance::None
}

fn output_tail(out: &str) -> &str {
    let mut last = "";
    let mut best = "";
    let mut best_pri: u8 = 0;
    for raw in out.split('\n') {
        let line = raw.trim_matches(|c| c == ' ' || c == '\t' || c == '\r');
        if line.is_empty() {
            continue;
        }
        last = line;
        let noise = parsers::contains_ignore_case(line, "bsdtar:")
            || parsers::contains_ignore_case(line, "error exit delayed");
        let pri: u8 = if noise {
            0
        } else if parsers::contains_ignore_case(line, "==> error") {
            3
        } else if parsers::contains_ignore_case(line, "error:") {
            2
        } else if parsers::contains_ignore_case(line, "error")
            || parsers::contains_ignore_case(line, "failed")
            || parsers::contains_ignore_case(line, "failure")
            || parsers::contains_ignore_case(line, "gagal")
        {
            1
        } else {
            0
        };
        if pri >= best_pri && pri > 0 {
            best = line;
            best_pri = pri;
        }
    }
    let chosen = if !best.is_empty() { best } else { last };
    if chosen.len() > 220 {
        let mut end = 220;
        while end > 0 && !chosen.is_char_boundary(end) {
            end -= 1;
        }
        &chosen[..end]
    } else {
        chosen
    }
}

fn check_pacman_lock() -> LockState {
    if backend::is_void() {
        return LockState::None;
    }
    if std::fs::metadata(PACMAN_LOCK_PATH).is_err() {
        return LockState::None;
    }
    let Ok(dir) = std::fs::read_dir("/proc") else {
        return LockState::Stale;
    };
    const NAMES: &[&str] = &["pacman", "paru", "yay", "pikaur", "makepkg"];
    for entry in dir.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if !name.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let path = format!("/proc/{}/comm", name);
        let Ok(comm) = std::fs::read_to_string(path) else {
            continue;
        };
        if NAMES.contains(&comm.trim()) {
            return LockState::Active;
        }
    }
    LockState::Stale
}

fn spawn_detached(argv: &[String]) {
    if argv.is_empty() {
        return;
    }
    let Ok(mut child) = std::process::Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    else {
        return;
    };
    let _ = std::thread::Builder::new()
        .name("ryumart-notify".into())
        .spawn(move || {
            let _ = child.wait();
        });
}

fn notify_restart_required(message: &str) {
    spawn_detached(&[
        "notify-send".into(),
        "-a".into(),
        "RyuMart".into(),
        "-i".into(),
        "ryumart".into(),
        "-u".into(),
        "critical".into(),
        "Restart disarankan".into(),
        message.into(),
    ]);
}

fn notify_update_available(total: usize, summary: &str) {
    let body = format!(
        "{total} update siap dipasang ({summary}). Buka RyuMart untuk memperbarui."
    );
    spawn_detached(&[
        "notify-send".into(),
        "-a".into(),
        "RyuMart".into(),
        "-i".into(),
        "ryumart".into(),
        "-u".into(),
        "normal".into(),
        "Update tersedia".into(),
        body,
    ]);
}

fn rebuild_installed_map(d: &mut Data) {
    d.installed_map.clear();
    for pkg in &d.installed_repo {
        d.installed_map.insert(pkg.name.clone(), Source::Repo);
    }
    for pkg in &d.installed_aur {
        d.installed_map.insert(pkg.name.clone(), Source::Aur);
    }
}

fn update_matches(u: &Update, query: &str) -> bool {
    query
        .split_whitespace()
        .all(|token| parsers::contains_ignore_case(&u.name, token))
}

fn txn_kind_text(kind: TxnKind) -> &'static str {
    match kind {
        TxnKind::Install => "Install",
        TxnKind::Remove => "Hapus",
        TxnKind::UpdateOne => "Update",
        TxnKind::UpdateAll => "Update Semua",
    }
}

fn txn_status_text(status: TxnStatus) -> &'static str {
    match status {
        TxnStatus::Running => "BERJALAN",
        TxnStatus::Done => "SELESAI",
        TxnStatus::Failed => "GAGAL",
    }
}

fn txn_status_class(status: TxnStatus) -> &'static str {
    match status {
        TxnStatus::Running => "repo",
        TxnStatus::Done => "installed",
        TxnStatus::Failed => "important",
    }
}

fn progress_phase_text(phase: ProgressPhase, op: ProgressOp) -> &'static str {
    match phase {
        ProgressPhase::Idle | ProgressPhase::Prepare => "Menyiapkan transaksi...",
        ProgressPhase::Downloading => {
            if op == ProgressOp::Remove {
                "Memproses paket..."
            } else {
                "Mengunduh paket..."
            }
        }
        ProgressPhase::Installing => {
            if op == ProgressOp::Remove {
                "Menghapus paket..."
            } else {
                "Memasang paket..."
            }
        }
        ProgressPhase::Done => "Selesai.",
        ProgressPhase::Failed => "Gagal.",
    }
}

impl App {
    fn log_add(self: &Rc<Self>, level: &str, text: &str) {
        let line = format!("[{level}] {text}");
        let mut d = self.data_mut();
        if d.logs.len() >= 250 {
            d.logs.remove(0);
        }
        d.logs.push(line);
    }

    fn set_notice(self: &Rc<Self>, text: &str) {
        if text.is_empty() {
            self.notice_bar.set_visible(false);
            self.notice_label.set_text("");
            return;
        }
        self.notice_label.set_text(text);
        self.notice_bar.set_visible(true);
    }

    fn set_status(self: &Rc<Self>, text: &str) {
        self.status_label.set_text(text);
    }

    fn clear_restart_state(self: &Rc<Self>) {
        let mut d = self.data_mut();
        d.restart_reasons.clear();
        d.restart_required = false;
        d.restart_reboot = false;
    }

    fn note_important(self: &Rc<Self>, name: &str) {
        let imp = package_importance(name);
        if imp == Importance::None {
            return;
        }
        let mut d = self.data_mut();
        if d.restart_reasons.iter().any(|r| r == name) {
            return;
        }
        d.restart_reasons.push(name.to_string());
        d.restart_required = true;
        if imp == Importance::Reboot {
            d.restart_reboot = true;
        }
    }

    fn restart_warning_message(self: &Rc<Self>) -> Option<String> {
        let d = self.data();
        if !d.restart_required || d.restart_reasons.is_empty() {
            return None;
        }
        let names = d.restart_reasons.join(", ");
        let what = if d.restart_reboot {
            "Restart sistem disarankan"
        } else {
            "Restart sesi grafis disarankan (logout/login)"
        };
        Some(format!(
            "{what} karena paket penting baru saja diperbarui: {names}. Simpan pekerjaan lalu restart."
        ))
    }

    fn collect_important_updates(&self) -> Option<String> {
        let d = self.data();
        let mut names: Vec<&str> = Vec::new();
        for u in &d.updates_repo {
            if package_importance(&u.name) != Importance::None {
                names.push(u.name.as_str());
            }
        }
        for u in &d.updates_aur {
            if package_importance(&u.name) != Importance::None {
                names.push(u.name.as_str());
            }
        }
        if names.is_empty() {
            None
        } else {
            Some(names.join(", "))
        }
    }

    fn txn_start(self: &Rc<Self>, kind: TxnKind, name: &str) {
        let mut d = self.data_mut();
        if d.txns.len() >= 60 {
            d.txns.remove(0);
            if let Some(idx) = d.active_txn {
                d.active_txn = if idx == 0 { None } else { Some(idx - 1) };
            }
        }
        let idx = d.txns.len();
        d.txns.push(Txn {
            kind,
            name: name.to_string(),
            status: TxnStatus::Running,
            detail: None,
        });
        d.active_txn = Some(idx);
    }

    fn txn_finish(self: &Rc<Self>, status: TxnStatus, detail: &str) {
        let mut d = self.data_mut();
        let Some(idx) = d.active_txn.take() else {
            return;
        };
        let Some(t) = d.txns.get_mut(idx) else {
            return;
        };
        t.status = status;
        t.detail = if detail.is_empty() {
            None
        } else {
            Some(detail.to_string())
        };
    }

    fn update_counts(self: &Rc<Self>) {
        let (inst, repo_up, aur_up, up, locked, refreshing) = {
            let d = self.data();
            let inst = d.installed_repo.len() + d.installed_aur.len();
            let repo_up = d.updates_repo.len();
            let aur_up = d.updates_aur.len();
            (
                inst,
                repo_up,
                aur_up,
                repo_up + aur_up,
                d.is_locked(),
                d.is_refreshing(),
            )
        };
        self.counts_label
            .set_text(&format!("Terpasang: {inst}   ·   Update: {up}"));
        if up > 0 {
            self.update_all_btn.set_label(&format!("Update Semua ({up})"));
            self.update_all_btn.set_tooltip_text(Some(&format!(
                "Update tersedia: {repo_up} repo resmi, {aur_up} AUR"
            )));
            self.update_all_btn.set_sensitive(!locked);
        } else {
            self.update_all_btn.set_label("Update Semua");
            self.update_all_btn
                .set_tooltip_text(Some("Tidak ada update tersedia"));
            self.update_all_btn.set_sensitive(false);
        }
        self.refresh_btn.set_sensitive(!refreshing);
    }

    fn run_task(
        self: &Rc<Self>,
        kind: TaskKind,
        args: &[&str],
        timeout: i32,
        name: Option<&str>,
        _source: Source,
        stream: bool,
    ) {
        let id = NEXT_TASK.fetch_add(1, Ordering::Relaxed);
        let seq = self.data().aur_seq;
        let ctx = TaskCtx {
            kind,
            seq,
            name: name.map(|n| n.to_string()),
        };
        {
            let mut d = self.data_mut();
            d.tasks.insert(id, ctx);
        }
        let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        exec::spawn(id, argv, timeout, stream, on_chunk_msg, on_done_msg);
    }

    fn on_task_chunk(self: &Rc<Self>, task_id: u64, chunk: String) {
        let relevant = {
            let d = self.data();
            matches!(
                d.tasks.get(&task_id).map(|c| c.kind),
                Some(
                    TaskKind::UpdateAllRepo
                        | TaskKind::UpdateAllAur
                        | TaskKind::Install
                        | TaskKind::Remove
                        | TaskKind::UpdateOne
                )
            )
        };
        if !relevant || chunk.is_empty() {
            return;
        }
        self.progress_feed(chunk.as_bytes());
    }

    fn on_task_done(self: &Rc<Self>, task_id: u64, code: i32, out: String) {
        let Some(ctx) = self.data_mut().tasks.remove(&task_id) else {
            return;
        };
        self.handle_task(&ctx, code, &out);
    }

    fn handle_task(self: &Rc<Self>, ctx: &TaskCtx, code: i32, out: &str) {
        match ctx.kind {
            TaskKind::RefreshCatalog => {
                let mut parsed = parsers::parse_search(out, Source::Repo);
                parsed.retain(|pkg| parsers::is_official_repo(&pkg.repo));
                self.data_mut().repo_pkgs = parsed;
                self.refresh_task_done();
            }
            TaskKind::RefreshInstalledRepo => {
                let mut parsed = parsers::parse_installed(out, Source::Repo);
                parsers::sort_pkgs(&mut parsed);
                {
                    let mut d = self.data_mut();
                    d.installed_repo = parsed;
                    rebuild_installed_map(&mut d);
                }
                self.refresh_task_done();
            }
            TaskKind::RefreshInstalledAur => {
                let mut parsed = parsers::parse_installed(out, Source::Aur);
                parsers::sort_pkgs(&mut parsed);
                {
                    let mut d = self.data_mut();
                    d.installed_aur = parsed;
                    rebuild_installed_map(&mut d);
                }
                self.refresh_task_done();
            }
            TaskKind::RefreshUpdatesRepo => {
                let mut parsed = parsers::parse_updates(out, Source::Repo);
                parsers::sort_updates(&mut parsed);
                self.data_mut().updates_repo = parsed;
                if code != 0 && code != 1 && code != 2 {
                    let tool = if backend::is_void() {
                        "xbps-install -un"
                    } else {
                        "pacman -Qu"
                    };
                    self.warn_empty_output(out, code, tool);
                }
                self.refresh_task_done();
            }
            TaskKind::RefreshUpdatesAur => {
                let mut parsed = parsers::parse_updates(out, Source::Aur);
                parsers::sort_updates(&mut parsed);
                self.data_mut().updates_aur = parsed;
                self.refresh_task_done();
            }
            TaskKind::AurSearch => {
                if ctx.seq != self.data().aur_seq {
                    return;
                }
                {
                    let mut d = self.data_mut();
                    d.aur_loading = false;
                    d.aur_error = None;
                }
                let parsed = parsers::parse_search(out, Source::Aur);
                let err = if code != 0 && parsed.is_empty() {
                    let tail = output_tail(out);
                    if tail.is_empty() {
                        Some(format!("Pencarian AUR gagal (exit {code})"))
                    } else {
                        Some(format!("Pencarian AUR gagal (exit {code}): {tail}"))
                    }
                } else {
                    None
                };
                {
                    let mut d = self.data_mut();
                    d.aur_pkgs = parsed;
                    d.aur_error = err;
                }
                self.render();
            }
            TaskKind::CleanLock => {
                let op = self.data_mut().pending_after_lock.take();
                if code != 0 {
                    let tail = output_tail(out).to_string();
                    let msg = if !tail.is_empty() {
                        format!("Gagal membersihkan lock pacman basi: {tail}")
                    } else {
                        "Gagal membersihkan lock pacman basi. Cek halaman Aktivitas.".to_string()
                    };
                    self.data_mut().busy = false;
                    self.set_notice(&msg);
                    self.log_add("ERROR", &msg);
                    self.update_counts();
                    self.render();
                    return;
                }
                self.log_add("OK", "Lock pacman basi berhasil dibersihkan.");
                if let Some(pend) = op {
                    match pend {
                        PendingOp::Install { source, name } => self.start_install(source, &name),
                        PendingOp::Remove { source, name } => self.start_remove(source, &name),
                        PendingOp::UpdateOne { source, name } => {
                            self.start_update_one(source, &name)
                        }
                        PendingOp::UpdateAll => self.start_update_all_now(),
                    }
                } else {
                    self.data_mut().busy = false;
                    self.update_counts();
                    self.render();
                }
            }
            TaskKind::Install | TaskKind::Remove | TaskKind::UpdateOne => {
                self.data_mut().busy = false;
                let name = ctx.name.clone().unwrap_or_else(|| "paket".to_string());
                let ok = code == 0;
                self.progress_finish(ok);
                if ok {
                    let msg = match ctx.kind {
                        TaskKind::Install => format!("Berhasil memasang {name}."),
                        TaskKind::Remove => format!("Berhasil menghapus {name}."),
                        _ => format!("Berhasil memperbarui {name}."),
                    };
                    self.txn_finish(TxnStatus::Done, "");
                    self.set_notice(&msg);
                    self.log_add("OK", &msg);
                } else {
                    let tail = output_tail(out).to_string();
                    let verb = match ctx.kind {
                        TaskKind::Install => "memasang",
                        TaskKind::Remove => "menghapus",
                        _ => "memperbarui",
                    };
                    let msg = format!("Gagal {verb} {name} (exit {code}).");
                    let locked = out.contains("unable to lock database");
                    let lock_note = "Database pacman terkunci (db.lck). Tutup proses pacman/paru lain lalu coba lagi.";
                    let detail = if !tail.is_empty() {
                        tail.clone()
                    } else {
                        msg.clone()
                    };
                    if locked {
                        self.set_notice(lock_note);
                        if !tail.is_empty() {
                            self.log_add("ERROR", &format!("{lock_note} Detail: {tail}"));
                        } else {
                            self.log_add("ERROR", lock_note);
                        }
                    } else if !tail.is_empty() {
                        let combined = format!("{msg} {tail}");
                        self.set_notice(&combined);
                        self.log_add("ERROR", &combined);
                    } else {
                        self.set_notice(&msg);
                        self.log_add("ERROR", &msg);
                    }
                    self.txn_finish(TxnStatus::Failed, &detail);
                }
                self.start_refresh();
            }
            TaskKind::UpdateAllRepo => {
                let ok = code == 0;
                self.progress_finish(ok);
                if ok {
                    self.log_add("OK", "Update repo resmi selesai.");
                } else {
                    let tail = output_tail(out).to_string();
                    let locked = out.contains("unable to lock database");
                    let lock_note = "Database pacman terkunci (db.lck). Tutup proses pacman/paru lain lalu coba lagi.";
                    let base_msg = if locked {
                        lock_note.to_string()
                    } else {
                        "Update repo resmi gagal. Cek halaman Aktivitas.".to_string()
                    };
                    let detail = if !tail.is_empty() {
                        tail.clone()
                    } else {
                        base_msg.clone()
                    };
                    self.log_add("ERROR", if !tail.is_empty() { &tail } else { &base_msg });
                    self.txn_finish(TxnStatus::Failed, &detail);
                    {
                        let mut d = self.data_mut();
                        d.busy = false;
                        d.pending_update_aur = false;
                    }
                    if !locked && !tail.is_empty() {
                        self.set_notice(&format!("Update repo resmi gagal: {tail}"));
                    } else {
                        self.set_notice(&base_msg);
                    }
                    self.start_refresh();
                    return;
                }
                let continue_aur = {
                    let d = self.data();
                    d.pending_update_aur && !d.updates_aur.is_empty()
                };
                if continue_aur {
                    self.start_update_all_aur();
                    return;
                }
                {
                    let mut d = self.data_mut();
                    d.busy = false;
                    d.pending_update_aur = false;
                }
                self.finish_update_success();
            }
            TaskKind::UpdateAllAur => {
                {
                    let mut d = self.data_mut();
                    d.busy = false;
                    d.pending_update_aur = false;
                }
                let ok = code == 0;
                self.progress_finish(ok);
                if ok {
                    self.log_add("OK", "Update AUR selesai.");
                    self.finish_update_success();
                } else {
                    let tail = output_tail(out).to_string();
                    let base_msg = "Update AUR gagal. Cek halaman Aktivitas.";
                    let detail = if !tail.is_empty() {
                        tail.clone()
                    } else {
                        base_msg.to_string()
                    };
                    self.log_add("ERROR", if !tail.is_empty() { &tail } else { base_msg });
                    self.txn_finish(TxnStatus::Failed, &detail);
                    if !tail.is_empty() {
                        self.set_notice(&format!("Update AUR gagal: {tail}"));
                    } else {
                        self.set_notice(base_msg);
                    }
                }
                self.start_refresh();
            }
        }
    }

    fn finish_update_success(self: &Rc<Self>) {
        self.txn_finish(TxnStatus::Done, "");
        if let Some(warn) = self.restart_warning_message() {
            self.set_notice(&warn);
            self.log_add("WARN", &warn);
            notify_restart_required(&warn);
        } else {
            let msg = "Semua update selesai dipasang.";
            self.set_notice(msg);
            self.log_add("OK", msg);
        }
        self.start_refresh();
    }

    fn warn_empty_output(self: &Rc<Self>, out: &str, code: i32, tool: &str) {
        let tail = output_tail(out);
        if !tail.is_empty() {
            self.log_add("WARN", &format!("{tool} keluar dengan kode {code}: {tail}"));
        }
    }

    fn refresh_task_done(self: &Rc<Self>) {
        {
            let mut d = self.data_mut();
            if d.pending_refresh > 0 {
                d.pending_refresh -= 1;
            }
        }
        let pending = self.data().pending_refresh;
        if pending == 0 {
            self.finish_refresh();
        } else {
            self.update_counts();
            self.render();
        }
    }

    fn finish_refresh(self: &Rc<Self>) {
        self.update_counts();
        let (repo_up, aur_up, up) = {
            let d = self.data();
            (
                d.updates_repo.len(),
                d.updates_aur.len(),
                d.updates_repo.len() + d.updates_aur.len(),
            )
        };
        if up > 0 {
            let summary = parsers::format_update_summary(repo_up, aur_up);
            let imp_list = self.collect_important_updates();
            let notice = if let Some(imp) = imp_list.as_deref() {
                format!(
                    "Ada {up} update tersedia ({summary}). Perhatian: paket penting ({imp}) ikut diperbarui — restart disarankan setelah update."
                )
            } else {
                format!("Ada {up} update tersedia ({summary}).")
            };
            let current = self.notice_label.text().to_string();
            let keep = current.starts_with("Berhasil")
                || current.starts_with("Semua update")
                || current.starts_with("Gagal")
                || current.starts_with("Restart")
                || current.starts_with("Perhatian");
            if !keep {
                self.set_notice(&notice);
            }
            notify_update_available(up, &summary);
            self.log_add(if imp_list.is_some() { "WARN" } else { "INFO" }, &notice);
        }
        let (repo_len, installed, up) = {
            let d = self.data();
            (
                d.repo_pkgs.len(),
                d.installed_repo.len() + d.installed_aur.len(),
                d.updates_repo.len() + d.updates_aur.len(),
            )
        };
        self.set_status(&format!(
            "Siap · {repo_len} paket repo · {installed} terpasang · {up} update"
        ));
        self.log_add(
            "OK",
            &format!(
                "Refresh selesai: repo={repo_len}, terpasang={installed}, update={up} ({repo_up} repo, {aur_up} AUR)"
            ),
        );
        self.render();
    }

    fn start_refresh(self: &Rc<Self>) {
        if self.data().is_refreshing() {
            return;
        }
        let void = backend::is_void();
        self.data_mut().pending_refresh = if void { 3 } else { 5 };
        self.set_status("Memuat paket repo, terpasang, dan update...");
        self.update_counts();
        self.render();
        if void {
            self.run_task(
                TaskKind::RefreshCatalog,
                &["xbps-query", "-Rs", ".*"],
                90,
                None,
                Source::Repo,
                false,
            );
            self.run_task(
                TaskKind::RefreshInstalledRepo,
                &["xbps-query", "-l"],
                30,
                None,
                Source::Repo,
                false,
            );
            self.run_task(
                TaskKind::RefreshUpdatesRepo,
                &["xbps-install", "-un"],
                30,
                None,
                Source::Repo,
                false,
            );
            return;
        }
        self.run_task(
            TaskKind::RefreshCatalog,
            &["pacman", "-Ss"],
            90,
            None,
            Source::Repo,
            false,
        );
        self.run_task(
            TaskKind::RefreshInstalledRepo,
            &["pacman", "-Qn"],
            30,
            None,
            Source::Repo,
            false,
        );
        self.run_task(
            TaskKind::RefreshInstalledAur,
            &["paru", "-Qm"],
            30,
            None,
            Source::Aur,
            false,
        );
        self.run_task(
            TaskKind::RefreshUpdatesRepo,
            &["pacman", "-Qu"],
            30,
            None,
            Source::Repo,
            false,
        );
        self.run_task(
            TaskKind::RefreshUpdatesAur,
            &["paru", "-Qua"],
            45,
            None,
            Source::Aur,
            false,
        );
    }

    fn cancel_aur_timer(self: &Rc<Self>) {
        if let Some(id) = self.data_mut().aur_timer.take() {
            id.remove();
        }
    }

    fn start_aur_search(self: &Rc<Self>) {
        let q = self.data().query.clone();
        if backend::is_void() {
            let mut d = self.data_mut();
            d.aur_seq = d.aur_seq.wrapping_add(1);
            d.aur_loading = false;
            d.aur_pkgs.clear();
            d.aur_error = Some(
                "AUR tidak tersedia di Void Linux. Pakai halaman Katalog (repo resmi xbps)."
                    .to_string(),
            );
            drop(d);
            self.render();
            return;
        }
        if q.is_empty() {
            {
                let mut d = self.data_mut();
                d.aur_seq = d.aur_seq.wrapping_add(1);
                d.aur_loading = false;
                d.aur_error = None;
                d.aur_pkgs.clear();
            }
            self.render();
            return;
        }
        self.cancel_aur_timer();
        {
            let mut d = self.data_mut();
            d.aur_seq = d.aur_seq.wrapping_add(1);
            d.aur_loading = true;
            d.aur_error = None;
            d.aur_pkgs.clear();
        }
        self.render();
        self.run_task(
            TaskKind::AurSearch,
            &["paru", "-Ss", "--aur", "--limit", "120", q.as_str()],
            60,
            None,
            Source::Aur,
            false,
        );
    }

    fn start_install(self: &Rc<Self>, source: Source, name: &str) {
        let pkg = name.to_string();
        self.data_mut().busy = true;
        self.clear_restart_state();
        self.progress_begin_single(ProgressOp::Install, &pkg);
        self.txn_start(TxnKind::Install, &pkg);
        self.set_notice("");
        self.set_status(if source == Source::Aur {
            "Memasang dari AUR..."
        } else {
            "Memasang dari repo resmi..."
        });
        self.log_add(
            "INFO",
            &format!(
                "Mulai pasang {pkg} ({})",
                if source == Source::Aur { "AUR" } else { "repo" }
            ),
        );
        self.update_counts();
        self.switch_page(Page::Instalasi);
        if backend::is_void() {
            self.run_task(
                TaskKind::Install,
                &[
                    "sudo",
                    "-A",
                    "-p",
                    SUDO_PROMPT,
                    "xbps-install",
                    "-Sy",
                    pkg.as_str(),
                ],
                0,
                Some(&pkg),
                source,
                true,
            );
        } else if source == Source::Aur {
            self.run_task(
                TaskKind::Install,
                &[
                    "paru",
                    "--sudoflags=-A",
                    "--skipreview",
                    "-S",
                    "--aur",
                    "--noconfirm",
                    pkg.as_str(),
                ],
                0,
                Some(&pkg),
                source,
                true,
            );
        } else {
            self.run_task(
                TaskKind::Install,
                &[
                    "sudo",
                    "-A",
                    "-p",
                    SUDO_PROMPT,
                    "pacman",
                    "-S",
                    "--noconfirm",
                    pkg.as_str(),
                ],
                0,
                Some(&pkg),
                source,
                true,
            );
        }
    }

    fn run_install(self: &Rc<Self>, source: Source, name: &str) {
        if self.data().is_locked() {
            self.set_notice("Masih ada proses yang berjalan. Tunggu sampai selesai.");
            return;
        }
        match check_pacman_lock() {
            LockState::None => self.start_install(source, name),
            LockState::Active => self.report_active_lock(),
            LockState::Stale => self.queue_clean_lock(PendingOp::Install {
                source,
                name: name.to_string(),
            }),
        }
    }

    fn start_remove(self: &Rc<Self>, source: Source, name: &str) {
        let pkg = name.to_string();
        self.data_mut().busy = true;
        self.clear_restart_state();
        self.progress_begin_single(ProgressOp::Remove, &pkg);
        self.txn_start(TxnKind::Remove, &pkg);
        self.set_notice("");
        self.set_status("Menghapus paket...");
        self.log_add("INFO", &format!("Mulai hapus {pkg}"));
        self.update_counts();
        self.switch_page(Page::Instalasi);
        if backend::is_void() {
            self.run_task(
                TaskKind::Remove,
                &[
                    "sudo",
                    "-A",
                    "-p",
                    SUDO_PROMPT,
                    "xbps-remove",
                    "-Ry",
                    pkg.as_str(),
                ],
                0,
                Some(&pkg),
                source,
                true,
            );
        } else {
            self.run_task(
                TaskKind::Remove,
                &[
                    "sudo",
                    "-A",
                    "-p",
                    SUDO_PROMPT,
                    "pacman",
                    "-Rns",
                    "--noconfirm",
                    pkg.as_str(),
                ],
                0,
                Some(&pkg),
                source,
                true,
            );
        }
    }

    fn run_remove(self: &Rc<Self>, source: Source, name: &str) {
        if self.data().is_locked() {
            self.set_notice("Masih ada proses yang berjalan. Tunggu sampai selesai.");
            return;
        }
        match check_pacman_lock() {
            LockState::None => self.start_remove(source, name),
            LockState::Active => self.report_active_lock(),
            LockState::Stale => self.queue_clean_lock(PendingOp::Remove {
                source,
                name: name.to_string(),
            }),
        }
    }

    fn start_update_one(self: &Rc<Self>, source: Source, name: &str) {
        let pkg = name.to_string();
        self.data_mut().busy = true;
        self.clear_restart_state();
        self.progress_begin_single(ProgressOp::Update, &pkg);
        self.txn_start(TxnKind::UpdateOne, &pkg);
        self.set_notice("");
        self.set_status("Memperbarui paket...");
        self.log_add("INFO", &format!("Mulai update {pkg}"));
        self.update_counts();
        self.switch_page(Page::Instalasi);
        if backend::is_void() {
            self.run_task(
                TaskKind::UpdateOne,
                &[
                    "sudo",
                    "-A",
                    "-p",
                    SUDO_PROMPT,
                    "xbps-install",
                    "-Suy",
                    pkg.as_str(),
                ],
                0,
                Some(&pkg),
                source,
                true,
            );
        } else if source == Source::Aur {
            self.run_task(
                TaskKind::UpdateOne,
                &[
                    "paru",
                    "--sudoflags=-A",
                    "--skipreview",
                    "-S",
                    "--aur",
                    "--noconfirm",
                    pkg.as_str(),
                ],
                0,
                Some(&pkg),
                source,
                true,
            );
        } else {
            self.run_task(
                TaskKind::UpdateOne,
                &[
                    "sudo",
                    "-A",
                    "-p",
                    SUDO_PROMPT,
                    "pacman",
                    "-S",
                    "--noconfirm",
                    pkg.as_str(),
                ],
                0,
                Some(&pkg),
                source,
                true,
            );
        }
    }

    fn run_update_one(self: &Rc<Self>, source: Source, name: &str) {
        if self.data().is_locked() {
            self.set_notice("Masih ada proses yang berjalan. Tunggu sampai selesai.");
            return;
        }
        match check_pacman_lock() {
            LockState::None => self.start_update_one(source, name),
            LockState::Active => self.report_active_lock(),
            LockState::Stale => self.queue_clean_lock(PendingOp::UpdateOne {
                source,
                name: name.to_string(),
            }),
        }
    }

    fn start_update_all_aur(self: &Rc<Self>) {
        if backend::is_void() {
            self.data_mut().busy = false;
            self.data_mut().pending_update_aur = false;
            self.finish_update_success();
            return;
        }
        self.data_mut().busy = true;
        if self.data().active_txn.is_none() {
            self.txn_start(TxnKind::UpdateAll, "Update Semua");
        }
        self.progress_begin(true);
        self.set_status("Memperbarui paket AUR...");
        self.update_counts();
        self.switch_page(Page::Instalasi);
        self.run_task(
            TaskKind::UpdateAllAur,
            &[
                "paru",
                "--sudoflags=-A",
                "--skipreview",
                "-Sua",
                "--noconfirm",
            ],
            0,
            None,
            Source::Aur,
            true,
        );
    }

    fn start_update_all_now(self: &Rc<Self>) {
        let (repo_up, aur_up) = {
            let d = self.data();
            (d.updates_repo.len(), d.updates_aur.len())
        };
        if repo_up + aur_up == 0 {
            self.data_mut().busy = false;
            self.set_notice("Tidak ada update tersedia.");
            self.update_counts();
            self.render();
            return;
        }
        self.clear_restart_state();
        let void = backend::is_void();
        {
            let mut d = self.data_mut();
            d.busy = true;
            d.pending_update_aur = aur_up > 0 && !void;
        }
        self.set_notice("");
        self.update_counts();
        if repo_up > 0 {
            self.txn_start(TxnKind::UpdateAll, "Update Semua");
            self.progress_begin(false);
            self.switch_page(Page::Instalasi);
            if void {
                self.set_status("Memperbarui paket (xbps-install -Suy)...");
                self.log_add("INFO", "Mulai update paket (xbps-install -Suy)");
                self.run_task(
                    TaskKind::UpdateAllRepo,
                    &["sudo", "-A", "-p", SUDO_PROMPT, "xbps-install", "-Suy"],
                    0,
                    None,
                    Source::Repo,
                    true,
                );
            } else {
                self.set_status("Memperbarui repo resmi (pacman -Syu)...");
                self.log_add("INFO", "Mulai update repo resmi (pacman -Syu)");
                self.run_task(
                    TaskKind::UpdateAllRepo,
                    &[
                        "sudo",
                        "-A",
                        "-p",
                        SUDO_PROMPT,
                        "pacman",
                        "-Syu",
                        "--noconfirm",
                    ],
                    0,
                    None,
                    Source::Repo,
                    true,
                );
            }
        } else {
            self.set_status("Memperbarui paket AUR...");
            self.log_add("INFO", "Mulai update AUR (paru -Sua)");
            self.start_update_all_aur();
        }
    }

    fn execute_update_all(self: &Rc<Self>) {
        if self.data().is_locked() {
            self.set_notice("Masih ada proses yang berjalan. Tunggu sampai selesai.");
            return;
        }
        let (repo_up, aur_up) = {
            let d = self.data();
            (d.updates_repo.len(), d.updates_aur.len())
        };
        if repo_up + aur_up == 0 {
            self.set_notice("Tidak ada update tersedia.");
            return;
        }
        match check_pacman_lock() {
            LockState::None => self.start_update_all_now(),
            LockState::Active => self.report_active_lock(),
            LockState::Stale => self.queue_clean_lock(PendingOp::UpdateAll),
        }
    }

    fn report_active_lock(self: &Rc<Self>) {
        let msg = "Pacman/paru sedang dipakai proses lain. Tunggu sampai selesai lalu coba lagi.";
        self.set_notice(msg);
        self.log_add("WARN", msg);
        self.update_counts();
        self.render();
    }

    fn queue_clean_lock(self: &Rc<Self>, op: PendingOp) {
        {
            let mut d = self.data_mut();
            d.busy = true;
            d.pending_after_lock = Some(op);
        }
        self.set_notice("Lock pacman basi terdeteksi. Membersihkan lock lewat sudo...");
        self.set_status("Membersihkan lock pacman basi...");
        self.log_add(
            "WARN",
            "Lock basi terdeteksi (/var/lib/pacman/db.lck). Membersihkan lewat sudo...",
        );
        self.update_counts();
        self.render();
        self.run_task(
            TaskKind::CleanLock,
            &[
                "sudo",
                "-A",
                "-p",
                SUDO_PROMPT,
                "rm",
                "-f",
                PACMAN_LOCK_PATH,
            ],
            60,
            None,
            Source::Repo,
            false,
        );
    }

    fn on_action_clicked(self: &Rc<Self>, kind: ActionKind, source: Source, name: &str) {
        if self.data().is_locked() {
            self.set_notice("Masih ada proses yang berjalan. Tunggu sampai selesai.");
            return;
        }
        match kind {
            ActionKind::Install => self.run_install(source, name),
            ActionKind::Remove => self.show_confirm_remove(source, name),
            ActionKind::UpdateOne => self.run_update_one(source, name),
        }
    }

    fn on_nav_clicked(self: &Rc<Self>, page: Page) {
        self.switch_page(page);
    }

    fn on_chip_clicked(self: &Rc<Self>, category: Category) {
        self.data_mut().category = category;
        self.update_chip_styles();
        self.render();
    }

    fn on_main_close(self: &Rc<Self>) -> glib::Propagation {
        if self.data().busy {
            self.set_notice(
                "Proses instalasi/update masih berjalan. Tunggu sampai selesai sebelum menutup RyuMart.",
            );
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    }

    fn on_refresh_clicked(self: &Rc<Self>) {
        if self.data().is_locked() {
            self.set_notice("Masih ada proses yang berjalan. Tunggu sampai selesai.");
            return;
        }
        self.log_add("INFO", "Refresh manual dimulai");
        self.start_refresh();
    }

    fn on_update_all_clicked(self: &Rc<Self>) {
        if self.data().is_locked() {
            self.set_notice("Masih ada proses yang berjalan. Tunggu sampai selesai.");
            return;
        }
        let (repo_up, aur_up) = {
            let d = self.data();
            (d.updates_repo.len(), d.updates_aur.len())
        };
        let up = repo_up + aur_up;
        if up == 0 {
            self.set_notice("Tidak ada update tersedia.");
            return;
        }
        let summary = parsers::format_update_summary(repo_up, aur_up);
        let ways = if backend::is_void() {
            "repo resmi xbps (xbps-install -Suy)"
        } else if repo_up > 0 && aur_up > 0 {
            "repo resmi (pacman -Syu) lalu AUR (paru -Sua)"
        } else if repo_up > 0 {
            "repo resmi (pacman -Syu)"
        } else {
            "AUR (paru -Sua)"
        };
        let base_msg = format!(
            "Perbarui {up} update ({summary}) lewat {ways}? Proses bisa memakan waktu dan mungkin meminta kata sandi sudo."
        );
        let imp_list = self.collect_important_updates();
        let msg = if let Some(imp) = imp_list {
            format!(
                "{base_msg}\n\nPerhatian: paket penting ({imp}) ikut diperbarui; restart disarankan setelah selesai."
            )
        } else {
            base_msg
        };
        self.show_confirm("Konfirmasi Update Semua", &msg, ConfirmAction::UpdateAll);
    }

    fn on_search_changed(self: &Rc<Self>, text: &str) {
        let mut clipped = text.to_string();
        if clipped.len() > 255 {
            let mut end = 255;
            while end > 0 && !clipped.is_char_boundary(end) {
                end -= 1;
            }
            clipped.truncate(end);
        }
        {
            let mut d = self.data_mut();
            d.query = clipped;
        }
        let page = self.data().page;
        if page == Page::Aur {
            {
                let mut d = self.data_mut();
                d.aur_seq = d.aur_seq.wrapping_add(1);
            }
            self.cancel_aur_timer();
            let empty = self.data().query.is_empty();
            if empty {
                self.start_aur_search();
            } else {
                let app2 = Rc::clone(self);
                let id = glib::timeout_add_local(Duration::from_millis(350), move || {
                    app2.on_aur_timeout();
                    glib::ControlFlow::Break
                });
                {
                    let mut d = self.data_mut();
                    d.aur_timer = Some(id);
                    d.aur_loading = true;
                }
                self.render();
            }
        } else {
            self.render();
        }
    }

    fn on_aur_timeout(self: &Rc<Self>) {
        self.data_mut().aur_timer = None;
        let run = {
            let d = self.data();
            d.page == Page::Aur && !d.query.is_empty()
        };
        if run {
            self.start_aur_search();
        }
    }

    fn switch_page(self: &Rc<Self>, page: Page) {
        self.data_mut().page = page;
        let idx = page.index();
        for (i, btn) in self.nav_buttons.iter().enumerate() {
            if i == idx {
                btn.add_css_class("active");
            } else {
                btn.remove_css_class("active");
            }
        }
        self.chips_flow
            .set_visible(matches!(page, Page::Catalog | Page::Aur));
        if page == Page::Aur {
            if !self.data().query.is_empty() {
                self.start_aur_search();
                return;
            }
            self.ready_aur_empty();
            return;
        }
        self.render();
    }

    fn ready_aur_empty(self: &Rc<Self>) {
        {
            let mut d = self.data_mut();
            d.aur_error = None;
            d.aur_loading = false;
            d.aur_pkgs.clear();
        }
        self.render();
    }

    fn update_chip_styles(self: &Rc<Self>) {
        let cat = self.data().category;
        for (i, chip) in self.chip_buttons.iter().enumerate() {
            if CATEGORIES[i] == cat {
                chip.add_css_class("active");
            } else {
                chip.remove_css_class("active");
            }
        }
    }

    fn show_confirm_remove(self: &Rc<Self>, source: Source, name: &str) {
        let msg = format!(
            "Hapus paket {name} beserta dependensi yang tidak lagi dibutuhkan? Tindakan ini mungkin meminta kata sandi sudo."
        );
        self.show_confirm(
            "Konfirmasi Hapus Paket",
            &msg,
            ConfirmAction::Remove {
                source,
                name: name.to_string(),
            },
        );
    }

    fn clear_confirm(self: &Rc<Self>) {
        self.data_mut().pending_confirm = None;
    }

    fn show_confirm(self: &Rc<Self>, title: &str, message: &str, action: ConfirmAction) {
        if let Some(old) = self.data_mut().confirm_win.take() {
            old.destroy();
            self.clear_confirm();
        }
        let is_update_all = matches!(action, ConfirmAction::UpdateAll);
        let win = gtk::Window::builder()
            .title(title)
            .transient_for(&self.window)
            .modal(true)
            .default_width(470)
            .default_height(190)
            .resizable(false)
            .build();
        win.add_css_class("dialog-win");
        self.data_mut().pending_confirm = Some(action);
        self.data_mut().confirm_win = Some(win.clone());

        let app_closed = Rc::clone(self);
        win.connect_close_request(move |_| {
            {
                let mut d = app_closed.data_mut();
                d.confirm_win = None;
                d.pending_confirm = None;
            }
            glib::Propagation::Proceed
        });

        let box_ = make_box(gtk::Orientation::Vertical, 12, Some("dialog-box"));
        set_margins(&box_, 18, 16, 18, 18);
        let tl = make_label(title, Some("dialog-title"));
        tl.set_xalign(0.0);
        let ml = make_label(message, Some("dialog-msg"));
        ml.set_xalign(0.0);
        ml.set_wrap(true);
        ml.set_max_width_chars(48);
        ml.set_vexpand(true);
        box_.append(&tl);
        box_.append(&ml);

        let btns = make_box(gtk::Orientation::Horizontal, 8, None);
        btns.set_halign(gtk::Align::End);
        let cancel = make_button("Batal", None);
        let app_cancel = Rc::clone(self);
        cancel.connect_clicked(move |_| app_cancel.on_confirm_cancel());
        let ok = make_button(if is_update_all { "Update Semua" } else { "Hapus" }, None);
        if is_update_all {
            ok.add_css_class("suggested");
        } else {
            ok.add_css_class("danger");
        }
        let app_ok = Rc::clone(self);
        ok.connect_clicked(move |_| app_ok.on_confirm_ok());
        btns.append(&cancel);
        btns.append(&ok);
        box_.append(&btns);
        win.set_child(Some(&box_));
        win.present();
    }

    fn on_confirm_cancel(self: &Rc<Self>) {
        if let Some(w) = self.data_mut().confirm_win.take() {
            w.destroy();
        }
        self.clear_confirm();
    }

    fn on_confirm_ok(self: &Rc<Self>) {
        let action = self.data_mut().pending_confirm.take();
        if let Some(w) = self.data_mut().confirm_win.take() {
            w.destroy();
        }
        let Some(action) = action else {
            return;
        };
        match action {
            ConfirmAction::UpdateAll => self.execute_update_all(),
            ConfirmAction::Remove { source, name } => self.run_remove(source, &name),
        }
    }

    fn begin_rows(self: &Rc<Self>) -> gtk::Box {
        let box_ = make_box(gtk::Orientation::Vertical, 6, Some("rows-box"));
        self.list_scroll.set_child(Some(&box_));
        box_
    }

    fn set_page_head(self: &Rc<Self>, title_text: &str, sub_text: &str) {
        self.page_title.set_text(title_text);
        self.page_subtitle.set_text(sub_text);
    }

    fn add_pkg_row(
        self: &Rc<Self>,
        box_: &gtk::Box,
        name: &str,
        source: Source,
        badge_text: &str,
        badge_class: Option<&str>,
        version: &str,
        desc: &str,
        installed: bool,
        action: Option<ActionKind>,
        important: bool,
        locked: bool,
    ) {
        let row = make_box(gtk::Orientation::Horizontal, 10, Some("pkg-row"));
        row.append(&make_badge(badge_text, badge_class));

        let col = make_box(gtk::Orientation::Vertical, 2, None);
        col.set_hexpand(true);
        let top = make_box(gtk::Orientation::Horizontal, 8, None);
        top.append(&make_label(name, Some("pkg-name")));
        top.append(&make_label(version, Some("pkg-ver")));
        if installed {
            top.append(&make_badge("TERPASANG", Some("installed")));
        }
        if important {
            top.append(&make_badge("PENTING", Some("important")));
        }
        col.append(&top);
        let dl = make_label(desc, Some("pkg-desc"));
        dl.set_xalign(0.0);
        dl.set_ellipsize(pango::EllipsizeMode::End);
        dl.set_max_width_chars(70);
        dl.set_hexpand(true);
        col.append(&dl);
        row.append(&col);

        if let Some(act) = action {
            let (label, cls) = match act {
                ActionKind::Install => ("Install", "suggested"),
                ActionKind::Remove => ("Hapus", "danger"),
                ActionKind::UpdateOne => ("Update", "suggested"),
            };
            let btn = make_button(label, Some(cls));
            btn.set_valign(gtk::Align::Center);
            btn.set_sensitive(!locked);
            let app2 = Rc::clone(self);
            let name2 = name.to_string();
            btn.connect_clicked(move |_| app2.on_action_clicked(act, source, &name2));
            row.append(&btn);
        }
        box_.append(&row);
    }

    fn filtered_count(&self, list: &[Pkg], use_category: bool) -> usize {
        let d = self.data();
        let mut count = 0;
        for pkg in list {
            if use_category && !parsers::category_matches(d.category, pkg) {
                continue;
            }
            if !parsers::matches_query(pkg, d.query()) {
                continue;
            }
            count += 1;
        }
        count
    }

    fn render_catalog(self: &Rc<Self>) {
        let d = self.data();
        let q = d.query().to_string();
        let total = self.filtered_count(&d.repo_pkgs, true);
        let limit = 300usize;
        let shown = total.min(limit);
        let loading_empty = d.is_refreshing() && d.repo_pkgs.is_empty();
        let base_sub = if loading_empty {
            "Memuat daftar paket repo resmi...".to_string()
        } else if total > 0 {
            format!(
                "{total} paket cocok · menampilkan {shown} teratas · {} total paket repo{}",
                d.repo_pkgs.len(),
                if d.is_refreshing() {
                    " · memeriksa update..."
                } else {
                    ""
                }
            )
        } else {
            "Tidak ada paket yang cocok.".to_string()
        };
        self.set_page_head("Katalog Repo Resmi", &base_sub);
        let box_ = self.begin_rows();
        if loading_empty {
            make_empty(
                &box_,
                "Memuat katalog...",
                "Mengambil daftar paket dari repo resmi Arch Linux.",
            );
            return;
        }
        if total == 0 {
            make_empty(
                &box_,
                "Paket tidak ditemukan",
                "Coba kata kunci lain atau ganti filter kategori.",
            );
            return;
        }
        let locked = d.is_locked();
        let category = d.category;
        let mut placed = 0usize;
        for pkg in &d.repo_pkgs {
            if placed >= limit {
                break;
            }
            if !parsers::category_matches(category, pkg) {
                continue;
            }
            if !parsers::matches_query(pkg, &q) {
                continue;
            }
            let inst = d.installed_map.contains_key(&pkg.name);
            self.add_pkg_row(
                &box_,
                &pkg.name,
                Source::Repo,
                &pkg.repo,
                Some("repo"),
                &pkg.version,
                &pkg.desc,
                inst,
                Some(if inst {
                    ActionKind::Remove
                } else {
                    ActionKind::Install
                }),
                false,
                locked,
            );
            placed += 1;
        }
    }

    fn render_aur(self: &Rc<Self>) {
        if backend::is_void() {
            self.set_page_head("AUR", "Tidak tersedia di Void Linux — pakai repo resmi xbps.");
            let box_ = self.begin_rows();
            make_empty(
                &box_,
                "AUR tidak dipakai di Void",
                "Void Linux memakai repo resmi xbps. Buka halaman Katalog untuk mencari paket.",
            );
            return;
        }
        let d = self.data();
        let q = d.query().to_string();
        if q.is_empty() {
            self.set_page_head(
                "AUR",
                "Cari paket AUR dari kolom pencarian di atas. Hasil bisa difilter per kategori.",
            );
            let box_ = self.begin_rows();
            make_empty(
                &box_,
                "Cari di AUR",
                "Ketik nama paket atau kata kunci, lalu tekan Enter atau tunggu sebentar.",
            );
            return;
        }
        if d.aur_loading {
            let sub = format!("Mencari \"{q}\" di AUR...");
            self.set_page_head("AUR", &sub);
            let box_ = self.begin_rows();
            make_empty(&box_, "Mencari paket AUR...", "Mengambil hasil dari paru.");
            return;
        }
        if let Some(err) = d.aur_error.clone() {
            self.set_page_head("AUR", "Pencarian AUR gagal.");
            let box_ = self.begin_rows();
            make_empty(&box_, "Gagal mencari di AUR", &err);
            return;
        }
        let total = self.filtered_count(&d.aur_pkgs, true);
        let limit = 200usize;
        let shown = total.min(limit);
        let sub = format!("{total} paket AUR cocok untuk \"{q}\" · menampilkan {shown}");
        self.set_page_head("AUR", &sub);
        let box_ = self.begin_rows();
        if total == 0 {
            make_empty(
                &box_,
                "Tidak ada paket AUR yang cocok",
                "Coba kata kunci lain atau reset filter kategori ke Semua.",
            );
            return;
        }
        let locked = d.is_locked();
        let category = d.category;
        let mut placed = 0usize;
        for pkg in &d.aur_pkgs {
            if placed >= limit {
                break;
            }
            if !parsers::category_matches(category, pkg) {
                continue;
            }
            if !parsers::matches_query(pkg, &q) {
                continue;
            }
            let inst = d.installed_map.contains_key(&pkg.name);
            self.add_pkg_row(
                &box_,
                &pkg.name,
                Source::Aur,
                "AUR",
                Some("aur"),
                &pkg.version,
                &pkg.desc,
                inst,
                Some(if inst {
                    ActionKind::Remove
                } else {
                    ActionKind::Install
                }),
                false,
                locked,
            );
            placed += 1;
        }
    }

    fn render_installed(self: &Rc<Self>) {
        let d = self.data();
        let q = d.query().to_string();
        let repo_match = d
            .installed_repo
            .iter()
            .filter(|pkg| parsers::matches_query(pkg, &q))
            .count();
        let aur_match = d
            .installed_aur
            .iter()
            .filter(|pkg| parsers::matches_query(pkg, &q))
            .count();
        let total = repo_match + aur_match;
        let sub = if d.is_refreshing() && total == 0 {
            "Memuat daftar paket terpasang...".to_string()
        } else {
            format!(
                "{total} paket terpasang ({repo_match} repo resmi, {aur_match} AUR)"
            )
        };
        self.set_page_head("Paket Terpasang", &sub);
        let box_ = self.begin_rows();
        if total == 0 {
            if !q.is_empty() {
                make_empty(
                    &box_,
                    "Tidak ada paket terpasang yang cocok",
                    "Coba kata kunci lain.",
                );
            } else {
                make_empty(
                    &box_,
                    "Belum ada data paket terpasang",
                    "Klik Muat Ulang untuk memuat daftar paket.",
                );
            }
            return;
        }
        let limit = 400usize;
        let locked = d.is_locked();
        let mut i = 0usize;
        let mut j = 0usize;
        let mut placed = 0usize;
        while (i < d.installed_repo.len() || j < d.installed_aur.len()) && placed < limit {
            let pick_repo = if i >= d.installed_repo.len() {
                false
            } else if j >= d.installed_aur.len() {
                true
            } else {
                d.installed_repo[i].name <= d.installed_aur[j].name
            };
            if pick_repo {
                let pkg = &d.installed_repo[i];
                i += 1;
                if !parsers::matches_query(pkg, &q) {
                    continue;
                }
                self.add_pkg_row(
                    &box_,
                    &pkg.name,
                    Source::Repo,
                    "repo",
                    Some("repo"),
                    &pkg.version,
                    "Paket repo resmi terpasang",
                    true,
                    Some(ActionKind::Remove),
                    false,
                    locked,
                );
                placed += 1;
            } else {
                let pkg = &d.installed_aur[j];
                j += 1;
                if !parsers::matches_query(pkg, &q) {
                    continue;
                }
                self.add_pkg_row(
                    &box_,
                    &pkg.name,
                    Source::Aur,
                    "AUR",
                    Some("aur"),
                    &pkg.version,
                    "Paket AUR terpasang",
                    true,
                    Some(ActionKind::Remove),
                    false,
                    locked,
                );
                placed += 1;
            }
        }
        if placed < total {
            let s = format!(
                "Menampilkan {placed} dari {total} paket. Persempit dengan pencarian."
            );
            let note = make_label(&s, Some("pkg-desc"));
            set_margins(&note, 6, 6, 4, 4);
            box_.append(&note);
        }
    }

    fn render_updates(self: &Rc<Self>) {
        let d = self.data();
        let q = d.query().to_string();
        let repo_match = d
            .updates_repo
            .iter()
            .filter(|u| update_matches(u, &q))
            .count();
        let aur_match = d
            .updates_aur
            .iter()
            .filter(|u| update_matches(u, &q))
            .count();
        let total = repo_match + aur_match;
        let sub = if d.is_refreshing() && total == 0 {
            "Memeriksa update...".to_string()
        } else if total == 0 {
            "Semua paket sudah yang terbaru.".to_string()
        } else {
            format!(
                "{total} update tersedia ({repo_match} repo resmi, {aur_match} AUR). Klik Update atau Update Semua."
            )
        };
        self.set_page_head("Update Tersedia", &sub);
        let box_ = self.begin_rows();
        if d.restart_required {
            if let Some(w) = self.restart_warning_message() {
                add_warn_card(&box_, &w);
            }
        }
        if total > 0 {
            if let Some(imp) = self.collect_important_updates() {
                add_warn_card(
                    &box_,
                    &format!(
                        "Perhatian: update ini termasuk paket penting ({imp}). Restart disarankan setelah update selesai."
                    ),
                );
            }
        }
        if total == 0 {
            make_empty(
                &box_,
                "Sistem sudah terbaru",
                if !q.is_empty() {
                    "Tidak ada update yang cocok dengan pencarian."
                } else {
                    "Tidak ada update repo resmi maupun AUR saat ini."
                },
            );
            return;
        }
        let limit = 300usize;
        let locked = d.is_locked();
        let mut placed = 0usize;
        for u in &d.updates_repo {
            if placed >= limit {
                break;
            }
            if !update_matches(u, &q) {
                continue;
            }
            let desc = format!("{}  ->  {}", u.old_version, u.new_version);
            self.add_pkg_row(
                &box_,
                &u.name,
                Source::Repo,
                "repo",
                Some("repo"),
                &u.new_version,
                &desc,
                true,
                Some(ActionKind::UpdateOne),
                package_importance(&u.name) != Importance::None,
                locked,
            );
            placed += 1;
        }
        for u in &d.updates_aur {
            if placed >= limit {
                break;
            }
            if !update_matches(u, &q) {
                continue;
            }
            let desc = format!("{}  ->  {}", u.old_version, u.new_version);
            self.add_pkg_row(
                &box_,
                &u.name,
                Source::Aur,
                "AUR",
                Some("aur"),
                &u.new_version,
                &desc,
                true,
                Some(ActionKind::UpdateOne),
                package_importance(&u.name) != Importance::None,
                locked,
            );
            placed += 1;
        }
    }

    fn render_instalasi(self: &Rc<Self>) {
        let d = self.data();
        let sub = if d.busy {
            format!("Transaksi berjalan · {} transaksi tercatat", d.txns.len())
        } else {
            format!("{} transaksi tercatat di sesi ini", d.txns.len())
        };
        self.set_page_head("Instalasi & Progres", &sub);
        let box_ = self.begin_rows();

        let active_name = if let Some(ti) = d.active_txn {
            if let Some(t) = d.txns.get(ti) {
                if t.kind == TxnKind::UpdateAll {
                    t.name.clone()
                } else {
                    format!("{} {}", txn_kind_text(t.kind), t.name)
                }
            } else {
                "Transaksi".to_string()
            }
        } else {
            "Transaksi".to_string()
        };
        let head_text = if d.busy {
            format!("Sedang berjalan: {active_name}")
        } else {
            "Tidak ada proses berjalan".to_string()
        };
        let detail_text = if d.busy {
            format!(
                "{} ({}%)",
                progress_phase_text(d.progress_phase, d.progress_op),
                d.progress_percent
            )
        } else {
            "Mulai install, hapus, atau update dari halaman Katalog, AUR, Terpasang, atau Update. Progres dan riwayat transaksi tampil di sini.".to_string()
        };

        let card = make_box(gtk::Orientation::Vertical, 5, Some("about-card"));
        set_margins(&card, 6, 8, 4, 4);
        let hl = make_label(&head_text, Some("pkg-name"));
        hl.set_xalign(0.0);
        card.append(&hl);
        let dl = make_label(&detail_text, Some("pkg-desc"));
        dl.set_xalign(0.0);
        dl.set_wrap(true);
        dl.set_max_width_chars(86);
        card.append(&dl);
        box_.append(&card);

        let hist_title = make_label("Riwayat Transaksi", Some("pkg-name"));
        hist_title.set_xalign(0.0);
        set_margins(&hist_title, 8, 2, 4, 4);
        box_.append(&hist_title);

        if d.txns.is_empty() {
            let empty = make_label(
                "Belum ada transaksi. Riwayat install, hapus, dan update akan muncul di sini.",
                Some("pkg-desc"),
            );
            empty.set_xalign(0.0);
            empty.set_wrap(true);
            set_margins(&empty, 2, 6, 4, 4);
            box_.append(&empty);
            return;
        }

        for t in d.txns.iter().rev() {
            let row = make_box(gtk::Orientation::Horizontal, 10, Some("pkg-row"));
            row.append(&make_badge(
                txn_status_text(t.status),
                Some(txn_status_class(t.status)),
            ));
            let col = make_box(gtk::Orientation::Vertical, 2, None);
            col.set_hexpand(true);
            let title = if t.kind == TxnKind::UpdateAll {
                t.name.clone()
            } else {
                format!("{} {}", txn_kind_text(t.kind), t.name)
            };
            let tl = make_label(&title, Some("pkg-name"));
            tl.set_xalign(0.0);
            col.append(&tl);
            if let Some(detail) = &t.detail {
                let det_l = make_label(detail, Some("pkg-desc"));
                det_l.set_xalign(0.0);
                det_l.set_ellipsize(pango::EllipsizeMode::End);
                det_l.set_max_width_chars(86);
                col.append(&det_l);
            }
            row.append(&col);
            box_.append(&row);
        }
    }

    fn render_log(self: &Rc<Self>) {
        let d = self.data();
        let sub = format!("{} catatan aktivitas terakhir", d.logs.len());
        self.set_page_head("Aktivitas", &sub);
        let box_ = self.begin_rows();
        if d.logs.is_empty() {
            make_empty(
                &box_,
                "Belum ada aktivitas",
                "Log refresh, pemasangan, penghapusan, dan update akan muncul di sini.",
            );
            return;
        }
        for line in d.logs.iter().rev() {
            let l = make_label(line, Some("log-line"));
            l.set_xalign(0.0);
            l.set_wrap(true);
            l.set_selectable(true);
            l.set_max_width_chars(96);
            box_.append(&l);
        }
    }

    fn render_about(self: &Rc<Self>) {
        let void = backend::is_void();
        self.set_page_head(
            "Tentang RyuMart",
            if void {
                "Toko aplikasi Void Linux (xbps) berbasis Rust + GTK4, tanpa Flatpak."
            } else {
                "Toko aplikasi Arch Linux (pacman/paru) berbasis Rust + GTK4, tanpa Flatpak."
            },
        );
        let box_ = self.begin_rows();
        let card = make_box(gtk::Orientation::Vertical, 10, Some("about-card"));
        set_margins(&card, 8, 8, 2, 2);
        card.append(&make_label("RyuMart", Some("about-title")));
        card.append(&make_label("Versi 0.2.0 · Rust · GTK4", Some("pkg-desc")));
        let backend_line = if void {
            "Katalog paket dari repo resmi Void Linux (xbps-query / xbps-install / xbps-remove)."
        } else {
            "Katalog paket dari repo resmi Arch Linux (core, extra, multilib, testing) dan AUR lewat paru."
        };
        let note_line = if void {
            "Catatan: operasi instalasi/update memakai xbps di sistem Void kamu."
        } else {
            "Catatan: operasi instalasi/update tetap memakai pacman dan paru di sistem kamu."
        };
        let lines = [
            backend_line,
            "Fitur: pencarian cepat, filter kategori, paket terpasang, halaman Instalasi dengan progress per paket + riwayat transaksi, cek update, update semua dengan progress per paket, peringatan restart untuk update penting, notifikasi update, dan autentikasi sudo lewat dialog GTK.",
            "Tidak memakai Flatpak, Snap, atau Electron. Backend berjalan asinkron lewat thread ringan supaya UI tetap responsif.",
            "Autentikasi sudo memakai helper ryumart-askpass yang menampilkan dialog kata sandi native GTK.",
        ];
        for line in lines {
            let l = make_label(line, Some("pkg-desc"));
            l.set_xalign(0.0);
            l.set_wrap(true);
            l.set_max_width_chars(86);
            card.append(&l);
        }
        let note = make_label(note_line, Some("pkg-ver"));
        note.set_xalign(0.0);
        note.set_wrap(true);
        card.append(&note);
        box_.append(&card);
    }

    fn render(self: &Rc<Self>) {
        self.update_counts();
        let page = self.data().page;
        match page {
            Page::Catalog => self.render_catalog(),
            Page::Aur => self.render_aur(),
            Page::Installed => self.render_installed(),
            Page::Instalasi => self.render_instalasi(),
            Page::Updates => self.render_updates(),
            Page::Log => self.render_log(),
            Page::About => self.render_about(),
        }
    }

    fn clear_progress_items(self: &Rc<Self>) {
        {
            let mut d = self.data_mut();
            d.progress_items.clear();
        }
        while let Some(child) = self.progress_list.first_child() {
            self.progress_list.remove(&child);
        }
    }

    fn progress_row_status_text(&self, idx: usize) -> String {
        let d = self.data();
        let Some(it) = d.progress_items.get(idx) else {
            return String::new();
        };
        match it.status {
            ProgressStatus::Pending => "Menunggu".to_string(),
            ProgressStatus::Downloading => format!("Mengunduh {}%", it.percent),
            ProgressStatus::Installing => {
                if d.progress_op == ProgressOp::Remove {
                    "Menghapus...".to_string()
                } else {
                    "Memasang...".to_string()
                }
            }
            ProgressStatus::Done => "Selesai".to_string(),
            ProgressStatus::Failed => "Gagal".to_string(),
        }
    }

    fn refresh_progress_row(self: &Rc<Self>, idx: usize) {
        let (frac, bar, lbl) = {
            let d = self.data();
            let Some(it) = d.progress_items.get(idx) else {
                return;
            };
            let frac = match it.status {
                ProgressStatus::Pending => 0.0,
                ProgressStatus::Downloading => f64::from(it.percent) / 100.0,
                ProgressStatus::Installing => 0.5,
                ProgressStatus::Done => 1.0,
                ProgressStatus::Failed => 0.0,
            };
            (frac, it.bar.clone(), it.state_label.clone())
        };
        if let Some(bar) = bar {
            bar.set_fraction(frac);
        }
        if let Some(lbl) = lbl {
            lbl.set_text(&self.progress_row_status_text(idx));
        }
    }

    fn create_progress_row(self: &Rc<Self>, idx: usize) {
        let Some((name, important)) = ({
            let d = self.data();
            d.progress_items
                .get(idx)
                .map(|it| (it.name.clone(), it.important))
        }) else {
            return;
        };
        let row = make_box(gtk::Orientation::Horizontal, 8, Some("progress-row"));
        if important != Importance::None {
            let txt = if important == Importance::Reboot {
                "RESTART"
            } else {
                "PENTING"
            };
            row.append(&make_badge(txt, Some("important")));
        } else {
            let spacer = make_box(gtk::Orientation::Vertical, 0, None);
            spacer.set_size_request(58, -1);
            row.append(&spacer);
        }
        let nl = make_label(&name, Some("progress-name"));
        nl.set_xalign(0.0);
        nl.set_ellipsize(pango::EllipsizeMode::End);
        nl.set_max_width_chars(18);
        nl.set_size_request(118, -1);
        row.append(&nl);
        let bar = gtk::ProgressBar::new();
        bar.add_css_class("progress-item");
        if important != Importance::None {
            bar.add_css_class("important");
        }
        bar.set_show_text(false);
        bar.set_hexpand(true);
        bar.set_size_request(60, -1);
        bar.set_valign(gtk::Align::Center);
        row.append(&bar);
        let st = make_label("Menunggu", Some("progress-state"));
        st.set_xalign(1.0);
        st.set_ellipsize(pango::EllipsizeMode::End);
        st.set_max_width_chars(13);
        st.set_size_request(88, -1);
        row.append(&st);
        self.progress_list.append(&row);
        {
            let mut d = self.data_mut();
            if let Some(it) = d.progress_items.get_mut(idx) {
                it.bar = Some(bar);
                it.state_label = Some(st);
            }
        }
        self.refresh_progress_row(idx);
    }

    fn find_progress_index(&self, name: &str) -> Option<usize> {
        let d = self.data();
        d.progress_items
            .iter()
            .position(|it| it.name == name)
    }

    fn ensure_progress_item(self: &Rc<Self>, name: &str) -> Option<usize> {
        if let Some(idx) = self.find_progress_index(name) {
            return Some(idx);
        }
        let idx = {
            let mut d = self.data_mut();
            let idx = d.progress_items.len();
            d.progress_items.push(ProgressItem {
                name: name.to_string(),
                important: package_importance(name),
                status: ProgressStatus::Pending,
                percent: 0,
                bar: None,
                state_label: None,
            });
            idx
        };
        self.create_progress_row(idx);
        Some(idx)
    }

    fn progress_update_header(self: &Rc<Self>) {
        let (phase, op, total, done, installing, dl_sum, prev_percent) = {
            let d = self.data();
            let total = d.progress_total.max(d.progress_items.len());
            let mut done = 0usize;
            let mut installing = 0usize;
            let mut dl_sum = 0.0f64;
            for it in &d.progress_items {
                match it.status {
                    ProgressStatus::Done => done += 1,
                    ProgressStatus::Installing => installing += 1,
                    ProgressStatus::Downloading => {
                        dl_sum += f64::from(it.percent) / 100.0;
                    }
                    _ => {}
                }
            }
            (
                d.progress_phase,
                d.progress_op,
                total,
                done,
                installing,
                dl_sum,
                d.progress_percent,
            )
        };
        let frac: f64;
        let status_text: String;
        let title_text: String;
        match phase {
            ProgressPhase::Idle => {
                frac = 0.0;
                status_text = "Siap.".into();
                title_text = "Update paket".into();
            }
            ProgressPhase::Prepare => {
                frac = 0.02;
                status_text = "Menyiapkan daftar paket...".into();
                title_text = match op {
                    ProgressOp::Update => "Menyiapkan update",
                    ProgressOp::Install => "Menyiapkan instalasi",
                    ProgressOp::Remove => "Menyiapkan penghapusan",
                }
                .into();
            }
            ProgressPhase::Downloading => {
                let denom = if total > 0 { total as f64 } else { 1.0 };
                frac = 0.5 * (dl_sum / denom);
                if op == ProgressOp::Remove {
                    status_text = format!("Memproses paket... ({total} paket)");
                    title_text = "Menghapus paket".into();
                } else {
                    status_text = format!("Mengunduh paket... ({total} paket)");
                    title_text = "Mengunduh paket".into();
                }
            }
            ProgressPhase::Installing => {
                let denom = if total > 0 { total as f64 } else { 1.0 };
                let partial = installing as f64;
                frac = 0.5 + 0.5 * ((done as f64 + partial * 0.5) / denom);
                let cur = (done + installing).min(total);
                if op == ProgressOp::Remove {
                    status_text = format!("Menghapus paket ({cur}/{total})...");
                    title_text = "Menghapus paket".into();
                } else {
                    status_text = format!("Memasang paket ({cur}/{total})...");
                    title_text = if op == ProgressOp::Install {
                        "Memasang paket".into()
                    } else {
                        "Memasang update".into()
                    };
                }
            }
            ProgressPhase::Done => {
                frac = 1.0;
                status_text = "Selesai.".into();
                title_text = match op {
                    ProgressOp::Update => "Update selesai",
                    ProgressOp::Install => "Instalasi selesai",
                    ProgressOp::Remove => "Penghapusan selesai",
                }
                .into();
            }
            ProgressPhase::Failed => {
                frac = f64::from(prev_percent) / 100.0;
                status_text = "Gagal.".into();
                title_text = match op {
                    ProgressOp::Update => "Update gagal",
                    ProgressOp::Install => "Instalasi gagal",
                    ProgressOp::Remove => "Penghapusan gagal",
                }
                .into();
            }
        }
        let frac = frac.clamp(0.0, 1.0);
        let percent = (frac * 100.0).round() as u8;
        self.data_mut().progress_percent = percent;
        self.progress_bar.set_fraction(frac);
        self.progress_title.set_text(&title_text);
        self.progress_pct.set_text(&format!("{percent}%"));
        self.progress_status.set_text(&status_text);
    }

    fn progress_reset(self: &Rc<Self>, op: ProgressOp) {
        self.clear_progress_items();
        {
            let mut d = self.data_mut();
            d.progress_line.clear();
            d.progress_in_pkg_list = false;
            d.progress_total = 0;
            d.progress_percent = 0;
            d.progress_op = op;
            d.progress_phase = ProgressPhase::Prepare;
        }
    }

    fn progress_begin_single(self: &Rc<Self>, op: ProgressOp, name: &str) {
        self.progress_reset(op);
        let _ = self.ensure_progress_item(name);
        let len = self.data().progress_items.len();
        self.data_mut().progress_total = len;
        self.progress_card.set_visible(true);
        self.progress_update_header();
    }

    fn progress_begin(self: &Rc<Self>, is_aur: bool) {
        self.progress_reset(ProgressOp::Update);
        let names: Vec<String> = {
            let d = self.data();
            if is_aur {
                d.updates_aur.iter().map(|u| u.name.clone()).collect()
            } else {
                d.updates_repo.iter().map(|u| u.name.clone()).collect()
            }
        };
        {
            let mut d = self.data_mut();
            for name in names {
                let important = package_importance(&name);
                d.progress_items.push(ProgressItem {
                    name,
                    important,
                    status: ProgressStatus::Pending,
                    percent: 0,
                    bar: None,
                    state_label: None,
                });
            }
            d.progress_total = d.progress_items.len();
        }
        let len = self.data().progress_items.len();
        for idx in 0..len {
            self.create_progress_row(idx);
        }
        self.progress_card.set_visible(true);
        self.progress_update_header();
    }

    fn progress_finish(self: &Rc<Self>, ok: bool) {
        self.progress_flush_line();
        let op = self.data().progress_op;
        let mut any_finished = false;
        let mut important_names: Vec<String> = Vec::new();
        {
            let mut d = self.data_mut();
            for it in &mut d.progress_items {
                if ok {
                    it.status = ProgressStatus::Done;
                    it.percent = 100;
                    any_finished = true;
                    if it.important != Importance::None && op != ProgressOp::Remove {
                        important_names.push(it.name.clone());
                    }
                } else if it.status != ProgressStatus::Done {
                    it.status = ProgressStatus::Failed;
                } else {
                    any_finished = true;
                }
            }
            if !ok && !any_finished {
                d.progress_percent = 0;
            }
            d.progress_phase = if ok {
                ProgressPhase::Done
            } else {
                ProgressPhase::Failed
            };
            d.progress_in_pkg_list = false;
        }
        for name in important_names {
            self.note_important(&name);
        }
        let len = self.data().progress_items.len();
        for idx in 0..len {
            self.refresh_progress_row(idx);
        }
        self.progress_update_header();
    }

    fn parse_pkg_specs(self: &Rc<Self>, text: &str) {
        for tok in text.split_whitespace() {
            let Some(nm) = pkg_name_from_spec(tok) else {
                continue;
            };
            if nm.is_empty() {
                continue;
            }
            let _ = self.ensure_progress_item(nm);
        }
    }

    fn progress_enter_installing(self: &Rc<Self>) {
        if self.data().progress_phase == ProgressPhase::Installing {
            return;
        }
        let mut changed = Vec::new();
        {
            let mut d = self.data_mut();
            d.progress_phase = ProgressPhase::Installing;
            for (i, it) in d.progress_items.iter_mut().enumerate() {
                if it.status == ProgressStatus::Downloading
                    || it.status == ProgressStatus::Pending
                {
                    it.status = ProgressStatus::Pending;
                    it.percent = 0;
                    changed.push(i);
                }
            }
        }
        for i in changed {
            self.refresh_progress_row(i);
        }
    }

    fn try_parse_install_line(self: &Rc<Self>, line: &str) -> bool {
        let bytes = line.as_bytes();
        if bytes.len() < 4 || bytes[0] != b'(' {
            return false;
        }
        let Some(close) = line.find(')') else {
            return false;
        };
        let inside = line[1..close].trim_matches(' ');
        let Some(slash) = inside.find('/') else {
            return false;
        };
        let cur_s = inside[..slash].trim_matches(' ');
        let tot_s = inside[slash + 1..].trim_matches(' ');
        let Ok(_cur) = cur_s.parse::<usize>() else {
            return false;
        };
        let Ok(tot) = tot_s.parse::<usize>() else {
            return false;
        };
        let mut rest = line[close + 1..].trim_matches(|c| c == ' ' || c == '\t');
        const VERBS: &[&str] = &[
            "upgrading",
            "installing",
            "reinstalling",
            "downgrading",
            "removing",
        ];
        let mut verb_len = 0usize;
        for v in VERBS {
            if rest.starts_with(v)
                && (rest.len() == v.len() || rest.as_bytes()[v.len()] == b' ')
            {
                verb_len = v.len();
                break;
            }
        }
        if verb_len == 0 {
            return false;
        }
        rest = rest[verb_len..].trim_matches(|c| c == ' ' || c == '\t');
        let sp = rest
            .find(|c| c == ' ' || c == '\t')
            .unwrap_or(rest.len());
        let name = &rest[..sp];
        if name.is_empty() {
            return false;
        }
        self.progress_enter_installing();
        {
            let mut d = self.data_mut();
            if tot > 0 && tot > d.progress_total {
                d.progress_total = tot;
            }
        }
        let mut done_idx = Vec::new();
        {
            let mut d = self.data_mut();
            for (i, it) in d.progress_items.iter_mut().enumerate() {
                if it.status == ProgressStatus::Installing {
                    it.status = ProgressStatus::Done;
                    it.percent = 100;
                    done_idx.push(i);
                }
            }
        }
        for i in done_idx {
            self.refresh_progress_row(i);
        }
        let Some(idx) = self.ensure_progress_item(name) else {
            return true;
        };
        {
            let mut d = self.data_mut();
            if let Some(it) = d.progress_items.get_mut(idx) {
                it.status = ProgressStatus::Installing;
                it.percent = 50;
            }
        }
        if self.data().progress_op != ProgressOp::Remove {
            self.note_important(name);
        }
        self.refresh_progress_row(idx);
        self.progress_update_header();
        true
    }

    fn try_parse_download_line(self: &Rc<Self>, line: &str) -> bool {
        if line.len() < 4 {
            return false;
        }
        let Some(pct) = trailing_percent(line) else {
            return false;
        };
        let Some(sp) = line.find(|c| c == ' ' || c == '\t') else {
            return false;
        };
        let token = &line[..sp];
        if token.len() < 3 || token.contains(':') {
            return false;
        }
        let mut idx: Option<usize> = None;
        {
            let d = self.data();
            for (i, it) in d.progress_items.iter().enumerate() {
                if token.len() > it.name.len()
                    && token.starts_with(&it.name)
                    && token.as_bytes()[it.name.len()] == b'-'
                {
                    idx = Some(i);
                    break;
                }
            }
        }
        if idx.is_none() {
            let Some(nm) = pkg_name_from_spec(token) else {
                return false;
            };
            if nm.is_empty() {
                return false;
            }
            idx = self.ensure_progress_item(nm);
        }
        let Some(i) = idx else {
            return false;
        };
        {
            let mut d = self.data_mut();
            if d.progress_phase == ProgressPhase::Prepare {
                d.progress_phase = ProgressPhase::Downloading;
            }
            let Some(it) = d.progress_items.get_mut(i) else {
                return false;
            };
            if it.status != ProgressStatus::Done {
                it.status = ProgressStatus::Downloading;
                if pct > it.percent {
                    it.percent = pct;
                }
                if pct >= 100 {
                    it.percent = 100;
                }
            }
        }
        self.refresh_progress_row(i);
        self.progress_update_header();
        true
    }

    fn handle_progress_line(self: &Rc<Self>, raw_line: &[u8]) {
        let mut clean: Vec<u8> = Vec::with_capacity(raw_line.len());
        let mut i = 0usize;
        while i < raw_line.len() && clean.len() < 1023 {
            if raw_line[i] == 0x1b {
                i += 1;
                if i < raw_line.len() && raw_line[i] == b'[' {
                    i += 1;
                    while i < raw_line.len() && !(raw_line[i] >= b'@' && raw_line[i] <= b'~') {
                        i += 1;
                    }
                    if i < raw_line.len() {
                        i += 1;
                    }
                }
                continue;
            }
            clean.push(raw_line[i]);
            i += 1;
        }
        let lossy = String::from_utf8_lossy(&clean);
        let line = lossy.trim_matches(|c: char| matches!(c, ' ' | '\t' | '\r' | '\n'));
        if line.is_empty() {
            self.data_mut().progress_in_pkg_list = false;
            return;
        }
        if self.try_parse_install_line(line) {
            self.data_mut().progress_in_pkg_list = false;
            return;
        }
        if line.starts_with("Packages (") {
            if let Some(close) = line.find(')') {
                let cnt_s = line["Packages (".len()..close].trim_matches(' ');
                if let Ok(n) = cnt_s.parse::<usize>() {
                    let mut d = self.data_mut();
                    if n > d.progress_total {
                        d.progress_total = n;
                    }
                }
                self.parse_pkg_specs(&line[close + 1..]);
                self.data_mut().progress_in_pkg_list = true;
                self.progress_update_header();
            }
            return;
        }
        if line.contains("Retrieving packages") {
            {
                let mut d = self.data_mut();
                d.progress_phase = ProgressPhase::Downloading;
                d.progress_in_pkg_list = false;
            }
            self.progress_update_header();
            return;
        }
        if line.contains("Processing package changes") {
            self.progress_enter_installing();
            self.data_mut().progress_in_pkg_list = false;
            self.progress_update_header();
            return;
        }
        if line.contains("Running post-transaction hooks") {
            self.progress_status
                .set_text("Menjalankan post-transaction hooks...");
            self.data_mut().progress_in_pkg_list = false;
            return;
        }
        if self.data().progress_in_pkg_list {
            if line.contains(':') || line.starts_with("::") {
                self.data_mut().progress_in_pkg_list = false;
            } else {
                self.parse_pkg_specs(line);
                return;
            }
        }
        let _ = self.try_parse_download_line(line);
    }

    fn progress_feed(self: &Rc<Self>, chunk: &[u8]) {
        let mut d = self.data_mut();
        // Handle line per line tanpa meminjam data selama handle_progress_line.
        let mut lines: Vec<Vec<u8>> = Vec::new();
        for &ch in chunk {
            if ch == b'\n' || ch == b'\r' {
                if !d.progress_line.is_empty() {
                    lines.push(std::mem::take(&mut d.progress_line));
                } else {
                    d.progress_line.clear();
                }
            } else if d.progress_line.len() < 2048 {
                d.progress_line.push(ch);
            }
        }
        drop(d);
        for line in lines {
            self.handle_progress_line(&line);
        }
    }

    fn progress_flush_line(self: &Rc<Self>) {
        let line = {
            let mut d = self.data_mut();
            if d.progress_line.is_empty() {
                return;
            }
            std::mem::take(&mut d.progress_line)
        };
        self.handle_progress_line(&line);
    }
}

fn pkg_name_from_spec(spec: &str) -> Option<&str> {
    let b = spec.as_bytes();
    let mut dashes = 0usize;
    let mut i = b.len();
    while i > 0 {
        i -= 1;
        if b[i] == b'-' {
            dashes += 1;
            if dashes == 3 {
                return Some(&spec[..i]);
            }
        }
    }
    None
}

fn trailing_percent(line: &str) -> Option<u8> {
    let pct_pos = line.rfind('%')?;
    if pct_pos == 0 {
        return None;
    }
    let b = line.as_bytes();
    let mut start = pct_pos;
    while start > 0 {
        let ch = b[start - 1];
        if ch.is_ascii_digit() || ch == b'.' {
            start -= 1;
        } else {
            break;
        }
    }
    if start == pct_pos {
        return None;
    }
    let num = line[start..pct_pos].parse::<f64>().ok()?;
    if !(num >= 0.0) {
        return None;
    }
    let clamped = num.min(100.0);
    Some(clamped.round() as u8)
}

fn setup_askpass_env() {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let path = dir.join("ryumart-askpass");
            use std::os::unix::fs::PermissionsExt;
            let ok = std::fs::metadata(&path)
                .map(|m| m.is_file() && (m.permissions().mode() & 0o111) != 0)
                .unwrap_or(false);
            if ok {
                std::env::set_var("SUDO_ASKPASS", &path);
                return;
            }
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            std::env::set_var(
                "SUDO_ASKPASS",
                format!("{home}/.local/bin/ryumart-askpass"),
            );
            return;
        }
    }
    std::env::set_var("SUDO_ASKPASS", "/usr/local/bin/ryumart-askpass");
}

struct StartConfig {
    page: Option<Page>,
    query: Option<String>,
}

fn parse_cli() -> StartConfig {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut start_page = None;
    let mut start_query = None;
    let mut i = 0usize;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--page" && i + 1 < args.len() {
            i += 1;
            let val = args[i].as_str();
            start_page = match val {
                "catalog" | "katalog" => Some(Page::Catalog),
                "aur" => Some(Page::Aur),
                "installed" | "terpasang" => Some(Page::Installed),
                "instalasi" | "install" => Some(Page::Instalasi),
                "updates" | "update" => Some(Page::Updates),
                "log" | "aktivitas" => Some(Page::Log),
                "about" | "tentang" => Some(Page::About),
                _ => start_page,
            };
        } else if arg == "--query" && i + 1 < args.len() {
            i += 1;
            start_query = Some(args[i].clone());
        }
        i += 1;
    }
    StartConfig {
        page: start_page,
        query: start_query,
    }
}

fn install_css(win: &gtk::ApplicationWindow) {
    let provider = gtk::CssProvider::new();
    provider.load_from_data(CSS);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
    let _ = win;
}

fn build_ui(application: &gtk::Application, cfg: &StartConfig) {
    let win = gtk::ApplicationWindow::new(application);
    win.set_title(Some("RyuMart"));
    win.set_default_size(1120, 760);
    win.set_icon_name(Some("ryumart"));
    install_css(&win);

    let root = make_box(gtk::Orientation::Horizontal, 0, Some("root"));
    win.set_child(Some(&root));

    // Sidebar
    let sidebar = make_box(gtk::Orientation::Vertical, 4, Some("sidebar"));
    sidebar.set_size_request(245, -1);
    let brand = make_label("RyuMart", Some("brand"));
    brand.set_xalign(0.0);
    sidebar.append(&brand);
    let brand_sub = make_label(
        if backend::is_void() {
            "Toko aplikasi Void (xbps)"
        } else {
            "Toko aplikasi Arch"
        },
        Some("brand-sub"),
    );
    brand_sub.set_xalign(0.0);
    sidebar.append(&brand_sub);

    let nav_names = [
        "Katalog",
        "AUR",
        "Terpasang",
        "Instalasi",
        "Update",
        "Aktivitas",
        "Tentang",
    ];
    let mut nav_buttons: Vec<gtk::Button> = Vec::with_capacity(PAGE_COUNT);
    for nm in nav_names {
        let b = make_button(nm, Some("nav-btn"));
        b.set_halign(gtk::Align::Fill);
        sidebar.append(&b);
        nav_buttons.push(b);
    }
    nav_buttons[0].add_css_class("active");

    let spacer = make_box(gtk::Orientation::Vertical, 0, None);
    spacer.set_vexpand(true);
    sidebar.append(&spacer);
    let sep = make_box(gtk::Orientation::Vertical, 0, Some("sidebar-sep"));
    sep.set_size_request(-1, 1);
    sidebar.append(&sep);
    let counts_label = make_label("Terpasang: -   ·   Update: -", Some("counts"));
    counts_label.set_xalign(0.0);
    counts_label.set_wrap(true);
    sidebar.append(&counts_label);
    let foot = make_label(
        if backend::is_void() {
            "Repo resmi xbps · Tanpa Flatpak"
        } else {
            "Repo resmi + AUR · Tanpa Flatpak"
        },
        Some("side-foot"),
    );
    foot.set_xalign(0.0);
    foot.set_wrap(true);
    sidebar.append(&foot);
    root.append(&sidebar);

    // Content
    let content = make_box(gtk::Orientation::Vertical, 0, Some("content-area"));
    content.set_hexpand(true);
    root.append(&content);

    let topbar = make_box(gtk::Orientation::Horizontal, 8, Some("topbar"));
    let search_entry = gtk::SearchEntry::new();
    search_entry.set_placeholder_text(Some(if backend::is_void() {
        "Cari paket di repo resmi Void (xbps)..."
    } else {
        "Cari paket di repo resmi atau AUR..."
    }));
    search_entry.set_hexpand(true);
    topbar.append(&search_entry);
    let refresh_btn = make_button("Muat Ulang", None);
    topbar.append(&refresh_btn);
    let update_all_btn = make_button("Update Semua", Some("suggested-action"));
    update_all_btn.set_sensitive(false);
    topbar.append(&update_all_btn);
    content.append(&topbar);

    let notice_bar = make_box(gtk::Orientation::Horizontal, 0, Some("notice"));
    let notice_label = make_label("", None);
    notice_label.set_xalign(0.0);
    notice_label.set_wrap(true);
    notice_label.set_hexpand(true);
    notice_bar.append(&notice_label);
    notice_bar.set_visible(false);
    content.append(&notice_bar);

    let progress_card = make_box(gtk::Orientation::Vertical, 8, Some("progress-card"));
    let progress_head = make_box(gtk::Orientation::Horizontal, 8, None);
    let progress_title = make_label("Update paket", Some("progress-title"));
    progress_title.set_xalign(0.0);
    progress_title.set_hexpand(true);
    let progress_pct = make_label("0%", Some("progress-pct"));
    progress_head.append(&progress_title);
    progress_head.append(&progress_pct);
    progress_card.append(&progress_head);
    let progress_bar = gtk::ProgressBar::new();
    progress_bar.add_css_class("progress-item");
    progress_bar.set_show_text(false);
    progress_bar.set_hexpand(true);
    progress_card.append(&progress_bar);
    let progress_status = make_label("Siap.", Some("progress-status"));
    progress_status.set_xalign(0.0);
    progress_card.append(&progress_status);
    let progress_scroll = gtk::ScrolledWindow::new();
    progress_scroll.add_css_class("progress-scroll");
    progress_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    progress_scroll.set_propagate_natural_height(true);
    progress_scroll.set_max_content_height(190);
    progress_card.append(&progress_scroll);
    let progress_list = make_box(gtk::Orientation::Vertical, 4, Some("progress-list"));
    progress_scroll.set_child(Some(&progress_list));
    progress_card.set_visible(false);
    content.append(&progress_card);

    let head = make_box(gtk::Orientation::Vertical, 2, Some("page-head"));
    let page_title = make_label("Katalog Repo Resmi", Some("page-title"));
    page_title.set_xalign(0.0);
    let page_subtitle = make_label("", Some("page-sub"));
    page_subtitle.set_xalign(0.0);
    page_subtitle.set_wrap(true);
    head.append(&page_title);
    head.append(&page_subtitle);
    content.append(&head);

    // Category chips
    let chips_flow = gtk::FlowBox::new();
    chips_flow.add_css_class("chips-flow");
    chips_flow.set_selection_mode(gtk::SelectionMode::None);
    chips_flow.set_homogeneous(false);
    chips_flow.set_min_children_per_line(1);
    chips_flow.set_max_children_per_line(CATEGORIES.len() as u32);
    chips_flow.set_row_spacing(6);
    chips_flow.set_column_spacing(6);
    let mut chip_buttons: Vec<gtk::Button> = Vec::with_capacity(CATEGORIES.len());
    for cat in CATEGORIES {
        let btn = make_button(parsers::category_label(cat), Some("chip"));
        if cat == Category::All {
            btn.add_css_class("active");
        }
        chips_flow.insert(&btn, -1);
        chip_buttons.push(btn);
    }
    content.append(&chips_flow);

    // Package list scroll
    let list_scroll = gtk::ScrolledWindow::new();
    list_scroll.add_css_class("rows-scroll");
    list_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    list_scroll.set_vexpand(true);
    list_scroll.set_hexpand(true);
    content.append(&list_scroll);

    let status_label = make_label("Siap", Some("status"));
    status_label.set_xalign(0.0);
    status_label.set_ellipsize(pango::EllipsizeMode::End);
    content.append(&status_label);

    let app = Rc::new(App {
        window: win.clone(),
        nav_buttons,
        search_entry: search_entry.clone(),
        refresh_btn: refresh_btn.clone(),
        update_all_btn: update_all_btn.clone(),
        counts_label,
        notice_bar,
        notice_label,
        progress_card,
        progress_title,
        progress_pct,
        progress_bar,
        progress_status,
        progress_list,
        page_title,
        page_subtitle,
        chips_flow,
        chip_buttons,
        list_scroll,
        status_label,
        data: RefCell::new(Data::new()),
    });
    APP.with(|cell| *cell.borrow_mut() = Some(Rc::clone(&app)));

    // Signals
    {
        let app2 = Rc::clone(&app);
        win.connect_close_request(move |_| app2.on_main_close());
    }
    {
        let app2 = Rc::clone(&app);
        search_entry.connect_search_changed(move |entry| {
            let text = entry.text().to_string();
            app2.on_search_changed(&text);
        });
    }
    {
        let app2 = Rc::clone(&app);
        refresh_btn.connect_clicked(move |_| app2.on_refresh_clicked());
    }
    {
        let app2 = Rc::clone(&app);
        update_all_btn.connect_clicked(move |_| app2.on_update_all_clicked());
    }
    for (i, btn) in app.nav_buttons.iter().enumerate() {
        let app2 = Rc::clone(&app);
        let page = match i {
            0 => Page::Catalog,
            1 => Page::Aur,
            2 => Page::Installed,
            3 => Page::Instalasi,
            4 => Page::Updates,
            5 => Page::Log,
            _ => Page::About,
        };
        btn.connect_clicked(move |_| app2.on_nav_clicked(page));
    }
    for (i, chip) in app.chip_buttons.iter().enumerate() {
        let app2 = Rc::clone(&app);
        let cat = CATEGORIES[i];
        chip.connect_clicked(move |_| app2.on_chip_clicked(cat));
    }

    win.present();
    if let Some(q) = &cfg.query {
        if !q.is_empty() {
            let clipped = if q.len() > 255 {
                let mut end = 255;
                while end > 0 && !q.is_char_boundary(end) {
                    end -= 1;
                }
                &q[..end]
            } else {
                q.as_str()
            };
            app.search_entry.set_text(clipped);
        }
    }
    app.start_refresh();
    if let Some(pg) = cfg.page {
        app.switch_page(pg);
    }
    app.search_entry.grab_focus();
}

fn main() {
    setup_askpass_env();
    let cfg = parse_cli();
    let application = gtk::Application::builder()
        .application_id("id.topi.RyuMart")
        .build();
    let cfg_for_activate = StartConfig {
        page: cfg.page,
        query: cfg.query.clone(),
    };
    application.connect_activate(move |app| {
        let existing = APP.with(|cell| cell.borrow().as_ref().cloned());
        if let Some(existing) = existing {
            existing.window.present();
            return;
        }
        build_ui(app, &cfg_for_activate);
    });
    let _ = application.run_with_args(&["ryumart"]);
}
