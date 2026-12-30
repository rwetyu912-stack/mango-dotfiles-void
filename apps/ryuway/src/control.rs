use std::fs;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::util::{base64_decode, base64_encode};

const MAX_REQUEST: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Ping,
    Info,
    SetTitle(String),
    SendText(String),
    SendKeys(Vec<String>),
    ReloadConfig,
    Close,
    Zoom(i8),
    ScrollPrompt(bool),
}

fn encode_text(text: &str) -> String {
    if text.is_empty() {
        "~".to_string()
    } else {
        base64_encode(text.as_bytes())
    }
}

fn decode_text(arg: &str) -> Result<String, String> {
    if arg == "~" {
        return Ok(String::new());
    }
    let bytes = base64_decode(arg.as_bytes()).ok_or("invalid base64 argument")?;
    String::from_utf8(bytes).map_err(|_| "argument is not valid UTF-8".to_string())
}

pub fn encode_request(req: &Request) -> String {
    let mut line = match req {
        Request::Ping => "ping".to_string(),
        Request::Info => "info".to_string(),
        Request::SetTitle(text) => {
            format!("set-title {}", encode_text(text))
        }
        Request::SendText(text) => {
            format!("send-text {}", encode_text(text))
        }
        Request::SendKeys(keys) => format!("send-key {}", keys.join(" ")),
        Request::ReloadConfig => "reload-config".to_string(),
        Request::Close => "close".to_string(),
        Request::Zoom(dir) => format!(
            "zoom {}",
            match dir {
                d if *d > 0 => "in",
                d if *d < 0 => "out",
                _ => "reset",
            }
        ),
        Request::ScrollPrompt(backwards) => {
            format!("scroll-prompt {}", if *backwards { "up" } else { "down" })
        }
    };
    line.push('\n');
    line
}

pub fn parse_request(raw: &str) -> Result<Request, String> {
    let line = raw.trim_end_matches(['\r', '\n']);
    let mut parts = line.split_whitespace();
    let Some(cmd) = parts.next() else {
        return Err("empty request".to_string());
    };
    let req = match cmd {
        "ping" => Request::Ping,
        "info" => Request::Info,
        "reload-config" => Request::ReloadConfig,
        "close" => Request::Close,
        "set-title" => {
            let arg = parts.next().ok_or("set-title needs an argument")?;
            let text = decode_text(arg)?;
            if text.len() > 4096 {
                return Err("title too long".to_string());
            }
            if parts.next().is_some() {
                return Err("too many arguments".to_string());
            }
            Request::SetTitle(text)
        }
        "send-text" => {
            let arg = parts.next().ok_or("send-text needs an argument")?;
            let text = decode_text(arg)?;
            if parts.next().is_some() {
                return Err("too many arguments".to_string());
            }
            Request::SendText(text)
        }
        "send-key" => {
            let keys: Vec<String> = parts.by_ref().map(|s| s.to_string()).collect();
            if keys.is_empty() {
                return Err("send-key needs a key name".to_string());
            }
            for key in &keys {
                if key_bytes(key).is_none() {
                    return Err(format!("unknown key `{key}`"));
                }
            }
            Request::SendKeys(keys)
        }
        "zoom" => match parts.next() {
            Some("in") | Some("+") => Request::Zoom(1),
            Some("out") | Some("-") => Request::Zoom(-1),
            Some("reset") | Some("0") => Request::Zoom(0),
            _ => return Err("zoom expects in, out, or reset".to_string()),
        },
        "scroll-prompt" => match parts.next() {
            Some("up") => Request::ScrollPrompt(true),
            Some("down") => Request::ScrollPrompt(false),
            _ => return Err("scroll-prompt expects up or down".to_string()),
        },
        other => return Err(format!("unknown command `{other}`")),
    };
    if parts.next().is_some() && !matches!(req, Request::SendKeys(_)) {
        return Err("too many arguments".to_string());
    }
    Ok(req)
}

pub fn key_bytes(name: &str) -> Option<Vec<u8>> {
    let n = name.trim().to_ascii_lowercase().replace('_', "-");
    let fixed: Option<&[u8]> = match n.as_str() {
        "enter" | "return" | "cr" => Some(b"\r"),
        "tab" => Some(b"\t"),
        "esc" | "escape" => Some(b"\x1b"),
        "backspace" | "bs" => Some(b"\x7f"),
        "space" => Some(b" "),
        "up" => Some(b"\x1b[A"),
        "down" => Some(b"\x1b[B"),
        "right" => Some(b"\x1b[C"),
        "left" => Some(b"\x1b[D"),
        "home" => Some(b"\x1b[H"),
        "end" => Some(b"\x1b[F"),
        "pageup" | "pgup" => Some(b"\x1b[5~"),
        "pagedown" | "pgdn" => Some(b"\x1b[6~"),
        "insert" | "ins" => Some(b"\x1b[2~"),
        "delete" | "del" => Some(b"\x1b[3~"),
        "f1" => Some(b"\x1bOP"),
        "f2" => Some(b"\x1bOQ"),
        "f3" => Some(b"\x1bOR"),
        "f4" => Some(b"\x1bOS"),
        "f5" => Some(b"\x1b[15~"),
        "f6" => Some(b"\x1b[17~"),
        "f7" => Some(b"\x1b[18~"),
        "f8" => Some(b"\x1b[19~"),
        "f9" => Some(b"\x1b[20~"),
        "f10" => Some(b"\x1b[21~"),
        "f11" => Some(b"\x1b[23~"),
        "f12" => Some(b"\x1b[24~"),
        _ => None,
    };
    if let Some(bytes) = fixed {
        return Some(bytes.to_vec());
    }
    let rest = n
        .strip_prefix("ctrl-")
        .or_else(|| n.strip_prefix("ctrl+"))?;
    match rest {
        "space" | "@" | "2" => Some(vec![0]),
        "[" | "3" => Some(vec![0x1b]),
        "\\" | "4" => Some(vec![0x1c]),
        "]" | "5" => Some(vec![0x1d]),
        "^" | "6" => Some(vec![0x1e]),
        "_" | "7" | "/" => Some(vec![0x1f]),
        "?" | "8" => Some(vec![0x7f]),
        s if s.len() == 1 => {
            let b = s.as_bytes()[0].to_ascii_lowercase();
            if b.is_ascii_lowercase() {
                Some(vec![b - b'a' + 1])
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn runtime_dir() -> Result<PathBuf, String> {
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        if !dir.is_empty() {
            return Ok(PathBuf::from(dir).join("ryuway"));
        }
    }
    let uid = unsafe { libc::geteuid() };
    Ok(std::env::temp_dir().join(format!("ryuway-{uid}")))
}

pub fn resolve_socket_path(socket: Option<&str>, pid: Option<u32>) -> Result<PathBuf, String> {
    if let Some(path) = socket {
        if !path.is_empty() {
            return Ok(PathBuf::from(path));
        }
    }
    if let Some(pid) = pid {
        return Ok(runtime_dir()?.join(format!("ryuway-{pid}.sock")));
    }
    if let Some(env) = std::env::var_os("RYUWAY_SOCKET") {
        if !env.is_empty() {
            return Ok(PathBuf::from(env));
        }
    }
    Ok(runtime_dir()?.join("ryuway.sock"))
}

fn socket_pid(path: &Path) -> Option<u32> {
    let name = path.file_name()?.to_str()?;
    let rest = name.strip_prefix("ryuway-")?.strip_suffix(".sock")?;
    rest.parse().ok()
}

fn cleanup_stale(dir: &Path) {
    if !Path::new("/proc/self").exists() {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(pid) = socket_pid(&path) else {
            continue;
        };
        if !Path::new(&format!("/proc/{pid}")).exists() {
            let _ = fs::remove_file(&path);
        }
    }
}

pub fn list_sockets() -> Result<Vec<PathBuf>, String> {
    let dir = runtime_dir()?;
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("read {}: {e}", dir.display())),
    };
    let mut paths: Vec<(u32, PathBuf)> = entries
        .flatten()
        .map(|e| e.path())
        .filter_map(|path| socket_pid(&path).map(|pid| (pid, path)))
        .collect();
    paths.sort_by_key(|(pid, _)| *pid);
    Ok(paths.into_iter().map(|(_, path)| path).collect())
}

pub struct ControlServer {
    listener: UnixListener,
    path: PathBuf,
    link: PathBuf,
    filename: String,
}

impl ControlServer {
    pub fn bind() -> Result<Self, String> {
        let dir = runtime_dir()?;
        fs::create_dir_all(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
        cleanup_stale(&dir);
        let pid = std::process::id();
        let filename = format!("ryuway-{pid}.sock");
        let path = dir.join(&filename);
        let _ = fs::remove_file(&path);
        let listener =
            UnixListener::bind(&path).map_err(|e| format!("bind {}: {e}", path.display()))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("control nonblocking: {e}"))?;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        let link = dir.join("ryuway.sock");
        let _ = fs::remove_file(&link);
        let _ = std::os::unix::fs::symlink(&filename, &link);
        Ok(Self {
            listener,
            path,
            link,
            filename,
        })
    }

    pub fn fd(&self) -> RawFd {
        self.listener.as_raw_fd()
    }

    pub fn accept(&self) -> std::io::Result<UnixStream> {
        self.listener.accept().map(|(stream, _)| stream)
    }
}

impl Drop for ControlServer {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
        if let Ok(target) = fs::read_link(&self.link) {
            if target == Path::new(&self.filename) {
                let _ = fs::remove_file(&self.link);
            }
        }
    }
}

pub fn read_request(stream: &UnixStream) -> Result<Request, String> {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 4096];
    loop {
        match (&*stream).read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if buf.contains(&b'\n') {
                    break;
                }
                if buf.len() > MAX_REQUEST {
                    return Err("request too large".to_string());
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                return Err("request timed out".to_string());
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(format!("read request: {e}")),
        }
    }
    let text = String::from_utf8(buf).map_err(|_| "request is not UTF-8".to_string())?;
    parse_request(&text)
}

pub fn write_response(stream: &UnixStream, response: &str) {
    let _ = (&*stream).write_all(response.as_bytes());
    let _ = (&*stream).flush();
}

fn connect(path: &Path) -> Result<UnixStream, String> {
    let stream = UnixStream::connect(path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            format!(
                "no running ryuway instance at {} (start ryuway first)",
                path.display()
            )
        } else {
            format!("connect {}: {e}", path.display())
        }
    })?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
    Ok(stream)
}

fn send_to(path: &Path, req: &Request) -> Result<String, String> {
    let mut stream = connect(path)?;
    let line = encode_request(req);
    stream
        .write_all(line.as_bytes())
        .map_err(|e| format!("send request: {e}"))?;
    let _ = stream.flush();
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .map_err(|e| format!("read response: {e}"))?;
    if let Some(err) = response.strip_prefix("err ") {
        return Err(err.trim().to_string());
    }
    Ok(response)
}

fn print_response(response: &str) {
    print!("{response}");
    if !response.ends_with('\n') {
        println!();
    }
}

fn parse_info(response: &str) -> Vec<(String, String)> {
    response
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn info_value<'a>(info: &'a [(String, String)], key: &str) -> &'a str {
    info.iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
        .unwrap_or("-")
}

fn spawn_args(exe: &Path, cwd: Option<&str>, title: Option<&str>, command: &[String]) -> Command {
    let mut cmd = Command::new(exe);
    if let Some(cwd) = cwd {
        cmd.arg("--cwd").arg(cwd);
    }
    if let Some(title) = title {
        cmd.arg("--title").arg(title);
    }
    if !command.is_empty() {
        cmd.arg("-e").args(command);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    cmd
}

pub fn spawn_terminal(
    cwd: Option<&str>,
    title: Option<&str>,
    command: &[String],
) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("current exe: {e}"))?;
    let mut cmd = spawn_args(&exe, cwd, title, command);
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("spawn ryuway: {e}"))
}

fn cmd_list() -> Result<(), String> {
    let sockets = list_sockets()?;
    let mut rows = Vec::new();
    for path in sockets {
        let Ok(info) = send_to(&path, &Request::Info) else {
            continue;
        };
        let info = parse_info(&info);
        rows.push((
            info_value(&info, "pid").to_string(),
            info_value(&info, "cols").to_string(),
            info_value(&info, "rows").to_string(),
            info_value(&info, "title").to_string(),
            info_value(&info, "cwd").to_string(),
        ));
    }
    if rows.is_empty() {
        println!("no running ryuway instances");
        return Ok(());
    }
    println!("PID\tSIZE\tTITLE\tCWD");
    for (pid, cols, rows, title, cwd) in rows {
        println!("{pid}\t{cols}x{rows}\t{title}\t{cwd}");
    }
    Ok(())
}

fn new_window_command(args: &[String]) -> Result<(), String> {
    let mut cwd: Option<String> = None;
    let mut title: Option<String> = None;
    let mut command: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--cwd" | "--working-directory" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    return Err(format!("{arg} needs a directory"));
                };
                cwd = Some(v.clone());
            }
            "--title" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    return Err("--title needs text".to_string());
                };
                title = Some(v.clone());
            }
            "-e" | "--" => {
                command = args[i + 1..].to_vec();
                break;
            }
            _ if arg.starts_with("--cwd=") => {
                cwd = Some(arg["--cwd=".len()..].to_string());
            }
            _ if arg.starts_with("--title=") => {
                title = Some(arg["--title=".len()..].to_string());
            }
            _ => {
                command = args[i..].to_vec();
                break;
            }
        }
        i += 1;
    }
    if let Some(dir) = cwd.as_deref() {
        if !Path::new(dir).is_dir() {
            return Err(format!("not a directory: {dir}"));
        }
    }
    spawn_terminal(cwd.as_deref(), title.as_deref(), &command)?;
    println!("ok");
    Ok(())
}

fn print_client_help() {
    println!("usage: ryuway ctl [--socket PATH | --pid PID] <command>");
    println!("       ryuwayctl [--socket PATH | --pid PID] <command>");
    println!("commands:");
    println!("  ping | info | list");
    println!("  set-title <text>");
    println!("  send-text [--enter] <text>");
    println!("  send-key <key>...        (enter, tab, esc, ctrl-c, up, f1, ...)");
    println!("  reload-config | zoom in|out|reset | scroll-prompt up|down | close");
    println!("  new-window [--cwd DIR] [--title TITLE] [-e command...]");
    println!("env: RYUWAY_SOCKET overrides the default control socket");
}

pub fn control_client(args: &[String]) -> Result<(), String> {
    let mut socket: Option<String> = None;
    let mut pid: Option<u32> = None;
    let mut i = 0usize;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "-h" || arg == "--help" {
            print_client_help();
            return Ok(());
        }
        if let Some(v) = arg.strip_prefix("--socket=") {
            socket = Some(v.to_string());
            i += 1;
            continue;
        }
        if let Some(v) = arg.strip_prefix("--pid=") {
            pid = Some(v.parse().map_err(|_| format!("invalid pid `{v}`"))?);
            i += 1;
            continue;
        }
        match arg {
            "--socket" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    return Err("--socket needs a path".to_string());
                };
                socket = Some(v.clone());
                i += 1;
            }
            "--pid" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    return Err("--pid needs a number".to_string());
                };
                pid = Some(v.parse().map_err(|_| format!("invalid pid `{v}`"))?);
                i += 1;
            }
            _ => break,
        }
    }
    let Some(command) = args.get(i).map(|s| s.as_str()) else {
        print_client_help();
        return Ok(());
    };
    let rest = &args[i + 1..];
    if command == "help" {
        print_client_help();
        return Ok(());
    }
    if command == "list" {
        return cmd_list();
    }
    if matches!(command, "new-window" | "launch") {
        return new_window_command(rest);
    }
    let path = resolve_socket_path(socket.as_deref(), pid)?;
    let req = match command {
        "ping" => Request::Ping,
        "info" => Request::Info,
        "reload-config" => Request::ReloadConfig,
        "close" | "quit" => Request::Close,
        "set-title" => {
            let text = rest.join(" ");
            Request::SetTitle(text)
        }
        "send-text" => {
            let mut enter = false;
            let mut words = Vec::new();
            for arg in rest {
                if arg == "--enter" {
                    enter = true;
                } else {
                    words.push(arg.as_str());
                }
            }
            if words.is_empty() && !enter {
                return Err("send-text needs text".to_string());
            }
            let mut text = words.join(" ");
            if enter {
                text.push('\n');
            }
            Request::SendText(text)
        }
        "send-key" => {
            if rest.is_empty() {
                return Err("send-key needs at least one key".to_string());
            }
            for key in rest {
                if key_bytes(key).is_none() {
                    return Err(format!("unknown key `{key}`"));
                }
            }
            Request::SendKeys(rest.to_vec())
        }
        "zoom" => match rest.first().map(|s| s.as_str()) {
            Some("in") | Some("+") => Request::Zoom(1),
            Some("out") | Some("-") => Request::Zoom(-1),
            Some("reset") | Some("0") => Request::Zoom(0),
            _ => return Err("zoom expects in, out, or reset".to_string()),
        },
        "scroll-prompt" => match rest.first().map(|s| s.as_str()) {
            Some("up") | Some("prev") => Request::ScrollPrompt(true),
            Some("down") | Some("next") => Request::ScrollPrompt(false),
            _ => return Err("scroll-prompt expects up or down".to_string()),
        },
        other => return Err(format!("unknown command `{other}` (try `ryuway ctl help`)")),
    };
    let response = send_to(&path, &req)?;
    print_response(&response);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_roundtrip() {
        let requests = vec![
            Request::Ping,
            Request::Info,
            Request::SetTitle("hello\nworld ✓".to_string()),
            Request::SetTitle(String::new()),
            Request::SendText("ls -la\r".to_string()),
            Request::SendText(String::new()),
            Request::SendKeys(vec!["ctrl-c".to_string(), "enter".to_string()]),
            Request::ReloadConfig,
            Request::Close,
            Request::Zoom(1),
            Request::Zoom(-1),
            Request::Zoom(0),
            Request::ScrollPrompt(true),
            Request::ScrollPrompt(false),
        ];
        for req in requests {
            let line = encode_request(&req);
            assert_eq!(parse_request(&line).unwrap(), req);
        }
    }

    #[test]
    fn rejects_invalid_requests() {
        assert!(parse_request("").is_err());
        assert!(parse_request("bogus").is_err());
        assert!(parse_request("set-title !!!").is_err());
        assert!(parse_request("send-key nope").is_err());
        assert!(parse_request("zoom sideways").is_err());
        assert!(parse_request("ping extra").is_err());
    }

    #[test]
    fn key_names_map_to_terminal_bytes() {
        assert_eq!(key_bytes("enter"), Some(b"\r".to_vec()));
        assert_eq!(key_bytes("Ctrl-C"), Some(vec![3]));
        assert_eq!(key_bytes("ctrl-["), Some(vec![0x1b]));
        assert_eq!(key_bytes("up"), Some(b"\x1b[A".to_vec()));
        assert_eq!(key_bytes("f5"), Some(b"\x1b[15~".to_vec()));
        assert_eq!(key_bytes("nope"), None);
    }

    #[test]
    fn info_helpers() {
        let info = parse_info("pid=42\ntitle=hi\ncols=80\n");
        assert_eq!(info_value(&info, "pid"), "42");
        assert_eq!(info_value(&info, "missing"), "-");
    }

    #[test]
    fn explicit_socket_wins() {
        let p = resolve_socket_path(Some("/tmp/x.sock"), Some(99)).unwrap();
        assert_eq!(p, PathBuf::from("/tmp/x.sock"));
    }
}
