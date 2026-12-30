use std::env;
use std::ffi::{CStr, CString};
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::os::raw::c_char;
use std::path::Path;
use std::process::Command;

use crate::config::{Config, CustomEntry};
use crate::facts::{self, Facts};

pub struct ModuleInfo {
    pub name: &'static str,
    pub key: &'static str,
    pub icon: &'static str,
    pub description: &'static str,
}

pub const MODULES: &[ModuleInfo] = &[
    ModuleInfo { name: "title", key: "", icon: "", description: "Print user and host name" },
    ModuleInfo { name: "separator", key: "", icon: "", description: "Print a separator line" },
    ModuleInfo { name: "os", key: "OS", icon: "\u{f17c}", description: "Print operating system name" },
    ModuleInfo { name: "host", key: "Host", icon: "\u{f108}", description: "Print host product name" },
    ModuleInfo { name: "bios", key: "BIOS", icon: "\u{f2db}", description: "Print BIOS vendor and version" },
    ModuleInfo { name: "bootmgr", key: "Bootmgr", icon: "\u{f085}", description: "Print boot manager name" },
    ModuleInfo { name: "board", key: "Board", icon: "\u{f2db}", description: "Print motherboard name" },
    ModuleInfo { name: "chassis", key: "Chassis", icon: "\u{f1b2}", description: "Print chassis type" },
    ModuleInfo { name: "kernel", key: "Kernel", icon: "\u{f013}", description: "Print kernel version" },
    ModuleInfo { name: "initsystem", key: "Init System", icon: "\u{f085}", description: "Print init system name" },
    ModuleInfo { name: "uptime", key: "Uptime", icon: "\u{f017}", description: "Print system uptime" },
    ModuleInfo { name: "loadavg", key: "Load Average", icon: "\u{f0e4}", description: "Print load averages" },
    ModuleInfo { name: "processes", key: "Processes", icon: "\u{f0c9}", description: "Print running process count" },
    ModuleInfo { name: "packages", key: "Packages", icon: "\u{f487}", description: "Count installed packages" },
    ModuleInfo { name: "shell", key: "Shell", icon: "\u{f489}", description: "Print shell name and version" },
    ModuleInfo { name: "editor", key: "Editor", icon: "\u{f044}", description: "Print default text editor" },
    ModuleInfo { name: "display", key: "Display", icon: "\u{f26c}", description: "Print display resolution and refresh rate" },
    ModuleInfo { name: "brightness", key: "Brightness", icon: "\u{f185}", description: "Print screen brightness" },
    ModuleInfo { name: "monitor", key: "Monitor", icon: "\u{f108}", description: "Print monitor name and size" },
    ModuleInfo { name: "lm", key: "LM", icon: "\u{f007}", description: "Print login manager name" },
    ModuleInfo { name: "de", key: "DE", icon: "\u{f108}", description: "Print desktop environment name" },
    ModuleInfo { name: "wm", key: "WM", icon: "\u{f488}", description: "Print window manager name" },
    ModuleInfo { name: "wmtheme", key: "WM Theme", icon: "\u{f1fc}", description: "Print window manager theme" },
    ModuleInfo { name: "theme", key: "Theme", icon: "\u{f1fc}", description: "Print GTK theme name" },
    ModuleInfo { name: "icons", key: "Icons", icon: "\u{f0c9}", description: "Print icon theme name" },
    ModuleInfo { name: "font", key: "Font", icon: "\u{f031}", description: "Print UI font name" },
    ModuleInfo { name: "cursor", key: "Cursor", icon: "\u{f245}", description: "Print cursor theme and size" },
    ModuleInfo { name: "wallpaper", key: "Wallpaper", icon: "\u{f03e}", description: "Print wallpaper path" },
    ModuleInfo { name: "terminal", key: "Terminal", icon: "\u{e795}", description: "Print terminal emulator name" },
    ModuleInfo { name: "terminalfont", key: "Terminal Font", icon: "\u{f031}", description: "Print terminal font name and size" },
    ModuleInfo { name: "terminalsize", key: "Terminal Size", icon: "\u{f07c}", description: "Print terminal size" },
    ModuleInfo { name: "terminaltheme", key: "Terminal Theme", icon: "\u{f1fc}", description: "Print terminal color theme" },
    ModuleInfo { name: "cpu", key: "CPU", icon: "\u{f4bc}", description: "Print CPU name and frequency" },
    ModuleInfo { name: "cpucache", key: "CPU Cache", icon: "\u{f0c9}", description: "Print CPU cache sizes" },
    ModuleInfo { name: "cpuusage", key: "CPU Usage", icon: "\u{f0e4}", description: "Print current CPU usage" },
    ModuleInfo { name: "gpu", key: "GPU", icon: "\u{f0fb2}", description: "Print GPU name" },
    ModuleInfo { name: "top", key: "Top", icon: "\u{f062}", description: "Print top CPU process" },
    ModuleInfo { name: "codec", key: "Codec", icon: "\u{f008}", description: "Print video acceleration support" },
    ModuleInfo { name: "memory", key: "Memory", icon: "\u{efc5}", description: "Print system memory usage" },
    ModuleInfo { name: "physicalmemory", key: "Physical Memory", icon: "\u{f2db}", description: "Print installed physical memory" },
    ModuleInfo { name: "swap", key: "Swap", icon: "\u{f0c7}", description: "Print swap usage" },
    ModuleInfo { name: "disk", key: "Disk", icon: "\u{f0a0}", description: "Print filesystem usage" },
    ModuleInfo { name: "btrfs", key: "Btrfs", icon: "\u{f0a0}", description: "Print Btrfs filesystem usage" },
    ModuleInfo { name: "zpool", key: "Zpool", icon: "\u{f0a0}", description: "Print ZFS pool names" },
    ModuleInfo { name: "battery", key: "Battery", icon: "\u{f240}", description: "Print battery status" },
    ModuleInfo { name: "poweradapter", key: "Power Adapter", icon: "\u{f1e6}", description: "Print power adapter status" },
    ModuleInfo { name: "powerprofile", key: "Power Profile", icon: "\u{f1e6}", description: "Print power profile" },
    ModuleInfo { name: "player", key: "Player", icon: "\u{f04b}", description: "Print active media player" },
    ModuleInfo { name: "media", key: "Media", icon: "\u{f001}", description: "Print currently playing media" },
    ModuleInfo { name: "publicip", key: "Public IP", icon: "\u{f0ac}", description: "Print public IP address" },
    ModuleInfo { name: "localip", key: "Local IP", icon: "\u{f0ac}", description: "Print local IP address" },
    ModuleInfo { name: "dns", key: "DNS", icon: "\u{f0ac}", description: "Print DNS servers" },
    ModuleInfo { name: "wifi", key: "Wifi", icon: "\u{f1eb}", description: "Print Wi-Fi interface and signal" },
    ModuleInfo { name: "datetime", key: "Date & Time", icon: "\u{f073}", description: "Print current date and time" },
    ModuleInfo { name: "locale", key: "Locale", icon: "\u{f1ab}", description: "Print system locale" },
    ModuleInfo { name: "vulkan", key: "Vulkan", icon: "\u{f0fb2}", description: "Print Vulkan drivers" },
    ModuleInfo { name: "opencl", key: "OpenCL", icon: "\u{f0fb2}", description: "Print OpenCL drivers" },
    ModuleInfo { name: "users", key: "Users", icon: "\u{f0c0}", description: "Print logged in users" },
    ModuleInfo { name: "bluetooth", key: "Bluetooth", icon: "\u{f294}", description: "Print Bluetooth controllers" },
    ModuleInfo { name: "bluetoothradio", key: "Bluetooth Radio", icon: "\u{f294}", description: "Print Bluetooth radio state" },
    ModuleInfo { name: "sound", key: "Sound", icon: "\u{f028}", description: "Print sound cards" },
    ModuleInfo { name: "camera", key: "Camera", icon: "\u{f030}", description: "Print camera devices" },
    ModuleInfo { name: "gamepad", key: "Gamepad", icon: "\u{f11b}", description: "Print gamepad devices" },
    ModuleInfo { name: "mouse", key: "Mouse", icon: "\u{f245}", description: "Print mice and touchpads" },
    ModuleInfo { name: "keyboard", key: "Keyboard", icon: "\u{f11c}", description: "Print keyboards" },
    ModuleInfo { name: "npu", key: "NPU", icon: "\u{f2db}", description: "Print neural processing unit" },
    ModuleInfo { name: "weather", key: "Weather", icon: "\u{f185}", description: "Print current weather" },
    ModuleInfo { name: "netio", key: "Net IO", icon: "\u{f0e4}", description: "Print total network traffic" },
    ModuleInfo { name: "diskio", key: "Disk IO", icon: "\u{f0a0}", description: "Print total disk traffic" },
    ModuleInfo { name: "physicaldisk", key: "Physical Disk", icon: "\u{f0a0}", description: "Print physical disks" },
    ModuleInfo { name: "tpm", key: "TPM", icon: "\u{f3ed}", description: "Print TPM version" },
    ModuleInfo { name: "version", key: "Version", icon: "\u{f05e}", description: "Print ryufetch version" },
    ModuleInfo { name: "user", key: "User", icon: "\u{f007}", description: "Print current user name" },
    ModuleInfo { name: "custom", key: "Custom", icon: "\u{f02b}", description: "Print custom entries from config" },
    ModuleInfo { name: "break", key: "", icon: "", description: "Print an empty line" },
    ModuleInfo { name: "colors", key: "", icon: "", description: "Print terminal 16-color palette" },
];

pub fn module_info(name: &str) -> Option<&'static ModuleInfo> {
    MODULES
        .iter()
        .find(|info| info.name.eq_ignore_ascii_case(name.trim()))
}

#[derive(Debug, Clone)]
pub enum LineKind {
    Normal,
    Title { user: String, host: String },
    Break,
    Separator,
    Colors,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub module: String,
    pub kind: LineKind,
    pub key: Option<String>,
    pub icon: Option<&'static str>,
    pub plain: String,
    pub colored: String,
}

struct Value {
    plain: String,
    colored: String,
    key_suffix: Option<String>,
}

impl Value {
    fn plain(s: String) -> Self {
        let colored = s.clone();
        Self {
            plain: s,
            colored,
            key_suffix: None,
        }
    }

    fn with_percent(prefix: &str, suffix: &str, pct: u8) -> Self {
        Self {
            plain: format!("{prefix}{pct}%{suffix}"),
            colored: format!("{prefix}{}{suffix}", pct_ansi(pct)),
            key_suffix: None,
        }
    }

    fn with_suffix(mut self, suffix: String) -> Self {
        self.key_suffix = Some(suffix);
        self
    }
}

fn custom_index(name: &str) -> Option<usize> {
    let rest = name.strip_prefix("custom")?;
    if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    rest.parse().ok()
}

pub fn is_valid_module_name(name: &str) -> bool {
    module_info(name).is_some() || custom_index(name.trim().to_ascii_lowercase().as_str()).is_some()
}

pub fn build_entries(modules: &[String], facts: &Facts, cfg: &Config) -> Vec<Entry> {
    let mut entries = Vec::new();
    for raw in modules {
        let name = raw.trim().to_ascii_lowercase();
        if name.is_empty() {
            continue;
        }
        let indexed_custom = custom_index(&name);
        let lookup = if indexed_custom.is_some() { "custom" } else { name.as_str() };
        let Some(info) = module_info(lookup) else {
            continue;
        };
        match lookup {
            "break" => entries.push(Entry {
                module: "break".to_string(),
                kind: LineKind::Break,
                key: None,
                icon: None,
                plain: String::new(),
                colored: String::new(),
            }),
            "separator" => entries.push(Entry {
                module: name,
                kind: LineKind::Separator,
                key: None,
                icon: None,
                plain: String::new(),
                colored: String::new(),
            }),
            "colors" => {
                let key = cfg.key_for(&name);
                entries.push(Entry {
                    module: name,
                    kind: LineKind::Colors,
                    key: if key.is_empty() { None } else { Some(key) },
                    icon: None,
                    plain: String::new(),
                    colored: String::new(),
                });
            }
            "title" => entries.push(Entry {
                module: name,
                kind: LineKind::Title {
                    user: facts.user.clone(),
                    host: facts.hostname.clone(),
                },
                key: None,
                icon: None,
                plain: format!("{}@{}", facts.user, facts.hostname),
                colored: String::new(),
            }),
            "custom" => {
                let indices: Vec<usize> = match indexed_custom {
                    Some(index) => (index < cfg.custom.len()).then_some(index).into_iter().collect(),
                    None => (0..cfg.custom.len()).collect(),
                };
                for idx in indices {
                    let custom: &CustomEntry = &cfg.custom[idx];
                    if let Some(value) = run_custom(&custom.value, custom.is_command, facts) {
                        let key = if custom.key.is_empty() {
                            None
                        } else {
                            Some(custom.key.clone())
                        };
                        entries.push(Entry {
                            module: format!("custom{idx}"),
                            kind: LineKind::Normal,
                            key,
                            icon: if info.icon.is_empty() { None } else { Some(info.icon) },
                            plain: value.clone(),
                            colored: value,
                        });
                    }
                }
            }
            _ => {
                let Some(mut value) = detect_module(&name, facts, cfg) else {
                    continue;
                };
                let default_key = info.key;
                let custom_key = cfg
                    .keys
                    .get(&name)
                    .is_some_and(|k| !k.is_empty() && k != default_key);
                let mut key = cfg.key_for(&name);
                if let Some(suffix) = value.key_suffix.take() {
                    if custom_key {
                        if name == "localip" {
                            value.plain = format!("{} ({suffix})", value.plain);
                            value.colored = format!("{} ({suffix})", value.colored);
                        }
                    } else if !key.is_empty() {
                        key = format!("{key} ({suffix})");
                    }
                }
                entries.push(Entry {
                    module: name,
                    kind: LineKind::Normal,
                    key: if key.is_empty() { None } else { Some(key) },
                    icon: if info.icon.is_empty() { None } else { Some(info.icon) },
                    plain: value.plain,
                    colored: value.colored,
                });
            }
        }
    }
    entries
}

fn detect_module(name: &str, facts: &Facts, cfg: &Config) -> Option<Value> {
    match name {
        "os" => Some(Value::plain(facts.os.display_name())),
        "kernel" => Some(Value::plain(format!(
            "{} {}",
            facts.kernel_name, facts.kernel_release
        ))),
        "host" => detect_host().map(Value::plain),
        "bios" => detect_bios().map(Value::plain),
        "bootmgr" => detect_bootmgr().map(Value::plain),
        "board" => detect_board().map(Value::plain),
        "chassis" => detect_chassis().map(Value::plain),
        "user" => Some(Value::plain(facts.user.clone())),
        "wm" => facts::detect_wm().map(Value::plain),
        "de" => facts::detect_de().map(Value::plain),
        "lm" => detect_login_manager().map(Value::plain),
        "terminal" => Some(Value::plain(facts::detect_terminal())),
        "shell" => detect_shell().map(Value::plain),
        "cpu" => detect_cpu().map(Value::plain),
        "cpucache" => detect_cpucache().map(Value::plain),
        "cpuusage" => detect_cpuusage(),
        "gpu" => detect_gpu().map(Value::plain),
        "top" => detect_top().map(Value::plain),
        "codec" => detect_codec().map(Value::plain),
        "memory" => detect_memory(),
        "physicalmemory" => detect_physicalmemory().map(Value::plain),
        "swap" => detect_swap(),
        "uptime" => Some(Value::plain(facts.uptime_text())),
        "packages" => detect_packages().map(Value::plain),
        "display" => detect_display().map(Value::plain),
        "brightness" => detect_brightness(),
        "monitor" => detect_monitor().map(Value::plain),
        "wallpaper" => detect_wallpaper().map(Value::plain),
        "terminalsize" => detect_terminalsize().map(Value::plain),
        "terminaltheme" => detect_terminaltheme().map(Value::plain),
        "datetime" => detect_datetime(cfg).map(Value::plain),
        "localip" => detect_localip(),
        "publicip" => detect_publicip().map(Value::plain),
        "dns" => detect_dns().map(Value::plain),
        "wifi" => detect_wifi().map(Value::plain),
        "disk" => detect_disk(&cfg.disk_mount),
        "btrfs" => detect_fs_type("btrfs"),
        "zpool" => detect_zpool().map(Value::plain),
        "battery" => detect_battery().map(Value::plain),
        "loadavg" => detect_loadavg().map(Value::plain),
        "poweradapter" => detect_poweradapter().map(Value::plain),
        "powerprofile" => detect_powerprofile().map(Value::plain),
        "player" => detect_player().map(Value::plain),
        "media" => detect_media().map(Value::plain),
        "vulkan" => detect_vulkan().map(Value::plain),
        "opencl" => detect_opencl().map(Value::plain),
        "users" => detect_users().map(Value::plain),
        "bluetooth" => detect_bluetooth().map(Value::plain),
        "bluetoothradio" => detect_bluetoothradio().map(Value::plain),
        "sound" => detect_sound().map(Value::plain),
        "camera" => detect_camera().map(Value::plain),
        "gamepad" => detect_input_kind(InputKind::Gamepad).map(Value::plain),
        "mouse" => detect_input_kind(InputKind::Mouse).map(Value::plain),
        "keyboard" => detect_input_kind(InputKind::Keyboard).map(Value::plain),
        "npu" => detect_npu().map(Value::plain),
        "weather" => detect_weather().map(Value::plain),
        "netio" => detect_netio().map(Value::plain),
        "diskio" => detect_diskio().map(Value::plain),
        "physicaldisk" => detect_physicaldisk().map(Value::plain),
        "tpm" => detect_tpm().map(Value::plain),
        "wmtheme" => detect_wmtheme().map(Value::plain),
        "theme" => detect_theme().map(Value::plain),
        "icons" => detect_icons().map(Value::plain),
        "font" => detect_font().map(Value::plain),
        "cursor" => detect_cursor().map(Value::plain),
        "terminalfont" => detect_terminalfont().map(Value::plain),
        "locale" => detect_locale().map(Value::plain),
        "editor" => detect_editor().map(Value::plain),
        "initsystem" => detect_initsystem().map(Value::plain),
        "processes" => detect_processes().map(Value::plain),
        "version" => Some(Value::plain(format!("ryufetch {}", env!("CARGO_PKG_VERSION")))),
        _ => None,
    }
}

fn run_custom(value: &str, is_command: bool, facts: &Facts) -> Option<String> {
    let shell_name = detect_shell_name().unwrap_or_else(|| "unknown".to_string());
    let expand = |input: &str| {
        input
            .replace("{user}", &facts.user)
            .replace("{host}", &facts.hostname)
            .replace("{distro}", facts.distro())
            .replace("{krn}", &facts.kernel_release)
            .replace("{kernel}", &facts.kernel_release)
            .replace("{uptime}", &facts.uptime_text())
            .replace("{shell}", &shell_name)
    };

    if is_command {
        let cmd = expand(value);
        let output = Command::new("/bin/sh").arg("-c").arg(&cmd).output().ok()?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            let err = err.trim();
            if err.is_empty() {
                return None;
            }
            return Some(format!("error: {err}"));
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let joined = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        if joined.is_empty() {
            None
        } else {
            Some(joined)
        }
    } else {
        let text = expand(value);
        if text.trim().is_empty() {
            None
        } else {
            Some(text)
        }
    }
}

fn pct_ansi(pct: u8) -> String {
    let code = if pct < 50 {
        "32"
    } else if pct < 80 {
        "93"
    } else {
        "91"
    };
    format!("\x1b[{code}m{pct}%\x1b[0m")
}

fn percent(used: u64, total: u64) -> u8 {
    if total == 0 {
        return 0;
    }
    (((used as f64 / total as f64) * 100.0).round() as u64).min(100) as u8
}

fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.2} {}", UNITS[unit])
}

fn detect_host() -> Option<String> {
    let invalid = [
        "",
        "System Product Name",
        "System manufacturer",
        "To be filled by O.E.M.",
        "To Be Filled By O.E.M.",
        "Default string",
        "Not Specified",
        "Unknown",
        "None",
        "O.E.M.",
    ];
    for path in [
        "/sys/devices/virtual/dmi/id/product_name",
        "/sys/devices/virtual/dmi/id/board_name",
        "/sys/firmware/devicetree/base/model",
    ] {
        if let Ok(text) = fs::read_to_string(path) {
            let value = text.trim_matches(|c: char| c == '\0' || c.is_whitespace());
            if !invalid.iter().any(|bad| value.eq_ignore_ascii_case(bad)) && !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

fn parse_cpu_range(s: &str) -> usize {
    let mut count = 0usize;
    for part in s.trim().split(',') {
        if let Some((a, b)) = part.split_once('-') {
            if let (Ok(a), Ok(b)) = (a.trim().parse::<usize>(), b.trim().parse::<usize>()) {
                count += b.saturating_sub(a) + 1;
            }
        } else if !part.trim().is_empty() && part.trim().parse::<usize>().is_ok() {
            count += 1;
        }
    }
    count
}

fn cpu_threads() -> usize {
    for path in ["/sys/devices/system/cpu/online", "/sys/devices/system/cpu/possible"] {
        if let Ok(s) = fs::read_to_string(path) {
            let n = parse_cpu_range(&s);
            if n > 0 {
                return n;
            }
        }
    }
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1)
}

fn parse_freq_ghz(value: &str) -> Option<f64> {
    let lower = value.trim().trim_end_matches('@').trim().to_lowercase();
    if let Some(num) = lower.strip_suffix("ghz") {
        num.trim().parse::<f64>().ok()
    } else if let Some(num) = lower.strip_suffix("mhz") {
        num.trim().parse::<f64>().ok().map(|v| v / 1000.0)
    } else {
        None
    }
}

fn detect_cpu() -> Option<String> {
    let file = File::open("/proc/cpuinfo").ok()?;
    let mut reader = BufReader::new(file);
    let mut line = String::new();
    let mut model = String::new();
    let mut fallback_model = String::new();
    let mut cpu_mhz: Option<f64> = None;
    let mut saw_processor = false;
    loop {
        line.clear();
        if reader.read_line(&mut line).ok()? == 0 {
            break;
        }
        let line = line.trim_end();
        if line.starts_with("processor") {
            if saw_processor {
                break;
            }
            saw_processor = true;
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        match key {
            "model name" if model.is_empty() && !value.is_empty() => model = value.to_string(),
            "Hardware" | "Processor" if fallback_model.is_empty() && !value.is_empty() => {
                fallback_model = value.to_string();
            }
            "cpu MHz" if cpu_mhz.is_none() => cpu_mhz = value.parse::<f64>().ok(),
            _ => {}
        }
    }
    let (model, model_freq) = if model.is_empty() {
        (fallback_model, None)
    } else {
        match model.split_once('@') {
            Some((name, freq)) => (name.trim().to_string(), parse_freq_ghz(freq)),
            None => (model, None),
        }
    };
    let model = model.replace(" CPU ", " ").trim().to_string();
    if model.is_empty() {
        return None;
    }

    let freq_ghz = fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq")
        .or_else(|_| fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/scaling_max_freq"))
        .ok()
        .and_then(|s| s.trim().parse::<f64>().ok())
        .map(|khz| khz / 1_000_000.0)
        .filter(|v| *v > 0.0)
        .or(model_freq)
        .or_else(|| cpu_mhz.map(|mhz| mhz / 1000.0));

    let threads = cpu_threads();
    match freq_ghz {
        Some(ghz) => Some(format!("{model} ({threads}) @ {ghz:.2} GHz")),
        None => Some(format!("{model} ({threads})")),
    }
}

const GPU_PREFIXES: &[&str] = &[
    "Advanced Micro Devices, Inc. [AMD/ATI] ",
    "Advanced Micro Devices, Inc. [AMD] ",
    "Advanced Micro Devices, Inc. ",
    "Advanced Micro Devices Inc. [AMD/ATI] ",
    "[AMD/ATI] ",
    "[AMD] ",
    "NVIDIA Corporation ",
    "Intel Corporation ",
];

fn lookup_pci_name(vendor: &str, device: &str) -> Option<String> {
    let path = if Path::new("/usr/share/hwdata/pci.ids").is_file() {
        "/usr/share/hwdata/pci.ids"
    } else {
        "/usr/share/misc/pci.ids"
    };
    let file = File::open(path).ok()?;
    let mut reader = BufReader::new(file);
    let vendor_prefix = format!("{vendor}  ");
    let device_prefix = format!("\t{device}  ");
    let mut pending = Vec::with_capacity(160);
    let mut in_vendor = false;

    loop {
        pending.clear();
        if reader.read_until(b'\n', &mut pending).ok()? == 0 {
            break;
        }
        while matches!(pending.last(), Some(b'\n' | b'\r')) {
            pending.pop();
        }
        let line = pending.as_slice();
        if !in_vendor {
            if line.starts_with(vendor_prefix.as_bytes()) {
                in_vendor = true;
            }
        } else if line.starts_with(device_prefix.as_bytes()) {
            let name = String::from_utf8_lossy(&line[device_prefix.len()..]);
            return Some(name.trim().to_string());
        } else if !line.starts_with(b"\t") && !line.starts_with(b"#") && !line.is_empty() {
            break;
        }
    }
    None
}

fn strip_gpu_prefix(s: &str) -> String {
    for prefix in GPU_PREFIXES {
        if let Some(rest) = s.strip_prefix(prefix) {
            return rest.to_string();
        }
    }
    s.to_string()
}

fn clean_gpu_name(raw: &str, vendor: &str) -> String {
    let mut s = raw;
    if let Some(idx) = s.find(" (rev ") {
        s = &s[..idx];
    }
    let trimmed = s.trim();
    let mut name = strip_gpu_prefix(trimmed).trim().to_string();

    if name.contains("Oland XT") {
        return "AMD Radeon R5 340 [Discrete]".to_string();
    }

    if let (Some(open), Some(close)) = (name.find('['), name.find(']')) {
        if open < close {
            let inside = &name[open + 1..close];
            if inside.contains('/') {
                let first = inside
                    .split('/')
                    .next()
                    .unwrap_or(inside)
                    .trim()
                    .replace(" OEM", "");
                let before = name[..open].trim().to_string();
                name = if before.is_empty() {
                    first
                } else {
                    format!("{before} {first}")
                };
            }
        }
    }

    if vendor == "1002" && !name.starts_with("AMD") {
        name = format!("AMD {name}");
    } else if vendor == "10de" && !name.starts_with("NVIDIA") {
        name = format!("NVIDIA {name}");
    }
    if vendor == "8086" && !name.starts_with("Intel") {
        name = format!("Intel {name}");
    }

    if !name.contains("[Discrete]") && !name.contains("[Integrated]") {
        let kind = if vendor == "8086" { "[Integrated]" } else { "[Discrete]" };
        name = format!("{name} {kind}");
    }
    name
}

fn fallback_gpu_name(vendor: &str, device: &str) -> String {
    match vendor {
        "1002" => "AMD GPU [Discrete]".to_string(),
        "10de" => "NVIDIA GPU [Discrete]".to_string(),
        "8086" => "Intel GPU [Integrated]".to_string(),
        _ => format!("GPU {vendor}:{device}"),
    }
}

fn detect_gpu() -> Option<String> {
    let entries = fs::read_dir("/sys/bus/pci/devices").ok()?;
    let mut devices: Vec<(u8, String, String)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let class = fs::read_to_string(path.join("class"))
            .ok()
            .and_then(|s| u32::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok())
            .unwrap_or(0);
        if (class >> 16) != 0x03 {
            continue;
        }
        let priority = match (class >> 8) & 0xff {
            0x00 => 0u8,
            0x02 => 1,
            0x80 => 2,
            _ => 3,
        };
        let vendor = fs::read_to_string(path.join("vendor"))
            .ok()
            .map(|s| s.trim().trim_start_matches("0x").to_ascii_lowercase())
            .unwrap_or_default();
        let device = fs::read_to_string(path.join("device"))
            .ok()
            .map(|s| s.trim().trim_start_matches("0x").to_ascii_lowercase())
            .unwrap_or_default();
        if vendor.is_empty() || device.is_empty() {
            continue;
        }
        devices.push((priority, vendor, device));
    }
    devices.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let (_, vendor, device) = devices.first()?;
    let name = lookup_pci_name(vendor, device)
        .map(|raw| clean_gpu_name(&raw, vendor))
        .unwrap_or_else(|| fallback_gpu_name(vendor, device));
    Some(name)
}

#[derive(Default)]
struct MemInfo {
    mem_total: u64,
    mem_available: u64,
    mem_free: u64,
    buffers: u64,
    cached: u64,
    swap_total: u64,
    swap_free: u64,
}

fn read_meminfo() -> MemInfo {
    let mut info = MemInfo::default();
    let text = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    for line in text.lines() {
        let Some((key, rest)) = line.split_once(':') else {
            continue;
        };
        let kb = rest
            .split_whitespace()
            .next()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0);
        match key.trim() {
            "MemTotal" => info.mem_total = kb,
            "MemAvailable" => info.mem_available = kb,
            "MemFree" => info.mem_free = kb,
            "Buffers" => info.buffers = kb,
            "Cached" => info.cached = kb,
            "SwapTotal" => info.swap_total = kb,
            "SwapFree" => info.swap_free = kb,
            _ => {}
        }
    }
    info
}

fn detect_memory() -> Option<Value> {
    let info = read_meminfo();
    if info.mem_total == 0 {
        return None;
    }
    let available = if info.mem_available > 0 {
        info.mem_available
    } else {
        info.mem_free + info.buffers + info.cached
    };
    let used_kb = info.mem_total.saturating_sub(available);
    let total_bytes = info.mem_total.saturating_mul(1024);
    let used_bytes = used_kb.saturating_mul(1024);
    let pct = percent(used_bytes, total_bytes);
    let prefix = format!("{} / {} (", format_size(used_bytes), format_size(total_bytes));
    Some(Value::with_percent(&prefix, ")", pct))
}

fn detect_swap() -> Option<Value> {
    let info = read_meminfo();
    if info.swap_total == 0 {
        return None;
    }
    let used_kb = info.swap_total.saturating_sub(info.swap_free);
    let total_bytes = info.swap_total.saturating_mul(1024);
    let used_bytes = used_kb.saturating_mul(1024);
    let pct = percent(used_bytes, total_bytes);
    let prefix = format!("{} / {} (", format_size(used_bytes), format_size(total_bytes));
    Some(Value::with_percent(&prefix, ")", pct))
}

fn count_pacman() -> usize {
    let Ok(entries) = fs::read_dir("/var/lib/pacman/local") else {
        return 0;
    };
    entries
        .flatten()
        .filter(|entry| entry.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .count()
}

fn count_xbps() -> usize {
    let Ok(out) = Command::new("xbps-query")
        .arg("-l")
        .env("LC_ALL", "C")
        .stderr(std::process::Stdio::null())
        .output()
    else {
        return 0;
    };
    if !out.status.success() {
        return 0;
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|line| line.starts_with("ii "))
        .count()
}

fn count_flatpak(base: &Path) -> usize {
    let mut count = 0usize;
    for kind in ["app", "runtime"] {
        let Ok(ids) = fs::read_dir(base.join(kind)) else {
            continue;
        };
        for id in ids.flatten() {
            if !id.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let id_name = id.file_name();
            if id_name.to_string_lossy().ends_with(".Locale") {
                continue;
            }
            let Ok(arches) = fs::read_dir(id.path()) else {
                continue;
            };
            for arch in arches.flatten() {
                if !arch.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    continue;
                }
                let Ok(branches) = fs::read_dir(arch.path()) else {
                    continue;
                };
                count += branches
                    .flatten()
                    .filter(|b| b.file_type().map(|t| t.is_dir()).unwrap_or(false))
                    .count();
            }
        }
    }
    count
}

fn count_lines_prefix(path: &str, prefix: &str) -> usize {
    let Ok(file) = File::open(path) else {
        return 0;
    };
    BufReader::new(file)
        .lines()
        .map_while(Result::ok)
        .filter(|line| line.starts_with(prefix))
        .count()
}

fn detect_packages() -> Option<String> {
    let mut counts: Vec<(usize, &'static str)> = Vec::new();
    let pacman = count_pacman();
    if pacman > 0 {
        counts.push((pacman, "pacman"));
    }
    let xbps = count_xbps();
    if xbps > 0 {
        counts.push((xbps, "xbps"));
    }
    if let Some(home) = env::var_os("HOME").filter(|v| !v.is_empty()) {
        let n = count_flatpak(&Path::new(&home).join(".local/share/flatpak"));
        if n > 0 {
            counts.push((n, "flatpak-user"));
        }
    }
    let flatpak_system = count_flatpak(Path::new("/var/lib/flatpak"));
    if flatpak_system > 0 {
        counts.push((flatpak_system, "flatpak-system"));
    }
    if Path::new("/var/lib/dpkg/status").is_file() {
        let n = count_lines_prefix("/var/lib/dpkg/status", "Package: ");
        if n > 0 {
            counts.push((n, "dpkg"));
        }
    }
    if Path::new("/lib/apk/db/installed").is_file() {
        let n = count_lines_prefix("/lib/apk/db/installed", "P:");
        if n > 0 {
            counts.push((n, "apk"));
        }
    }
    if let Ok(entries) = fs::read_dir("/var/lib/snapd/snaps") {
        let n = entries
            .flatten()
            .filter(|e| {
                e.file_type().map(|t| t.is_file()).unwrap_or(false)
                    && e.file_name().to_string_lossy().ends_with(".snap")
            })
            .count();
        if n > 0 {
            counts.push((n, "snap"));
        }
    }
    if counts.is_empty() {
        return None;
    }
    counts.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(b.1)));
    Some(
        counts
            .iter()
            .map(|(n, label)| format!("{n} ({label})"))
            .collect::<Vec<_>>()
            .join(", "),
    )
}

fn detect_shell_name() -> Option<String> {
    for comm in facts::ancestor_comms() {
        let name = comm.trim_start_matches('-');
        if facts::is_shell_name(name) {
            return Some(name.to_ascii_lowercase());
        }
    }
    env::var("SHELL").ok().and_then(|path| {
        Path::new(&path)
            .file_name()
            .map(|n| n.to_string_lossy().trim_start_matches('-').to_ascii_lowercase())
            .filter(|n| !n.is_empty())
    })
}

fn extract_version(text: &str) -> Option<String> {
    for token in text.split_whitespace() {
        let Some(start) = token.find(|c: char| c.is_ascii_digit()) else {
            continue;
        };
        let rest = &token[start..];
        let end = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(rest.len());
        let candidate = rest[..end].trim_matches('.');
        if candidate.contains('.') && candidate.chars().any(|c| c.is_ascii_digit()) && !candidate.contains("..") {
            return Some(candidate.to_string());
        }
    }
    None
}

fn detect_shell() -> Option<String> {
    let name = detect_shell_name()?;
    let version = Command::new(&name)
        .arg("--version")
        .output()
        .ok()
        .and_then(|output| {
            let bytes = if !output.stdout.is_empty() {
                output.stdout
            } else {
                output.stderr
            };
            extract_version(&String::from_utf8_lossy(&bytes))
        });
    Some(match version {
        Some(v) => format!("{name} {v}"),
        None => name,
    })
}

fn detect_datetime(cfg: &Config) -> Option<String> {
    let mut now: libc::time_t = 0;
    unsafe {
        libc::time(&mut now);
    }
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { !libc::localtime_r(&now, &mut tm).is_null() };
    if !ok {
        return None;
    }
    if let Ok(fmt) = CString::new(cfg.datetime_format.as_str()) {
        let mut buf = [0 as c_char; 160];
        let n = unsafe { libc::strftime(buf.as_mut_ptr(), buf.len(), fmt.as_ptr(), &tm) };
        if n > 0 {
            let bytes =
                unsafe { std::slice::from_raw_parts(buf.as_ptr() as *const u8, n) };
            return Some(String::from_utf8_lossy(bytes).into_owned());
        }
    }
    Some(format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec
    ))
}

fn default_iface() -> Option<String> {
    let text = fs::read_to_string("/proc/net/route").ok()?;
    let mut best: Option<(u32, String)> = None;
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 8 || fields[1] != "00000000" {
            continue;
        }
        let flags = u32::from_str_radix(fields[3], 16).unwrap_or(0);
        if flags & 0x1 == 0 {
            continue;
        }
        let metric = fields[6].parse::<u32>().unwrap_or(u32::MAX);
        if best.as_ref().is_none_or(|(m, _)| metric < *m) {
            best = Some((metric, fields[0].to_string()));
        }
    }
    best.map(|(_, iface)| iface)
}

fn ipv4_addrs() -> Vec<(String, String, u32)> {
    let mut result = Vec::new();
    unsafe {
        let mut ifap: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut ifap) != 0 || ifap.is_null() {
            return result;
        }
        let mut cur = ifap;
        while !cur.is_null() {
            let ifa = &*cur;
            if !ifa.ifa_addr.is_null()
                && (*ifa.ifa_addr).sa_family == libc::AF_INET as libc::sa_family_t
            {
                let flags = ifa.ifa_flags;
                let up = flags & libc::IFF_UP as u32 != 0;
                let loopback = flags & libc::IFF_LOOPBACK as u32 != 0;
                if up && !loopback && !ifa.ifa_name.is_null() {
                    let name = CStr::from_ptr(ifa.ifa_name).to_string_lossy().into_owned();
                    let sin = &*(ifa.ifa_addr as *const libc::sockaddr_in);
                    let addr_bytes = sin.sin_addr.s_addr.to_ne_bytes();
                    let ip = format!(
                        "{}.{}.{}.{}",
                        addr_bytes[0], addr_bytes[1], addr_bytes[2], addr_bytes[3]
                    );
                    let prefix: u32 = if !ifa.ifa_netmask.is_null() {
                        let mask = &*(ifa.ifa_netmask as *const libc::sockaddr_in);
                        mask.sin_addr
                            .s_addr
                            .to_ne_bytes()
                            .iter()
                            .map(|b| b.count_ones())
                            .sum()
                    } else {
                        32
                    };
                    result.push((name, ip, prefix));
                }
            }
            cur = ifa.ifa_next;
        }
        libc::freeifaddrs(ifap);
    }
    result
}

fn detect_localip() -> Option<Value> {
    let addrs = ipv4_addrs();
    if addrs.is_empty() {
        return None;
    }
    let wanted = default_iface();
    let picked = wanted
        .as_ref()
        .and_then(|want| addrs.iter().find(|(name, _, _)| name == want))
        .or_else(|| addrs.first())?;
    let (iface, ip, prefix) = picked;
    Some(Value::plain(format!("{ip}/{prefix}")).with_suffix(iface.clone()))
}

fn fstype_for_mount(mount: &str) -> Option<String> {
    let text = fs::read_to_string("/proc/mounts").ok()?;
    for line in text.lines() {
        let mut fields = line.split_whitespace();
        let _device = fields.next()?;
        let point = fields.next()?;
        let fstype = fields.next()?;
        if point == mount {
            return Some(fstype.to_string());
        }
    }
    None
}

fn detect_disk(mount: &str) -> Option<Value> {
    let c_mount = CString::new(mount).ok()?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c_mount.as_ptr(), &mut st) } != 0 {
        return None;
    }
    let frsize = if st.f_frsize > 0 { st.f_frsize } else { st.f_bsize };
    let total = (st.f_blocks as u64).saturating_mul(frsize as u64);
    let used = (st.f_blocks as u64)
        .saturating_sub(st.f_bfree as u64)
        .saturating_mul(frsize as u64);
    if total == 0 {
        return None;
    }
    let pct = percent(used, total);
    let fstype = fstype_for_mount(mount).unwrap_or_else(|| "unknown".to_string());
    let prefix = format!("{} / {} (", format_size(used), format_size(total));
    let suffix = format!(") - {fstype}");
    Some(Value::with_percent(&prefix, &suffix, pct).with_suffix(mount.to_string()))
}

fn detect_battery() -> Option<String> {
    let entries = fs::read_dir("/sys/class/power_supply").ok()?;
    let mut names: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("BAT") || name.starts_with("battery"))
        .collect();
    names.sort();
    for name in names {
        let base = Path::new("/sys/class/power_supply").join(&name);
        let Some(capacity) = fs::read_to_string(base.join("capacity"))
            .ok()
            .and_then(|s| s.trim().parse::<u8>().ok())
        else {
            continue;
        };
        let status = fs::read_to_string(base.join("status"))
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| "Unknown".to_string());
        return Some(format!("{capacity}% ({status})"));
    }
    None
}

fn detect_loadavg() -> Option<String> {
    let text = fs::read_to_string("/proc/loadavg").ok()?;
    let vals: Vec<f64> = text
        .split_whitespace()
        .take(3)
        .filter_map(|v| v.parse::<f64>().ok())
        .collect();
    if vals.len() < 3 {
        return None;
    }
    Some(format!("{:.2}, {:.2}, {:.2}", vals[0], vals[1], vals[2]))
}

fn edid_refresh(path: &Path) -> Option<u32> {
    let data = fs::read(path).ok()?;
    if data.len() < 72 {
        return None;
    }
    let d = &data[54..72];
    let pixel_clock = u16::from_le_bytes([d[0], d[1]]) as u64 * 10_000;
    if pixel_clock == 0 {
        return None;
    }
    let h_active = d[2] as u64 | (((d[4] & 0xF0) as u64) << 4);
    let h_blank = d[3] as u64 | (((d[4] & 0x0F) as u64) << 8);
    let v_active = d[5] as u64 | (((d[7] & 0xF0) as u64) << 4);
    let v_blank = d[6] as u64 | (((d[7] & 0x0F) as u64) << 8);
    let total = (h_active + h_blank).saturating_mul(v_active + v_blank);
    if total == 0 {
        return None;
    }
    let hz = (pixel_clock as f64 / total as f64).round() as u32;
    (hz > 0).then_some(hz)
}

fn detect_display() -> Option<String> {
    let mut entries: Vec<_> = fs::read_dir("/sys/class/drm").ok()?.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.contains('-') {
            continue;
        }
        let path = entry.path();
        let status = fs::read_to_string(path.join("status"))
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        if status != "connected" {
            continue;
        }
        let Ok(modes) = fs::read_to_string(path.join("modes")) else {
            continue;
        };
        let Some(mode) = modes.lines().map(str::trim).find(|line| !line.is_empty()) else {
            continue;
        };
        let mut out = mode.to_string();
        if let Some(hz) = edid_refresh(&path.join("edid")) {
            out.push_str(&format!(", {hz} Hz"));
        }
        return Some(out);
    }
    None
}

fn gtk_ini_value(key: &str) -> Option<String> {
    let home = crate::config::home_dir();
    let candidates = [
        home.join(".config/gtk-3.0/settings.ini"),
        home.join(".config/gtk-4.0/settings.ini"),
        home.join(".gtkrc-2.0"),
    ];
    for path in candidates {
        let Ok(text) = fs::read_to_string(path) else {
            continue;
        };
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            if k.trim() == key {
                let value = v.trim().trim_matches('"').trim_matches('\'').trim();
                if !value.is_empty() {
                    return Some(value.to_string());
                }
            }
        }
    }
    None
}

fn has_gtk_config() -> bool {
    let home = crate::config::home_dir();
    home.join(".config/gtk-3.0/settings.ini").is_file()
        || home.join(".config/gtk-4.0/settings.ini").is_file()
        || home.join(".gtkrc-2.0").is_file()
}

fn detect_wmtheme() -> Option<String> {
    None
}

fn detect_theme() -> Option<String> {
    if let Ok(theme) = env::var("GTK_THEME") {
        let theme = theme.trim();
        if !theme.is_empty() {
            return Some(theme.replace(':', "-"));
        }
    }
    let name = gtk_ini_value("gtk-theme-name")?;
    Some(format!("{name} [GTK2/3/4]"))
}

fn detect_icons() -> Option<String> {
    let name = gtk_ini_value("gtk-icon-theme-name")?;
    Some(format!("{name} [GTK2/3/4]"))
}

fn detect_font() -> Option<String> {
    let raw = gtk_ini_value("gtk-font-name").unwrap_or_else(|| {
        if has_gtk_config() {
            "Sans 10".to_string()
        } else {
            String::new()
        }
    });
    if raw.is_empty() {
        return None;
    }
    let normalised = if let Some((name, size)) = raw.rsplit_once(' ') {
        if size.chars().all(|c| c.is_ascii_digit() || c == '.') {
            format!("{} ({}pt)", name.trim(), size.trim())
        } else {
            raw
        }
    } else {
        raw
    };
    Some(format!("{normalised} [GTK2/3/4]"))
}

fn detect_cursor() -> Option<String> {
    let theme = env::var("XCURSOR_THEME")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| gtk_ini_value("gtk-cursor-theme-name"));
    let size = env::var("XCURSOR_SIZE")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| gtk_ini_value("gtk-cursor-theme-size"));
    match (theme, size) {
        (Some(theme), Some(size)) => Some(format!("{} ({size}px)", theme.trim())),
        (Some(theme), None) => Some(theme.trim().to_string()),
        (None, Some(size)) => Some(format!("{size}px")),
        (None, None) => None,
    }
}

fn detect_terminalfont() -> Option<String> {
    let terminal = facts::detect_terminal();
    let mut font: Option<String> = None;
    if terminal.eq_ignore_ascii_case("foot") || terminal.eq_ignore_ascii_case("footclient") {
        let path = crate::config::home_dir().join(".config/foot/foot.ini");
        if let Ok(text) = fs::read_to_string(path) {
            for line in text.lines() {
                let line = line.trim();
                if let Some(value) = line.strip_prefix("font=") {
                    let value = value.trim();
                    if !value.is_empty() {
                        font = Some(value.to_string());
                        break;
                    }
                }
            }
        }
    }
    let raw = font?;
    let mut parts = raw.splitn(2, ':');
    let name = parts.next().unwrap_or("").trim();
    let rest = parts.next().unwrap_or("");
    let size = rest
        .split(':')
        .find_map(|part| part.trim().strip_prefix("size=").map(str::to_string));
    Some(match size {
        Some(size) if !size.is_empty() => format!("{name} ({size}pt)"),
        _ => name.to_string(),
    })
}

fn detect_poweradapter() -> Option<String> {
    let entries = fs::read_dir("/sys/class/power_supply").ok()?;
    let mut names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    for name in names {
        let base = Path::new("/sys/class/power_supply").join(&name);
        let online_path = base.join("online");
        if !online_path.is_file() {
            continue;
        }
        let online = fs::read_to_string(&online_path)
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let status = match online.as_str() {
            "1" => "online",
            "0" => "offline",
            _ => "unknown",
        };
        return Some(format!("AC Adapter ({status})"));
    }
    None
}

fn detect_locale() -> Option<String> {
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(value) = env::var(key) {
            let value = value.trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

fn detect_editor() -> Option<String> {
    for key in ["VISUAL", "EDITOR"] {
        if let Ok(value) = env::var(key) {
            let value = value.trim();
            if value.is_empty() {
                continue;
            }
            return Some(
                Path::new(value)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| value.to_string()),
            );
        }
    }
    None
}

fn detect_initsystem() -> Option<String> {
    let comm = fs::read_to_string("/proc/1/comm").ok()?;
    let comm = comm.trim();
    if comm.is_empty() {
        None
    } else {
        Some(comm.to_string())
    }
}

fn detect_processes() -> Option<String> {
    let entries = fs::read_dir("/proc").ok()?;
    let count = entries
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.chars().all(|c| c.is_ascii_digit()))
        })
        .count();
    (count > 0).then(|| format!("{count} processes"))
}

fn dmi_raw(name: &str) -> Option<String> {
    let raw = fs::read_to_string(format!("/sys/devices/virtual/dmi/id/{name}")).ok()?;
    let value = raw.trim_matches(|c: char| c == '\0' || c.is_whitespace());
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

fn is_placeholder_dmi(value: &str) -> bool {
    let lower = value.trim().to_ascii_lowercase();
    lower.is_empty()
        || matches!(
            lower.as_str(),
            "system product name"
                | "system manufacturer"
                | "system version"
                | "default string"
                | "not specified"
                | "unknown"
                | "none"
                | "o.e.m."
                | "not applicable"
                | "not available"
                | "to be filled by o.e.m."
                | "?"
        )
        || lower.contains("to be filled by")
}

fn dmi_clean(name: &str) -> Option<String> {
    let value = dmi_raw(name)?;
    if is_placeholder_dmi(&value) {
        None
    } else {
        Some(value)
    }
}

fn detect_bios() -> Option<String> {
    let vendor = dmi_clean("bios_vendor");
    let version = dmi_clean("bios_version");
    let date = dmi_clean("bios_date");
    let mut head = Vec::new();
    if let Some(v) = vendor {
        head.push(v);
    }
    if let Some(v) = version {
        head.push(v);
    }
    if head.is_empty() && date.is_none() {
        return None;
    }
    let head = head.join(" ");
    match date {
        Some(d) if !head.is_empty() => Some(format!("{head} ({d})")),
        Some(d) => Some(d),
        None => Some(head),
    }
}

fn detect_board() -> Option<String> {
    let vendor = dmi_clean("board_vendor");
    let name = dmi_clean("board_name");
    let version = dmi_clean("board_version");
    let mut parts: Vec<String> = Vec::new();
    for value in [vendor, name, version].into_iter().flatten() {
        if !parts.iter().any(|p| p.eq_ignore_ascii_case(&value)) {
            parts.push(value);
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" "))
    }
}

fn chassis_type_name(code: u32) -> Option<&'static str> {
    Some(match code {
        1 => "Other",
        2 => "Unknown",
        3 => "Desktop",
        4 => "Low Profile Desktop",
        5 => "Pizza Box",
        6 => "Mini Tower",
        7 => "Tower",
        8 => "Portable",
        9 => "Laptop",
        10 => "Notebook",
        11 => "Hand Held",
        12 => "Docking Station",
        13 => "All in One",
        14 => "Sub Notebook",
        15 => "Space-saving",
        16 => "Lunch Box",
        17 => "Main Server Chassis",
        18 => "Expansion Chassis",
        19 => "Sub Chassis",
        20 => "Bus Expansion Chassis",
        21 => "Peripheral Chassis",
        22 => "Storage Chassis",
        23 => "Rack Mount Chassis",
        24 => "Sealed-case PC",
        25 => "Multi-system",
        26 => "CompactPCI",
        27 => "AdvancedTCA",
        28 => "Blade",
        29 => "Blade Enclosure",
        30 => "Tablet",
        31 => "Convertible",
        32 => "Portable",
        33 => "Stick PC",
        _ => return None,
    })
}

fn detect_chassis() -> Option<String> {
    let kind = dmi_raw("chassis_type")
        .and_then(|s| s.trim().parse::<u32>().ok())
        .and_then(chassis_type_name);
    let vendor = dmi_clean("chassis_vendor");
    let version = dmi_clean("chassis_version");
    let mut parts: Vec<String> = Vec::new();
    if let Some(kind) = kind {
        parts.push(kind.to_string());
    }
    for value in [vendor, version].into_iter().flatten() {
        if !parts.iter().any(|p| p.eq_ignore_ascii_case(&value)) {
            parts.push(value);
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" "))
    }
}

fn detect_bootmgr() -> Option<String> {
    let candidates = [
        ("/boot/loader/loader.conf", "systemd-boot"),
        ("/boot/efi/loader/loader.conf", "systemd-boot"),
        ("/efi/loader/loader.conf", "systemd-boot"),
        ("/boot/efi/EFI/systemd/systemd-bootx64.efi", "systemd-boot"),
        ("/boot/grub/grub.cfg", "GRUB"),
        ("/boot/grub2/grub.cfg", "GRUB"),
        ("/boot/refind_linux.conf", "rEFInd"),
        ("/boot/extlinux/extlinux.conf", "extlinux"),
    ];
    for (path, name) in candidates {
        if Path::new(path).is_file() {
            return Some(name.to_string());
        }
    }
    if Path::new("/sys/firmware/efi").is_dir() {
        return Some("UEFI".to_string());
    }
    if Path::new("/boot/syslinux/syslinux.cfg").is_file() {
        return Some("syslinux".to_string());
    }
    None
}

fn detect_login_manager() -> Option<String> {
    let entries = fs::read_dir("/proc").ok()?;
    let mut found: Vec<String> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if !name.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let Ok(comm) = fs::read_to_string(entry.path().join("comm")) else {
            continue;
        };
        let comm = comm.trim().to_ascii_lowercase();
        let matched = matches!(
            comm.as_str(),
            "sddm"
                | "gdm"
                | "gdm3"
                | "lightdm"
                | "greetd"
                | "ly"
                | "lxdm"
                | "slim"
                | "lemurs"
                | "tbsm"
                | "cosmic-greeter"
                | "regreet"
        );
        if matched && !found.contains(&comm) {
            found.push(comm);
        }
    }
    if found.is_empty() {
        None
    } else {
        found.sort();
        Some(found.join(", "))
    }
}

fn detect_brightness() -> Option<Value> {
    let entries = fs::read_dir("/sys/class/backlight").ok()?;
    let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let Some(max) = fs::read_to_string(path.join("max_brightness"))
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
        else {
            continue;
        };
        if max == 0 {
            continue;
        }
        let current = fs::read_to_string(path.join("actual_brightness"))
            .or_else(|_| fs::read_to_string(path.join("brightness")))
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok());
        let Some(current) = current else { continue };
        let pct = percent(current.min(max), max);
        return Some(Value::with_percent("", &format!(" ({name})"), pct));
    }
    None
}

fn edid_find_text(data: &[u8], tag: u8) -> Option<String> {
    if data.len() < 126 {
        return None;
    }
    for offset in [54usize, 72, 90, 108] {
        let Some(desc) = data.get(offset..offset + 18) else {
            continue;
        };
        if desc[0] == 0 && desc[1] == 0 && desc[3] == tag {
            let bytes: Vec<u8> = desc[5..18]
                .iter()
                .copied()
                .take_while(|b| *b != 0x0a && *b != 0)
                .collect();
            let text = String::from_utf8_lossy(&bytes).trim().to_string();
            if !text.is_empty() {
                return Some(text);
            }
        }
    }
    None
}

fn detect_monitor() -> Option<String> {
    let mut entries: Vec<_> = fs::read_dir("/sys/class/drm").ok()?.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.contains('-') {
            continue;
        }
        let path = entry.path();
        let status = fs::read_to_string(path.join("status"))
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        if status != "connected" {
            continue;
        }
        let Ok(data) = fs::read(path.join("edid")) else {
            continue;
        };
        if data.len() < 128 {
            continue;
        }
        let model = edid_find_text(&data, 0xfc);
        let h_cm = data[21] as f64;
        let v_cm = data[22] as f64;
        let size = if h_cm > 0.0 && v_cm > 0.0 {
            let inches = (h_cm * h_cm + v_cm * v_cm).sqrt() / 2.54;
            Some(format!("{:.1} in", inches))
        } else {
            None
        };
        let label = match (model, size) {
            (Some(model), Some(size)) => format!("{model} ({size})"),
            (Some(model), None) => model,
            (None, Some(size)) => format!("Monitor ({size})"),
            (None, None) => continue,
        };
        return Some(label);
    }
    None
}

fn detect_wallpaper() -> Option<String> {
    let home = crate::config::home_dir();
    for conf in [home.join(".config/hypr/hyprpaper.conf")] {
        let Ok(text) = fs::read_to_string(&conf) else {
            continue;
        };
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            if let Some(rest) = line.strip_prefix("wallpaper") {
                if let Some((_, value)) = rest.split_once('=') {
                    let value = value.trim();
                    let path = value.rsplit(',').next().unwrap_or(value).trim().trim_matches('"');
                    if !path.is_empty() {
                        return Some(path.to_string());
                    }
                }
            }
        }
    }
    let niri = home.join(".config/niri/config.kdl");
    if let Ok(text) = fs::read_to_string(niri) {
        for line in text.lines() {
            if !line.contains("background") {
                continue;
            }
            if let Some(start) = line.find('"') {
                if let Some(end) = line[start + 1..].find('"') {
                    let value = &line[start + 1..start + 1 + end];
                    if !value.is_empty() && value.contains('/') {
                        return Some(value.to_string());
                    }
                }
            }
        }
    }
    let sway = home.join(".config/sway/config");
    if let Ok(text) = fs::read_to_string(sway) {
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split_whitespace().collect();
            if let Some(pos) = parts.iter().position(|p| *p == "bg" || *p == "background") {
                if let Some(path) = parts.get(pos + 1) {
                    if path.starts_with('/') || path.starts_with('~') {
                        return Some((*path).to_string());
                    }
                }
            }
        }
    }
    None
}

fn detect_terminalsize() -> Option<String> {
    for fd in [libc::STDOUT_FILENO, libc::STDERR_FILENO, libc::STDIN_FILENO] {
        let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
        if unsafe { libc::ioctl(fd, libc::TIOCGWINSZ, &mut ws) } == 0
            && ws.ws_col > 0
            && ws.ws_row > 0
        {
            if ws.ws_xpixel > 0 && ws.ws_ypixel > 0 {
                return Some(format!(
                    "{}x{} ({}x{} px)",
                    ws.ws_col, ws.ws_row, ws.ws_xpixel, ws.ws_ypixel
                ));
            }
            return Some(format!("{}x{}", ws.ws_col, ws.ws_row));
        }
    }
    None
}

fn detect_terminaltheme() -> Option<String> {
    let value = env::var("COLORFGBG").ok()?;
    let bg = value.rsplit(';').next()?.trim().parse::<u32>().ok()?;
    Some(if bg >= 7 { "Light".to_string() } else { "Dark".to_string() })
}

fn parse_cache_size(value: &str) -> Option<u64> {
    let value = value.trim();
    let (num, mult) = if let Some(v) = value.strip_suffix('K') {
        (v, 1024u64)
    } else if let Some(v) = value.strip_suffix('M') {
        (v, 1024 * 1024)
    } else if let Some(v) = value.strip_suffix('G') {
        (v, 1024 * 1024 * 1024)
    } else {
        (value, 1)
    };
    num.trim().parse::<u64>().ok().map(|n| n.saturating_mul(mult))
}

fn detect_cpucache() -> Option<String> {
    let base = Path::new("/sys/devices/system/cpu/cpu0/cache");
    let mut entries: Vec<_> = fs::read_dir(base).ok()?.flatten().map(|e| e.path()).collect();
    entries.sort();
    let mut seen: Vec<String> = Vec::new();
    let mut parts: Vec<String> = Vec::new();
    for path in entries {
        let Some(level) = fs::read_to_string(path.join("level"))
            .ok()
            .map(|s| s.trim().to_string())
        else {
            continue;
        };
        let Some(kind) = fs::read_to_string(path.join("type"))
            .ok()
            .map(|s| s.trim().to_string())
        else {
            continue;
        };
        let Some(size) = fs::read_to_string(path.join("size"))
            .ok()
            .and_then(|s| parse_cache_size(&s))
        else {
            continue;
        };
        let suffix = match kind.as_str() {
            "Data" => "d",
            "Instruction" => "i",
            _ => "",
        };
        let label = format!("L{level}{suffix}");
        if seen.iter().any(|s| s == &label) {
            continue;
        }
        seen.push(label.clone());
        parts.push(format!("{label} {}", format_size(size)));
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(", "))
    }
}

fn cpu_times() -> Option<(u64, u64)> {
    let text = fs::read_to_string("/proc/stat").ok()?;
    let line = text.lines().next()?;
    let mut it = line.split_whitespace();
    if it.next()? != "cpu" {
        return None;
    }
    let vals: Vec<u64> = it.take(8).filter_map(|v| v.parse::<u64>().ok()).collect();
    if vals.len() < 4 {
        return None;
    }
    let total: u64 = vals.iter().sum();
    let idle = vals[3] + vals.get(4).copied().unwrap_or(0);
    Some((total.saturating_sub(idle), total))
}

fn detect_cpuusage() -> Option<Value> {
    let (busy1, total1) = cpu_times()?;
    std::thread::sleep(std::time::Duration::from_millis(100));
    let (busy2, total2) = cpu_times()?;
    let delta_total = total2.saturating_sub(total1);
    if delta_total == 0 {
        return None;
    }
    let delta_busy = busy2.saturating_sub(busy1);
    let pct = ((delta_busy as f64 / delta_total as f64) * 100.0)
        .round()
        .clamp(0.0, 100.0) as u8;
    Some(Value::with_percent("", "", pct))
}

fn proc_stat_cpu(pid: u32) -> Option<(String, u64, u64)> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let open = stat.find('(')?;
    let close = stat.rfind(')')?;
    let comm = stat.get(open + 1..close)?.to_string();
    let rest = stat.get(close + 2..)?;
    let fields: Vec<&str> = rest.split_whitespace().collect();
    let utime: u64 = fields.get(11)?.parse().ok()?;
    let stime: u64 = fields.get(12)?.parse().ok()?;
    let starttime: u64 = fields.get(19)?.parse().ok()?;
    Some((comm, utime.saturating_add(stime), starttime))
}

fn detect_top() -> Option<String> {
    let uptime: f64 = fs::read_to_string("/proc/uptime")
        .ok()?
        .split_whitespace()
        .next()?
        .parse()
        .ok()?;
    let hz = unsafe {
        let v = libc::sysconf(libc::_SC_CLK_TCK);
        if v > 0 { v as f64 } else { 100.0 }
    };
    let entries = fs::read_dir("/proc").ok()?;
    let mut best: Option<(f64, String, u32)> = None;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if !name.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let Ok(pid) = name.parse::<u32>() else { continue };
        let Some((comm, ticks, starttime)) = proc_stat_cpu(pid) else {
            continue;
        };
        let elapsed = uptime - (starttime as f64 / hz);
        if elapsed <= 0.1 || ticks == 0 {
            continue;
        }
        let pct = ((ticks as f64 / hz) / elapsed) * 100.0;
        if best.as_ref().is_none_or(|(p, _, _)| pct > *p) {
            best = Some((pct, comm, pid));
        }
    }
    best.map(|(pct, comm, pid)| format!("{comm} ({pid}) {pct:.1}%"))
}

fn detect_codec() -> Option<String> {
    let mut drivers: Vec<String> = Vec::new();
    for dir in [
        "/usr/lib/dri",
        "/usr/lib/x86_64-linux-gnu/dri",
        "/usr/lib64/dri",
    ] {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if let Some(stem) = name.strip_suffix("_drv_video.so") {
                if !drivers.iter().any(|d| d == stem) {
                    drivers.push(stem.to_string());
                }
            }
        }
    }
    if drivers.is_empty() {
        None
    } else {
        drivers.sort();
        Some(format!("VA-API ({})", drivers.join(", ")))
    }
}

fn detect_physicalmemory() -> Option<String> {
    let mc = Path::new("/sys/devices/system/edac/mc");
    let mut dimm_mb: Vec<u64> = Vec::new();
    if let Ok(controllers) = fs::read_dir(mc) {
        for controller in controllers.flatten() {
            let Ok(dimms) = fs::read_dir(controller.path()) else {
                continue;
            };
            for dimm in dimms.flatten() {
                if !dimm.file_name().to_string_lossy().starts_with("dimm") {
                    continue;
                }
                if let Some(mb) = fs::read_to_string(dimm.path().join("size"))
                    .ok()
                    .and_then(|s| s.trim().parse::<u64>().ok())
                    .filter(|n| *n > 0)
                {
                    dimm_mb.push(mb);
                }
            }
        }
    }
    if !dimm_mb.is_empty() {
        let total_mb: u64 = dimm_mb.iter().sum();
        return Some(format!(
            "{} ({} DIMM)",
            format_size(total_mb.saturating_mul(1024 * 1024)),
            dimm_mb.len()
        ));
    }
    let info = read_meminfo();
    if info.mem_total > 0 {
        return Some(format_size(info.mem_total.saturating_mul(1024)));
    }
    None
}

fn mount_usage_value(mount: &str) -> Option<Value> {
    let c_mount = CString::new(mount).ok()?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c_mount.as_ptr(), &mut st) } != 0 {
        return None;
    }
    let frsize = if st.f_frsize > 0 { st.f_frsize } else { st.f_bsize };
    let total = (st.f_blocks as u64).saturating_mul(frsize as u64);
    let used = (st.f_blocks as u64)
        .saturating_sub(st.f_bfree as u64)
        .saturating_mul(frsize as u64);
    if total == 0 {
        return None;
    }
    let pct = percent(used, total);
    let prefix = format!("{} / {} (", format_size(used), format_size(total));
    Some(Value::with_percent(&prefix, ")", pct).with_suffix(mount.to_string()))
}

fn detect_fs_type(fstype: &str) -> Option<Value> {
    let text = fs::read_to_string("/proc/mounts").ok()?;
    for line in text.lines() {
        let mut fields = line.split_whitespace();
        let _device = fields.next()?;
        let mount = fields.next()?;
        let ty = fields.next()?;
        if ty == fstype {
            if let Some(mut value) = mount_usage_value(mount) {
                value.key_suffix = Some(format!("{mount} - {fstype}"));
                return Some(value);
            }
        }
    }
    None
}

fn detect_zpool() -> Option<String> {
    let entries = fs::read_dir("/proc/spl/kstat/zfs").ok()?;
    let mut pools: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    pools.sort();
    if pools.is_empty() {
        None
    } else {
        Some(pools.join(", "))
    }
}

fn title_words(value: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for part in value.split(|c: char| c == '-' || c == '_' || c.is_whitespace()) {
        if part.is_empty() {
            continue;
        }
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            out.push(format!(
                "{}{}",
                first.to_uppercase(),
                chars.as_str().to_ascii_lowercase()
            ));
        }
    }
    out.join(" ")
}

fn detect_powerprofile() -> Option<String> {
    let raw = fs::read_to_string("/sys/firmware/acpi/platform_profile").ok()?;
    let raw = raw.trim();
    if raw.is_empty() {
        None
    } else {
        Some(title_words(raw))
    }
}

fn playerctl(args: &[&str]) -> Option<String> {
    let output = Command::new("playerctl").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn detect_player() -> Option<String> {
    let name = playerctl(&["metadata", "--format", "{{playerName}}"])?;
    let name = name.trim().trim_end_matches(".instance").trim();
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

fn detect_media() -> Option<String> {
    let text = playerctl(&["metadata", "--format", "{{artist}} - {{title}}"])?;
    let text = text.trim().trim_matches('-').trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

fn curl_text(url: &str) -> Option<String> {
    let output = Command::new("curl")
        .args(["-fsSL", "--max-time", "2", url])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let first = text.lines().next().unwrap_or("").trim().to_string();
    if first.is_empty() {
        None
    } else {
        Some(first)
    }
}

fn detect_publicip() -> Option<String> {
    curl_text("https://ifconfig.me/ip")
}

fn detect_weather() -> Option<String> {
    curl_text("https://wttr.in/?format=%l:+%C+%t")
}

fn detect_dns() -> Option<String> {
    let text = fs::read_to_string("/etc/resolv.conf").ok()?;
    let mut servers: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if let Some(rest) = line.strip_prefix("nameserver") {
            let server = rest.trim();
            if !server.is_empty() && !servers.iter().any(|s| s == server) {
                servers.push(server.to_string());
            }
        }
    }
    if servers.is_empty() {
        None
    } else {
        Some(servers.join(", "))
    }
}

fn detect_wifi() -> Option<String> {
    let text = fs::read_to_string("/proc/net/wireless").ok()?;
    let mut out: Vec<String> = Vec::new();
    for line in text.lines().skip(2) {
        let Some((iface, rest)) = line.split_once(':') else {
            continue;
        };
        let iface = iface.trim();
        if iface.is_empty() {
            continue;
        }
        let cols: Vec<&str> = rest.split_whitespace().collect();
        let quality = cols
            .get(1)
            .and_then(|s| s.trim_end_matches('.').parse::<f64>().ok());
        match quality {
            Some(q) => out.push(format!("{iface} ({q:.0}%)")),
            None => out.push(iface.to_string()),
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out.join(", "))
    }
}

fn detect_vulkan() -> Option<String> {
    let mut found: Vec<String> = Vec::new();
    for dir in [
        "/usr/share/vulkan/icd.d",
        "/etc/vulkan/icd.d",
        "/usr/local/share/vulkan/icd.d",
    ] {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();
            if !lower.ends_with(".json") {
                continue;
            }
            let label = if lower.contains("radeon") || lower.contains("amd") {
                "AMD RADV".to_string()
            } else if lower.contains("intel") {
                "Intel ANV".to_string()
            } else if lower.contains("nvidia") {
                "NVIDIA".to_string()
            } else if lower.contains("lvp") || lower.contains("lavapipe") {
                "Lavapipe".to_string()
            } else {
                name.trim_end_matches(".json").to_string()
            };
            if !found.iter().any(|f| f.eq_ignore_ascii_case(&label)) {
                found.push(label);
            }
        }
    }
    if found.is_empty() {
        None
    } else {
        found.sort();
        Some(found.join(", "))
    }
}

fn detect_opencl() -> Option<String> {
    let mut found: Vec<String> = Vec::new();
    for dir in ["/etc/OpenCL/vendors", "/usr/share/OpenCL/vendors"] {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();
            if !lower.ends_with(".icd") {
                continue;
            }
            let content = fs::read_to_string(entry.path())
                .unwrap_or_default()
                .to_ascii_lowercase();
            let combined = format!("{lower} {content}");
            let label = if combined.contains("amdocl") || combined.contains("amd") {
                "AMD ROCm".to_string()
            } else if combined.contains("pocl") {
                "PoCL".to_string()
            } else if combined.contains("nvidia") {
                "NVIDIA".to_string()
            } else if combined.contains("intel") {
                "Intel".to_string()
            } else {
                name.trim_end_matches(".icd").to_string()
            };
            if !found.iter().any(|f| f.eq_ignore_ascii_case(&label)) {
                found.push(label);
            }
        }
    }
    if found.is_empty() {
        None
    } else {
        found.sort();
        Some(found.join(", "))
    }
}

fn detect_users() -> Option<String> {
    let mut names: Vec<String> = Vec::new();
    unsafe {
        libc::setutxent();
        loop {
            let ptr = libc::getutxent();
            if ptr.is_null() {
                break;
            }
            let entry = &*ptr;
            if entry.ut_type as i32 == libc::USER_PROCESS as i32 {
                let user = CStr::from_ptr(entry.ut_user.as_ptr())
                    .to_string_lossy()
                    .trim()
                    .to_string();
                if !user.is_empty() && !names.iter().any(|n| n == &user) {
                    names.push(user);
                }
            }
        }
        libc::endutxent();
    }
    if names.is_empty() {
        names.push(env::var("USER").ok().filter(|v| !v.is_empty())?);
    }
    Some(names.join(", "))
}

fn detect_bluetooth() -> Option<String> {
    let entries = fs::read_dir("/sys/class/bluetooth").ok()?;
    let mut names: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    if names.is_empty() {
        None
    } else {
        Some(names.join(", "))
    }
}

fn detect_bluetoothradio() -> Option<String> {
    let entries = fs::read_dir("/sys/class/rfkill").ok()?;
    let mut states: Vec<String> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let kind = fs::read_to_string(path.join("type"))
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        if kind != "bluetooth" {
            continue;
        }
        let soft = fs::read_to_string(path.join("soft"))
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let hard = fs::read_to_string(path.join("hard"))
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let state = if hard == "1" {
            "blocked"
        } else if soft == "1" {
            "off"
        } else {
            "on"
        };
        if !states.iter().any(|s| s == state) {
            states.push(state.to_string());
        }
    }
    if states.is_empty() {
        None
    } else {
        Some(states.join(", "))
    }
}

fn detect_sound() -> Option<String> {
    let text = fs::read_to_string("/proc/asound/cards").ok()?;
    let mut cards: Vec<String> = Vec::new();
    for line in text.lines() {
        let Some((_, rest)) = line.split_once("]:") else {
            continue;
        };
        let card = rest.trim();
        if card.is_empty() || card.starts_with("---") {
            continue;
        }
        if !cards.iter().any(|c| c == card) {
            cards.push(card.to_string());
        }
    }
    if cards.is_empty() {
        None
    } else {
        Some(cards.join(", "))
    }
}

fn detect_camera() -> Option<String> {
    let entries = fs::read_dir("/sys/class/video4linux").ok()?;
    let mut names: Vec<String> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("video") {
            continue;
        }
        let Ok(label) = fs::read_to_string(entry.path().join("name")) else {
            continue;
        };
        let label = label.trim().to_string();
        if !label.is_empty() && !names.iter().any(|n| n.eq_ignore_ascii_case(&label)) {
            names.push(label);
        }
    }
    if names.is_empty() {
        None
    } else {
        Some(names.join(", "))
    }
}

struct InputDevice {
    name: String,
    handlers: String,
}

fn read_input_devices() -> Vec<InputDevice> {
    let Ok(text) = fs::read_to_string("/proc/bus/input/devices") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut name: Option<String> = None;
    let mut handlers: Option<String> = None;
    for line in text.lines().chain(std::iter::once("")) {
        if line.trim().is_empty() {
            if let (Some(name), Some(handlers)) = (name.take(), handlers.take()) {
                out.push(InputDevice { name, handlers });
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("N: Name=") {
            name = Some(rest.trim().trim_matches('"').trim().to_string());
        } else if let Some(rest) = line.strip_prefix("H: Handlers=") {
            handlers = Some(rest.trim().to_string());
        }
    }
    out
}

enum InputKind {
    Mouse,
    Keyboard,
    Gamepad,
}

fn detect_input_kind(kind: InputKind) -> Option<String> {
    let mut names: Vec<String> = Vec::new();
    for dev in read_input_devices() {
        let lower = dev.name.to_ascii_lowercase();
        let tokens: Vec<&str> = dev.handlers.split_whitespace().collect();
        let matched = match kind {
            InputKind::Mouse => tokens.iter().any(|t| t.starts_with("mouse")),
            InputKind::Keyboard => {
                tokens.iter().any(|t| t.starts_with("kbd"))
                    && ![
                        "power button",
                        "sleep button",
                        "video bus",
                        "lid switch",
                        "wireless radio control",
                        "pc speaker",
                        "hda ",
                        "hdmi",
                        "consumer control",
                        "system control",
                    ]
                    .iter()
                    .any(|skip| lower.contains(skip))
            }
            InputKind::Gamepad => {
                tokens.iter().any(|t| t.starts_with("js"))
                    || [
                        "gamepad",
                        "joystick",
                        "xbox",
                        "dualshock",
                        "dualsense",
                        "8bitdo",
                        "controller",
                    ]
                    .iter()
                    .any(|kw| lower.contains(kw))
            }
        };
        if !matched || dev.name.is_empty() {
            continue;
        }
        let cleaned = dev.name.split_whitespace().collect::<Vec<_>>().join(" ");
        let lower = cleaned.to_ascii_lowercase();
        let duplicate = names.iter().any(|existing| {
            let ex = existing.to_ascii_lowercase();
            ex == lower
                || lower.strip_suffix(" keyboard").is_some_and(|s| s == ex)
                || ex.strip_suffix(" keyboard").is_some_and(|s| s == lower)
        });
        if !duplicate {
            names.push(cleaned);
        }
    }
    if names.is_empty() {
        None
    } else {
        Some(names.join(", "))
    }
}

fn detect_npu() -> Option<String> {
    if let Ok(entries) = fs::read_dir("/sys/bus/pci/devices") {
        for entry in entries.flatten() {
            let path = entry.path();
            let class = fs::read_to_string(path.join("class"))
                .ok()
                .and_then(|s| u32::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok())
                .unwrap_or(0);
            if (class >> 16) != 0x12 {
                continue;
            }
            let vendor = fs::read_to_string(path.join("vendor"))
                .ok()
                .map(|s| s.trim().trim_start_matches("0x").to_ascii_lowercase())
                .unwrap_or_default();
            let label = match vendor.as_str() {
                "8086" => "Intel NPU",
                "1022" => "AMD NPU",
                "10de" => "NVIDIA NPU",
                _ => "NPU",
            };
            return Some(label.to_string());
        }
    }
    let entries = fs::read_dir("/sys/class/accel").ok()?;
    let first = entries.flatten().next()?;
    Some(first.file_name().to_string_lossy().to_string())
}

fn detect_netio() -> Option<String> {
    let entries = fs::read_dir("/sys/class/net").ok()?;
    let mut rx = 0u64;
    let mut tx = 0u64;
    let mut found = false;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name == "lo" {
            continue;
        }
        let path = entry.path();
        if let Some(v) = fs::read_to_string(path.join("statistics/rx_bytes"))
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
        {
            rx = rx.saturating_add(v);
            found = true;
        }
        if let Some(v) = fs::read_to_string(path.join("statistics/tx_bytes"))
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
        {
            tx = tx.saturating_add(v);
            found = true;
        }
    }
    if !found {
        None
    } else {
        Some(format!("RX {}, TX {}", format_size(rx), format_size(tx)))
    }
}

fn detect_diskio() -> Option<String> {
    let blocks: Vec<String> = fs::read_dir("/sys/block")
        .ok()?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|name| !name.starts_with("loop") && !name.starts_with("ram"))
        .collect();
    if blocks.is_empty() {
        return None;
    }
    let text = fs::read_to_string("/proc/diskstats").ok()?;
    let mut read_bytes = 0u64;
    let mut write_bytes = 0u64;
    let mut found = false;
    for line in text.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 10 {
            continue;
        }
        let name = fields[2];
        if !blocks.iter().any(|b| b == name) {
            continue;
        }
        let sectors_read: u64 = fields[5].parse().unwrap_or(0);
        let sectors_written: u64 = fields[9].parse().unwrap_or(0);
        read_bytes = read_bytes.saturating_add(sectors_read.saturating_mul(512));
        write_bytes = write_bytes.saturating_add(sectors_written.saturating_mul(512));
        found = true;
    }
    if !found {
        None
    } else {
        Some(format!(
            "R {}, W {}",
            format_size(read_bytes),
            format_size(write_bytes)
        ))
    }
}

fn detect_physicaldisk() -> Option<String> {
    let entries = fs::read_dir("/sys/block").ok()?;
    let mut disks: Vec<String> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("loop") || name.starts_with("ram") || name.starts_with("zram") {
            continue;
        }
        let path = entry.path();
        let Some(size) = fs::read_to_string(path.join("size"))
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .map(|sectors| format_size(sectors.saturating_mul(512)))
        else {
            continue;
        };
        let model = fs::read_to_string(path.join("device/model"))
            .or_else(|_| fs::read_to_string(path.join("device/name")))
            .ok()
            .map(|s| s.trim_matches(|c: char| c == '\0' || c.is_whitespace()).to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or(name);
        disks.push(format!("{model} ({size})"));
    }
    disks.sort();
    if disks.is_empty() {
        None
    } else {
        Some(disks.join(", "))
    }
}

fn detect_tpm() -> Option<String> {
    let base = Path::new("/sys/class/tpm/tpm0");
    if !base.is_dir() {
        return None;
    }
    let major = fs::read_to_string(base.join("tpm_version_major"))
        .ok()
        .map(|s| s.trim().to_string());
    match major.as_deref() {
        Some("2") => Some("TPM 2.0".to_string()),
        Some("1") => Some("TPM 1.2".to_string()),
        Some(other) if !other.is_empty() => Some(format!("TPM {other}")),
        _ => Some("TPM".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_use_binary_units() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(1023), "1023 B");
        assert_eq!(format_size(1024), "1.00 KiB");
        assert_eq!(format_size(1024 * 1024), "1.00 MiB");
        assert_eq!(format_size(8079364 * 1024), "7.71 GiB");
    }

    #[test]
    fn percentages_are_rounded_and_clamped() {
        assert_eq!(percent(1, 2), 50);
        assert_eq!(percent(1, 3), 33);
        assert_eq!(percent(2, 3), 67);
        assert_eq!(percent(5, 0), 0);
    }

    #[test]
    fn custom_indexed_module_names_are_valid() {
        assert!(is_valid_module_name("custom"));
        assert!(is_valid_module_name("custom0"));
        assert!(is_valid_module_name("custom12"));
        assert!(!is_valid_module_name("customx"));
        assert!(!is_valid_module_name("custom-1"));
    }

    #[test]
    fn cpu_ranges_are_counted() {
        assert_eq!(parse_cpu_range("0-7"), 8);
        assert_eq!(parse_cpu_range("0,2-3,8"), 4);
        assert_eq!(parse_cpu_range("0\n"), 1);
        assert_eq!(parse_cpu_range(""), 0);
    }

    #[test]
    fn versions_are_extracted_from_shell_output() {
        assert_eq!(
            extract_version("GNU bash, version 5.3.20(1)-release (x86_64-pc-linux-gnu)").as_deref(),
            Some("5.3.20")
        );
        assert_eq!(extract_version("fish, version 4.10.0").as_deref(), Some("4.10.0"));
        assert_eq!(extract_version("zsh 5.9 (x86_64-pc-linux-gnu)").as_deref(), Some("5.9"));
        assert_eq!(extract_version("no version here"), None);
    }
}
