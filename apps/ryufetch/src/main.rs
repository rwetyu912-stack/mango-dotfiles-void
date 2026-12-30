mod cli;
mod config;
mod extra_logos;
mod facts;
mod genconfig;
mod graphics;
mod logo;
mod logos;
mod modules;
mod render;

use std::env;
use std::io::{self, IsTerminal, Write};

use cli::Action;
use config::Config;
use facts::Facts;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    // Biar pipe ke `head`/`less` berhenti mulus tanpa panic BrokenPipe.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    let code = run();
    if code != 0 {
        std::process::exit(code);
    }
}

fn run() -> i32 {
    let cli = match cli::parse() {
        Ok(cli) => cli,
        Err(err) => {
            eprintln!("ryufetch: {err}");
            return 2;
        }
    };

    match &cli.action {
        Action::Help => {
            print!("{}", cli::HELP);
            return 0;
        }
        Action::Version => {
            println!("ryufetch {VERSION} ({})", env::consts::ARCH);
            return 0;
        }
        Action::VersionRaw => {
            println!("{VERSION}");
            return 0;
        }
        Action::ListModules => {
            cli::print_modules();
            return 0;
        }
        Action::ListLogos => {
            cli::print_logos();
            return 0;
        }
        Action::ListConfigPaths => {
            cli::print_config_paths();
            return 0;
        }
        Action::PrintLogos => {
            cli::print_all_logos();
            return 0;
        }
        Action::PrintStructure => {
            cli::print_structure();
            return 0;
        }
        Action::GenConfig(path) => {
            if io::stdin().is_terminal() && io::stdout().is_terminal() {
                return match genconfig::run(path.as_deref()) {
                    Ok(genconfig::Outcome::Saved(path)) => {
                        println!("Config ditulis ke {}", path.display());
                        println!("Jalankan `ryufetch` buat lihat hasilnya.");
                        0
                    }
                    Ok(genconfig::Outcome::Cancelled) => {
                        println!("Dibatalkan, nggak ada file yang diubah.");
                        0
                    }
                    Err(err) => {
                        eprintln!("ryufetch: {err}");
                        1
                    }
                };
            }
            return match config::gen_config(path.as_deref()) {
                Ok(path) => {
                    println!("Config ditulis ke {}", path.display());
                    0
                }
                Err(err) => {
                    eprintln!("ryufetch: {err}");
                    1
                }
            };
        }
        Action::Run => {}
    }

    let mut cfg = match Config::load(cli.config.as_deref()) {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!("ryufetch: {err}");
            return 1;
        }
    };

    let mut module_errors = 0usize;
    if let Some(structure) = &cli.structure {
        let mut selected = Vec::new();
        for part in structure.split(|c: char| c == ':' || c == ',' || c.is_whitespace()) {
            let name = part.trim().to_ascii_lowercase();
            if name.is_empty() {
                continue;
            }
            if !modules::is_valid_module_name(&name) {
                eprintln!("ryufetch: modul tidak dikenal: {part}");
                module_errors += 1;
                continue;
            }
            selected.push(name);
        }
        cfg.modules = selected;
    } else {
        let mut cleaned = Vec::new();
        for module in &cfg.modules {
            let name = module.trim().to_ascii_lowercase();
            if name.is_empty() {
                continue;
            }
            if !modules::is_valid_module_name(&name) {
                eprintln!("ryufetch: modul tidak dikenal di config: {module}");
                module_errors += 1;
                continue;
            }
            cleaned.push(name);
        }
        cfg.modules = cleaned;
    }

    if let Some(logo) = &cli.logo {
        cfg.logo = logo.clone();
    }
    if let Some(width) = cli.logo_width {
        cfg.logo_width = Some(width);
    }
    if let Some(height) = cli.logo_height {
        cfg.logo_height = Some(height);
    }
    if let Some(protocol) = cli.logo_protocol {
        cfg.logo_protocol = protocol;
    }
    if let Some(key_type) = cli.key_type {
        cfg.key_type = key_type;
    }
    if let Some(key_width) = cli.key_width {
        cfg.key_width = key_width;
    }
    if let Some(separator) = &cli.separator {
        cfg.separator = separator.clone();
    }
    if let Some(v) = cli.pipe {
        cfg.pipe = v;
    }
    if let Some(v) = cli.padding_left {
        cfg.logo_padding.left = v;
    }
    if let Some(v) = cli.padding_right {
        cfg.logo_padding.right = v;
    }
    if let Some(v) = cli.padding_top {
        cfg.logo_padding.top = v;
    }
    if let Some(v) = cli.padding_bottom {
        cfg.logo_padding.bottom = v;
    }
    if let Some(color) = &cli.accent {
        cfg.apply_accent(color);
    }
    if let Some(color) = &cli.key_color {
        cfg.override_key_color(color);
    }
    if let Some(color) = &cli.value_color {
        cfg.override_value_color(color);
    }
    if let Some(color) = &cli.title_color {
        cfg.override_title_color(color);
    }
    if let Some(color) = &cli.separator_color {
        cfg.colors.insert("separator".to_string(), color.clone());
    }
    if let Some(color) = &cli.logo_color {
        cfg.colors.insert("logo".to_string(), color.clone());
    }

    if cli.check {
        return run_check(&cfg, &cli, module_errors);
    }

    let facts = Facts::collect();
    let logo = match logo::resolve_logo(
        &cfg.logo,
        &facts.os.id,
        &facts.os.id_like,
        cfg.color_for("logo"),
        cfg.logo_width,
        cfg.logo_height,
    ) {
        Ok(logo) => logo,
        Err(err) => {
            eprintln!("ryufetch: {err}");
            return 1;
        }
    };
    let entries = modules::build_entries(&cfg.modules, &facts, &cfg);
    let graphics =
        !cfg.pipe && graphics::enabled(cfg.logo_protocol, io::stdout().is_terminal());
    let out = if cli.json {
        render::render_json(&entries)
    } else {
        render::render(&entries, logo.as_ref(), &cfg, graphics)
    };

    let stdout = io::stdout();
    let mut lock = stdout.lock();
    if let Err(err) = lock.write_all(out.as_bytes()) {
        if err.kind() != io::ErrorKind::BrokenPipe {
            eprintln!("ryufetch: gagal nulis output: {err}");
            return 1;
        }
    }
    0
}

fn config_source(explicit: Option<&str>) -> String {
    if let Some(arg) = explicit {
        if arg.eq_ignore_ascii_case("none") || arg.eq_ignore_ascii_case("default") {
            return "none (default bawaan)".to_string();
        }
        return config::expand_tilde(arg).display().to_string();
    }
    for path in config::config_search_paths() {
        if path.is_file() {
            return path.display().to_string();
        }
    }
    "default bawaan (belum ada file config)".to_string()
}

fn run_check(cfg: &Config, cli: &cli::Cli, module_errors: usize) -> i32 {
    let mut errors = module_errors;
    println!("ryufetch doctor");
    println!("config  : {}", config_source(cli.config.as_deref()));
    println!(
        "modules : {} valid{}",
        cfg.modules.len(),
        if module_errors > 0 {
            format!(", {module_errors} tidak dikenal")
        } else {
            String::new()
        }
    );

    let mut bad_colors = Vec::new();
    for (name, value) in &cfg.colors {
        if !render::is_valid_color(value) {
            bad_colors.push(format!("{name}={value}"));
        }
    }
    for (module, colors) in &cfg.module_colors {
        if let Some(value) = &colors.key {
            if !render::is_valid_color(value) {
                bad_colors.push(format!("{module}.key={value}"));
            }
        }
        if let Some(value) = &colors.value {
            if !render::is_valid_color(value) {
                bad_colors.push(format!("{module}.value={value}"));
            }
        }
    }
    if bad_colors.is_empty() {
        println!("colors  : ok");
    } else {
        errors += bad_colors.len();
        bad_colors.sort();
        println!("colors  : tidak valid: {}", bad_colors.join(", "));
    }

    let facts = Facts::collect();
    match logo::resolve_logo(
        &cfg.logo,
        &facts.os.id,
        &facts.os.id_like,
        cfg.color_for("logo"),
        cfg.logo_width,
        cfg.logo_height,
    ) {
        Ok(Some(logo)) => {
            if let Some(img) = &logo.image {
                let graphics_on = !cfg.pipe
                    && graphics::enabled(cfg.logo_protocol, io::stdout().is_terminal());
                let mode = if graphics_on { "kitty" } else { "fallback teks" };
                println!(
                    "logo    : {} (PNG {}x{} px, {}x{} sel, {})",
                    cfg.logo, img.px_width, img.px_height, img.cols, img.rows, mode
                );
            } else {
                println!(
                    "logo    : {} ({} baris, {} kolom)",
                    cfg.logo,
                    logo.lines.len(),
                    logo.width
                );
            }
        }
        Ok(None) => println!("logo    : none"),
        Err(err) => {
            errors += 1;
            println!("logo    : ERROR {err}");
        }
    }
    println!("custom  : {} entri", cfg.custom.len());
    println!("status  : {}", if errors == 0 { "OK" } else { "ADA MASALAH" });
    if errors == 0 { 0 } else { 1 }
}
