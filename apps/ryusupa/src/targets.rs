use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::system::{self, has_bin, home};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Trash,
    Thumbnails,
    PacmanCache,
    Journal,
    Orphans,
}

impl Kind {
    pub const ALL: [Kind; 5] = [
        Kind::Trash,
        Kind::Thumbnails,
        Kind::PacmanCache,
        Kind::Journal,
        Kind::Orphans,
    ];

    pub fn meta(self) -> (&'static str, &'static str) {
        match self {
            Kind::Trash => ("Trash", "File yang sudah dibuang ke tempat sampah"),
            Kind::Thumbnails => (
                "Thumbnail cache",
                "Cache preview gambar & video, dibuat ulang otomatis",
            ),
            Kind::PacmanCache => {
                if system::is_void() {
                    (
                        "XBPS package cache",
                        "Paket cache di /var/cache/xbps, dihapus semua (aman diunduh ulang)",
                    )
                } else {
                    (
                        "Pacman package cache",
                        "Paket cache di /var/cache/pacman/pkg, dihapus semua (aman diunduh ulang)",
                    )
                }
            }
            Kind::Journal => (
                "Systemd journal",
                "Log journal dipotong, sisakan 100 MiB terakhir",
            ),
            Kind::Orphans => (
                "Orphan packages",
                "Dependency yang sudah tidak dipakai paket lain",
            ),
        }
    }

    pub fn is_root(self) -> bool {
        matches!(self, Kind::PacmanCache | Kind::Journal | Kind::Orphans)
    }

    pub fn default_selected(self) -> bool {
        !matches!(self, Kind::Orphans)
    }
}

#[derive(Clone, Debug)]
pub struct CleanTarget {
    pub kind: Kind,
    pub name: &'static str,
    pub desc: &'static str,
    pub detail: String,
    pub size: Option<u64>,
    pub selected: bool,
    pub root: bool,
}

#[derive(Clone, Debug)]
pub struct ScanResult {
    pub targets: Vec<CleanTarget>,
    pub orphans: Vec<String>,
}

pub fn scan(prev_selected: &[(Kind, bool)]) -> ScanResult {
    let home_dir = home();
    let mut targets = Vec::with_capacity(Kind::ALL.len());
    let mut orphans = Vec::new();

    for kind in Kind::ALL {
        let (name, desc) = kind.meta();

        let (size, detail) = match kind {
            Kind::Trash => {
                let base = home_dir.join(".local/share/Trash");
                let (bytes_files, count_files) = system::walk_size(&base.join("files"));
                let (bytes_info, count_info) = system::walk_size(&base.join("info"));
                (
                    Some(bytes_files.saturating_add(bytes_info)),
                    format!("{} file", count_files.saturating_add(count_info)),
                )
            }
            Kind::Thumbnails => {
                let (bytes, count) = system::walk_size(&home_dir.join(".cache/thumbnails"));
                (Some(bytes), format!("{count} file"))
            }
            Kind::PacmanCache => {
                let path = if system::is_void() {
                    Path::new("/var/cache/xbps")
                } else {
                    Path::new("/var/cache/pacman/pkg")
                };
                let (bytes, count) = system::walk_size(path);
                (Some(bytes), format!("{count} file"))
            }
            Kind::Journal => match journal_disk_usage() {
                Some(total) => {
                    let keep = 100 * 1024 * 1024;
                    (
                        Some(total.saturating_sub(keep)),
                        format!("total {}", crate::system::human_size(total)),
                    )
                }
                None if system::is_void() => (Some(0), "tidak tersedia di Void".to_string()),
                None => (None, "sisakan 100 MiB".to_string()),
            },
            Kind::Orphans => {
                let (names, bytes) = find_orphans();
                let count = names.len();
                orphans = names;
                (Some(bytes), format!("{count} paket"))
            }
        };

        let selected = prev_selected
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, selected)| *selected)
            .unwrap_or_else(|| kind.default_selected())
            && size != Some(0);

        targets.push(CleanTarget {
            kind,
            name,
            desc,
            detail,
            size,
            selected,
            root: kind.is_root(),
        });
    }

    ScanResult { targets, orphans }
}

fn journal_disk_usage() -> Option<u64> {
    let out = Command::new("journalctl")
        .arg("--disk-usage")
        .env("LC_ALL", "C")
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let idx = text.find("take up ")?;
    let token = text[idx + "take up ".len()..]
        .split_whitespace()
        .next()?
        .trim_end_matches(['.', ',']);
    parse_size_token(token)
}

fn split_pkg_spec(spec: &str) -> String {
    match spec.rsplit_once('-') {
        Some((name, _ver)) if !name.is_empty() => name.to_string(),
        _ => spec.to_string(),
    }
}

fn find_orphans() -> (Vec<String>, u64) {
    let (cmd, args): (&str, &[&str]) = if system::is_void() {
        ("xbps-query", &["-O"])
    } else {
        ("pacman", &["-Qtdq"])
    };
    let Ok(out) = Command::new(cmd)
        .args(args)
        .env("LC_ALL", "C")
        .stderr(Stdio::null())
        .output()
    else {
        return (Vec::new(), 0);
    };
    if !out.status.success() {
        return (Vec::new(), 0);
    }
    let names: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|line| {
            let line = line.trim();
            let line = line.strip_prefix("ii ").unwrap_or(line);
            let token = line.split_whitespace().next().unwrap_or("");
            if system::is_void() {
                split_pkg_spec(token)
            } else {
                token.to_string()
            }
        })
        .filter(|line| !line.is_empty())
        .collect();
    if names.is_empty() {
        return (Vec::new(), 0);
    }
    let bytes = orphan_size(&names).unwrap_or(0);
    (names, bytes)
}

fn orphan_size(names: &[String]) -> Option<u64> {
    if system::is_void() {
        let mut total = 0u64;
        for name in names {
            let out = Command::new("xbps-query")
                .args(["-p", "installed_size", name.as_str()])
                .env("LC_ALL", "C")
                .stderr(Stdio::null())
                .output()
                .ok()?;
            if out.status.success() {
                if let Ok(size) = String::from_utf8_lossy(&out.stdout).trim().parse::<u64>() {
                    total = total.saturating_add(size);
                }
            }
        }
        return Some(total);
    }
    let mut cmd = Command::new("pacman");
    cmd.arg("-Qi").args(names).env("LC_ALL", "C");
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(parse_pacman_qi_size(&String::from_utf8_lossy(&out.stdout)))
}

fn parse_pacman_qi_size(raw: &str) -> u64 {
    let mut total = 0u64;
    for line in raw.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if key.trim() == "Installed Size" {
            let compact: String = value.chars().filter(|c| !c.is_whitespace()).collect();
            total = total.saturating_add(parse_size_token(&compact).unwrap_or(0));
        }
    }
    total
}

fn parse_size_token(token: &str) -> Option<u64> {
    let token = token.trim();
    let split = token
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))
        .unwrap_or(token.len());
    let (number, unit) = token.split_at(split);
    let value: f64 = number.replace(',', ".").parse().ok()?;
    let multiplier = match unit.trim().to_ascii_uppercase().as_str() {
        "" | "B" => 1.0,
        "K" | "KB" | "KIB" => 1024.0,
        "M" | "MB" | "MIB" => 1024.0_f64.powi(2),
        "G" | "GB" | "GIB" => 1024.0_f64.powi(3),
        "T" | "TB" | "TIB" => 1024.0_f64.powi(4),
        _ => return None,
    };
    Some((value * multiplier) as u64)
}

pub fn sudo_cached() -> bool {
    Command::new("sudo")
        .args(["-n", "true"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

pub fn authenticate(password: &str) -> Result<(), String> {
    let mut child = Command::new("sudo")
        .args(["-S", "-p", "", "-v"])
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Gagal menjalankan sudo: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(password.as_bytes());
        let _ = stdin.write_all(b"\n");
        let _ = stdin.flush();
    }

    let out = child
        .wait_with_output()
        .map_err(|e| format!("sudo gagal: {e}"))?;
    if out.status.success() {
        return Ok(());
    }

    let stderr = String::from_utf8_lossy(&out.stderr).to_lowercase();
    if stderr.contains("incorrect password") || stderr.contains("sorry") {
        Err("Password salah".to_string())
    } else {
        Err("Autentikasi sudo gagal".to_string())
    }
}

/// `auth == None` berarti timestamp sudo masih valid; `Some(pw)` pakai `sudo -S`.
pub(crate) fn sudo_output(args: &[&str], auth: Option<&str>) -> Result<String, String> {
    let mut cmd = Command::new("sudo");
    match auth {
        Some(_) => {
            cmd.args(["-S", "-p", ""]);
        }
        None => {
            cmd.arg("-n");
        }
    }
    cmd.args(args).env("LC_ALL", "C");
    if auth.is_some() {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Gagal menjalankan sudo: {e}"))?;

    if let Some(password) = auth {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(password.as_bytes());
            let _ = stdin.write_all(b"\n");
            let _ = stdin.flush();
        }
    }

    let out = child
        .wait_with_output()
        .map_err(|e| format!("Perintah gagal: {e}"))?;
    if out.status.success() {
        let mut combined = String::from_utf8_lossy(&out.stdout).into_owned();
        combined.push_str(&String::from_utf8_lossy(&out.stderr));
        return Ok(combined);
    }

    let stderr = String::from_utf8_lossy(&out.stderr);
    let lower = stderr.to_lowercase();
    if lower.contains("incorrect password") || lower.contains("sorry") {
        return Err("Password salah".to_string());
    }
    let message = stderr
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .map(|line| line.trim().trim_start_matches("error: ").to_string())
        .unwrap_or_else(|| format!("exit {}", out.status));
    Err(message)
}

pub fn clean(kind: Kind, orphans: &[String], auth: Option<&str>) -> Result<u64, String> {
    match kind {
        Kind::Trash => {
            let base = home().join(".local/share/Trash");
            clean_dirs(&[base.join("files"), base.join("info")])
        }
        Kind::Thumbnails => {
            let dir = home().join(".cache/thumbnails");
            clean_dirs(&[dir])
        }
        Kind::PacmanCache => {
            if system::is_void() {
                let dir = Path::new("/var/cache/xbps");
                let before = system::walk_size(dir).0;
                sudo_output(&["xbps-remove", "-Oy"], auth)?;
                let after = system::walk_size(dir).0;
                Ok(before.saturating_sub(after))
            } else {
                let dir = Path::new("/var/cache/pacman/pkg");
                let before = system::walk_size(dir).0;
                if has_bin("paccache") {
                    sudo_output(&["paccache", "-rk0"], auth)?;
                } else {
                    sudo_output(&["pacman", "-Scc", "--noconfirm"], auth)?;
                }
                let after = system::walk_size(dir).0;
                Ok(before.saturating_sub(after))
            }
        }
        Kind::Journal => {
            if !has_bin("journalctl") {
                return Ok(0);
            }
            let out = sudo_output(&["journalctl", "--vacuum-size=100M"], auth)?;
            Ok(parse_vacuum_freed(&out).unwrap_or(0))
        }
        Kind::Orphans => {
            if orphans.is_empty() {
                return Ok(0);
            }
            let bytes = orphan_size(orphans).unwrap_or(0);
            let mut args: Vec<&str> = if system::is_void() {
                vec!["xbps-remove", "-Ry"]
            } else {
                vec!["pacman", "-Rns", "--noconfirm"]
            };
            args.extend(orphans.iter().map(|s| s.as_str()));
            sudo_output(&args, auth)?;
            Ok(bytes)
        }
    }
}

fn parse_vacuum_freed(raw: &str) -> Option<u64> {
    let idx = raw.find("freed ")?;
    let token = raw[idx + "freed ".len()..]
        .split_whitespace()
        .next()?
        .trim_end_matches(['.', ',']);
    parse_size_token(token)
}

fn clean_dirs(dirs: &[std::path::PathBuf]) -> Result<u64, String> {
    let before: u64 = dirs.iter().map(|dir| system::walk_size(dir).0).sum();
    let mut first_error: Option<String> = None;
    for dir in dirs {
        if let Err(err) = clear_dir(dir) {
            if first_error.is_none() {
                first_error = Some(err);
            }
        }
    }
    let after: u64 = dirs.iter().map(|dir| system::walk_size(dir).0).sum();
    match first_error {
        Some(err) => Err(format!("Sebagian gagal dihapus: {err}")),
        None => Ok(before.saturating_sub(after)),
    }
}

fn clear_dir(dir: &Path) -> Result<(), String> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(err.to_string()),
    };
    for entry in entries.flatten() {
        if let Err(err) = force_remove(&entry.path()) {
            return Err(format!("{}: {err}", entry.file_name().to_string_lossy()));
        }
    }
    Ok(())
}

fn force_remove(path: &Path) -> std::io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.is_dir() {
        if let Err(first) = fs::remove_dir_all(path) {
            make_writable(path);
            fs::remove_dir_all(path).map_err(|_| first)
        } else {
            Ok(())
        }
    } else {
        fs::remove_file(path)
    }
}

fn make_writable(path: &Path) {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return;
    };
    if !meta.is_dir() {
        return;
    }
    let mut perms = meta.permissions();
    perms.set_mode(perms.mode() | 0o700);
    let _ = fs::set_permissions(path, perms);
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            make_writable(&entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_size_tokens() {
        assert_eq!(parse_size_token("0B"), Some(0));
        assert_eq!(parse_size_token("512K"), Some(512 * 1024));
        assert_eq!(
            parse_size_token("1.5G"),
            Some((1.5 * 1024.0 * 1024.0 * 1024.0) as u64)
        );
        assert_eq!(
            parse_size_token("12.34MiB"),
            Some((12.34 * 1024.0 * 1024.0) as u64)
        );
        assert_eq!(parse_size_token("nope"), None);
    }

    #[test]
    fn parses_vacuum_output() {
        let line = "Vacuuming done, freed 512.3M of archived journals from /var/log/journal.";
        assert_eq!(
            parse_vacuum_freed(line),
            Some((512.3 * 1024.0 * 1024.0) as u64)
        );
        assert_eq!(
            parse_vacuum_freed("Vacuuming done, freed 0B of archived journals."),
            Some(0)
        );
    }

    #[test]
    fn parses_pacman_installed_size() {
        let raw = "Name            : foo\nInstalled Size  : 10.00 MiB\n\nName            : bar\nInstalled Size  : 512.00 KiB\n";
        assert_eq!(
            parse_pacman_qi_size(raw),
            (10 * 1024 * 1024) + (512 * 1024)
        );
    }
}
