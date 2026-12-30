use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use unicode_width::UnicodeWidthStr;

use crate::config::{config_dir, expand_tilde, home_dir};
use crate::logos::{auto_logo_for_distro, find_builtin};

const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const DEFAULT_IMAGE_ROWS: usize = 16;
// Rasio tinggi:lebar sel terminal (sekitar 2:1) buat ngitung ukuran gambar.
const CELL_ASPECT: f64 = 2.0;
const MAX_IMAGE_SIDE: u32 = 8192;
const MAX_IMAGE_PIXELS: u64 = 16 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct ImageLogo {
    pub path: PathBuf,
    pub px_width: u32,
    pub px_height: u32,
    pub cols: usize,
    pub rows: usize,
}

#[derive(Debug, Clone)]
pub struct Logo {
    pub lines: Vec<String>,
    pub width: usize,
    pub color: String,
    pub image: Option<ImageLogo>,
}

#[derive(Debug, Clone)]
pub struct CustomLogoFile {
    pub name: String,
    pub path: PathBuf,
    pub is_image: bool,
}

pub fn logo_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![
        config_dir().join("logos"),
        home_dir().join(".local/share/ryufetch/logos"),
        PathBuf::from("/usr/local/share/ryufetch/logos"),
        PathBuf::from("/usr/share/ryufetch/logos"),
    ];
    dirs.dedup();
    dirs
}

pub fn list_custom_logos() -> Vec<CustomLogoFile> {
    let mut found: Vec<CustomLogoFile> = Vec::new();
    for dir in logo_dirs() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(name) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if name.is_empty() || found.iter().any(|l| l.name.eq_ignore_ascii_case(name)) {
                continue;
            }
            let is_image = parse_png_size(&path).is_ok();
            if !is_image
                && fs::read_to_string(&path)
                    .ok()
                    .and_then(|t| parse_logo_text(&t))
                    .is_none()
            {
                continue;
            }
            found.push(CustomLogoFile {
                name: name.to_string(),
                path,
                is_image,
            });
        }
    }
    found.sort_by_key(|a| a.name.to_ascii_lowercase());
    found
}

fn find_custom_logo(name: &str) -> Option<PathBuf> {
    let needle = name.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return None;
    }
    for dir in logo_dirs() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        let mut best: Option<PathBuf> = None;
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let full = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if (stem == needle || full == needle)
                && best.as_ref().is_none_or(|current| path < *current)
            {
                best = Some(path);
            }
        }
        if best.is_some() {
            return best;
        }
    }
    None
}

pub fn custom_logo_lines(path: &Path) -> Option<Vec<String>> {
    let text = fs::read_to_string(path).ok()?;
    parse_logo_text(&text)
}

pub fn is_png_logo(path: &Path) -> bool {
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut head = [0u8; 8];
    file.read_exact(&mut head).is_ok() && &head == PNG_SIGNATURE
}

pub fn parse_png_size(path: &Path) -> Result<(u32, u32), String> {
    let mut file = fs::File::open(path)
        .map_err(|e| format!("gagal buka logo PNG {}: {e}", path.display()))?;
    let mut head = [0u8; 24];
    file.read_exact(&mut head)
        .map_err(|e| format!("gagal baca header PNG {}: {e}", path.display()))?;
    if &head[..8] != PNG_SIGNATURE {
        return Err(format!("bukan file PNG: {}", path.display()));
    }
    if &head[12..16] != b"IHDR" {
        return Err(format!("header PNG tidak valid: {}", path.display()));
    }
    let width = u32::from_be_bytes([head[16], head[17], head[18], head[19]]);
    let height = u32::from_be_bytes([head[20], head[21], head[22], head[23]]);
    if width == 0
        || height == 0
        || width > MAX_IMAGE_SIDE
        || height > MAX_IMAGE_SIDE
        || (width as u64) * (height as u64) > MAX_IMAGE_PIXELS
    {
        return Err(format!("ukuran PNG di luar batas: {}x{}", width, height));
    }
    Ok((width, height))
}

fn compute_image_cells(
    px_width: u32,
    px_height: u32,
    width: Option<usize>,
    height: Option<usize>,
) -> (usize, usize) {
    let aspect = px_width.max(1) as f64 / px_height.max(1) as f64;
    let (cols, rows) = match (width, height) {
        (Some(w), Some(h)) => (w, h),
        (Some(w), None) => {
            let rows = (w as f64 / (aspect * CELL_ASPECT)).round() as usize;
            (w, rows.max(1))
        }
        (None, Some(h)) => {
            let cols = (h as f64 * aspect * CELL_ASPECT).round() as usize;
            (cols.max(1), h)
        }
        (None, None) => {
            let cols = (DEFAULT_IMAGE_ROWS as f64 * aspect * CELL_ASPECT).round() as usize;
            (cols.max(1), DEFAULT_IMAGE_ROWS)
        }
    };
    (cols.clamp(1, 200), rows.clamp(1, 100))
}

impl Logo {
    fn new(lines: Vec<String>, color: String) -> Self {
        let width = lines
            .iter()
            .map(|l| UnicodeWidthStr::width(l.as_str()))
            .max()
            .unwrap_or(0);
        Self {
            lines,
            width,
            color,
            image: None,
        }
    }

    fn image(image: ImageLogo, color: String) -> Self {
        Self {
            width: image.cols,
            lines: Vec::new(),
            color,
            image: Some(image),
        }
    }
}

fn small_variant(name: &str) -> &'static str {
    for candidate in [
        format!("{name}_small"),
        format!("{}_small", name.replace(' ', "-")),
    ] {
        if let Some(found) = find_builtin(&candidate) {
            return found.name;
        }
    }
    find_builtin("Linux_small").map_or("Tux", |logo| logo.name)
}

pub fn resolve_logo(
    source: &str,
    os_id: &str,
    os_id_like: &str,
    color_override: Option<&str>,
    width: Option<usize>,
    height: Option<usize>,
) -> Result<Option<Logo>, String> {
    let source = source.trim();
    let source = if source.is_empty() { "auto" } else { source };

    if source.eq_ignore_ascii_case("none") {
        return Ok(None);
    }

    if source.eq_ignore_ascii_case("small")
        || source.eq_ignore_ascii_case("auto_small")
        || source.eq_ignore_ascii_case("auto-small")
    {
        let base = auto_logo_for_distro(os_id, os_id_like);
        let name = small_variant(base);
        if let Some(path) = find_custom_logo(name) {
            return file_logo(&path, color_override, width, height).map(Some);
        }
        return builtin(name, color_override).map(Some);
    }

    if source.eq_ignore_ascii_case("auto") {
        let custom = config_dir().join("logo.txt");
        if let Ok(text) = fs::read_to_string(&custom) {
            if let Some(lines) = parse_logo_text(&text) {
                let color = color_override
                    .filter(|c| !c.trim().is_empty())
                    .unwrap_or("cyan")
                    .to_string();
                return Ok(Some(Logo::new(lines, color)));
            }
        }
        let name = auto_logo_for_distro(os_id, os_id_like);
        if let Some(path) = find_custom_logo(name) {
            return file_logo(&path, color_override, width, height).map(Some);
        }
        return builtin(name, color_override).map(Some);
    }

    let path = expand_tilde(source);
    if path.is_file() {
        return file_logo(&path, color_override, width, height).map(Some);
    }
    if let Some(path) = find_custom_logo(source) {
        return file_logo(&path, color_override, width, height).map(Some);
    }
    if let Ok(logo) = builtin(source, color_override) {
        return Ok(Some(logo));
    }

    Err(format!(
        "logo tidak dikenal atau file tidak ditemukan: {source} (lihat `ryufetch --list-logos`)"
    ))
}

fn builtin(name: &str, color_override: Option<&str>) -> Result<Logo, String> {
    let found = find_builtin(name).ok_or_else(|| format!("logo bawaan tidak ditemukan: {name}"))?;
    let lines = found.lines.lines().map(str::to_string).collect::<Vec<_>>();
    let color = color_override
        .filter(|c| !c.trim().is_empty())
        .unwrap_or(found.color)
        .to_string();
    Ok(Logo::new(lines, color))
}

fn file_logo(
    path: &Path,
    color_override: Option<&str>,
    width: Option<usize>,
    height: Option<usize>,
) -> Result<Logo, String> {
    let color = color_override
        .filter(|c| !c.trim().is_empty())
        .unwrap_or("cyan")
        .to_string();
    if is_png_logo(path) {
        let (px_width, px_height) = parse_png_size(path)?;
        let (cols, rows) = compute_image_cells(px_width, px_height, width, height);
        return Ok(Logo::image(
            ImageLogo {
                path: path.to_path_buf(),
                px_width,
                px_height,
                cols,
                rows,
            },
            color,
        ));
    }
    let text = fs::read_to_string(path)
        .map_err(|e| format!("gagal baca logo {}: {e}", path.display()))?;
    let lines = parse_logo_text(&text)
        .ok_or_else(|| format!("file logo kosong: {}", path.display()))?;
    Ok(Logo::new(lines, color))
}

fn parse_logo_text(text: &str) -> Option<Vec<String>> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<String> = normalized
        .lines()
        .map(|line| line.trim_end().to_string())
        .collect();
    while lines.first().is_some_and(|l| l.is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    if lines.is_empty() {
        None
    } else {
        Some(lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_text_trims_edges_and_trailing_space() {
        let lines = parse_logo_text("\r\n  /\\  \r\n /  \\ \r\n\r\n").expect("logo");
        assert_eq!(lines, vec!["  /\\", " /  \\"]);
        assert!(parse_logo_text(" \n \n").is_none());
    }

    #[test]
    fn logo_width_uses_display_columns_for_wide_chars() {
        let logo = Logo::new(vec!["界".to_string(), "ab".to_string()], "cyan".to_string());
        assert_eq!(logo.width, 2);
    }

    #[test]
    fn small_variant_picks_small_builtin_or_generic_fallback() {
        assert_eq!(small_variant("Arch"), "Arch_small");
        assert_eq!(small_variant("Debian"), "Debian_small");
        assert_eq!(small_variant("Tux"), "Linux_small");
    }

    #[test]
    fn image_cells_respect_aspect_and_explicit_size() {
        assert_eq!(compute_image_cells(512, 512, Some(20), Some(12)), (20, 12));
        assert_eq!(compute_image_cells(512, 512, Some(20), None), (20, 10));
        assert_eq!(compute_image_cells(512, 512, None, Some(10)), (20, 10));
        assert_eq!(compute_image_cells(1024, 512, None, Some(10)), (40, 10));
        assert_eq!(compute_image_cells(512, 512, None, None), (32, 16));
    }

    #[test]
    fn parses_png_header_and_rejects_non_png() {
        let path = std::env::temp_dir().join(format!("ryufetch-test-{}.png", std::process::id()));
        let mut bytes = Vec::new();
        bytes.extend_from_slice(PNG_SIGNATURE);
        bytes.extend_from_slice(&[0, 0, 0, 13]);
        bytes.extend_from_slice(b"IHDR");
        bytes.extend_from_slice(&300u32.to_be_bytes());
        bytes.extend_from_slice(&150u32.to_be_bytes());
        fs::write(&path, &bytes).expect("write temp png");
        assert!(is_png_logo(&path));
        assert_eq!(parse_png_size(&path).expect("size"), (300, 150));
        fs::write(&path, b"not a png").expect("write temp");
        assert!(!is_png_logo(&path));
        let _ = fs::remove_file(&path);
    }
}
