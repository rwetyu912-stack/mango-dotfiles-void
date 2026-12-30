mod config;
mod desktop;
mod ffi;
mod model;
mod search;
mod types;
mod ui;
mod wayland;

use std::ffi::{c_int, c_uint, CString};
use std::io::Write;

use config::Config;
use model::State;
use types::{App, Category};

const VERSION: &str = "0.2.0";
const INSTANCE_GRACE_NS: u64 = 200_000_000;

#[derive(Default)]
struct LockInfo {
    pid: i32,
    start_ns: u64,
}

fn parse_lock_info(raw: &str) -> LockInfo {
    let mut it = raw.split_whitespace();
    let Some(pid_txt) = it.next() else {
        return LockInfo::default();
    };
    let Some(ns_txt) = it.next() else {
        return LockInfo::default();
    };
    LockInfo {
        pid: pid_txt.parse::<i32>().unwrap_or(0),
        start_ns: ns_txt.parse::<u64>().unwrap_or(0),
    }
}

fn is_ryulaunch_process(pid: i32) -> bool {
    if pid <= 1 {
        return false;
    }
    let path = format!("/proc/{}/comm", pid);
    let Ok(data) = std::fs::read(&path) else {
        return false;
    };
    let name = String::from_utf8_lossy(&data);
    name.trim_matches(|c| c == ' ' || c == '\t' || c == '\r' || c == '\n') == "ryulaunch"
}

fn write_fd(fd: c_int, bytes: &[u8]) {
    let mut off = 0usize;
    while off < bytes.len() {
        let n = unsafe {
            libc::write(
                fd,
                bytes[off..].as_ptr() as *const libc::c_void,
                bytes.len() - off,
            )
        };
        if n <= 0 {
            break;
        }
        off += n as usize;
    }
}

fn read_lock_info(fd: c_int) -> LockInfo {
    unsafe {
        libc::lseek(fd, 0, libc::SEEK_SET);
    }
    let mut buf = [0u8; 64];
    let n = unsafe { libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
    if n <= 0 {
        return LockInfo::default();
    }
    parse_lock_info(&String::from_utf8_lossy(&buf[..n as usize]))
}

fn write_lock_info(fd: c_int) {
    let text = format!("{} {}\n", unsafe { libc::getpid() }, model::mono_ns());
    unsafe {
        libc::ftruncate(fd, 0);
        libc::lseek(fd, 0, libc::SEEK_SET);
    }
    write_fd(fd, text.as_bytes());
}

fn acquire_single_instance() -> Option<c_int> {
    let path = match std::env::var("XDG_RUNTIME_DIR") {
        Ok(dir) if !dir.is_empty() => format!("{}/ryulaunch.lock", dir),
        _ => format!("/tmp/ryulaunch-{}.lock", unsafe { libc::getuid() }),
    };
    let Ok(cpath) = CString::new(path) else {
        return Some(-1);
    };
    let fd = unsafe {
        libc::open(
            cpath.as_ptr(),
            libc::O_RDWR | libc::O_CREAT | libc::O_CLOEXEC,
            0o600 as c_uint,
        )
    };
    if fd < 0 {
        return Some(-1);
    }

    if unsafe { libc::flock(fd, libc::LOCK_EX | libc::LOCK_NB) } == 0 {
        write_lock_info(fd);
        return Some(fd);
    }
    let info = read_lock_info(fd);
    if info.pid > 1 && is_ryulaunch_process(info.pid) {
        let now = model::mono_ns();
        let age = if now > info.start_ns {
            now - info.start_ns
        } else {
            0
        };
        if info.start_ns == 0 || age > INSTANCE_GRACE_NS {
            unsafe {
                libc::kill(info.pid, libc::SIGTERM);
            }
        }
    }
    unsafe {
        libc::close(fd);
    }
    None
}

fn out(text: &str) {
    write_fd(1, text.as_bytes());
}

fn err_out(text: &str) {
    write_fd(2, text.as_bytes());
}

fn print_help() {
    out(&format!(
        "ryulaunch {} — launcher Wayland dengan kategori + fuzzy search\n\
         \n\
         Pemakaian: ryulaunch [opsi]\n\
           --dmenu        Mode pilih item dari stdin (baris: [ikon<TAB>]label)\n\
           --dmenu-grid   Mode dmenu tampilan grid kartu + preview gambar\n\
                          (ikon diawali '/' dipakai sebagai path gambar)\n\
           --cols N       Jumlah kolom grid (default 4)\n\
           --rows N       Jumlah baris grid terlihat (default 2)\n\
           --dmenu-categories LIST\n\
                          Aktifkan kategori dmenu (dipisah koma); baris stdin:\n\
                          label<TAB>kategori[<TAB>kata-kunci]\n\
           --prompt X     Ganti teks prompt\n\
           --placeholder X Ganti placeholder input\n\
           --list         Tampilkan kategori & aplikasi yang terdeteksi\n\
           --bench        Ukur kecepatan scan + pencarian\n\
           --category X   Mulai di kategori tertentu (all/favorites/development/...)\n\
           --debug        Log debug ke stderr\n\
           --version      Versi\n\
           --help         Bantuan ini\n",
        VERSION
    ));
}

fn print_version() {
    out(&format!("ryulaunch {}\n", VERSION));
}

fn parse_category_list(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect()
}

fn apply_initial_category(state: &mut State, cat: Option<Category>) {
    let Some(cat) = cat else {
        return;
    };
    for (idx, &cand) in state.categories.iter().enumerate() {
        if cand == cat {
            state.set_category_index(idx);
            break;
        }
    }
}

fn run_bench(cfg: Config, query: Option<&str>) {
    let t_scan0 = model::mono_ns();
    let apps = desktop::discover();
    let t_scan = model::mono_ns().saturating_sub(t_scan0);
    let app_count = apps.len();

    let mut state = State::from_apps(cfg, apps);
    if query.is_some() {
        state.clear_query();
    }
    const SAMPLES: usize = 50;
    let mut total_ns: u64 = 0;
    let mut best_ns: u64 = u64::MAX;
    let mut last_count = 0usize;
    for _ in 0..SAMPLES {
        let t0 = model::mono_ns();
        state.refresh_results();
        let dt = model::mono_ns().saturating_sub(t0);
        total_ns += dt;
        if dt < best_ns {
            best_ns = dt;
        }
        last_count = state.visible.len();
    }
    let avg_us = total_ns as f64 / SAMPLES as f64 / 1000.0;
    out(&format!("apps: {} terdeteksi\n", app_count));
    out(&format!(
        "scan .desktop: {:.2} ms\n",
        t_scan as f64 / 1_000_000.0
    ));
    out(&format!(
        "search (empty query, {} run): rata-rata {:.2} us, tercepat {:.2} us, hasil {}\n",
        SAMPLES,
        avg_us,
        best_ns as f64 / 1000.0,
        last_count
    ));

    for q in ["fi", "fire", "term", "edit", "web", "sys"] {
        state.clear_query();
        state.insert_text(q.as_bytes());
        let t0 = model::mono_ns();
        for _ in 0..SAMPLES {
            state.refresh_results();
        }
        let dt = model::mono_ns().saturating_sub(t0);
        out(&format!(
            "query \"{}\": {:.2} us/run, hasil {}\n",
            q,
            dt as f64 / SAMPLES as f64 / 1000.0,
            state.visible.len()
        ));
    }
}

fn run_list(cfg: Config, initial_cat: Option<Category>, query: Option<&str>) {
    let mut state = State::new(cfg);
    apply_initial_category(&mut state, initial_cat);
    if let Some(q) = query {
        state.insert_text(q.as_bytes());
    }
    out(&format!(
        "Kategori aktif: {} ({} total)\n",
        types::category_label(state.category),
        state.apps.len()
    ));
    let mut line = String::new();
    for (i, &cat) in state.categories.iter().enumerate() {
        if i > 0 {
            line.push_str("  ");
        }
        line.push_str(&format!(
            "{}({})",
            types::category_label(cat),
            state.category_count(cat)
        ));
    }
    line.push_str("\n\n");
    out(&line);
    for res in &state.visible {
        let app = &state.apps[res.app_index];
        out(&format!(
            "{:<24} [{}] {}  score={:.1}\n",
            app.name,
            types::category_label(app.group),
            app.id,
            res.score
        ));
    }
    out(&format!("\n{} aplikasi tampil\n", state.visible.len()));
}

fn main() {
    let started = std::time::Instant::now();
    let args: Vec<String> = std::env::args().collect();
    let mut show_help = false;
    let mut show_version = false;
    let mut list_mode = false;
    let mut bench_mode = false;
    let mut dmenu_mode = false;
    let mut dmenu_grid = false;
    let mut grid_cols: Option<u32> = None;
    let mut grid_rows: Option<u32> = None;
    let mut dmenu_categories: Option<Vec<String>> = None;
    let mut debug = false;
    let mut initial_cat: Option<Category> = None;
    let mut initial_query: Option<String> = None;
    let mut prompt_override: Option<String> = None;
    let mut placeholder_override: Option<String> = None;

    let mut i = 1usize;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--help" || arg == "-h" {
            show_help = true;
        } else if arg == "--version" || arg == "-v" {
            show_version = true;
        } else if arg == "--list" {
            list_mode = true;
        } else if arg == "--bench" {
            bench_mode = true;
        } else if arg == "--dmenu" {
            dmenu_mode = true;
        } else if arg == "--dmenu-grid" {
            dmenu_mode = true;
            dmenu_grid = true;
        } else if arg == "--cols" || arg == "--rows" {
            if i + 1 >= args.len() {
                err_out(&format!("ryulaunch: {} butuh angka\n", arg));
                std::process::exit(2);
            }
            i += 1;
            let Ok(n) = args[i].parse::<u32>() else {
                err_out(&format!("ryulaunch: {} harus angka\n", arg));
                std::process::exit(2);
            };
            if arg == "--cols" {
                grid_cols = Some(n);
            } else {
                grid_rows = Some(n);
            }
        } else if let Some(val) = arg.strip_prefix("--cols=") {
            match val.parse::<u32>() {
                Ok(n) => grid_cols = Some(n),
                Err(_) => {
                    err_out("ryulaunch: --cols harus angka\n");
                    std::process::exit(2);
                }
            }
        } else if let Some(val) = arg.strip_prefix("--rows=") {
            match val.parse::<u32>() {
                Ok(n) => grid_rows = Some(n),
                Err(_) => {
                    err_out("ryulaunch: --rows harus angka\n");
                    std::process::exit(2);
                }
            }
        } else if arg == "--dmenu-categories" {
            if i + 1 < args.len() {
                i += 1;
                dmenu_categories = Some(parse_category_list(&args[i]));
            } else {
                err_out("ryulaunch: --dmenu-categories butuh daftar kategori\n");
                std::process::exit(2);
            }
        } else if let Some(val) = arg.strip_prefix("--dmenu-categories=") {
            dmenu_categories = Some(parse_category_list(val));
        } else if arg == "--prompt" {
            if i + 1 < args.len() {
                i += 1;
                prompt_override = Some(args[i].clone());
            }
        } else if let Some(val) = arg.strip_prefix("--prompt=") {
            prompt_override = Some(val.to_string());
        } else if arg == "--placeholder" {
            if i + 1 < args.len() {
                i += 1;
                placeholder_override = Some(args[i].clone());
            }
        } else if let Some(val) = arg.strip_prefix("--placeholder=") {
            placeholder_override = Some(val.to_string());
        } else if arg == "--debug" {
            debug = true;
        } else if arg == "--category" || arg == "-c" {
            if i + 1 < args.len() {
                i += 1;
                match types::category_from_slug(&args[i]) {
                    Some(cat) => initial_cat = Some(cat),
                    None => {
                        err_out(&format!("ryulaunch: kategori tidak dikenal: {}\n", args[i]));
                        std::process::exit(2);
                    }
                }
            }
        } else if let Some(slug) = arg.strip_prefix("--category=") {
            match types::category_from_slug(slug) {
                Some(cat) => initial_cat = Some(cat),
                None => {
                    err_out(&format!("ryulaunch: kategori tidak dikenal: {}\n", slug));
                    std::process::exit(2);
                }
            }
        } else if let Some(q) = arg.strip_prefix("--query=") {
            initial_query = Some(q.to_string());
        } else {
            err_out(&format!("ryulaunch: argumen tidak dikenal: {}\n", arg));
            std::process::exit(2);
        }
        i += 1;
    }

    if show_help {
        print_help();
        return;
    }
    if show_version {
        print_version();
        return;
    }

    let t_cfg = std::time::Instant::now();
    let mut cfg = Config::load();
    let cfg_us = t_cfg.elapsed().as_micros();
    if bench_mode {
        run_bench(cfg, initial_query.as_deref());
        return;
    }
    if list_mode {
        run_list(cfg, initial_cat, initial_query.as_deref());
        return;
    }

    let mut dmenu_data: Option<(Vec<App>, Option<Vec<String>>)> = None;
    if dmenu_mode {
        let mut input = String::new();
        if let Err(e) = std::io::Read::read_to_string(&mut std::io::stdin(), &mut input) {
            err_out(&format!("ryulaunch: gagal baca stdin ({})\n", e));
            std::process::exit(1);
        }
        let grouped = dmenu_categories.is_some();
        let apps = if grouped {
            model::parse_dmenu_lines_grouped(&input)
        } else {
            model::parse_dmenu_lines(&input)
        };
        if apps.is_empty() {
            return;
        }
        cfg.categories_enabled = grouped && !dmenu_grid;
        cfg.show_comments = false;
        cfg.grid = dmenu_grid;
        if dmenu_grid {
            let cols = grid_cols.unwrap_or(4).clamp(1, 6);
            let rows = grid_rows.unwrap_or(2).clamp(1, 4);
            cfg.grid_cols = cols;
            let needed_rows = ((apps.len() as u32 + cols - 1) / cols).max(1);
            cfg.grid_rows = rows.min(needed_rows);
        }
        if !apps.iter().any(|app| !app.icon.is_empty()) {
            cfg.icons_enabled = false;
        }
        if let Some(p) = prompt_override.take() {
            cfg.prompt = p;
        }
        if let Some(p) = placeholder_override.take() {
            cfg.placeholder = p;
        }
        if !dmenu_grid && cfg.lines as usize > apps.len() {
            cfg.lines = apps.len().max(1) as u32;
        }
        dmenu_data = Some((apps, dmenu_categories.take()));
    }

    let Some(lock_fd) = acquire_single_instance() else {
        return;
    };

    let t_state = std::time::Instant::now();
    let state = if let Some((apps, groups)) = dmenu_data {
        State::from_dmenu(cfg, apps, groups)
    } else {
        let mut state = State::new(cfg);
        apply_initial_category(&mut state, initial_cat);
        if let Some(q) = initial_query.as_deref() {
            state.insert_text(q.as_bytes());
        }
        state
    };
    let state_us = t_state.elapsed().as_micros();
    let t_renderer = std::time::Instant::now();
    let mut renderer =
        match ui::Renderer::new(state.cfg.clone(), &state.category_labels, dmenu_mode) {
        Ok(r) => r,
        Err(e) => {
            if debug {
                err_out(&format!("ryulaunch: error: {}\n", e));
            } else {
                err_out(&format!("ryulaunch: gagal jalan ({})\n", e));
            }
            std::process::exit(1);
        }
    };
    if state.cfg.icons_enabled {
        renderer.prefetch_icons(&state.apps);
    }
    if state.cfg.grid {
        renderer.prefetch_previews(&state.apps);
    }
    if debug {
        err_out(&format!(
            "ryulaunch: timing cfg={cfg_us}us state={state_us}us renderer={}us apps={}\n",
            t_renderer.elapsed().as_micros(),
            state.apps.len()
        ));
    }
    let result = wayland::run(state, renderer, debug, started, dmenu_mode);
    if let Err(e) = result {
        if debug {
            err_out(&format!("ryulaunch: error: {}\n", e));
        } else {
            err_out(&format!("ryulaunch: gagal jalan ({})\n", e));
        }
        unsafe {
            if lock_fd >= 0 {
                libc::close(lock_fd);
            }
        }
        std::process::exit(1);
    }
    unsafe {
        if lock_fd >= 0 {
            libc::close(lock_fd);
        }
    }
    let _ = std::io::stdout().flush();
}
