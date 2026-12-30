use std::env;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use crate::config::LogoProtocol;

pub fn enabled(protocol: LogoProtocol, stdout_is_tty: bool) -> bool {
    match protocol {
        LogoProtocol::Off => false,
        LogoProtocol::Kitty => true,
        LogoProtocol::Auto => stdout_is_tty && detect_kitty(),
    }
}

fn detect_kitty() -> bool {
    if let Some(value) = env::var_os("RYUWAY_GRAPHICS") {
        if value.to_string_lossy().to_ascii_lowercase().contains("kitty") {
            return true;
        }
    }
    for key in ["KITTY_WINDOW_ID", "WEZTERM_EXECUTABLE", "GHOSTTY_RESOURCES_DIR"] {
        if env::var_os(key).is_some() {
            return true;
        }
    }
    if let Some(value) = env::var_os("TERM_PROGRAM") {
        let lower = value.to_string_lossy().to_ascii_lowercase();
        if matches!(lower.as_str(), "ryuway" | "kitty" | "wezterm" | "ghostty") {
            return true;
        }
    }
    if let Some(value) = env::var_os("TERM") {
        let lower = value.to_string_lossy().to_ascii_lowercase();
        if lower.contains("kitty") || lower.contains("wezterm") || lower.contains("ghostty") {
            return true;
        }
    }
    false
}

fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Bikin escape sequence Kitty graphics buat transmit file PNG (`t=f`) sambil
/// langsung place di posisi cursor (`a=T`), diskalakan ke `cols` x `rows` sel.
pub fn kitty_file_sequence(path: &Path, cols: usize, rows: usize, id: u32) -> String {
    let encoded = base64_encode(path.as_os_str().as_bytes());
    let cols = cols.max(1);
    let rows = rows.max(1);
    let chunk_size = 4096usize;
    let mut chunks: Vec<&str> = Vec::new();
    let mut start = 0usize;
    while start < encoded.len() {
        let end = (start + chunk_size).min(encoded.len());
        chunks.push(&encoded[start..end]);
        start = end;
    }
    if chunks.is_empty() {
        chunks.push("");
    }
    let mut out = String::new();
    for (idx, chunk) in chunks.iter().enumerate() {
        let more = idx + 1 < chunks.len();
        if idx == 0 {
            out.push_str(&format!(
                "\x1b_Ga=T,f=100,t=f,q=2,i={id},c={cols},r={rows},C=1,m={};",
                if more { 1 } else { 0 }
            ));
        } else {
            out.push_str(&format!("\x1b_Gm={};", if more { 1 } else { 0 }));
        }
        out.push_str(chunk);
        out.push_str("\x1b\\");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_known_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"logo.png"), "bG9nby5wbmc=");
    }

    #[test]
    fn kitty_sequence_uses_file_medium_and_placement() {
        let seq = kitty_file_sequence(Path::new("/tmp/logo.png"), 20, 12, 42);
        assert!(seq.starts_with("\x1b_Ga=T,f=100,t=f,q=2,i=42,c=20,r=12,C=1,m=0;"));
        assert!(seq.contains("L3RtcC9sb2dvLnBuZw=="));
        assert!(seq.ends_with("\x1b\\"));
    }

    #[test]
    fn kitty_sequence_chunks_long_paths() {
        let long = format!("/tmp/{}.png", "a".repeat(4000));
        let seq = kitty_file_sequence(Path::new(&long), 4, 4, 1);
        assert!(seq.matches("\x1b_G").count() >= 2);
        assert!(seq.contains("m=1;"));
        assert!(seq.ends_with("\x1b\\"));
    }
}
