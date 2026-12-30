use std::path::Path;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Pacman,
    Xbps,
}

fn has_bin(name: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(name).is_file()))
        .unwrap_or(false)
}

fn detect() -> Backend {
    let os_void = std::fs::read_to_string("/etc/os-release")
        .map(|raw| {
            raw.lines().any(|line| {
                let line = line.trim();
                line == "ID=void" || line == r#"ID="void""#
            })
        })
        .unwrap_or(false);
    if os_void || (has_bin("xbps-install") && !Path::new("/usr/bin/pacman").exists()) {
        Backend::Xbps
    } else {
        Backend::Pacman
    }
}

pub fn backend() -> Backend {
    static BACKEND: OnceLock<Backend> = OnceLock::new();
    *BACKEND.get_or_init(detect)
}

pub fn is_void() -> bool {
    backend() == Backend::Xbps
}
