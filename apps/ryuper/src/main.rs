use std::process::ExitCode;

use ryuper::{config, term, ui};

fn print_usage(prog: &str) {
    println!(
        "ryuper {} - editor teks terminal yang ringan\n",
        ui::VERSION
    );
    println!("Pemakaian: {} [opsi] [file]\n", prog);
    println!("Opsi:");
    println!("  -h, --help        tampilkan bantuan ini");
    println!("  -v, --version     tampilkan versi");
    println!("  --no-linenos      paksa tanpa nomor baris (timpa config, sesi ini saja)");
    println!("  --syntax NAMA     paksa sintaks (auto, off, c, cpp, rust, python,");
    println!("                    go, javascript, typescript, json, shell, markdown, make)");
    println!("  --                akhiri daftar opsi\n");
    println!("Keybinding inti ala micro/nano: Ctrl+S simpan, Ctrl+O buka, Ctrl+Q keluar,");
    println!("Ctrl+E command mode, Ctrl+F cari, Ctrl+K potong baris, F1 bantuan.");
    println!("Prompt pintar: Tab lengkapi perintah/opsi/path, Panah Atas/Bawah riwayat.");
    println!("Command: wq/x simpan+keluar, q!/qa! buang perubahan; set = ringkasan.");
    println!("Multi-tab: Ctrl+T tab baru, Ctrl+W tutup tab, Ctrl+PgUp/PgDn pindah tab.");
    println!("Konfigurasi TOML: ~/.config/ryuper/config.toml (override lewat RYUPER_CONFIG).");
    println!("CRLF/LF dipertahankan; file biner minta konfirmasi; swap crash recovery aktif.\n");
    println!("Contoh:");
    println!("  {} catatan.txt", prog);
    println!("  {}", prog);
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let prog = args
        .first()
        .cloned()
        .unwrap_or_else(|| "ryuper".to_string());
    let mut path: Option<String> = None;
    let mut syntax_opt: Option<String> = None;
    let mut help = false;
    let mut no_linenos = false;

    let mut i = 1usize;
    while i < args.len() {
        let arg = &args[i];
        if path.is_none() && arg == "--" {
            if i + 1 < args.len() {
                i += 1;
                path = Some(args[i].clone());
            }
            if i + 1 < args.len() {
                eprintln!("ryuper: hanya satu file yang didukung");
                return ExitCode::from(2);
            }
            break;
        }
        if path.is_none() && arg.starts_with('-') && arg.len() > 1 {
            if arg == "-h" || arg == "--help" {
                help = true;
            } else if arg == "-v" || arg == "--version" {
                println!("ryuper {}", ui::VERSION);
                return ExitCode::SUCCESS;
            } else if arg == "--no-linenos" {
                no_linenos = true;
            } else if arg == "--syntax" {
                if i + 1 >= args.len() {
                    eprintln!("ryuper: --syntax butuh nama bahasa");
                    return ExitCode::from(2);
                }
                i += 1;
                syntax_opt = Some(args[i].clone());
            } else if let Some(val) = arg.strip_prefix("--syntax=") {
                if val.is_empty() {
                    eprintln!("ryuper: --syntax butuh nama bahasa");
                    return ExitCode::from(2);
                }
                syntax_opt = Some(val.to_string());
            } else {
                eprintln!("ryuper: opsi tidak dikenal: {}", arg);
                eprintln!("Coba '{} --help'.", prog);
                return ExitCode::from(2);
            }
            i += 1;
            continue;
        }
        if path.is_some() {
            eprintln!("ryuper: hanya satu file yang didukung");
            return ExitCode::from(2);
        }
        path = Some(arg.clone());
        i += 1;
    }

    if help {
        print_usage(&prog);
        return ExitCode::SUCCESS;
    }

    let mut ed = ui::Editor::new();
    let cfg = config::load();
    ed.apply_config(cfg);
    if let Some(syn) = syntax_opt.as_deref() {
        if !ed.editor_set_syntax(syn) {
            eprintln!("ryuper: sintaks tidak dikenal: {}", syn);
            return ExitCode::from(2);
        }
    }
    let _guard = match term::TermGuard::enter() {
        Ok(g) => g,
        Err(e) => {
            eprintln!("ryuper: {}", e);
            return ExitCode::from(1);
        }
    };
    if no_linenos {
        ed.bufs[ed.active].show_linenos = false;
    }
    if let Some(p) = path.as_deref() {
        ed.editor_open_path(p, true);
    }
    ed.run();
    ExitCode::SUCCESS
}
