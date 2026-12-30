use std::ffi::CString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Debug, Default)]
pub struct StaticInfo {
    pub hostname: String,
    pub gpu: String,
    pub os: String,
    pub kernel: String,
    pub cpu_model: String,
    pub cores: usize,
    pub ram_total: u64,
    pub swap_total: u64,
    pub packages: usize,
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if value >= 100.0 {
        format!("{value:.0} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

pub fn walk_size(path: &Path) -> (u64, u64) {
    fn walk(dir: &Path, bytes: &mut u64, files: &mut u64) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_dir() {
                walk(&entry.path(), bytes, files);
            } else if file_type.is_file() {
                if let Ok(meta) = entry.metadata() {
                    *bytes = bytes.saturating_add(meta.len());
                }
                *files = files.saturating_add(1);
            }
        }
    }

    let mut bytes = 0;
    let mut files = 0;
    walk(path, &mut bytes, &mut files);
    (bytes, files)
}

pub fn is_void() -> bool {
    let os_void = fs::read_to_string("/etc/os-release")
        .map(|raw| {
            raw.lines().any(|line| {
                let line = line.trim();
                line == "ID=void" || line == r#"ID="void""#
            })
        })
        .unwrap_or(false);
    os_void || (has_bin("xbps-query") && !has_bin("pacman"))
}

pub fn package_manager_label() -> &'static str {
    if is_void() { "xbps" } else { "pacman" }
}

pub fn has_bin(bin: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(bin).is_file()))
        .unwrap_or(false)
}

fn parse_kib(raw: &str) -> u64 {
    raw.split_whitespace()
        .next()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0)
        .saturating_mul(1024)
}

pub fn disk_usage(path: &str) -> Option<(u64, u64)> {
    let c_path = CString::new(path).ok()?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) };
    if rc != 0 {
        return None;
    }
    let frsize = stat.f_frsize as u64;
    let total = (stat.f_blocks as u64).saturating_mul(frsize);
    let free = (stat.f_bfree as u64).saturating_mul(frsize);
    Some((total.saturating_sub(free), total))
}

pub fn static_info() -> StaticInfo {
    let hostname = fs::read_to_string("/etc/hostname")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "linux".to_string());

    let gpu = detect_gpu();

    let os = fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|raw| {
            raw.lines().find_map(|line| {
                line.strip_prefix("PRETTY_NAME=")
                    .map(|v| v.trim().trim_matches('"').to_string())
            })
        })
        .unwrap_or_else(|| "Linux".to_string());

    let kernel = fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| s.trim().to_string())
        .unwrap_or_default();

    let cpu_model = fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|raw| {
            raw.lines()
                .find(|line| line.starts_with("model name"))
                .and_then(|line| line.split_once(':'))
                .map(|(_, value)| value.trim().to_string())
        })
        .unwrap_or_else(|| "CPU".to_string());

    let (ram_total, swap_total) = fs::read_to_string("/proc/meminfo")
        .map(|raw| {
            let mut ram = 0u64;
            let mut swap = 0u64;
            for line in raw.lines() {
                if let Some(rest) = line.strip_prefix("MemTotal:") {
                    ram = parse_kib(rest);
                } else if let Some(rest) = line.strip_prefix("SwapTotal:") {
                    swap = parse_kib(rest);
                }
            }
            (ram, swap)
        })
        .unwrap_or((0, 0));
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(0);

    let packages = if is_void() {
        Command::new("xbps-query")
            .arg("-l")
            .env("LC_ALL", "C")
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| {
                String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .filter(|line| line.starts_with("ii "))
                    .count()
            })
            .unwrap_or(0)
    } else {
        Command::new("pacman")
            .arg("-Qq")
            .env("LC_ALL", "C")
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).lines().count())
            .unwrap_or(0)
    };

    StaticInfo {
        hostname,
        gpu,
        os,
        kernel,
        cpu_model,
        cores,
        ram_total,
        swap_total,
        packages,
    }
}

fn parse_mm_fields(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut in_quote = false;
    for ch in line.chars() {
        match ch {
            '"' => {
                if in_quote {
                    fields.push(std::mem::take(&mut cur));
                    in_quote = false;
                } else {
                    cur.clear();
                    in_quote = true;
                }
            }
            c if c.is_whitespace() && !in_quote => {
                if !cur.is_empty() {
                    fields.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        fields.push(cur);
    }
    fields
}

fn short_vendor(vendor: &str) -> String {
    let vendor = vendor.trim();
    if vendor.contains("Advanced Micro Devices") || vendor.contains("ATI") {
        "AMD".to_string()
    } else if vendor.contains("NVIDIA") {
        "NVIDIA".to_string()
    } else if vendor.contains("Intel") {
        "Intel".to_string()
    } else {
        vendor
            .split(" [")
            .next()
            .unwrap_or(vendor)
            .trim_end_matches(", Inc.")
            .trim_end_matches(" Corporation")
            .to_string()
    }
}

fn clean_device_name(device: &str) -> String {
    let device = device.trim();
    if let Some((base, rest)) = device.split_once('[') {
        let aliases = rest.trim_end_matches(']');
        let alias = aliases.split('/').map(str::trim).find(|part| {
            let lower = part.to_ascii_lowercase();
            lower.contains("radeon")
                || lower.contains("geforce")
                || lower.contains("rtx")
                || lower.contains("gtx")
                || lower.contains("arc")
                || lower.contains("iris")
                || lower.contains("uhd")
                || lower.contains("graphics")
        });
        if let Some(alias) = alias {
            return alias.trim_end_matches(" OEM").trim().to_string();
        }
        let base = base.trim();
        if !base.is_empty() {
            return base.to_string();
        }
    }
    device.to_string()
}

fn gpu_from_mm_line(line: &str) -> Option<String> {
    let fields = parse_mm_fields(line);
    if fields.len() < 4 {
        return None;
    }
    let class = fields[1].to_ascii_lowercase();
    if !(class.contains("vga")
        || class.contains("3d controller")
        || class.contains("display controller"))
    {
        return None;
    }
    let vendor = short_vendor(&fields[2]);
    let subsystem = fields
        .last()
        .map(|s| s.trim())
        .filter(|s| fields.len() > 4 && !s.starts_with('-'))
        .unwrap_or("");
    let model = if !subsystem.is_empty()
        && !subsystem.to_ascii_lowercase().starts_with("device ")
    {
        subsystem.trim_end_matches(" OEM").trim().to_string()
    } else {
        clean_device_name(&fields[3])
    };
    if model.is_empty() {
        return None;
    }
    if model.to_ascii_lowercase().starts_with(&vendor.to_ascii_lowercase()) {
        Some(model)
    } else {
        Some(format!("{vendor} {model}"))
    }
}

fn detect_gpu() -> String {
    if let Ok(out) = Command::new("lspci")
        .arg("-mm")
        .env("LC_ALL", "C")
        .stderr(Stdio::null())
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            let mut gpus: Vec<String> = Vec::new();
            for gpu in text.lines().filter_map(gpu_from_mm_line) {
                if !gpus.contains(&gpu) {
                    gpus.push(gpu);
                }
            }
            if !gpus.is_empty() {
                return gpus.join(" + ");
            }
        }
    }
    let mut names = Vec::new();
    if let Ok(entries) = fs::read_dir("/sys/class/drm") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("card") || name.contains('-') {
                continue;
            }
            let uevent =
                fs::read_to_string(entry.path().join("device/uevent")).unwrap_or_default();
            let mut vendor = String::new();
            let mut driver = String::new();
            for line in uevent.lines() {
                if let Some(id) = line.strip_prefix("PCI_ID=") {
                    vendor = match id
                        .split(':')
                        .next()
                        .unwrap_or("")
                        .to_ascii_lowercase()
                        .as_str()
                    {
                        "1002" => "AMD",
                        "10de" => "NVIDIA",
                        "8086" => "Intel",
                        _ => "GPU",
                    }
                    .to_string();
                } else if let Some(v) = line.strip_prefix("DRIVER=") {
                    driver = v.trim().to_string();
                }
            }
            if !vendor.is_empty() {
                names.push(if driver.is_empty() {
                    vendor
                } else {
                    format!("{vendor} ({driver})")
                });
            }
        }
    }
    names.join(" + ")
}

pub fn failed_units() -> Vec<String> {
    let Ok(out) = Command::new("systemctl")
        .args(["--failed", "--no-legend", "--plain"])
        .env("LC_ALL", "C")
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| line.split_whitespace().next().map(|s| s.to_string()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gpu_model_from_lspci() {
        let line = "01:00.0 \"VGA compatible controller\" \"Advanced Micro Devices, Inc. [AMD/ATI]\" \"Oland XT [Radeon HD 8670 / R5 340X OEM / R7 250/350/350X OEM]\" -r83 -p00 \"Dell\" \"Radeon R5 340X OEM\"";
        assert_eq!(gpu_from_mm_line(line).as_deref(), Some("AMD Radeon R5 340X"));
        let nvidia = "02:00.0 \"3D controller\" \"NVIDIA Corporation\" \"GA106 [GeForce RTX 3060 Lite Hash Rate]\" -ra1 \"ASUS\" \"GeForce RTX 3060\"";
        assert_eq!(
            gpu_from_mm_line(nvidia).as_deref(),
            Some("NVIDIA GeForce RTX 3060")
        );
        assert_eq!(gpu_from_mm_line("00:1f.3 \"Audio device\" \"Intel\" \"Sound\""), None);
    }

    #[test]
    fn human_size_formats_units() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(1023), "1023 B");
        assert_eq!(human_size(1024), "1.0 KiB");
        assert_eq!(human_size(1024 * 1024), "1.0 MiB");
        assert_eq!(human_size(150 * 1024 * 1024), "150 MiB");
        assert_eq!(human_size(5 * 1024 * 1024 * 1024), "5.0 GiB");
    }
}
