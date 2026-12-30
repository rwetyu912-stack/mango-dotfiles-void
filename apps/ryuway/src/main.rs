mod config;
mod control;
mod graphics;
mod keyboard;
mod osc;
mod pty;
mod render;
mod session;
mod shell;
mod term;
mod util;
mod wayland;

use std::env;
use std::io::{IsTerminal, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use pty::Pty;
use render::Renderer;
use term::Emulator;
use util::{base64_encode, percent_decode, shell_split};

fn print_help() {
    println!("usage: ryuway [options] [-e command [args...]]");
    println!("       ryuway ctl [--socket PATH | --pid PID] <command>");
    println!("       ryuway +kitten <notify|clipboard|themes> ...");
    println!("       ryuwayctl [--socket PATH | --pid PID] <command>");
    println!("options:");
    println!("  --title TITLE, --cwd DIR, --theme NAME");
    println!("  --session FILE          spawn windows from a session file (`-` = stdin)");
    println!("  --list-themes, --set-theme NAME");
    println!("  --shell-integration [fish|bash|zsh]");
    println!("  --install-shell-integration [fish|bash|zsh]");
    println!("  --install-desktop, --init-config");
    println!("keys:");
    println!("  Ctrl+Shift+C copy, Ctrl+Shift+V / Shift+Insert paste");
    println!("  Ctrl+Shift+A select all, Ctrl+Shift+F search (Esc cancel, Enter next)");
    println!("  Ctrl+Shift+Up / Ctrl+Shift+Down jump to previous / next prompt");
    println!("  Ctrl+Shift++ / Ctrl+Shift+- zoom font, Ctrl+Shift+0 reset zoom");
    println!("  Ctrl+Shift+R reload config, Shift+PgUp/PgDn scrollback, Ctrl+Click open URL");
    if let Some(path) = config::config_path() {
        println!("config: {}", path.display());
    }
}

pub fn open_url(url: &str) {
    let lower = url.to_ascii_lowercase();
    if !(lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("ftp://")
        || lower.starts_with("file://")
        || lower.starts_with("mailto:"))
    {
        return;
    }
    let _ = std::process::Command::new("xdg-open")
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

fn shell_quote(path: &str) -> String {
    if !path.is_empty()
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_./@%+:,=~".contains(&b))
    {
        return path.to_string();
    }
    let mut out = String::with_capacity(path.len() + 2);
    out.push('\'');
    for ch in path.chars() {
        if ch == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

pub fn drop_uri_to_paste(raw: &str) -> String {
    let mut parts = Vec::new();
    for line in raw.lines() {
        let line = line.trim_end_matches('\r').trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("file://") {
            let path = if let Some(slash) = rest.find('/') {
                &rest[slash..]
            } else {
                rest
            };
            let decoded = percent_decode(path);
            parts.push(shell_quote(&decoded));
        } else {
            parts.push(shell_quote(line));
        }
    }
    if parts.is_empty() {
        return String::new();
    }
    let mut out = parts.join(" ");
    out.push(' ');
    out
}

pub fn drop_text_to_paste(raw: &str, uri_list: bool) -> String {
    if uri_list {
        drop_uri_to_paste(raw)
    } else {
        raw.to_string()
    }
}

fn init_config() -> Result<(), String> {
    let path = config::config_path().ok_or("cannot determine config path")?;
    if path.exists() {
        println!("config already exists: {}", path.display());
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    }
    std::fs::write(&path, config::sample_config())
        .map_err(|e| format!("write {}: {e}", path.display()))?;
    println!("created {}", path.display());
    Ok(())
}

fn print_themes() {
    let colorful = std::io::stdout().is_terminal();
    for name in config::theme_names() {
        let mut theme = config::Theme::default();
        if !config::apply_theme(name, &mut theme) {
            continue;
        }
        let hex = |c: u32| format!("#{:06x}", c);
        if colorful {
            let mut line = format!("{:<20} {} {} ", name, hex(theme.bg), hex(theme.fg));
            for c in theme.palette {
                let r = (c >> 16) & 0xff;
                let g = (c >> 8) & 0xff;
                let b = c & 0xff;
                line.push_str(&format!("\x1b[48;2;{r};{g};{b}m  \x1b[0m"));
            }
            println!("{line}");
        } else {
            println!("{:<20} bg={} fg={}", name, hex(theme.bg), hex(theme.fg));
        }
    }
}

fn set_theme(name: &str) -> Result<(), String> {
    let path = config::config_path().ok_or("cannot determine config path")?;
    let base = if path.exists() {
        std::fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?
    } else if let Some(src) = config::load_path().filter(|p| p.exists()) {
        std::fs::read_to_string(&src).map_err(|e| format!("read {}: {e}", src.display()))?
    } else {
        String::new()
    };
    let updated = config::set_theme_text(&base, name)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    }
    std::fs::write(&path, &updated).map_err(|e| format!("write {}: {e}", path.display()))?;
    let clean_name = name.trim().to_ascii_lowercase().replace([' ', '_'], "-");
    println!("theme set to {clean_name} in {}", path.display());
    println!("reload pakai Ctrl+Shift+R atau `ryuway ctl reload-config`");
    Ok(())
}

fn run_session(path: &str) -> Result<(), String> {
    let text = if path == "-" {
        let mut buf = String::new();
        std::io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| format!("read session stdin: {e}"))?;
        buf
    } else {
        std::fs::read_to_string(path).map_err(|e| format!("read session {path}: {e}"))?
    };
    let specs = session::parse_session(&text).map_err(|e| format!("session {path}: {e}"))?;
    let exe = std::env::current_exe().map_err(|e| format!("current exe: {e}"))?;
    for spec in &specs {
        if let Some(cwd) = spec.cwd.as_deref() {
            if !Path::new(cwd).is_dir() {
                return Err(format!("session: not a directory: {cwd}"));
            }
        }
        let mut cmd = Command::new(&exe);
        if let Some(cwd) = spec.cwd.as_deref() {
            cmd.arg("--cwd").arg(cwd);
        }
        if let Some(title) = spec.title.as_deref() {
            cmd.arg("--title").arg(title);
        }
        if let Some(launch) = spec.launch.as_deref() {
            cmd.arg("-e").args(launch);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit());
        cmd.spawn()
            .map_err(|e| format!("spawn session window: {e}"))?;
    }
    println!("spawned {} window(s)", specs.len());
    Ok(())
}

fn emit_osc99(out: &mut impl Write, meta: &str, text: &str) -> std::io::Result<()> {
    let encoded = base64_encode(text.as_bytes());
    write!(out, "\x1b]99;i=1:{meta};e=1;{encoded}\x1b\\")
}

fn kitten_notify(args: &[String]) -> Result<(), String> {
    let mut title: Option<String> = None;
    let mut body: Option<String> = None;
    let mut words: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "-t" | "--title" => {
                i += 1;
                let v = args.get(i).ok_or("--title needs text")?;
                title = Some(v.clone());
            }
            "-b" | "--body" => {
                i += 1;
                let v = args.get(i).ok_or("--body needs text")?;
                body = Some(v.clone());
            }
            "--" => {
                words.extend_from_slice(&args[i + 1..]);
                break;
            }
            _ if arg.starts_with("--title=") => {
                title = Some(arg["--title=".len()..].to_string());
            }
            _ if arg.starts_with("--body=") => {
                body = Some(arg["--body=".len()..].to_string());
            }
            _ => words.push(args[i].clone()),
        }
        i += 1;
    }
    if title.is_none() && !words.is_empty() {
        title = Some(words.remove(0));
    }
    if body.is_none() && !words.is_empty() {
        body = Some(words.join(" "));
    }
    let title = title.unwrap_or_default();
    let body = body.unwrap_or_default();
    if title.is_empty() && body.is_empty() {
        return Err("notify needs a title or body".to_string());
    }
    let mut out = std::io::stdout().lock();
    emit_osc99(&mut out, "d=0", &title).map_err(|e| format!("write stdout: {e}"))?;
    emit_osc99(&mut out, "d=1:p=body", &body).map_err(|e| format!("write stdout: {e}"))?;
    out.flush().map_err(|e| format!("flush stdout: {e}"))
}

fn kitten_clipboard(args: &[String]) -> Result<(), String> {
    let mut primary = false;
    let mut words: Vec<&str> = Vec::new();
    for arg in args {
        match arg.as_str() {
            "-p" | "--primary" => primary = true,
            _ => words.push(arg.as_str()),
        }
    }
    let mut text = if words.is_empty() {
        let mut buf = String::new();
        std::io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| format!("read stdin: {e}"))?;
        buf
    } else {
        words.join(" ")
    };
    while text.ends_with('\n') || text.ends_with('\r') {
        text.pop();
    }
    let encoded = base64_encode(text.as_bytes());
    let mut out = std::io::stdout().lock();
    write!(
        out,
        "\x1b]52;{};{encoded}\x07",
        if primary { "p" } else { "c" }
    )
    .map_err(|e| format!("write stdout: {e}"))?;
    out.flush().map_err(|e| format!("flush stdout: {e}"))
}

fn print_kitten_help() {
    println!("usage: ryuway +kitten <command> [args...]");
    println!("commands:");
    println!("  notify [--title T] [--body B] [TEXT...]   desktop notification via OSC 99");
    println!(
        "  clipboard [-p|--primary] [TEXT...]        set clipboard via OSC 52 (stdin if no text)"
    );
    println!("  themes [list | set NAME]                  list or persist a color theme");
    println!("  ctl ...                                   alias for `ryuway ctl ...`");
}

fn kitten_main(args: &[String]) -> Result<(), String> {
    let Some(cmd) = args.first().map(|s| s.as_str()) else {
        print_kitten_help();
        return Ok(());
    };
    let rest = &args[1..];
    match cmd {
        "notify" => kitten_notify(rest),
        "clipboard" => kitten_clipboard(rest),
        "themes" => match rest.first().map(|s| s.as_str()) {
            None | Some("list") => {
                print_themes();
                Ok(())
            }
            Some("set") => {
                let name = rest.get(1).ok_or("themes set needs a theme name")?;
                set_theme(name)
            }
            Some(other) => set_theme(other),
        },
        "ctl" => control::control_client(rest),
        "help" | "-h" | "--help" => {
            print_kitten_help();
            Ok(())
        }
        other => Err(format!(
            "unknown kitten `{other}` (try `ryuway +kitten --help`)"
        )),
    }
}

fn print_shell_script(shell: Option<&str>) -> Result<(), String> {
    let name = match shell {
        Some(s) => shell::normalize_shell(s)
            .ok_or_else(|| format!("unsupported shell `{s}` (choose fish, bash, or zsh)"))?,
        None => shell::detect_shell()
            .ok_or("cannot detect shell; pass fish, bash, or zsh explicitly")?,
    };
    let script = shell::script(name).ok_or("shell script unavailable")?;
    let mut out = std::io::stdout().lock();
    out.write_all(script.as_bytes())
        .map_err(|e| format!("write stdout: {e}"))
}

fn install_shell(shell: Option<&str>) -> Result<(), String> {
    let name = match shell {
        Some(s) => shell::normalize_shell(s)
            .ok_or_else(|| format!("unsupported shell `{s}` (choose fish, bash, or zsh)"))?,
        None => shell::detect_shell()
            .ok_or("cannot detect shell; pass fish, bash, or zsh explicitly")?,
    };
    let paths = shell::install(name)?;
    for path in paths {
        println!("installed {}", path.display());
    }
    Ok(())
}

fn run() -> Result<(), String> {
    let argv: Vec<String> = env::args().collect();
    let invoked_as = argv
        .first()
        .and_then(|p| Path::new(p).file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("");
    let args = &argv[1..];
    if invoked_as == "ryuwayctl" {
        return control::control_client(args);
    }
    if let Some(first) = args.first().map(|s| s.as_str()) {
        if first == "+kitten" {
            return kitten_main(&args[1..]);
        }
        if first == "ctl" || first == "@" {
            return control::control_client(&args[1..]);
        }
    }

    let mut command: Vec<String> = Vec::new();
    let mut title: Option<String> = None;
    let mut cwd: Option<String> = None;
    let mut theme_override: Option<String> = None;
    let mut session_path: Option<String> = None;
    let mut i = 0usize;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--wayland" => {}
            "--x11" => {
                return Err("ryuway is Wayland-only; X11 backend was removed".to_string());
            }
            "--init-config" => return init_config(),
            "--list-themes" => {
                print_themes();
                return Ok(());
            }
            "--install-desktop" => {
                let path = shell::install_desktop()?;
                println!("installed {}", path.display());
                return Ok(());
            }
            "--set-theme" => {
                i += 1;
                let name = args.get(i).ok_or("--set-theme needs a theme name")?;
                return set_theme(name);
            }
            "--session" => {
                i += 1;
                let path = args.get(i).ok_or("--session needs a file path")?;
                session_path = Some(path.clone());
            }
            "--title" => {
                i += 1;
                let v = args.get(i).ok_or("--title needs text")?;
                title = Some(v.clone());
            }
            "--cwd" | "--working-directory" => {
                i += 1;
                let v = args.get(i).ok_or("--cwd needs a directory")?;
                cwd = Some(v.clone());
            }
            "--theme" => {
                i += 1;
                let v = args.get(i).ok_or("--theme needs a theme name")?;
                theme_override = Some(v.clone());
            }
            "--shell-integration" | "--install-shell-integration" => {
                let install = arg == "--install-shell-integration";
                let shell_arg = args
                    .get(i + 1)
                    .filter(|next| !next.starts_with('-'))
                    .map(|s| s.as_str());
                return if install {
                    install_shell(shell_arg)
                } else {
                    print_shell_script(shell_arg)
                };
            }
            "-e" | "--" => {
                command = args[i + 1..].to_vec();
                break;
            }
            "-h" | "--help" => {
                print_help();
                return Ok(());
            }
            "-V" | "--version" => {
                println!("ryuway {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            other => {
                if let Some(v) = other.strip_prefix("--session=") {
                    session_path = Some(v.to_string());
                } else if let Some(v) = other.strip_prefix("--title=") {
                    title = Some(v.to_string());
                } else if let Some(v) = other.strip_prefix("--cwd=") {
                    cwd = Some(v.to_string());
                } else if let Some(v) = other.strip_prefix("--theme=") {
                    theme_override = Some(v.to_string());
                } else if let Some(v) = other.strip_prefix("--set-theme=") {
                    return set_theme(v);
                } else if let Some(v) = other.strip_prefix("--shell-integration=") {
                    return print_shell_script(Some(v));
                } else if let Some(v) = other.strip_prefix("--install-shell-integration=") {
                    return install_shell(Some(v));
                } else {
                    command = args[i..].to_vec();
                    break;
                }
            }
        }
        i += 1;
    }

    if let Some(path) = session_path.as_deref() {
        if !command.is_empty() {
            return Err("--session cannot be combined with a command".to_string());
        }
        return run_session(path);
    }
    if let Some(dir) = cwd.as_deref() {
        if !Path::new(dir).is_dir() {
            return Err(format!("not a directory: {dir}"));
        }
    }
    if let Some(theme) = theme_override.as_deref() {
        let mut probe = config::Theme::default();
        if !config::apply_theme(theme, &mut probe) {
            return Err(format!(
                "unknown theme `{theme}` (try `ryuway --list-themes`)"
            ));
        }
    }

    let mut cfg = config::load();
    if let Some(theme) = theme_override.as_deref() {
        let _ = config::apply_theme(theme, &mut cfg.theme);
    }
    if command.is_empty() {
        if let Some(sh) = cfg.shell.as_deref() {
            command = shell_split(sh);
        }
    }
    let renderer = Renderer::new(&cfg)?;
    let cols = cfg.columns;
    let rows = cfg.rows;
    let content_w = (cols * renderer.cell_w).min(u16::MAX as usize) as u16;
    let content_h = (rows * renderer.cell_h).min(u16::MAX as usize) as u16;
    let init_w = (content_w as usize + renderer.pad_left_px() + renderer.pad_right_px())
        .min(u16::MAX as usize) as u16;
    let init_h = (content_h as usize + renderer.pad_top_px() + renderer.pad_bottom_px())
        .min(u16::MAX as usize) as u16;

    let mut emu = Emulator::new_with_config(cols, rows, &cfg);
    emu.term.set_cell_size(renderer.cell_w, renderer.cell_h);
    if let Some(dir) = cwd.as_deref() {
        emu.term.set_cwd(dir.to_string());
    }

    if env::var_os("WAYLAND_DISPLAY").is_none() && env::var_os("WAYLAND_SOCKET").is_none() {
        return Err("WAYLAND_DISPLAY is not set (RyuWay is Wayland-only)".to_string());
    }
    if !wayland::probe() {
        return Err("cannot connect to Wayland compositor".to_string());
    }
    let pty = Pty::spawn(cols, rows, content_w, content_h, &command, cwd.as_deref())
        .map_err(|e| format!("pty: {e}"))?;
    wayland::run(
        emu,
        pty,
        renderer,
        init_w,
        init_h,
        &cfg,
        title,
        theme_override,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drop_uri_list_becomes_quoted_paths() {
        assert_eq!(
            drop_text_to_paste("file:///tmp/a%20b.txt\r\nfile:///home/u/x\r\n", true),
            "'/tmp/a b.txt' /home/u/x "
        );
        assert_eq!(
            drop_text_to_paste("/tmp/plain'quote", true),
            "'/tmp/plain'\\''quote' "
        );
        assert_eq!(drop_text_to_paste("hello\nworld", false), "hello\nworld");
        assert_eq!(drop_uri_to_paste("# comment\r\n"), "");
    }

    #[test]
    fn shell_split_handles_quotes() {
        assert_eq!(
            shell_split("/usr/bin/fish -l"),
            vec!["/usr/bin/fish".to_string(), "-l".to_string()]
        );
        assert_eq!(
            shell_split("sh -c \"echo hi\""),
            vec!["sh".to_string(), "-c".to_string(), "echo hi".to_string()]
        );
        assert_eq!(shell_split("   "), Vec::<String>::new());
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("ryuway: {e}");
        std::process::exit(1);
    }
}
