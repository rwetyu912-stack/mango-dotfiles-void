use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::PathBuf;

use toml::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyType {
    String,
    Icon,
    Both,
}

impl KeyType {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "string" | "text" => Some(Self::String),
            "icon" => Some(Self::Icon),
            "both" => Some(Self::Both),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorMode {
    Auto,
    Always,
    Never,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogoProtocol {
    Auto,
    Kitty,
    Off,
}

impl LogoProtocol {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "kitty" | "kitty-graphics" | "graphics" => Some(Self::Kitty),
            "off" | "none" | "text" | "disable" | "disabled" => Some(Self::Off),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LogoPadding {
    pub top: usize,
    pub left: usize,
    pub right: usize,
    pub bottom: usize,
}

impl Default for LogoPadding {
    fn default() -> Self {
        Self {
            top: 0,
            left: 0,
            right: 4,
            bottom: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CustomEntry {
    pub key: String,
    pub value: String,
    pub is_command: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ModuleColors {
    pub key: Option<String>,
    pub value: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub modules: Vec<String>,
    pub logo: String,
    pub logo_width: Option<usize>,
    pub logo_height: Option<usize>,
    pub logo_protocol: LogoProtocol,
    pub logo_padding: LogoPadding,
    pub separator: String,
    pub key_type: KeyType,
    pub key_width: usize,
    pub color: ColorMode,
    pub pipe: bool,
    pub bright: bool,
    pub keys: HashMap<String, String>,
    pub colors: HashMap<String, String>,
    pub module_colors: HashMap<String, ModuleColors>,
    pub custom: Vec<CustomEntry>,
    pub disk_mount: String,
    pub datetime_format: String,
    pub colors_symbol: String,
    pub colors_padding_left: usize,
    pub colors_padding_right: usize,
}

pub const DEFAULT_MODULES: &[&str] = &[
    "title", "separator", "os", "host", "kernel", "uptime", "packages", "shell", "display",
    "de", "wm", "wmtheme", "theme", "icons", "font", "cursor", "terminal", "terminalfont",
    "cpu", "gpu", "memory", "swap", "disk", "localip", "battery", "poweradapter", "locale",
    "break", "colors",
];

impl Default for Config {
    fn default() -> Self {
        let mut colors = HashMap::new();
        colors.insert("key".to_string(), "cyan".to_string());
        colors.insert("title".to_string(), "cyan".to_string());
        colors.insert("logo".to_string(), String::new());
        colors.insert("output".to_string(), String::new());
        colors.insert("separator".to_string(), String::new());

        Self {
            modules: DEFAULT_MODULES.iter().map(|m| (*m).to_string()).collect(),
            logo: "auto".to_string(),
            logo_width: None,
            logo_height: None,
            logo_protocol: LogoProtocol::Auto,
            logo_padding: LogoPadding::default(),
            separator: ": ".to_string(),
            key_type: KeyType::String,
            key_width: 0,
            color: ColorMode::Auto,
            pipe: false,
            bright: true,
            keys: HashMap::new(),
            colors,
            module_colors: HashMap::new(),
            custom: Vec::new(),
            disk_mount: "/".to_string(),
            datetime_format: "%Y-%m-%d %H:%M:%S".to_string(),
            colors_symbol: "block".to_string(),
            colors_padding_left: 0,
            colors_padding_right: 0,
        }
    }
}

impl Config {
    pub fn key_for(&self, module: &str) -> String {
        if let Some(key) = self.keys.get(module) {
            return key.clone();
        }
        crate::modules::module_info(module)
            .map(|info| info.key.to_string())
            .unwrap_or_default()
    }

    pub fn color_for(&self, name: &str) -> Option<&str> {
        self.colors.get(name).map(String::as_str).filter(|s| !s.trim().is_empty())
    }

    fn module_color(&self, module: &str) -> Option<&ModuleColors> {
        let key = module.trim().to_ascii_lowercase();
        self.module_colors.get(&key).or_else(|| {
            key.starts_with("custom")
                .then(|| self.module_colors.get("custom"))
                .flatten()
        })
    }

    pub fn key_color_for(&self, module: &str) -> Option<&str> {
        self.module_color(module)
            .and_then(|c| c.key.as_deref())
            .filter(|s| !s.trim().is_empty())
            .or_else(|| self.color_for("key"))
    }

    pub fn value_color_for(&self, module: &str) -> Option<&str> {
        self.module_color(module)
            .and_then(|c| c.value.as_deref())
            .filter(|s| !s.trim().is_empty())
            .or_else(|| self.color_for("output"))
    }

    pub fn title_color_for(&self, part: &str) -> Option<&str> {
        let name = match part {
            "user" => "title_user",
            "at" => "title_at",
            "host" => "title_host",
            _ => "title",
        };
        self.color_for(name).or_else(|| self.color_for("title"))
    }

    pub fn apply_accent(&mut self, color: &str) {
        let color = color.trim();
        if color.is_empty() {
            return;
        }
        for name in [
            "key",
            "title",
            "title_user",
            "title_at",
            "title_host",
            "separator",
        ] {
            self.colors.insert(name.to_string(), color.to_string());
        }
        for entry in self.module_colors.values_mut() {
            entry.key = Some(color.to_string());
        }
    }

    pub fn override_key_color(&mut self, color: &str) {
        let color = color.trim();
        if color.is_empty() {
            return;
        }
        self.colors.insert("key".to_string(), color.to_string());
        for entry in self.module_colors.values_mut() {
            entry.key = None;
        }
    }

    pub fn override_value_color(&mut self, color: &str) {
        let color = color.trim();
        if color.is_empty() {
            return;
        }
        self.colors.insert("output".to_string(), color.to_string());
        for entry in self.module_colors.values_mut() {
            entry.value = None;
        }
    }

    pub fn override_title_color(&mut self, color: &str) {
        let color = color.trim();
        if color.is_empty() {
            return;
        }
        for name in ["title", "title_user", "title_at", "title_host"] {
            self.colors.insert(name.to_string(), color.to_string());
        }
    }

    pub fn load(explicit: Option<&str>) -> Result<Self, String> {
        if let Some(arg) = explicit {
            if arg.eq_ignore_ascii_case("none") || arg.eq_ignore_ascii_case("default") {
                return Ok(Self::default());
            }
            let path = expand_tilde(arg);
            if !path.is_file() {
                return Err(format!("config tidak ditemukan: {}", path.display()));
            }
            let text = fs::read_to_string(&path)
                .map_err(|e| format!("gagal baca config {}: {e}", path.display()))?;
            return Self::from_toml(&text);
        }

        for path in config_search_paths() {
            if path.is_file() {
                let text = fs::read_to_string(&path)
                    .map_err(|e| format!("gagal baca config {}: {e}", path.display()))?;
                return Self::from_toml(&text);
            }
        }
        Ok(Self::default())
    }

    pub fn from_toml(text: &str) -> Result<Self, String> {
        let root: Value = toml::from_str(text).map_err(|e| format!("config TOML tidak valid: {e}"))?;
        let table = root
            .as_table()
            .ok_or_else(|| "config TOML harus berupa tabel".to_string())?;
        let mut cfg = Self::default();

        if let Some(modules) = table.get("modules") {
            let list = match modules {
                Value::Array(items) => items.iter().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>(),
                Value::String(s) => s
                    .split([':', ','])
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect(),
                _ => Vec::new(),
            };
            cfg.modules = list.into_iter().map(|m| m.to_ascii_lowercase()).collect();
        }

        match table.get("logo") {
            Some(Value::String(source)) => cfg.logo = source.clone(),
            Some(Value::Table(logo)) => {
                if let Some(source) = logo.get("source").and_then(Value::as_str) {
                    cfg.logo = source.to_string();
                }
                if let Some(v) = logo.get("width").and_then(Value::as_integer) {
                    if v > 0 {
                        cfg.logo_width = Some(v as usize);
                    }
                }
                if let Some(v) = logo.get("height").and_then(Value::as_integer) {
                    if v > 0 {
                        cfg.logo_height = Some(v as usize);
                    }
                }
                apply_padding(&mut cfg.logo_padding, logo);
                if let Some(padding) = logo.get("padding").and_then(Value::as_table) {
                    apply_padding(&mut cfg.logo_padding, padding);
                }
            }
            _ => {}
        }
        if let Some(padding) = table.get("logo_padding").and_then(Value::as_table) {
            apply_padding(&mut cfg.logo_padding, padding);
        }

        if let Some(display) = table.get("display").and_then(Value::as_table) {
            if let Some(v) = display.get("separator").and_then(Value::as_str) {
                cfg.separator = v.to_string();
            }
            if let Some(v) = display.get("key_type").and_then(Value::as_str) {
                if let Some(kt) = KeyType::parse(v) {
                    cfg.key_type = kt;
                }
            }
            if let Some(v) = display.get("key_width").and_then(Value::as_integer) {
                if v >= 0 {
                    cfg.key_width = v as usize;
                }
            }
            if let Some(v) = display.get("color") {
                match v {
                    Value::Boolean(true) => cfg.color = ColorMode::Always,
                    Value::Boolean(false) => cfg.color = ColorMode::Never,
                    Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
                        "auto" => cfg.color = ColorMode::Auto,
                        "true" | "always" | "yes" | "on" | "1" => cfg.color = ColorMode::Always,
                        "false" | "never" | "no" | "off" | "none" | "0" => cfg.color = ColorMode::Never,
                        _ => {}
                    },
                    _ => {}
                }
            }
            if let Some(v) = display.get("bright").and_then(Value::as_bool) {
                cfg.bright = v;
            }
            if let Some(v) = display.get("pipe").and_then(Value::as_bool) {
                cfg.pipe = v;
            }
            if let Some(v) = display.get("logo_protocol").and_then(Value::as_str) {
                if let Some(p) = LogoProtocol::parse(v) {
                    cfg.logo_protocol = p;
                }
            }
            if let Some(v) = display.get("colors_symbol").and_then(Value::as_str) {
                let symbol = v.trim().to_ascii_lowercase();
                if !symbol.is_empty() {
                    cfg.colors_symbol = symbol;
                }
            }
            if let Some(v) = display.get("colors_padding_left").and_then(Value::as_integer) {
                if v >= 0 {
                    cfg.colors_padding_left = v as usize;
                }
            }
            if let Some(v) = display.get("colors_padding_right").and_then(Value::as_integer) {
                if v >= 0 {
                    cfg.colors_padding_right = v as usize;
                }
            }
        }

        if let Some(colors) = table.get("colors").and_then(Value::as_table) {
            for (name, value) in colors {
                let lower = name.to_ascii_lowercase();
                match lower.as_str() {
                    "key" | "title" | "logo" | "output" | "separator" | "title_user"
                    | "title_at" | "title_host" => match value {
                        Value::String(v) => {
                            cfg.colors.insert(lower, v.to_string());
                        }
                        Value::Table(parts) if lower == "title" => {
                            apply_title_colors(&mut cfg, parts);
                        }
                        _ => {}
                    },
                    "modules" => {
                        if let Some(modules) = value.as_table() {
                            for (module, spec) in modules {
                                apply_module_color(&mut cfg, module, spec, false);
                            }
                        }
                    }
                    "values" => {
                        if let Some(modules) = value.as_table() {
                            for (module, spec) in modules {
                                if let Some(v) = spec.as_str() {
                                    set_module_color(&mut cfg, module, true, v);
                                } else {
                                    apply_module_color(&mut cfg, module, spec, true);
                                }
                            }
                        }
                    }
                    _ => match value {
                        Value::String(v) => set_module_color(&mut cfg, &lower, false, v),
                        Value::Table(_) => apply_module_color(&mut cfg, &lower, value, false),
                        _ => {}
                    },
                }
            }
        }

        if let Some(keys) = table.get("keys").and_then(Value::as_table) {
            for (name, value) in keys {
                if let Some(v) = value.as_str() {
                    cfg.keys.insert(name.to_ascii_lowercase(), v.to_string());
                }
            }
        }

        if let Some(custom) = table.get("custom").and_then(Value::as_array) {
            for item in custom {
                match item {
                    Value::String(s) => {
                        let (key, value) = match s.split_once('|') {
                            Some((k, v)) => (k.trim().to_string(), v.trim().to_string()),
                            None => (String::new(), s.trim().to_string()),
                        };
                        if !value.is_empty() {
                            cfg.custom.push(make_custom(key, value));
                        }
                    }
                    Value::Table(t) => {
                        // Spasi leading/trailing di key dan value custom itu bagian layout tema.
                        let key = t.get("key").and_then(Value::as_str).unwrap_or("").to_string();
                        let command = t.get("command").and_then(Value::as_str);
                        let value = t.get("value").and_then(Value::as_str).unwrap_or("");
                        if let Some(cmd) = command {
                            let cmd = cmd.trim();
                            if !cmd.is_empty() {
                                cfg.custom.push(CustomEntry {
                                    key,
                                    value: cmd.to_string(),
                                    is_command: true,
                                });
                            }
                        } else if !value.trim().is_empty() {
                            cfg.custom.push(make_custom(key, value.to_string()));
                        }
                    }
                    _ => {}
                }
            }
        }

        if let Some(disk) = table.get("disk").and_then(Value::as_table) {
            if let Some(v) = disk.get("mount").and_then(Value::as_str) {
                if !v.trim().is_empty() {
                    cfg.disk_mount = v.trim().to_string();
                }
            }
        }
        if let Some(datetime) = table.get("datetime").and_then(Value::as_table) {
            if let Some(v) = datetime.get("format").and_then(Value::as_str) {
                if !v.is_empty() {
                    cfg.datetime_format = v.to_string();
                }
            }
        }

        Ok(cfg)
    }
}

fn set_module_color(cfg: &mut Config, module: &str, value: bool, color: &str) {
    if color.trim().is_empty() {
        return;
    }
    let entry = cfg
        .module_colors
        .entry(module.trim().to_ascii_lowercase())
        .or_default();
    if value {
        entry.value = Some(color.to_string());
    } else {
        entry.key = Some(color.to_string());
    }
}

fn apply_module_color(cfg: &mut Config, module: &str, spec: &Value, value_only: bool) {
    match spec {
        Value::String(s) => set_module_color(cfg, module, value_only, s),
        Value::Table(t) => {
            for (k, v) in t {
                let Some(s) = v.as_str() else {
                    continue;
                };
                match k.to_ascii_lowercase().as_str() {
                    "key" | "key_color" | "keycolor" => set_module_color(cfg, module, false, s),
                    "value" | "output" | "value_color" | "valuecolor" | "output_color"
                    | "outputcolor" => set_module_color(cfg, module, true, s),
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

fn apply_title_colors(cfg: &mut Config, parts: &toml::map::Map<String, Value>) {
    for (k, v) in parts {
        let Some(s) = v.as_str() else {
            continue;
        };
        let name = match k.to_ascii_lowercase().as_str() {
            "user" | "user_name" | "user-name" => "title_user",
            "at" | "at_symbol" => "title_at",
            "host" | "host_name" | "host-name" => "title_host",
            _ => continue,
        };
        cfg.colors.insert(name.to_string(), s.to_string());
    }
}

fn make_custom(key: String, value: String) -> CustomEntry {
    if let Some(cmd) = value.strip_prefix('$') {
        CustomEntry {
            key,
            value: cmd.trim().to_string(),
            is_command: true,
        }
    } else {
        CustomEntry {
            key,
            value,
            is_command: false,
        }
    }
}

fn apply_padding(padding: &mut LogoPadding, table: &toml::map::Map<String, Value>) {
    let fields = [
        ("top", &mut padding.top),
        ("left", &mut padding.left),
        ("right", &mut padding.right),
        ("bottom", &mut padding.bottom),
    ];
    for (name, slot) in fields {
        if let Some(v) = table.get(name).and_then(Value::as_integer) {
            if v >= 0 {
                *slot = v as usize;
            }
        }
    }
}

pub fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

pub fn expand_tilde(path: &str) -> PathBuf {
    if path == "~" {
        return home_dir();
    }
    if let Some(rest) = path.strip_prefix("~/") {
        return home_dir().join(rest);
    }
    PathBuf::from(path)
}

pub fn config_dir() -> PathBuf {
    if let Some(xdg) = env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg).join("ryufetch");
    }
    home_dir().join(".config/ryufetch")
}

pub fn default_config_path() -> PathBuf {
    config_dir().join("config.toml")
}

pub fn config_search_paths() -> Vec<PathBuf> {
    let mut paths = vec![default_config_path()];
    let etc = PathBuf::from("/etc/ryufetch/config.toml");
    if !paths.contains(&etc) {
        paths.push(etc);
    }
    paths
}

pub fn gen_config(path: Option<&str>) -> Result<PathBuf, String> {
    let target = match path {
        Some(p) => expand_tilde(p),
        None => default_config_path(),
    };
    if target.exists() {
        return Err(format!("config sudah ada: {}", target.display()));
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("gagal buat folder {}: {e}", parent.display()))?;
    }
    fs::write(&target, DEFAULT_CONFIG_TEMPLATE)
        .map_err(|e| format!("gagal tulis config {}: {e}", target.display()))?;
    Ok(target)
}

fn toml_quote(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

fn modules_array_block(modules: &[String]) -> String {
    let items: Vec<String> = modules
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let comma = if i + 1 < modules.len() { "," } else { "" };
            format!("{}{}", toml_quote(name), comma)
        })
        .collect();

    let mut lines = vec!["modules = [".to_string()];
    let mut current = String::from("  ");
    for item in items {
        if current.len() > 2 && current.len() + item.len() + 1 > 78 {
            lines.push(current);
            current = String::from("  ");
        }
        if current.len() > 2 {
            current.push(' ');
        }
        current.push_str(&item);
    }
    if current.len() > 2 {
        lines.push(current);
    }
    lines.push("]".to_string());
    lines.join("\n")
}

pub fn render_config(modules: &[String], logo: &str, minimal: bool) -> String {
    let modules_block = modules_array_block(modules);
    let logo_line = format!("logo = {}", toml_quote(logo));

    if minimal {
        return format!(
            "# ryufetch config (dibuat dengan `ryufetch --gen-config`)\n{modules_block}\n{logo_line}\n"
        );
    }

    let mut out = DEFAULT_CONFIG_TEMPLATE.to_string();
    if let Some(start) = out.find("modules = [") {
        if let Some(rel_end) = out[start..].find("\n]") {
            let end = start + rel_end + 2;
            out.replace_range(start..end, &modules_block);
        }
    }
    out.replacen("logo = \"auto\"", &logo_line, 1)
}

pub const DEFAULT_CONFIG_TEMPLATE: &str = r#"# ryufetch config (~/.config/ryufetch/config.toml)
# Semua setting opsional. Bisa digenerate ulang dengan `ryufetch --gen-config`.

# Urutan modul yang ditampilkan (mirip struktur default fastfetch).
# Pilihan: title, separator, os, host, bios, bootmgr, board, chassis, kernel,
# initsystem, uptime, loadavg, processes, packages, shell, editor, display,
# brightness, monitor, lm, de, wm, wmtheme, theme, icons, font, cursor,
# wallpaper, terminal, terminalfont, terminalsize, terminaltheme, cpu,
# cpucache, cpuusage, gpu, top, codec, memory, physicalmemory, swap, disk,
# btrfs, zpool, battery, poweradapter, powerprofile, player, media, publicip,
# localip, dns, wifi, datetime, locale, vulkan, opencl, users, bluetooth,
# bluetoothradio, sound, camera, gamepad, mouse, keyboard, npu, weather,
# netio, diskio, physicaldisk, tpm, version, user, custom, break, colors
modules = [
  "title", "separator", "os", "host", "kernel", "uptime", "packages",
  "shell", "display", "de", "wm", "wmtheme", "theme", "icons", "font",
  "cursor", "terminal", "terminalfont", "cpu", "gpu", "memory", "swap",
  "disk", "localip", "battery", "poweradapter", "locale", "break", "colors",
]

# Logo: "auto", "none", nama logo bawaan (lihat `ryufetch --list-logos`),
# path file ASCII/PNG, atau nama file di folder logo custom:
#   ~/.config/ryufetch/logos, ~/.local/share/ryufetch/logos,
#   /usr/local/share/ryufetch/logos, /usr/share/ryufetch/logos
# PNG tampil pakai Kitty graphics protocol (ryuway/kitty/wezterm/ghostty);
# di terminal lain otomatis jatuh ke placeholder teks.
logo = "auto"

# Alternatif buat logo PNG + ukuran dalam sel terminal (opsional):
# [logo]
# source = "/path/logo.png"   # atau nama file di folder logos
# width = 32                  # lebar sel (opsional)
# height = 16                 # tinggi sel (opsional, default 16)

[logo_padding]
top = 0
left = 0
right = 4
bottom = 0

[display]
separator = ": "
key_type = "string"      # string | icon | both
key_width = 0            # 0 = otomatis (lebar kolom key)
color = "auto"           # auto | true | false
bright = true            # key/title/logo pakai bright ANSI
pipe = false             # true = matikan warna (sama seperti --pipe)
# logo_protocol = "auto" # auto | kitty | off (off = placeholder teks buat PNG)
# colors_symbol = "block" # block | circle | diamond | star | square | triangle
# colors_padding_left = 0
# colors_padding_right = 0

[colors]
key = "cyan"             # nama warna, kode ANSI, atau hex (#RRGGBB)
title = "cyan"
# title_user = ""        # opsional: warna user / "@" / host terpisah
# title_at = ""
# title_host = ""
# logo = ""              # kosong = warna bawaan logo
# output = ""            # warna value global
# separator = ""
#
# Warna per-modul (opsional, override key/value buat modul tertentu):
# [colors.modules]
# os = "38;5;210"
# kernel = { key = "38;5;84", value = "bright_white" }
# custom0 = "31"
#
# [colors.values]
# cpu = "38;5;75"

[keys]
# Override label modul
os = "OS"
host = "Host"
bios = "BIOS"
bootmgr = "Bootmgr"
board = "Board"
chassis = "Chassis"
kernel = "Kernel"
uptime = "Uptime"
packages = "Packages"
shell = "Shell"
display = "Display"
brightness = "Brightness"
monitor = "Monitor"
lm = "LM"
de = "DE"
wm = "WM"
wmtheme = "WM Theme"
theme = "Theme"
icons = "Icons"
font = "Font"
cursor = "Cursor"
wallpaper = "Wallpaper"
terminal = "Terminal"
terminalfont = "Terminal Font"
terminalsize = "Terminal Size"
terminaltheme = "Terminal Theme"
cpu = "CPU"
cpucache = "CPU Cache"
cpuusage = "CPU Usage"
gpu = "GPU"
top = "Top"
codec = "Codec"
memory = "Memory"
physicalmemory = "Physical Memory"
swap = "Swap"
disk = "Disk"
btrfs = "Btrfs"
zpool = "Zpool"
localip = "Local IP"
publicip = "Public IP"
dns = "DNS"
wifi = "Wifi"
battery = "Battery"
poweradapter = "Power Adapter"
powerprofile = "Power Profile"
player = "Player"
media = "Media"
locale = "Locale"
vulkan = "Vulkan"
opencl = "OpenCL"
users = "Users"
bluetooth = "Bluetooth"
bluetoothradio = "Bluetooth Radio"
sound = "Sound"
camera = "Camera"
gamepad = "Gamepad"
mouse = "Mouse"
keyboard = "Keyboard"
npu = "NPU"
weather = "Weather"
netio = "Net IO"
diskio = "Disk IO"
physicaldisk = "Physical Disk"
tpm = "TPM"
editor = "Editor"
initsystem = "Init System"
processes = "Processes"
version = "Version"
user = "User"
datetime = "Date & Time"
loadavg = "Load Average"

[disk]
mount = "/"              # mount point untuk modul disk

[datetime]
format = "%Y-%m-%d %H:%M:%S"

# Custom module (tampilkan dengan menambahkan "custom" ke modules):
# [[custom]]
# key = "Arch?"
# value = "BTW I use Arch"
#
# [[custom]]
# key = "Kernel Cmd"
# command = "uname -r"
#
# Placeholder untuk value/command:
# {user} {host} {distro} {kernel} {uptime} {shell}
# Value yang diawali "$" juga dijalankan sebagai shell command.
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modules_logo_display_and_keys() {
        let cfg = Config::from_toml(
            r#"
modules = ["os", "custom", "memory"]
logo = "Tux"

[logo_padding]
left = 1
right = 2

[display]
separator = " -> "
key_type = "both"
key_width = 7
color = true
bright = false

[colors]
key = "green"

[keys]
memory = "RAM"

[[custom]]
key = "Tag"
value = "hi {user}"

[[custom]]
key = "Cmd"
command = "printf ok"
"#,
        )
        .expect("config valid");
        assert_eq!(cfg.modules, vec!["os", "custom", "memory"]);
        assert_eq!(cfg.logo, "Tux");
        assert_eq!(cfg.logo_padding.left, 1);
        assert_eq!(cfg.logo_padding.right, 2);
        assert_eq!(cfg.separator, " -> ");
        assert_eq!(cfg.key_type, KeyType::Both);
        assert_eq!(cfg.key_width, 7);
        assert_eq!(cfg.color, ColorMode::Always);
        assert!(!cfg.bright);
        assert_eq!(cfg.color_for("key"), Some("green"));
        assert_eq!(cfg.key_for("memory"), "RAM");
        assert_eq!(cfg.custom.len(), 2);
        assert!(!cfg.custom[0].is_command);
        assert_eq!(cfg.custom[0].value, "hi {user}");
        assert!(cfg.custom[1].is_command);
        assert_eq!(cfg.custom[1].value, "printf ok");
    }

    #[test]
    fn preserves_custom_layout_whitespace() {
        let cfg = Config::from_toml(
            "[[custom]]\nkey = \"  OS Age \"\nvalue = \"  border  \"\n\n[[custom]]\nkey = \"  Cmd\"\ncommand = \"printf ok\"\n",
        )
        .expect("config valid");
        assert_eq!(cfg.custom.len(), 2);
        assert_eq!(cfg.custom[0].key, "  OS Age ");
        assert_eq!(cfg.custom[0].value, "  border  ");
        assert_eq!(cfg.custom[1].key, "  Cmd");
        assert!(cfg.custom[1].is_command);
    }

    #[test]
    fn legacy_custom_dollar_is_command() {
        let cfg = Config::from_toml("custom = [\"Kernel|$uname -r\"]\n").expect("config valid");
        assert_eq!(cfg.custom.len(), 1);
        assert_eq!(cfg.custom[0].key, "Kernel");
        assert!(cfg.custom[0].is_command);
        assert_eq!(cfg.custom[0].value, "uname -r");
    }

    #[test]
    fn generated_template_is_valid() {
        let cfg = Config::from_toml(DEFAULT_CONFIG_TEMPLATE).expect("template valid");
        assert_eq!(cfg.modules, DEFAULT_MODULES.iter().map(|m| m.to_string()).collect::<Vec<_>>());
        assert_eq!(cfg.color, ColorMode::Auto);
        assert_eq!(cfg.logo_padding.right, 4);
    }

    #[test]
    fn render_minimal_and_full_configs() {
        let mods = vec!["os".to_string(), "kernel".to_string()];
        let minimal = render_config(&mods, "none", true);
        let cfg = Config::from_toml(&minimal).expect("minimal valid");
        assert_eq!(cfg.modules, mods);
        assert_eq!(cfg.logo, "none");
        assert!(!minimal.contains("[display]"));

        let full = render_config(&mods, "Gentoo", false);
        let cfg = Config::from_toml(&full).expect("full valid");
        assert_eq!(cfg.modules, mods);
        assert_eq!(cfg.logo, "Gentoo");
        assert!(full.contains("[display]"));
    }

    #[test]
    fn parses_module_title_and_accent_colors() {
        let mut cfg = Config::from_toml(
            r##"
[colors]
key = "cyan"
logo = "#ff79c6"
os = "31"
title = { user = "red", at = "yellow", host = "blue" }

[colors.modules]
kernel = "32"
cpu = { key = "38;5;75", value = "bright_white" }

[colors.values]
memory = "34"
"##,
        )
        .expect("config valid");
        assert_eq!(cfg.color_for("logo"), Some("#ff79c6"));
        assert_eq!(cfg.key_color_for("os"), Some("31"));
        assert_eq!(cfg.key_color_for("kernel"), Some("32"));
        assert_eq!(cfg.key_color_for("cpu"), Some("38;5;75"));
        assert_eq!(cfg.value_color_for("cpu"), Some("bright_white"));
        assert_eq!(cfg.value_color_for("memory"), Some("34"));
        assert_eq!(cfg.key_color_for("unknown"), Some("cyan"));
        assert_eq!(cfg.title_color_for("user"), Some("red"));
        assert_eq!(cfg.title_color_for("at"), Some("yellow"));
        assert_eq!(cfg.title_color_for("host"), Some("blue"));

        cfg.apply_accent("magenta");
        assert_eq!(cfg.key_color_for("os"), Some("magenta"));
        assert_eq!(cfg.title_color_for("user"), Some("magenta"));
        assert_eq!(cfg.value_color_for("cpu"), Some("bright_white"));

        cfg.override_key_color("green");
        assert_eq!(cfg.key_color_for("os"), Some("green"));
        cfg.override_value_color("white");
        assert_eq!(cfg.value_color_for("cpu"), Some("white"));
    }

    #[test]
    fn parses_logo_table_protocol_and_generated_png_template() {
        let cfg = Config::from_toml(
            r#"
[logo]
source = "logo.png"
width = 20
height = 12
padding = { top = 1, left = 2, right = 3, bottom = 4 }

[display]
logo_protocol = "kitty"
"#,
        )
        .expect("config valid");
        assert_eq!(cfg.logo, "logo.png");
        assert_eq!(cfg.logo_width, Some(20));
        assert_eq!(cfg.logo_height, Some(12));
        assert_eq!(cfg.logo_protocol, LogoProtocol::Kitty);
        assert_eq!(cfg.logo_padding.top, 1);
        assert_eq!(cfg.logo_padding.left, 2);
        assert_eq!(cfg.logo_padding.right, 3);
        assert_eq!(cfg.logo_padding.bottom, 4);

        let template = Config::from_toml(DEFAULT_CONFIG_TEMPLATE).expect("template valid");
        assert_eq!(template.logo_protocol, LogoProtocol::Auto);
        assert_eq!(template.logo_width, None);
    }

    #[test]
    fn invalid_toml_is_rejected() {
        assert!(Config::from_toml("modules = [").is_err());
    }
}
