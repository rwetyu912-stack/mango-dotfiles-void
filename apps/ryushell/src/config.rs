use serde::Deserialize;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub fn parse(value: &str) -> Result<Self, String> {
        let hex = value.trim().strip_prefix('#').unwrap_or(value.trim());
        if hex.len() != 6 && hex.len() != 8 {
            return Err(format!("warna '{value}' harus #RRGGBB atau #RRGGBBAA"));
        }
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("warna '{value}' bukan hex yang valid"));
        }
        let channel = |range: std::ops::Range<usize>| -> u8 {
            u8::from_str_radix(&hex[range], 16).unwrap_or(0)
        };
        Ok(Self {
            r: channel(0..2),
            g: channel(2..4),
            b: channel(4..6),
            a: if hex.len() == 8 { channel(6..8) } else { 255 },
        })
    }

    pub fn to_color(self) -> tiny_skia::Color {
        tiny_skia::Color::from_rgba8(self.r, self.g, self.b, self.a)
    }
}

impl<'de> Deserialize<'de> for Rgba {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Rgba::parse(&value).map_err(serde::de::Error::custom)
    }
}

impl fmt::Display for Rgba {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.a == 255 {
            write!(f, "#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
        } else {
            write!(
                f,
                "#{:02X}{:02X}{:02X}{:02X}",
                self.r, self.g, self.b, self.a
            )
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Config {
    pub bar: BarConfig,
    pub font: FontConfig,
    pub theme: ThemeConfig,
    pub colors: Colors,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            bar: BarConfig::default(),
            font: FontConfig::default(),
            theme: ThemeConfig::default(),
            colors: Colors::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowLabel {
    #[default]
    Appid,
    Title,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct BarConfig {
    pub height: u32,
    pub padding: i32,
    pub tag_padding_x: i32,
    pub tag_gap: i32,
    pub tag_min_width: i32,
    pub separator: String,
    pub separator_padding: i32,
    pub underline_height: i32,
    pub host_padding: i32,
    pub host_underline: bool,
    pub widget_padding: i32,
    pub title_max_chars: usize,
    pub show_title: bool,
    pub show_host: bool,
    pub show_ram: bool,
    pub show_kernel: bool,
    pub show_clock: bool,
    pub window_label: WindowLabel,
    pub show_window_icon: bool,
    pub ram_format: String,
    pub clock_format: String,
}

impl Default for BarConfig {
    fn default() -> Self {
        Self {
            height: 24,
            padding: 0,
            tag_padding_x: 3,
            tag_gap: 0,
            tag_min_width: 22,
            separator: "│".into(),
            separator_padding: 5,
            underline_height: 2,
            host_padding: 8,
            host_underline: false,
            widget_padding: 10,
            title_max_chars: 42,
            show_title: true,
            show_host: true,
            show_ram: true,
            show_kernel: true,
            show_clock: true,
            window_label: WindowLabel::Appid,
            show_window_icon: false,
            ram_format: "{used}/{total}G".into(),
            clock_format: "%d %b %Y %H:%M".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct FontConfig {
    pub family: String,
    pub size: f32,
    pub bold: bool,
    pub separator_size: f32,
    pub fallbacks: Vec<String>,
}

impl Default for FontConfig {
    fn default() -> Self {
        Self {
            family: "JetBrainsMono Nerd Font".into(),
            size: 13.3,
            bold: true,
            separator_size: 11.0,
            fallbacks: vec![
                "Symbols Nerd Font Mono".into(),
                "Symbols Nerd Font".into(),
                "Noto Sans Symbols2".into(),
                "DejaVu Sans".into(),
            ],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct ThemeConfig {
    pub auto_sync: bool,
    pub palette_path: String,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            auto_sync: true,
            palette_path: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Colors {
    pub background: Rgba,

    pub active: Rgba,
    pub hover_text: Rgba,
    pub hover_background: Rgba,
    pub occupied: Rgba,
    pub inactive: Rgba,
    pub urgent: Rgba,
    pub appid: Rgba,
    pub title: Rgba,
    pub separator: Rgba,

    pub host: Rgba,
    pub host_underline: Rgba,
    pub ram: Rgba,
    pub ram_underline: Rgba,
    pub cpu: Rgba,
    pub cpu_underline: Rgba,
    pub clock: Rgba,
    pub clock_underline: Rgba,
}

impl Default for Colors {
    fn default() -> Self {
        let hex = |r: u8, g: u8, b: u8| Rgba { r, g, b, a: 0xFF };
        Self {
            background: hex(0x17, 0x17, 0x17),

            active: hex(0xF2, 0xF2, 0xF2),
            hover_text: hex(0xF2, 0xF2, 0xF2),
            hover_background: hex(0x26, 0x26, 0x26),
            occupied: hex(0xE4, 0xE4, 0xE4),
            inactive: hex(0x6B, 0x6B, 0x6B),
            urgent: hex(0xD0, 0xD0, 0xD0),
            appid: hex(0xC8, 0xC8, 0xC8),
            title: hex(0xE4, 0xE4, 0xE4),
            separator: hex(0x3A, 0x3A, 0x3A),

            host: hex(0xC4, 0xC4, 0xC4),
            host_underline: hex(0xF2, 0xF2, 0xF2),
            ram: hex(0xD4, 0xD4, 0xD4),
            ram_underline: hex(0xD4, 0xD4, 0xD4),
            cpu: hex(0xC8, 0xC8, 0xC8),
            cpu_underline: hex(0xC8, 0xC8, 0xC8),
            clock: hex(0xE0, 0xE0, 0xE0),
            clock_underline: hex(0xE0, 0xE0, 0xE0),
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text =
            fs::read_to_string(path).map_err(|e| format!("gagal baca {}: {e}", path.display()))?;
        let cfg: Config = toml::from_str(&text)
            .map_err(|e| format!("config {} tidak valid: {e}", path.display()))?;
        cfg.validate()
            .map_err(|e| format!("config {} tidak valid: {e}", path.display()))
    }

    pub fn validate(self) -> Result<Self, String> {
        if !(16..=64).contains(&self.bar.height) {
            return Err("bar.height harus 16..=64".into());
        }
        if self.font.family.trim().is_empty() {
            return Err("font.family tidak boleh kosong".into());
        }
        if !(6.0..=32.0).contains(&self.font.size) || !self.font.size.is_finite() {
            return Err("font.size harus 6..=32".into());
        }
        if !(6.0..=32.0).contains(&self.font.separator_size)
            || !self.font.separator_size.is_finite()
        {
            return Err("font.separator_size harus 6..=32".into());
        }
        if self.bar.separator.is_empty() {
            return Err("bar.separator tidak boleh kosong".into());
        }
        if self.bar.clock_format.trim().is_empty() {
            return Err("bar.clock_format tidak boleh kosong".into());
        }
        if self.bar.ram_format.trim().is_empty() {
            return Err("bar.ram_format tidak boleh kosong".into());
        }
        if self.bar.title_max_chars < 4 {
            return Err("bar.title_max_chars minimal 4".into());
        }
        if self.bar.tag_padding_x < 0
            || self.bar.tag_gap < 0
            || self.bar.tag_min_width < 1
            || self.bar.padding < 0
            || self.bar.separator_padding < 0
            || self.bar.underline_height < 1
            || self.bar.host_padding < 0
            || self.bar.widget_padding < 0
        {
            return Err(
                "ukuran bar tidak boleh negatif (tag_min_width/underline_height minimal 1)".into(),
            );
        }
        if self.bar.underline_height as u32 > self.bar.height {
            return Err("bar.underline_height lebih besar dari bar.height".into());
        }
        Ok(self)
    }

    pub fn example() -> &'static str {
        include_str!("../config/ryushell.toml")
    }
}

pub fn default_config_path() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(dir).join("ryushell").join("config.toml");
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home)
            .join(".config")
            .join("ryushell")
            .join("config.toml");
    }
    PathBuf::from("ryushell.toml")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_colors() {
        assert_eq!(
            Rgba::parse("#202030").unwrap(),
            Rgba {
                r: 0x20,
                g: 0x20,
                b: 0x30,
                a: 255
            }
        );
        assert_eq!(
            Rgba::parse("#11223344").unwrap(),
            Rgba {
                r: 0x11,
                g: 0x22,
                b: 0x33,
                a: 0x44
            }
        );
        assert_eq!(Rgba::parse("AABBCC").unwrap().a, 255);
        assert!(Rgba::parse("#123").is_err());
        assert!(Rgba::parse("#GGGGGG").is_err());
        assert!(Rgba::parse("").is_err());
    }

    #[test]
    fn example_config_matches_defaults_and_is_valid() {
        let cfg: Config = toml::from_str(Config::example()).unwrap();
        assert_eq!(cfg, Config::default());
        assert!(cfg.validate().is_ok());
    }

    #[test]
    fn rejects_bad_values() {
        let mut cfg = Config::default();
        cfg.bar.height = 4;
        assert!(cfg.validate().is_err());

        let mut cfg = Config::default();
        cfg.font.size = f32::NAN;
        assert!(cfg.validate().is_err());

        let mut cfg = Config::default();
        cfg.bar.separator.clear();
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn partial_config_uses_defaults() {
        let cfg: Config = toml::from_str("[bar]\nheight = 28\n").unwrap();
        assert_eq!(cfg.bar.height, 28);
        assert_eq!(cfg.bar.padding, 0);
        assert_eq!(cfg.colors.background, Colors::default().background);
    }

    #[test]
    fn window_label_accepts_appid_and_title() {
        let cfg: Config = toml::from_str("[bar]\nwindow_label = \"title\"\n").unwrap();
        assert_eq!(cfg.bar.window_label, WindowLabel::Title);
        let cfg: Config = toml::from_str("[bar]\nwindow_label = \"appid\"\n").unwrap();
        assert_eq!(cfg.bar.window_label, WindowLabel::Appid);
        assert!(toml::from_str::<Config>("[bar]\nwindow_label = \"ngawur\"\n").is_err());
    }
}
