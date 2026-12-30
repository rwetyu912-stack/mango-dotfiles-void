use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::config::{Colors, Config, Rgba};

const PALETTE_REL: &str = "mango-theme/palette.conf";

pub fn file_mtime(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok().and_then(|m| m.modified().ok())
}

pub fn palette_path(cfg: &Config) -> Option<PathBuf> {
    let custom = cfg.theme.palette_path.trim();
    if !custom.is_empty() {
        return Some(expand_home(custom));
    }
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(dir).join(PALETTE_REL));
    }
    std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(|home| PathBuf::from(home).join(".config").join(PALETTE_REL))
}

/// Path palet yang dipantau; `None` kalau auto-sync dimatikan atau HOME nggak ketemu.
pub fn active_palette_path(cfg: &Config) -> Option<PathBuf> {
    if !cfg.theme.auto_sync {
        return None;
    }
    palette_path(cfg)
}

fn expand_home(value: &str) -> PathBuf {
    if value == "~" {
        if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
            return PathBuf::from(home);
        }
    } else if let Some(rest) = value.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(value)
}

/// Isi `palette.conf` hasil `set-wallpaper` (dipakai bareng GTK/Foot/Mako/Mango).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Palette {
    pub bg: Option<Rgba>,
    pub text: Option<Rgba>,
    pub accent: Option<Rgba>,
    pub net: Option<Rgba>,
    pub mem: Option<Rgba>,
    pub clock: Option<Rgba>,
    pub sep: Option<Rgba>,
    pub empty: Option<Rgba>,
    pub urgent: Option<Rgba>,
    pub hover: Option<Rgba>,
}

impl Palette {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text =
            fs::read_to_string(path).map_err(|e| format!("gagal baca {}: {e}", path.display()))?;
        Self::parse(&text).map_err(|e| format!("{} tidak valid: {e}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut palette = Self::default();
        let mut seen = 0usize;

        for (idx, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let value = value.trim();
            let slot = match key {
                "bg" => &mut palette.bg,
                "text" => &mut palette.text,
                "accent" => &mut palette.accent,
                "net" => &mut palette.net,
                "mem" => &mut palette.mem,
                "clock" => &mut palette.clock,
                "sep" => &mut palette.sep,
                "empty" => &mut palette.empty,
                "urgent" => &mut palette.urgent,
                "hover" => &mut palette.hover,
                _ => continue,
            };
            let color = Rgba::parse(value).map_err(|e| format!("baris {}: {key}: {e}", idx + 1))?;
            *slot = Some(color);
            seen += 1;
        }

        if seen == 0 {
            return Err("nggak ada warna yang dikenal (bg/text/accent/net/mem/clock/sep/empty/urgent/hover)".into());
        }
        Ok(palette)
    }

    /// Terapkan palet ke warna bar. `host` sengaja nggak ditimpa (nggak ada di palet).
    pub fn apply(&self, colors: &mut Colors) {
        if let Some(bg) = self.bg {
            colors.background = bg;
        }
        if let Some(accent) = self.accent {
            colors.active = accent;
            colors.hover_text = accent;
            colors.host_underline = accent;
        }
        if let Some(hover) = self.hover {
            colors.hover_background = hover;
        }
        if let Some(text) = self.text {
            colors.occupied = text;
            colors.title = text;
        }
        if let Some(empty) = self.empty {
            colors.inactive = empty;
        }
        if let Some(urgent) = self.urgent {
            colors.urgent = urgent;
        }
        if let Some(net) = self.net {
            colors.appid = net;
            colors.cpu = net;
            colors.cpu_underline = net;
        }
        if let Some(sep) = self.sep {
            colors.separator = sep;
        }
        if let Some(mem) = self.mem {
            colors.ram = mem;
            colors.ram_underline = mem;
        }
        if let Some(clock) = self.clock {
            colors.clock = clock;
            colors.clock_underline = clock;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "# generated
wallpaper=/home/topi/wallpaper/plain.png
bg=#171717
text=#E4E4E4
accent=#F2F2F2
net=#C8C8C8
mem=#D4D4D4
clock=#E0E0E0
sep=#3A3A3A
empty=#6B6B6B
urgent=#D0D0D0
hover=#262626
";

    #[test]
    fn parses_and_applies_palette() {
        let palette = Palette::parse(SAMPLE).unwrap();
        let mut colors = Colors::default();
        colors.host = Rgba::parse("#123456").unwrap();
        palette.apply(&mut colors);

        assert_eq!(colors.background, Rgba::parse("#171717").unwrap());
        assert_eq!(colors.active, Rgba::parse("#F2F2F2").unwrap());
        assert_eq!(colors.hover_text, Rgba::parse("#F2F2F2").unwrap());
        assert_eq!(colors.host_underline, Rgba::parse("#F2F2F2").unwrap());
        assert_eq!(colors.hover_background, Rgba::parse("#262626").unwrap());
        assert_eq!(colors.occupied, Rgba::parse("#E4E4E4").unwrap());
        assert_eq!(colors.title, Rgba::parse("#E4E4E4").unwrap());
        assert_eq!(colors.inactive, Rgba::parse("#6B6B6B").unwrap());
        assert_eq!(colors.urgent, Rgba::parse("#D0D0D0").unwrap());
        assert_eq!(colors.appid, Rgba::parse("#C8C8C8").unwrap());
        assert_eq!(colors.cpu, Rgba::parse("#C8C8C8").unwrap());
        assert_eq!(colors.separator, Rgba::parse("#3A3A3A").unwrap());
        assert_eq!(colors.ram, Rgba::parse("#D4D4D4").unwrap());
        assert_eq!(colors.clock, Rgba::parse("#E0E0E0").unwrap());
        assert_eq!(colors.host, Rgba::parse("#123456").unwrap());
    }

    #[test]
    fn rejects_empty_or_bad_palette() {
        assert!(Palette::parse("# cuma komentar\n").is_err());
        assert!(Palette::parse("wallpaper=/tmp/a.png\n").is_err());
        assert!(Palette::parse("bg=#GGGGGG\n").is_err());
    }

    #[test]
    fn auto_sync_palette_path_follows_config() {
        let mut cfg = Config::default();
        cfg.theme.auto_sync = false;
        assert!(palette_path(&cfg).is_some());
        assert!(active_palette_path(&cfg).is_none());

        cfg.theme.auto_sync = true;
        cfg.theme.palette_path = "/tmp/custom-palette.conf".into();
        assert_eq!(
            active_palette_path(&cfg),
            Some(PathBuf::from("/tmp/custom-palette.conf"))
        );
    }
}
