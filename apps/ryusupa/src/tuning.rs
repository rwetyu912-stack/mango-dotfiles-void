use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::system::{self, has_bin, human_size};
use crate::targets::sudo_output;

const SCX_DEFAULT_FILE: &str = "/etc/default/scx";
const SCX_UNIT: &str = "scx.service";
const SYSCTL_FILE: &str = "/etc/sysctl.d/99-ryusupa.conf";
const UDEV_FILE: &str = "/etc/udev/rules.d/60-ryusupa-iosched.rules";
const ZRAM_CONF: &str = "/etc/systemd/zram-generator.conf";
const ZRAM_GENERATOR: &str = "/usr/lib/systemd/system-generators/zram-generator";
const GOVERNOR_UNIT: &str = "/etc/systemd/system/ryusupa-cpu-governor.service";
const GOVERNOR_UNIT_NAME: &str = "ryusupa-cpu-governor.service";
const JOURNALD_CONF: &str = "/etc/systemd/journald.conf.d/99-ryusupa.conf";
const GOVERNOR_MARKER: &str = "# RYUSUPA_GOVERNOR=";

// Path lama dari ruper: tetap dideteksi supaya tuning yang sudah terpasang
// kebaca, lalu dibersihkan otomatis waktu diterapkan ulang lewat ryusupa.
const LEGACY_SYSCTL_FILE: &str = "/etc/sysctl.d/99-ruper.conf";
const LEGACY_UDEV_FILE: &str = "/etc/udev/rules.d/60-ruper-iosched.rules";
const LEGACY_JOURNALD_CONF: &str = "/etc/systemd/journald.conf.d/99-ruper.conf";
const LEGACY_GOVERNOR_UNIT: &str = "/etc/systemd/system/ruper-cpu-governor.service";
const LEGACY_GOVERNOR_UNIT_NAME: &str = "ruper-cpu-governor.service";
const LEGACY_GOVERNOR_MARKER: &str = "# RUPER_GOVERNOR=";

const ZRAM_PROFILE: &str = "[zram0]\nzram-size = ram / 2\ncompression-algorithm = zstd\nswap-priority = 100\n";

const JOURNALD_PROFILE: &str = "# Dikelola oleh ryusupa - batasi ukuran log journald\n[Journal]\nSystemMaxUse=200M\nRuntimeMaxUse=64M\nSystemMaxFileSize=50M\n";

const UDEV_RULES: &str = r#"# Dikelola oleh ryusupa - I/O scheduler otomatis
ACTION=="add|change", SUBSYSTEM=="block", KERNEL=="nvme[0-9]*n[0-9]*", ATTR{queue/scheduler}="none", ATTR{queue/read_ahead_kb}="128"
ACTION=="add|change", SUBSYSTEM=="block", KERNEL=="sd[a-z]*|mmcblk[0-9]*", ATTR{queue/rotational}=="0", ATTR{queue/scheduler}="mq-deadline", ATTR{queue/read_ahead_kb}="128"
ACTION=="add|change", SUBSYSTEM=="block", KERNEL=="sd[a-z]*", ATTR{queue/rotational}=="1", ATTR{queue/scheduler}="bfq", ATTR{queue/read_ahead_kb}="256"
"#;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scheduler {
    Default,
    Lavd,
    Bpfland,
}

impl Scheduler {
    pub const CHOICES: [Scheduler; 3] = [Scheduler::Default, Scheduler::Lavd, Scheduler::Bpfland];

    pub fn label(self) -> &'static str {
        match self {
            Scheduler::Default => "Default",
            Scheduler::Lavd => "LAVD",
            Scheduler::Bpfland => "BPF-Land",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Scheduler::Default => "Scheduler bawaan kernel (EEVDF / BORE)",
            Scheduler::Lavd => "scx_lavd - prioritas latency-critical, responsif buat desktop & gaming",
            Scheduler::Bpfland => "scx_bpfland - interaktif, cocok untuk desktop & beban campuran",
        }
    }

    pub fn binary(self) -> Option<&'static str> {
        match self {
            Scheduler::Default => None,
            Scheduler::Lavd => Some("scx_lavd"),
            Scheduler::Bpfland => Some("scx_bpfland"),
        }
    }

    pub fn from_binary(name: &str) -> Option<Self> {
        match name {
            "scx_lavd" => Some(Scheduler::Lavd),
            "scx_bpfland" => Some(Scheduler::Bpfland),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct IoDev {
    pub name: String,
    pub scheduler: String,
}

#[derive(Clone, Debug)]
pub struct TuningState {
    pub kernel_short: String,
    pub bore: bool,
    pub governor: String,
    pub governor_available: Vec<String>,
    pub governor_managed: Option<String>,
    pub sched_ext_supported: bool,
    pub sched_ext_enabled: bool,
    pub scx_installed: bool,
    pub scx_unit: bool,
    pub scheduler_active: Scheduler,
    pub scheduler_active_other: Option<String>,
    pub scheduler_configured: Scheduler,
    pub sysctl_on: bool,
    pub io_on: bool,
    pub journald_on: bool,
    pub io_devices: Vec<IoDev>,
    pub zram_active: bool,
    pub zram_size: u64,
    pub zram_alg: String,
    pub zram_conf: bool,
    pub zram_pkg: bool,
}

impl TuningState {
    pub fn active_label(&self) -> String {
        match &self.scheduler_active_other {
            Some(other) => other.clone(),
            None => self.scheduler_active.label().to_string(),
        }
    }

    pub fn io_summary(&self) -> String {
        if self.io_devices.is_empty() {
            return "tidak ada disk terdeteksi".to_string();
        }
        let mut parts: Vec<String> = self
            .io_devices
            .iter()
            .take(3)
            .map(|dev| format!("{} {}", dev.name, dev.scheduler))
            .collect();
        if self.io_devices.len() > 3 {
            parts.push(format!("+{} lain", self.io_devices.len() - 3));
        }
        parts.join(" · ")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TuningPending {
    pub scheduler: Scheduler,
    pub governor: Option<String>,
    pub sysctl: bool,
    pub io: bool,
    pub journald: bool,
    pub zram: bool,
}

impl TuningPending {
    pub fn from_state(state: &TuningState) -> Self {
        let scheduler = if state.scheduler_active != Scheduler::Default
            || state.scheduler_active_other.is_some()
        {
            state.scheduler_active
        } else if state.scx_unit && state.scheduler_configured != Scheduler::Default {
            state.scheduler_configured
        } else {
            Scheduler::Default
        };
        Self {
            scheduler,
            governor: state.governor_managed.clone(),
            sysctl: state.sysctl_on,
            io: state.io_on,
            journald: state.journald_on,
            zram: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    SetScheduler(Scheduler),
    Governor(Option<String>),
    Sysctl(bool),
    IoScheduler(bool),
    Journald(bool),
    Zram,
}

impl Action {
    pub fn name(&self) -> &'static str {
        match self {
            Action::SetScheduler(_) => "CPU scheduler",
            Action::Governor(_) => "CPU governor",
            Action::Sysctl(_) => "Sysctl desktop",
            Action::IoScheduler(_) => "I/O scheduler",
            Action::Journald(_) => "Batas journald",
            Action::Zram => "ZRAM swap",
        }
    }

    pub fn short_name(&self) -> &'static str {
        match self {
            Action::SetScheduler(_) => "Scheduler",
            Action::Governor(_) => "Governor",
            Action::Sysctl(_) => "Sysctl",
            Action::IoScheduler(_) => "I/O",
            Action::Journald(_) => "Journald",
            Action::Zram => "ZRAM",
        }
    }

    pub fn detail(&self) -> String {
        match self {
            Action::SetScheduler(Scheduler::Default) => {
                "matikan scx.service, balik ke scheduler kernel".to_string()
            }
            Action::SetScheduler(sched) => format!("aktifkan {}", sched.label()),
            Action::Governor(Some(gov)) => format!("set governor {gov} untuk semua core (persisten)"),
            Action::Governor(None) => "lepas aturan governor Ryusupa".to_string(),
            Action::Sysctl(true) => "profil low-latency desktop + jaringan (sysctl)".to_string(),
            Action::Sysctl(false) => "hapus profil sysctl ryusupa".to_string(),
            Action::IoScheduler(true) => "aturan udev: NVMe none, SSD mq-deadline, HDD BFQ".to_string(),
            Action::IoScheduler(false) => "hapus aturan udev ryusupa".to_string(),
            Action::Journald(true) => "batasi log journald: SystemMaxUse 200M, RuntimeMaxUse 64M".to_string(),
            Action::Journald(false) => "hapus batas journald ryusupa".to_string(),
            Action::Zram => "aktifkan zram-generator (zstd, setengah RAM)".to_string(),
        }
    }
}

pub fn detect() -> TuningState {
    let kernel = read_trim("/proc/sys/kernel/osrelease").unwrap_or_else(|| "Linux".to_string());
    let kernel_short = kernel.split(['-', '+']).next().unwrap_or(&kernel).to_string();
    let bore = read_trim("/proc/sys/kernel/sched_bore").as_deref() == Some("1");
    let governor = read_trim("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor")
        .unwrap_or_else(|| "—".to_string());
    let governor_available = read_trim(
        "/sys/devices/system/cpu/cpu0/cpufreq/scaling_available_governors",
    )
    .map(|raw| raw.split_whitespace().map(|s| s.to_string()).collect())
    .unwrap_or_default();
    let governor_managed = fs::read_to_string(GOVERNOR_UNIT)
        .ok()
        .and_then(|raw| parse_governor_unit(&raw))
        .or_else(|| {
            fs::read_to_string(LEGACY_GOVERNOR_UNIT)
                .ok()
                .and_then(|raw| parse_governor_unit(&raw))
        });

    let sched_ext_state = read_trim("/sys/kernel/sched_ext/state").unwrap_or_default();
    let sched_ext_supported = Path::new("/sys/kernel/sched_ext/state").exists();
    let sched_ext_enabled = sched_ext_state == "enabled";
    let (active, active_other) = running_scx();
    let scheduler_configured = read_scx_config();

    let zram_size = read_trim("/sys/block/zram0/disksize")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    let zram_alg = read_trim("/sys/block/zram0/comp_algorithm")
        .map(|line| bracket_token(&line).to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "—".to_string());

    TuningState {
        kernel_short,
        bore,
        governor,
        governor_available,
        governor_managed,
        sched_ext_supported,
        sched_ext_enabled,
        scx_installed: Path::new("/usr/bin/scx_lavd").exists()
            && Path::new("/usr/bin/scx_bpfland").exists(),
        scx_unit: scx_unit_present(),
        scheduler_active: active.unwrap_or(Scheduler::Default),
        scheduler_active_other: active_other,
        scheduler_configured,
        sysctl_on: Path::new(SYSCTL_FILE).exists() || Path::new(LEGACY_SYSCTL_FILE).exists(),
        io_on: Path::new(UDEV_FILE).exists() || Path::new(LEGACY_UDEV_FILE).exists(),
        journald_on: Path::new(JOURNALD_CONF).exists()
            || Path::new(LEGACY_JOURNALD_CONF).exists(),
        io_devices: io_devices(),
        zram_active: zram_size > 0,
        zram_size,
        zram_alg,
        zram_conf: Path::new(ZRAM_CONF).exists()
            || Path::new("/usr/lib/systemd/zram-generator.conf").exists(),
        zram_pkg: Path::new(ZRAM_GENERATOR).exists() || has_bin("zram-generator"),
    }
}

fn read_trim(path: &str) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn scx_unit_present() -> bool {
    Path::new("/usr/lib/systemd/system/scx.service").exists()
        || Path::new("/etc/systemd/system/scx.service").exists()
        || Path::new("/run/systemd/system/scx.service").exists()
}

fn bracket_token(line: &str) -> &str {
    if let Some(start) = line.find('[') {
        if let Some(end) = line[start + 1..].find(']') {
            return &line[start + 1..start + 1 + end];
        }
    }
    line.split_whitespace().next().unwrap_or("")
}

fn parse_scx_scheduler(raw: &str) -> Scheduler {
    for line in raw.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() == "SCX_SCHEDULER" {
            let value = value.trim().trim_matches(['"', '\'']);
            return Scheduler::from_binary(value).unwrap_or(Scheduler::Default);
        }
    }
    Scheduler::Default
}

fn read_scx_config() -> Scheduler {
    fs::read_to_string(SCX_DEFAULT_FILE)
        .map(|raw| parse_scx_scheduler(&raw))
        .unwrap_or(Scheduler::Default)
}

fn running_scx() -> (Option<Scheduler>, Option<String>) {
    let Ok(entries) = fs::read_dir("/proc") else {
        return (None, None);
    };
    let mut other: Option<String> = None;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid) = name
            .to_str()
            .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        else {
            continue;
        };
        let Ok(comm) = fs::read_to_string(format!("/proc/{pid}/comm")) else {
            continue;
        };
        let comm = comm.trim();
        if let Some(sched) = Scheduler::from_binary(comm) {
            return (Some(sched), None);
        }
        if comm.starts_with("scx_") && other.is_none() {
            other = Some(comm.to_string());
        }
    }
    (None, other)
}

fn io_devices() -> Vec<IoDev> {
    let Ok(entries) = fs::read_dir("/sys/block") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !is_real_disk(&name) {
            continue;
        }
        let sched_path = entry.path().join("queue/scheduler");
        let Ok(raw) = fs::read_to_string(&sched_path) else {
            continue;
        };
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }
        out.push(IoDev {
            name,
            scheduler: bracket_token(raw).to_string(),
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn is_real_disk(name: &str) -> bool {
    let prefixes = ["sd", "nvme", "mmcblk", "vd", "hd"];
    prefixes.iter().any(|p| name.starts_with(p))
}

fn parse_governor_unit(raw: &str) -> Option<String> {
    for line in raw.lines() {
        let line = line.trim();
        let gov = if let Some(rest) = line.strip_prefix(GOVERNOR_MARKER) {
            rest
        } else if let Some(rest) = line.strip_prefix(LEGACY_GOVERNOR_MARKER) {
            rest
        } else {
            continue;
        };
        let gov = gov.trim();
        if is_safe_governor_name(gov) {
            return Some(gov.to_string());
        }
    }
    None
}

fn is_safe_governor_name(gov: &str) -> bool {
    !gov.is_empty()
        && gov.len() <= 32
        && gov
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn governor_unit(gov: &str) -> String {
    format!(
        "# Dikelola oleh ryusupa\n\
         {GOVERNOR_MARKER}{gov}\n\
         [Unit]\n\
         Description=Ryusupa CPU governor ({gov})\n\
         \n\
         [Service]\n\
         Type=oneshot\n\
         RemainAfterExit=yes\n\
         ExecStart=/bin/sh -c 'for f in /sys/devices/system/cpu/cpu*/cpufreq/scaling_governor; do echo {gov} > \"$$f\" 2>/dev/null || true; done'\n\
         \n\
         [Install]\n\
         WantedBy=multi-user.target\n"
    )
}

pub fn governor_choices(available: &[String]) -> Vec<String> {
    let preferred = ["performance", "schedutil", "ondemand", "conservative", "powersave"];
    let mut out: Vec<String> = preferred
        .iter()
        .filter(|g| available.iter().any(|a| a == *g))
        .map(|g| g.to_string())
        .collect();
    for gov in available {
        if gov != "userspace" && !out.iter().any(|x| x == gov) {
            out.push(gov.clone());
        }
    }
    out
}

fn proc_swaps_has_zram(raw: &str) -> bool {
    raw.lines().skip(1).any(|line| {
        line.split_whitespace()
            .next()
            .map(|dev| dev.contains("zram"))
            .unwrap_or(false)
    })
}

fn zram_swap_active() -> bool {
    fs::read_to_string("/proc/swaps")
        .map(|raw| proc_swaps_has_zram(&raw))
        .unwrap_or(false)
}

fn sysctl_profile(zram_swap: bool) -> String {
    let swappiness = if zram_swap { 180 } else { 10 };
    let page_cluster = if zram_swap { 0 } else { 3 };
    format!(
        "# Dikelola oleh ryusupa - profil desktop low-latency\n\
         vm.swappiness = {swappiness}\n\
         vm.page-cluster = {page_cluster}\n\
         vm.vfs_cache_pressure = 50\n\
         vm.watermark_boost_factor = 0\n\
         vm.watermark_scale_factor = 125\n\
         vm.dirty_bytes = 268435456\n\
         vm.dirty_background_bytes = 67108864\n\
         vm.dirty_expire_centisecs = 3000\n\
         vm.dirty_writeback_centisecs = 500\n\
         kernel.sched_cfs_bandwidth_slice_us = 3000\n\
         net.core.default_qdisc = fq\n\
         net.ipv4.tcp_congestion_control = bbr\n\
         net.core.somaxconn = 4096\n\
         net.core.netdev_max_backlog = 4096\n\
         net.core.rmem_max = 16777216\n\
         net.core.wmem_max = 16777216\n\
         net.ipv4.tcp_rmem = 4096 131072 16777216\n\
         net.ipv4.tcp_wmem = 4096 65536 16777216\n\
         net.ipv4.tcp_fastopen = 3\n\
         net.ipv4.tcp_slow_start_after_idle = 0\n\
         net.ipv4.tcp_mtu_probing = 1\n\
         net.ipv4.tcp_notsent_lowat = 131072\n\
         net.ipv4.tcp_tw_reuse = 1\n\
         net.ipv4.tcp_fin_timeout = 15\n\
         net.ipv4.tcp_rfc1337 = 1\n\
         net.ipv4.tcp_max_syn_backlog = 8192\n\
         net.ipv4.ip_local_port_range = 1024 65535\n\
         net.ipv4.tcp_keepalive_time = 600\n\
         net.ipv4.tcp_keepalive_intvl = 30\n\
         net.ipv4.tcp_keepalive_probes = 5\n"
    )
}

pub fn action_progress(action: &Action, state: &TuningState) -> String {
    match action {
        Action::SetScheduler(Scheduler::Default) => "Menonaktifkan scx.service...".to_string(),
        Action::SetScheduler(sched) => {
            if !state.scx_installed {
                format!(
                    "Mengunduh scx-scheds (butuh internet) lalu mengaktifkan {}...",
                    sched.label()
                )
            } else {
                format!("Mengaktifkan {}...", sched.label())
            }
        }
        Action::Governor(Some(gov)) => format!("Mengatur CPU governor ke {gov}..."),
        Action::Governor(None) => "Melepas aturan governor Ryusupa...".to_string(),
        Action::Sysctl(true) => "Menulis & menerapkan profil sysctl desktop...".to_string(),
        Action::Sysctl(false) => "Menghapus profil sysctl Ryusupa...".to_string(),
        Action::IoScheduler(true) => "Menerapkan aturan I/O scheduler udev...".to_string(),
        Action::IoScheduler(false) => "Menghapus aturan I/O scheduler Ryusupa...".to_string(),
        Action::Journald(true) => "Membatasi log journald & restart journald...".to_string(),
        Action::Journald(false) => "Menghapus batas journald Ryusupa...".to_string(),
        Action::Zram => {
            if !state.zram_pkg {
                "Mengunduh zram-generator (butuh internet) lalu mengaktifkan ZRAM...".to_string()
            } else {
                "Mengaktifkan ZRAM swap...".to_string()
            }
        }
    }
}

pub fn plan(state: &TuningState, pending: &TuningPending) -> Vec<Action> {
    let mut actions = Vec::new();
    let scheduler_dirty = pending.scheduler != state.scheduler_active
        || (state.scheduler_active_other.is_some() && pending.scheduler == Scheduler::Default);
    if scheduler_dirty {
        actions.push(Action::SetScheduler(pending.scheduler));
    }
    if pending.governor != state.governor_managed {
        actions.push(Action::Governor(pending.governor.clone()));
    }
    if pending.sysctl != state.sysctl_on {
        actions.push(Action::Sysctl(pending.sysctl));
    }
    if pending.io != state.io_on {
        actions.push(Action::IoScheduler(pending.io));
    }
    if pending.journald != state.journald_on {
        actions.push(Action::Journald(pending.journald));
    }
    if pending.zram && !state.zram_active {
        actions.push(Action::Zram);
    }
    actions
}

fn temp_file(content: &str) -> Result<String, String> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!("ryusupa-{}-{nanos}.tmp", std::process::id()));
    fs::write(&path, content).map_err(|e| format!("Gagal menulis file sementara: {e}"))?;
    Ok(path.to_string_lossy().into_owned())
}

fn install_root_file(dest: &str, content: &str, auth: Option<&str>) -> Result<(), String> {
    let tmp = temp_file(content)?;
    let result = sudo_output(&["install", "-Dm644", &tmp, dest], auth);
    let _ = fs::remove_file(&tmp);
    result.map(|_| ())
}

fn require_systemd(feature: &str) -> Result<(), String> {
    if system::is_void() {
        Err(format!("{feature} butuh systemd (tidak tersedia di Void Linux)"))
    } else {
        Ok(())
    }
}

fn apply_scheduler(sched: Scheduler, auth: Option<&str>) -> Result<String, String> {
    require_systemd("sched_ext / scx")?;
    match sched {
        Scheduler::Default => {
            if scx_unit_present() {
                sudo_output(&["systemctl", "disable", "--now", SCX_UNIT], auth)?;
            }
            std::thread::sleep(Duration::from_millis(300));
            let state = read_trim("/sys/kernel/sched_ext/state").unwrap_or_default();
            if state == "enabled" {
                return Err(
                    "sched_ext masih aktif (scheduler lain?). Hentikan manual atau reboot"
                        .to_string(),
                );
            }
            Ok("scheduler bawaan kernel".to_string())
        }
        other => {
            if !Path::new("/sys/kernel/sched_ext/state").exists() {
                return Err("Kernel ini belum mendukung sched_ext".to_string());
            }
            let bin = other
                .binary()
                .ok_or_else(|| "Scheduler tidak dikenal".to_string())?;
            if !Path::new("/usr/bin/scx_lavd").exists() || !Path::new("/usr/bin/scx_bpfland").exists()
            {
                sudo_output(
                    &["pacman", "-S", "--noconfirm", "--needed", "scx-scheds"],
                    auth,
                )?;
            }
            if !has_bin(bin) && !Path::new(&format!("/usr/bin/{bin}")).exists() {
                return Err("Binary scx-scheds tidak ditemukan setelah instalasi".to_string());
            }
            let content = format!("# Dikelola oleh ryusupa\nSCX_SCHEDULER={bin}\n");
            install_root_file(SCX_DEFAULT_FILE, &content, auth)?;
            let _ = sudo_output(&["systemctl", "reset-failed", SCX_UNIT], auth);
            sudo_output(&["systemctl", "enable", SCX_UNIT], auth)?;
            if let Err(err) = sudo_output(&["systemctl", "restart", SCX_UNIT], auth) {
                let log = sudo_output(
                    &["journalctl", "-u", SCX_UNIT, "-n", "3", "--no-pager", "-o", "cat"],
                    auth,
                )
                .unwrap_or_default();
                let last = log
                    .lines()
                    .rev()
                    .find(|line| !line.trim().is_empty())
                    .unwrap_or(&err)
                    .trim()
                    .to_string();
                return Err(format!("scx.service gagal start: {last}"));
            }
            std::thread::sleep(Duration::from_millis(600));
            let state = read_trim("/sys/kernel/sched_ext/state").unwrap_or_default();
            if state != "enabled" {
                return Err(
                    "Scheduler gagal aktif. Cek: journalctl -u scx.service".to_string(),
                );
            }
            Ok(format!("{} aktif", other.label()))
        }
    }
}

fn apply_sysctl(enable: bool, auth: Option<&str>) -> Result<String, String> {
    if enable {
        let profile = sysctl_profile(zram_swap_active());
        install_root_file(SYSCTL_FILE, &profile, auth)?;
        let _ = sudo_output(&["rm", "-f", LEGACY_SYSCTL_FILE], auth);
        sudo_output(&["sysctl", "-p", SYSCTL_FILE], auth)?;
        Ok("profil desktop aktif".to_string())
    } else {
        sudo_output(&["rm", "-f", SYSCTL_FILE, LEGACY_SYSCTL_FILE], auth)?;
        if let Err(err) = sudo_output(&["sysctl", "--system"], auth) {
            return Err(format!("File dihapus, tapi sysctl --system error: {err}"));
        }
        Ok("profil ryusupa dihapus".to_string())
    }
}

fn apply_io(enable: bool, auth: Option<&str>) -> Result<String, String> {
    if enable {
        install_root_file(UDEV_FILE, UDEV_RULES, auth)?;
        let _ = sudo_output(&["rm", "-f", LEGACY_UDEV_FILE], auth);
    } else {
        sudo_output(&["rm", "-f", UDEV_FILE, LEGACY_UDEV_FILE], auth)?;
    }
    sudo_output(&["udevadm", "control", "--reload-rules"], auth)?;
    sudo_output(
        &["udevadm", "trigger", "--subsystem-match=block", "--action=change"],
        auth,
    )?;
    if enable {
        Ok("aturan udev aktif".to_string())
    } else {
        Ok("aturan udev dihapus".to_string())
    }
}

fn apply_governor(gov: Option<String>, auth: Option<&str>) -> Result<String, String> {
    require_systemd("CPU governor persisten")?;
    match gov {
        Some(gov) => {
            if !is_safe_governor_name(&gov) {
                return Err("Nama governor tidak valid".to_string());
            }
            let cpus = fs::read_dir("/sys/devices/system/cpu").ok().map(|entries| {
                entries
                    .flatten()
                    .filter(|e| {
                        e.file_name()
                            .to_string_lossy()
                            .strip_prefix("cpu")
                            .map(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
                            .unwrap_or(false)
                    })
                    .count()
            }).unwrap_or(0);
            if cpus == 0 {
                return Err("CPU ini tidak punya cpufreq scaling".to_string());
            }
            let available = read_trim(
                "/sys/devices/system/cpu/cpu0/cpufreq/scaling_available_governors",
            )
            .map(|raw| raw.split_whitespace().map(|s| s.to_string()).collect::<Vec<_>>())
            .unwrap_or_default();
            if available.is_empty() {
                return Err("Daftar governor CPU tidak bisa dibaca".to_string());
            }
            if !available.iter().any(|a| a == &gov) {
                return Err(format!("Governor {gov} tidak tersedia di CPU ini"));
            }
            install_root_file(GOVERNOR_UNIT, &governor_unit(&gov), auth)?;
            let _ = sudo_output(
                &["systemctl", "disable", "--now", LEGACY_GOVERNOR_UNIT_NAME],
                auth,
            );
            let _ = sudo_output(&["rm", "-f", LEGACY_GOVERNOR_UNIT], auth);
            sudo_output(&["systemctl", "daemon-reload"], auth)?;
            sudo_output(&["systemctl", "enable", GOVERNOR_UNIT_NAME], auth)?;
            if let Err(err) = sudo_output(&["systemctl", "restart", GOVERNOR_UNIT_NAME], auth) {
                return Err(format!("{GOVERNOR_UNIT_NAME} gagal start: {err}"));
            }
            std::thread::sleep(Duration::from_millis(150));
            let active = read_trim("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor")
                .unwrap_or_default();
            if active != gov {
                return Err(format!(
                    "Governor tidak berubah (sekarang: {}). Cek: systemctl status {GOVERNOR_UNIT_NAME}",
                    if active.is_empty() { "—" } else { &active }
                ));
            }
            Ok(format!("governor {gov} aktif di {cpus} core (persisten)"))
        }
        None => {
            let _ = sudo_output(
                &["systemctl", "disable", "--now", GOVERNOR_UNIT_NAME],
                auth,
            );
            let _ = sudo_output(
                &["systemctl", "disable", "--now", LEGACY_GOVERNOR_UNIT_NAME],
                auth,
            );
            sudo_output(&["rm", "-f", GOVERNOR_UNIT, LEGACY_GOVERNOR_UNIT], auth)?;
            sudo_output(&["systemctl", "daemon-reload"], auth)?;
            Ok("aturan governor Ryusupa dilepas (governor aktif tetap sampai reboot)".to_string())
        }
    }
}

fn apply_journald(enable: bool, auth: Option<&str>) -> Result<String, String> {
    require_systemd("batas journald")?;
    if enable {
        install_root_file(JOURNALD_CONF, JOURNALD_PROFILE, auth)?;
        let _ = sudo_output(&["rm", "-f", LEGACY_JOURNALD_CONF], auth);
        sudo_output(&["systemctl", "restart", "systemd-journald"], auth)?;
        let _ = sudo_output(&["journalctl", "--vacuum-size=200M"], auth);
        Ok("batas journald aktif (SystemMaxUse 200M)".to_string())
    } else {
        sudo_output(&["rm", "-f", JOURNALD_CONF, LEGACY_JOURNALD_CONF], auth)?;
        sudo_output(&["systemctl", "restart", "systemd-journald"], auth)?;
        Ok("batas journald ryusupa dihapus".to_string())
    }
}

fn apply_zram(auth: Option<&str>) -> Result<String, String> {
    require_systemd("zram-generator")?;
    if !Path::new(ZRAM_GENERATOR).exists() && !has_bin("zram-generator") {
        sudo_output(
            &["pacman", "-S", "--noconfirm", "--needed", "zram-generator"],
            auth,
        )?;
    }
    if !Path::new(ZRAM_GENERATOR).exists() {
        return Err("zram-generator belum terpasang".to_string());
    }
    if !Path::new(ZRAM_CONF).exists() && !Path::new("/usr/lib/systemd/zram-generator.conf").exists()
    {
        install_root_file(ZRAM_CONF, ZRAM_PROFILE, auth)?;
    }
    sudo_output(&["systemctl", "daemon-reload"], auth)?;
    let active = read_trim("/sys/block/zram0/disksize")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0)
        > 0;
    if !active {
        sudo_output(
            &["systemctl", "start", "systemd-zram-setup@zram0.service"],
            auth,
        )?;
        std::thread::sleep(Duration::from_millis(400));
    }
    let size = read_trim("/sys/block/zram0/disksize")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    if size == 0 {
        return Err("zram0 gagal dibuat. Cek: journalctl -u systemd-zram-setup@zram0".to_string());
    }
    Ok(format!("zram0 aktif ({})", human_size(size)))
}

pub fn apply(action: Action, auth: Option<&str>) -> Result<String, String> {
    match action {
        Action::SetScheduler(sched) => apply_scheduler(sched, auth),
        Action::Governor(gov) => apply_governor(gov, auth),
        Action::Sysctl(enable) => apply_sysctl(enable, auth),
        Action::IoScheduler(enable) => apply_io(enable, auth),
        Action::Journald(enable) => apply_journald(enable, auth),
        Action::Zram => apply_zram(auth),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_state() -> TuningState {
        TuningState {
            kernel_short: "6.12.1".to_string(),
            bore: false,
            governor: "schedutil".to_string(),
            governor_available: vec!["schedutil".to_string(), "performance".to_string()],
            governor_managed: None,
            sched_ext_supported: true,
            sched_ext_enabled: false,
            scx_installed: false,
            scx_unit: false,
            scheduler_active: Scheduler::Default,
            scheduler_active_other: None,
            scheduler_configured: Scheduler::Default,
            sysctl_on: false,
            io_on: false,
            journald_on: false,
            io_devices: Vec::new(),
            zram_active: false,
            zram_size: 0,
            zram_alg: "—".to_string(),
            zram_conf: false,
            zram_pkg: false,
        }
    }

    #[test]
    fn parses_bracket_tokens() {
        assert_eq!(bracket_token("none mq-deadline kyber [bfq]"), "bfq");
        assert_eq!(
            bracket_token("lzo-rle lzo lz4 lz4hc [zstd] deflate"),
            "zstd"
        );
        assert_eq!(bracket_token("[none]"), "none");
        assert_eq!(bracket_token("mq-deadline"), "mq-deadline");
        assert_eq!(bracket_token(""), "");
    }

    #[test]
    fn parses_scx_config() {
        assert_eq!(
            parse_scx_scheduler("# comment\nSCX_SCHEDULER=scx_lavd\n"),
            Scheduler::Lavd
        );
        assert_eq!(
            parse_scx_scheduler("SCX_SCHEDULER=\"scx_bpfland\"\n"),
            Scheduler::Bpfland
        );
        assert_eq!(
            parse_scx_scheduler("SCX_SCHEDULER=scx_cosmos\n"),
            Scheduler::Default
        );
        assert_eq!(parse_scx_scheduler(""), Scheduler::Default);
    }

    #[test]
    fn sysctl_profile_adapts_to_zram() {
        let zram = sysctl_profile(true);
        assert!(zram.contains("vm.swappiness = 180"));
        assert!(zram.contains("vm.page-cluster = 0"));
        assert!(zram.contains("kernel.sched_cfs_bandwidth_slice_us = 3000"));
        assert!(zram.contains("net.ipv4.tcp_fastopen = 3"));
        assert!(zram.contains("net.ipv4.tcp_slow_start_after_idle = 0"));

        let disk = sysctl_profile(false);
        assert!(disk.contains("vm.swappiness = 10"));
        assert!(disk.contains("vm.page-cluster = 3"));
    }

    #[test]
    fn detects_zram_in_proc_swaps() {
        let zram = "Filename\tType\tSize\tUsed\tPriority\n/dev/zram0 partition 4039676 393456 100\n";
        let disk = "Filename\tType\tSize\tUsed\tPriority\n/dev/sda2 partition 8388604 0 -2\n";
        assert!(proc_swaps_has_zram(zram));
        assert!(!proc_swaps_has_zram(disk));
        assert!(!proc_swaps_has_zram(""));
    }

    #[test]
    fn plan_only_includes_changes() {
        let state = sample_state();
        let clean = TuningPending::from_state(&state);
        assert!(plan(&state, &clean).is_empty());

        let pending = TuningPending {
            scheduler: Scheduler::Lavd,
            governor: Some("performance".to_string()),
            sysctl: true,
            io: true,
            journald: true,
            zram: true,
        };
        let actions = plan(&state, &pending);
        assert_eq!(
            actions,
            vec![
                Action::SetScheduler(Scheduler::Lavd),
                Action::Governor(Some("performance".to_string())),
                Action::Sysctl(true),
                Action::IoScheduler(true),
                Action::Journald(true),
                Action::Zram
            ]
        );
    }

    #[test]
    fn plan_skips_already_active_zram() {
        let mut state = sample_state();
        state.zram_active = true;
        let mut pending = TuningPending::from_state(&state);
        pending.zram = true;
        assert!(plan(&state, &pending).is_empty());
    }

    #[test]
    fn parses_and_builds_governor_unit() {
        let unit = governor_unit("performance");
        assert!(unit.contains("Environment=") == false);
        assert!(unit.contains("$$f"), "shell var harus di-escape untuk systemd");
        assert!(unit.contains("# RYUSUPA_GOVERNOR=performance"));
        assert_eq!(parse_governor_unit(&unit).as_deref(), Some("performance"));
        assert!(parse_governor_unit("# RYUSUPA_GOVERNOR=bad name").is_none());
        assert!(parse_governor_unit("").is_none());
        assert_eq!(
            parse_governor_unit("# Dikelola oleh ruper\n# RUPER_GOVERNOR=schedutil\n")
                .as_deref(),
            Some("schedutil")
        );
    }

    #[test]
    fn governor_choices_prioritize_responsive_and_hide_userspace() {
        let avail = vec![
            "conservative".to_string(),
            "ondemand".to_string(),
            "userspace".to_string(),
            "powersave".to_string(),
            "performance".to_string(),
            "schedutil".to_string(),
            "custom_gov".to_string(),
        ];
        assert_eq!(
            governor_choices(&avail),
            vec![
                "performance",
                "schedutil",
                "ondemand",
                "conservative",
                "powersave",
                "custom_gov"
            ]
        );
    }

    #[test]
    fn journald_profile_limits_log_size() {
        assert!(JOURNALD_PROFILE.contains("SystemMaxUse=200M"));
        assert!(JOURNALD_PROFILE.contains("RuntimeMaxUse=64M"));
        assert!(JOURNALD_PROFILE.contains("[Journal]"));
    }

    #[test]
    fn action_progress_mentions_package_download() {
        let state = sample_state();
        let sched = action_progress(&Action::SetScheduler(Scheduler::Lavd), &state);
        assert!(sched.contains("Mengunduh scx-scheds"));
        let zram = action_progress(&Action::Zram, &state);
        assert!(zram.contains("Mengunduh zram-generator"));

        let mut installed = state;
        installed.scx_installed = true;
        installed.zram_pkg = true;
        assert!(!action_progress(&Action::SetScheduler(Scheduler::Lavd), &installed)
            .contains("Mengunduh"));
        assert!(!action_progress(&Action::Zram, &installed).contains("Mengunduh"));
        assert!(action_progress(
            &Action::Governor(Some("performance".to_string())),
            &installed
        )
        .contains("performance"));
    }
}
