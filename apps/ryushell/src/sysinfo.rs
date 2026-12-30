use std::ffi::CString;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Default)]
pub struct SysInfo {
    pub kernel: String,
    pub userhost: String,
    pub ram_used_gib: f64,
    pub ram_total_gib: f64,
}

impl SysInfo {
    pub fn new() -> Self {
        let mut info = Self {
            kernel: read_trim("/proc/sys/kernel/osrelease").unwrap_or_else(|| "linux".into()),
            userhost: format!(
                "{}@{} ~",
                std::env::var("USER")
                    .ok()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "user".into()),
                read_trim("/proc/sys/kernel/hostname").unwrap_or_else(|| "linux".into()),
            ),
            ..Self::default()
        };
        info.tick();
        info
    }

    pub fn tick(&mut self) {
        if let Ok(text) = fs::read_to_string("/proc/meminfo") {
            if let Some((used, total)) = parse_meminfo(&text) {
                self.ram_used_gib = used;
                self.ram_total_gib = total;
            }
        }
    }

    pub fn ram_text(&self, template: &str) -> String {
        format_ram(template, self.ram_used_gib, self.ram_total_gib)
    }
}

pub fn format_ram(template: &str, used_gib: f64, total_gib: f64) -> String {
    template
        .replace("{used}", &format!("{used_gib:.2}"))
        .replace("{total}", &format!("{total_gib:.2}"))
}

fn read_trim(path: &str) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn parse_meminfo(text: &str) -> Option<(f64, f64)> {
    let mut total_kb = 0u64;
    let mut avail_kb = 0u64;
    let mut free_kb = 0u64;
    let mut buffers_kb = 0u64;
    let mut cached_kb = 0u64;

    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else { continue };
        let Some(value) = parts.next().and_then(|v| v.parse::<u64>().ok()) else {
            continue;
        };
        match key {
            "MemTotal:" => total_kb = value,
            "MemAvailable:" => avail_kb = value,
            "MemFree:" => free_kb = value,
            "Buffers:" => buffers_kb = value,
            "Cached:" => cached_kb = value,
            _ => {}
        }
    }
    if total_kb == 0 {
        return None;
    }
    if avail_kb == 0 {
        avail_kb = free_kb + buffers_kb + cached_kb;
    }
    let used_kb = total_kb.saturating_sub(avail_kb);
    Some((used_kb as f64 / 1_048_576.0, total_kb as f64 / 1_048_576.0))
}

pub fn format_clock(format: &str) -> String {
    let Ok(fmt) = CString::new(format) else {
        return String::new();
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as libc::time_t)
        .unwrap_or(0);
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&now, &mut tm) }.is_null() {
        return String::new();
    }
    let mut buf = [0u8; 256];
    let n = unsafe { libc::strftime(buf.as_mut_ptr().cast(), buf.len(), fmt.as_ptr(), &tm) };
    String::from_utf8_lossy(&buf[..n]).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MEMINFO: &str = "\
MemTotal:        8123456 kB
MemFree:         1234567 kB
MemAvailable:    4567890 kB
Buffers:          123456 kB
Cached:          2345678 kB
";

    #[test]
    fn parses_meminfo_with_available() {
        let (used, total) = parse_meminfo(MEMINFO).unwrap();
        assert!((used - (8123456.0 - 4567890.0) / 1_048_576.0).abs() < 1e-9);
        assert!((total - 8123456.0 / 1_048_576.0).abs() < 1e-9);
    }

    #[test]
    fn meminfo_falls_back_to_free_buffers_cached() {
        let text = "MemTotal: 1000 kB\nMemFree: 100 kB\nBuffers: 50 kB\nCached: 150 kB\n";
        let (used, total) = parse_meminfo(text).unwrap();
        assert!((used - 700.0 / 1_048_576.0).abs() < 1e-12);
        assert!((total - 1000.0 / 1_048_576.0).abs() < 1e-12);
    }

    #[test]
    fn formats_ram_template() {
        assert_eq!(format_ram("{used}/{total}G", 4.214, 7.706), "4.21/7.71G");
        assert_eq!(
            format_ram("{used} / {total} GiB", 1.0, 2.0),
            "1.00 / 2.00 GiB"
        );
        assert_eq!(format_ram("RAM", 1.0, 2.0), "RAM");
    }

    #[test]
    fn clock_format_works() {
        assert_eq!(format_clock("%Y").len(), 4);
        assert!(format_clock("%Y").chars().all(|c| c.is_ascii_digit()));
        assert_eq!(format_clock("bad\0fmt"), "");
    }
}
