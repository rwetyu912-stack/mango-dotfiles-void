use std::env;
use std::iter::Peekable;
use std::vec::IntoIter;

use crate::config::{self, KeyType, LogoProtocol};
use crate::logo::{custom_logo_lines, list_custom_logos, parse_png_size};
use crate::logos::all_builtin_logos;
use crate::modules::MODULES;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Run,
    Help,
    Version,
    VersionRaw,
    ListModules,
    ListLogos,
    ListConfigPaths,
    PrintLogos,
    PrintStructure,
    GenConfig(Option<String>),
}

#[derive(Debug, Clone)]
pub struct Cli {
    pub action: Action,
    pub config: Option<String>,
    pub structure: Option<String>,
    pub logo: Option<String>,
    pub logo_width: Option<usize>,
    pub logo_height: Option<usize>,
    pub logo_protocol: Option<LogoProtocol>,
    pub pipe: Option<bool>,
    pub json: bool,
    pub key_type: Option<KeyType>,
    pub key_width: Option<usize>,
    pub separator: Option<String>,
    pub padding_left: Option<usize>,
    pub padding_right: Option<usize>,
    pub padding_top: Option<usize>,
    pub padding_bottom: Option<usize>,
    pub accent: Option<String>,
    pub key_color: Option<String>,
    pub value_color: Option<String>,
    pub logo_color: Option<String>,
    pub title_color: Option<String>,
    pub separator_color: Option<String>,
    pub check: bool,
}

impl Default for Cli {
    fn default() -> Self {
        Self {
            action: Action::Run,
            config: None,
            structure: None,
            logo: None,
            logo_width: None,
            logo_height: None,
            logo_protocol: None,
            pipe: None,
            json: false,
            key_type: None,
            key_width: None,
            separator: None,
            padding_left: None,
            padding_right: None,
            padding_top: None,
            padding_bottom: None,
            accent: None,
            key_color: None,
            value_color: None,
            logo_color: None,
            title_color: None,
            separator_color: None,
            check: false,
        }
    }
}

type Args = Peekable<IntoIter<String>>;

fn next_value(it: &mut Args, inline: Option<&str>, option: &str) -> Result<String, String> {
    if let Some(v) = inline {
        return Ok(v.to_string());
    }
    it.next()
        .ok_or_else(|| format!("opsi {option} butuh nilai (lihat `ryufetch --help`)"))
}

fn parse_usize(value: &str, option: &str) -> Result<usize, String> {
    value
        .trim()
        .parse::<usize>()
        .map_err(|_| format!("nilai {option} harus angka >= 0: {value}"))
}

fn parse_dimension(value: &str, option: &str) -> Result<usize, String> {
    let n = parse_usize(value, option)?;
    if n == 0 {
        return Err(format!("nilai {option} harus >= 1: {value}"));
    }
    Ok(n)
}

fn parse_bool(value: &str, option: &str) -> Result<bool, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" | "1" => Ok(true),
        "false" | "no" | "off" | "0" => Ok(false),
        _ => Err(format!("nilai {option} harus true/false: {value}")),
    }
}

fn optional_bool(it: &mut Args, inline: Option<&str>, option: &str) -> Result<bool, String> {
    if let Some(v) = inline {
        return parse_bool(v, option);
    }
    if let Some(next) = it.peek() {
        if next.eq_ignore_ascii_case("true") || next.eq_ignore_ascii_case("false") {
            let value = it.next().unwrap_or_default();
            return parse_bool(&value, option);
        }
    }
    Ok(true)
}

pub fn parse() -> Result<Cli, String> {
    let mut cli = Cli::default();
    let mut it: Args = env::args().skip(1).collect::<Vec<_>>().into_iter().peekable();

    while let Some(arg) = it.next() {
        let (name, inline) = if arg.starts_with("--") {
            match arg.split_once('=') {
                Some((n, v)) => (n, Some(v)),
                None => (arg.as_str(), None),
            }
        } else {
            (arg.as_str(), None)
        };

        match name {
            "-h" | "--help" => cli.action = Action::Help,
            "-v" | "--version" => cli.action = Action::Version,
            "--version-raw" => cli.action = Action::VersionRaw,
            "--list-modules" => cli.action = Action::ListModules,
            "--list-logos" => cli.action = Action::ListLogos,
            "--list-config-paths" => cli.action = Action::ListConfigPaths,
            "--print-logos" => cli.action = Action::PrintLogos,
            "--print-structure" => cli.action = Action::PrintStructure,
            "--gen-config" => {
                let path = if let Some(v) = inline {
                    if v.is_empty() { None } else { Some(v.to_string()) }
                } else if let Some(next) = it.peek() {
                    if !next.starts_with('-') {
                        it.next()
                    } else {
                        None
                    }
                } else {
                    None
                };
                cli.action = Action::GenConfig(path);
            }
            "-j" | "--json" => {
                cli.json = optional_bool(&mut it, inline, "--json")?;
            }
            "--pipe" => {
                cli.pipe = Some(optional_bool(&mut it, inline, "--pipe")?);
            }
            "-c" | "--config" => {
                cli.config = Some(next_value(&mut it, inline, "--config")?);
            }
            "-s" | "--structure" => {
                cli.structure = Some(next_value(&mut it, inline, "--structure")?);
            }
            "-l" | "--logo" => {
                cli.logo = Some(next_value(&mut it, inline, "--logo")?);
            }
            "--no-logo" => cli.logo = Some("none".to_string()),
            "--file" => cli.logo = Some(next_value(&mut it, inline, "--file")?),
            "--key-type" => {
                let value = next_value(&mut it, inline, "--key-type")?;
                cli.key_type = Some(
                    KeyType::parse(&value)
                        .ok_or_else(|| format!("key-type tidak dikenal: {value} (string|icon|both)"))?,
                );
            }
            "--key-width" => {
                let value = next_value(&mut it, inline, "--key-width")?;
                cli.key_width = Some(parse_usize(&value, "--key-width")?);
            }
            "--separator" => {
                cli.separator = Some(next_value(&mut it, inline, "--separator")?);
            }
            "--logo-width" => {
                let value = next_value(&mut it, inline, "--logo-width")?;
                cli.logo_width = Some(parse_dimension(&value, "--logo-width")?);
            }
            "--logo-height" => {
                let value = next_value(&mut it, inline, "--logo-height")?;
                cli.logo_height = Some(parse_dimension(&value, "--logo-height")?);
            }
            "--logo-protocol" => {
                let value = next_value(&mut it, inline, "--logo-protocol")?;
                cli.logo_protocol = Some(LogoProtocol::parse(&value).ok_or_else(|| {
                    format!("logo-protocol tidak dikenal: {value} (auto|kitty|off)")
                })?);
            }
            "--logo-padding" => {
                let value = next_value(&mut it, inline, "--logo-padding")?;
                let n = parse_usize(&value, "--logo-padding")?;
                cli.padding_left = Some(n);
                cli.padding_right = Some(n);
            }
            "--logo-padding-left" => {
                let value = next_value(&mut it, inline, "--logo-padding-left")?;
                cli.padding_left = Some(parse_usize(&value, "--logo-padding-left")?);
            }
            "--logo-padding-right" => {
                let value = next_value(&mut it, inline, "--logo-padding-right")?;
                cli.padding_right = Some(parse_usize(&value, "--logo-padding-right")?);
            }
            "--logo-padding-top" => {
                let value = next_value(&mut it, inline, "--logo-padding-top")?;
                cli.padding_top = Some(parse_usize(&value, "--logo-padding-top")?);
            }
            "--logo-padding-bottom" => {
                let value = next_value(&mut it, inline, "--logo-padding-bottom")?;
                cli.padding_bottom = Some(parse_usize(&value, "--logo-padding-bottom")?);
            }
            "--accent" => {
                cli.accent = Some(next_value(&mut it, inline, "--accent")?);
            }
            "--key-color" => {
                cli.key_color = Some(next_value(&mut it, inline, "--key-color")?);
            }
            "--value-color" => {
                cli.value_color = Some(next_value(&mut it, inline, "--value-color")?);
            }
            "--logo-color" => {
                cli.logo_color = Some(next_value(&mut it, inline, "--logo-color")?);
            }
            "--title-color" => {
                cli.title_color = Some(next_value(&mut it, inline, "--title-color")?);
            }
            "--separator-color" => {
                cli.separator_color = Some(next_value(&mut it, inline, "--separator-color")?);
            }
            "--check" | "--doctor" => {
                cli.check = true;
            }
            _ => {
                if let Some(v) = arg.strip_prefix("-c") {
                    if !v.is_empty() && arg.starts_with("-c") && !arg.starts_with("--") {
                        cli.config = Some(v.to_string());
                        continue;
                    }
                }
                if let Some(v) = arg.strip_prefix("-l") {
                    if !v.is_empty() && !arg.starts_with("--") {
                        cli.logo = Some(v.to_string());
                        continue;
                    }
                }
                if let Some(v) = arg.strip_prefix("-s") {
                    if !v.is_empty() && !arg.starts_with("--") {
                        cli.structure = Some(v.to_string());
                        continue;
                    }
                }
                return Err(format!("opsi tidak dikenal: {arg} (lihat `ryufetch --help`)"));
            }
        }
    }

    Ok(cli)
}

pub const HELP: &str = "\
ryufetch - fast system info fetch tool written in Rust

USAGE:
    ryufetch [OPTIONS]

INFORMATIVE OPTIONS:
    -h, --help                    Tampilkan bantuan ini
    -v, --version                 Tampilkan versi
        --version-raw             Tampilkan versi mentah (major.minor.patch)
        --list-config-paths       Tampilkan path pencarian config
        --list-modules            Tampilkan modul yang didukung
        --list-logos              Tampilkan logo bawaan + logo custom
        --print-logos             Cetak semua logo (bawaan + custom)
        --print-structure         Tampilkan struktur modul default
    -j, --json[=BOOL]             Output dalam format JSON

CONFIG OPTIONS:
    -c, --config <PATH|none>      Pakai file config TOML (none = tanpa config)
        --gen-config [PATH]       Generate config TOML (interaktif di terminal)
        --check, --doctor         Cek config, modul, logo, dan warna yang aktif

LOGO OPTIONS:
    -l, --logo <NAME|PATH>        Nama logo bawaan, path file ASCII/PNG, \"auto\", atau \"none\"
        --no-logo                 Sembunyikan logo
        --file <PATH>             Singkatan untuk --logo <PATH>
        --logo-width <N>          Lebar logo PNG dalam sel terminal
        --logo-height <N>         Tinggi logo PNG dalam sel terminal
        --logo-protocol <ENUM>    auto | kitty | off (off = placeholder teks buat PNG)
        --logo-padding <N>        Padding kiri & kanan logo
        --logo-padding-left <N>   Padding kiri logo
        --logo-padding-right <N>  Padding kanan logo (jarak ke teks)
        --logo-padding-top <N>    Padding atas logo
        --logo-padding-bottom <N> Padding bawah logo

DISPLAY OPTIONS:
    -s, --structure <LIST>        Pilih/urutkan modul, pisah dengan ':'
        --separator <STR>         Separator key-value (default \": \")
        --key-type <ENUM>         string | icon | both
        --key-width <N>           Lebar kolom key (0 = otomatis)
        --pipe[=BOOL]             Matikan warna (cocok untuk pipe/script)

COLOR OPTIONS:
        --accent <COLOR>          Ganti warna key, title, separator, dan semua key modul
        --key-color <COLOR>       Override warna key (semua modul)
        --value-color <COLOR>     Override warna value (semua modul)
        --title-color <COLOR>     Override warna title
        --separator-color <COLOR> Override warna separator
        --logo-color <COLOR>      Override warna logo
    Format warna: nama ANSI (red, bright_cyan), kode SGR (38;5;210),
     truecolor (38;2;R;G;B), atau hex (#ff79c6).

CONFIG:
    ~/.config/ryufetch/config.toml
    /etc/ryufetch/config.toml

MODULES:
    title, separator, os, host, bios, bootmgr, board, chassis, kernel,
    initsystem, uptime, loadavg, processes, packages, shell, editor, display,
    brightness, monitor, lm, de, wm, wmtheme, theme, icons, font, cursor,
    wallpaper, terminal, terminalfont, terminalsize, terminaltheme, cpu,
    cpucache, cpuusage, gpu, top, codec, memory, physicalmemory, swap, disk,
    btrfs, zpool, battery, poweradapter, powerprofile, player, media, publicip,
    localip, dns, wifi, datetime, locale, vulkan, opencl, users, bluetooth,
    bluetoothradio, sound, camera, gamepad, mouse, keyboard, npu, weather,
    netio, diskio, physicaldisk, tpm, version, user, custom, break, colors

CUSTOM LOGOS:
    ~/.config/ryufetch/logos/
    ~/.local/share/ryufetch/logos/
    /usr/local/share/ryufetch/logos/
    /usr/share/ryufetch/logos/
";

pub fn display_module_name(name: &str) -> String {
    match name {
        "os" => "OS".to_string(),
        "wm" => "WM".to_string(),
        "cpu" => "CPU".to_string(),
        "gpu" => "GPU".to_string(),
        "de" => "DE".to_string(),
        "localip" => "LocalIp".to_string(),
        "datetime" => "DateTime".to_string(),
        "loadavg" => "LoadAvg".to_string(),
        "custom" => "Custom".to_string(),
        other
            if other.starts_with("custom")
                && other.len() > 6
                && other[6..].chars().all(|c| c.is_ascii_digit()) =>
        {
            "Custom".to_string()
        }
        "wmtheme" => "WMTheme".to_string(),
        "terminalfont" => "TerminalFont".to_string(),
        "terminalsize" => "TerminalSize".to_string(),
        "terminaltheme" => "TerminalTheme".to_string(),
        "poweradapter" => "PowerAdapter".to_string(),
        "initsystem" => "InitSystem".to_string(),
        "bios" => "BIOS".to_string(),
        "bootmgr" => "Bootmgr".to_string(),
        "board" => "Board".to_string(),
        "chassis" => "Chassis".to_string(),
        "lm" => "LM".to_string(),
        "brightness" => "Brightness".to_string(),
        "monitor" => "Monitor".to_string(),
        "wallpaper" => "Wallpaper".to_string(),
        "cpucache" => "CPUCache".to_string(),
        "cpuusage" => "CPUUsage".to_string(),
        "top" => "Top".to_string(),
        "codec" => "Codec".to_string(),
        "physicalmemory" => "PhysicalMemory".to_string(),
        "btrfs" => "Btrfs".to_string(),
        "zpool" => "Zpool".to_string(),
        "powerprofile" => "PowerProfile".to_string(),
        "player" => "Player".to_string(),
        "media" => "Media".to_string(),
        "publicip" => "PublicIp".to_string(),
        "dns" => "DNS".to_string(),
        "wifi" => "Wifi".to_string(),
        "vulkan" => "Vulkan".to_string(),
        "opencl" => "OpenCL".to_string(),
        "users" => "Users".to_string(),
        "bluetooth" => "Bluetooth".to_string(),
        "bluetoothradio" => "BluetoothRadio".to_string(),
        "sound" => "Sound".to_string(),
        "camera" => "Camera".to_string(),
        "gamepad" => "Gamepad".to_string(),
        "mouse" => "Mouse".to_string(),
        "keyboard" => "Keyboard".to_string(),
        "npu" => "NPU".to_string(),
        "weather" => "Weather".to_string(),
        "netio" => "NetIO".to_string(),
        "diskio" => "DiskIO".to_string(),
        "physicaldisk" => "PhysicalDisk".to_string(),
        "tpm" => "TPM".to_string(),
        _ => {
            let mut chars = name.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => String::new(),
            }
        }
    }
}

pub fn print_modules() {
    for (i, info) in MODULES.iter().enumerate() {
        println!(
            "{})  {:<16} : {}",
            i + 1,
            display_module_name(info.name),
            info.description
        );
    }
}

pub fn print_logos() {
    println!("Builtin logos:");
    for (i, logo) in all_builtin_logos().iter().enumerate() {
        let aliases: Vec<String> = logo
            .aliases
            .iter()
            .filter(|alias| !alias.eq_ignore_ascii_case(logo.name))
            .map(|alias| format!("\"{alias}\""))
            .collect();
        if aliases.is_empty() {
            println!("{})  \"{}\"", i + 1, logo.name);
        } else {
            println!("{})  \"{}\" {}", i + 1, logo.name, aliases.join(" "));
        }
    }
    let custom = list_custom_logos();
    if !custom.is_empty() {
        println!();
        println!("Custom logos:");
        for (i, logo) in custom.iter().enumerate() {
            let kind = if logo.is_image { "PNG" } else { "text" };
            println!(
                "{})  \"{}\" ({}, {})",
                i + 1,
                logo.name,
                logo.path.display(),
                kind
            );
        }
    }
}

pub fn print_structure() {
    let list: Vec<String> = config::DEFAULT_MODULES
        .iter()
        .map(|m| display_module_name(m))
        .collect();
    println!("{}", list.join(":"));
}

pub fn print_config_paths() {
    for path in config::config_search_paths() {
        let mark = if path.exists() { " (*)" } else { "" };
        println!("{}{}", path.display(), mark);
    }
}

pub fn print_all_logos() {
    for logo in all_builtin_logos() {
        println!("{}:", logo.name);
        println!("{}", logo.lines);
        println!();
    }
    for custom in list_custom_logos() {
        if custom.is_image {
            match parse_png_size(&custom.path) {
                Ok((w, h)) => {
                    println!("{}:", custom.name);
                    println!("[PNG image {w}x{h}]");
                    println!();
                }
                Err(err) => eprintln!("ryufetch: {err}"),
            }
        } else if let Some(lines) = custom_logo_lines(&custom.path) {
            println!("{}:", custom.name);
            println!("{}", lines.join("\n"));
            println!();
        }
    }
}
