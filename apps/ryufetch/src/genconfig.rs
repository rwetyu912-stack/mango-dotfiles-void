use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;

use crate::cli::display_module_name;
use crate::config::{self, expand_tilde};
use crate::modules::MODULES;

const RESET: &str = "\x1b[0m";
const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const CYAN: &str = "\x1b[36m";
const GREEN: &str = "\x1b[32m";
const YELLOW: &str = "\x1b[33m";

pub enum Outcome {
    Saved(PathBuf),
    Cancelled,
}

pub fn run(path: Option<&str>) -> Result<Outcome, String> {
    let target = match path {
        Some(p) => expand_tilde(p),
        None => config::default_config_path(),
    };
    let mut app = App::new(target);
    let _guard = TerminalGuard::enter()?;
    app.event_loop()
}

struct App {
    target: PathBuf,
    focus: Focus,
    logo_auto: bool,
    minimal: bool,
    selected: Vec<bool>,
    cursor: usize,
    cols: usize,
    scroll_row: usize,
    overwrite_armed: bool,
    status: Option<(String, bool)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Focus {
    Logo,
    Output,
    Modules,
}

enum Key {
    Up,
    Down,
    Left,
    Right,
    Tab,
    BackTab,
    PageUp,
    PageDown,
    Space,
    Save,
    Quit,
    Char(char),
    Unknown,
}

impl App {
    fn new(target: PathBuf) -> Self {
        let defaults: Vec<String> = config::DEFAULT_MODULES
            .iter()
            .map(|m| (*m).to_string())
            .collect();
        let selected: Vec<bool> = MODULES
            .iter()
            .map(|info| defaults.iter().any(|name| name == info.name))
            .collect();
        Self {
            target,
            focus: Focus::Logo,
            logo_auto: true,
            minimal: true,
            selected,
            cursor: 0,
            cols: 4,
            scroll_row: 0,
            overwrite_armed: false,
            status: None,
        }
    }

    fn event_loop(&mut self) -> Result<Outcome, String> {
        loop {
            self.draw().map_err(|e| format!("gagal render TUI: {e}"))?;
            let key = read_key().map_err(|e| format!("gagal baca input terminal: {e}"))?;
            if !matches!(key, Key::Save) {
                self.overwrite_armed = false;
                self.status = None;
            }
            match key {
                Key::Quit => return Ok(Outcome::Cancelled),
                Key::Save => {
                    if let Some(path) = self.try_save()? {
                        return Ok(Outcome::Saved(path));
                    }
                }
                Key::Up => self.move_up(),
                Key::Down => self.move_down(),
                Key::Left => self.move_left(),
                Key::Right => self.move_right(),
                Key::Tab => self.cycle_focus(true),
                Key::BackTab => self.cycle_focus(false),
                Key::PageUp => self.page_move(-1),
                Key::PageDown => self.page_move(1),
                Key::Space => self.toggle_current(),
                Key::Char(c) => match c {
                    'q' | 'Q' => return Ok(Outcome::Cancelled),
                    'k' | 'K' => self.move_up(),
                    'j' | 'J' => self.move_down(),
                    'h' | 'H' => self.move_left(),
                    'l' | 'L' => self.move_right(),
                    '1' => self.focus = Focus::Logo,
                    '2' => self.focus = Focus::Output,
                    '3' => self.focus = Focus::Modules,
                    'a' | 'A' if self.focus == Focus::Modules => self.selected.fill(true),
                    'u' | 'U' if self.focus == Focus::Modules => self.selected.fill(false),
                    _ => {}
                },
                Key::Unknown => {}
            }
        }
    }

    fn cycle_focus(&mut self, forward: bool) {
        self.focus = match (self.focus, forward) {
            (Focus::Logo, true) => Focus::Output,
            (Focus::Output, true) => Focus::Modules,
            (Focus::Modules, true) => Focus::Logo,
            (Focus::Logo, false) => Focus::Modules,
            (Focus::Output, false) => Focus::Logo,
            (Focus::Modules, false) => Focus::Output,
        };
    }

    fn move_up(&mut self) {
        match self.focus {
            Focus::Logo => {}
            Focus::Output => self.focus = Focus::Logo,
            Focus::Modules => {
                if self.cursor >= self.cols {
                    self.cursor -= self.cols;
                } else {
                    self.focus = Focus::Output;
                }
            }
        }
    }

    fn move_down(&mut self) {
        match self.focus {
            Focus::Logo => self.focus = Focus::Output,
            Focus::Output => self.focus = Focus::Modules,
            Focus::Modules => {
                let next = self.cursor + self.cols;
                if next < MODULES.len() {
                    self.cursor = next;
                }
            }
        }
    }

    fn move_left(&mut self) {
        match self.focus {
            Focus::Logo => self.logo_auto = true,
            Focus::Output => self.minimal = true,
            Focus::Modules => {
                if self.cols > 0 && !self.cursor.is_multiple_of(self.cols) {
                    self.cursor -= 1;
                }
            }
        }
    }

    fn move_right(&mut self) {
        match self.focus {
            Focus::Logo => self.logo_auto = false,
            Focus::Output => self.minimal = false,
            Focus::Modules => {
                if self.cols > 0
                    && self.cursor % self.cols + 1 < self.cols
                    && self.cursor + 1 < MODULES.len()
                {
                    self.cursor += 1;
                }
            }
        }
    }

    fn page_move(&mut self, direction: isize) {
        if self.focus != Focus::Modules {
            return;
        }
        let step = (self.cols * 5) as isize * direction;
        let next = self.cursor as isize + step;
        self.cursor = next.clamp(0, MODULES.len().saturating_sub(1) as isize) as usize;
    }

    fn toggle_current(&mut self) {
        match self.focus {
            Focus::Logo => self.logo_auto = !self.logo_auto,
            Focus::Output => self.minimal = !self.minimal,
            Focus::Modules => {
                if let Some(slot) = self.selected.get_mut(self.cursor) {
                    *slot = !*slot;
                }
            }
        }
    }

    fn selected_count(&self) -> usize {
        self.selected.iter().filter(|v| **v).count()
    }

    fn try_save(&mut self) -> Result<Option<PathBuf>, String> {
        let names: Vec<String> = MODULES
            .iter()
            .enumerate()
            .filter(|(i, _)| self.selected.get(*i).copied().unwrap_or(false))
            .map(|(_, info)| info.name.to_string())
            .collect();
        if names.is_empty() {
            self.status = Some(("Pilih minimal 1 modul dulu.".to_string(), true));
            return Ok(None);
        }
        if self.target.exists() && !self.overwrite_armed {
            self.overwrite_armed = true;
            self.status = Some((
                "File tujuan sudah ada — tekan s/Enter sekali lagi buat overwrite.".to_string(),
                true,
            ));
            return Ok(None);
        }
        let logo = if self.logo_auto { "auto" } else { "none" };
        let content = config::render_config(&names, logo, self.minimal);
        if let Some(parent) = self.target.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("gagal buat folder {}: {e}", parent.display()))?;
        }
        fs::write(&self.target, content)
            .map_err(|e| format!("gagal tulis config {}: {e}", self.target.display()))?;
        Ok(Some(self.target.clone()))
    }

    fn draw(&mut self) -> io::Result<()> {
        let (width, height) = terminal_size();
        let width = width.max(36);
        let height = height.max(12);

        let total = MODULES.len();
        let cols = ((width.saturating_sub(2) + 2) / 19)
            .clamp(1, 6)
            .min(total.max(1));
        self.cols = cols;
        let total_rows = total.div_ceil(cols);
        let max_rows = height.saturating_sub(11).max(1);
        let cursor_row = self.cursor / cols;
        if cursor_row < self.scroll_row {
            self.scroll_row = cursor_row;
        }
        if cursor_row >= self.scroll_row + max_rows {
            self.scroll_row = cursor_row + 1 - max_rows;
        }
        if total_rows <= max_rows {
            self.scroll_row = 0;
        } else {
            self.scroll_row = self.scroll_row.min(total_rows - max_rows);
        }

        let mut lines: Vec<String> = Vec::new();
        lines.push(format!(
            "  {BOLD}{CYAN}ryufetch config{RESET}{DIM} — generator interaktif{RESET}"
        ));

        let exists = self.target.exists();
        let suffix = if exists { " (sudah ada)" } else { "" };
        let path_room = width.saturating_sub(12 + suffix.chars().count());
        let target_text = truncate_left(&self.target.display().to_string(), path_room);
        if exists {
            lines.push(format!(
                "  {DIM}Simpan ke:{RESET} {target_text}{YELLOW}{suffix}{RESET}"
            ));
        } else {
            lines.push(format!("  {DIM}Simpan ke:{RESET} {target_text}"));
        }
        lines.push(String::new());

        let logo_active = self.focus == Focus::Logo;
        lines.push(section_header("1. Logo", logo_active));
        if width >= 74 {
            lines.push(format!(
                "    {} {}     {} {}",
                radio(self.logo_auto, "auto", logo_active),
                dim("ikut logo distro"),
                radio(!self.logo_auto, "none", logo_active),
                dim("tanpa logo"),
            ));
        } else {
            lines.push(format!(
                "    {}   {}",
                radio(self.logo_auto, "auto", logo_active),
                radio(!self.logo_auto, "none", logo_active),
            ));
        }

        let output_active = self.focus == Focus::Output;
        lines.push(section_header("2. Gaya config", output_active));
        if width >= 78 {
            lines.push(format!(
                "    {} {}     {} {}",
                radio(self.minimal, "ringkas", output_active),
                dim("cuma modul + logo"),
                radio(!self.minimal, "lengkap", output_active),
                dim("semua opsi + komentar"),
            ));
        } else {
            lines.push(format!(
                "    {}   {}",
                radio(self.minimal, "ringkas", output_active),
                radio(!self.minimal, "lengkap", output_active),
            ));
        }

        let selected_count = self.selected_count();
        let modules_active = self.focus == Focus::Modules;
        let scroll_note = if total_rows > max_rows {
            format!(
                "  {DIM}(baris {}-{} dari {}){RESET}",
                self.scroll_row + 1,
                (self.scroll_row + max_rows).min(total_rows),
                total_rows
            )
        } else {
            String::new()
        };
        let header = format!("3. Modul  ({selected_count}/{total} terpilih)");
        if modules_active {
            lines.push(format!("{BOLD}{CYAN}> {header}{RESET}{scroll_note}"));
        } else {
            lines.push(format!("  {DIM}{header}{RESET}{scroll_note}"));
        }

        let col_width = (width.saturating_sub(2) / cols).max(1);
        for row in self.scroll_row..(self.scroll_row + max_rows).min(total_rows) {
            let mut line = String::from("  ");
            let mut used = 2usize;
            for col in 0..cols {
                let idx = row * cols + col;
                if idx >= total {
                    break;
                }
                let info = &MODULES[idx];
                let name = display_module_name(info.name);
                let is_selected = self.selected.get(idx).copied().unwrap_or(false);
                let focused = modules_active && idx == self.cursor;
                let mark = if is_selected { "[x]" } else { "[ ]" };
                let plain_len = 4 + name.chars().count();
                let cell = if focused {
                    format!("{BOLD}{CYAN}{mark} {name}{RESET}")
                } else if is_selected {
                    format!("{GREEN}{mark}{RESET} {name}")
                } else {
                    format!("{DIM}{mark} {name}{RESET}")
                };
                line.push_str(&cell);
                used += plain_len;
                if col + 1 < cols && idx + 1 < total {
                    let pad = col_width.saturating_sub(plain_len);
                    for _ in 0..pad {
                        line.push(' ');
                    }
                    used += pad;
                    if used >= width {
                        break;
                    }
                }
            }
            lines.push(line.trim_end().to_string());
        }

        if let Some((message, is_error)) = &self.status {
            let color = if *is_error { YELLOW } else { GREEN };
            lines.push(format!("  {color}{}{RESET}", truncate_plain(message, width - 2)));
        } else {
            let hint = match self.focus {
                Focus::Logo => "Logo: auto = ikut logo distro kamu, none = tanpa logo.",
                Focus::Output => {
                    "Gaya: ringkas = cuma modul + logo, lengkap = semua opsi + komentar."
                }
                Focus::Modules => {
                    "Modul: Spasi centang/lepas • a pilih semua • u kosongkan semua."
                }
            };
            lines.push(format!("  {DIM}{}{RESET}", truncate_plain(hint, width - 2)));
        }

        let summary = format!(
            "Ringkasan: logo {}, config {}, {}/{} modul",
            if self.logo_auto { "auto" } else { "none" },
            if self.minimal { "ringkas" } else { "lengkap" },
            selected_count,
            total
        );
        lines.push(format!("  {DIM}{}{RESET}", truncate_plain(&summary, width - 2)));

        let footer = if width >= 70 {
            "Tab/panah: pindah  Spasi: ubah/centang  s/Enter: simpan  q/Esc: batal"
        } else {
            "Tab pindah  Spasi pilih  s simpan  q batal"
        };
        lines.push(format!("  {DIM}{}{RESET}", truncate_plain(footer, width - 2)));

        let mut out = String::new();
        out.push_str("\x1b[?2026h\x1b[H");
        let last = lines.len().saturating_sub(1);
        for (i, line) in lines.iter().enumerate() {
            out.push_str(line);
            out.push_str("\x1b[K");
            if i != last {
                out.push_str("\r\n");
            }
        }
        out.push_str("\x1b[J\x1b[?2026l");

        let mut stdout = io::stdout();
        stdout.write_all(out.as_bytes())?;
        stdout.flush()
    }
}

fn section_header(title: &str, active: bool) -> String {
    if active {
        format!("{BOLD}{CYAN}> {title}{RESET}")
    } else {
        format!("  {DIM}{title}{RESET}")
    }
}

fn radio(on: bool, label: &str, active: bool) -> String {
    if on {
        if active {
            format!("{BOLD}{GREEN}(*){RESET} {BOLD}{label}{RESET}")
        } else {
            format!("{GREEN}(*){RESET} {label}")
        }
    } else if active {
        format!("{DIM}( ){RESET} {DIM}{label}{RESET}")
    } else {
        format!("{DIM}( ) {label}{RESET}")
    }
}

fn dim(text: &str) -> String {
    format!("{DIM}{text}{RESET}")
}

fn truncate_plain(text: &str, max: usize) -> String {
    if max == 0 {
        return String::new();
    }
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn truncate_left(text: &str, max: usize) -> String {
    if max == 0 {
        return String::new();
    }
    if text.chars().count() <= max {
        return text.to_string();
    }
    let tail: String = text
        .chars()
        .rev()
        .take(max.saturating_sub(1))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("…{tail}")
}

struct TerminalGuard {
    fd: libc::c_int,
    original: libc::termios,
}

impl TerminalGuard {
    fn enter() -> Result<Self, String> {
        let fd = libc::STDIN_FILENO;
        let mut original: libc::termios = unsafe { std::mem::zeroed() };
        if unsafe { libc::tcgetattr(fd, &mut original) } != 0 {
            return Err("gagal baca mode terminal".to_string());
        }
        let mut raw = original;
        unsafe {
            libc::cfmakeraw(&mut raw);
        }
        if unsafe { libc::tcsetattr(fd, libc::TCSANOW, &raw) } != 0 {
            return Err("gagal aktifin raw mode terminal".to_string());
        }
        let mut stdout = io::stdout();
        stdout
            .write_all(b"\x1b[?1049h\x1b[?25l\x1b[2J\x1b[H")
            .map_err(|e| format!("gagal masuk alternate screen: {e}"))?;
        let _ = stdout.flush();
        Ok(Self { fd, original })
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let mut stdout = io::stdout();
        let _ = stdout.write_all(b"\x1b[?2026l\x1b[0m\x1b[?25h\x1b[?1049l");
        let _ = stdout.flush();
        unsafe {
            libc::tcsetattr(self.fd, libc::TCSANOW, &self.original);
        }
    }
}

fn poll_stdin(timeout_ms: i32) -> bool {
    let mut pfd = libc::pollfd {
        fd: libc::STDIN_FILENO,
        events: libc::POLLIN,
        revents: 0,
    };
    unsafe { libc::poll(&mut pfd, 1, timeout_ms) > 0 }
}

fn read_byte() -> io::Result<Option<u8>> {
    loop {
        let mut b = 0u8;
        let n = unsafe {
            libc::read(
                libc::STDIN_FILENO,
                &mut b as *mut u8 as *mut libc::c_void,
                1,
            )
        };
        if n == 1 {
            return Ok(Some(b));
        }
        if n == 0 {
            return Ok(None);
        }
        let err = io::Error::last_os_error();
        if err.kind() == io::ErrorKind::Interrupted {
            continue;
        }
        return Err(err);
    }
}

fn read_key() -> io::Result<Key> {
    let Some(b) = read_byte()? else {
        return Ok(Key::Quit);
    };
    match b {
        0x03 => Ok(Key::Quit),
        b'\r' | b'\n' => Ok(Key::Save),
        b's' | b'S' => Ok(Key::Save),
        b'\t' => Ok(Key::Tab),
        b' ' => Ok(Key::Space),
        0x1b => {
            if !poll_stdin(25) {
                return Ok(Key::Quit);
            }
            let Some(next) = read_byte()? else {
                return Ok(Key::Quit);
            };
            if next != b'[' && next != b'O' {
                return Ok(Key::Quit);
            }
            let mut last = 0u8;
            let mut params = String::new();
            for _ in 0..16 {
                if !poll_stdin(25) {
                    break;
                }
                let Some(c) = read_byte()? else {
                    break;
                };
                if (0x40..=0x7e).contains(&c) {
                    last = c;
                    break;
                }
                params.push(c as char);
            }
            Ok(match (last, params.as_str()) {
                (b'A', _) => Key::Up,
                (b'B', _) => Key::Down,
                (b'C', _) => Key::Right,
                (b'D', _) => Key::Left,
                (b'Z', _) => Key::BackTab,
                (b'~', "5") => Key::PageUp,
                (b'~', "6") => Key::PageDown,
                _ => Key::Unknown,
            })
        }
        b if b.is_ascii() => Ok(Key::Char(b as char)),
        _ => Ok(Key::Unknown),
    }
}

fn terminal_size() -> (usize, usize) {
    let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) };
    if rc == 0 && ws.ws_col > 0 && ws.ws_row > 0 {
        (ws.ws_col as usize, ws.ws_row as usize)
    } else {
        (80, 24)
    }
}
