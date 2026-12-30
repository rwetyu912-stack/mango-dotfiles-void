use std::sync::atomic::{AtomicBool, Ordering};

static RAW_ACTIVE: AtomicBool = AtomicBool::new(false);
static WINCH: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
static mut ORIG_TERMIOS: Option<libc::termios> = None;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyKind {
    None,
    Char,
    Ctrl,
    Enter,
    Tab,
    Backspace,
    Delete,
    Esc,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PgUp,
    PgDn,
    F1,
    F2,
    F3,
    F4,
    F7,
    F10,
    Insert,
    Eof,
    PasteStart,
    PasteEnd,
}

pub const KEY_MOD_SHIFT: i32 = 1;
pub const KEY_MOD_ALT: i32 = 2;
pub const KEY_MOD_CTRL: i32 = 4;

#[derive(Clone, Copy, Debug)]
pub struct Key {
    pub kind: KeyKind,
    pub bytes: [u8; 4],
    pub nbytes: usize,
    pub code: i32,
    pub mods: i32,
}

impl Default for Key {
    fn default() -> Self {
        Key {
            kind: KeyKind::None,
            bytes: [0; 4],
            nbytes: 0,
            code: 0,
            mods: 0,
        }
    }
}

fn key_simple(kind: KeyKind) -> Key {
    Key {
        kind,
        ..Key::default()
    }
}

fn key_ctrl(code: i32) -> Key {
    Key {
        kind: KeyKind::Ctrl,
        code,
        ..Key::default()
    }
}

fn key_mod(kind: KeyKind, mods: i32) -> Key {
    Key {
        kind,
        mods,
        ..Key::default()
    }
}

fn write_all(fd: i32, mut buf: &[u8]) {
    while !buf.is_empty() {
        let n = unsafe { libc::write(fd, buf.as_ptr() as *const libc::c_void, buf.len()) };
        if n < 0 {
            let e = std::io::Error::last_os_error();
            if e.raw_os_error() == Some(libc::EINTR) {
                continue;
            }
            break;
        }
        if n == 0 {
            break;
        }
        buf = &buf[n as usize..];
    }
}

extern "C" fn on_winch(_sig: libc::c_int) {
    WINCH.store(true, Ordering::SeqCst);
}

extern "C" fn on_stop(_sig: libc::c_int) {
    STOP.store(true, Ordering::SeqCst);
}

fn install_handler(sig: libc::c_int, handler: libc::sighandler_t) {
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = handler;
        libc::sigemptyset(&mut sa.sa_mask);
        sa.sa_flags = 0;
        libc::sigaction(sig, &sa, std::ptr::null_mut());
    }
}

pub fn term_enter() -> Result<(), String> {
    unsafe {
        if libc::isatty(libc::STDIN_FILENO) != 1 || libc::isatty(libc::STDOUT_FILENO) != 1 {
            return Err("butuh terminal interaktif (TTY)".to_string());
        }
        let mut orig: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(libc::STDIN_FILENO, &mut orig) < 0 {
            return Err(format!("tcgetattr: {}", std::io::Error::last_os_error()));
        }
        let mut raw = orig;
        raw.c_iflag &= !(libc::IGNBRK
            | libc::BRKINT
            | libc::PARMRK
            | libc::ISTRIP
            | libc::INLCR
            | libc::IGNCR
            | libc::ICRNL
            | libc::IXON);
        raw.c_oflag &= !libc::OPOST;
        raw.c_cflag &= !(libc::CSIZE | libc::PARENB);
        raw.c_cflag |= libc::CS8;
        raw.c_lflag &= !(libc::ECHO | libc::ECHONL | libc::ICANON | libc::IEXTEN | libc::ISIG);
        raw.c_cc[libc::VMIN] = 1;
        raw.c_cc[libc::VTIME] = 0;
        if libc::tcsetattr(libc::STDIN_FILENO, libc::TCSAFLUSH, &raw) < 0 {
            return Err(format!("tcsetattr: {}", std::io::Error::last_os_error()));
        }
        ORIG_TERMIOS = Some(orig);
        RAW_ACTIVE.store(true, Ordering::SeqCst);
        install_handler(libc::SIGTERM, on_stop as *const () as usize);
        install_handler(libc::SIGHUP, on_stop as *const () as usize);
        install_handler(libc::SIGINT, on_stop as *const () as usize);
        install_handler(libc::SIGQUIT, on_stop as *const () as usize);
        install_handler(libc::SIGWINCH, on_winch as *const () as usize);
        let init = b"\x1b[?1049h\x1b[?25l\x1b[2J\x1b[H\x1b[6 q\x1b]12;#ffffff\x1b\\\x1b[?2004h";
        write_all(libc::STDOUT_FILENO, init);
    }
    Ok(())
}

pub fn term_leave() {
    if !RAW_ACTIVE.swap(false, Ordering::SeqCst) {
        return;
    }
    unsafe {
        let fin = b"\x1b[?2004l\x1b[0m\x1b[?25h\x1b[0 q\x1b]112\x1b\\\x1b[?1049l";
        write_all(libc::STDOUT_FILENO, fin);
        if let Some(orig) = ORIG_TERMIOS {
            libc::tcsetattr(libc::STDIN_FILENO, libc::TCSAFLUSH, &orig);
        }
    }
}

pub struct TermGuard;

impl TermGuard {
    pub fn enter() -> Result<TermGuard, String> {
        term_enter()?;
        Ok(TermGuard)
    }
}

impl Drop for TermGuard {
    fn drop(&mut self) {
        term_leave();
    }
}

pub fn term_width() -> i32 {
    unsafe {
        let mut ws: libc::winsize = std::mem::zeroed();
        if libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) == 0 && ws.ws_col > 0 {
            return if ws.ws_col < 20 { 20 } else { ws.ws_col as i32 };
        }
    }
    80
}

pub fn term_height() -> i32 {
    unsafe {
        let mut ws: libc::winsize = std::mem::zeroed();
        if libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) == 0 && ws.ws_row > 0 {
            return if ws.ws_row < 4 { 4 } else { ws.ws_row as i32 };
        }
    }
    24
}

pub fn term_resized() -> bool {
    WINCH.load(Ordering::SeqCst)
}

pub fn term_clear_resized() {
    WINCH.store(false, Ordering::SeqCst);
}

fn read_timeout(ms: i32, out: &mut u8) -> i32 {
    let mut pfd = libc::pollfd {
        fd: libc::STDIN_FILENO,
        events: libc::POLLIN,
        revents: 0,
    };
    loop {
        let r = unsafe { libc::poll(&mut pfd, 1, ms) };
        if STOP.load(Ordering::SeqCst) {
            return -1;
        }
        if r < 0 {
            let e = std::io::Error::last_os_error();
            if e.raw_os_error() == Some(libc::EINTR) {
                if WINCH.load(Ordering::SeqCst) || STOP.load(Ordering::SeqCst) {
                    return -1;
                }
                continue;
            }
            return -1;
        }
        if r == 0 {
            return 0;
        }
        if pfd.revents & (libc::POLLIN | libc::POLLHUP) != 0 {
            let mut c: u8 = 0;
            let n = unsafe {
                libc::read(
                    libc::STDIN_FILENO,
                    &mut c as *mut u8 as *mut libc::c_void,
                    1,
                )
            };
            if n == 1 {
                *out = c;
                return 1;
            }
            if n == 0 {
                return -2;
            }
            let e = std::io::Error::last_os_error();
            if e.raw_os_error() == Some(libc::EINTR) {
                if WINCH.load(Ordering::SeqCst) || STOP.load(Ordering::SeqCst) {
                    return -1;
                }
                continue;
            }
            if matches!(e.raw_os_error(), Some(libc::EIO) | Some(libc::EBADF)) {
                return -2;
            }
            return -1;
        }
        if pfd.revents & (libc::POLLERR | libc::POLLNVAL) != 0 {
            return -2;
        }
        return -1;
    }
}

fn csi_mods(param: i32) -> i32 {
    if param <= 1 {
        return 0;
    }
    let m = param - 1;
    let mut mods = 0;
    if m & 1 != 0 {
        mods |= KEY_MOD_SHIFT;
    }
    if m & 2 != 0 {
        mods |= KEY_MOD_ALT;
    }
    if m & 4 != 0 {
        mods |= KEY_MOD_CTRL;
    }
    mods
}

fn parse_csi() -> Key {
    let mut params: Vec<u8> = Vec::with_capacity(24);
    let mut c: u8 = 0;
    loop {
        let r = read_timeout(25, &mut c);
        if r != 1 {
            if params.is_empty() && r == 0 {
                let mut k = key_simple(KeyKind::Char);
                k.bytes[0] = b'[';
                k.nbytes = 1;
                k.mods = KEY_MOD_ALT;
                return k;
            }
            return key_simple(KeyKind::None);
        }
        if (0x40..=0x7e).contains(&c) {
            break;
        }
        if params.len() < 23 {
            params.push(c);
        }
    }

    let mut vals = [0i32; 4];
    let mut nvals = 0usize;
    let mut cur = 0i32;
    let mut have = false;
    for i in 0..=params.len() {
        let ch = if i < params.len() { params[i] } else { b';' };
        if ch.is_ascii_digit() {
            if cur < 100000 {
                cur = cur * 10 + (ch - b'0') as i32;
            }
            have = true;
        } else if ch == b';' {
            if nvals < 4 {
                vals[nvals] = if have { cur } else { 0 };
            }
            nvals += 1;
            cur = 0;
            have = false;
        }
    }
    let mods = if nvals >= 2 { csi_mods(vals[1]) } else { 0 };

    if c == b'Z' {
        return key_mod(KeyKind::Tab, KEY_MOD_SHIFT);
    }
    if c == b'~' {
        return match vals[0] {
            1 | 7 => key_mod(KeyKind::Home, mods),
            2 => key_mod(KeyKind::Insert, mods),
            3 => key_mod(KeyKind::Delete, mods),
            4 | 8 => key_mod(KeyKind::End, mods),
            5 => key_mod(KeyKind::PgUp, mods),
            6 => key_mod(KeyKind::PgDn, mods),
            11 => key_mod(KeyKind::F1, mods),
            12 => key_mod(KeyKind::F2, mods),
            13 => key_mod(KeyKind::F3, mods),
            14 => key_mod(KeyKind::F4, mods),
            18 => key_mod(KeyKind::F7, mods),
            21 => key_mod(KeyKind::F10, mods),
            200 => key_simple(KeyKind::PasteStart),
            201 => key_simple(KeyKind::PasteEnd),
            _ => key_simple(KeyKind::None),
        };
    }
    match c {
        b'A' => key_mod(KeyKind::Up, mods),
        b'B' => key_mod(KeyKind::Down, mods),
        b'C' => key_mod(KeyKind::Right, mods),
        b'D' => key_mod(KeyKind::Left, mods),
        b'H' => key_mod(KeyKind::Home, mods),
        b'F' => key_mod(KeyKind::End, mods),
        _ => key_simple(KeyKind::None),
    }
}

fn parse_ss3() -> Key {
    let mut c: u8 = 0;
    if read_timeout(25, &mut c) != 1 {
        return key_simple(KeyKind::None);
    }
    match c {
        b'A' => key_simple(KeyKind::Up),
        b'B' => key_simple(KeyKind::Down),
        b'C' => key_simple(KeyKind::Right),
        b'D' => key_simple(KeyKind::Left),
        b'H' => key_simple(KeyKind::Home),
        b'F' => key_simple(KeyKind::End),
        b'P' => key_simple(KeyKind::F1),
        b'Q' => key_simple(KeyKind::F2),
        b'R' => key_simple(KeyKind::F3),
        b'S' => key_simple(KeyKind::F4),
        _ => key_simple(KeyKind::None),
    }
}

fn term_read_key_impl(timeout_ms: i32) -> Key {
    if STOP.load(Ordering::SeqCst) {
        return key_simple(KeyKind::Eof);
    }
    if WINCH.load(Ordering::SeqCst) {
        return key_simple(KeyKind::None);
    }
    let mut c: u8 = 0;
    loop {
        let r = read_timeout(timeout_ms, &mut c);
        if r == 1 {
            break;
        }
        if r == -2 {
            return key_simple(KeyKind::Eof);
        }
        if r == 0 {
            return key_simple(KeyKind::None);
        }
        if r < 0 {
            if STOP.load(Ordering::SeqCst) {
                return key_simple(KeyKind::Eof);
            }
            return key_simple(KeyKind::None);
        }
    }

    if c == 0x1b {
        let mut next: u8 = 0;
        let r = read_timeout(25, &mut next);
        if r != 1 {
            if r == 0 {
                return key_simple(KeyKind::Esc);
            }
            return key_simple(KeyKind::None);
        }
        if next == b'[' {
            return parse_csi();
        }
        if next == b'O' {
            return parse_ss3();
        }
        if next == 0x7f || next == 0x08 {
            return key_mod(KeyKind::Backspace, KEY_MOD_ALT);
        }
        if (0x20..0x7f).contains(&next) {
            let mut k = key_simple(KeyKind::Char);
            k.bytes[0] = next;
            k.nbytes = 1;
            k.mods = KEY_MOD_ALT;
            return k;
        }
        return key_simple(KeyKind::None);
    }
    if c == b'\r' || c == b'\n' {
        return key_simple(KeyKind::Enter);
    }
    if c == b'\t' {
        return key_simple(KeyKind::Tab);
    }
    if c == 0x7f || c == 0x08 {
        return key_simple(KeyKind::Backspace);
    }
    if (0x20..0x7f).contains(&c) {
        let mut k = key_simple(KeyKind::Char);
        k.bytes[0] = c;
        k.nbytes = 1;
        return k;
    }
    if c >= 0x80 {
        let need = crate::buffer::utf8_seq_len(c);
        if need == 0 {
            return key_simple(KeyKind::None);
        }
        let mut k = key_simple(KeyKind::Char);
        k.bytes[0] = c;
        k.nbytes = 1;
        for _ in 1..need {
            let mut b: u8 = 0;
            if read_timeout(50, &mut b) != 1 {
                return key_simple(KeyKind::None);
            }
            if (b & 0xc0) != 0x80 {
                return key_simple(KeyKind::None);
            }
            k.bytes[k.nbytes] = b;
            k.nbytes += 1;
        }
        return k;
    }
    if c > 0 && c < 0x20 {
        return key_ctrl(c as i32);
    }
    key_simple(KeyKind::None)
}

pub fn read_key_timeout(timeout_ms: i32) -> Key {
    term_read_key_impl(timeout_ms)
}

pub fn read_paste() -> Vec<u8> {
    let mut raw = Vec::new();
    let end = [0x1b, b'[', b'2', b'0', b'1', b'~'];
    loop {
        let mut c: u8 = 0;
        let r = read_timeout(1000, &mut c);
        if r == 1 {
            raw.push(c);
            if raw.ends_with(&end) {
                raw.truncate(raw.len() - end.len());
                break;
            }
        } else if r == 0 {
            break;
        } else if STOP.load(Ordering::SeqCst) || WINCH.load(Ordering::SeqCst) {
            break;
        }
    }
    // Normalisasi line ending paste agar tidak menyisipkan karakter kontrol.
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'\r' {
            out.push(b'\n');
            if i + 1 < raw.len() && raw[i + 1] == b'\n' {
                i += 1;
            }
        } else {
            out.push(raw[i]);
        }
        i += 1;
    }
    out
}

pub fn write_out(data: &[u8]) {
    write_all(libc::STDOUT_FILENO, data);
}
