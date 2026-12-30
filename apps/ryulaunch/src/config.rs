use std::fs;
use std::path::Path;

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub background: u32,
    pub text: u32,
    pub message: u32,
    pub prompt: u32,
    pub placeholder: u32,
    pub input: u32,
    pub match_color: u32,
    pub selection: u32,
    pub selection_text: u32,
    pub selection_match: u32,
    pub counter: u32,
    pub border: u32,
}

impl Default for Palette {
    fn default() -> Self {
        Palette {
            background: 0xFF202030,
            text: 0xFFA6ADC8,
            message: 0xFF8E94AD,
            prompt: 0xFFE8C07D,
            placeholder: 0xFF6E7389,
            input: 0xFFCDD6F4,
            match_color: 0xFFE8C07D,
            selection: 0xFF46485A,
            selection_text: 0xFFCDD6F4,
            selection_match: 0xFFE8C07D,
            counter: 0xFF8E94AD,
            border: 0xFF46485A,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    pub prompt: String,
    pub placeholder: String,
    pub font: String,
    pub terminal: String,

    pub width_chars: u32,
    pub lines: u32,
    pub horizontal_pad: i32,
    pub vertical_pad: i32,
    pub inner_pad: i32,
    pub border_width: i32,
    pub radius: i32,
    pub selection_radius: i32,

    pub icons_enabled: bool,
    pub categories_enabled: bool,
    pub show_comments: bool,
    pub grid: bool,
    pub grid_cols: u32,
    pub grid_rows: u32,
    pub palette: Palette,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            prompt: ">".to_string(),
            placeholder: "Cari aplikasi...".to_string(),
            font: "JetBrainsMono Nerd Font Mono 12".to_string(),
            terminal: "foot -e {cmd}".to_string(),
            width_chars: 40,
            lines: 10,
            horizontal_pad: 16,
            vertical_pad: 10,
            inner_pad: 4,
            border_width: 0,
            radius: 14,
            selection_radius: 8,
            icons_enabled: true,
            categories_enabled: true,
            show_comments: true,
            grid: false,
            grid_cols: 4,
            grid_rows: 2,
            palette: Palette::default(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    None,
    Main,
    Colors,
    Border,
    Ui,
    Behavior,
}

fn getenv_nonempty(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

impl Config {
    pub fn load() -> Config {
        let mut cfg = Config::default();
        let home = getenv_nonempty("HOME").unwrap_or_else(|| "/home".to_string());
        let config_home = getenv_nonempty("XDG_CONFIG_HOME")
            .unwrap_or_else(|| format!("{}/.config", home));

        let fuzzel_path = format!("{}/fuzzel/fuzzel.ini", config_home);
        cfg.apply_file(&fuzzel_path);

        let own_path = format!("{}/ryulaunch/config.ini", config_home);
        if Path::new(&own_path).exists() {
            cfg.apply_file(&own_path);
        } else {
            let legacy_path = format!("{}/rushlaunch/config.ini", config_home);
            cfg.apply_file(&legacy_path);
        }
        cfg
    }

    fn apply_file(&mut self, path: &str) {
        let Ok(meta) = fs::metadata(path) else {
            return;
        };
        if meta.len() > 256 * 1024 {
            return;
        }
        let Ok(data) = fs::read(path) else {
            return;
        };
        let text = String::from_utf8_lossy(&data);
        self.apply_ini(&text);
    }

    pub fn apply_ini(&mut self, data: &str) {
        let mut section = Section::None;
        for raw_line in data.split('\n') {
            let line = raw_line.trim_matches(|c| c == ' ' || c == '\t' || c == '\r');
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            if let Some(rest) = line.strip_prefix('[') {
                let Some(end) = rest.find(']') else {
                    continue;
                };
                let name = rest[..end].trim_matches(|c| c == ' ' || c == '\t');
                section = match name {
                    "main" => Section::Main,
                    "colors" => Section::Colors,
                    "border" => Section::Border,
                    "ui" => Section::Ui,
                    "behavior" => Section::Behavior,
                    _ => Section::None,
                };
                continue;
            }
            let Some(eq) = line.find('=') else {
                continue;
            };
            let key = line[..eq].trim_matches(|c| c == ' ' || c == '\t');
            let val = line[eq + 1..].trim_matches(|c| c == ' ' || c == '\t');
            if val.is_empty() {
                continue;
            }

            match section {
                Section::Main => match key {
                    "font" => self.font = fuzzel_font_to_pango(val),
                    "prompt" => self.prompt = truncate_bytes(val, 96),
                    "placeholder" => self.placeholder = truncate_bytes(val, 160),
                    "terminal" => self.terminal = truncate_bytes(val, 384),
                    "width" => self.width_chars = parse_u32(val, self.width_chars, 20, 160),
                    "lines" => self.lines = parse_u32(val, self.lines, 1, 30),
                    "horizontal-pad" => {
                        self.horizontal_pad = parse_i32(val, self.horizontal_pad, 0, 96)
                    }
                    "vertical-pad" => {
                        self.vertical_pad = parse_i32(val, self.vertical_pad, 0, 96)
                    }
                    "inner-pad" => self.inner_pad = parse_i32(val, self.inner_pad, 0, 48),
                    "icons-enabled" => self.icons_enabled = parse_bool(val, self.icons_enabled),
                    "show-comments" => self.show_comments = parse_bool(val, self.show_comments),
                    "categories-enabled" => {
                        self.categories_enabled = parse_bool(val, self.categories_enabled)
                    }
                    _ => {}
                },
                Section::Colors => {
                    let Some(color) = parse_color(val) else {
                        continue;
                    };
                    match key {
                        "background" => self.palette.background = color,
                        "text" => self.palette.text = color,
                        "message" => self.palette.message = color,
                        "prompt" => self.palette.prompt = color,
                        "placeholder" => self.palette.placeholder = color,
                        "input" => self.palette.input = color,
                        "match" => self.palette.match_color = color,
                        "selection" => self.palette.selection = color,
                        "selection-text" => self.palette.selection_text = color,
                        "selection-match" => self.palette.selection_match = color,
                        "counter" => self.palette.counter = color,
                        "border" => self.palette.border = color,
                        _ => {}
                    }
                }
                Section::Border | Section::Ui => {
                    if key == "width" && section == Section::Border {
                        self.border_width = parse_i32(val, self.border_width, 0, 16);
                    } else if key == "radius" {
                        self.radius = parse_i32(val, self.radius, 0, 48);
                    } else if key == "selection-radius" {
                        self.selection_radius = parse_i32(val, self.selection_radius, 0, 32);
                    } else if key == "show-comments" {
                        self.show_comments = parse_bool(val, self.show_comments);
                    }
                }
                Section::Behavior => match key {
                    "categories-enabled" => {
                        self.categories_enabled = parse_bool(val, self.categories_enabled)
                    }
                    "show-comments" => self.show_comments = parse_bool(val, self.show_comments),
                    "icons-enabled" => self.icons_enabled = parse_bool(val, self.icons_enabled),
                    _ => {}
                },
                Section::None => {}
            }
        }
    }
}

fn truncate_bytes(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

fn parse_bool(val: &str, default: bool) -> bool {
    if val.eq_ignore_ascii_case("true")
        || val.eq_ignore_ascii_case("yes")
        || val == "1"
        || val.eq_ignore_ascii_case("on")
    {
        return true;
    }
    if val.eq_ignore_ascii_case("false")
        || val.eq_ignore_ascii_case("no")
        || val == "0"
        || val.eq_ignore_ascii_case("off")
    {
        return false;
    }
    default
}

fn parse_u32(val: &str, default: u32, min_v: u32, max_v: u32) -> u32 {
    match val.parse::<u32>() {
        Ok(n) => n.clamp(min_v, max_v),
        Err(_) => default,
    }
}

fn parse_i32(val: &str, default: i32, min_v: i32, max_v: i32) -> i32 {
    match val.parse::<i32>() {
        Ok(n) => n.clamp(min_v, max_v),
        Err(_) => default,
    }
}

pub fn parse_color(val: &str) -> Option<u32> {
    let hex = val.strip_prefix('#')?;
    if hex.len() != 6 && hex.len() != 8 {
        return None;
    }
    let mut rgb: u32 = 0;
    for ch in hex[..6].bytes() {
        let d = match ch {
            b'0'..=b'9' => (ch - b'0') as u32,
            b'a'..=b'f' => (ch - b'a' + 10) as u32,
            b'A'..=b'F' => (ch - b'A' + 10) as u32,
            _ => return None,
        };
        rgb = (rgb << 4) | d;
    }
    let mut alpha: u32 = 0xFF;
    if hex.len() == 8 {
        alpha = 0;
        for ch in hex[6..8].bytes() {
            let d = match ch {
                b'0'..=b'9' => (ch - b'0') as u32,
                b'a'..=b'f' => (ch - b'a' + 10) as u32,
                b'A'..=b'F' => (ch - b'A' + 10) as u32,
                _ => return None,
            };
            alpha = (alpha << 4) | d;
        }
    }
    Some((alpha << 24) | rgb)
}

/// Convert fuzzel/fontconfig style "Family:size=12" to Pango "Family 12".
pub fn fuzzel_font_to_pango(input: &str) -> String {
    let Some(colon) = input.find(':') else {
        return truncate_bytes(input, 192);
    };
    let family = input[..colon].trim_matches(|c| c == ' ' || c == '\t');
    let mut size_pt: Option<f32> = None;
    for part_raw in input[colon + 1..].split(':') {
        let part = part_raw.trim_matches(|c| c == ' ' || c == '\t');
        if let Some(rest) = part.strip_prefix("size=") {
            size_pt = rest.parse::<f32>().ok();
        } else if let Some(rest) = part.strip_prefix("pixelsize=") {
            if let Ok(px) = rest.parse::<f32>() {
                size_pt = Some(px * 0.75);
            }
        }
    }
    let out = match size_pt {
        Some(sz) => {
            let num = if (sz - sz.round()).abs() < 0.05 {
                format!("{}", sz.round() as i32)
            } else {
                let raw = format!("{:.2}", sz);
                let mut end = raw.len();
                while end > 0 && raw.as_bytes()[end - 1] == b'0' {
                    end -= 1;
                }
                if end > 0 && raw.as_bytes()[end - 1] == b'.' {
                    end -= 1;
                }
                raw[..end].to_string()
            };
            format!("{} {}", family, num)
        }
        None => family.to_string(),
    };
    truncate_bytes(&out, 192)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_parses_fuzzel_theme() {
        let mut cfg = Config::default();
        cfg.apply_ini(
            "[main]\n\
             font=JetBrainsMono Nerd Font Mono:size=12\n\
             prompt=>\n\
             placeholder=Cari aplikasi...\n\
             width=40\n\
             lines=10\n\
             [colors]\n\
             background=#202030ff\n\
             prompt=#E8C07Dff\n\
             selection=#46485Aff\n\
             [border]\n\
             width=0\n\
             radius=0\n",
        );
        assert_eq!(cfg.font, "JetBrainsMono Nerd Font Mono 12");
        assert_eq!(cfg.width_chars, 40);
        assert_eq!(cfg.palette.background, 0xFF202030);
        assert_eq!(cfg.palette.prompt, 0xFFE8C07D);
        assert_eq!(cfg.radius, 0);
        assert_eq!(cfg.selection_radius, 8);
    }

    #[test]
    fn color_parsing_6_and_8_hex_digits() {
        assert_eq!(parse_color("#E8C07D"), Some(0xFFE8C07D));
        assert_eq!(parse_color("#20203080"), Some(0x80202030));
        assert_eq!(parse_color("blue"), None);
    }

    #[test]
    fn font_conversion_pixelsize() {
        assert_eq!(
            fuzzel_font_to_pango("JetBrainsMono Nerd Font Mono:pixelsize=18"),
            "JetBrainsMono Nerd Font Mono 13.5"
        );
    }
}
