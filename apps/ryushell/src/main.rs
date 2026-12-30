mod app;
mod config;
mod font;
mod mango;
mod render;
mod signals;
mod sysinfo;
mod theme;
mod wake;

use std::fs;
use std::os::fd::OwnedFd;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use wayland_client::Connection;
use wayland_client::globals::registry_queue_init;

use crate::app::App;
use crate::config::Config;
use crate::font::Fonts;
use crate::mango::Ipc;

const VERSION: &str = env!("CARGO_PKG_VERSION");

struct Cli {
    config: Option<PathBuf>,
    debug: bool,
    init_config: bool,
    force: bool,
    socket: Option<PathBuf>,
}

fn print_help() {
    println!(
        "ryushell {VERSION} — bar shell Wayland untuk MangoWC/DragonWM (Rust)

Pemakaian:
  ryushell [opsi]

Opsi:
  -c, --config <PATH>   Pakai file config TOML tertentu
      --socket <PATH>   Paksa socket IPC MangoWC/DragonWM (default: auto-detect)
      --init-config     Tulis config contoh ke path config
      --force           Izinkan --init-config nimpa file yang sudah ada
      --debug           Log debug ke stderr
  -h, --help            Tampilkan bantuan ini
  -V, --version         Tampilkan versi

Sinyal:
  SIGUSR1 / SIGHUP      Reload config
  SIGTERM / SIGINT      Keluar dengan rapi

Config juga di-reload otomatis tiap file berubah.
Path default: $XDG_CONFIG_HOME/ryushell/config.toml atau ~/.config/ryushell/config.toml"
    );
}

fn parse_args() -> Result<Option<Cli>, String> {
    let mut cli = Cli {
        config: None,
        debug: false,
        init_config: false,
        force: false,
        socket: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                return Ok(None);
            }
            "-V" | "--version" => {
                println!("ryushell {VERSION}");
                return Ok(None);
            }
            "--debug" => cli.debug = true,
            "--init-config" => cli.init_config = true,
            "--force" => cli.force = true,
            "-c" | "--config" => {
                let value = args.next().ok_or_else(|| format!("{arg} butuh path"))?;
                cli.config = Some(PathBuf::from(value));
            }
            "--socket" => {
                let value = args
                    .next()
                    .ok_or_else(|| "--socket butuh path".to_string())?;
                cli.socket = Some(PathBuf::from(value));
            }
            other => {
                if let Some(value) = other.strip_prefix("--config=") {
                    if value.is_empty() {
                        return Err("--config= butuh path".into());
                    }
                    cli.config = Some(PathBuf::from(value));
                } else if let Some(value) = other.strip_prefix("--socket=") {
                    if value.is_empty() {
                        return Err("--socket= butuh path".into());
                    }
                    cli.socket = Some(PathBuf::from(value));
                } else {
                    return Err(format!("opsi nggak dikenal: {other} (pakai --help)"));
                }
            }
        }
    }
    Ok(Some(cli))
}

fn real_main() -> Result<(), String> {
    let Some(cli) = parse_args()? else {
        return Ok(());
    };
    let config_path = cli.config.unwrap_or_else(config::default_config_path);

    if cli.init_config {
        if config_path.exists() && !cli.force {
            return Err(format!(
                "{} sudah ada (pakai --force buat nimpa)",
                config_path.display()
            ));
        }
        if let Some(parent) = config_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("gagal bikin folder {}: {e}", parent.display()))?;
        }
        fs::write(&config_path, Config::example())
            .map_err(|e| format!("gagal nulis {}: {e}", config_path.display()))?;
        println!("config ditulis ke {}", config_path.display());
        return Ok(());
    }

    if let Some(socket) = cli.socket {
        mango::set_socket_override(socket);
    }

    let config_mtime = fs::metadata(&config_path)
        .ok()
        .and_then(|m| m.modified().ok());
    let mut config = if config_path.exists() {
        Config::load(&config_path)?
    } else {
        if cli.debug {
            eprintln!(
                "[ryushell] {} belum ada, pakai config default",
                config_path.display()
            );
        }
        Config::default().validate()?
    };
    let palette_path = theme::active_palette_path(&config);
    let mut palette_mtime = palette_path.as_deref().and_then(theme::file_mtime);
    if let Some(path) = &palette_path {
        match theme::Palette::load(path) {
            Ok(palette) => {
                palette.apply(&mut config.colors);
                if cli.debug {
                    eprintln!("[ryushell] tema disinkronkan dari {}", path.display());
                }
            }
            Err(err) => {
                palette_mtime = None;
                if cli.debug && path.exists() {
                    eprintln!("[ryushell] palet tema gagal dibaca, pakai warna config: {err}");
                }
            }
        }
    }
    let fonts = Fonts::load(&config.font)?;
    let signal_fd: Arc<OwnedFd> = Arc::new(signals::install()?);
    let ipc = Ipc::start(cli.debug)?;

    let conn = Connection::connect_to_env()
        .map_err(|e| format!("gagal konek ke Wayland (WAYLAND_DISPLAY set?): {e}"))?;
    let (globals, event_queue) = registry_queue_init::<App>(&conn)
        .map_err(|e| format!("gagal ambil global Wayland: {e}"))?;
    let qh = event_queue.handle();
    let app = App::new(
        &globals,
        &qh,
        config,
        config_path,
        config_mtime,
        palette_mtime,
        fonts,
        ipc,
        cli.debug,
    )?;
    app::run(app, event_queue, qh, signal_fd)
}

fn main() -> ExitCode {
    match real_main() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("ryushell: {err}");
            ExitCode::FAILURE
        }
    }
}
