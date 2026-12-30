mod app;
mod monitor;
mod system;
mod targets;
mod tuning;
mod ui;

use std::process::ExitCode;
use std::sync::Arc;

use app::Page;
use eframe::egui;

#[derive(Debug, PartialEq, Eq)]
enum Cli {
    Run(Page),
    Help,
    Version,
}

fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Result<Cli, String> {
    let mut page = Page::Overview;
    for arg in args.into_iter().skip(1) {
        match arg.as_str() {
            "--overview" => page = Page::Overview,
            "--cleaner" => page = Page::Cleaner,
            "--tuning" => page = Page::Tuning,
            "--monitor" => page = Page::Monitor,
            "-h" | "--help" => return Ok(Cli::Help),
            "-V" | "--version" => return Ok(Cli::Version),
            other if other.starts_with('-') => {
                return Err(format!("opsi tidak dikenal: {other}"));
            }
            _ => {}
        }
    }
    Ok(Cli::Run(page))
}

fn help_text() -> String {
    format!(
        "ryusupa {} — cleaner, tuning & monitor sistem untuk Linux (Arch/Void)\n\n\
         Pemakaian: ryusupa [opsi]\n\n\
         Opsi:\n  \
         --overview     Buka halaman Overview (default)\n  \
         --cleaner      Langsung ke halaman Cleaner\n  \
         --tuning       Langsung ke halaman Tuning\n  \
         --monitor      Langsung ke halaman Monitor\n  \
         -h, --help     Tampilkan bantuan ini\n  \
         -V, --version  Tampilkan versi\n",
        env!("CARGO_PKG_VERSION")
    )
}

fn configure_vulkan_renderer() {
    if std::env::var_os("WGPU_BACKEND").is_some() {
        return;
    }
    let has_icd = |dir: &std::path::Path| {
        std::fs::read_dir(dir)
            .map(|mut entries| entries.any(|e| e.is_ok()))
            .unwrap_or(false)
    };
    let user_icd = std::env::var_os("HOME")
        .map(|h| std::path::PathBuf::from(h).join(".local/share/vulkan/icd.d"));
    let vulkan_ok = has_icd(std::path::Path::new("/usr/share/vulkan/icd.d"))
        || has_icd(std::path::Path::new("/etc/vulkan/icd.d"))
        || user_icd.as_deref().is_some_and(has_icd);
    if vulkan_ok {
        std::env::set_var("WGPU_BACKEND", "vulkan");
    }
}

fn trim_backend_memory() {
    let Ok(maps) = std::fs::read_to_string("/proc/self/maps") else {
        return;
    };
    for line in maps.lines() {
        let mut parts = line.split_whitespace();
        let Some(range) = parts.next() else { continue };
        let Some(perms) = parts.next() else { continue };
        let Some(path) = parts.nth(3) else { continue };
        if !path.contains("libLLVM") {
            continue;
        }
        if perms.contains('w') {
            continue;
        }
        let Some((start, end)) = range.split_once('-') else { continue };
        let (Ok(start), Ok(end)) = (usize::from_str_radix(start, 16), usize::from_str_radix(end, 16)) else {
            continue;
        };
        unsafe {
            libc::madvise(start as *mut libc::c_void, end.saturating_sub(start), libc::MADV_DONTNEED);
        }
    }
}

fn run_app(start_page: Page) -> eframe::Result {
    let icon = egui::IconData {
        rgba: include_bytes!("../packaging/ryusupa-icon.rgba").to_vec(),
        width: 256,
        height: 256,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ryusupa")
            .with_app_id("ryusupa")
            .with_decorations(false)
            .with_icon(Arc::new(icon))
            .with_inner_size([1120.0, 760.0])
            .with_min_inner_size([900.0, 620.0]),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };

    eframe::run_native(
        "ryusupa",
        options,
        Box::new(move |cc| Ok(Box::new(app::RyusupaApp::new(cc, start_page)))),
    )
}

fn main() -> ExitCode {
    let cli = match parse_args(std::env::args()) {
        Ok(cli) => cli,
        Err(err) => {
            eprintln!("ryusupa: {err}\n\n{}", help_text());
            return ExitCode::from(2);
        }
    };
    match cli {
        Cli::Help => {
            print!("{}", help_text());
            ExitCode::SUCCESS
        }
        Cli::Version => {
            println!("ryusupa {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Cli::Run(start_page) => {
            configure_vulkan_renderer();
            match run_app(start_page) {
                Ok(()) => ExitCode::SUCCESS,
                Err(err) => {
                    eprintln!("ryusupa: gagal menjalankan UI: {err}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_cli_flags() {
        assert_eq!(parse_args(args(&["ryusupa"])), Ok(Cli::Run(Page::Overview)));
        assert_eq!(
            parse_args(args(&["ryusupa", "--cleaner"])),
            Ok(Cli::Run(Page::Cleaner))
        );
        assert_eq!(
            parse_args(args(&["ryusupa", "--tuning"])),
            Ok(Cli::Run(Page::Tuning))
        );
        assert_eq!(
            parse_args(args(&["ryusupa", "--monitor"])),
            Ok(Cli::Run(Page::Monitor))
        );
        assert_eq!(
            parse_args(args(&["ryusupa", "--cleaner", "--overview"])),
            Ok(Cli::Run(Page::Overview))
        );
        assert_eq!(parse_args(args(&["ryusupa", "-h"])), Ok(Cli::Help));
        assert_eq!(parse_args(args(&["ryusupa", "--version"])), Ok(Cli::Version));
        assert!(parse_args(args(&["ryusupa", "--nope"])).is_err());
    }
}
