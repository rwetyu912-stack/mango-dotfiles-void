// Monitor sistem Ryusupa — data dari /proc, /etc/passwd, dan journalctl.
// Data dari /proc + /etc/passwd, log sistem via journalctl di background thread.

use eframe::egui;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::process::Command as SysCommand;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
    fn setpriority(which: i32, who: i32, prio: i32) -> i32;
}

const PRIO_PROCESS: i32 = 0;
const PAGE_KB: f64 = 4096.0 / 1024.0;
const MAX_LOG: usize = 100;
const MAX_CORE_HIST: usize = 60;

// ------------------------------------------------------------------ data ----

#[derive(Clone, Copy)]
struct CpuSnap {
    active: u64,
    total: u64,
}

#[derive(Clone)]
struct ProcInfo {
    pid: i32,
    user: String,
    state: char,
    nice: i32,
    ticks: u64,
    rss: u64,
    cmd: String,
    cpu: f64,
    mem: f64,
}

struct Snapshot {
    ncpu: usize,
    total_pct: f64,
    core_pct: Vec<f64>,
    mem_total: u64,
    mem_avail: u64,
    swap_total: u64,
    swap_free: u64,
    uptime: f64,
    load: [f64; 3],
    // Byte/detik (disk & jaringan) — dihitung dari selisih counter /proc.
    io_read: f64,
    io_write: f64,
    net_rx: f64,
    net_tx: f64,
    disk_used: u64,
    disk_total: u64,
    procs: Vec<ProcInfo>,
}

struct Prev {
    cpu: Vec<CpuSnap>,
    ticks: HashMap<i32, u64>,
    at: Instant,
    io: (u64, u64),
    net: (u64, u64),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Cpu,
    Mem,
    Pid,
    Name,
}

impl Sort {
    fn label(self) -> &'static str {
        match self {
            Sort::Cpu => "CPU%",
            Sort::Mem => "MEM",
            Sort::Pid => "PID",
            Sort::Name => "COMMAND",
        }
    }

    fn default_desc(self) -> bool {
        matches!(self, Sort::Cpu | Sort::Mem)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum View {
    Processes,
    Overview,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Level {
    Info,
    Warn,
    Err,
}

impl Level {
    fn label(self) -> &'static str {
        match self {
            Level::Info => "INFO",
            Level::Warn => "WARN",
            Level::Err => "ERR",
        }
    }
    fn color(self) -> egui::Color32 {
        match self {
            Level::Info => C_MUTED,
            Level::Warn => C_YELLOW,
            Level::Err => C_RED,
        }
    }
}

#[derive(Clone)]
struct LogEntry {
    time: String,
    level: Level,
    msg: String,
}

struct LogBuf {
    entries: VecDeque<LogEntry>,
}

impl LogBuf {
    fn new() -> Self {
        Self {
            entries: VecDeque::with_capacity(MAX_LOG),
        }
    }
    fn push(&mut self, level: Level, msg: impl Into<String>) {
        if self.entries.len() >= MAX_LOG {
            self.entries.pop_front();
        }
        self.entries.push_back(LogEntry {
            time: now_hms(),
            level,
            msg: msg.into(),
        });
    }
}

fn now_hms() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        % 86400;
    format!("{:02}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60)
}

fn kv(data: &str, key: &str) -> u64 {
    for line in data.lines() {
        if let Some(rest) = line.strip_prefix(key) {
            return rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
        }
    }
    0
}

fn parse_cpu(data: &str) -> Vec<CpuSnap> {
    let mut v = Vec::new();
    for line in data.lines() {
        if !line.starts_with("cpu") {
            continue;
        }
        let mut it = line.split_whitespace();
        if it.next().is_none() {
            continue;
        }
        let mut n = [0u64; 8];
        for slot in n.iter_mut() {
            match it.next().and_then(|x| x.parse::<u64>().ok()) {
                Some(x) => *slot = x,
                None => break,
            }
        }
        let idle = n[3].saturating_add(n[4]);
        let total = n.iter().fold(0u64, |a, x| a.saturating_add(*x));
        v.push(CpuSnap {
            active: total.saturating_sub(idle),
            total,
        });
    }
    v
}

fn users_map() -> HashMap<u32, String> {
    let mut m = HashMap::new();
    if let Ok(s) = fs::read_to_string("/etc/passwd") {
        for line in s.lines() {
            let mut p = line.split(':');
            let name = p.next();
            let _ = p.next();
            let uid = p.next();
            if let (Some(n), Some(u)) = (name, uid) {
                if let Ok(id) = u.parse::<u32>() {
                    m.insert(id, n.to_string());
                }
            }
        }
    }
    m
}

fn sanitize(s: &str) -> String {
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

fn collect_procs(users: &HashMap<u32, String>) -> Vec<ProcInfo> {
    let mut v = Vec::new();
    let rd = match fs::read_dir("/proc") {
        Ok(r) => r,
        Err(_) => return v,
    };
    for entry in rd.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let pid: i32 = match name.parse() {
            Ok(p) => p,
            Err(_) => continue,
        };
        let base = format!("/proc/{}", pid);
        let stat = match fs::read_to_string(format!("{}/stat", base)) {
            Ok(s) => s,
            Err(_) => continue,
        };
        let open = match stat.find('(') {
            Some(i) => i + 1,
            None => continue,
        };
        let close = match stat.rfind(')') {
            Some(i) if i >= open => i,
            _ => continue,
        };
        let comm = sanitize(&stat[open..close]);
        let f: Vec<&str> = stat[close + 1..].split_whitespace().collect();
        if f.len() < 22 {
            continue;
        }
        let state = f[0].chars().next().unwrap_or('?');
        let utime = f[11].parse::<u64>().unwrap_or(0);
        let stime = f[12].parse::<u64>().unwrap_or(0);
        let nice = f[16].parse::<i32>().unwrap_or(0);
        let rss = f[21].parse::<u64>().unwrap_or(0);
        let uid = fs::metadata(&base).map(|m| m.uid()).unwrap_or(0);
        let user = users.get(&uid).cloned().unwrap_or_else(|| uid.to_string());

        let raw = fs::read(format!("{}/cmdline", base)).unwrap_or_default();
        let lossy = String::from_utf8_lossy(&raw);
        let parts: Vec<&str> = lossy.split('\0').filter(|x| !x.is_empty()).collect();
        let cmd = if parts.is_empty() {
            format!("[{}]", comm)
        } else {
            sanitize(&parts.join(" "))
        };

        v.push(ProcInfo {
            pid,
            user,
            state,
            nice,
            ticks: utime.saturating_add(stime),
            rss,
            cmd,
            cpu: 0.0,
            mem: 0.0,
        });
    }
    v
}

fn sample(prev: &mut Prev, users: &HashMap<u32, String>) -> Snapshot {
    let stat = fs::read_to_string("/proc/stat").unwrap_or_default();
    let cpu_now = parse_cpu(&stat);

    let total = cpu_now.first().map(|c| c.total).unwrap_or(0);
    let active = cpu_now.first().map(|c| c.active).unwrap_or(0);
    let old_total = prev.cpu.first().map(|c| c.total).unwrap_or(0);
    let old_active = prev.cpu.first().map(|c| c.active).unwrap_or(0);
    let d_total = total.saturating_sub(old_total);
    let d_active = active.saturating_sub(old_active);
    let total_pct = if d_total > 0 {
        (d_active as f64 / d_total as f64) * 100.0
    } else {
        0.0
    };

    let ncpu = cpu_now.len().saturating_sub(1).max(1);
    let mut core_pct = Vec::with_capacity(ncpu);
    for (i, c) in cpu_now.iter().enumerate().skip(1) {
        if let Some(o) = prev.cpu.get(i) {
            let dt = c.total.saturating_sub(o.total);
            let da = c.active.saturating_sub(o.active);
            core_pct.push(if dt > 0 {
                (da as f64 / dt as f64) * 100.0
            } else {
                0.0
            });
        } else {
            core_pct.push(0.0);
        }
    }

    let mem = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let mem_total = kv(&mem, "MemTotal:");
    let mem_avail = kv(&mem, "MemAvailable:");
    let swap_total = kv(&mem, "SwapTotal:");
    let swap_free = kv(&mem, "SwapFree:");

    let mut procs = collect_procs(users);
    let mut ticks_now = HashMap::with_capacity(procs.len());
    for p in procs.iter_mut() {
        ticks_now.insert(p.pid, p.ticks);
        let old = prev.ticks.get(&p.pid).copied().unwrap_or(p.ticks);
        let d = p.ticks.saturating_sub(old);
        p.cpu = if d_total > 0 {
            (d as f64 / d_total as f64) * 100.0 * ncpu as f64
        } else {
            0.0
        };
        p.mem = if mem_total > 0 {
            p.rss as f64 * PAGE_KB / mem_total as f64 * 100.0
        } else {
            0.0
        };
    }
    prev.cpu = cpu_now;
    prev.ticks = ticks_now;

    let uptime = fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next().and_then(|x| x.parse().ok()))
        .unwrap_or(0.0);
    let la = fs::read_to_string("/proc/loadavg").unwrap_or_default();
    let lv: Vec<f64> = la
        .split_whitespace()
        .take(3)
        .filter_map(|x| x.parse().ok())
        .collect();
    let load = [
        lv.first().copied().unwrap_or(0.0),
        lv.get(1).copied().unwrap_or(0.0),
        lv.get(2).copied().unwrap_or(0.0),
    ];

    // Disk I/O: /proc/diskstats kolom sectors read[5] & written[9] (512 B).
    let mut sectors_r = 0u64;
    let mut sectors_w = 0u64;
    for line in fs::read_to_string("/proc/diskstats").unwrap_or_default().lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() > 9 && !f[2].starts_with("loop") && !f[2].starts_with("ram") {
            sectors_r += f[5].parse().unwrap_or(0);
            sectors_w += f[9].parse().unwrap_or(0);
        }
    }
    let io_now = (sectors_r * 512, sectors_w * 512);

    // Trafik jaringan: /proc/net/dev, rx[0] & tx[8], tanpa loopback.
    let mut net_r = 0u64;
    let mut net_t = 0u64;
    for line in fs::read_to_string("/proc/net/dev").unwrap_or_default().lines().skip(2) {
        if let Some((name, data)) = line.split_once(':') {
            if name.trim() == "lo" { continue; }
            let f: Vec<&str> = data.split_whitespace().collect();
            if f.len() > 8 {
                net_r += f[0].parse().unwrap_or(0);
                net_t += f[8].parse().unwrap_or(0);
            }
        }
    }
    let net_now = (net_r, net_t);

    let now = Instant::now();
    let secs = now.duration_since(prev.at).as_secs_f64().max(0.001);
    let rate = |cur: u64, old: u64| (cur.saturating_sub(old)) as f64 / secs;
    let io_read = rate(io_now.0, prev.io.0);
    let io_write = rate(io_now.1, prev.io.1);
    let net_rx = rate(net_now.0, prev.net.0);
    let net_tx = rate(net_now.1, prev.net.1);
    prev.at = now;
    prev.io = io_now;
    prev.net = net_now;
    let (disk_used, disk_total) = crate::system::disk_usage("/").unwrap_or((0, 0));

    Snapshot {
        ncpu,
        total_pct,
        core_pct,
        mem_total,
        mem_avail,
        swap_total,
        swap_free,
        uptime,
        load,
        io_read,
        io_write,
        net_rx,
        net_tx,
        disk_used,
        disk_total,
        procs,
    }
}

fn sort_procs(procs: &mut [ProcInfo], s: Sort, ncpu: usize, solaris: bool, desc: bool) {
    let div = if solaris { ncpu.max(1) as f64 } else { 1.0 };
    match s {
        Sort::Cpu => procs.sort_by(|a, b| {
            (b.cpu / div)
                .total_cmp(&(a.cpu / div))
                .then_with(|| b.ticks.cmp(&a.ticks))
                .then_with(|| a.pid.cmp(&b.pid))
        }),
        Sort::Mem => procs.sort_by(|a, b| {
            b.mem.total_cmp(&a.mem)
                .then_with(|| b.rss.cmp(&a.rss))
                .then_with(|| a.pid.cmp(&b.pid))
        }),
        Sort::Pid => procs.sort_by(|a, b| a.pid.cmp(&b.pid)),
        Sort::Name => procs.sort_by(|a, b| a.cmd.cmp(&b.cmd).then_with(|| a.pid.cmp(&b.pid))),
    }
    if desc != s.default_desc() {
        procs.reverse();
    }
}

fn human_uptime(sec: f64) -> String {
    let t = if sec.is_finite() && sec > 0.0 { sec as u64 } else { 0 };
    let d = t / 86400;
    let h = (t % 86400) / 3600;
    let m = (t % 3600) / 60;
    let ss = t % 60;
    if d > 0 {
        format!("{}d {:02}h {:02}m", d, h, m)
    } else if h > 0 {
        format!("{}h {:02}m", h, m)
    } else {
        format!("{}m {:02}s", m, ss)
    }
}

fn fmt_rate(bps: f64) -> String {
    if bps < 1024.0 {
        format!("{:.0} B/s", bps)
    } else if bps < 1048576.0 {
        format!("{:.1} KiB/s", bps / 1024.0)
    } else {
        format!("{:.2} MiB/s", bps / 1048576.0)
    }
}

fn fmt_mem(kb: u64) -> String {
    if kb >= 1048576 {
        format!("{:.2} GiB", kb as f64 / 1048576.0)
    } else if kb >= 1024 {
        let mib = kb as f64 / 1024.0;
        if mib >= 100.0 {
            format!("{:.0} MiB", mib)
        } else {
            format!("{:.1} MiB", mib)
        }
    } else {
        format!("{} KiB", kb)
    }
}

fn proc_mem_kb(p: &ProcInfo) -> u64 {
    (p.rss as f64 * PAGE_KB).round() as u64
}

fn trunc_ellipsis(s: &str, max: usize) -> String {
    if max == 0 {
        return String::new();
    }
    if s.chars().count() <= max {
        return s.to_string();
    }
    if max <= 3 {
        return ".".repeat(max);
    }
    let head: String = s.chars().take(max - 3).collect();
    format!("{}...", head)
}

fn short_cmd(s: &str) -> String {
    let first = s.split_whitespace().next().unwrap_or("");
    trunc_ellipsis(first, 18)
}

fn pct_color(p: f64) -> egui::Color32 {
    let p = if p.is_finite() { p.clamp(0.0, 100.0) } else { 0.0 };
    if p >= 90.0 {
        C_RED
    } else if p >= 75.0 {
        C_ORANGE
    } else if p >= 50.0 {
        C_YELLOW
    } else {
        C_GREEN
    }
}

fn state_color(state: char) -> egui::Color32 {
    match state {
        'R' => C_GREEN,
        'S' => C_BLUE,
        'D' => C_PURPLE,
        'T' => C_ORANGE,
        'Z' => C_RED,
        'I' => C_DIM,
        _ => C_MUTED,
    }
}

fn frac(p: f64) -> f32 {
    let p = if p.is_finite() { p.clamp(0.0, 100.0) } else { 0.0 };
    (p / 100.0) as f32
}

fn spawn_syslog() -> Receiver<String> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut last = String::new();
        loop {
            std::thread::sleep(Duration::from_secs(4));
            let out = SysCommand::new("journalctl")
                .args(["-n", "20", "--no-pager", "-p", "warning..err"])
                .output();
            let Ok(out) = out else { continue };
            if !out.status.success() {
                continue;
            }
            let text = String::from_utf8_lossy(&out.stdout);
            let lines: Vec<String> = text.lines().map(|s| s.to_string()).collect();
            let fresh: Vec<String> = if last.is_empty() {
                lines.last().cloned().into_iter().collect()
            } else {
                match lines.iter().position(|l| l == &last) {
                    Some(i) => lines.iter().skip(i + 1).cloned().collect(),
                    None => lines.last().cloned().into_iter().collect(),
                }
            };
            for line in fresh {
                if line.trim().is_empty() {
                    continue;
                }
                if tx.send(line.clone()).is_err() {
                    break;
                }
                last = line;
            }
        }
    });
    rx
}

// ------------------------------------------------------------------ theme ----

const C_BG: egui::Color32 = egui::Color32::from_rgb(9, 12, 18);
const C_SURFACE: egui::Color32 = egui::Color32::from_rgb(16, 22, 32);
const C_SURFACE_2: egui::Color32 = egui::Color32::from_rgb(21, 29, 42);
const C_BORDER: egui::Color32 = egui::Color32::from_rgb(28, 38, 54);
const C_BORDER_SOFT: egui::Color32 = egui::Color32::from_rgb(23, 32, 46);
const C_TEXT: egui::Color32 = egui::Color32::from_rgb(230, 237, 243);
const C_MUTED: egui::Color32 = egui::Color32::from_rgb(126, 140, 160);
const C_DIM: egui::Color32 = egui::Color32::from_rgb(78, 92, 112);
const C_ACCENT: egui::Color32 = egui::Color32::from_rgb(94, 234, 212);
const C_ACCENT_DIM: egui::Color32 = egui::Color32::from_rgb(42, 125, 120);
const C_GREEN: egui::Color32 = egui::Color32::from_rgb(74, 222, 128);
const C_YELLOW: egui::Color32 = egui::Color32::from_rgb(251, 191, 36);
const C_ORANGE: egui::Color32 = egui::Color32::from_rgb(251, 146, 60);
const C_RED: egui::Color32 = egui::Color32::from_rgb(248, 113, 113);
const C_PURPLE: egui::Color32 = egui::Color32::from_rgb(167, 139, 250);
const C_BLUE: egui::Color32 = egui::Color32::from_rgb(111, 168, 255);

fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(C_SURFACE)
        .stroke(egui::Stroke::new(1.0, C_BORDER_SOFT))
        .corner_radius(egui::CornerRadius::same(12))
        .inner_margin(egui::Margin::same(14))
}

fn soft_card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(C_SURFACE_2)
        .stroke(egui::Stroke::new(1.0, C_BORDER_SOFT))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(12, 9))
}

fn chip_button(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    let fill = if selected {
        egui::Color32::from_rgba_unmultiplied(94, 234, 212, 28)
    } else {
        C_SURFACE_2
    };
    let stroke = if selected {
        egui::Stroke::new(1.0, C_ACCENT_DIM)
    } else {
        egui::Stroke::new(1.0, C_BORDER)
    };
    let fg = if selected { C_ACCENT } else { C_MUTED };
    ui.add(
        egui::Button::new(
            egui::RichText::new(label)
                .size(11.5)
                .strong()
                .color(fg),
        )
        .fill(fill)
        .stroke(stroke)
        .corner_radius(egui::CornerRadius::same(7)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn action_button(
    ui: &mut egui::Ui,
    label: &str,
    fill: egui::Color32,
    border: egui::Color32,
    fg: egui::Color32,
) -> egui::Response {
    ui.add(
        egui::Button::new(
            egui::RichText::new(label)
                .size(12.0)
                .strong()
                .color(fg),
        )
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, border))
        .corner_radius(egui::CornerRadius::same(8))
        .min_size(egui::vec2(0.0, 30.0)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn page_header(ui: &mut egui::Ui, title: &str, subtitle: &str, right: &str) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(title)
                    .size(27.0)
                    .strong()
                    .color(C_TEXT),
            );
            ui.label(egui::RichText::new(subtitle).size(12.5).color(C_MUTED));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if !right.is_empty() {
                ui.label(
                    egui::RichText::new(right)
                        .size(11.0)
                        .monospace()
                        .color(C_DIM),
                );
            }
        });
    });
}

fn section_header(ui: &mut egui::Ui, title: &str, hint: &str) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(title)
                .size(13.5)
                .strong()
                .color(C_TEXT),
        );
        if !hint.is_empty() {
            ui.label(egui::RichText::new(hint).size(10.5).color(C_DIM));
        }
    });
}

fn state_name(state: char) -> &'static str {
    match state {
        'R' => "Running",
        'S' => "Sleeping",
        'D' => "Disk wait",
        'T' => "Stopped",
        'Z' => "Zombie",
        'I' => "Idle",
        'X' => "Dead",
        _ => "Unknown",
    }
}

fn level_bg(level: Level) -> egui::Color32 {
    match level {
        Level::Info => egui::Color32::from_rgba_unmultiplied(111, 168, 255, 26),
        Level::Warn => egui::Color32::from_rgba_unmultiplied(255, 209, 102, 26),
        Level::Err => egui::Color32::from_rgba_unmultiplied(255, 107, 122, 30),
    }
}

fn stat_card(
    ui: &mut egui::Ui,
    width: f32,
    title: &str,
    value: &str,
    sub: &str,
    progress: f32,
    color: egui::Color32,
) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, 94.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(title)
                            .size(10.5)
                            .strong()
                            .color(C_MUTED),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(value)
                                .size(19.0)
                                .strong()
                                .color(C_TEXT),
                        );
                    });
                });
                ui.add_space(5.0);
                ui.add(
                    egui::ProgressBar::new(progress.clamp(0.0, 1.0))
                        .desired_width(ui.available_width())
                        .desired_height(6.0)
                        .fill(color)
                        .corner_radius(egui::CornerRadius::same(3)),
                );
                ui.add_space(5.0);
                ui.label(egui::RichText::new(sub).size(10.5).color(C_DIM));
            });
        },
    );
}

// -------------------------------------------------------------------- app ----

pub struct Monitor {
    snap: Snapshot,
    prev: Prev,
    users: HashMap<u32, String>,
    last: Instant,
    sort: Sort,
    sort_desc: bool,
    view: View,
    selected_pid: Option<i32>,
    filter: String,
    filter_focused: bool,
    focus_filter: bool,
    status: String,
    confirm_kill: Option<(i32, i32)>, // (pid, signal)
    renice_pid: Option<i32>,
    renice_value: i32,
    show_log: bool,
    solaris: bool,
    refresh_secs: u64, // 0 = pause
    log: LogBuf,
    selected_log: Option<usize>,
    syslog_rx: Receiver<String>,
    load_alert: bool,
    high_cpu_prev: HashSet<i32>,
    show_help: bool,
    core_hist: Vec<VecDeque<f32>>,
}

impl Monitor {
    pub fn new() -> Self {
        let users = users_map();
        let mut prev = Prev {
            cpu: Vec::new(),
            ticks: HashMap::new(),
            at: Instant::now(),
            io: (0, 0),
            net: (0, 0),
        };
        let mut snap = sample(&mut prev, &users);
        sort_procs(&mut snap.procs, Sort::Cpu, snap.ncpu, true, true);
        let mut log = LogBuf::new();
        log.push(Level::Info, "Ryusupa Monitor siap");
        let view = View::Overview;
        let show_log = false;
        let solaris = true;
        let selected_pid = snap.procs.first().map(|p| p.pid);
        let core_hist = snap
            .core_pct
            .iter()
            .map(|p| VecDeque::from([frac(*p)]))
            .collect();
        Self {
            snap,
            prev,
            users,
            last: Instant::now(),
            sort: Sort::Cpu,
            sort_desc: true,
            view,
            selected_pid,
            filter: String::new(),
            filter_focused: false,
            focus_filter: false,
            status: String::from("Siap · pantau sistem real-time"),
            confirm_kill: None,
            renice_pid: None,
            renice_value: 0,
            show_log,
            solaris,
            refresh_secs: 1,
            log,
            selected_log: None,
            syslog_rx: spawn_syslog(),
            load_alert: false,
            high_cpu_prev: HashSet::new(),
            show_help: false,
            core_hist,
        }
    }

    fn shown_cpu(&self, p: &ProcInfo) -> f64 {
        let v = if self.solaris {
            p.cpu / self.snap.ncpu.max(1) as f64
        } else {
            p.cpu
        };
        if v.is_finite() {
            if self.solaris { v.clamp(0.0, 100.0) } else { v.max(0.0) }
        } else {
            0.0
        }
    }

    fn selected_proc(&self) -> Option<&ProcInfo> {
        let pid = self.selected_pid?;
        self.snap.procs.iter().find(|p| p.pid == pid)
    }

    fn ensure_selected_visible(&mut self) {
        let needle = self.filter.trim().to_lowercase();
        let visible = |p: &ProcInfo| {
            needle.is_empty()
                || p.cmd.to_lowercase().contains(&needle)
                || p.user.to_lowercase().contains(&needle)
        };
        if self.selected_pid.is_some_and(|pid| {
            self.snap.procs.iter().any(|p| p.pid == pid && visible(p))
        }) {
            return;
        }
        self.selected_pid = self
            .snap
            .procs
            .iter()
            .find(|p| visible(p))
            .map(|p| p.pid);
    }

    fn resort(&mut self) {
        sort_procs(
            &mut self.snap.procs,
            self.sort,
            self.snap.ncpu,
            self.solaris,
            self.sort_desc,
        );
    }

    fn set_sort(&mut self, s: Sort) {
        self.sort = s;
        self.sort_desc = s.default_desc();
        self.resort();
        self.status = format!(
            "Diurutkan berdasarkan {} {}",
            s.label(),
            if self.sort_desc { "turun" } else { "naik" }
        );
        self.log.push(Level::Info, format!("Sort -> {}", s.label()));
    }

    fn toggle_sort_dir(&mut self) {
        self.sort_desc = !self.sort_desc;
        self.resort();
        self.status = format!(
            "Urutan {} {}",
            self.sort.label(),
            if self.sort_desc { "turun" } else { "naik" }
        );
    }

    fn sort_select(&mut self, s: Sort) {
        if s == self.sort {
            self.toggle_sort_dir();
        } else {
            self.set_sort(s);
        }
    }

    fn open_process(&mut self, pid: i32, sort: Sort) {
        self.view = View::Processes;
        self.sort = sort;
        self.sort_desc = true;
        self.filter.clear();
        self.filter_focused = false;
        self.selected_pid = Some(pid);
        self.resort();
        self.status = format!("PID {} dipilih dari Ringkasan", pid);
    }

    fn set_refresh(&mut self, secs: u64) {
        self.refresh_secs = secs;
        self.status = if secs == 0 {
            String::from("Refresh dijeda")
        } else {
            format!("Refresh setiap {} detik", secs)
        };
    }

    fn toggle_view(&mut self) {
        self.view = match self.view {
            View::Processes => View::Overview,
            View::Overview => View::Processes,
        };
        self.status = format!(
            "Tampilan: {}",
            match self.view {
                View::Processes => "Processes",
                View::Overview => "Overview",
            }
        );
    }

    fn toggle_cpu_mode(&mut self) {
        self.solaris = !self.solaris;
        self.resort();
        self.status = if self.solaris {
            String::from("Mode CPU: Normalized (Solaris) — total dibagi jumlah core")
        } else {
            String::from("Mode CPU: Per-core (Irix) — 100% = satu core penuh")
        };
    }

    fn toggle_log(&mut self) {
        self.show_log = !self.show_log;
        self.status = format!(
            "Panel log {}",
            if self.show_log {
                "ditampilkan"
            } else {
                "disembunyikan"
            }
        );
    }

    fn request_kill(&mut self, sig: i32) {
        if let Some(pid) = self.selected_proc().map(|p| p.pid) {
            self.confirm_kill = Some((pid, sig));
        } else {
            self.status = String::from("Pilih proses dulu sebelum menghentikannya");
        }
    }

    fn do_kill(&mut self, pid: i32, sig: i32) {
        if pid > 1 && pid != std::process::id() as i32 {
            let rc = unsafe { kill(pid, sig) };
            let name = if sig == 9 { "SIGKILL" } else { "SIGTERM" };
            if rc == 0 {
                self.status = format!("{} terkirim ke PID {}", name, pid);
                self.log.push(Level::Warn, format!("{} -> PID {}", name, pid));
            } else {
                self.status = format!("{} gagal untuk PID {}", name, pid);
                self.log.push(Level::Err, format!("{} failed for PID {}", name, pid));
            }
        } else {
            self.status = String::from("Ditolak: PID <= 1 atau proses Ryusupa sendiri");
            self.log.push(Level::Err, "Refused kill: PID <= 1 or self");
        }
        self.confirm_kill = None;
    }

    fn request_renice(&mut self) {
        if let Some((pid, nice)) = self.selected_proc().map(|p| (p.pid, p.nice)) {
            self.renice_pid = Some(pid);
            self.renice_value = nice;
        } else {
            self.status = String::from("Pilih proses dulu sebelum mengubah prioritasnya");
        }
    }

    fn do_renice(&mut self, pid: i32, prio: i32) {
        let prio = prio.clamp(-20, 19);
        if pid > 1 && pid != std::process::id() as i32 {
            let rc = unsafe { setpriority(PRIO_PROCESS, pid, prio) };
            if rc == 0 {
                self.status = format!("nice {} diterapkan ke PID {}", prio, pid);
                self.log.push(Level::Info, format!("renice {} -> PID {}", prio, pid));
            } else {
                self.status = format!(
                    "Renice gagal untuk PID {} (menurunkan nice butuh akses root)",
                    pid
                );
                self.log
                    .push(Level::Err, format!("renice failed for PID {}", pid));
            }
        } else {
            self.status = String::from("Ditolak: PID <= 1 atau proses Ryusupa sendiri");
        }
        self.renice_pid = None;
    }

    fn refresh(&mut self) {
        self.snap = sample(&mut self.prev, &self.users);
        self.resort();
        self.last = Instant::now();
        if self.core_hist.len() != self.snap.core_pct.len() {
            self.core_hist
                .resize_with(self.snap.core_pct.len(), VecDeque::new);
        }
        for (hist, pct) in self.core_hist.iter_mut().zip(self.snap.core_pct.iter()) {
            hist.push_back(frac(*pct));
            while hist.len() > MAX_CORE_HIST {
                hist.pop_front();
            }
        }
        if let Some(pid) = self.selected_pid {
            if !self.snap.procs.iter().any(|p| p.pid == pid) {
                self.selected_pid = None;
            }
        }
        self.ensure_selected_visible();

        // Log internal: lonjakan load
        let load1 = self.snap.load[0];
        if load1 > self.snap.ncpu as f64 && !self.load_alert {
            self.log.push(
                Level::Warn,
                format!("Load {:.2} > {} cores", load1, self.snap.ncpu),
            );
            self.load_alert = true;
        } else if load1 <= self.snap.ncpu as f64 {
            self.load_alert = false;
        }

        // Log internal: proses high-CPU muncul / hilang
        let mut now_high = HashSet::new();
        for p in &self.snap.procs {
            if self.shown_cpu(p) > 50.0 {
                now_high.insert(p.pid);
                if !self.high_cpu_prev.contains(&p.pid) {
                    self.log.push(
                        Level::Info,
                        format!("High-CPU process {} ({})", p.pid, short_cmd(&p.cmd)),
                    );
                }
            }
        }
        for pid in self.high_cpu_prev.iter() {
            if !now_high.contains(pid) {
                self.log.push(Level::Info, format!("Process {} left high-CPU", pid));
            }
        }
        self.high_cpu_prev = now_high;

        // Log sistem dari thread (non-blocking)
        while let Ok(line) = self.syslog_rx.try_recv() {
            let low = line.to_lowercase();
            let level = if low.contains("err") || low.contains("fail") {
                Level::Err
            } else if low.contains("warn") {
                Level::Warn
            } else {
                Level::Info
            };
            self.log.push(level, line.trim().to_string());
        }
    }

    fn state_counts(&self) -> [usize; 5] {
        let mut c = [0usize; 5];
        for p in &self.snap.procs {
            let i = match p.state {
                'R' => 0,
                'S' => 1,
                'D' => 2,
                'Z' => 3,
                'I' => 4,
                'T' => 1,
                _ => 1,
            };
            c[i] += 1;
        }
        c
    }

    fn log_entries_ui(&mut self, ui: &mut egui::Ui, rows: usize, scrollable: bool) {
        let mut clicked = None;
        {
            let entries = &self.log.entries;
            let start = entries.len().saturating_sub(rows);
            let draw = |ui: &mut egui::Ui, clicked: &mut Option<usize>| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (i, e) in entries.iter().enumerate().skip(start) {
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 24.0),
                        egui::Sense::click(),
                    );
                    if resp.hovered() {
                        ui.painter()
                            .rect_filled(rect, egui::CornerRadius::same(5), C_SURFACE_2);
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        *clicked = Some(i);
                    }
                    resp.on_hover_ui(|ui| {
                        ui.set_max_width(520.0);
                        ui.label(
                            egui::RichText::new(&e.msg)
                                .size(11.5)
                                .monospace()
                                .color(C_TEXT),
                        );
                    });
                    let painter = ui.painter();
                    let cy = rect.center().y;
                    painter.text(
                        egui::pos2(rect.left() + 6.0, cy),
                        egui::Align2::LEFT_CENTER,
                        &e.time,
                        egui::FontId::monospace(10.5),
                        C_DIM,
                    );
                    let badge = egui::Rect::from_min_size(
                        egui::pos2(rect.left() + 68.0, cy - 8.0),
                        egui::vec2(40.0, 16.0),
                    );
                    painter.rect_filled(badge, egui::CornerRadius::same(4), level_bg(e.level));
                    painter.text(
                        badge.center(),
                        egui::Align2::CENTER_CENTER,
                        e.level.label(),
                        egui::FontId::proportional(9.0),
                        e.level.color(),
                    );
                    let msg_x = rect.left() + 118.0;
                    let msg_w = (rect.right() - msg_x - 8.0).max(20.0);
                    let max_chars = ((msg_w / 6.5) as usize).max(8);
                    painter.text(
                        egui::pos2(msg_x, cy),
                        egui::Align2::LEFT_CENTER,
                        trunc_ellipsis(&e.msg, max_chars),
                        egui::FontId::proportional(11.5),
                        C_MUTED,
                    );
                }
            };
            if scrollable {
                egui::ScrollArea::vertical()
                    .id_salt("ryusupa_monitor_log_scroll")
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .show(ui, |ui| draw(ui, &mut clicked));
            } else {
                draw(ui, &mut clicked);
            }
        }
        if let Some(i) = clicked {
            self.selected_log = Some(i);
        }
    }

    fn log_panel_ui(&mut self, ui: &mut egui::Ui, log_h: f32) {
        egui::Frame::new()
            .fill(C_SURFACE)
            .stroke(egui::Stroke::new(1.0, C_BORDER_SOFT))
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height((log_h - 20.0).max(48.0));
                section_header(ui, "System Log", "klik baris untuk detail");
                ui.add_space(4.0);
                self.log_entries_ui(ui, MAX_LOG, true);
            });
    }

    fn overview_ui(&mut self, ui: &mut egui::Ui) {
        let avail_h = ui.available_height();
        let log_h = if self.show_log {
            (avail_h * 0.34).clamp(104.0, 170.0)
        } else {
            0.0
        };
        let overview_h = if self.show_log {
            (avail_h - log_h - 8.0).max(120.0)
        } else {
            avail_h.max(120.0)
        };
        let mem_used = self.snap.mem_total.saturating_sub(self.snap.mem_avail);
        let mem_pct = if self.snap.mem_total > 0 {
            mem_used as f64 / self.snap.mem_total as f64 * 100.0
        } else {
            0.0
        };
        let swp_used = self.snap.swap_total.saturating_sub(self.snap.swap_free);
        let swp_pct = if self.snap.swap_total > 0 {
            swp_used as f64 / self.snap.swap_total as f64 * 100.0
        } else {
            0.0
        };

        let mut overview_scroll = egui::ScrollArea::vertical()
            .id_salt("ryusupa_monitor_overview_scroll")
            .auto_shrink([false, false]);
        if self.show_log {
            overview_scroll = overview_scroll.max_height(overview_h);
        }
        overview_scroll
            .show(ui, |ui| {
                ui.add_space(2.0);

                let avail = ui.available_width();
                let gap = 10.0;
                let cols = if avail >= 880.0 {
                    4
                } else if avail >= 400.0 {
                    2
                } else {
                    1
                };
                let card_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).max(160.0);
                let load_frac = (self.snap.load[0] / self.snap.ncpu.max(1) as f64).clamp(0.0, 1.0)
                    as f32;
                let cards: [(&str, String, String, f32, egui::Color32); 4] = [
                    (
                        "CPU USAGE",
                        format!("{:.1}%", self.snap.total_pct),
                        format!("{} threads · load {:.2}", self.snap.ncpu, self.snap.load[0]),
                        frac(self.snap.total_pct),
                        pct_color(self.snap.total_pct),
                    ),
                    (
                        "MEMORY",
                        fmt_mem(mem_used),
                        format!("dari {}", fmt_mem(self.snap.mem_total)),
                        frac(mem_pct),
                        pct_color(mem_pct),
                    ),
                    (
                        "SWAP",
                        fmt_mem(swp_used),
                        if self.snap.swap_total == 0 {
                            String::from("Tidak ada swap aktif")
                        } else {
                            format!("dari {}", fmt_mem(self.snap.swap_total))
                        },
                        frac(swp_pct),
                        pct_color(swp_pct),
                    ),
                    (
                        "UPTIME",
                        human_uptime(self.snap.uptime),
                        format!(
                            "load {:.2} · {:.2} · {:.2}",
                            self.snap.load[0], self.snap.load[1], self.snap.load[2]
                        ),
                        load_frac,
                        C_ACCENT,
                    ),
                ];
                for chunk in cards.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for (title, value, sub, p, col) in chunk {
                            stat_card(ui, card_w, title, value, sub, *p, *col);
                        }
                    });
                    ui.add_space(gap);
                }

                // Disk usage + throughput disk & jaringan (strip padat)
                let disk_pct = if self.snap.disk_total > 0 {
                    self.snap.disk_used as f64 / self.snap.disk_total as f64 * 100.0
                } else {
                    0.0
                };
                let disk_free = self.snap.disk_total.saturating_sub(self.snap.disk_used);
                soft_card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                        ui.label(
                            egui::RichText::new("DISK & NETWORK")
                                .size(9.5)
                                .strong()
                                .color(C_DIM),
                        );
                        ui.add_space(4.0);
                        let items = [
                            (
                                "DISK /",
                                format!(
                                    "{:.0}% · {} free",
                                    disk_pct,
                                    crate::system::human_size(disk_free)
                                ),
                                pct_color(disk_pct),
                            ),
                            ("READ", fmt_rate(self.snap.io_read), C_ACCENT),
                            ("WRITE", fmt_rate(self.snap.io_write), C_ACCENT),
                            ("NET RX", fmt_rate(self.snap.net_rx), C_GREEN),
                            ("NET TX", fmt_rate(self.snap.net_tx), C_GREEN),
                        ];
                        for (idx, (label, value, col)) in items.iter().enumerate() {
                            if idx > 0 {
                                ui.add_space(12.0);
                            }
                            ui.label(
                                egui::RichText::new(*label)
                                    .size(9.5)
                                    .strong()
                                    .color(C_DIM),
                            );
                            ui.label(
                                egui::RichText::new(value)
                                    .size(12.0)
                                    .strong()
                                    .monospace()
                                    .color(*col),
                            );
                        }
                    });
                });
                ui.add_space(gap);

                // CPU cores (graph) + state counts
                let core_pcts = self.snap.core_pct.clone();
                let core_hist = self.core_hist.clone();
                let counts = self.state_counts();
                ui.columns(2, |cols| {
                    card_frame().show(&mut cols[0], |ui| {
                        ui.set_width(ui.available_width());
                        section_header(
                            ui,
                            "CPU Cores",
                            &format!("{} logical cores", core_pcts.len()),
                        );
                        ui.add_space(4.0);
                        let ccols = core_pcts.len().clamp(1, 4);
                        let cgap = 6.0;
                        let avail = ui.available_width();
                        let cw = ((avail - cgap * (ccols as f32 - 1.0)) / ccols as f32)
                            .floor()
                            .max(1.0);
                        for (row_idx, chunk) in core_pcts.chunks(ccols).enumerate() {
                            if row_idx > 0 {
                                ui.add_space(6.0);
                            }
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(cgap, 0.0);
                                for (col_idx, p) in chunk.iter().enumerate() {
                                    let core = row_idx * ccols + col_idx;
                                    core_spark_ui(
                                        ui,
                                        core,
                                        *p,
                                        core_hist.get(core),
                                        cw,
                                    );
                                }
                            });
                        }
                    });
                    card_frame().show(&mut cols[1], |ui| {
                        ui.set_width(ui.available_width());
                        section_header(ui, "Process States", "klik Panduan (F1)");
                        ui.add_space(6.0);
                        let entries = [
                            ("Running", counts[0], state_color('R')),
                            ("Sleeping", counts[1], state_color('S')),
                            ("Disk wait", counts[2], state_color('D')),
                            ("Zombie", counts[3], state_color('Z')),
                            ("Idle", counts[4], state_color('I')),
                        ];
                        ui.columns(2, |scols| {
                            for (idx, (name, n, col)) in entries.iter().enumerate() {
                                let ci = idx % 2;
                                egui::Frame::new()
                                    .fill(C_SURFACE_2)
                                    .corner_radius(egui::CornerRadius::same(7))
                                    .inner_margin(egui::Margin::symmetric(10, 7))
                                    .show(&mut scols[ci], |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            let (r, _) = ui.allocate_exact_size(
                                                egui::vec2(10.0, 10.0),
                                                egui::Sense::hover(),
                                            );
                                            ui.painter().circle_filled(r.center(), 3.0, *col);
                                            ui.label(
                                                egui::RichText::new(*name)
                                                    .size(11.0)
                                                    .color(C_MUTED),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        egui::RichText::new(n.to_string())
                                                            .size(12.5)
                                                            .strong()
                                                            .color(C_TEXT),
                                                    );
                                                },
                                            );
                                        });
                                    });
                                if ci == 1 || idx + 1 == entries.len() {
                                    scols[0].add_space(6.0);
                                    scols[1].add_space(6.0);
                                }
                            }
                        });
                    });
                });
                ui.add_space(gap);

                // Top 5 CPU & MEM
                let mut by_cpu: Vec<&ProcInfo> = self.snap.procs.iter().collect();
                by_cpu.sort_by(|a, b| self.shown_cpu(b).total_cmp(&self.shown_cpu(a)));
                let mut by_mem: Vec<&ProcInfo> = self.snap.procs.iter().collect();
                by_mem.sort_by(|a, b| b.mem.total_cmp(&a.mem));
                let cpu_rows: Vec<(i32, String, String, String, egui::Color32)> = by_cpu
                    .iter()
                    .take(5)
                    .map(|p| {
                        let c = self.shown_cpu(p);
                        (
                            p.pid,
                            p.cmd.clone(),
                            p.user.clone(),
                            format!("{:.1}%", c),
                            pct_color(c),
                        )
                    })
                    .collect();
                let mem_rows: Vec<(i32, String, String, String, egui::Color32)> = by_mem
                    .iter()
                    .take(5)
                    .map(|p| {
                        (
                            p.pid,
                            p.cmd.clone(),
                            p.user.clone(),
                            fmt_mem(proc_mem_kb(p)),
                            pct_color(p.mem),
                        )
                    })
                    .collect();
                let mut goto_cpu = None;
                let mut goto_mem = None;
                ui.columns(2, |cols| {
                    card_frame().show(&mut cols[0], |ui| {
                        ui.set_width(ui.available_width());
                        section_header(ui, "Top 5 CPU", "klik untuk buka proses");
                        ui.add_space(6.0);
                        goto_cpu = top_list_ui(ui, &cpu_rows);
                    });
                    card_frame().show(&mut cols[1], |ui| {
                        ui.set_width(ui.available_width());
                        section_header(ui, "Top 5 Memory", "klik untuk buka proses");
                        ui.add_space(6.0);
                        goto_mem = top_list_ui(ui, &mem_rows);
                    });
                });
                if let Some(pid) = goto_cpu {
                    self.open_process(pid, Sort::Cpu);
                    return;
                }
                if let Some(pid) = goto_mem {
                    self.open_process(pid, Sort::Mem);
                    return;
                }
                ui.add_space(gap);

                // Recent activity / log
                card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    section_header(ui, "Recent Activity", "hover preview · klik detail");
                    ui.add_space(4.0);
                    self.log_entries_ui(ui, 6, false);
                });
            });
        if self.show_log {
            ui.add_space(8.0);
            self.log_panel_ui(ui, log_h);
        }
    }

    fn processes_ui(&mut self, ui: &mut egui::Ui) {
        let needle = self.filter.trim().to_lowercase();
        let visible_count = self
            .snap
            .procs
            .iter()
            .filter(|p| {
                needle.is_empty()
                    || p.cmd.to_lowercase().contains(&needle)
                    || p.user.to_lowercase().contains(&needle)
            })
            .count();

        let mut do_kill = false;
        let mut do_kill9 = false;
        let mut do_renice = false;
        let mut new_sort: Option<Sort> = None;

        egui::Frame::new()
            .fill(C_SURFACE)
            .stroke(egui::Stroke::new(1.0, C_BORDER))
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(12, 9))
            .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("Cari").size(11.5).color(C_MUTED));
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.filter)
                        .hint_text(
                            egui::RichText::new("nama command atau user... (/)").color(C_DIM),
                        )
                        .desired_width(220.0)
                        .margin(egui::Margin::symmetric(9, 5)),
                );
                if self.focus_filter {
                    resp.request_focus();
                    self.filter_focused = true;
                    self.focus_filter = false;
                } else {
                    self.filter_focused = resp.has_focus();
                }
                if resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    resp.surrender_focus();
                    self.filter_focused = false;
                }
                if !self.filter.is_empty()
                    && ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("×").size(14.0).color(C_MUTED),
                            )
                            .frame(false),
                        )
                        .on_hover_text("Hapus filter")
                        .clicked()
                {
                    self.filter.clear();
                    self.filter_focused = false;
                }
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Urutkan").size(11.5).color(C_MUTED));
                for (sort, label, key) in [
                    (Sort::Cpu, "CPU", "C"),
                    (Sort::Mem, "Memory", "M"),
                    (Sort::Pid, "PID", "P"),
                    (Sort::Name, "Command", "N"),
                ] {
                    if chip_button(ui, label, self.sort == sort)
                        .on_hover_text(format!("Shortcut: {}", key))
                        .clicked()
                    {
                        new_sort = Some(sort);
                    }
                }
            });
            ui.add_space(5.0);
            ui.separator();
            ui.add_space(5.0);
            ui.horizontal_wrapped(|ui| {
                if action_button(ui, "Stop (SIGTERM)", C_SURFACE_2, C_BORDER, C_YELLOW)
                    .on_hover_text("Minta proses berhenti dengan baik (X)")
                    .clicked()
                {
                    do_kill = true;
                }
                if action_button(
                    ui,
                    "Force Kill (SIGKILL)",
                    egui::Color32::from_rgba_unmultiplied(255, 107, 122, 26),
                    egui::Color32::from_rgba_unmultiplied(255, 107, 122, 110),
                    C_RED,
                )
                .on_hover_text("Paksa proses berhenti seketika — data belum tersimpan bisa hilang (K)")
                .clicked()
                {
                    do_kill9 = true;
                }
                if action_button(ui, "Renice", C_SURFACE_2, C_BORDER, C_TEXT)
                    .on_hover_text("Ubah prioritas CPU proses (R)")
                    .clicked()
                {
                    do_renice = true;
                }
                ui.label(
                    egui::RichText::new(format!(
                        "{} / {} proses",
                        visible_count,
                        self.snap.procs.len()
                    ))
                    .size(10.0)
                    .monospace()
                    .color(C_DIM),
                );
            });
        });
        self.ensure_selected_visible();
        if let Some(s) = new_sort {
            self.set_sort(s);
        }
        if do_kill {
            self.request_kill(15);
        }
        if do_kill9 {
            self.request_kill(9);
        }
        if do_renice {
            self.request_renice();
        }
        ui.add_space(6.0);

        // Strip proses terpilih
        let selected = self.selected_proc().cloned();
        soft_card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 3.0);
            if let Some(p) = selected {
                let cpu = self.shown_cpu(&p);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new("TERPILIH")
                            .size(9.5)
                            .strong()
                            .color(C_DIM),
                    );
                    ui.label(
                        egui::RichText::new(format!("PID {}", p.pid))
                            .size(12.0)
                            .strong()
                            .monospace()
                            .color(C_ACCENT),
                    );
                    ui.label(
                        egui::RichText::new(&p.user)
                            .size(11.5)
                            .color(C_MUTED),
                    );
                    ui.label(
                        egui::RichText::new(state_name(p.state))
                            .size(11.5)
                            .strong()
                            .color(state_color(p.state)),
                    );
                    ui.label(
                        egui::RichText::new(format!("CPU {:.1}%", cpu))
                            .size(11.5)
                            .monospace()
                            .color(pct_color(cpu)),
                    );
                    ui.label(
                        egui::RichText::new(format!("MEM {}", fmt_mem(proc_mem_kb(&p))))
                            .size(11.5)
                            .monospace()
                            .color(pct_color(p.mem)),
                    );
                    ui.label(
                        egui::RichText::new(format!("nice {}", p.nice))
                            .size(11.5)
                            .monospace()
                            .color(C_MUTED),
                    );
                });
                ui.add_space(2.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&p.cmd)
                            .size(11.0)
                            .monospace()
                            .color(C_MUTED),
                    )
                    .truncate(),
                );
            } else {
                ui.label(
                    egui::RichText::new(
                        "Belum ada proses dipilih — klik baris di tabel untuk memilih.",
                    )
                    .size(11.5)
                    .color(C_DIM),
                );
            }
        });
        ui.add_space(6.0);

        let procs: Vec<(usize, ProcInfo)> = self
            .snap
            .procs
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                needle.is_empty()
                    || p.cmd.to_lowercase().contains(&needle)
                    || p.user.to_lowercase().contains(&needle)
            })
            .map(|(i, p)| (i, p.clone()))
            .collect();

        let mut clicked_pid = None;
        let mut header_sort: Option<Sort> = None;
        let avail_h = ui.available_height();
        let log_h = if self.show_log {
            (avail_h * 0.42).clamp(84.0, 140.0)
        } else {
            0.0
        };
        let table_h = if self.show_log {
            (avail_h - log_h - 8.0).max(96.0)
        } else {
            avail_h.max(120.0)
        };
        egui::Frame::new()
            .fill(C_SURFACE)
            .stroke(egui::Stroke::new(1.0, C_BORDER_SOFT))
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::same(6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(table_h);
                ui.set_max_height(table_h);
                if procs.is_empty() {
                    header_sort = paint_process_header(ui, self.sort, self.sort_desc);
                    ui.separator();
                    ui.add_space(28.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new("Tidak ada proses yang cocok")
                                .size(14.0)
                                .strong()
                                .color(C_TEXT),
                        );
                        ui.label(
                            egui::RichText::new(
                                "Coba kata kunci lain, atau tekan Esc untuk menghapus filter.",
                            )
                            .size(11.5)
                            .color(C_DIM),
                        );
                    });
                    ui.add_space(28.0);
                } else {
                    header_sort = paint_process_header(ui, self.sort, self.sort_desc);
                    ui.separator();
                    let row_h = 28.0;
                    let total = procs.len();
                    let scroll_h = (table_h - 48.0).max(40.0);
                    ui.scope(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        egui::ScrollArea::vertical()
                            .id_salt("ryusupa_monitor_proc_scroll")
                            .max_height(scroll_h)
                            .auto_shrink([false, false])
                            .show_rows(ui, row_h, total, |ui, range| {
                                for idx in range {
                                    let (_, p) = &procs[idx];
                                    let (rect, resp) = ui.allocate_exact_size(
                                        egui::vec2(ui.available_width(), row_h),
                                        egui::Sense::click(),
                                    );
                                    if resp.clicked() {
                                        clicked_pid = Some(p.pid);
                                    }
                                    let selected = self.selected_pid == Some(p.pid);
                                    let bg = if selected {
                                        egui::Color32::from_rgba_unmultiplied(94, 234, 212, 28)
                                    } else if resp.hovered() {
                                        C_SURFACE_2
                                    } else if idx % 2 == 1 {
                                        egui::Color32::from_rgb(15, 22, 31)
                                    } else {
                                        egui::Color32::TRANSPARENT
                                    };
                                    if bg != egui::Color32::TRANSPARENT {
                                        ui.painter().rect_filled(
                                            rect,
                                            egui::CornerRadius::same(5),
                                            bg,
                                        );
                                    }
                                    if selected {
                                        let bar = egui::Rect::from_min_size(
                                            rect.left_top() + egui::vec2(0.0, 5.0),
                                            egui::vec2(3.0, row_h - 10.0),
                                        );
                                        ui.painter().rect_filled(
                                            bar,
                                            egui::CornerRadius::same(2),
                                            C_ACCENT,
                                        );
                                    }
                                    let cpu = self.shown_cpu(&p);
                                    paint_proc_row(ui.painter(), rect, p, cpu, selected);
                                }
                            });
                    });
                }
            });
        if let Some(s) = header_sort {
            self.sort_select(s);
        }
        if let Some(pid) = clicked_pid {
            self.selected_pid = Some(pid);
            self.status = format!("Proses PID {} dipilih", pid);
        }

        if self.show_log {
            ui.add_space(8.0);
            self.log_panel_ui(ui, log_h);
        }
    }

    fn kill_dialog(&mut self, ctx: &egui::Context) {
        let Some((pid, sig)) = self.confirm_kill else {
            return;
        };
        let mut open = true;
        let mut close_requested = false;
        let name = if sig == 9 { "SIGKILL" } else { "SIGTERM" };
        let info = self
            .snap
            .procs
            .iter()
            .find(|p| p.pid == pid)
            .map(|p| (p.cmd.clone(), p.user.clone()));
        let desc = if sig == 9 {
            "SIGKILL memaksa proses berhenti seketika. Data yang belum disimpan bisa hilang."
        } else {
            "SIGTERM meminta proses berhenti dengan baik dan menyelesaikan pekerjaannya dulu."
        };
        egui::Window::new("Konfirmasi hentikan proses")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(430.0)
            .show(ctx, |ui| {
                if let Some((cmd, user)) = &info {
                    ui.label(
                        egui::RichText::new(format!("PID {} · {}", pid, user))
                            .strong()
                            .color(C_TEXT),
                    );
                    ui.label(
                        egui::RichText::new(trunc_ellipsis(cmd, 70))
                            .size(11.0)
                            .monospace()
                            .color(C_MUTED),
                    );
                } else {
                    ui.label(
                        egui::RichText::new(format!("PID {}", pid))
                            .strong()
                            .color(C_TEXT),
                    );
                }
                ui.add_space(8.0);
                ui.label(egui::RichText::new(desc).color(C_MUTED));
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if dialog_button(ui, "Batal", C_SURFACE_2, C_TEXT).clicked() {
                        self.confirm_kill = None;
                        close_requested = true;
                    }
                    let (fill, fg) = if sig == 9 {
                        (C_RED, egui::Color32::WHITE)
                    } else {
                        (C_ORANGE, C_BG)
                    };
                    if dialog_button(ui, &format!("Kirim {}", name), fill, fg).clicked() {
                        self.do_kill(pid, sig);
                        close_requested = true;
                    }
                });
            });
        if !open || close_requested {
            self.confirm_kill = None;
        }
    }

    fn renice_dialog(&mut self, ctx: &egui::Context) {
        let Some(pid) = self.renice_pid else {
            return;
        };
        let mut open = true;
        let mut close_requested = false;
        let info = self
            .snap
            .procs
            .iter()
            .find(|p| p.pid == pid)
            .map(|p| (p.cmd.clone(), p.user.clone(), p.nice));
        egui::Window::new("Ubah prioritas (renice)")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(430.0)
            .show(ctx, |ui| {
                if let Some((cmd, user, nice_now)) = &info {
                    ui.label(
                        egui::RichText::new(format!("PID {} · {}", pid, user))
                            .strong()
                            .color(C_TEXT),
                    );
                    ui.label(
                        egui::RichText::new(trunc_ellipsis(cmd, 60))
                            .size(11.0)
                            .monospace()
                            .color(C_MUTED),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(format!("Nice sekarang: {}", nice_now))
                            .size(11.0)
                            .color(C_DIM),
                    );
                }
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new("Nice value (-20..19)")
                        .size(11.5)
                        .color(C_MUTED),
                );
                ui.add(egui::Slider::new(&mut self.renice_value, -20..=19).show_value(true));
                let prio = if self.renice_value <= -10 {
                    "Prioritas tinggi"
                } else if self.renice_value < 0 {
                    "Agak tinggi"
                } else if self.renice_value == 0 {
                    "Normal"
                } else if self.renice_value <= 10 {
                    "Agak rendah"
                } else {
                    "Prioritas rendah"
                };
                ui.label(
                    egui::RichText::new(format!("{} · angka lebih kecil = lebih diprioritaskan", prio))
                        .size(11.0)
                        .color(C_MUTED),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(
                        "Menurunkan nice di bawah nilai sekarang biasanya butuh akses root.",
                    )
                    .size(10.5)
                    .color(C_DIM),
                );
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if dialog_button(ui, "Batal", C_SURFACE_2, C_TEXT).clicked() {
                        self.renice_pid = None;
                        close_requested = true;
                    }
                    if dialog_button(ui, "Terapkan", C_ACCENT_DIM, egui::Color32::WHITE).clicked()
                    {
                        self.do_renice(pid, self.renice_value);
                        close_requested = true;
                    }
                });
            });
        if !open || close_requested {
            self.renice_pid = None;
        }
    }

    fn log_detail_dialog(&mut self, ctx: &egui::Context) {
        let entry = self
            .selected_log
            .and_then(|idx| self.log.entries.get(idx))
            .cloned();
        let Some(entry) = entry else {
            self.selected_log = None;
            return;
        };
        let mut open = true;
        let mut close_requested = false;
        egui::Window::new("Detail log")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(520.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(entry.level.label())
                            .size(11.0)
                            .strong()
                            .color(entry.level.color()),
                    );
                    ui.label(
                        egui::RichText::new(&entry.time)
                            .size(11.0)
                            .monospace()
                            .color(C_DIM),
                    );
                });
                ui.add_space(8.0);
                egui::ScrollArea::vertical()
                    .id_salt("ryusupa_monitor_log_detail_scroll")
                    .max_height(220.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&entry.msg)
                                    .size(12.0)
                                    .monospace()
                                    .color(C_TEXT),
                            )
                            .wrap(),
                        );
                    });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if dialog_button(ui, "Salin pesan", C_SURFACE_2, C_TEXT).clicked() {
                        ui.ctx().copy_text(entry.msg.clone());
                        self.status = String::from("Pesan log disalin ke clipboard");
                    }
                    if dialog_button(ui, "Tutup", C_ACCENT_DIM, egui::Color32::WHITE).clicked() {
                        close_requested = true;
                    }
                });
            });
        if !open || close_requested {
            self.selected_log = None;
        }
    }

    fn help_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_help {
            return;
        }
        let mut open = true;
        let mut close_requested = false;
        egui::Window::new("Panduan Ryusupa")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(540.0)
            .show(ctx, |ui| {
                ui.set_max_width(560.0);
                egui::ScrollArea::vertical()
                    .id_salt("ryusupa_monitor_help_scroll")
                    .max_height(430.0)
                    .show(ui, |ui| {
                help_heading(ui, "Ringkasan");
                help_text(
                    ui,
                    "Menampilkan kesehatan sistem secara ringkas: pemakaian CPU, RAM, swap, uptime, load average, pemakaian disk /, kecepatan disk & jaringan, grafik tiap core, jumlah state proses, dan top 5 CPU/MEM. Klik baris Top 5 untuk langsung membuka prosesnya di tabel Processes.",
                );
                ui.add_space(8.0);

                help_heading(ui, "Processes");
                help_text(
                    ui,
                    "Klik baris mana pun untuk memilih proses. Filter mencari nama command atau user. Klik header kolom PID / CPU % / MEM / COMMAND untuk mengurutkan; klik lagi untuk membalik arah urutan.",
                );
                ui.add_space(8.0);

                help_heading(ui, "Arti state proses");
                egui::Grid::new("ryusupa_monitor_help_states")
                    .num_columns(2)
                    .spacing(egui::vec2(14.0, 4.0))
                    .show(ui, |ui| {
                        for (state, desc) in [
                            ('R', "Running — sedang berjalan atau siap jalan"),
                            ('S', "Sleeping — menunggu event / I/O"),
                            ('D', "Disk wait — menunggu I/O disk"),
                            ('T', "Stopped — dihentikan sementara"),
                            ('Z', "Zombie — sudah selesai, menunggu parent"),
                            ('I', "Idle — thread kernel yang menganggur"),
                        ] {
                            ui.label(
                                egui::RichText::new(state_name(state))
                                    .strong()
                                    .color(state_color(state)),
                            );
                            ui.label(egui::RichText::new(desc).size(11.5).color(C_MUTED));
                            ui.end_row();
                        }
                    });
                ui.add_space(8.0);

                help_heading(ui, "Stop vs Force Kill");
                help_text(
                    ui,
                    "Stop (SIGTERM) meminta proses berhenti dengan baik. Force Kill (SIGKILL) langsung mematikan proses; data yang belum tersimpan bisa hilang. Keduanya selalu minta konfirmasi.",
                );
                ui.add_space(8.0);

                help_heading(ui, "Renice & mode CPU");
                help_text(
                    ui,
                    "Nice -20 adalah prioritas tertinggi dan 19 terendah. Menurunkan nice (lebih tinggi prioritas) biasanya butuh root. Mode Per-core (Irix): 100% berarti satu core penuh, total bisa >100%. Mode Normalized (Solaris): nilai dibagi jumlah core, total maksimal 100%.",
                );
                ui.add_space(10.0);

                help_heading(ui, "Shortcut");
                egui::Grid::new("ryusupa_monitor_help_keys")
                    .num_columns(2)
                    .spacing(egui::vec2(16.0, 4.0))
                    .show(ui, |ui| {
                        for (key, desc) in [
                            ("C / M / P / N", "Urutkan: CPU / Memory / PID / Command (ulang = balik arah)"),
                            ("X / K", "Stop (SIGTERM) / Force Kill (SIGKILL) proses terpilih"),
                            ("R", "Renice proses terpilih"),
                            ("V", "Ganti tampilan Ringkasan / Processes"),
                            ("L", "Tampilkan / sembunyikan panel log"),
                            ("I", "Ganti mode CPU Per-core / Normalized"),
                            ("1 / 2 / 0", "Refresh 1 detik / 2 detik / pause"),
                            ("Enter", "Buka detail log terakhir saat panel log tampil"),
                            ("/ atau Ctrl+F", "Fokus ke kotak Cari di tampilan Processes"),
                            ("Esc", "Hapus filter / lepas fokus / tutup dialog"),
                            ("F1", "Buka / tutup panduan ini"),
                            ("Q", "Keluar"),
                        ] {
                            ui.label(
                                egui::RichText::new(key)
                                    .size(11.5)
                                    .monospace()
                                    .color(C_ACCENT),
                            );
                            ui.label(egui::RichText::new(desc).size(11.5).color(C_MUTED));
                            ui.end_row();
                        }
                    });
                    });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if dialog_button(ui, "Mengerti", C_ACCENT_DIM, egui::Color32::WHITE).clicked() {
                        close_requested = true;
                    }
                });
            });
        if !open || close_requested {
            self.show_help = false;
        }
    }
}

fn top_list_ui(
    ui: &mut egui::Ui,
    rows: &[(i32, String, String, String, egui::Color32)],
) -> Option<i32> {
    if rows.is_empty() {
        ui.label(egui::RichText::new("Tidak ada data").size(11.5).color(C_DIM));
        return None;
    }
    let mut clicked = None;
    for (idx, (pid, cmd, user, value, col)) in rows.iter().enumerate() {
        let (rect, resp) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), 34.0),
            egui::Sense::click(),
        );
        let hovered = resp.hovered();
        let painter = ui.painter();
        if hovered {
            painter.rect_filled(rect, egui::CornerRadius::same(6), C_SURFACE_2);
        }
        let cy = rect.center().y;
        let left = rect.left() + 4.0;
        painter.text(
            egui::pos2(left, cy),
            egui::Align2::LEFT_CENTER,
            format!("{}", idx + 1),
            egui::FontId::monospace(10.5),
            C_DIM,
        );
        painter.text(
            egui::pos2(left + 18.0, cy),
            egui::Align2::LEFT_CENTER,
            pid.to_string(),
            egui::FontId::monospace(11.0),
            if hovered { C_ACCENT } else { C_MUTED },
        );
        let text_x = left + 62.0;
        let value_room = 84.0;
        let max_chars = (((rect.right() - value_room - text_x) / 6.2) as usize).max(10);
        painter.text(
            egui::pos2(text_x, cy - 6.0),
            egui::Align2::LEFT_CENTER,
            trunc_ellipsis(cmd, max_chars),
            egui::FontId::proportional(11.5),
            C_TEXT,
        );
        painter.text(
            egui::pos2(text_x, cy + 7.0),
            egui::Align2::LEFT_CENTER,
            trunc_ellipsis(user, 18),
            egui::FontId::proportional(9.5),
            C_DIM,
        );
        painter.text(
            egui::pos2(rect.right() - 4.0, cy),
            egui::Align2::RIGHT_CENTER,
            value,
            egui::FontId::monospace(11.5),
            *col,
        );
        if hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp
            .on_hover_text("Klik untuk membuka proses ini di tabel Processes")
            .clicked()
        {
            clicked = Some(*pid);
        }
    }
    clicked
}

fn core_color(p: f64) -> egui::Color32 {
    let p = if p.is_finite() { p.clamp(0.0, 100.0) } else { 0.0 };
    if p >= 85.0 {
        C_RED
    } else if p >= 55.0 {
        C_YELLOW
    } else {
        C_GREEN
    }
}

fn spark_shape(f: f32) -> f32 {
    let f = if f.is_finite() { f.clamp(0.0, 1.0) } else { 0.0 };
    if f <= 0.0 {
        0.0
    } else {
        (0.10 + f * 0.90).min(1.0)
    }
}

fn core_spark_ui(
    ui: &mut egui::Ui,
    core: usize,
    pct: f64,
    hist: Option<&VecDeque<f32>>,
    width: f32,
) {
    let (rect, _resp) = ui.allocate_exact_size(egui::vec2(width, 56.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        egui::CornerRadius::same(5),
        egui::Color32::from_rgb(18, 25, 36),
    );
    let col = core_color(pct);
    let label_font = egui::FontId::monospace(9.0);
    let value_font = egui::FontId::new(
        10.0,
        egui::FontFamily::Name(std::sync::Arc::from("bold")),
    );
    let pad = 7.0;
    painter.text(
        egui::pos2(rect.left() + pad, rect.top() + 10.0),
        egui::Align2::LEFT_CENTER,
        format!("C{}", core),
        label_font,
        C_DIM,
    );
    painter.text(
        egui::pos2(rect.right() - pad, rect.top() + 10.0),
        egui::Align2::RIGHT_CENTER,
        format!("{:.0}%", pct),
        value_font,
        col,
    );

    let g = egui::Rect::from_min_max(
        egui::pos2(rect.left() + pad, rect.top() + 20.0),
        egui::pos2(rect.right() - pad, rect.bottom() - 6.0),
    );
    if g.width() <= 2.0 || g.height() <= 2.0 {
        return;
    }

    let fallback = VecDeque::from([frac(pct)]);
    let values = hist.filter(|h| !h.is_empty()).unwrap_or(&fallback);
    let n = values.len();
    let points: Vec<egui::Pos2> = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = if n <= 1 {
                g.center().x
            } else {
                g.left() + g.width() * i as f32 / (n - 1) as f32
            };
            let y = g.bottom() - spark_shape(*v) * g.height();
            egui::pos2(x, y)
        })
        .collect();

    if points.len() >= 2 {
        let fill = egui::Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 34);
        let mut mesh = egui::Mesh::default();
        for pair in points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let base = mesh.vertices.len() as u32;
            mesh.colored_vertex(a, fill);
            mesh.colored_vertex(b, fill);
            mesh.colored_vertex(egui::pos2(b.x, g.bottom()), fill);
            mesh.colored_vertex(egui::pos2(a.x, g.bottom()), fill);
            mesh.add_triangle(base, base + 1, base + 2);
            mesh.add_triangle(base, base + 2, base + 3);
        }
        painter.add(egui::Shape::mesh(mesh));
        painter.add(egui::Shape::line(
            points.clone(),
            egui::Stroke::new(1.25, col),
        ));
    } else {
        let y = g.bottom() - spark_shape(frac(pct)) * g.height();
        painter.line_segment(
            [egui::pos2(g.left(), y), egui::pos2(g.right(), y)],
            egui::Stroke::new(1.25, col),
        );
    }
    if let Some(last) = points.last() {
        painter.circle_filled(*last, 1.6, col);
    }
    _resp.on_hover_text(format!("Core {} · {:.1}%", core, pct));
}

fn help_heading(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .size(12.5)
            .strong()
            .color(C_ACCENT),
    );
}

fn help_text(ui: &mut egui::Ui, text: &str) {
    ui.add(
        egui::Label::new(
            egui::RichText::new(text)
                .size(11.5)
                .color(C_MUTED),
        )
        .wrap(),
    );
}

fn dialog_button(
    ui: &mut egui::Ui,
    label: &str,
    fill: egui::Color32,
    fg: egui::Color32,
) -> egui::Response {
    ui.add(
        egui::Button::new(
            egui::RichText::new(label)
                .size(12.0)
                .strong()
                .color(fg),
        )
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, fill))
        .corner_radius(egui::CornerRadius::same(8))
        .min_size(egui::vec2(92.0, 30.0)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn proc_col_x(rect: egui::Rect) -> [f32; 6] {
    let x0 = rect.left() + 10.0;
    let x1 = x0 + 72.0;
    let x2 = x1 + 104.0;
    let x3 = x2 + 74.0;
    let x4 = x3 + 74.0;
    let x5 = x4 + 104.0;
    [x0, x1, x2, x3, x4, x5]
}

fn paint_process_header(ui: &mut egui::Ui, sort: Sort, desc: bool) -> Option<Sort> {
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 26.0),
        egui::Sense::click(),
    );
    let [x0, x1, x2, x3, x4, x5] = proc_col_x(rect);
    let hit = |pos: egui::Pos2| -> Option<Sort> {
        if pos.x >= rect.left() && pos.x < x1 - 12.0 {
            Some(Sort::Pid)
        } else if pos.x >= x2 - 8.0 && pos.x < x2 + 76.0 {
            Some(Sort::Cpu)
        } else if pos.x >= x3 - 8.0 && pos.x < x3 + 76.0 {
            Some(Sort::Mem)
        } else if pos.x >= x5 - 8.0 {
            Some(Sort::Name)
        } else {
            None
        }
    };
    let hover_pos = resp.hover_pos();
    let hovered = hover_pos.and_then(hit);
    if hovered.is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if let Some(h) = hovered {
        let hl = match h {
            Sort::Pid => egui::Rect::from_min_max(
                egui::pos2(rect.left() + 2.0, rect.top() + 2.0),
                egui::pos2(x1 - 12.0, rect.bottom() - 2.0),
            ),
            Sort::Cpu => egui::Rect::from_min_max(
                egui::pos2(x2 + 6.0, rect.top() + 2.0),
                egui::pos2(x2 + 74.0, rect.bottom() - 2.0),
            ),
            Sort::Mem => egui::Rect::from_min_max(
                egui::pos2(x3 + 14.0, rect.top() + 2.0),
                egui::pos2(x3 + 74.0, rect.bottom() - 2.0),
            ),
            Sort::Name => egui::Rect::from_min_max(
                egui::pos2(x5 - 4.0, rect.top() + 2.0),
                egui::pos2(rect.right() - 2.0, rect.bottom() - 2.0),
            ),
        };
        ui.painter()
            .rect_filled(hl, egui::CornerRadius::same(5), C_SURFACE_2);
    }
    let painter = ui.painter();
    let cy = rect.center().y;
    let font = egui::FontId::proportional(10.0);
    let label = |target: Sort, text: &str| -> (String, egui::Color32) {
        if sort == target {
            (
                format!("{} {}", text, if desc { "⬇" } else { "⬆" }),
                C_ACCENT,
            )
        } else {
            (
                text.to_string(),
                if hovered == Some(target) {
                    C_TEXT
                } else {
                    C_DIM
                },
            )
        }
    };
    let (pid_lbl, pid_col) = label(Sort::Pid, "PID");
    let (cpu_lbl, cpu_col) = label(Sort::Cpu, "CPU %");
    let (mem_lbl, mem_col) = label(Sort::Mem, "MEM");
    let (name_lbl, name_col) = label(Sort::Name, "COMMAND");
    painter.text(
        egui::pos2(x0, cy),
        egui::Align2::LEFT_CENTER,
        pid_lbl,
        font.clone(),
        pid_col,
    );
    painter.text(
        egui::pos2(x1, cy),
        egui::Align2::LEFT_CENTER,
        "USER",
        font.clone(),
        C_DIM,
    );
    painter.text(
        egui::pos2(x2 + 66.0, cy),
        egui::Align2::RIGHT_CENTER,
        cpu_lbl,
        font.clone(),
        cpu_col,
    );
    painter.text(
        egui::pos2(x3 + 66.0, cy),
        egui::Align2::RIGHT_CENTER,
        mem_lbl,
        font.clone(),
        mem_col,
    );
    painter.text(
        egui::pos2(x4, cy),
        egui::Align2::LEFT_CENTER,
        "STATE",
        font.clone(),
        C_DIM,
    );
    painter.text(
        egui::pos2(x5, cy),
        egui::Align2::LEFT_CENTER,
        name_lbl,
        font,
        name_col,
    );
    if resp.clicked() {
        resp.interact_pointer_pos().or(hover_pos).and_then(hit)
    } else {
        None
    }
}

fn paint_proc_row(
    painter: &egui::Painter,
    rect: egui::Rect,
    p: &ProcInfo,
    cpu: f64,
    selected: bool,
) {
    let [x0, x1, x2, x3, x4, x5] = proc_col_x(rect);
    let cy = rect.center().y;
    let mono = egui::FontId::monospace(11.5);
    let prop = egui::FontId::proportional(12.0);
    let text_col = if selected {
        egui::Color32::WHITE
    } else {
        egui::Color32::from_rgb(205, 216, 230)
    };
    painter.text(
        egui::pos2(x0, cy),
        egui::Align2::LEFT_CENTER,
        p.pid.to_string(),
        mono.clone(),
        if selected { C_ACCENT } else { C_MUTED },
    );
    painter.text(
        egui::pos2(x1, cy),
        egui::Align2::LEFT_CENTER,
        trunc_ellipsis(&p.user, 14),
        prop.clone(),
        C_MUTED,
    );
    painter.text(
        egui::pos2(x2 + 66.0, cy),
        egui::Align2::RIGHT_CENTER,
        format!("{:.1}", cpu),
        mono.clone(),
        pct_color(cpu),
    );
    painter.text(
        egui::pos2(x3 + 66.0, cy),
        egui::Align2::RIGHT_CENTER,
        fmt_mem(proc_mem_kb(p)),
        mono.clone(),
        pct_color(p.mem),
    );
    let col = state_color(p.state);
    painter.circle_filled(egui::pos2(x4 + 4.0, cy), 3.0, col);
    painter.text(
        egui::pos2(x4 + 14.0, cy),
        egui::Align2::LEFT_CENTER,
        state_name(p.state),
        prop.clone(),
        col,
    );
    let avail = (rect.right() - 8.0 - x5).max(20.0);
    let max_chars = ((avail / 6.5) as usize).max(8);
    painter.text(
        egui::pos2(x5, cy),
        egui::Align2::LEFT_CENTER,
        trunc_ellipsis(&p.cmd, max_chars),
        prop,
        text_col,
    );
}


impl Monitor {
    pub fn tick(&mut self) {
        self.drain_syslog();
        if self.refresh_secs > 0 && self.last.elapsed() >= Duration::from_secs(self.refresh_secs) {
            self.refresh();
        }
    }

    pub fn repaint_after(&self) -> Duration {
        if self.refresh_secs == 0 {
            return Duration::from_millis(1000);
        }
        let interval = Duration::from_secs(self.refresh_secs);
        interval
            .saturating_sub(self.last.elapsed())
            .max(Duration::from_millis(50))
    }

    fn drain_syslog(&mut self) {
        while let Ok(line) = self.syslog_rx.try_recv() {
            let low = line.to_lowercase();
            let level = if low.contains("err") || low.contains("fail") {
                Level::Err
            } else if low.contains("warn") {
                Level::Warn
            } else {
                Level::Info
            };
            self.log.push(level, line.trim().to_string());
        }
    }

    pub fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let dialog_open = self.confirm_kill.is_some()
            || self.renice_pid.is_some()
            || self.selected_log.is_some()
            || self.show_help;
        if dialog_open {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.confirm_kill = None;
                self.renice_pid = None;
                self.selected_log = None;
                self.show_help = false;
            } else if self.show_help && ctx.input(|i| i.key_pressed(egui::Key::F1)) {
                self.show_help = false;
            }
            return;
        }

        let mut tog_log = false;
        let mut tog_view = false;
        let mut tog_irix = false;
        let mut do_sort: Option<Sort> = None;
        let mut do_kill = false;
        let mut do_kill9 = false;
        let mut do_renice = false;
        let mut open_log = false;
        let mut clear_filter = false;
        let mut quit = false;
        let mut toggle_help = false;
        let mut set_refresh: Option<u64> = None;
        let mut focus_filter = false;
        let typing = self.filter_focused || ctx.text_edit_focused();
        ctx.input_mut(|inp| {
            if inp.key_pressed(egui::Key::Escape) {
                if self.filter_focused || !self.filter.is_empty() {
                    clear_filter = true;
                }
            }
            if inp.key_pressed(egui::Key::F1) {
                toggle_help = true;
            }
            if !typing {
                if inp.key_pressed(egui::Key::L) {
                    tog_log = true;
                }
                if inp.key_pressed(egui::Key::V) {
                    tog_view = true;
                }
                if inp.key_pressed(egui::Key::I) {
                    tog_irix = true;
                }
                if inp.key_pressed(egui::Key::Q) {
                    quit = true;
                }
                if inp.key_pressed(egui::Key::Slash)
                    || (inp.modifiers.command && inp.key_pressed(egui::Key::F))
                {
                    focus_filter = true;
                }
                if inp.key_pressed(egui::Key::C) {
                    do_sort = Some(Sort::Cpu);
                }
                if inp.key_pressed(egui::Key::M) {
                    do_sort = Some(Sort::Mem);
                }
                if inp.key_pressed(egui::Key::P) {
                    do_sort = Some(Sort::Pid);
                }
                if inp.key_pressed(egui::Key::N) {
                    do_sort = Some(Sort::Name);
                }
                if inp.key_pressed(egui::Key::X) {
                    do_kill = true;
                }
                if inp.key_pressed(egui::Key::K) {
                    do_kill9 = true;
                }
                if inp.key_pressed(egui::Key::R) {
                    do_renice = true;
                }
                if inp.key_pressed(egui::Key::Enter) && self.show_log {
                    open_log = true;
                }
                if inp.key_pressed(egui::Key::Num1) {
                    set_refresh = Some(1);
                }
                if inp.key_pressed(egui::Key::Num2) {
                    set_refresh = Some(2);
                }
                if inp.key_pressed(egui::Key::Num0) {
                    set_refresh = Some(0);
                }
            }
        });
        if tog_log {
            self.toggle_log();
        }
        if tog_view {
            self.toggle_view();
        }
        if tog_irix {
            self.toggle_cpu_mode();
        }
        if focus_filter {
            self.view = View::Processes;
            self.focus_filter = true;
            self.filter_focused = true;
            self.status = String::from("Ketik untuk mencari proses...");
        }
        if let Some(s) = do_sort {
            self.sort_select(s);
        }
        if let Some(secs) = set_refresh {
            self.set_refresh(secs);
        }
        if do_kill {
            self.request_kill(15);
        }
        if do_kill9 {
            self.request_kill(9);
        }
        if do_renice {
            self.request_renice();
        }
        if open_log {
            self.selected_log = Some(self.log.entries.len().saturating_sub(1));
        }
        if clear_filter {
            self.filter.clear();
            self.filter_focused = false;
            self.status = String::from("Filter dihapus");
        }
        if toggle_help {
            self.show_help = true;
        }
        if quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    pub fn page(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                page_header(
                    ui,
                    "Monitor",
                    "Pantau CPU, memori, swap, disk, jaringan, dan kelola proses.",
                    "",
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (text, color) = if self.refresh_secs == 0 {
                    ("PAUSED".to_string(), C_YELLOW)
                } else {
                    (format!("LIVE · {}s", self.refresh_secs), C_GREEN)
                };
                status_pill(ui, &text, color);
            });
        });
        ui.add_space(10.0);

        egui::Frame::new()
            .fill(C_SURFACE)
            .stroke(egui::Stroke::new(1.0, C_BORDER))
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(12, 9))
            .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                if chip_button(ui, "Ringkasan", self.view == View::Overview).clicked() {
                    self.view = View::Overview;
                }
                if chip_button(ui, "Processes", self.view == View::Processes).clicked() {
                    self.view = View::Processes;
                }
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("REFRESH")
                        .size(9.5)
                        .strong()
                        .color(C_DIM),
                );
                if chip_button(ui, "1s", self.refresh_secs == 1).clicked() {
                    self.set_refresh(1);
                }
                if chip_button(ui, "2s", self.refresh_secs == 2).clicked() {
                    self.set_refresh(2);
                }
                if chip_button(ui, "Pause", self.refresh_secs == 0).clicked() {
                    self.set_refresh(0);
                }
                ui.add_space(8.0);
                if chip_button(ui, "Log", self.show_log)
                    .on_hover_text("Tampilkan panel log sistem (L)")
                    .clicked()
                {
                    self.toggle_log();
                }
                if chip_button(
                    ui,
                    if self.solaris {
                        "CPU: Normalized"
                    } else {
                        "CPU: Per-core"
                    },
                    !self.solaris,
                )
                .on_hover_text(
                    "Per-core (Irix): 100% = satu core penuh, bisa lebih dari 100%.\nNormalized (Solaris): total dibagi jumlah core, maksimal 100%.",
                )
                .clicked()
                {
                    self.toggle_cpu_mode();
                }
                if chip_button(ui, "Panduan", self.show_help)
                    .on_hover_text("Buka panduan & shortcut (F1)")
                    .clicked()
                {
                    self.show_help = true;
                }
            });
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                let dot = if self.refresh_secs == 0 {
                    C_YELLOW
                } else {
                    C_GREEN
                };
                ui.painter().circle_filled(rect.center(), 3.0, dot);
                ui.label(
                    egui::RichText::new(&self.status)
                        .size(11.0)
                        .color(C_MUTED),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} {} · {} · {} core",
                            self.sort.label(),
                            if self.sort_desc { "⬇" } else { "⬆" },
                            if self.solaris { "Normalized" } else { "Per-core" },
                            self.snap.ncpu
                        ))
                        .size(9.5)
                        .monospace()
                        .color(C_DIM),
                    );
                });
            });
        });
        ui.add_space(8.0);

        match self.view {
            View::Overview => self.overview_ui(ui),
            View::Processes => self.processes_ui(ui),
        }
    }

    pub fn dialogs(&mut self, ctx: &egui::Context) {
        self.kill_dialog(ctx);
        self.renice_dialog(ctx);
        self.log_detail_dialog(ctx);
        self.help_dialog(ctx);
    }
}

fn status_pill(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
    let font = egui::FontId::monospace(10.5);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, C_TEXT);
    let width = galley.size().x + 32.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 26.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 13.0, C_SURFACE);
    painter.rect_stroke(
        rect,
        13.0,
        egui::Stroke::new(1.0, C_BORDER),
        egui::StrokeKind::Inside,
    );
    painter.circle_filled(egui::pos2(rect.left() + 13.0, rect.center().y), 3.0, color);
    painter.galley(
        egui::pos2(rect.left() + 22.0, rect.center().y - galley.size().y / 2.0),
        galley,
        C_MUTED,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cpu_totals_and_cores() {
        let snaps = parse_cpu(
            "cpu 10 0 5 85 0 0 0 0\ncpu0 4 0 1 45 0 0 0 0\ncpu1 6 0 4 40 0 0 0 0\n",
        );
        assert_eq!(snaps.len(), 3);
        assert_eq!(snaps[0].total, 100);
        assert_eq!(snaps[0].active, 15);
        assert_eq!(snaps[1].total, 50);
        assert_eq!(snaps[2].active, 10);
    }

    #[test]
    fn sorts_and_reverses_direction() {
        let mut procs = vec![
            ProcInfo {
                pid: 10,
                user: String::from("a"),
                state: 'S',
                nice: 0,
                ticks: 0,
                rss: 100,
                cmd: String::from("alpha"),
                cpu: 5.0,
                mem: 1.0,
            },
            ProcInfo {
                pid: 20,
                user: String::from("b"),
                state: 'R',
                nice: 0,
                ticks: 0,
                rss: 300,
                cmd: String::from("beta"),
                cpu: 70.0,
                mem: 3.0,
            },
        ];
        sort_procs(&mut procs, Sort::Cpu, 4, true, true);
        assert_eq!(procs[0].pid, 20);
        sort_procs(&mut procs, Sort::Cpu, 4, true, false);
        assert_eq!(procs[0].pid, 10);
        sort_procs(&mut procs, Sort::Pid, 4, true, false);
        assert_eq!(procs[0].pid, 10);
        sort_procs(&mut procs, Sort::Pid, 4, true, true);
        assert_eq!(procs[0].pid, 20);
    }

    #[test]
    fn formats_rates_and_truncates() {
        assert_eq!(fmt_rate(512.0), "512 B/s");
        assert_eq!(fmt_rate(1536.0), "1.5 KiB/s");
        assert_eq!(fmt_rate(2.0 * 1048576.0), "2.00 MiB/s");
        assert_eq!(trunc_ellipsis("abcdef", 5), "ab...");
        assert_eq!(trunc_ellipsis("abc", 5), "abc");
    }
}
