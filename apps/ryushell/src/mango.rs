use serde::Deserialize;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::OwnedFd;
use std::os::unix::fs::FileTypeExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, SystemTime};

use crate::wake;

static SOCKET_OVERRIDE: OnceLock<PathBuf> = OnceLock::new();

pub fn set_socket_override(path: PathBuf) {
    let _ = SOCKET_OVERRIDE.set(path);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Mango,
    Dragonwm,
}

pub fn backend_for_socket(path: &Path) -> Backend {
    if let Some(forced) = forced_backend() {
        return forced;
    }
    if path.file_name().and_then(|n| n.to_str()) == Some("dragonwm.sock") {
        Backend::Dragonwm
    } else {
        Backend::Mango
    }
}

fn forced_backend() -> Option<Backend> {
    let value = std::env::var("RYUSHELL_BACKEND").ok()?;
    match value.trim().to_ascii_lowercase().as_str() {
        "dragonwm" | "dragon" => Some(Backend::Dragonwm),
        "mango" | "mangowm" | "mango-wc" => Some(Backend::Mango),
        _ => None,
    }
}

fn desktop_prefers_dragonwm() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP")
        .map(|v| v.to_ascii_lowercase().contains("dragon"))
        .unwrap_or(false)
}

type SharedSocket = Arc<Mutex<Option<PathBuf>>>;
type SharedPids = Arc<Mutex<Vec<u32>>>;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Tag {
    pub index: i32,
    pub is_active: bool,
    pub is_urgent: bool,
    pub client_count: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClientInfo {
    pub title: String,
    pub appid: String,
}

impl ClientInfo {
    pub fn is_empty(&self) -> bool {
        self.title.is_empty() && self.appid.is_empty()
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct ClientWire {
    title: Option<String>,
    appid: Option<String>,
}

impl ClientWire {
    fn info(&self) -> ClientInfo {
        ClientInfo {
            title: self.title.as_deref().unwrap_or("").trim().to_string(),
            appid: self.appid.as_deref().unwrap_or("").trim().to_string(),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Monitor {
    pub name: Option<String>,
    pub active: bool,
    pub width: u32,
    pub height: u32,
    pub tags: Vec<Tag>,
    #[serde(rename = "active_client")]
    active_client: Option<ClientWire>,
    pub keyboardlayout: Option<String>,
    pub layout_symbol: Option<String>,
}

impl Monitor {
    pub fn name(&self) -> &str {
        self.name.as_deref().unwrap_or("")
    }

    pub fn active_client_info(&self) -> ClientInfo {
        self.active_client
            .as_ref()
            .map(ClientWire::info)
            .unwrap_or_default()
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct MonitorsPayload {
    pub monitors: Vec<Monitor>,
}

pub fn parse_monitors(line: &str) -> Option<MonitorsPayload> {
    serde_json::from_str::<MonitorsPayload>(line).ok()
}

pub fn parse_focus(line: &str) -> Option<ClientInfo> {
    let wire: Option<ClientWire> = serde_json::from_str(line).ok()?;
    Some(wire.unwrap_or_default().info())
}

pub enum IpcEvent {
    Monitors(String),
    Focus(String),
}

pub struct Ipc {
    pub rx: Receiver<IpcEvent>,
    pub wake: Arc<OwnedFd>,
    socket: SharedSocket,
    stop: Arc<AtomicBool>,
    pids: SharedPids,
    debug: bool,
}

impl Ipc {
    pub fn start(debug: bool) -> Result<Self, String> {
        let event_fd = wake::create().map_err(|e| format!("gagal bikin eventfd: {e}"))?;
        let wake = Arc::new(event_fd);
        let (tx, rx) = mpsc::channel();
        let socket = Arc::new(Mutex::new(resolve_socket()));
        let stop = Arc::new(AtomicBool::new(false));
        let pids = Arc::new(Mutex::new(Vec::new()));

        for kind in [WatchKind::Monitors, WatchKind::Focus] {
            let tx = tx.clone();
            let wake = Arc::clone(&wake);
            let socket = Arc::clone(&socket);
            let stop = Arc::clone(&stop);
            let pids = Arc::clone(&pids);
            thread::Builder::new()
                .name(format!("ryushell-{}", kind.label()))
                .spawn(move || watch_loop(kind, tx, wake, socket, stop, pids, debug))
                .map_err(|e| format!("gagal spawn watcher {}: {e}", kind.label()))?;
        }

        Ok(Self {
            rx,
            wake,
            socket,
            stop,
            pids,
            debug,
        })
    }

    pub fn dispatch(&self, action: &str) {
        let socket = self
            .socket
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .or_else(resolve_socket);
        if let Some(path) = &socket {
            if backend_for_socket(path) == Backend::Dragonwm {
                let path = path.clone();
                let line = format!("dispatch {action}\n");
                thread::spawn(move || {
                    if let Ok(mut stream) = UnixStream::connect(&path) {
                        let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                        if stream.write_all(line.as_bytes()).is_ok() {
                            let mut reader = BufReader::new(stream);
                            let mut reply = String::new();
                            let _ = reader.read_line(&mut reply);
                        }
                    }
                });
                return;
            }
        }
        let mut cmd = Command::new("mmsg");
        cmd.args(["dispatch", action])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(path) = socket {
            cmd.env("MANGO_INSTANCE_SIGNATURE", path);
        }
        match cmd.spawn() {
            Ok(mut child) => {
                // Reap di thread terpisah biar nggak ninggalin zombie tanpa blocking event loop.
                thread::spawn(move || {
                    let _ = child.wait();
                });
            }
            Err(err) => {
                if self.debug {
                    eprintln!("[ryushell] gagal dispatch '{action}': {err}");
                }
            }
        }
    }

    pub fn socket_path(&self) -> Option<PathBuf> {
        self.socket.lock().ok().and_then(|g| g.clone())
    }

    pub fn shutdown(&self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Ok(pids) = self.pids.lock() {
            for pid in pids.iter() {
                // SAFETY: pid milik child mmsg yang masih dilacak watcher.
                unsafe {
                    libc::kill(*pid as libc::pid_t, libc::SIGTERM);
                }
            }
        }
    }
}

impl Drop for Ipc {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[derive(Clone, Copy)]
enum WatchKind {
    Monitors,
    Focus,
}

impl WatchKind {
    fn label(self) -> &'static str {
        match self {
            Self::Monitors => "all-monitors",
            Self::Focus => "focusing-client",
        }
    }

    fn event(self, line: String) -> IpcEvent {
        match self {
            Self::Monitors => IpcEvent::Monitors(line),
            Self::Focus => IpcEvent::Focus(line),
        }
    }
}

fn watch_loop(
    kind: WatchKind,
    tx: Sender<IpcEvent>,
    wake: Arc<OwnedFd>,
    socket: SharedSocket,
    stop: Arc<AtomicBool>,
    pids: SharedPids,
    debug: bool,
) {
    let mut backoff = Duration::from_millis(250);
    while !stop.load(Ordering::Relaxed) {
        let Some(path) = resolve_socket() else {
            thread::sleep(Duration::from_millis(400));
            continue;
        };
        if let Ok(mut guard) = socket.lock() {
            *guard = Some(path.clone());
        }

        if backend_for_socket(&path) == Backend::Dragonwm {
            if matches!(kind, WatchKind::Focus) {
                // DragonWM's `watch state` sudah bawa active_client; thread fokus nggak perlu.
                break;
            }
            let mut got_line = false;
            match UnixStream::connect(&path) {
                Ok(stream) => {
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                    let mut writer = match stream.try_clone() {
                        Ok(w) => w,
                        Err(_) => {
                            thread::sleep(backoff);
                            backoff = (backoff * 2).min(Duration::from_secs(2));
                            continue;
                        }
                    };
                    if writer.write_all(b"watch state\n").is_err() {
                        thread::sleep(backoff);
                        backoff = (backoff * 2).min(Duration::from_secs(2));
                        continue;
                    }
                    let mut reader = BufReader::new(stream);
                    let mut line = String::new();
                    while !stop.load(Ordering::Relaxed) {
                        line.clear();
                        match reader.read_line(&mut line) {
                            Ok(0) => break,
                            Ok(_) => {
                                let trimmed = line.trim();
                                if trimmed.is_empty() {
                                    continue;
                                }
                                got_line = true;
                                backoff = Duration::from_millis(250);
                                if tx.send(IpcEvent::Monitors(trimmed.to_string())).is_ok() {
                                    wake::notify(&wake);
                                } else {
                                    break;
                                }
                            }
                            Err(err)
                                if matches!(
                                    err.kind(),
                                    std::io::ErrorKind::WouldBlock
                                        | std::io::ErrorKind::TimedOut
                                        | std::io::ErrorKind::Interrupted
                                ) =>
                            {
                                continue;
                            }
                            Err(_) => break,
                        }
                    }
                }
                Err(err) => {
                    if debug {
                        eprintln!(
                            "[ryushell] gagal konek IPC DragonWM {}: {err}",
                            path.display()
                        );
                    }
                }
            }
            if stop.load(Ordering::Relaxed) {
                break;
            }
            if debug && !got_line {
                eprintln!(
                    "[ryushell] watcher DragonWM belum dapet data, retry {} ms",
                    backoff.as_millis()
                );
            }
            thread::sleep(backoff);
            backoff = (backoff * 2).min(Duration::from_secs(2));
            continue;
        }

        let mut cmd = Command::new("mmsg");
        cmd.args(["watch", kind.label()])
            .env("MANGO_INSTANCE_SIGNATURE", &path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = match cmd.spawn() {
            Ok(child) => child,
            Err(err) => {
                if debug {
                    eprintln!(
                        "[ryushell] gagal jalanin mmsg watch {}: {err}",
                        kind.label()
                    );
                }
                thread::sleep(backoff);
                backoff = (backoff * 2).min(Duration::from_secs(2));
                continue;
            }
        };
        let pid = child.id();
        if let Ok(mut guard) = pids.lock() {
            guard.push(pid);
        }
        let mut got_line = false;

        if let Some(stdout) = child.stdout.take() {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let Ok(line) = line else { break };
                if line.trim().is_empty() {
                    continue;
                }
                got_line = true;
                backoff = Duration::from_millis(250);
                if tx.send(kind.event(line)).is_ok() {
                    wake::notify(&wake);
                } else {
                    break;
                }
            }
        }

        let _ = child.kill();
        let _ = child.wait();
        if let Ok(mut guard) = pids.lock() {
            guard.retain(|p| *p != pid);
        }
        if stop.load(Ordering::Relaxed) {
            break;
        }
        if debug && !got_line {
            eprintln!(
                "[ryushell] watcher {} belum dapet data, retry {} ms",
                kind.label(),
                backoff.as_millis()
            );
        }
        thread::sleep(backoff);
        backoff = (backoff * 2).min(Duration::from_secs(2));
    }
}

fn is_socket(path: &Path) -> bool {
    fs::metadata(path)
        .map(|m| m.file_type().is_socket())
        .unwrap_or(false)
}

/// Cari socket IPC compositor yang hidup (DragonWM `dragonwm.sock` atau
/// MangoWC `mango-*.sock`). Backend bisa dipaksa lewat `RYUSHELL_BACKEND`.
/// `MANGO_INSTANCE_SIGNATURE` yang basi diabaikan kalau ada socket lebih baru.
pub fn resolve_socket() -> Option<PathBuf> {
    if let Some(override_path) = SOCKET_OVERRIDE.get() {
        return is_socket(override_path).then(|| override_path.clone());
    }

    let runtime_dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", unsafe { libc::getuid() })));
    let dragon_socket = {
        let path = runtime_dir.join("dragonwm.sock");
        is_socket(&path).then_some(path)
    };

    let mut candidates: Vec<(SystemTime, PathBuf)> = Vec::new();
    if let Some(env_path) = std::env::var_os("MANGO_INSTANCE_SIGNATURE") {
        let path = PathBuf::from(env_path);
        if is_socket(&path) {
            let mtime = fs::metadata(&path)
                .and_then(|m| m.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            candidates.push((mtime, path));
        }
    }

    if let Ok(entries) = fs::read_dir(&runtime_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !(name.starts_with("mango-") && name.ends_with(".sock")) {
                continue;
            }
            let path = entry.path();
            if is_socket(&path) {
                let mtime = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(SystemTime::UNIX_EPOCH);
                candidates.push((mtime, path));
            }
        }
    }

    let mango_socket = candidates
        .into_iter()
        .max_by_key(|(mtime, _)| *mtime)
        .map(|(_, path)| path);

    match forced_backend() {
        Some(Backend::Dragonwm) => return dragon_socket,
        Some(Backend::Mango) => return mango_socket,
        None => {}
    }
    match (dragon_socket, mango_socket) {
        (Some(d), Some(_)) if desktop_prefers_dragonwm() => Some(d),
        (Some(d), None) => Some(d),
        (None, Some(m)) => Some(m),
        (Some(_), Some(m)) => Some(m),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_monitors_payload() {
        let line = r#"{"monitors":[{"name":"DP-1","active":true,"width":1366,"height":768,"tags":[{"index":1,"is_active":true,"is_urgent":false,"layout":"T","client_count":1},{"index":2,"is_active":false,"is_urgent":true,"client_count":0}],"active_client":{"id":7,"title":"LibreWolf","appid":"librewolf"},"keyboardlayout":"English (US)"}]}"#;
        let payload = parse_monitors(line).unwrap();
        assert_eq!(payload.monitors.len(), 1);
        let mon = &payload.monitors[0];
        assert_eq!(mon.name(), "DP-1");
        assert!(mon.active);
        assert_eq!(mon.tags.len(), 2);
        assert_eq!(mon.tags[0].client_count, 1);
        assert!(mon.tags[1].is_urgent);
        assert_eq!(mon.active_client_info().title, "LibreWolf");
        assert_eq!(mon.keyboardlayout.as_deref(), Some("English (US)"));
    }

    #[test]
    fn tolerates_null_client_and_missing_fields() {
        let line = r#"{"monitors":[{"name":null,"active":false,"active_client":null,"tags":[]}]}"#;
        let payload = parse_monitors(line).unwrap();
        assert_eq!(payload.monitors[0].name(), "");
        assert!(payload.monitors[0].active_client_info().is_empty());

        assert!(parse_monitors("bukan json").is_none());
    }

    #[test]
    fn detects_backend_from_socket_name() {
        assert_eq!(
            backend_for_socket(Path::new("/run/user/1000/dragonwm.sock")),
            Backend::Dragonwm
        );
        assert_eq!(
            backend_for_socket(Path::new("/run/user/1000/mango-abc.sock")),
            Backend::Mango
        );
    }

    #[test]
    fn parses_dragonwm_state_payload() {
        let line = r#"{"monitors":[{"name":"WL-1","active":true,"layout_symbol":"T","keyboardlayout":"English (US)","tags":[{"index":1,"is_active":true,"is_urgent":false,"layout":"T","client_count":2}],"active_client":{"id":3,"title":"notes","appid":"ryuper","is_visible":true,"is_focused":true}}]}"#;
        let payload = parse_monitors(line).unwrap();
        let mon = &payload.monitors[0];
        assert_eq!(mon.name(), "WL-1");
        assert_eq!(mon.tags[0].client_count, 2);
        assert_eq!(mon.active_client_info().appid, "ryuper");
        assert_eq!(mon.active_client_info().title, "notes");
    }

    #[test]
    fn parses_focus_payload() {
        let info =
            parse_focus(r#"{"id":7,"title":"Hello","appid":"foot","is_focused":true}"#).unwrap();
        assert_eq!(info.title, "Hello");
        assert_eq!(info.appid, "foot");
        assert!(parse_focus("{}").unwrap().is_empty());
        assert!(parse_focus("null").unwrap().is_empty());
        assert!(parse_focus("rusak").is_none());
    }
}
