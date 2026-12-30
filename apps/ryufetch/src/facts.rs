use std::env;
use std::fs;

#[derive(Debug, Clone, Default)]
pub struct OsInfo {
    pub id: String,
    pub id_like: String,
    pub name: String,
    pub pretty: String,
    pub version: String,
    pub version_id: String,
    pub build_id: String,
}

impl OsInfo {
    pub fn display_name(&self) -> String {
        let pretty = self.pretty.trim();
        let base = if !pretty.is_empty() {
            pretty.to_string()
        } else if !self.name.trim().is_empty() {
            let name = self.name.trim();
            let version = self.version.trim();
            if version.is_empty() {
                name.to_string()
            } else {
                format!("{name} {version}")
            }
        } else {
            "Linux".to_string()
        };
        format!("{base} {}", env::consts::ARCH)
    }
}

#[derive(Debug, Clone)]
pub struct Facts {
    pub user: String,
    pub hostname: String,
    pub os: OsInfo,
    pub kernel_name: String,
    pub kernel_release: String,
    pub uptime_secs: u64,
}

impl Facts {
    pub fn collect() -> Self {
        let os = read_os_release();
        let kernel_name = read_trim("/proc/sys/kernel/ostype").unwrap_or_else(|| "Linux".to_string());
        let kernel_release =
            read_trim("/proc/sys/kernel/osrelease").unwrap_or_else(|| "unknown".to_string());
        let hostname = read_trim("/proc/sys/kernel/hostname")
            .filter(|s| !s.is_empty())
            .or_else(|| env::var("HOSTNAME").ok().filter(|s| !s.is_empty()))
            .unwrap_or_else(|| "unknown".to_string());
        let uptime_secs = fs::read_to_string("/proc/uptime")
            .ok()
            .and_then(|s| s.split_whitespace().next().and_then(|v| v.parse::<f64>().ok()))
            .map(|secs| secs.max(0.0) as u64)
            .unwrap_or(0);

        Self {
            user: current_username(),
            hostname,
            os,
            kernel_name,
            kernel_release,
            uptime_secs,
        }
    }

    pub fn distro(&self) -> &str {
        let pretty = self.os.pretty.trim();
        if !pretty.is_empty() {
            pretty
        } else if !self.os.name.trim().is_empty() {
            self.os.name.trim()
        } else {
            "Linux"
        }
    }

    pub fn uptime_text(&self) -> String {
        format_uptime(self.uptime_secs)
    }
}

fn unquote(value: &str) -> String {
    let v = value.trim();
    let inner = if (v.starts_with('"') && v.ends_with('"') && v.len() >= 2)
        || (v.starts_with('\'') && v.ends_with('\'') && v.len() >= 2)
    {
        &v[1..v.len() - 1]
    } else {
        v
    };
    inner.replace("\\\"", "\"").replace("\\\\", "\\")
}

pub fn read_os_release() -> OsInfo {
    let text = fs::read_to_string("/etc/os-release")
        .or_else(|_| fs::read_to_string("/usr/lib/os-release"))
        .unwrap_or_default();
    let mut os = OsInfo::default();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = unquote(value);
        match key.trim() {
            "ID" => os.id = value,
            "ID_LIKE" => os.id_like = value,
            "NAME" => os.name = value,
            "PRETTY_NAME" => os.pretty = value,
            "VERSION" => os.version = value,
            "VERSION_ID" => os.version_id = value,
            "BUILD_ID" => os.build_id = value,
            _ => {}
        }
    }
    if os.pretty.is_empty() {
        os.pretty = os.name.clone();
    }
    os
}

pub fn read_trim(path: &str) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn current_username() -> String {
    if let Ok(user) = env::var("USER") {
        if !user.trim().is_empty() {
            return user;
        }
    }
    if let Ok(user) = env::var("LOGNAME") {
        if !user.trim().is_empty() {
            return user;
        }
    }
    if let Some(uid) = fs::read_to_string("/proc/self/status").ok().and_then(|text| {
        text.lines().find_map(|line| {
            let rest = line.strip_prefix("Uid:")?;
            let real_uid = rest.split_whitespace().next()?;
            Some(real_uid.to_string())
        })
    }) {
        if let Ok(passwd) = fs::read_to_string("/etc/passwd") {
            for line in passwd.lines() {
                let mut fields = line.split(':');
                let name = fields.next().unwrap_or("");
                let _pass = fields.next();
                let user_id = fields.next().unwrap_or("");
                if user_id == uid {
                    return name.to_string();
                }
            }
        }
        return uid;
    }
    "unknown".to_string()
}

pub fn read_ppid(pid: u32) -> Option<(u32, String)> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let open = stat.find('(')?;
    let close = stat.rfind(')')?;
    let comm = stat.get(open + 1..close)?.to_string();
    let rest = stat.get(close + 2..)?;
    let ppid: u32 = rest.split_whitespace().nth(1)?.parse().ok()?;
    Some((ppid, comm))
}

pub fn ancestor_comms() -> Vec<String> {
    let mut out = Vec::new();
    let mut pid = std::process::id();
    for _ in 0..24 {
        let Some((ppid, _)) = read_ppid(pid) else {
            break;
        };
        if ppid <= 1 {
            break;
        }
        let Some((_, comm)) = read_ppid(ppid) else {
            break;
        };
        out.push(comm);
        pid = ppid;
    }
    out
}

pub fn is_shell_name(name: &str) -> bool {
    matches!(
        name.trim_start_matches('-'),
        "sh" | "bash" | "zsh" | "fish" | "dash" | "ksh" | "mksh" | "tcsh" | "csh" | "nu"
            | "elvish" | "xonsh" | "yash" | "ash"
    )
}

fn terminal_alias(comm: &str) -> Option<&'static str> {
    let c = comm.trim_start_matches('-').to_ascii_lowercase();
    if c == "foot" || c == "footclient" {
        Some("foot")
    } else if c.contains("alacritty") {
        Some("alacritty")
    } else if c == "kitty" {
        Some("kitty")
    } else if c.contains("wezterm") {
        Some("wezterm")
    } else if c.contains("ghostty") {
        Some("ghostty")
    } else if c.contains("gnome-terminal") {
        Some("gnome-terminal")
    } else if c.contains("konsole") {
        Some("konsole")
    } else if c == "xterm" {
        Some("xterm")
    } else if c.contains("urxvt") {
        Some("urxvt")
    } else if c == "st" {
        Some("st")
    } else if c.contains("xfce4-terminal") {
        Some("xfce4-terminal")
    } else if c.contains("lxterminal") {
        Some("lxterminal")
    } else if c.contains("qterminal") {
        Some("qterminal")
    } else if c.contains("terminator") {
        Some("terminator")
    } else if c.contains("tilix") {
        Some("tilix")
    } else if c.contains("sakura") {
        Some("sakura")
    } else if c == "rio" {
        Some("rio")
    } else if c == "contour" {
        Some("contour")
    } else if c == "hyper" {
        Some("hyper")
    } else {
        None
    }
}

pub fn detect_terminal() -> String {
    if let Ok(v) = env::var("TERM_PROGRAM") {
        let v = v.trim();
        if !v.is_empty() && !v.eq_ignore_ascii_case("dumb") && !v.eq_ignore_ascii_case("unknown") {
            return v.to_string();
        }
    }
    let hints = [
        ("KITTY_WINDOW_ID", "kitty"),
        ("WEZTERM_PANE", "wezterm"),
        ("WEZTERM_EXECUTABLE", "wezterm"),
        ("GHOSTTY_RESOURCES_DIR", "ghostty"),
        ("ALACRITTY_SOCKET", "alacritty"),
        ("ALACRITTY_LOG", "alacritty"),
        ("WT_SESSION", "Windows Terminal"),
        ("KONSOLE_VERSION", "konsole"),
    ];
    for (key, name) in hints {
        if env::var_os(key).is_some_and(|v| !v.is_empty()) {
            return name.to_string();
        }
    }

    let skip = ["sudo", "su", "doas", "env", "time", "nice", "nohup", "login", "sshd", "systemd", "init"];
    for comm in ancestor_comms() {
        if let Some(alias) = terminal_alias(&comm) {
            return alias.to_string();
        }
        let lower = comm.trim_start_matches('-').to_ascii_lowercase();
        if is_shell_name(&lower) || skip.contains(&lower.as_str()) {
            continue;
        }
        if lower == "tmux" || lower == "screen" {
            continue;
        }
        return comm.trim_start_matches('-').to_string();
    }

    if let Ok(term) = env::var("TERM") {
        let term = term.trim();
        if !term.is_empty() && !term.eq_ignore_ascii_case("dumb") && !term.eq_ignore_ascii_case("unknown") {
            return term.to_string();
        }
    }
    "unknown".to_string()
}

fn wm_suffix(wayland: bool, x11: bool) -> &'static str {
    if wayland {
        " (Wayland)"
    } else if x11 {
        " (X11)"
    } else {
        ""
    }
}

pub fn detect_wm() -> Option<String> {
    let wayland = env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
        || env::var("XDG_SESSION_TYPE").is_ok_and(|v| v.eq_ignore_ascii_case("wayland"));
    let x11 = !wayland
        && (env::var_os("DISPLAY").is_some_and(|v| !v.is_empty())
            || env::var("XDG_SESSION_TYPE").is_ok_and(|v| v.eq_ignore_ascii_case("x11")));
    let suffix = wm_suffix(wayland, x11);

    let env_wms = [
        ("HYPRLAND_INSTANCE_SIGNATURE", "Hyprland"),
        ("SWAYSOCK", "Sway"),
        ("MANGO_INSTANCE_SIGNATURE", "mango"),
        ("NIRI_SOCKET", "niri"),
        ("RIVER_SOCKET", "river"),
        ("WAYFIRE_SOCKET", "wayfire"),
        ("I3SOCK", "i3"),
        ("KDE_FULL_SESSION", "KDE Plasma"),
    ];
    for (key, name) in env_wms {
        if env::var_os(key).is_some_and(|v| !v.is_empty()) {
            return Some(format!("{name}{suffix}"));
        }
    }

    for key in ["XDG_CURRENT_DESKTOP", "XDG_SESSION_DESKTOP", "DESKTOP_SESSION"] {
        if let Ok(value) = env::var(key) {
            let first = value.split(':').next().unwrap_or("").trim();
            if !first.is_empty()
                && !first.eq_ignore_ascii_case("tty")
                && !first.eq_ignore_ascii_case("unknown")
            {
                return Some(format!("{first}{suffix}"));
            }
        }
    }

    let known = [
        "mango", "sway", "hyprland", "niri", "river", "wayfire", "labwc", "kwin_wayland",
        "gnome-shell", "mutter", "weston", "xorg", "i3", "bspwm", "awesome", "dwm", "qtile",
        "openbox", "xfwm4", "marco", "cinnamon", "plasmashell",
    ];
    for comm in ancestor_comms() {
        let lower = comm.to_ascii_lowercase();
        if known.contains(&lower.as_str()) {
            let name = match lower.as_str() {
                "kwin_wayland" => "KWin".to_string(),
                "gnome-shell" | "mutter" => "GNOME Shell".to_string(),
                "xorg" => "Xorg".to_string(),
                _ => comm,
            };
            return Some(format!("{name}{suffix}"));
        }
    }
    None
}

pub fn detect_de() -> Option<String> {
    for key in ["XDG_CURRENT_DESKTOP", "XDG_SESSION_DESKTOP"] {
        if let Ok(value) = env::var(key) {
            for token in value.split(':') {
                let upper = token.trim().to_ascii_uppercase();
                let name = match upper.as_str() {
                    "GNOME" => "GNOME",
                    "KDE" | "PLASMA" | "KDE PLASMA" => "KDE Plasma",
                    "XFCE" | "XFCEDESKTOP" => "Xfce",
                    "CINNAMON" | "X-CINNAMON" => "Cinnamon",
                    "MATE" => "MATE",
                    "LXQT" => "LXQt",
                    "BUDGIE" | "BUDGIE:GNOME" => "Budgie",
                    "PANTHEON" => "Pantheon",
                    "DEEPIN" | "DDE" => "Deepin",
                    "UKUI" => "UKUI",
                    "COSMIC" => "COSMIC",
                    "LXDE" => "LXDE",
                    _ => continue,
                };
                return Some(name.to_string());
            }
        }
    }
    None
}

pub fn format_uptime(secs: u64) -> String {
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3_600;
    let mins = (secs % 3_600) / 60;
    let rem_secs = secs % 60;

    let mut parts: Vec<String> = Vec::new();
    if days > 0 {
        parts.push(format!("{days} {}", if days == 1 { "day" } else { "days" }));
        if hours > 0 {
            parts.push(format!("{hours} {}", if hours == 1 { "hour" } else { "hours" }));
        }
        if mins > 0 {
            parts.push(format!("{mins} {}", if mins == 1 { "min" } else { "mins" }));
        }
    } else if hours > 0 {
        parts.push(format!("{hours} {}", if hours == 1 { "hour" } else { "hours" }));
        if mins > 0 {
            parts.push(format!("{mins} {}", if mins == 1 { "min" } else { "mins" }));
        }
    } else if mins > 0 {
        parts.push(format!("{mins} {}", if mins == 1 { "min" } else { "mins" }));
    } else {
        parts.push(format!("{rem_secs} {}", if rem_secs == 1 { "sec" } else { "secs" }));
    }
    parts.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uptime_matches_fastfetch_style() {
        assert_eq!(format_uptime(57686), "16 hours, 1 min");
        assert_eq!(format_uptime(57600 + 660), "16 hours, 11 mins");
        assert_eq!(format_uptime(90061), "1 day, 1 hour, 1 min");
        assert_eq!(format_uptime(42), "42 secs");
        assert_eq!(format_uptime(1), "1 sec");
    }

    #[test]
    fn os_release_unquotes_values() {
        assert_eq!(unquote("\"Arch Linux\""), "Arch Linux");
        assert_eq!(unquote("'arch'"), "arch");
        assert_eq!(unquote("rolling"), "rolling");
    }
}
