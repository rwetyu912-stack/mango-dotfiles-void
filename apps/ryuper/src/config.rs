use serde::{Deserialize, Serialize};
use std::ffi::CStr;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::syntax::syntax_find;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub linenos: bool,
    pub relativenumber: bool,
    pub cursorline: bool,
    pub autoindent: bool,
    pub autoclose: bool,
    pub tabwidth: usize,
    pub syntax: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            linenos: false,
            relativenumber: false,
            cursorline: false,
            autoindent: true,
            autoclose: true,
            tabwidth: 4,
            syntax: "auto".to_string(),
        }
    }
}

impl Config {
    pub fn sanitize(mut self) -> Self {
        if self.tabwidth < 1 || self.tabwidth > 16 {
            self.tabwidth = 4;
        }
        self.syntax = canonical_syntax(&self.syntax).unwrap_or_else(|| "auto".to_string());
        self
    }
}

pub fn canonical_syntax(value: &str) -> Option<String> {
    let key = value.trim().to_ascii_lowercase();
    if key.is_empty() {
        return None;
    }
    match key.as_str() {
        "auto" => return Some("auto".to_string()),
        "off" | "none" | "plain" | "text" => return Some("off".to_string()),
        _ => {}
    }
    syntax_find(&key).map(|s| s.name.to_string())
}

pub fn config_path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("RYUPER_CONFIG") {
        if !p.is_empty() {
            return Some(PathBuf::from(p));
        }
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return Some(Path::new(&xdg).join("ryuper").join("config.toml"));
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            return Some(
                Path::new(&home)
                    .join(".config")
                    .join("ryuper")
                    .join("config.toml"),
            );
        }
    }
    None
}

pub fn load() -> Config {
    let Some(path) = config_path() else {
        return Config::default();
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Config::default();
    };
    toml::from_str::<Config>(&text)
        .map(|c| c.sanitize())
        .unwrap_or_default()
}

pub fn save(cfg: &Config) -> Result<(), String> {
    let Some(path) = config_path() else {
        return Err("lokasi config tidak diketahui".to_string());
    };
    let dir = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    std::fs::create_dir_all(&dir).map_err(|e| format!("gagal membuat folder config: {}", e))?;

    let mut body = String::from("# Konfigurasi ryuper\n");
    body.push_str(
        &toml::to_string_pretty(cfg).map_err(|e| format!("gagal serialisasi config: {}", e))?,
    );

    let mut tmpl = dir.as_os_str().as_bytes().to_vec();
    if !tmpl.ends_with(b"/") {
        tmpl.push(b'/');
    }
    tmpl.extend_from_slice(b".config.toml.tmp.XXXXXX\0");
    let fd = unsafe { libc::mkstemp(tmpl.as_mut_ptr() as *mut libc::c_char) };
    if fd < 0 {
        return Err(format!(
            "gagal membuat file sementara config: {}",
            std::io::Error::last_os_error()
        ));
    }
    let tmp_bytes = unsafe { CStr::from_ptr(tmpl.as_ptr() as *const libc::c_char) }.to_bytes();
    let tmp_path = PathBuf::from(std::ffi::OsStr::from_bytes(tmp_bytes));
    use std::os::fd::FromRawFd;
    let mut file = unsafe { std::fs::File::from_raw_fd(fd) };
    let result = (|| -> std::io::Result<()> {
        file.write_all(body.as_bytes())?;
        file.flush()?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp_path, &path)?;
        if let Ok(dirf) = std::fs::File::open(&dir) {
            let _ = dirf.sync_all();
        }
        Ok(())
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!("gagal menulis config: {}", e));
    }
    Ok(())
}
