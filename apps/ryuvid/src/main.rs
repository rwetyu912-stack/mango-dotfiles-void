use gtk4 as gtk;

use gtk::prelude::*;
use gtk::{
    Adjustment, Align, Application, ApplicationWindow, Box as GtkBox, Button, DropDown, Entry,
    FileDialog, Image, Label, Orientation, ProgressBar, ScrolledWindow, SpinButton, StringList,
    Switch, TextBuffer, TextView, ToggleButton, Window,
};
use std::cell::{Cell, RefCell};
use std::fs;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

const APP_ID: &str = "id.topi.RyuVid";
const VERSION: &str = env!("CARGO_PKG_VERSION");

const CSS: &str = r#"
window {
    background-color: #12151a;
    color: #e6eaf0;
}

.app-title {
    font-size: 24px;
    font-weight: 700;
    color: #f4f7fb;
}

.settings-title {
    font-size: 18px;
    font-weight: 700;
    color: #f4f7fb;
}

.app-subtitle {
    font-size: 12px;
    color: #8b95a5;
    margin-top: 2px;
}

.field-label {
    font-size: 11px;
    font-weight: 600;
    color: #8b95a5;
}

.row-title {
    font-size: 13px;
    font-weight: 600;
    color: #e6eaf0;
}

.hint-label {
    font-size: 11px;
    color: #748091;
}

entry {
    background-color: #191d24;
    background-image: none;
    color: #eef2f7;
    border: 1px solid #29303a;
    border-radius: 8px;
    padding: 10px 12px;
    min-height: 20px;
    box-shadow: none;
}

entry:focus-within {
    border-color: #e5484d;
    outline-color: #e5484d;
    outline-width: 2px;
    outline-offset: -2px;
    box-shadow: none;
}

entry selection {
    background-color: #e5484d;
    color: #ffffff;
}

spinbutton {
    background-color: #191d24;
    color: #eef2f7;
    border: 1px solid #29303a;
    border-radius: 8px;
    box-shadow: none;
}

spinbutton entry {
    border: none;
    background-color: transparent;
}

spinbutton:focus-within {
    border-color: #e5484d;
    outline-color: #e5484d;
    outline-width: 2px;
    outline-offset: -2px;
}

button:focus:focus-visible {
    outline-color: #e5484d;
}

spinbutton > button {
    background-color: transparent;
    color: #9aa6b5;
    border: none;
    padding: 4px 10px;
    min-width: 16px;
}

spinbutton > button:hover {
    background-color: #252c36;
    color: #f4f7fb;
}

button {
    background-image: none;
    border-radius: 8px;
    padding: 9px 16px;
    font-weight: 600;
    box-shadow: none;
    border: 1px solid transparent;
}

button.flat-secondary {
    background-color: #1b2028;
    color: #c9d2de;
    border-color: #2a313b;
}

button.flat-secondary:hover {
    background-color: #232a34;
}

button.primary {
    background-color: #e5484d;
    color: #ffffff;
    padding: 11px 18px;
}

button.primary:hover {
    background-color: #f2555a;
}

button.primary:active {
    background-color: #c93a3f;
}

button.primary:disabled {
    background-color: #4a2629;
    color: #a77d80;
}

button.danger {
    background-color: #2a1d21;
    color: #ff9d9d;
    border-color: #4b2a30;
    padding: 11px 18px;
}

button.danger:hover {
    background-color: #38242a;
}

button.danger:active {
    background-color: #1e1417;
}

button.danger:disabled {
    color: #7a6063;
}

button.mode-btn {
    background-color: #191d24;
    color: #9aa6b5;
    border-color: #29303a;
    padding: 9px 14px;
    min-width: 56px;
    font-weight: 600;
}

button.mode-btn:hover {
    background-color: #202630;
    color: #e6eaf0;
}

button.mode-btn:checked {
    background-color: #e5484d;
    color: #ffffff;
    border-color: #e5484d;
}

button.mode-btn:checked:hover {
    background-color: #f2555a;
    border-color: #f2555a;
}

dropdown > button {
    background-color: #191d24;
    color: #eef2f7;
    border: 1px solid #29303a;
    border-radius: 8px;
    padding: 9px 12px;
    font-weight: 500;
    box-shadow: none;
    background-image: none;
}

dropdown > button:hover {
    background-color: #202630;
    border-color: #333c48;
}

dropdown > button:focus {
    border-color: #e5484d;
    outline-color: #e5484d;
}

dropdown > button > box {
    border-spacing: 6px;
}

dropdown arrow {
    color: #8b95a5;
}

dropdown > popover.menu.background > contents {
    background-color: #1b2028;
    border: 1px solid #2a313b;
    border-radius: 10px;
    padding: 6px;
    box-shadow: none;
}

dropdown popover listview {
    background-color: transparent;
    margin: 2px;
}

dropdown popover listview > row.activatable {
    color: #c9d2de;
    border-radius: 6px;
    padding: 8px 10px;
}

dropdown popover listview > row.activatable:hover {
    background-color: #252c36;
    color: #f4f7fb;
}

dropdown popover listview > row.activatable:selected {
    background-color: #3a2226;
    color: #ffffff;
}

switch {
    background-color: #252b34;
    border: 1px solid #323a46;
    border-radius: 999px;
    min-width: 44px;
    min-height: 24px;
}

switch:checked {
    background-color: #e5484d;
    border-color: #e5484d;
}

switch > slider {
    min-width: 20px;
    min-height: 20px;
    margin: 1px;
    border: none;
    border-radius: 999px;
    background-image: none;
    background-color: #f4f7fb;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.45);
}

switch:checked > slider {
    background-color: #ffffff;
    border: none;
}

progressbar trough {
    background-color: #1f252d;
    border: none;
    border-radius: 999px;
    min-height: 4px;
}

progressbar progress {
    background-color: #e5484d;
    border: none;
    border-radius: 999px;
    min-height: 4px;
}

.status-label {
    font-size: 12px;
    color: #9aa6b5;
}

.error-label {
    font-size: 12px;
    color: #f87171;
}

scrolledwindow.log-panel {
    background-color: #171b21;
    border: 1px solid #242a33;
    border-radius: 10px;
}

textview {
    background-color: transparent;
}

textview text {
    background-color: transparent;
    color: #9fb0c0;
    font-family: monospace;
    font-size: 12px;
}
"#;

const VIDEO_QUALITIES: &[VideoQuality] = &[
    VideoQuality {
        label: "Terbaik (auto)",
        key: "best",
        height: None,
    },
    VideoQuality {
        label: "2160p (4K)",
        key: "2160",
        height: Some(2160),
    },
    VideoQuality {
        label: "1440p (2K)",
        key: "1440",
        height: Some(1440),
    },
    VideoQuality {
        label: "1080p (Full HD)",
        key: "1080",
        height: Some(1080),
    },
    VideoQuality {
        label: "720p (HD)",
        key: "720",
        height: Some(720),
    },
    VideoQuality {
        label: "480p",
        key: "480",
        height: Some(480),
    },
    VideoQuality {
        label: "360p",
        key: "360",
        height: Some(360),
    },
];

const AUDIO_FORMATS: &[AudioPreset] = &[
    AudioPreset {
        label: "MP3 • kualitas terbaik",
        key: "mp3_best",
        format: "mp3",
        quality: "0",
    },
    AudioPreset {
        label: "MP3 • 192 kbps",
        key: "mp3_192",
        format: "mp3",
        quality: "192K",
    },
    AudioPreset {
        label: "M4A • AAC terbaik",
        key: "m4a",
        format: "m4a",
        quality: "0",
    },
    AudioPreset {
        label: "Opus • terbaik",
        key: "opus",
        format: "opus",
        quality: "0",
    },
    AudioPreset {
        label: "FLAC • lossless",
        key: "flac",
        format: "flac",
        quality: "0",
    },
    AudioPreset {
        label: "WAV • PCM",
        key: "wav",
        format: "wav",
        quality: "0",
    },
];

const CONTAINERS: &[ContainerOption] = &[
    ContainerOption {
        label: "MP4 (kompatibel)",
        key: "mp4",
    },
    ContainerOption {
        label: "MKV (kualitas maksimal)",
        key: "mkv",
    },
];

const PROGRESS_TEMPLATE: &str = "download:RYUVID|progress|%(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s|%(progress._percent_str)s|%(info.title)s";
const POSTPROCESS_TEMPLATE: &str =
    "postprocess:RYUVID|pp|%(progress.postprocessor)s|%(progress.status)s";

struct VideoQuality {
    label: &'static str,
    key: &'static str,
    height: Option<u32>,
}

struct AudioPreset {
    label: &'static str,
    key: &'static str,
    format: &'static str,
    quality: &'static str,
}

struct ContainerOption {
    label: &'static str,
    key: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Video,
    Audio,
}

impl Mode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Video => "video",
            Self::Audio => "audio",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "video" => Some(Self::Video),
            "audio" => Some(Self::Audio),
            _ => None,
        }
    }
}

#[derive(Clone)]
struct Settings {
    download_dir: String,
    mode: Mode,
    video_quality: String,
    video_container: String,
    audio_format: String,
    playlist: bool,
    connections: u32,
    speed_limit: String,
    max_tries: u32,
    embed_metadata: bool,
    embed_thumbnail: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            download_dir: default_download_dir(),
            mode: Mode::Video,
            video_quality: "1080".to_string(),
            video_container: "mp4".to_string(),
            audio_format: "mp3_best".to_string(),
            playlist: false,
            connections: 4,
            speed_limit: "0".to_string(),
            max_tries: 10,
            embed_metadata: true,
            embed_thumbnail: true,
        }
    }
}

struct ProgressInfo {
    percent: Option<f64>,
    speed: Option<f64>,
    eta: Option<u64>,
}

enum Message {
    Line(String),
    Meta {
        title: String,
        index: Option<u64>,
        count: Option<u64>,
    },
    Progress(ProgressInfo),
    PostProcess {
        name: String,
        status: String,
    },
    File(PathBuf),
    Done(Option<i32>),
}

#[derive(Clone)]
struct DownloadUi {
    download_button: Button,
    cancel_button: Button,
    progress: ProgressBar,
    progress_info: Label,
    status: Label,
    log_view: TextView,
    running: Rc<Cell<bool>>,
    cancelled: Rc<Cell<bool>>,
    child_pid: Rc<Cell<Option<u32>>>,
}

fn load_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_data(CSS);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn config_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env_home().map(|home| home.join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("ryuvid").join("settings.conf")
}

fn load_settings() -> Settings {
    match fs::read_to_string(config_path()) {
        Ok(content) => parse_settings(&content),
        Err(_) => Settings::default(),
    }
}

fn parse_settings(content: &str) -> Settings {
    let mut settings = Settings::default();

    for line in content.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();

        match key {
            "folder" if !value.is_empty() => settings.download_dir = value.to_string(),
            "mode" => {
                if let Some(mode) = Mode::parse(value) {
                    settings.mode = mode;
                }
            }
            "video_quality" if VIDEO_QUALITIES.iter().any(|q| q.key == value) => {
                settings.video_quality = value.to_string();
            }
            "video_container" if CONTAINERS.iter().any(|c| c.key == value) => {
                settings.video_container = value.to_string();
            }
            "audio_format" if AUDIO_FORMATS.iter().any(|f| f.key == value) => {
                settings.audio_format = value.to_string();
            }
            "playlist" => {
                if let Some(value) = parse_bool(value) {
                    settings.playlist = value;
                }
            }
            "connections" => {
                if let Ok(value) = value.parse::<u32>() {
                    settings.connections = value.clamp(1, 16);
                }
            }
            "speed_limit" => {
                if value.is_empty() {
                    settings.speed_limit = "0".to_string();
                } else if valid_speed_limit(value) {
                    settings.speed_limit = value.to_string();
                }
            }
            "max_tries" => {
                if let Ok(value) = value.parse::<u32>() {
                    settings.max_tries = value.min(50);
                }
            }
            "embed_metadata" => {
                if let Some(value) = parse_bool(value) {
                    settings.embed_metadata = value;
                }
            }
            "embed_thumbnail" => {
                if let Some(value) = parse_bool(value) {
                    settings.embed_thumbnail = value;
                }
            }
            _ => {}
        }
    }

    settings
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn settings_to_content(settings: &Settings) -> String {
    format!(
        "folder={}\nmode={}\nvideo_quality={}\nvideo_container={}\naudio_format={}\nplaylist={}\nconnections={}\nspeed_limit={}\nmax_tries={}\nembed_metadata={}\nembed_thumbnail={}\n",
        settings.download_dir,
        settings.mode.as_str(),
        settings.video_quality,
        settings.video_container,
        settings.audio_format,
        settings.playlist,
        settings.connections,
        settings.speed_limit,
        settings.max_tries,
        settings.embed_metadata,
        settings.embed_thumbnail,
    )
}

fn save_settings(settings: &Settings) -> Result<(), String> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| format!("Gagal bikin folder config: {err}"))?;
    }

    fs::write(&path, settings_to_content(settings))
        .map_err(|err| format!("Gagal nyimpen pengaturan: {err}"))
}

fn store_settings(settings: &Rc<RefCell<Settings>>, update: impl FnOnce(&mut Settings)) {
    let snapshot = {
        let mut current = settings.borrow_mut();
        update(&mut current);
        current.clone()
    };
    let _ = save_settings(&snapshot);
}

fn valid_speed_limit(value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() {
        return false;
    }

    let number = match value.chars().last() {
        Some(unit) if unit.is_ascii_alphabetic() => {
            if !matches!(unit, 'k' | 'K' | 'm' | 'M' | 'g' | 'G' | 't' | 'T') {
                return false;
            }
            &value[..value.len() - unit.len_utf8()]
        }
        _ => value,
    };

    if number.is_empty() {
        return false;
    }

    let mut parts = number.split('.');
    let whole = parts.next().unwrap_or("");
    let fraction = parts.next();
    if parts.next().is_some() {
        return false;
    }
    let whole_ok = !whole.is_empty() && whole.chars().all(|c| c.is_ascii_digit());
    let fraction_ok = fraction
        .map(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
        .unwrap_or(true);

    whole_ok && fraction_ok
}

fn default_download_dir() -> String {
    env_home()
        .map(|home| home.join("Downloads"))
        .unwrap_or_else(|| PathBuf::from("."))
        .display()
        .to_string()
}

fn env_home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

fn video_quality_index(key: &str) -> u32 {
    VIDEO_QUALITIES
        .iter()
        .position(|quality| quality.key == key)
        .unwrap_or(0) as u32
}

fn video_quality_by_key(key: &str) -> &'static VideoQuality {
    VIDEO_QUALITIES
        .iter()
        .find(|quality| quality.key == key)
        .unwrap_or(&VIDEO_QUALITIES[0])
}

fn audio_format_index(key: &str) -> u32 {
    AUDIO_FORMATS
        .iter()
        .position(|format| format.key == key)
        .unwrap_or(0) as u32
}

fn audio_preset_by_key(key: &str) -> &'static AudioPreset {
    AUDIO_FORMATS
        .iter()
        .find(|format| format.key == key)
        .unwrap_or(&AUDIO_FORMATS[0])
}

fn container_index(key: &str) -> u32 {
    CONTAINERS
        .iter()
        .position(|container| container.key == key)
        .unwrap_or(0) as u32
}

fn container_by_key(key: &str) -> &'static ContainerOption {
    CONTAINERS
        .iter()
        .find(|container| container.key == key)
        .unwrap_or(&CONTAINERS[0])
}

fn video_quality_labels() -> Vec<&'static str> {
    VIDEO_QUALITIES.iter().map(|quality| quality.label).collect()
}

fn audio_format_labels() -> Vec<&'static str> {
    AUDIO_FORMATS.iter().map(|format| format.label).collect()
}

fn container_labels() -> Vec<&'static str> {
    CONTAINERS.iter().map(|container| container.label).collect()
}

fn describe_selection(settings: &Settings) -> String {
    match settings.mode {
        Mode::Video => format!(
            "{} • {}",
            video_quality_by_key(&settings.video_quality).label,
            container_by_key(&settings.video_container).label
        ),
        Mode::Audio => audio_preset_by_key(&settings.audio_format).label.to_string(),
    }
}

fn normalize_url(input: &str) -> String {
    let trimmed = input.trim();
    let lower = trimmed.to_ascii_lowercase();
    let is_http = lower.starts_with("http://") || lower.starts_with("https://");
    let is_bare_youtube = lower.starts_with("youtube.com/")
        || lower.starts_with("www.youtube.com/")
        || lower.starts_with("m.youtube.com/")
        || lower.starts_with("music.youtube.com/")
        || lower.starts_with("youtu.be/");

    if is_http {
        trimmed.to_string()
    } else if is_bare_youtube {
        format!("https://{trimmed}")
    } else {
        trimmed.to_string()
    }
}

fn parse_number(value: &str) -> Option<f64> {
    value
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite())
}

fn parse_u64_field(value: &str) -> Option<u64> {
    value.trim().parse::<u64>().ok()
}

fn parse_percent(value: &str) -> Option<f64> {
    let cleaned = value.trim().trim_end_matches('%').trim();
    parse_number(cleaned).map(|percent| percent.clamp(0.0, 100.0))
}

fn parse_control_line(line: &str) -> Option<Message> {
    let mut parts = line.splitn(3, '|');
    if parts.next()? != "RYUVID" {
        return None;
    }
    let kind = parts.next()?;
    let rest = parts.next().unwrap_or("");

    match kind {
        "title" => {
            let fields: Vec<&str> = rest.splitn(3, '|').collect();
            if fields.len() < 3 {
                return None;
            }
            let title = fields[2].trim();
            let title = if title.is_empty() || title == "NA" {
                "Tanpa judul".to_string()
            } else {
                title.to_string()
            };
            Some(Message::Meta {
                title,
                index: parse_u64_field(fields[0]),
                count: parse_u64_field(fields[1]),
            })
        }
        "progress" => {
            let fields: Vec<&str> = rest.splitn(8, '|').collect();
            if fields.len() < 8 {
                return None;
            }
            let downloaded = parse_number(fields[1]);
            let total = parse_number(fields[2]).or_else(|| parse_number(fields[3]));
            let percent = parse_percent(fields[6]).or_else(|| match (downloaded, total) {
                (Some(downloaded), Some(total)) if total > 0.0 => {
                    Some((downloaded / total * 100.0).clamp(0.0, 100.0))
                }
                _ => None,
            });
            let speed = parse_number(fields[4]).filter(|speed| *speed > 0.0);
            let eta = parse_number(fields[5])
                .filter(|eta| *eta >= 0.0)
                .map(|eta| eta.round() as u64);

            Some(Message::Progress(ProgressInfo { percent, speed, eta }))
        }
        "pp" => {
            let mut fields = rest.splitn(2, '|');
            let name = fields.next()?.trim().to_string();
            let status = fields.next().unwrap_or("").trim().to_string();
            Some(Message::PostProcess { name, status })
        }
        "file" => {
            let path = rest.trim();
            if path.is_empty() || path == "NA" {
                None
            } else {
                Some(Message::File(PathBuf::from(path)))
            }
        }
        _ => None,
    }
}

fn format_speed(bytes_per_second: f64) -> String {
    if !bytes_per_second.is_finite() || bytes_per_second <= 0.0 {
        return String::new();
    }

    const UNITS: [&str; 5] = ["B/s", "KiB/s", "MiB/s", "GiB/s", "TiB/s"];
    let mut value = bytes_per_second;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }

    if unit == 0 {
        format!("{value:.0} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn format_eta(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let secs = seconds % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes:02}:{secs:02}")
    }
}

fn postprocess_label(name: &str) -> &str {
    match name {
        "ExtractAudio" => "Mengonversi audio",
        "Merger" => "Menggabungkan video & audio",
        "VideoRemuxer" | "VideoConvertor" => "Mengonversi video",
        "EmbedThumbnail" | "ThumbnailsConvertor" => "Menempelkan thumbnail",
        "FFmpegMetadata" | "Metadata" => "Menulis metadata",
        "MoveFiles" | "MoveFilesAfterDownload" => "Merapikan file",
        "FixupM4a" | "FixupM3u8" | "FixupStretched" | "FixupTimestamp" => {
            "Memperbaiki file"
        }
        "ModifyChapters" => "Memotong bagian video",
        other => other,
    }
}

fn is_noise_line(line: &str) -> bool {
    if line.starts_with("*** Download Progress Summary") {
        return true;
    }
    let trimmed = line.trim();
    !trimmed.is_empty() && trimmed.chars().all(|c| c == '=' || c == '-' || c == '+')
}

fn handle_segment(raw: &[u8], tx: &Sender<Message>) -> bool {
    let text = String::from_utf8_lossy(raw);
    let line = text.trim();
    if line.is_empty() {
        return true;
    }

    if line.starts_with("RYUVID|") {
        if let Some(message) = parse_control_line(line) {
            return tx.send(message).is_ok();
        }
        return true;
    }
    if is_noise_line(line) {
        return true;
    }
    tx.send(Message::Line(line.to_string())).is_ok()
}

fn spawn_reader<R: Read + Send + 'static>(
    mut reader: R,
    tx: Sender<Message>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut buf = [0u8; 2048];
        let mut current = Vec::new();

        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    for &byte in &buf[..n] {
                        if byte == b'\r' || byte == b'\n' {
                            if !current.is_empty() {
                                if !handle_segment(&current, &tx) {
                                    return;
                                }
                                current.clear();
                            }
                        } else {
                            current.push(byte);
                        }
                    }
                }
                Err(_) => break,
            }
        }

        if !current.is_empty() {
            let _ = handle_segment(&current, &tx);
        }
    })
}

fn build_command(url: &str, folder: &str, settings: &Settings) -> Command {
    let mut command = Command::new("yt-dlp");
    command
        .arg("--newline")
        .arg("--no-warnings")
        .arg("--color")
        .arg("never")
        .arg("--progress")
        .arg("--progress-delta")
        .arg("0.2")
        .arg("--no-simulate")
        .arg("--windows-filenames")
        .arg("-P")
        .arg(folder)
        .arg("-o")
        .arg("%(title)s [%(id)s].%(ext)s")
        .arg("--print")
        .arg("before_dl:RYUVID|title|%(playlist_index)s|%(playlist_count)s|%(title)s")
        .arg("--print")
        .arg("after_move:RYUVID|file|%(filepath)s")
        .arg("--progress-template")
        .arg(PROGRESS_TEMPLATE)
        .arg("--progress-template")
        .arg(POSTPROCESS_TEMPLATE)
        .arg("--concurrent-fragments")
        .arg(settings.connections.to_string())
        .arg("--retries")
        .arg(settings.max_tries.to_string())
        .arg("--fragment-retries")
        .arg(settings.max_tries.to_string());

    if settings.playlist {
        command.arg("--yes-playlist");
    } else {
        command.arg("--no-playlist");
    }

    let speed_limit = settings.speed_limit.trim();
    if !speed_limit.is_empty() && speed_limit != "0" {
        command.arg("--limit-rate").arg(speed_limit);
    }

    match settings.mode {
        Mode::Video => {
            let quality = video_quality_by_key(&settings.video_quality);
            let container = container_by_key(&settings.video_container);
            let selector = match (container.key, quality.height) {
                ("mp4", Some(height)) => format!(
                    "bv*[height<={height}][ext=mp4]+ba[ext=m4a]/bv*[height<={height}]+ba/b[height<={height}]/bv*+ba/b"
                ),
                ("mp4", None) => "bv*[ext=mp4]+ba[ext=m4a]/bv*+ba/b".to_string(),
                (_, Some(height)) => {
                    format!("bv*[height<={height}]+ba/b[height<={height}]/bv*+ba/b")
                }
                (_, None) => "bv*+ba/b".to_string(),
            };

            command
                .arg("-f")
                .arg(selector)
                .arg("--merge-output-format")
                .arg(container.key)
                .arg("--remux-video")
                .arg(container.key);
            if settings.embed_metadata {
                command.arg("--embed-metadata");
            }
        }
        Mode::Audio => {
            let preset = audio_preset_by_key(&settings.audio_format);
            command
                .arg("-f")
                .arg("ba/b")
                .arg("-x")
                .arg("--audio-format")
                .arg(preset.format)
                .arg("--audio-quality")
                .arg(preset.quality);

            if settings.embed_metadata {
                command.arg("--embed-metadata");
            }
            if settings.embed_thumbnail && matches!(preset.format, "mp3" | "m4a") {
                command.arg("--embed-thumbnail");
            }
        }
    }

    command.arg("--").arg(url);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

fn start_download(
    url: String,
    folder: String,
    settings: Settings,
    tx: Sender<Message>,
) -> Result<u32, std::io::Error> {
    let mut command = build_command(&url, &folder, &settings);
    command.process_group(0);

    let mut child = command.spawn()?;
    let pid = child.id();

    let stdout_handle = child
        .stdout
        .take()
        .map(|stdout| spawn_reader(stdout, tx.clone()));
    let stderr_handle = child
        .stderr
        .take()
        .map(|stderr| spawn_reader(stderr, tx.clone()));

    thread::spawn(move || {
        let code = child.wait().ok().and_then(|status| status.code());
        if let Some(handle) = stdout_handle {
            let _ = handle.join();
        }
        if let Some(handle) = stderr_handle {
            let _ = handle.join();
        }
        let _ = tx.send(Message::Done(code));
    });

    Ok(pid)
}

fn terminate_process_group(pid: u32) {
    if pid == 0 || pid > i32::MAX as u32 {
        return;
    }
    unsafe {
        libc::kill(-(pid as i32), libc::SIGTERM);
    }
}

fn log_scroll(log_view: &TextView, buffer: &TextBuffer) {
    let mut end = buffer.end_iter();
    log_view.scroll_to_iter(&mut end, 0.0, false, 0.0, 0.0);
}

fn append_log(buffer: &TextBuffer, line: &str) {
    let mut end = buffer.end_iter();
    buffer.insert(&mut end, &format!("{line}\n"));
}

fn set_status(label: &Label, text: &str) {
    label.set_text(text);
    label.set_tooltip_text(if text.is_empty() { None } else { Some(text) });
}

fn app_icon() -> Image {
    let bytes = gtk::glib::Bytes::from_static(include_bytes!("../assets/ryuvid.svg"));
    let image = match gtk::gdk::Texture::from_bytes(&bytes) {
        Ok(texture) => Image::from_paintable(Some(&texture)),
        Err(_) => Image::from_icon_name("ryuvid"),
    };
    image.set_pixel_size(40);
    image.set_valign(Align::Center);
    image
}

fn field_box(label_text: &str, widget: &impl IsA<gtk::Widget>) -> GtkBox {
    let container = GtkBox::new(Orientation::Vertical, 5);
    let label = Label::new(Some(label_text));
    label.add_css_class("field-label");
    label.set_halign(Align::Start);
    container.append(&label);
    container.append(widget);
    container
}

fn switch_row(title: &str, hint: &str, switch: &Switch) -> GtkBox {
    let row = GtkBox::new(Orientation::Horizontal, 12);
    let text = GtkBox::new(Orientation::Vertical, 2);
    text.set_hexpand(true);

    let title_label = Label::new(Some(title));
    title_label.add_css_class("row-title");
    title_label.set_halign(Align::Start);
    text.append(&title_label);

    let hint_label = Label::new(Some(hint));
    hint_label.add_css_class("hint-label");
    hint_label.set_halign(Align::Start);
    hint_label.set_xalign(0.0);
    hint_label.set_wrap(true);
    text.append(&hint_label);

    row.append(&text);
    switch.set_valign(Align::Center);
    row.append(switch);
    row
}

fn open_folder(path_text: &str) -> Result<(), String> {
    let trimmed = path_text.trim();
    if trimmed.is_empty() {
        return Err("Folder output masih kosong.".to_string());
    }

    let path = PathBuf::from(trimmed);
    fs::create_dir_all(&path).map_err(|err| format!("Gagal menyiapkan folder: {err}"))?;

    Command::new("xdg-open")
        .arg(&path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|err| format!("Gagal membuka folder: {err}"))?;

    Ok(())
}

fn open_settings_window(
    parent: &ApplicationWindow,
    settings: Rc<RefCell<Settings>>,
    main_folder_entry: Entry,
) {
    let current = settings.borrow().clone();

    let window = Window::builder()
        .title("Pengaturan • RyuVid")
        .transient_for(parent)
        .modal(true)
        .default_width(500)
        .default_height(520)
        .build();
    if let Some(app) = parent.application() {
        window.set_application(Some(&app));
    }

    let outer = GtkBox::new(Orientation::Vertical, 0);
    let scrolled = ScrolledWindow::new();
    scrolled.set_vexpand(true);
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);

    let root = GtkBox::new(Orientation::Vertical, 14);
    root.set_margin_top(20);
    root.set_margin_bottom(12);
    root.set_margin_start(20);
    root.set_margin_end(20);

    let title = Label::new(Some("Pengaturan"));
    title.add_css_class("settings-title");
    title.set_halign(Align::Start);
    root.append(&title);

    let folder_entry = Entry::new();
    folder_entry.set_text(&current.download_dir);
    folder_entry.set_hexpand(true);

    let folder_row = GtkBox::new(Orientation::Horizontal, 8);
    folder_row.append(&folder_entry);
    let browse_button = Button::with_label("Pilih...");
    browse_button.add_css_class("flat-secondary");
    folder_row.append(&browse_button);
    root.append(&field_box("Folder default", &folder_row));

    let network_row = GtkBox::new(Orientation::Horizontal, 10);

    let connections_adjustment =
        Adjustment::new(current.connections as f64, 1.0, 16.0, 1.0, 1.0, 0.0);
    let connections_spin = SpinButton::new(Some(&connections_adjustment), 1.0, 0);
    connections_spin.set_numeric(true);
    let connections_col = field_box("Koneksi paralel (1-16)", &connections_spin);
    connections_col.set_hexpand(true);
    network_row.append(&connections_col);

    let tries_adjustment = Adjustment::new(current.max_tries as f64, 0.0, 50.0, 1.0, 1.0, 0.0);
    let tries_spin = SpinButton::new(Some(&tries_adjustment), 1.0, 0);
    tries_spin.set_numeric(true);
    let tries_col = field_box("Maks percobaan ulang (0-50)", &tries_spin);
    tries_col.set_hexpand(true);
    network_row.append(&tries_col);
    root.append(&network_row);

    let speed_entry = Entry::new();
    speed_entry.set_text(&current.speed_limit);
    speed_entry.set_placeholder_text(Some("0 = tanpa batas, contoh: 2M"));
    root.append(&field_box("Batas kecepatan download", &speed_entry));

    let metadata_switch = Switch::new();
    metadata_switch.set_active(current.embed_metadata);
    root.append(&switch_row(
        "Sematkan metadata ke file",
        "Menulis judul, channel, dan info lain ke dalam file hasil download.",
        &metadata_switch,
    ));

    let thumbnail_switch = Switch::new();
    thumbnail_switch.set_active(current.embed_thumbnail);
    root.append(&switch_row(
        "Sematkan thumbnail (khusus MP3/M4A)",
        "Cover art diambil dari thumbnail video saat mode Audio memakai MP3 atau M4A.",
        &thumbnail_switch,
    ));

    let footer = GtkBox::new(Orientation::Horizontal, 8);
    let message = Label::new(None);
    message.add_css_class("error-label");
    message.set_halign(Align::Start);
    message.set_hexpand(true);
    message.set_wrap(true);
    footer.append(&message);

    let cancel_button = Button::with_label("Batal");
    cancel_button.add_css_class("flat-secondary");
    footer.append(&cancel_button);

    let save_button = Button::with_label("Simpan");
    save_button.add_css_class("primary");
    footer.append(&save_button);

    scrolled.set_child(Some(&root));
    outer.append(&scrolled);

    let footer_wrap = GtkBox::new(Orientation::Vertical, 0);
    footer_wrap.set_margin_top(8);
    footer_wrap.set_margin_bottom(18);
    footer_wrap.set_margin_start(20);
    footer_wrap.set_margin_end(20);
    footer_wrap.append(&footer);
    outer.append(&footer_wrap);

    window.set_child(Some(&outer));

    {
        let window = window.clone();
        let folder_entry = folder_entry.clone();
        browse_button.connect_clicked(move |_| {
            let dialog = FileDialog::builder()
                .title("Pilih folder default")
                .modal(true)
                .build();

            let current_folder = folder_entry.text().trim().to_string();
            if !current_folder.is_empty() {
                dialog.set_initial_folder(Some(&gtk::gio::File::for_path(&current_folder)));
            }

            let folder_entry = folder_entry.clone();
            dialog.select_folder(
                Some(&window),
                gtk::gio::Cancellable::NONE,
                move |result| {
                    if let Ok(file) = result {
                        if let Some(path) = file.path() {
                            folder_entry.set_text(&path.display().to_string());
                        }
                    }
                },
            );
        });
    }

    {
        let window = window.clone();
        cancel_button.connect_clicked(move |_| window.close());
    }

    {
        let window = window.clone();
        let settings = settings.clone();
        let main_folder_entry = main_folder_entry.clone();
        save_button.connect_clicked(move |_| {
            let folder = folder_entry.text().trim().to_string();
            let speed_limit = speed_entry.text().trim().to_string();

            if folder.is_empty() {
                message.set_text("Folder default tidak boleh kosong.");
                return;
            }

            let speed_limit = if speed_limit.is_empty() {
                "0".to_string()
            } else {
                speed_limit
            };
            if !valid_speed_limit(&speed_limit) {
                message.set_text("Batas kecepatan tidak valid. Contoh: 500K, 2M, atau 0.");
                return;
            }

            let mut new_settings = settings.borrow().clone();
            new_settings.download_dir = folder;
            new_settings.connections = connections_spin.value() as u32;
            new_settings.speed_limit = speed_limit;
            new_settings.max_tries = tries_spin.value() as u32;
            new_settings.embed_metadata = metadata_switch.is_active();
            new_settings.embed_thumbnail = thumbnail_switch.is_active();

            match save_settings(&new_settings) {
                Ok(()) => {
                    main_folder_entry.set_text(&new_settings.download_dir);
                    *settings.borrow_mut() = new_settings;
                    window.close();
                }
                Err(err) => message.set_text(&err),
            }
        });
    }

    window.present();
}

fn apply_mode_ui(
    mode: Mode,
    format_label: &Label,
    format_dropdown: &DropDown,
    container_col: &GtkBox,
    settings: &Rc<RefCell<Settings>>,
) {
    let current = settings.borrow().clone();
    match mode {
        Mode::Video => {
            format_label.set_text("Kualitas video");
            let labels = video_quality_labels();
            format_dropdown.set_model(Some(&StringList::new(&labels)));
            format_dropdown.set_selected(video_quality_index(&current.video_quality));
            container_col.set_visible(true);
        }
        Mode::Audio => {
            format_label.set_text("Format audio");
            let labels = audio_format_labels();
            format_dropdown.set_model(Some(&StringList::new(&labels)));
            format_dropdown.set_selected(audio_format_index(&current.audio_format));
            container_col.set_visible(false);
        }
    }
}

fn build_ui(
    app: &Application,
    settings: Rc<RefCell<Settings>>,
    initial_url: Option<String>,
    open_settings: bool,
) {
    let initial = settings.borrow().clone();

    let window = ApplicationWindow::builder()
        .application(app)
        .title("RyuVid")
        .default_width(720)
        .default_height(640)
        .build();

    let root = GtkBox::new(Orientation::Vertical, 12);
    root.set_margin_top(22);
    root.set_margin_bottom(22);
    root.set_margin_start(22);
    root.set_margin_end(22);

    let header = GtkBox::new(Orientation::Horizontal, 12);
    let icon = app_icon();
    header.append(&icon);

    let title_box = GtkBox::new(Orientation::Vertical, 0);
    title_box.set_valign(Align::Center);
    let title = Label::new(Some("RyuVid"));
    title.add_css_class("app-title");
    title.set_halign(Align::Start);
    title_box.append(&title);
    let subtitle = Label::new(Some("Downloader YouTube cepat berbasis yt-dlp"));
    subtitle.add_css_class("app-subtitle");
    subtitle.set_halign(Align::Start);
    title_box.append(&subtitle);
    header.append(&title_box);

    let spacer = GtkBox::new(Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    header.append(&spacer);

    let open_folder_button = Button::with_label("Buka folder");
    open_folder_button.add_css_class("flat-secondary");
    open_folder_button.set_valign(Align::Center);
    header.append(&open_folder_button);

    let settings_button = Button::with_label("Pengaturan");
    settings_button.add_css_class("flat-secondary");
    settings_button.set_valign(Align::Center);
    header.append(&settings_button);
    root.append(&header);

    let url_entry = Entry::new();
    url_entry.set_placeholder_text(Some("https://www.youtube.com/watch?v=..."));
    url_entry.set_hexpand(true);
    if let Some(url) = initial_url {
        url_entry.set_text(&url);
    }
    root.append(&field_box("URL YouTube", &url_entry));

    let options_row = GtkBox::new(Orientation::Horizontal, 10);

    let mode_col = GtkBox::new(Orientation::Vertical, 5);
    let mode_label = Label::new(Some("Mode"));
    mode_label.add_css_class("field-label");
    mode_label.set_halign(Align::Start);
    mode_col.append(&mode_label);

    let mode_buttons = GtkBox::new(Orientation::Horizontal, 6);
    let video_button = ToggleButton::with_label("Video");
    video_button.add_css_class("mode-btn");
    let audio_button = ToggleButton::with_label("Audio");
    audio_button.add_css_class("mode-btn");
    audio_button.set_group(Some(&video_button));
    video_button.set_active(initial.mode == Mode::Video);
    audio_button.set_active(initial.mode == Mode::Audio);
    mode_buttons.append(&video_button);
    mode_buttons.append(&audio_button);
    mode_col.append(&mode_buttons);
    options_row.append(&mode_col);

    let format_col = GtkBox::new(Orientation::Vertical, 5);
    format_col.set_hexpand(true);
    let format_label = Label::new(Some(if initial.mode == Mode::Video {
        "Kualitas video"
    } else {
        "Format audio"
    }));
    format_label.add_css_class("field-label");
    format_label.set_halign(Align::Start);
    format_col.append(&format_label);

    let initial_format_labels = if initial.mode == Mode::Video {
        video_quality_labels()
    } else {
        audio_format_labels()
    };
    let format_dropdown = DropDown::from_strings(&initial_format_labels);
    format_dropdown.set_hexpand(true);
    format_dropdown.set_selected(if initial.mode == Mode::Video {
        video_quality_index(&initial.video_quality)
    } else {
        audio_format_index(&initial.audio_format)
    });
    format_col.append(&format_dropdown);
    options_row.append(&format_col);

    let container_col = GtkBox::new(Orientation::Vertical, 5);
    container_col.set_size_request(200, -1);
    container_col.set_visible(initial.mode == Mode::Video);
    let container_label = Label::new(Some("Container"));
    container_label.add_css_class("field-label");
    container_label.set_halign(Align::Start);
    container_col.append(&container_label);

    let initial_container_labels = container_labels();
    let container_dropdown = DropDown::from_strings(&initial_container_labels);
    container_dropdown.set_selected(container_index(&initial.video_container));
    container_col.append(&container_dropdown);
    options_row.append(&container_col);
    root.append(&options_row);

    let folder_label = Label::new(Some("Folder output"));
    folder_label.add_css_class("field-label");
    folder_label.set_halign(Align::Start);
    root.append(&folder_label);

    let folder_row = GtkBox::new(Orientation::Horizontal, 8);
    let folder_entry = Entry::new();
    folder_entry.set_text(&initial.download_dir);
    folder_entry.set_hexpand(true);
    folder_row.append(&folder_entry);

    let browse_button = Button::with_label("Pilih...");
    browse_button.add_css_class("flat-secondary");
    folder_row.append(&browse_button);
    root.append(&folder_row);

    let playlist_row = GtkBox::new(Orientation::Horizontal, 12);
    let playlist_text = GtkBox::new(Orientation::Vertical, 2);
    playlist_text.set_hexpand(true);
    let playlist_title = Label::new(Some("Unduh seluruh playlist"));
    playlist_title.add_css_class("row-title");
    playlist_title.set_halign(Align::Start);
    playlist_text.append(&playlist_title);
    let playlist_hint = Label::new(Some(
        "Kalau URL berisi daftar putar, semua video ikut diunduh. Default: hanya video yang dibuka.",
    ));
    playlist_hint.add_css_class("hint-label");
    playlist_hint.set_halign(Align::Start);
    playlist_hint.set_xalign(0.0);
    playlist_hint.set_wrap(true);
    playlist_text.append(&playlist_hint);
    playlist_row.append(&playlist_text);

    let playlist_switch = Switch::new();
    playlist_switch.set_active(initial.playlist);
    playlist_switch.set_valign(Align::Center);
    playlist_row.append(&playlist_switch);
    root.append(&playlist_row);

    let actions = GtkBox::new(Orientation::Horizontal, 8);
    let download_button = Button::with_label("Download");
    download_button.add_css_class("primary");
    download_button.set_hexpand(true);
    actions.append(&download_button);

    let cancel_button = Button::with_label("Batal");
    cancel_button.add_css_class("danger");
    cancel_button.set_visible(false);
    actions.append(&cancel_button);
    root.append(&actions);

    let progress = ProgressBar::new();
    progress.set_show_text(false);
    progress.set_fraction(0.0);
    root.append(&progress);

    let status_row = GtkBox::new(Orientation::Horizontal, 12);
    let status = Label::new(Some("Siap."));
    status.add_css_class("status-label");
    status.set_halign(Align::Start);
    status.set_xalign(0.0);
    status.set_hexpand(true);
    status.set_ellipsize(gtk::pango::EllipsizeMode::End);
    status.set_width_chars(10);
    status_row.append(&status);

    let progress_info = Label::new(None);
    progress_info.add_css_class("status-label");
    progress_info.set_halign(Align::End);
    progress_info.set_xalign(1.0);
    status_row.append(&progress_info);
    root.append(&status_row);

    let log_view = TextView::new();
    log_view.set_editable(false);
    log_view.set_cursor_visible(false);
    log_view.set_monospace(true);
    log_view.set_wrap_mode(gtk::WrapMode::WordChar);
    log_view.set_left_margin(12);
    log_view.set_right_margin(12);
    log_view.set_top_margin(10);
    log_view.set_bottom_margin(10);

    let scrolled = ScrolledWindow::new();
    scrolled.add_css_class("log-panel");
    scrolled.set_vexpand(true);
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scrolled.set_child(Some(&log_view));
    root.append(&scrolled);

    window.set_child(Some(&root));

    let ui = DownloadUi {
        download_button: download_button.clone(),
        cancel_button: cancel_button.clone(),
        progress: progress.clone(),
        progress_info: progress_info.clone(),
        status: status.clone(),
        log_view: log_view.clone(),
        running: Rc::new(Cell::new(false)),
        cancelled: Rc::new(Cell::new(false)),
        child_pid: Rc::new(Cell::new(None)),
    };

    {
        let window = window.clone();
        let folder_entry = folder_entry.clone();
        browse_button.connect_clicked(move |_| {
            let dialog = FileDialog::builder()
                .title("Pilih folder output")
                .modal(true)
                .build();

            if !folder_entry.text().trim().is_empty() {
                let current = PathBuf::from(folder_entry.text().trim());
                dialog.set_initial_folder(Some(&gtk::gio::File::for_path(&current)));
            }

            let folder_entry = folder_entry.clone();
            dialog.select_folder(
                Some(&window),
                gtk::gio::Cancellable::NONE,
                move |result| {
                    if let Ok(file) = result {
                        if let Some(path) = file.path() {
                            folder_entry.set_text(&path.display().to_string());
                        }
                    }
                },
            );
        });
    }

    {
        let window = window.clone();
        let settings = settings.clone();
        let folder_entry = folder_entry.clone();
        settings_button.connect_clicked(move |_| {
            open_settings_window(&window, settings.clone(), folder_entry.clone());
        });
    }

    {
        let folder_entry = folder_entry.clone();
        let status = status.clone();
        open_folder_button.connect_clicked(move |_| {
            if let Err(err) = open_folder(&folder_entry.text()) {
                set_status(&status, &err);
            }
        });
    }

    {
        let settings = settings.clone();
        let format_label = format_label.clone();
        let format_dropdown = format_dropdown.clone();
        let container_col = container_col.clone();
        video_button.connect_toggled(move |button| {
            if !button.is_active() {
                return;
            }
            apply_mode_ui(
                Mode::Video,
                &format_label,
                &format_dropdown,
                &container_col,
                &settings,
            );
            store_settings(&settings, |settings| settings.mode = Mode::Video);
        });
    }

    {
        let settings = settings.clone();
        let format_label = format_label.clone();
        let format_dropdown = format_dropdown.clone();
        let container_col = container_col.clone();
        audio_button.connect_toggled(move |button| {
            if !button.is_active() {
                return;
            }
            apply_mode_ui(
                Mode::Audio,
                &format_label,
                &format_dropdown,
                &container_col,
                &settings,
            );
            store_settings(&settings, |settings| settings.mode = Mode::Audio);
        });
    }

    {
        let settings = settings.clone();
        let video_button = video_button.clone();
        format_dropdown.connect_selected_notify(move |dropdown| {
            let index = dropdown.selected() as usize;
            if video_button.is_active() {
                if let Some(quality) = VIDEO_QUALITIES.get(index) {
                    let key = quality.key;
                    store_settings(&settings, |settings| {
                        settings.video_quality = key.to_string();
                    });
                }
            } else if let Some(format) = AUDIO_FORMATS.get(index) {
                let key = format.key;
                store_settings(&settings, |settings| {
                    settings.audio_format = key.to_string();
                });
            }
        });
    }

    {
        let settings = settings.clone();
        container_dropdown.connect_selected_notify(move |dropdown| {
            if let Some(container) = CONTAINERS.get(dropdown.selected() as usize) {
                let key = container.key;
                store_settings(&settings, |settings| {
                    settings.video_container = key.to_string();
                });
            }
        });
    }

    {
        let settings = settings.clone();
        playlist_switch.connect_active_notify(move |switch| {
            let value = switch.is_active();
            store_settings(&settings, |settings| settings.playlist = value);
        });
    }

    {
        let button_for_enter = download_button.clone();
        url_entry.connect_activate(move |_| button_for_enter.emit_clicked());
    }

    {
        let ui = ui.clone();
        ui.cancel_button.clone().connect_clicked(move |_| {
            if !ui.running.get() || ui.cancelled.get() {
                return;
            }
            ui.cancelled.set(true);
            ui.cancel_button.set_sensitive(false);
            set_status(&ui.status, "Membatalkan...");
            if let Some(pid) = ui.child_pid.get() {
                terminate_process_group(pid);
            }
        });
    }

    {
        let download_button = download_button.clone();
        let ui = ui.clone();
        let url_entry = url_entry.clone();
        let folder_entry = folder_entry.clone();
        let settings = settings.clone();

        download_button.connect_clicked(move |_| {
            if ui.running.get() {
                return;
            }

            let url = normalize_url(&url_entry.text());
            if url.is_empty() {
                set_status(&ui.status, "URL masih kosong.");
                url_entry.grab_focus();
                return;
            }
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                set_status(&ui.status, "URL harus diawali http:// atau https://.");
                url_entry.grab_focus();
                return;
            }
            if url_entry.text().trim() != url {
                url_entry.set_text(&url);
            }

            let folder = folder_entry.text().trim().to_string();
            if folder.is_empty() {
                set_status(&ui.status, "Folder output masih kosong.");
                folder_entry.grab_focus();
                return;
            }
            if let Err(err) = fs::create_dir_all(&folder) {
                set_status(&ui.status, &format!("Gagal bikin folder output: {err}"));
                return;
            }

            let buffer = ui.log_view.buffer();
            buffer.set_text("");
            append_log(&buffer, &format!("Mulai download: {url}"));
            append_log(
                &buffer,
                &format!("Pilihan: {}", describe_selection(&settings.borrow())),
            );
            ui.progress.set_fraction(-1.0);
            ui.progress_info.set_text("");

            let (sender, receiver) = mpsc::channel::<Message>();
            let current_settings = settings.borrow().clone();

            match start_download(url, folder, current_settings, sender) {
                Ok(pid) => {
                    ui.running.set(true);
                    ui.cancelled.set(false);
                    ui.child_pid.set(Some(pid));
                    ui.download_button.set_sensitive(false);
                    ui.cancel_button.set_sensitive(true);
                    ui.cancel_button.set_visible(true);
                    ui.progress.set_pulse_step(0.08);
                    ui.progress.pulse();
                    set_status(&ui.status, "Mengambil info video...");

                    let receiver = Rc::new(RefCell::new(receiver));
                    poll_messages(receiver, ui.clone(), buffer);
                }
                Err(err) => {
                    let message = if err.kind() == std::io::ErrorKind::NotFound {
                        "yt-dlp tidak ditemukan. Install dulu: sudo pacman -S yt-dlp ffmpeg"
                            .to_string()
                    } else {
                        format!("Gagal menjalankan yt-dlp: {err}")
                    };
                    append_log(&buffer, &format!("error: {message}"));
                    set_status(&ui.status, &message);
                }
            }
        });
    }

    {
        let ui = ui.clone();
        window.connect_close_request(move |_| {
            if ui.running.get() {
                if let Some(pid) = ui.child_pid.get() {
                    terminate_process_group(pid);
                }
            }
            gtk::glib::Propagation::Proceed
        });
    }

    window.present();
    url_entry.grab_focus();

    if open_settings {
        open_settings_window(&window, settings.clone(), folder_entry.clone());
    }
}

fn poll_messages(receiver: Rc<RefCell<Receiver<Message>>>, ui: DownloadUi, buffer: TextBuffer) {
    let mut has_progress = false;
    let mut has_meta = false;
    let mut files_count: u32 = 0;
    let mut last_file: Option<PathBuf> = None;

    gtk::glib::timeout_add_local(Duration::from_millis(100), move || {
        let mut finished = false;
        let mut done_code: Option<Option<i32>> = None;

        loop {
            let message = match receiver.borrow().try_recv() {
                Ok(message) => message,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    finished = true;
                    break;
                }
            };

            match message {
                Message::Line(line) => {
                    append_log(&buffer, &line);
                    log_scroll(&ui.log_view, &buffer);
                }
                Message::Meta {
                    title,
                    index,
                    count,
                } => {
                    has_meta = true;
                    has_progress = false;
                    ui.progress.set_fraction(-1.0);
                    ui.progress_info.set_text("");

                    let (log_line, status_line) = match (index, count) {
                        (Some(item), Some(total)) => (
                            format!("Video {item}/{total}: {title}"),
                            format!("Mengunduh {item}/{total} • {title}"),
                        ),
                        (Some(item), None) => (
                            format!("Video #{item}: {title}"),
                            format!("Mengunduh #{item} • {title}"),
                        ),
                        _ => (
                            format!("Judul: {title}"),
                            format!("Mengunduh • {title}"),
                        ),
                    };
                    append_log(&buffer, &log_line);
                    log_scroll(&ui.log_view, &buffer);
                    set_status(&ui.status, &status_line);
                }
                Message::Progress(info) => {
                    let mut parts: Vec<String> = Vec::new();
                    if let Some(percent) = info.percent {
                        let clamped = percent.clamp(0.0, 100.0);
                        ui.progress.set_fraction(clamped / 100.0);
                        has_progress = true;
                        parts.push(format!("{}%", clamped.round() as u32));
                    } else {
                        ui.progress.set_fraction(-1.0);
                        has_progress = false;
                    }

                    if let Some(speed) = info.speed {
                        let formatted = format_speed(speed);
                        if !formatted.is_empty() {
                            parts.push(formatted);
                        }
                    }
                    if let Some(eta) = info.eta {
                        parts.push(format!("ETA {}", format_eta(eta)));
                    }
                    ui.progress_info.set_text(&parts.join("  •  "));

                    if !has_meta {
                        set_status(
                            &ui.status,
                            if info.percent.is_some() {
                                "Mengunduh..."
                            } else {
                                "Mengambil info video..."
                            },
                        );
                    }
                }
                Message::PostProcess { name, status } => {
                    if status == "started" {
                        has_progress = false;
                        ui.progress.set_fraction(-1.0);
                        ui.progress_info.set_text("");
                        set_status(&ui.status, &format!("{}...", postprocess_label(&name)));
                    }
                }
                Message::File(path) => {
                    files_count += 1;
                    append_log(&buffer, &format!("Tersimpan: {}", path.display()));
                    log_scroll(&ui.log_view, &buffer);
                    last_file = Some(path);
                }
                Message::Done(code) => {
                    done_code = Some(code);
                }
            }
        }

        if let Some(code) = done_code {
            finished = true;
            ui.running.set(false);
            ui.child_pid.set(None);
            ui.download_button.set_sensitive(true);
            ui.cancel_button.set_visible(false);
            ui.cancel_button.set_sensitive(true);
            let was_cancelled = ui.cancelled.replace(false);

            match code {
                Some(0) => {
                    ui.progress.set_fraction(1.0);
                    ui.progress_info.set_text("100%");
                    let summary = if files_count > 1 {
                        format!("Selesai • {files_count} file diunduh.")
                    } else if let Some(name) = last_file
                        .as_ref()
                        .and_then(|path| path.file_name())
                        .and_then(|name| name.to_str())
                    {
                        format!("Selesai • {name}")
                    } else {
                        "Selesai.".to_string()
                    };
                    set_status(&ui.status, &summary);
                    append_log(&buffer, "Download selesai.");
                }
                Some(exit_code) if was_cancelled => {
                    ui.progress.set_fraction(0.0);
                    ui.progress_info.set_text("");
                    set_status(&ui.status, "Dibatalkan.");
                    append_log(&buffer, "Download dibatalkan.");
                    let _ = exit_code;
                }
                Some(exit_code) => {
                    ui.progress.set_fraction(0.0);
                    ui.progress_info.set_text("");
                    set_status(&ui.status, &format!("Gagal (exit code {exit_code})."));
                    append_log(&buffer, &format!("Download gagal (exit code {exit_code})."));
                }
                None => {
                    ui.progress.set_fraction(0.0);
                    ui.progress_info.set_text("");
                    if was_cancelled {
                        set_status(&ui.status, "Dibatalkan.");
                        append_log(&buffer, "Download dibatalkan.");
                    } else {
                        set_status(&ui.status, "Proses dihentikan.");
                        append_log(&buffer, "Proses dihentikan.");
                    }
                }
            }
            log_scroll(&ui.log_view, &buffer);
        } else if !finished {
            if !has_progress {
                ui.progress.pulse();
            }
        } else {
            ui.running.set(false);
            ui.child_pid.set(None);
            ui.cancelled.set(false);
            ui.download_button.set_sensitive(true);
            ui.cancel_button.set_visible(false);
            ui.cancel_button.set_sensitive(true);
            ui.progress.set_fraction(0.0);
            ui.progress_info.set_text("");
            set_status(&ui.status, "Proses dihentikan.");
            append_log(&buffer, "Proses dihentikan.");
        }

        if finished {
            gtk::glib::ControlFlow::Break
        } else {
            gtk::glib::ControlFlow::Continue
        }
    });
}

fn print_help() {
    println!(
        "RyuVid {VERSION}\n\
         Downloader video YouTube berbasis GUI GTK4 + yt-dlp.\n\
         \n\
         Pemakaian:\n\
         \x20 ryuvid [URL] [--settings]\n\
         \n\
         Opsi:\n\
         \x20 URL            Langsung isi kolom URL (opsional)\n\
         \x20 --settings     Buka jendela pengaturan saat mulai\n\
         \x20 -h, --help     Tampilkan bantuan ini\n\
         \x20 -V, --version  Tampilkan versi\n\
         \n\
         Kebutuhan: yt-dlp dan ffmpeg (ffmpeg buat merge/konversi audio)."
    );
}

fn main() {
    let mut initial_url = None;
    let mut open_settings = false;

    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                return;
            }
            "-V" | "--version" => {
                println!("ryuvid {VERSION}");
                return;
            }
            "--settings" => open_settings = true,
            _ if arg.starts_with('-') => {
                eprintln!("Opsi tidak dikenal: {arg}");
                eprintln!("Coba 'ryuvid --help'.");
                std::process::exit(2);
            }
            _ => {
                if initial_url.is_none() {
                    initial_url = Some(arg);
                }
            }
        }
    }

    let app = Application::builder().application_id(APP_ID).build();
    let settings = Rc::new(RefCell::new(load_settings()));
    app.connect_activate(move |app| {
        load_css();
        build_ui(app, settings.clone(), initial_url.clone(), open_settings);
    });
    app.run_with_args::<&str>(&["ryuvid"]);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_settings() -> Settings {
        Settings {
            download_dir: "/tmp".to_string(),
            ..Settings::default()
        }
    }

    fn args_of(command: &Command) -> Vec<String> {
        command
            .get_args()
            .map(|arg| arg.to_string_lossy().to_string())
            .collect()
    }

    fn arg_value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
        args.iter()
            .position(|arg| arg == flag)
            .and_then(|index| args.get(index + 1))
            .map(String::as_str)
    }

    #[test]
    fn parse_progress_line() {
        let line = "RYUVID|progress|downloading|52428800|104857600|NA|5242880.0|10| 50.0%|Judul | Keren";
        let Some(Message::Progress(info)) = parse_control_line(line) else {
            panic!("progress line harus ke-parse");
        };
        assert_eq!(info.percent, Some(50.0));
        assert_eq!(info.speed, Some(5_242_880.0));
        assert_eq!(info.eta, Some(10));
    }

    #[test]
    fn parse_progress_falls_back_to_bytes() {
        let line = "RYUVID|progress|downloading|256|1024|NA|NA|NA|NA|Judul";
        let Some(Message::Progress(info)) = parse_control_line(line) else {
            panic!("progress line harus ke-parse");
        };
        assert_eq!(info.percent, Some(25.0));
        assert_eq!(info.speed, None);
        assert_eq!(info.eta, None);
    }

    #[test]
    fn parse_title_with_pipe_and_playlist_index() {
        let line = "RYUVID|title|2|5|Video | dengan pipa";
        let Some(Message::Meta {
            title,
            index,
            count,
        }) = parse_control_line(line)
        else {
            panic!("title line harus ke-parse");
        };
        assert_eq!(title, "Video | dengan pipa");
        assert_eq!(index, Some(2));
        assert_eq!(count, Some(5));
    }

    #[test]
    fn parse_single_title_has_no_playlist_index() {
        let Some(Message::Meta {
            title,
            index,
            count,
        }) = parse_control_line("RYUVID|title|NA|NA|Me at the zoo")
        else {
            panic!("title line harus ke-parse");
        };
        assert_eq!(title, "Me at the zoo");
        assert_eq!(index, None);
        assert_eq!(count, None);
    }

    #[test]
    fn parse_file_line() {
        let Some(Message::File(path)) =
            parse_control_line("RYUVID|file|/home/topi/Downloads/Video [abc] | final.mp4")
        else {
            panic!("file line harus ke-parse");
        };
        assert_eq!(
            path,
            PathBuf::from("/home/topi/Downloads/Video [abc] | final.mp4")
        );
    }

    #[test]
    fn parse_postprocess_line() {
        let Some(Message::PostProcess { name, status }) =
            parse_control_line("RYUVID|pp|ExtractAudio|started")
        else {
            panic!("pp line harus ke-parse");
        };
        assert_eq!(name, "ExtractAudio");
        assert_eq!(status, "started");
    }

    #[test]
    fn format_helpers() {
        assert_eq!(format_speed(1024.0 * 1024.0 * 1.5), "1.5 MiB/s");
        assert_eq!(format_speed(512.0), "512 B/s");
        assert_eq!(format_eta(65), "01:05");
        assert_eq!(format_eta(3661), "1:01:01");
    }

    #[test]
    fn normalize_bare_youtube_urls() {
        assert_eq!(
            normalize_url("youtu.be/jNQXAC9IVRw"),
            "https://youtu.be/jNQXAC9IVRw"
        );
        assert_eq!(
            normalize_url("  https://www.youtube.com/watch?v=jNQXAC9IVRw  "),
            "https://www.youtube.com/watch?v=jNQXAC9IVRw"
        );
        assert_eq!(normalize_url("bukan url"), "bukan url");
    }

    #[test]
    fn speed_limit_validation() {
        for valid in ["0", "500", "500K", "4.2M", "1g", "2T"] {
            assert!(valid_speed_limit(valid), "{valid} harus valid");
        }
        for invalid in ["", "M", "2MB", "1.2.3M", "abc", "-2M"] {
            assert!(!valid_speed_limit(invalid), "{invalid} harus invalid");
        }
    }

    #[test]
    fn settings_round_trip() {
        let mut settings = test_settings();
        settings.mode = Mode::Audio;
        settings.audio_format = "opus".to_string();
        settings.playlist = true;
        settings.connections = 8;
        settings.speed_limit = "2M".to_string();
        settings.embed_thumbnail = false;

        let parsed = parse_settings(&settings_to_content(&settings));
        assert_eq!(parsed.download_dir, settings.download_dir);
        assert_eq!(parsed.mode, Mode::Audio);
        assert_eq!(parsed.audio_format, "opus");
        assert!(parsed.playlist);
        assert_eq!(parsed.connections, 8);
        assert_eq!(parsed.speed_limit, "2M");
        assert!(!parsed.embed_thumbnail);
    }

    #[test]
    fn parse_settings_clamps_and_ignores_invalid() {
        let parsed = parse_settings(
            "folder=/data\nmode=audio\nvideo_quality=9999\nconnections=99\nspeed_limit=ngawur\nmax_tries=200\n",
        );
        assert_eq!(parsed.download_dir, "/data");
        assert_eq!(parsed.mode, Mode::Audio);
        assert_eq!(parsed.video_quality, "1080");
        assert_eq!(parsed.connections, 16);
        assert_eq!(parsed.speed_limit, "0");
        assert_eq!(parsed.max_tries, 50);
    }

    #[test]
    fn video_command_defaults() {
        let mut settings = test_settings();
        settings.video_quality = "1080".to_string();
        let command = build_command("https://youtu.be/abc", "/tmp/out", &settings);
        let args = args_of(&command);

        assert_eq!(command.get_program(), "yt-dlp");
        assert_eq!(arg_value(&args, "-P"), Some("/tmp/out"));
        assert_eq!(arg_value(&args, "--merge-output-format"), Some("mp4"));
        assert_eq!(arg_value(&args, "--remux-video"), Some("mp4"));
        assert_eq!(arg_value(&args, "--concurrent-fragments"), Some("4"));
        assert!(arg_value(&args, "-f")
            .unwrap_or("")
            .contains("height<=1080"));
        assert!(args.contains(&"--no-playlist".to_string()));
        assert!(!args.contains(&"--yes-playlist".to_string()));
        assert!(args.contains(&"--embed-metadata".to_string()));
        assert!(!args.iter().any(|arg| arg == "--limit-rate"));
        assert_eq!(args.last().map(String::as_str), Some("https://youtu.be/abc"));
        assert!(args.contains(&PROGRESS_TEMPLATE.to_string()));
    }

    #[test]
    fn video_command_playlist_and_speed_limit() {
        let mut settings = test_settings();
        settings.playlist = true;
        settings.speed_limit = "2M".to_string();
        settings.video_quality = "best".to_string();
        settings.video_container = "mkv".to_string();
        let args = args_of(&build_command("https://youtu.be/abc", "/tmp", &settings));

        assert!(args.contains(&"--yes-playlist".to_string()));
        assert_eq!(arg_value(&args, "--limit-rate"), Some("2M"));
        assert_eq!(arg_value(&args, "-f"), Some("bv*+ba/b"));
        assert_eq!(arg_value(&args, "--merge-output-format"), Some("mkv"));
    }

    #[test]
    fn audio_command_mp3_embeds_thumbnail() {
        let mut settings = test_settings();
        settings.mode = Mode::Audio;
        settings.audio_format = "mp3_best".to_string();
        let args = args_of(&build_command("https://youtu.be/abc", "/tmp", &settings));

        assert_eq!(arg_value(&args, "-f"), Some("ba/b"));
        assert_eq!(arg_value(&args, "--audio-format"), Some("mp3"));
        assert_eq!(arg_value(&args, "--audio-quality"), Some("0"));
        assert!(args.contains(&"--embed-thumbnail".to_string()));
        assert!(args.contains(&"--embed-metadata".to_string()));
        assert!(!args.contains(&"--merge-output-format".to_string()));
    }

    #[test]
    fn audio_command_opus_skips_unsupported_thumbnail() {
        let mut settings = test_settings();
        settings.mode = Mode::Audio;
        settings.audio_format = "opus".to_string();
        let args = args_of(&build_command("https://youtu.be/abc", "/tmp", &settings));

        assert_eq!(arg_value(&args, "--audio-format"), Some("opus"));
        assert!(!args.contains(&"--embed-thumbnail".to_string()));
    }
}
