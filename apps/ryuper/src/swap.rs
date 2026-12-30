use crate::buffer::Buffer;
use std::ffi::CStr;
use std::io::Write;
use std::os::fd::FromRawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};

const SWAP_MAGIC: &str = "RYUPER_SWAP_1";
const SWAP_MAX: usize = 268_435_456;

fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::RootDir => out.push("/"),
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("/");
                }
            }
            Component::Normal(part) => out.push(part),
            Component::Prefix(p) => out.push(p.as_os_str()),
        }
    }
    if out.as_os_str().is_empty() {
        out.push(".");
    }
    out
}

pub fn path_identity(path: &str) -> String {
    if let Ok(cp) = std::fs::canonicalize(path) {
        return cp.to_string_lossy().into_owned();
    }
    let p = Path::new(path);
    let abs = if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(p)
    };
    normalize_path(&abs).to_string_lossy().into_owned()
}

fn swap_dir() -> PathBuf {
    if let Ok(env) = std::env::var("RYUPER_SWAP_DIR") {
        if !env.is_empty() {
            return PathBuf::from(env);
        }
    }
    if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
        if !xdg.is_empty() {
            return Path::new(&xdg).join("ryuper").join("swap");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            return Path::new(&home).join(".cache").join("ryuper").join("swap");
        }
    }
    PathBuf::from(format!("/tmp/ryuper-swap-{}", unsafe { libc::getuid() }))
}

fn swap_path_for(canon: &str) -> PathBuf {
    let mut h: u64 = 1469598103934665603;
    for &b in canon.as_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(1099511628211);
    }
    swap_dir().join(format!("{:016x}.swp", h))
}

pub fn swap_exists_for(path: &str) -> bool {
    if path.is_empty() {
        return false;
    }
    let canon = path_identity(path);
    let sp = swap_path_for(&canon);
    let Ok(data) = std::fs::read(&sp) else {
        return false;
    };
    let mut parts = data.split(|&b| b == b'\n');
    let magic = parts.next().unwrap_or(&[]);
    let stored = parts.next().unwrap_or(&[]);
    let trim = |s: &[u8]| -> Vec<u8> {
        let mut v = s.to_vec();
        while v.last() == Some(&b'\r') {
            v.pop();
        }
        v
    };
    trim(magic) == SWAP_MAGIC.as_bytes() && trim(stored) == canon.as_bytes()
}

pub fn swap_write_buffer(b: &Buffer, path: &str) -> Result<(), String> {
    if path.is_empty() {
        return Err("path kosong".to_string());
    }
    let canon = path_identity(path);
    let dir = swap_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("gagal membuat swap dir: {}", e))?;
    let sp = swap_path_for(&canon);
    let nl: &[u8] = if b.crlf { b"\r\n" } else { b"\n" };
    let mut total = 0usize;
    for (i, line) in b.lines.iter().enumerate() {
        total = total
            .checked_add(line.len())
            .ok_or_else(|| "buffer terlalu besar".to_string())?;
        if i + 1 < b.lines.len() || b.trailing_newline {
            total = total
                .checked_add(nl.len())
                .ok_or_else(|| "buffer terlalu besar".to_string())?;
        }
    }

    let mut tmpl = dir.as_os_str().as_bytes().to_vec();
    if !tmpl.ends_with(b"/") {
        tmpl.push(b'/');
    }
    tmpl.extend_from_slice(b".swap.tmp.XXXXXX\0");
    let fd = unsafe { libc::mkstemp(tmpl.as_mut_ptr() as *mut libc::c_char) };
    if fd < 0 {
        return Err(format!(
            "gagal membuat file swap sementara: {}",
            std::io::Error::last_os_error()
        ));
    }
    let tmp_bytes = unsafe { CStr::from_ptr(tmpl.as_ptr() as *const libc::c_char) }.to_bytes();
    let tmp_path = PathBuf::from(std::ffi::OsStr::from_bytes(tmp_bytes));
    let mut file = unsafe { std::fs::File::from_raw_fd(fd) };
    let result = (|| -> std::io::Result<()> {
        writeln!(file, "{}", SWAP_MAGIC)?;
        writeln!(file, "{}", canon)?;
        writeln!(file, "{}", total)?;
        for (i, line) in b.lines.iter().enumerate() {
            file.write_all(line)?;
            if i + 1 < b.lines.len() || b.trailing_newline {
                file.write_all(nl)?;
            }
        }
        file.flush()?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp_path, &sp)?;
        if let Ok(dirf) = std::fs::File::open(&dir) {
            let _ = dirf.sync_all();
        }
        Ok(())
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!("gagal menulis swap: {}", e));
    }
    Ok(())
}

pub fn swap_remove_for(path: &str) -> Result<(), String> {
    if path.is_empty() {
        return Ok(());
    }
    let canon = path_identity(path);
    let sp = swap_path_for(&canon);
    match std::fs::remove_file(&sp) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("gagal menghapus swap: {}", e)),
    }
}

pub fn swap_load_into(b: &mut Buffer, path: &str) -> Result<bool, String> {
    if path.is_empty() {
        return Ok(false);
    }
    let canon = path_identity(path);
    let sp = swap_path_for(&canon);
    let data = match std::fs::read(&sp) {
        Ok(d) => d,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(format!("gagal membaca swap: {}", e)),
    };
    let Some(nl1) = data.iter().position(|&c| c == b'\n') else {
        return Err("swap rusak".to_string());
    };
    let magic = trim_cr(&data[..nl1]);
    if magic != SWAP_MAGIC.as_bytes() {
        return Err("swap rusak".to_string());
    }
    let rest = &data[nl1 + 1..];
    let Some(nl2) = rest.iter().position(|&c| c == b'\n') else {
        return Err("swap rusak".to_string());
    };
    let stored = trim_cr(&rest[..nl2]);
    if stored != canon.as_bytes() {
        return Err("swap milik file lain".to_string());
    }
    let rest = &rest[nl2 + 1..];
    let Some(nl3) = rest.iter().position(|&c| c == b'\n') else {
        return Err("swap rusak".to_string());
    };
    let len_line = trim_cr(&rest[..nl3]);
    let len_str = std::str::from_utf8(len_line).map_err(|_| "swap rusak".to_string())?;
    let len: usize = len_str.parse().map_err(|_| "swap rusak".to_string())?;
    let payload = &rest[nl3 + 1..];
    if len > SWAP_MAX || payload.len() < len {
        return Err("swap rusak".to_string());
    }
    b.load_memory(&payload[..len]);
    b.dirty = true;
    b.last_swap_ms = 0;
    b.last_swap_version = 0;
    Ok(true)
}

fn trim_cr(mut s: &[u8]) -> &[u8] {
    while s.last() == Some(&b'\r') {
        s = &s[..s.len() - 1];
    }
    s
}
