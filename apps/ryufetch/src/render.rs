use std::env;
use std::io::{self, IsTerminal};

use unicode_width::UnicodeWidthStr;

use crate::config::{ColorMode, Config, KeyType};
use crate::logo::Logo;
use crate::modules::{Entry, LineKind};

fn parse_color(spec: &str) -> Option<String> {
    let s = spec.trim();
    if s.is_empty()
        || s == "0"
        || s == "39"
        || s.eq_ignore_ascii_case("default")
        || s.eq_ignore_ascii_case("none")
        || s.eq_ignore_ascii_case("reset")
    {
        return None;
    }
    let lower = s.to_ascii_lowercase();
    let named = match lower.as_str() {
        "black" => Some("30"),
        "red" => Some("31"),
        "green" => Some("32"),
        "yellow" => Some("33"),
        "blue" => Some("34"),
        "magenta" => Some("35"),
        "cyan" => Some("36"),
        "white" => Some("37"),
        "gray" | "grey" | "bright_black" => Some("90"),
        "bright_red" => Some("91"),
        "bright_green" => Some("92"),
        "bright_yellow" => Some("93"),
        "bright_blue" => Some("94"),
        "bright_magenta" => Some("95"),
        "bright_cyan" => Some("96"),
        "bright_white" => Some("97"),
        _ => None,
    };
    if let Some(code) = named {
        return Some(code.to_string());
    }
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || c == ';') {
        return Some(s.to_string());
    }
    if let Some(hex) = s.strip_prefix('#') {
        if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            return Some(format!("38;2;{r};{g};{b}"));
        }
    }
    None
}

pub fn is_valid_color(spec: &str) -> bool {
    let s = spec.trim();
    if s.is_empty()
        || matches!(
            s.to_ascii_lowercase().as_str(),
            "0" | "39" | "default" | "none" | "reset"
        )
    {
        return true;
    }
    parse_color(s).is_some()
}

fn style(code: &str, bright: bool, text: &str) -> String {
    if bright {
        format!("\x1b[1m\x1b[{code}m{text}\x1b[0m")
    } else {
        format!("\x1b[{code}m{text}\x1b[0m")
    }
}

fn colors_enabled(cfg: &Config) -> bool {
    if cfg.pipe {
        return false;
    }
    match cfg.color {
        ColorMode::Always => true,
        ColorMode::Never => false,
        ColorMode::Auto => env::var_os("NO_COLOR").is_none() && io::stdout().is_terminal(),
    }
}

fn key_label(raw: &str, icon: Option<&str>, cfg: &Config) -> String {
    match cfg.key_type {
        KeyType::String => raw.to_string(),
        KeyType::Icon => icon.unwrap_or(raw).to_string(),
        KeyType::Both => match icon {
            Some(icon) => format!("{icon} {raw}"),
            None => raw.to_string(),
        },
    }
}

fn expand_key(raw: &str, icon: Option<&str>) -> String {
    if raw.contains("{icon}") {
        raw.replace("{icon}", icon.unwrap_or(""))
    } else {
        raw.to_string()
    }
}

fn palette_rows(cfg: &Config, enabled: bool) -> Vec<String> {
    let symbol = cfg.colors_symbol.trim().to_ascii_lowercase();
    if symbol.is_empty() || symbol == "block" {
        if enabled {
            let rows: [[u8; 8]; 2] = [
                [40, 41, 42, 43, 44, 45, 46, 47],
                [100, 101, 102, 103, 104, 105, 106, 107],
            ];
            return rows
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|code| format!("\x1b[{code}m   \x1b[0m"))
                        .collect::<String>()
                })
                .collect();
        }
        let row = ["███"; 8].join(" ");
        return vec![row.clone(), row];
    }
    let glyph = match symbol.as_str() {
        "circle" => "●",
        "diamond" => "◆",
        "star" => "★",
        "square" => "■",
        "triangle" => "▲",
        _ => "●",
    };
    let row = (0..8)
        .map(|i| {
            let code = 8 - i;
            if enabled {
                format!("\x1b[38;5;{code}m{glyph}\x1b[0m")
            } else {
                glyph.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    vec![row]
}

fn format_value(value: &str, module: &str, cfg: &Config, enabled: bool) -> String {
    if !enabled {
        return value.to_string();
    }
    match cfg.value_color_for(module).and_then(parse_color) {
        Some(code) => {
            // Value bisa udah punya ANSI sendiri (mis. persen hijau/kuning/merah).
            // Buka ulang warna output setelah reset internal biar sisa teks tetap konsisten.
            let reset = format!("\x1b[0m\x1b[{code}m");
            let inner = value.replace("\x1b[0m", &reset);
            format!("\x1b[{code}m{inner}\x1b[0m")
        }
        None => value.to_string(),
    }
}

fn format_entry(entry: &Entry, cfg: &Config, enabled: bool, key_width: usize) -> Vec<String> {
    match &entry.kind {
        LineKind::Break => vec![String::new()],
        LineKind::Separator => {
            let line = "─".repeat(24);
            let line = if enabled {
                match cfg.color_for("key").and_then(parse_color) {
                    Some(code) => style(&code, cfg.bright, &line),
                    None => line,
                }
            } else {
                line
            };
            vec![line]
        }
        LineKind::Title { user, host } => {
            let line = if !enabled {
                entry.plain.clone()
            } else {
                let user_code = cfg.title_color_for("user").and_then(parse_color);
                let at_code = cfg.title_color_for("at").and_then(parse_color);
                let host_code = cfg.title_color_for("host").and_then(parse_color);
                if user_code.is_none() && at_code.is_none() && host_code.is_none() {
                    entry.plain.clone()
                } else {
                    let mut out = String::new();
                    match user_code {
                        Some(code) => out.push_str(&style(&code, cfg.bright, user)),
                        None => out.push_str(user),
                    }
                    match at_code {
                        Some(code) => out.push_str(&style(&code, cfg.bright, "@")),
                        None => out.push('@'),
                    }
                    match host_code {
                        Some(code) => out.push_str(&style(&code, cfg.bright, host)),
                        None => out.push_str(host),
                    }
                    out
                }
            };
            vec![line]
        }
        LineKind::Colors => {
            let pad_left = " ".repeat(cfg.colors_padding_left);
            let pad_right = " ".repeat(cfg.colors_padding_right);
            let rows = palette_rows(cfg, enabled);
            let mut out = Vec::with_capacity(rows.len());
            match &entry.key {
                Some(raw) if !raw.is_empty() => {
                    let expanded = expand_key(raw, entry.icon);
                    let label = key_label(&expanded, entry.icon, cfg);
                    let label_width = UnicodeWidthStr::width(label.as_str());
                    let pad = key_width.saturating_sub(label_width);
                    let mut prefix = String::new();
                    if enabled {
                        match cfg.key_color_for(&entry.module).and_then(parse_color) {
                            Some(code) => prefix.push_str(&style(&code, cfg.bright, &label)),
                            None => prefix.push_str(&label),
                        }
                    } else {
                        prefix.push_str(&label);
                    }
                    for _ in 0..pad {
                        prefix.push(' ');
                    }
                    if enabled {
                        match cfg.color_for("separator").and_then(parse_color) {
                            Some(code) => prefix.push_str(&style(&code, false, &cfg.separator)),
                            None => prefix.push_str(&cfg.separator),
                        }
                    } else {
                        prefix.push_str(&cfg.separator);
                    }
                    let cont = " ".repeat(
                        label_width
                            + pad
                            + UnicodeWidthStr::width(cfg.separator.as_str()),
                    );
                    for (i, row) in rows.into_iter().enumerate() {
                        if i == 0 {
                            out.push(format!("{prefix}{pad_left}{row}{pad_right}"));
                        } else {
                            out.push(format!("{cont}{pad_left}{row}{pad_right}"));
                        }
                    }
                }
                _ => {
                    for row in rows {
                        out.push(format!("{pad_left}{row}{pad_right}"));
                    }
                }
            }
            out
        }
        LineKind::Normal => {
            let value = if enabled { entry.colored.as_str() } else { entry.plain.as_str() };
            let line = match &entry.key {
                Some(raw) if !raw.is_empty() => {
                    let expanded = expand_key(raw, entry.icon);
                    let label = key_label(&expanded, entry.icon, cfg);
                    let mut out = String::new();
                    if enabled {
                        match cfg.key_color_for(&entry.module).and_then(parse_color) {
                            Some(code) => out.push_str(&style(&code, cfg.bright, &label)),
                            None => out.push_str(&label),
                        }
                    } else {
                        out.push_str(&label);
                    }
                    let pad = key_width
                        .saturating_sub(UnicodeWidthStr::width(label.as_str()));
                    for _ in 0..pad {
                        out.push(' ');
                    }
                    if enabled {
                        match cfg.color_for("separator").and_then(parse_color) {
                            Some(code) => out.push_str(&style(&code, false, &cfg.separator)),
                            None => out.push_str(&cfg.separator),
                        }
                    } else {
                        out.push_str(&cfg.separator);
                    }
                    out.push_str(&format_value(value, &entry.module, cfg, enabled));
                    out
                }
                _ => format_value(value, &entry.module, cfg, enabled),
            };
            vec![line]
        }
    }
}

fn key_column_width(entries: &[Entry], cfg: &Config) -> usize {
    if cfg.key_width > 0 {
        return cfg.key_width;
    }
    let mut max = 0;
    for entry in entries {
        if !matches!(entry.kind, LineKind::Normal | LineKind::Colors) {
            continue;
        }
        let Some(raw) = entry.key.as_deref().filter(|k| !k.is_empty()) else {
            continue;
        };
        let expanded = expand_key(raw, entry.icon);
        let label = key_label(&expanded, entry.icon, cfg);
        max = max.max(UnicodeWidthStr::width(label.as_str()));
    }
    max
}

fn image_placeholder(img: &crate::logo::ImageLogo) -> (Vec<String>, usize) {
    let name = img
        .path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("logo.png");
    let title = format!("PNG  {name}");
    let dims = format!(
        "{}x{} px / {}x{} sel",
        img.px_width, img.px_height, img.cols, img.rows
    );
    let inner = UnicodeWidthStr::width(title.as_str())
        .max(UnicodeWidthStr::width(dims.as_str()))
        .max(12);
    let border = format!("┌{}┐", "─".repeat(inner + 2));
    let mut lines = vec![border.clone()];
    for text in [&title, &dims] {
        let pad = inner.saturating_sub(UnicodeWidthStr::width(text.as_str()));
        lines.push(format!("│ {text}{} │", " ".repeat(pad)));
    }
    lines.push(border);
    (lines, inner + 4)
}

fn render_text(
    info: &[String],
    logo: Option<(&[String], usize, &str)>,
    cfg: &Config,
    enabled: bool,
) -> String {
    let mut out = String::with_capacity(1024);
    let Some((logo_lines, logo_width, logo_color)) = logo.filter(|(lines, _, _)| !lines.is_empty())
    else {
        for line in info {
            out.push_str(line);
            out.push('\n');
        }
        return out;
    };

    for _ in 0..cfg.logo_padding.top {
        out.push('\n');
    }
    let logo_code = parse_color(logo_color).unwrap_or_else(|| "36".to_string());
    let left_spaces = " ".repeat(cfg.logo_padding.left);
    let info_col = cfg.logo_padding.left + logo_width + cfg.logo_padding.right;
    let max_lines = logo_lines.len().max(info.len());
    // Seimbangin posisi vertikal: blok yang lebih pendek ditaruh di tengah blok yang lebih tinggi.
    let logo_offset = info.len().saturating_sub(logo_lines.len()) / 2;
    let info_offset = logo_lines.len().saturating_sub(info.len()) / 2;

    for i in 0..max_lines {
        let logo_line = i
            .checked_sub(logo_offset)
            .and_then(|idx| logo_lines.get(idx));
        let info_line = i.checked_sub(info_offset).and_then(|idx| info.get(idx));
        let mut line = String::new();
        match (logo_line, info_line) {
            (Some(ll), Some(il)) => {
                if !ll.is_empty() {
                    line.push_str(&left_spaces);
                    if enabled {
                        line.push_str(&style(&logo_code, true, ll));
                    } else {
                        line.push_str(ll);
                    }
                }
                if !il.is_empty() {
                    let lw = UnicodeWidthStr::width(ll.as_str());
                    let pad = logo_width.saturating_sub(lw) + cfg.logo_padding.right;
                    line.push_str(&" ".repeat(pad));
                    line.push_str(il);
                }
            }
            (Some(ll), None) => {
                if !ll.is_empty() {
                    line.push_str(&left_spaces);
                    if enabled {
                        line.push_str(&style(&logo_code, true, ll));
                    } else {
                        line.push_str(ll);
                    }
                }
            }
            (None, Some(il)) => {
                if !il.is_empty() {
                    line.push_str(&" ".repeat(info_col));
                    line.push_str(il);
                }
            }
            (None, None) => {}
        }
        out.push_str(&line);
        out.push('\n');
    }
    for _ in 0..cfg.logo_padding.bottom {
        out.push('\n');
    }
    out
}

fn render_image(info: &[String], img: &crate::logo::ImageLogo, cfg: &Config, _enabled: bool) -> String {
    let mut out = String::with_capacity(1024);
    for _ in 0..cfg.logo_padding.top {
        out.push('\n');
    }
    let left_spaces = " ".repeat(cfg.logo_padding.left);
    let right_spaces = " ".repeat(cfg.logo_padding.right);
    let info_col = cfg.logo_padding.left + img.cols + cfg.logo_padding.right;
    let max_lines = img.rows.max(info.len());
    let logo_offset = info.len().saturating_sub(img.rows) / 2;
    let info_offset = img.rows.saturating_sub(info.len()) / 2;
    let id = 100_000u32.wrapping_add(std::process::id() % 1_000_000_000);
    let id = if id == 0 { 1 } else { id };
    let sequence = crate::graphics::kitty_file_sequence(&img.path, img.cols, img.rows, id);
    let logo_cells = " ".repeat(img.cols);

    for i in 0..max_lines {
        let logo_row = i
            .checked_sub(logo_offset)
            .filter(|row| *row < img.rows);
        let info_line = i.checked_sub(info_offset).and_then(|idx| info.get(idx));
        let mut line = String::new();
        match (logo_row, info_line) {
            (Some(row), maybe_info) => {
                line.push_str(&left_spaces);
                if row == 0 {
                    line.push_str(&sequence);
                }
                line.push_str(&logo_cells);
                if let Some(il) = maybe_info.filter(|l| !l.is_empty()) {
                    line.push_str(&right_spaces);
                    line.push_str(il);
                }
            }
            (None, Some(il)) if !il.is_empty() => {
                line.push_str(&" ".repeat(info_col));
                line.push_str(il);
            }
            _ => {}
        }
        out.push_str(&line);
        out.push('\n');
    }
    for _ in 0..cfg.logo_padding.bottom {
        out.push('\n');
    }
    out
}

pub fn render(entries: &[Entry], logo: Option<&Logo>, cfg: &Config, graphics: bool) -> String {
    let key_width = key_column_width(entries, cfg);
    let enabled = colors_enabled(cfg);
    let info: Vec<String> = entries
        .iter()
        .flat_map(|entry| format_entry(entry, cfg, enabled, key_width))
        .collect();

    if let Some(logo) = logo.filter(|l| !l.lines.is_empty() || l.image.is_some()) {
        if let Some(img) = logo.image.as_ref() {
            if graphics && !cfg.pipe {
                return render_image(&info, img, cfg, enabled);
            }
            let (lines, width) = image_placeholder(img);
            return render_text(&info, Some((&lines, width, &logo.color)), cfg, enabled);
        }
        return render_text(
            &info,
            Some((&logo.lines, logo.width, &logo.color)),
            cfg,
            enabled,
        );
    }
    render_text(&info, None, cfg, enabled)
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn json_type(module: &str) -> String {
    match module {
        "break" => "Break".to_string(),
        "separator" => "Separator".to_string(),
        other => crate::cli::display_module_name(other),
    }
}

pub fn render_json(entries: &[Entry]) -> String {
    let mut out = String::from("[\n");
    let mut first = true;
    for entry in entries {
        if matches!(entry.kind, LineKind::Break | LineKind::Separator) {
            continue;
        }
        if !first {
            out.push_str(",\n");
        }
        first = false;
        out.push_str("  {\n");
        out.push_str(&format!("    \"type\": \"{}\",\n", json_type(&entry.module)));
        match &entry.key {
            Some(key) if !key.is_empty() => {
                out.push_str(&format!("    \"key\": \"{}\",\n", json_escape(key)));
            }
            _ => out.push_str("    \"key\": null,\n"),
        }
        out.push_str(&format!(
            "    \"value\": \"{}\"\n",
            json_escape(&entry.plain)
        ));
        out.push_str("  }");
    }
    if !first {
        out.push('\n');
    }
    out.push_str("]\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_entry() -> Entry {
        Entry {
            module: "os".to_string(),
            kind: LineKind::Normal,
            key: Some("OS".to_string()),
            icon: None,
            plain: "Test".to_string(),
            colored: "Test".to_string(),
        }
    }

    #[test]
    fn info_is_vertically_centered_against_taller_logo() {
        let cfg = Config {
            color: ColorMode::Never,
            ..Config::default()
        };
        let logo = Logo {
            lines: vec!["L1".into(), "L2".into(), "L3".into()],
            width: 2,
            color: "cyan".into(),
            image: None,
        };
        let out = render(&[sample_entry()], Some(&logo), &cfg, false);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[0].starts_with("L1"));
        assert!(!lines[0].contains("OS"));
        assert!(lines[1].starts_with("L2"));
        assert!(lines[1].contains("OS: Test"));
        assert!(lines[2].starts_with("L3"));
    }

    #[test]
    fn module_and_title_colors_are_applied() {
        let cfg = Config::from_toml(
            r#"
[colors]
key = "cyan"
title = { user = "red", at = "yellow", host = "blue" }

[colors.modules]
os = { key = "31", value = "32" }
"#,
        )
        .expect("config valid");
        let mut cfg = cfg;
        cfg.color = ColorMode::Always;
        let out = render(&[sample_entry()], None, &cfg, false);
        assert!(out.contains("\x1b[31mOS\x1b[0m"));
        assert!(out.contains("\x1b[32mTest\x1b[0m"));

        let title = Entry {
            module: "title".to_string(),
            kind: LineKind::Title {
                user: "me".to_string(),
                host: "box".to_string(),
            },
            key: None,
            icon: None,
            plain: "me@box".to_string(),
            colored: String::new(),
        };
        let out = render(&[title], None, &cfg, false);
        assert!(out.contains("\x1b[31mme\x1b[0m"));
        assert!(out.contains("\x1b[33m@\x1b[0m"));
        assert!(out.contains("\x1b[34mbox\x1b[0m"));
    }

    #[test]
    fn key_icon_placeholder_and_colors_key_are_rendered() {
        let cfg = Config::from_toml(
            r#"
[display]
separator = ": "
colors_symbol = "circle"

[keys]
os = "{icon} OS"
colors = "Palette"
"#,
        )
        .expect("config valid");
        let mut cfg = cfg;
        cfg.color = ColorMode::Never;
        let os = Entry {
            key: Some("{icon} OS".to_string()),
            icon: Some("N"),
            ..sample_entry()
        };
        let colors = Entry {
            module: "colors".to_string(),
            kind: LineKind::Colors,
            key: Some("Palette".to_string()),
            icon: None,
            plain: String::new(),
            colored: String::new(),
        };
        let out = render(&[os, colors], None, &cfg, false);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines[0], "N OS   : Test");
        assert_eq!(lines[1], "Palette: ● ● ● ● ● ● ● ●");
    }

    #[test]
    fn auto_key_width_aligns_values_and_wide_logo_pads_correctly() {
        let cfg = Config {
            color: ColorMode::Never,
            key_width: 0,
            ..Config::default()
        };
        let entries = vec![
            sample_entry(),
            Entry {
                module: "kernel".to_string(),
                kind: LineKind::Normal,
                key: Some("Kernel".to_string()),
                icon: None,
                plain: "Linux".to_string(),
                colored: "Linux".to_string(),
            },
        ];
        let out = render(&entries, None, &cfg, false);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines[0], "OS    : Test");
        assert_eq!(lines[1], "Kernel: Linux");

        let logo = Logo {
            lines: vec!["界".to_string()],
            width: 2,
            color: "cyan".to_string(),
            image: None,
        };
        let out = render(&[sample_entry()], Some(&logo), &cfg, false);
        assert!(out.lines().next().unwrap_or("").starts_with("界    OS: Test"));
    }

    #[test]
    fn output_color_survives_nested_percent_reset() {
        let cfg = Config {
            color: ColorMode::Always,
            ..Config::default()
        };
        let mut cfg = cfg;
        cfg.colors.insert("output".to_string(), "34".to_string());
        let entry = Entry {
            module: "memory".to_string(),
            kind: LineKind::Normal,
            key: None,
            icon: None,
            plain: "1 GiB / 2 GiB (50%)".to_string(),
            colored: "1 GiB / 2 GiB (\x1b[32m50%\x1b[0m)".to_string(),
        };
        let out = render(&[entry], None, &cfg, false);
        assert!(out.contains("\x1b[34m1 GiB / 2 GiB (\x1b[32m50%\x1b[0m\x1b[34m)\x1b[0m"));
    }

    #[test]
    fn logo_is_vertically_centered_against_taller_info() {
        let cfg = Config {
            color: ColorMode::Never,
            ..Config::default()
        };
        let logo = Logo {
            lines: vec!["LOGO".into()],
            width: 4,
            color: "cyan".into(),
            image: None,
        };
        let entries = vec![
            sample_entry(),
            sample_entry(),
            sample_entry(),
            sample_entry(),
            sample_entry(),
        ];
        let out = render(&entries, Some(&logo), &cfg, false);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 5);
        assert!(!lines[0].contains("LOGO"));
        assert!(!lines[1].contains("LOGO"));
        assert!(lines[2].starts_with("LOGO"));
        assert!(lines[2].contains("OS: Test"));
        assert!(!lines[3].contains("LOGO"));
        assert!(!lines[4].contains("LOGO"));
    }

    #[test]
    fn png_logo_uses_kitty_graphics_and_reserves_cells() {
        let cfg = Config {
            color: ColorMode::Never,
            ..Config::default()
        };
        let logo = Logo {
            lines: Vec::new(),
            width: 20,
            color: "cyan".into(),
            image: Some(crate::logo::ImageLogo {
                path: std::path::PathBuf::from("/tmp/logo.png"),
                px_width: 512,
                px_height: 512,
                cols: 20,
                rows: 10,
            }),
        };
        let out = render(&[sample_entry()], Some(&logo), &cfg, true);
        assert!(out.contains("\x1b_Ga=T,f=100,t=f,q=2,"));
        assert!(out.contains("L3RtcC9sb2dvLnBuZw=="));
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 10);
        assert!(!lines[0].contains("OS"));
        assert!(lines[4].starts_with(&" ".repeat(24)));
        assert!(lines[4].ends_with("    OS: Test"));
    }

    #[test]
    fn png_logo_falls_back_to_text_placeholder() {
        let cfg = Config {
            color: ColorMode::Never,
            ..Config::default()
        };
        let logo = Logo {
            lines: Vec::new(),
            width: 20,
            color: "cyan".into(),
            image: Some(crate::logo::ImageLogo {
                path: std::path::PathBuf::from("/tmp/logo.png"),
                px_width: 512,
                px_height: 512,
                cols: 20,
                rows: 10,
            }),
        };
        let out = render(&[sample_entry()], Some(&logo), &cfg, false);
        assert!(!out.contains("\x1b_G"));
        assert!(out.contains("PNG  logo.png"));
        assert!(out.contains("512x512 px / 20x10 sel"));
        assert!(out.contains("OS: Test"));
    }
}
