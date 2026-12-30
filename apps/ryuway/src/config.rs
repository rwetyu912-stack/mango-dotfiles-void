use std::path::PathBuf;

#[derive(Debug, Clone)]
enum Value {
    String(String),
    Integer(i64),
    Float(f64),
    Boolean(bool),
    Array(Vec<Value>),
}

fn strip_comment(line: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (i, ch) in line.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if q == '"' && ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
        } else if ch == '"' || ch == '\'' {
            quote = Some(ch);
        } else if ch == '#' {
            return &line[..i];
        }
    }
    line
}

fn find_unquoted(line: &str, target: char) -> Option<usize> {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (i, ch) in line.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if q == '"' && ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
        } else if ch == '"' || ch == '\'' {
            quote = Some(ch);
        } else if ch == target {
            return Some(i);
        }
    }
    None
}

fn parse_quoted_string(raw: &str) -> Result<String, String> {
    let bytes = raw.as_bytes();
    if bytes.is_empty() {
        return Err("empty string".to_string());
    }
    let quote = bytes[0];
    if quote != b'"' && quote != b'\'' {
        return Err("expected quoted string".to_string());
    }
    let mut out = String::new();
    let mut i = 1usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b == quote {
            if !raw[i + 1..].trim().is_empty() {
                return Err("unexpected characters after string".to_string());
            }
            return Ok(out);
        }
        if quote == b'"' && b == b'\\' {
            i += 1;
            if i >= bytes.len() {
                return Err("unterminated escape".to_string());
            }
            match bytes[i] {
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'"' => out.push('"'),
                b'\\' => out.push('\\'),
                b'u' => {
                    if i + 4 >= bytes.len() {
                        return Err("short unicode escape".to_string());
                    }
                    let hex = &raw[i + 1..i + 5];
                    let code = u32::from_str_radix(hex, 16)
                        .map_err(|_| "invalid unicode escape".to_string())?;
                    let ch =
                        char::from_u32(code).ok_or_else(|| "invalid unicode escape".to_string())?;
                    out.push(ch);
                    i += 4;
                }
                _ => return Err("invalid escape sequence".to_string()),
            }
            i += 1;
            continue;
        }
        let ch = raw[i..]
            .chars()
            .next()
            .ok_or_else(|| "invalid utf-8".to_string())?;
        out.push(ch);
        i += ch.len_utf8();
    }
    Err("unterminated string".to_string())
}

fn split_array_items(inner: &str) -> Result<Vec<&str>, String> {
    let mut items = Vec::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut depth = 0usize;
    let mut start = 0usize;
    for (i, ch) in inner.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if q == '"' && ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '[' => depth += 1,
            ']' => {
                if depth == 0 {
                    return Err("unexpected ]".to_string());
                }
                depth -= 1;
            }
            ',' if depth == 0 => {
                let part = inner[start..i].trim();
                if !part.is_empty() {
                    items.push(part);
                }
                start = i + 1;
            }
            _ => {}
        }
    }
    if quote.is_some() {
        return Err("unterminated string in array".to_string());
    }
    let tail = inner[start..].trim();
    if !tail.is_empty() {
        items.push(tail);
    }
    Ok(items)
}

fn parse_value(raw: &str) -> Result<Value, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("missing value".to_string());
    }
    let first = raw.as_bytes()[0];
    if first == b'"' || first == b'\'' {
        return parse_quoted_string(raw).map(Value::String);
    }
    if raw == "true" {
        return Ok(Value::Boolean(true));
    }
    if raw == "false" {
        return Ok(Value::Boolean(false));
    }
    if first == b'[' {
        if !raw.ends_with(']') {
            return Err("unterminated array".to_string());
        }
        let inner = &raw[1..raw.len() - 1];
        let mut items = Vec::new();
        for part in split_array_items(inner)? {
            items.push(parse_value(part)?);
        }
        return Ok(Value::Array(items));
    }
    let cleaned = raw.replace('_', "");
    if let Ok(i) = cleaned.parse::<i64>() {
        return Ok(Value::Integer(i));
    }
    if let Ok(f) = cleaned.parse::<f64>() {
        if f.is_finite() {
            return Ok(Value::Float(f));
        }
    }
    Err(format!("invalid value `{raw}`"))
}

fn parse_config_table(text: &str) -> Result<Vec<(String, Value)>, String> {
    let mut out = Vec::new();
    for (idx, raw_line) in text.lines().enumerate() {
        let line_no = idx + 1;
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            continue;
        }
        let Some(eq) = find_unquoted(line, '=') else {
            return Err(format!("line {line_no}: expected key = value"));
        };
        let raw_key = line[..eq].trim();
        if raw_key.is_empty() {
            return Err(format!("line {line_no}: missing key"));
        }
        let key = if raw_key.starts_with('"') || raw_key.starts_with('\'') {
            parse_quoted_string(raw_key).map_err(|e| format!("line {line_no}: {e}"))?
        } else {
            raw_key.to_string()
        };
        let value =
            parse_value(line[eq + 1..].trim()).map_err(|e| format!("line {line_no}: {e}"))?;
        out.push((key, value));
    }
    Ok(out)
}

pub const FONT_SIZE: f32 = 22.0;
pub const SCROLLBACK_LINES: usize = 2000;
pub const DEFAULT_COLS: usize = 80;
pub const DEFAULT_ROWS: usize = 24;

pub const DEFAULT_FG: u32 = 0xcdd6f4;
pub const DEFAULT_BG: u32 = 0x1e1e2e;
pub const CURSOR_COLOR: u32 = 0xf5e0dc;
pub const SELECTION_BG: u32 = 0x585b70;
pub const SELECTION_FG: u32 = 0xcdd6f4;
pub const SEARCH_BG: u32 = 0xf9e2af;
pub const SEARCH_FG: u32 = 0x1e1e2e;
pub const FONT_PATTERN: &str = "JetBrainsMono Nerd Font Mono";
pub const FONT_FALLBACKS: [&str; 3] = ["monospace", "sans-serif", "emoji"];

pub const PALETTE: [u32; 16] = [
    0x45475a, // black
    0xf38ba8, // red
    0xa6e3a1, // green
    0xf9e2af, // yellow
    0x89b4fa, // blue
    0xf5c2e7, // magenta
    0x94e2d5, // cyan
    0xbac2de, // white
    0x585b70, // bright black
    0xf38ba8, // bright red
    0xa6e3a1, // bright green
    0xf9e2af, // bright yellow
    0x89b4fa, // bright blue
    0xf5c2e7, // bright magenta
    0x94e2d5, // bright cyan
    0xa6adc8, // bright white
];

pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}

pub fn palette_from(p: [u32; 16]) -> [u32; 256] {
    let mut out = [0u32; 256];
    out[..16].copy_from_slice(&p);
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    for i in 0..216 {
        let r = LEVELS[i / 36];
        let g = LEVELS[(i / 6) % 6];
        let b = LEVELS[i % 6];
        out[16 + i] = rgb(r, g, b);
    }
    for i in 0..24 {
        let v = (8 + i * 10) as u8;
        out[232 + i] = rgb(v, v, v);
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorShape {
    Block,
    Underline,
    Beam,
    HollowBlock,
    Hidden,
}

#[derive(Clone)]
pub struct Theme {
    pub fg: u32,
    pub bg: u32,
    pub cursor: u32,
    pub selection_bg: u32,
    pub selection_fg: u32,
    pub palette: [u32; 16],
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            fg: DEFAULT_FG,
            bg: DEFAULT_BG,
            cursor: CURSOR_COLOR,
            selection_bg: SELECTION_BG,
            selection_fg: SELECTION_FG,
            palette: PALETTE,
        }
    }
}

#[derive(Clone)]
pub struct Config {
    pub font_size: f32,
    pub font_pattern: String,
    pub font_fallbacks: Vec<String>,
    pub scrollback: usize,
    pub theme: Theme,
    pub cursor_shape: CursorShape,
    pub cursor_blink: bool,
    pub cursor_blink_interval: u64,
    pub scale: Option<f64>,
    pub bell: bool,
    pub notifications: bool,
    pub font_bold: Option<String>,
    pub font_italic: Option<String>,
    pub font_bold_italic: Option<String>,
    pub line_height: f32,
    pub letter_spacing: f32,
    pub padding_top: f32,
    pub padding_bottom: f32,
    pub padding_left: f32,
    pub padding_right: f32,
    pub opacity: f32,
    pub columns: usize,
    pub rows: usize,
    pub shell: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            font_size: FONT_SIZE,
            font_pattern: FONT_PATTERN.to_string(),
            font_fallbacks: FONT_FALLBACKS.iter().map(|s| s.to_string()).collect(),
            scrollback: SCROLLBACK_LINES,
            theme: Theme::default(),
            cursor_shape: CursorShape::Block,
            cursor_blink: false,
            cursor_blink_interval: 530,
            scale: None,
            bell: true,
            notifications: true,
            font_bold: None,
            font_italic: None,
            font_bold_italic: None,
            line_height: 1.0,
            letter_spacing: 0.0,
            padding_top: 0.0,
            padding_bottom: 0.0,
            padding_left: 0.0,
            padding_right: 0.0,
            opacity: 1.0,
            columns: DEFAULT_COLS,
            rows: DEFAULT_ROWS,
            shell: None,
        }
    }
}

fn config_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME") {
        if !dir.is_empty() {
            return Some(PathBuf::from(dir).join("ryuway"));
        }
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config").join("ryuway"))
}

pub fn config_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("RYUWAY_CONFIG") {
        let p = PathBuf::from(p);
        if !p.as_os_str().is_empty() {
            return Some(p);
        }
    }
    config_dir().map(|d| d.join("config.toml"))
}

fn legacy_ryuterm_path() -> Option<PathBuf> {
    let dir = if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME") {
        if !dir.is_empty() {
            PathBuf::from(dir)
        } else {
            PathBuf::from(std::env::var_os("HOME")?).join(".config")
        }
    } else {
        PathBuf::from(std::env::var_os("HOME")?).join(".config")
    };
    let dir = dir.join("ryuterm");
    let primary = dir.join("config.toml");
    if primary.exists() {
        return Some(primary);
    }
    let legacy = dir.join("config");
    if legacy.exists() {
        return Some(legacy);
    }
    None
}

pub fn load_path() -> Option<PathBuf> {
    if std::env::var_os("RYUWAY_CONFIG").is_some_and(|v| !v.is_empty()) {
        return config_path();
    }
    let primary = config_path()?;
    if primary.exists() {
        return Some(primary);
    }
    let legacy = primary.with_file_name("config");
    if legacy.exists() {
        return Some(legacy);
    }
    if let Some(old) = legacy_ryuterm_path() {
        return Some(old);
    }
    Some(primary)
}

fn apply_env_scale(cfg: &mut Config) {
    if let Ok(v) = std::env::var("RYUWAY_SCALE") {
        if let Ok(s) = v.trim().parse::<f64>() {
            if (0.25..=4.0).contains(&s) {
                cfg.scale = Some(s);
            }
        }
    }
}

fn apply_env_theme(cfg: &mut Config) {
    if let Ok(v) = std::env::var("RYUWAY_THEME") {
        if !v.trim().is_empty() {
            let _ = apply_theme(&v, &mut cfg.theme);
        }
    }
}

pub fn load() -> Config {
    let mut cfg = Config::default();
    if let Some(path) = load_path() {
        if let Ok(text) = std::fs::read_to_string(path) {
            let _ = parse_into_checked(&mut cfg, &text);
        }
    }
    apply_env_theme(&mut cfg);
    apply_env_scale(&mut cfg);
    cfg
}

pub fn load_checked() -> Result<Config, String> {
    let mut cfg = Config::default();
    let path = load_path().ok_or("cannot determine config path")?;
    let text =
        std::fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
    parse_into_checked(&mut cfg, &text).map_err(|e| format!("parse {}: {e}", path.display()))?;
    apply_env_theme(&mut cfg);
    apply_env_scale(&mut cfg);
    Ok(cfg)
}

fn unquote(v: &str) -> &str {
    let v = v.trim();
    if v.len() >= 2 {
        let b = v.as_bytes();
        if (b[0] == b'"' && b[v.len() - 1] == b'"') || (b[0] == b'\'' && b[v.len() - 1] == b'\'') {
            return v[1..v.len() - 1].trim();
        }
    }
    v
}

fn parse_hex_color(s: &str) -> Option<u32> {
    let s = s.trim();
    let hex = s.strip_prefix('#').unwrap_or(s);
    match hex.len() {
        3 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()?;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()?;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()?;
            Some(rgb(r * 17, g * 17, b * 17))
        }
        6 => u32::from_str_radix(hex, 16).ok(),
        _ => None,
    }
}

fn parse_color(s: &str) -> Option<u32> {
    if let Some(c) = parse_hex_color(s) {
        return Some(c);
    }
    let name = s.trim().to_ascii_lowercase().replace([' ', '-'], "_");
    let c = match name.as_str() {
        "black" => 0x000000,
        "red" => 0xff0000,
        "green" => 0x00ff00,
        "yellow" => 0xffff00,
        "blue" => 0x0000ff,
        "magenta" | "fuchsia" => 0xff00ff,
        "cyan" | "aqua" => 0x00ffff,
        "white" => 0xffffff,
        "gray" | "grey" => 0x808080,
        "orange" => 0xffa500,
        "purple" => 0x800080,
        "pink" => 0xffc0cb,
        "teal" => 0x008080,
        "navy" => 0x000080,
        "lime" => 0x00ff00,
        "olive" => 0x808000,
        "maroon" => 0x800000,
        "silver" => 0xc0c0c0,
        _ => return None,
    };
    Some(c)
}

fn parse_cursor_shape(s: &str) -> Option<CursorShape> {
    match s.trim().to_ascii_lowercase().as_str() {
        "block" | "blok" | "square" => Some(CursorShape::Block),
        "underline" | "under" | "garis_bawah" => Some(CursorShape::Underline),
        "beam" | "bar" | "i_beam" | "ibeam" | "line" => Some(CursorShape::Beam),
        "hollow" | "hollow_block" | "outline" => Some(CursorShape::HollowBlock),
        "hidden" | "none" | "off" => Some(CursorShape::Hidden),
        _ => None,
    }
}

pub const THEME_NAMES: &[&str] = &[
    "default",
    "catppuccin-latte",
    "catppuccin-frappe",
    "catppuccin-macchiato",
    "catppuccin-mocha",
    "dracula",
    "nord",
    "gruvbox-dark",
    "gruvbox-light",
    "tokyo-night",
    "solarized-dark",
    "one-dark",
    "rose-pine",
    "rose-pine-moon",
    "everforest",
    "kanagawa",
    "monokai",
    "github-light",
];

pub fn theme_names() -> &'static [&'static str] {
    THEME_NAMES
}

fn theme_key(name: &str) -> String {
    name.trim().to_ascii_lowercase().replace([' ', '-'], "_")
}

pub fn apply_theme(name: &str, theme: &mut Theme) -> bool {
    let p = |a: [u32; 16]| a;
    let key = theme_key(name);
    let (bg, fg, cursor, sel, palette) = match key.as_str() {
        "default" | "catppuccin" | "catppuccin_mocha" | "mocha" => {
            (DEFAULT_BG, DEFAULT_FG, CURSOR_COLOR, SELECTION_BG, PALETTE)
        }
        "catppuccin_latte" | "latte" => (
            0xeff1f5,
            0x4c4f69,
            0xdc8a78,
            0xccd0da,
            p([
                0x5c5f77, 0xd20f39, 0x40a02b, 0xdf8e1d, 0x1e66f5, 0x8839ef, 0x179299, 0xacb0be,
                0x6c6f85, 0xd20f39, 0x40a02b, 0xdf8e1d, 0x1e66f5, 0x8839ef, 0x179299, 0xbcc0cc,
            ]),
        ),
        "catppuccin_frappe" | "frappe" => (
            0x303446,
            0xc6d0f5,
            0xf2d5cf,
            0x51576d,
            p([
                0x51576d, 0xe78284, 0xa6d189, 0xe5c890, 0x8caaee, 0xf4b8e4, 0x81c8be, 0xb5bfe2,
                0x626880, 0xe78284, 0xa6d189, 0xe5c890, 0x8caaee, 0xf4b8e4, 0x81c8be, 0xa5adce,
            ]),
        ),
        "catppuccin_macchiato" | "macchiato" => (
            0x24273a,
            0xcad3f5,
            0xf4dbd6,
            0x494d64,
            p([
                0x494d64, 0xed8796, 0xa6da95, 0xeed49f, 0x8aadf4, 0xf5bde6, 0x8bd5ca, 0xb8c0e0,
                0x5b6078, 0xed8796, 0xa6da95, 0xeed49f, 0x8aadf4, 0xf5bde6, 0x8bd5ca, 0xa5adcb,
            ]),
        ),
        "dracula" => (
            0x282a36,
            0xf8f8f2,
            0xf8f8f2,
            0x44475a,
            p([
                0x21222c, 0xff5555, 0x50fa7b, 0xf1fa8c, 0xbd93f9, 0xff79c6, 0x8be9fd, 0xf8f8f2,
                0x6272a4, 0xff6e6e, 0x69ff94, 0xffffa5, 0xd6acff, 0xff92df, 0xa4ffff, 0xffffff,
            ]),
        ),
        "nord" => (
            0x2e3440,
            0xd8dee9,
            0xd8dee9,
            0x4c566a,
            p([
                0x3b4252, 0xbf616a, 0xa3be8c, 0xebcb8b, 0x81a1c1, 0xb48ead, 0x88c0d0, 0xe5e9f0,
                0x4c566a, 0xbf616a, 0xa3be8c, 0xebcb8b, 0x81a1c1, 0xb48ead, 0x8fbcbb, 0xeceff4,
            ]),
        ),
        "gruvbox" | "gruvbox_dark" => (
            0x282828,
            0xebdbb2,
            0xebdbb2,
            0x504945,
            p([
                0x282828, 0xcc241d, 0x98971a, 0xd79921, 0x458588, 0xb16286, 0x689d6a, 0xa89984,
                0x928374, 0xfb4934, 0xb8bb26, 0xfabd2f, 0x83a598, 0xd3869b, 0x8ec07c, 0xebdbb2,
            ]),
        ),
        "gruvbox_light" => (
            0xfbf1c7,
            0x3c3836,
            0x3c3836,
            0xd5c4a1,
            p([
                0x3c3836, 0xcc241d, 0x98971a, 0xd79921, 0x458588, 0xb16286, 0x689d6a, 0xa89984,
                0x928374, 0xfb4934, 0xb8bb26, 0xfabd2f, 0x83a598, 0xd3869b, 0x8ec07c, 0x3c3836,
            ]),
        ),
        "tokyo_night" | "tokyonight" | "tokyo" => (
            0x1a1b26,
            0xc0caf5,
            0xc0caf5,
            0x33467c,
            p([
                0x15161e, 0xf7768e, 0x9ece6a, 0xe0af68, 0x7aa2f7, 0xbb9af7, 0x7dcfff, 0xa9b1d6,
                0x414868, 0xf7768e, 0x9ece6a, 0xe0af68, 0x7aa2f7, 0xbb9af7, 0x7dcfff, 0xc0caf5,
            ]),
        ),
        "solarized" | "solarized_dark" => (
            0x002b36,
            0x839496,
            0x93a1a1,
            0x073642,
            p([
                0x073642, 0xdc322f, 0x859900, 0xb58900, 0x268bd2, 0xd33682, 0x2aa198, 0xeee8d5,
                0x002b36, 0xcb4b16, 0x586e75, 0x657b83, 0x839496, 0x6c71c4, 0x93a1a1, 0xfdf6e3,
            ]),
        ),
        "one_dark" => (
            0x282c34,
            0xabb2bf,
            0x528bff,
            0x3e4451,
            p([
                0x282c34, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xabb2bf,
                0x5c6370, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xffffff,
            ]),
        ),
        "rose_pine" => (
            0x191724,
            0xe0def4,
            0x524f67,
            0x403d52,
            p([
                0x26233a, 0xeb6f92, 0x31748f, 0xf6c177, 0x9ccfd8, 0xc4a7e7, 0xecebfa, 0x908caa,
                0x6e6a86, 0xeb6f92, 0x31748f, 0xf6c177, 0x9ccfd8, 0xc4a7e7, 0xecebfa, 0xe0def4,
            ]),
        ),
        "rose_pine_moon" | "rosepine_moon" => (
            0x232136,
            0xe0def4,
            0x59546d,
            0x44415a,
            p([
                0x393552, 0xeb6f92, 0x3e8fb0, 0xf6c177, 0x9ccfd8, 0xea9a97, 0xecebfa, 0x908caa,
                0x6e6a86, 0xeb6f92, 0x3e8fb0, 0xf6c177, 0x9ccfd8, 0xea9a97, 0xecebfa, 0xe0def4,
            ]),
        ),
        "everforest" | "everforest_dark" => (
            0x2d353b,
            0xd3c6aa,
            0xe69875,
            0x475258,
            p([
                0x475258, 0xe67e80, 0xa7c080, 0xdbbc7f, 0x7fbbb3, 0xd699b6, 0x83c092, 0xd3c6aa,
                0x7a8478, 0xe67e80, 0xa7c080, 0xdbbc7f, 0x7fbbb3, 0xd699b6, 0x83c092, 0xd3c6aa,
            ]),
        ),
        "kanagawa" | "kanagawa_wave" => (
            0x1f1f28,
            0xdcd7ba,
            0xc8c093,
            0x2d4f67,
            p([
                0x16161d, 0xc34043, 0x76946a, 0xc0a36e, 0x7e9cd8, 0x957fb8, 0x6a9589, 0xc8c093,
                0x727169, 0xe82424, 0xdca561, 0x98bb6c, 0x7fb4ca, 0x938aa9, 0x7aa89f, 0xdcd7ba,
            ]),
        ),
        "monokai" => (
            0x272822,
            0xf8f8f2,
            0xf8f8f0,
            0x49483e,
            p([
                0x272822, 0xf92672, 0xa6e22e, 0xf4bf75, 0x66d9ef, 0xae81ff, 0xa1efe4, 0xf8f8f2,
                0x75715e, 0xf92672, 0xa6e22e, 0xf4bf75, 0x66d9ef, 0xae81ff, 0xa1efe4, 0xf9f8f5,
            ]),
        ),
        "github_light" => (
            0xffffff,
            0x24292e,
            0x044289,
            0xb3d4fc,
            p([
                0x24292e, 0xd73a49, 0x22863a, 0xb08800, 0x0366d6, 0x5a32a3, 0x1b7c83, 0x6a737d,
                0x959da5, 0xd73a49, 0x22863a, 0xb08800, 0x0366d6, 0x5a32a3, 0x1b7c83, 0x6a737d,
            ]),
        ),
        _ => return false,
    };
    theme.bg = bg;
    theme.fg = fg;
    theme.cursor = cursor;
    theme.selection_bg = sel;
    theme.palette = palette;
    true
}

fn theme_setting_key(key: &str) -> bool {
    matches!(key, "theme" | "colorscheme" | "color_theme")
}

pub fn set_theme_text(text: &str, name: &str) -> Result<String, String> {
    let mut probe = Theme::default();
    if !apply_theme(name, &mut probe) {
        return Err(format!(
            "unknown theme `{name}` (try `ryuway --list-themes`)"
        ));
    }
    let clean_name = name.trim().to_ascii_lowercase().replace([' ', '_'], "-");
    let mut out = String::with_capacity(text.len() + 64);
    let mut replaced = false;
    for raw in text.split_inclusive('\n') {
        let (line, ending) = if let Some(stripped) = raw.strip_suffix("\r\n") {
            (stripped, "\r\n")
        } else if let Some(stripped) = raw.strip_suffix('\n') {
            (stripped, "\n")
        } else {
            (raw, "")
        };
        let trimmed = strip_comment(line).trim();
        let is_theme = trimmed
            .split_once('=')
            .map(|(key, _)| {
                let key = key.trim().trim_matches('"').trim_matches('\'');
                theme_setting_key(&key.to_ascii_lowercase().replace([' ', '-'], "_"))
            })
            .unwrap_or(false);
        if is_theme {
            if !replaced {
                out.push_str(&format!("theme = \"{clean_name}\"{ending}"));
                replaced = true;
            }
            continue;
        }
        out.push_str(raw);
    }
    if !replaced {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&format!("theme = \"{clean_name}\"\n"));
    }
    Ok(out)
}

fn parse_bool(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" | "enable" | "enabled" | "auto" | "visual" | "flash" => {
            Some(true)
        }
        "0" | "false" | "no" | "off" | "disable" | "disabled" | "none" => Some(false),
        _ => None,
    }
}

fn value_as_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Float(f) if f.is_finite() => Some(*f),
        Value::Integer(i) => Some(*i as f64),
        Value::String(s) => s.trim().parse::<f64>().ok().filter(|n| n.is_finite()),
        _ => None,
    }
}

fn value_as_usize(v: &Value) -> Option<usize> {
    match v {
        Value::Integer(i) if *i >= 0 => usize::try_from(*i).ok(),
        Value::String(s) => s.trim().parse::<usize>().ok(),
        _ => None,
    }
}

fn value_as_bool(v: &Value) -> Option<bool> {
    match v {
        Value::Boolean(b) => Some(*b),
        Value::Integer(i) => Some(*i != 0),
        Value::String(s) => parse_bool(s),
        _ => None,
    }
}

fn value_as_string_list(v: &Value) -> Vec<String> {
    match v {
        Value::Array(items) => items
            .iter()
            .filter_map(|item| match item {
                Value::String(s) => {
                    let s = s.trim();
                    if s.is_empty() {
                        None
                    } else {
                        Some(s.to_string())
                    }
                }
                _ => None,
            })
            .collect(),
        Value::String(s) => s
            .split(',')
            .map(|part| unquote(part).trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

fn value_as_padding(v: &Value) -> Option<f32> {
    let n = value_as_f64(v)? as f32;
    if n.is_finite() && (0.0..=200.0).contains(&n) {
        Some(n)
    } else {
        None
    }
}

fn parse_opt_font(value: &str) -> Option<String> {
    let v = value.trim();
    if v.is_empty() || v.eq_ignore_ascii_case("auto") || v.eq_ignore_ascii_case("none") {
        None
    } else {
        Some(v.to_string())
    }
}

fn parse_color_value(v: &Value) -> Option<u32> {
    match v {
        Value::String(s) => parse_color(s),
        _ => None,
    }
}

#[cfg(test)]
pub fn parse_into(cfg: &mut Config, text: &str) {
    let _ = parse_into_checked(cfg, text);
}

fn parse_into_checked(cfg: &mut Config, text: &str) -> Result<(), String> {
    let table = parse_config_table(text)?;
    // TOML tables don't guarantee key order, so apply the base theme first and
    // let explicit color overrides win regardless of where they appear.
    for (raw_key, value) in &table {
        let key = raw_key.trim().to_ascii_lowercase().replace([' ', '-'], "_");
        if matches!(key.as_str(), "theme" | "colorscheme" | "color_theme") {
            if let Value::String(name) = value {
                let _ = apply_theme(name, &mut cfg.theme);
            }
            break;
        }
    }
    for (raw_key, value) in table {
        let key = raw_key.trim().to_ascii_lowercase().replace([' ', '-'], "_");
        if matches!(key.as_str(), "theme" | "colorscheme" | "color_theme") {
            continue;
        }
        match key.as_str() {
            "font" | "font_family" | "font_pattern" | "font_name" => {
                if let Value::String(s) = &value {
                    let v = s.trim();
                    if !v.is_empty() {
                        cfg.font_pattern = v.to_string();
                    }
                }
            }
            "font_size" | "size" | "fontsize" => {
                if let Some(n) = value_as_f64(&value).map(|n| n as f32) {
                    if (6.0..=72.0).contains(&n) {
                        cfg.font_size = n;
                    }
                }
            }
            "fallback_fonts" | "fallback" | "font_fallback" | "font_fallbacks" => {
                let list = value_as_string_list(&value);
                if !list.is_empty() {
                    cfg.font_fallbacks = list;
                }
            }
            "scrollback" | "scrollback_lines" | "history" => {
                if let Some(n) = value_as_usize(&value) {
                    cfg.scrollback = n.min(100_000);
                }
            }
            "background" | "bg" | "background_color" => {
                if let Some(c) = parse_color_value(&value) {
                    cfg.theme.bg = c;
                }
            }
            "foreground" | "fg" | "foreground_color" => {
                if let Some(c) = parse_color_value(&value) {
                    cfg.theme.fg = c;
                }
            }
            "cursor" | "cursor_color" => {
                if let Some(c) = parse_color_value(&value) {
                    cfg.theme.cursor = c;
                }
            }
            "selection" | "selection_bg" | "selection_color" => {
                if let Some(c) = parse_color_value(&value) {
                    cfg.theme.selection_bg = c;
                }
            }
            "selection_foreground" | "selection_fg" => {
                if let Some(c) = parse_color_value(&value) {
                    cfg.theme.selection_fg = c;
                }
            }
            "cursor_shape" | "cursor_style" => {
                if let Value::String(s) = &value {
                    if let Some(shape) = parse_cursor_shape(s) {
                        cfg.cursor_shape = shape;
                    }
                }
            }
            "scale" | "render_scale" => match &value {
                Value::String(s)
                    if s.trim().is_empty() || s.trim().eq_ignore_ascii_case("auto") =>
                {
                    cfg.scale = None;
                }
                _ => {
                    if let Some(s) = value_as_f64(&value) {
                        if (0.25..=4.0).contains(&s) {
                            cfg.scale = Some(s);
                        }
                    }
                }
            },
            "bell" | "visual_bell" | "bell_visual" => {
                if let Some(b) = value_as_bool(&value) {
                    cfg.bell = b;
                }
            }
            "notifications" | "desktop_notifications" | "notify" => {
                if let Some(b) = value_as_bool(&value) {
                    cfg.notifications = b;
                }
            }
            "cursor_blink" | "blink_cursor" | "blink" => {
                if let Some(b) = value_as_bool(&value) {
                    cfg.cursor_blink = b;
                }
            }
            "cursor_blink_interval" | "blink_interval" | "cursor_blink_ms" => {
                if let Some(n) = value_as_usize(&value) {
                    if (100..=5000).contains(&n) {
                        cfg.cursor_blink_interval = n as u64;
                    }
                }
            }
            "bold_font" | "font_bold" => {
                if let Value::String(s) = &value {
                    cfg.font_bold = parse_opt_font(s);
                }
            }
            "italic_font" | "font_italic" => {
                if let Value::String(s) = &value {
                    cfg.font_italic = parse_opt_font(s);
                }
            }
            "bold_italic_font" | "font_bold_italic" => {
                if let Value::String(s) = &value {
                    cfg.font_bold_italic = parse_opt_font(s);
                }
            }
            "line_height" | "lineheight" | "line_spacing" => {
                if let Some(n) = value_as_f64(&value).map(|n| n as f32) {
                    if n.is_finite() && (0.7..=3.0).contains(&n) {
                        cfg.line_height = n;
                    }
                }
            }
            "letter_spacing" | "letter_spacing_px" | "cell_spacing" => {
                if let Some(n) = value_as_f64(&value).map(|n| n as f32) {
                    if n.is_finite() && (-2.0..=24.0).contains(&n) {
                        cfg.letter_spacing = n;
                    }
                }
            }
            "padding" | "window_padding_width" | "padding_all" | "inner_padding" => {
                if let Some(n) = value_as_padding(&value) {
                    cfg.padding_top = n;
                    cfg.padding_bottom = n;
                    cfg.padding_left = n;
                    cfg.padding_right = n;
                }
            }
            "padding_x" | "horizontal_padding" => {
                if let Some(n) = value_as_padding(&value) {
                    cfg.padding_left = n;
                    cfg.padding_right = n;
                }
            }
            "padding_y" | "vertical_padding" => {
                if let Some(n) = value_as_padding(&value) {
                    cfg.padding_top = n;
                    cfg.padding_bottom = n;
                }
            }
            "padding_top" | "pad_top" => {
                if let Some(n) = value_as_padding(&value) {
                    cfg.padding_top = n;
                }
            }
            "padding_bottom" | "pad_bottom" => {
                if let Some(n) = value_as_padding(&value) {
                    cfg.padding_bottom = n;
                }
            }
            "padding_left" | "pad_left" => {
                if let Some(n) = value_as_padding(&value) {
                    cfg.padding_left = n;
                }
            }
            "padding_right" | "pad_right" => {
                if let Some(n) = value_as_padding(&value) {
                    cfg.padding_right = n;
                }
            }
            "opacity" | "background_opacity" | "window_opacity" | "bg_opacity" => {
                if let Some(n) = value_as_f64(&value).map(|n| n as f32) {
                    if n.is_finite() {
                        let n = if n > 1.0 { n / 100.0 } else { n };
                        cfg.opacity = n.clamp(0.05, 1.0);
                    }
                }
            }
            "columns" | "cols" | "window_columns" => {
                if let Some(n) = value_as_usize(&value) {
                    if (10..=500).contains(&n) {
                        cfg.columns = n;
                    }
                }
            }
            "rows" | "window_rows" | "lines" => {
                if let Some(n) = value_as_usize(&value) {
                    if (3..=300).contains(&n) {
                        cfg.rows = n;
                    }
                }
            }
            "shell" | "shell_command" | "startup_shell" => {
                if let Value::String(s) = &value {
                    let v = s.trim();
                    cfg.shell = if v.is_empty() {
                        None
                    } else {
                        Some(v.to_string())
                    };
                }
            }
            _ => {
                if let Some(num) = key.strip_prefix("color") {
                    if let Ok(idx) = num.parse::<usize>() {
                        if idx < 16 {
                            if let Some(c) = parse_color_value(&value) {
                                cfg.theme.palette[idx] = c;
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

pub fn sample_config() -> String {
    r##"# Konfigurasi RyuWay (format TOML)
# File ini dibaca otomatis saat ryuway dijalankan.
# Setelah edit, tekan Ctrl+Shift+R di dalam ryuway buat reload tanpa restart.
# Hapus tanda # di depan baris buat mengaktifkan opsi.

# Font (nama font atau pola fontconfig)
# font = "JetBrainsMono Nerd Font Mono"
# Ukuran font dalam pixel (6-72)
# font_size = 22
# Font cadangan untuk karakter yang tidak ada di font utama
# fallback_fonts = ["monospace", "sans-serif", "emoji"]
# Font khusus bold/italic (opsional; default turunan dari font utama)
# bold_font = "monospace:weight=bold"
# italic_font = "monospace:slant=italic"
# bold_italic_font = "monospace:weight=bold:slant=italic"
# Tinggi baris (pengali, 0.7-3.0) dan jarak antar huruf dalam px (-2..24)
# line_height = 1.0
# letter_spacing = 0
# Ukuran window awal dalam kolom/baris
# columns = 80
# rows = 24
# Shell default (dipisah spasi buat argumen; kosong = pakai $SHELL)
# shell = "fish"
# Jumlah baris riwayat scrollback (0-100000)
# scrollback = 2000

# Tema siap pakai: lihat `ryuway --list-themes` (default, catppuccin-*, dracula,
# nord, gruvbox-*, tokyo-night, solarized-dark, one-dark, rose-pine*, everforest,
# kanagawa, monokai, github-light)
# theme = "default"

# Warna satuan (bisa pakai "#rrggbb", "#rgb", atau nama warna seperti "black"/"white"/"red")
# background = "#1e1e2e"
# foreground = "#cdd6f4"
# cursor = "#f5e0dc"
# selection = "#585b70"
# selection_foreground = "#cdd6f4"
# color0 = "#45475a"
# color1 = "#f38ba8"
# color2 = "#a6e3a1"
# color3 = "#f9e2af"
# color4 = "#89b4fa"
# color5 = "#f5c2e7"
# color6 = "#94e2d5"
# color7 = "#bac2de"
# color8 = "#585b70"
# color9 = "#f38ba8"
# color10 = "#a6e3a1"
# color11 = "#f9e2af"
# color12 = "#89b4fa"
# color13 = "#f5c2e7"
# color14 = "#94e2d5"
# color15 = "#a6adc8"

# Bentuk kursor: block, underline, beam/bar, hollow, hidden
# cursor_shape = "block"
# Kursor berkedip (true/false) dan interval kedip dalam milidetik (100-5000)
# cursor_blink = false
# cursor_blink_interval = 530

# Padding dalam (logical px): semua sisi, atau per sisi
# padding = 8
# padding_left = 12
# padding_right = 12
# padding_top = 8
# padding_bottom = 8

# Opacity background 0.05-1.0 (Wayland ARGB)
# opacity = 1.0

# Skala render Wayland: "auto", atau angka 1.0-4.0 (misal 1.25)
# scale = "auto"

# Bell/alert visual kedip layar saat karakter BEL masuk (true/false)
# bell = true

# Notifikasi desktop via OSC 9 / OSC 99 (butuh notify-send)
# notifications = true
"##
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_simple_config() {
        let mut cfg = Config::default();
        parse_into(
            &mut cfg,
            r##"
            # komentar
            font = "JetBrains Mono"
            font_size = 18
            scrollback = 500
            theme = "dracula"
            background = "#112233"
            color1 = "red"
            cursor_shape = "bar"
            scale = 1.25
            fallback_fonts = ["monospace", "Noto Sans", "emoji"]
            "##,
        );
        assert_eq!(cfg.font_pattern, "JetBrains Mono");
        assert_eq!(cfg.font_size, 18.0);
        assert_eq!(cfg.scrollback, 500);
        assert_eq!(cfg.theme.bg, 0x112233);
        assert_eq!(cfg.theme.palette[1], 0xff0000);
        assert_eq!(cfg.cursor_shape, CursorShape::Beam);
        assert_eq!(cfg.scale, Some(1.25));
        assert_eq!(cfg.font_fallbacks.len(), 3);
    }

    #[test]
    fn parses_ricing_options() {
        let mut cfg = Config::default();
        parse_into(
            &mut cfg,
            r##"
            padding = 8
            padding_x = 12
            padding_top = 6
            line_height = 1.25
            letter_spacing = 1.5
            opacity = 0.85
            columns = 120
            rows = 40
            shell = "/usr/bin/fish -l"
            bold_font = "Iosevka Bold"
            italic_font = "Iosevka Italic"
            cursor_blink = true
            cursor_blink_interval = 400
            bell = false
            scale = "auto"
            "##,
        );
        assert_eq!(cfg.padding_top, 6.0);
        assert_eq!(cfg.padding_bottom, 8.0);
        assert_eq!(cfg.padding_left, 12.0);
        assert_eq!(cfg.padding_right, 12.0);
        assert_eq!(cfg.line_height, 1.25);
        assert_eq!(cfg.letter_spacing, 1.5);
        assert_eq!(cfg.opacity, 0.85);
        assert_eq!(cfg.columns, 120);
        assert_eq!(cfg.rows, 40);
        assert_eq!(cfg.shell.as_deref(), Some("/usr/bin/fish -l"));
        assert_eq!(cfg.font_bold.as_deref(), Some("Iosevka Bold"));
        assert!(cfg.cursor_blink);
        assert_eq!(cfg.cursor_blink_interval, 400);
        assert!(!cfg.bell);
        assert_eq!(cfg.scale, None);
    }

    #[test]
    fn default_font_is_jetbrains_mono_nerd() {
        let cfg = Config::default();
        assert_eq!(cfg.font_pattern, "JetBrainsMono Nerd Font Mono");
        assert_eq!(cfg.font_size, 22.0);
    }

    #[test]
    fn sample_config_is_valid_toml() {
        let table = parse_config_table(&sample_config()).expect("sample config must be valid");
        assert!(table.is_empty());
    }

    #[test]
    fn invalid_toml_keeps_defaults() {
        let mut cfg = Config::default();
        parse_into(&mut cfg, "font_size = ");
        assert_eq!(cfg.font_size, FONT_SIZE);
        assert!(parse_into_checked(&mut cfg, "font_size = ").is_err());
        assert!(parse_into_checked(&mut cfg, "font_size = 20").is_ok());
        assert_eq!(cfg.font_size, 20.0);
    }

    #[test]
    fn parses_color_forms() {
        assert_eq!(parse_color("#abc"), Some(0xaabbcc));
        assert_eq!(parse_color("ff8000"), Some(0xff8000));
        assert_eq!(parse_color("white"), Some(0xffffff));
        assert_eq!(parse_color("not-a-color"), None);
    }

    #[test]
    fn all_builtin_themes_apply() {
        for name in theme_names() {
            let mut theme = Theme::default();
            assert!(apply_theme(name, &mut theme), "theme {name} failed");
        }
        let mut theme = Theme::default();
        assert!(apply_theme("Tokyo-Night", &mut theme));
        assert_eq!(theme.bg, 0x1a1b26);
        assert!(!apply_theme("bogus", &mut theme));
    }

    #[test]
    fn set_theme_text_replaces_or_appends() {
        let original = "# comment\ntheme = \"dracula\"\nfont_size = 18\ncolorscheme = \"nord\"\n";
        let updated = set_theme_text(original, "tokyo-night").unwrap();
        assert!(updated.contains("# comment"));
        assert!(updated.contains("font_size = 18"));
        assert!(updated.contains("theme = \"tokyo-night\""));
        assert!(!updated.contains("dracula"));
        assert!(!updated.contains("colorscheme"));
        let mut cfg = Config::default();
        parse_into(&mut cfg, &updated);
        assert_eq!(cfg.theme.bg, 0x1a1b26);
        assert_eq!(cfg.font_size, 18.0);

        let appended = set_theme_text("font_size = 18", "nord").unwrap();
        assert!(appended.ends_with("theme = \"nord\"\n"));
        assert!(set_theme_text("", "bogus").is_err());
    }

    #[test]
    fn notifications_toggle_parses() {
        let mut cfg = Config::default();
        assert!(cfg.notifications);
        parse_into(&mut cfg, "notifications = false\n");
        assert!(!cfg.notifications);
        parse_into(&mut cfg, "notify = \"yes\"\n");
        assert!(cfg.notifications);
    }
}
