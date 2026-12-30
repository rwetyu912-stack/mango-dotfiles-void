use std::fmt::Write as _;
use std::path::Path;

use crate::buffer::{self, Buffer, Cursor};
use crate::config::{self, Config};
use crate::swap;
use crate::syntax::{
    self, syntax_lex_line, SYN_COMMENT, SYN_HEADING, SYN_KEYWORD, SYN_LINK, SYN_NORMAL, SYN_NUMBER,
    SYN_PREPROC, SYN_STRING, SYN_TYPE,
};
use crate::term::{self, Key, KeyKind, KEY_MOD_ALT, KEY_MOD_CTRL, KEY_MOD_SHIFT};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const PROMPT_MAX: usize = 1024;
const HISTORY_MAX: usize = 16;
const SWAP_INTERVAL_MS: i64 = 250;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PromptKind {
    None,
    SaveAs,
    Open,
    Find,
    Goto,
    ConfirmQuit,
    ConfirmDiscard,
    ConfirmOverwrite,
    ConfirmBinary,
    ConfirmRecover,
    Command,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PendingAction {
    None,
    CloseTab,
    Recover,
    Binary,
}

pub struct Editor {
    pub bufs: Vec<Buffer>,
    pub active: usize,
    prompt: PromptKind,
    prompt_buf: Vec<u8>,
    prompt_len: usize,
    prompt_cursor: usize,
    last_find: Vec<u8>,
    status: String,
    status_error: bool,
    show_help: bool,
    help_offset: usize,
    should_quit: bool,
    pending: PendingAction,
    pending_path: String,
    pending_save_path: String,
    pending_save_changed: bool,
    pending_new_tab: bool,
    pending_quiet_missing: bool,
    sel_active: bool,
    sel_row: usize,
    sel_col: usize,
    clipboard: Vec<u8>,
    history: Vec<String>,
    history_pos: usize,
    auto_indent: bool,
    auto_close: bool,
    cursorline: bool,
    tab_width: usize,
    quit_after_save: bool,
    discard_on_exit: bool,
    saved: Config,
}

fn expand_tilde_path(path: &str) -> String {
    if path == "~" || path.starts_with("~/") {
        if let Ok(home) = std::env::var("HOME") {
            if !home.is_empty() {
                if path == "~" {
                    return home;
                }
                let mut out = home;
                out.push_str(&path[1..]);
                return out;
            }
        }
    }
    path.to_string()
}

fn prompt_label(kind: PromptKind) -> &'static str {
    match kind {
        PromptKind::SaveAs => ":w ",
        PromptKind::Open => ":e ",
        PromptKind::Find => "/",
        PromptKind::Goto => ":goto ",
        PromptKind::Command => ":",
        _ => "",
    }
}

fn display_width_n(s: &[u8]) -> usize {
    let mut w = 0usize;
    let mut i = 0usize;
    while i < s.len() {
        let (cp, n) = buffer::utf8_decode(s, i);
        if n == 1 && s[i] >= 0x80 {
            w += 1;
        } else {
            w += buffer::char_width_cp(cp, &s[i..(i + n).min(s.len())]);
        }
        i += n;
    }
    w
}

fn cursor_to(out: &mut String, row: i32, col: i32) {
    let _ = write!(out, "\x1b[{};{}H", row, col);
}

fn append_spaces(out: &mut String, mut n: usize) {
    const SPACES: &str = "                                ";
    while n > 0 {
        let chunk = n.min(SPACES.len());
        out.push_str(&SPACES[..chunk]);
        n -= chunk;
    }
}

fn append_clipped(out: &mut String, s: &[u8], max_w: usize) {
    let mut used = 0usize;
    let mut i = 0usize;
    while i < s.len() {
        let (cp, n) = buffer::utf8_decode(s, i);
        let invalid = n == 1 && s[i] >= 0x80;
        let control = cp < 0x20 || cp == 0x7f;
        let w = if invalid {
            1
        } else {
            buffer::char_width_cp(cp, &s[i..(i + n).min(s.len())])
        };
        if used + w > max_w {
            break;
        }
        if invalid || control {
            out.push('?');
        } else {
            out.push_str(&String::from_utf8_lossy(&s[i..i + n]));
        }
        used += w;
        i += n;
    }
}

fn syntax_fg(kind: u8) -> i32 {
    match kind {
        SYN_KEYWORD => 81,
        SYN_TYPE => 114,
        SYN_STRING => 186,
        SYN_COMMENT => 244,
        SYN_NUMBER => 209,
        SYN_PREPROC => 176,
        SYN_HEADING => 45,
        SYN_LINK => 75,
        _ => 0,
    }
}

fn style_apply(out: &mut String, fg: &mut i32, bg: &mut i32, want_fg: i32, want_bg: i32) {
    if *fg == want_fg && *bg == want_bg {
        return;
    }
    if want_fg == 0 && want_bg == 0 {
        out.push_str("\x1b[0m");
    } else if want_bg != 0 {
        let _ = write!(
            out,
            "\x1b[0;38;5;{};48;5;{}m",
            if want_fg != 0 { want_fg } else { 231 },
            want_bg
        );
    } else {
        let _ = write!(out, "\x1b[0;38;5;{}m", want_fg);
    }
    *fg = want_fg;
    *bg = want_bg;
}

fn render_line_clipped(
    out: &mut String,
    line: &[u8],
    kinds: Option<&[u8]>,
    hscroll: usize,
    text_w: usize,
    has_sel: bool,
    sel_start: usize,
    sel_end: usize,
    row_bg: i32,
    tab_width: usize,
) {
    let mut vcol = 0usize;
    let mut i = 0usize;
    let limit = hscroll + text_w;
    let mut fg = 0i32;
    let mut bg = 0i32;
    while i < line.len() {
        let (cp, n) = buffer::utf8_decode(line, i);
        let invalid = n == 1 && line[i] >= 0x80;
        let selected = has_sel && i >= sel_start && i < sel_end;
        let kind = kinds.and_then(|k| k.get(i).copied()).unwrap_or(SYN_NORMAL);
        let want_bg = if selected { 24 } else { row_bg };
        let want_fg = if selected { 231 } else { syntax_fg(kind) };
        if invalid {
            if vcol >= hscroll && vcol < limit {
                style_apply(out, &mut fg, &mut bg, want_fg, want_bg);
                out.push('?');
            }
            vcol += 1;
        } else if cp == '\t' as u32 {
            let tw = if tab_width > 0 { tab_width } else { 4 };
            let w = tw - (vcol % tw);
            for k in 0..w {
                let col = vcol + k;
                if col >= hscroll && col < limit {
                    style_apply(out, &mut fg, &mut bg, want_fg, want_bg);
                    out.push(' ');
                }
            }
            vcol += w;
        } else if cp < 0x20 || cp == 0x7f {
            if vcol >= hscroll && vcol < limit {
                style_apply(out, &mut fg, &mut bg, want_fg, want_bg);
                out.push('?');
            }
            vcol += 1;
        } else {
            let w = buffer::char_width_cp(cp, &line[i..(i + n).min(line.len())]);
            if vcol >= hscroll && vcol + w <= limit {
                style_apply(out, &mut fg, &mut bg, want_fg, want_bg);
                out.push_str(&String::from_utf8_lossy(&line[i..i + n]));
            }
            vcol += w;
        }
        i += n;
        if vcol >= limit {
            break;
        }
    }
    if fg != 0 || bg != 0 {
        out.push_str("\x1b[0m");
    }
}

fn lineno_digits(b: &Buffer) -> usize {
    let mut digits = 1usize;
    let mut n = b.len();
    while n >= 10 {
        n /= 10;
        digits += 1;
    }
    digits
}

fn lineno_width(b: &Buffer) -> usize {
    if !b.show_linenos {
        return 0;
    }
    let w = lineno_digits(b) + 1;
    w.max(4)
}

const HELP_KEY_COL: usize = 32;

const HELP_LINES: &[&str] = &[
    "RYUPER — editor teks terminal",
    "Langsung ketik tanpa mode Normal/Insert. Tekan F1 kapan saja untuk bantuan ini.",
    "",
    "PANDUAN CEPAT",
    "  Ctrl+S\tSimpan file",
    "  Ctrl+O\tBuka file di tab baru",
    "  Ctrl+F\tCari teks",
    "  Ctrl+Q\tKeluar",
    "  Ctrl+E\tMode perintah (save, open, set, dll)",
    "  F1 / Ctrl+G\tBuka atau tutup bantuan ini",
    "",
    "NAVIGASI",
    "  Panah / Home / End\tPindah kursor",
    "  PgUp / PgDn\tNaik atau turun satu layar",
    "  Shift + Panah/Home/End\tPilih teks",
    "  Ctrl+A\tPilih semua teks",
    "  Alt+Kiri/Kanan, Alt+f/b\tPindah per kata",
    "  Alt+a / Alt+e\tAwal atau akhir baris",
    "  Alt+Atas / Alt+Bawah\tGeser baris",
    "  Tab / Shift+Tab\tIndent atau outdent",
    "  Ctrl+L\tLompat ke nomor baris",
    "",
    "MENGEDIT",
    "  Ketik langsung\tEnter, Backspace, dan Del seperti biasa",
    "  Ctrl+Z / Ctrl+Y\tUndo atau redo",
    "  Ctrl+D\tDuplikat baris atau seleksi",
    "  Ctrl+C / X / V\tSalin, potong, atau tempel",
    "  Ctrl+K\tPotong satu baris",
    "  Alt+Backspace\tHapus satu kata",
    "  Auto-indent & auto-close\tAktif otomatis; atur lewat Ctrl+E",
    "",
    "MENCARI & PERINTAH",
    "  Ctrl+F / F3 / F7\tCari teks",
    "  Ctrl+N / Ctrl+P\tHasil berikutnya atau sebelumnya",
    "  Ctrl+E\tKetik perintah, misalnya set linenos on",
    "  Tab di perintah\tLengkapi perintah, opsi, atau path",
    "  Panah Atas/Bawah\tRiwayat perintah",
    "  wq / x, q!, qa!\tSimpan lalu keluar / keluar paksa",
    "  ~/...\tFolder home otomatis diperluas",
    "",
    "TAB, SIMPAN & FILE",
    "  Ctrl+T / Ctrl+W\tTab baru atau tutup tab",
    "  Ctrl+PgUp / PgDn\tPindah tab (atau Alt+1..9)",
    "  F2 / F4 / F10\tSimpan / keluar (F4) / keluar (F10)",
    "  File berubah di disk\tMinta konfirmasi timpa (y/n)",
    "  Crash / swap\tBuka file lalu pilih pulihkan (y/n)",
    "  Line ending\tCRLF/LF dijaga; set fileformat unix|dos",
    "",
    "TAMPILAN & INDIKATOR",
    "  Baris kosong\tTanda ~ biru ala Vim",
    "  Nomor baris\tCtrl+R (atau set linenos on)",
    "  Status bawah\t-- INSERT -- / -- VISUAL --, bahasa, ruler",
    "  Indikator\t[+] belum disimpan, [CRLF], [!UTF8], [BIN]",
    "  Bar bawah\tTombol Simpan, Buka, Cari, Bantuan, Keluar",
    "  Kursor\tGaris tegak putih stabil saat mengetik",
    "",
    "KONFIGURASI",
    "  Konfigurasi disimpan otomatis di ~/.config/ryuper/config.toml (TOML)",
    "  Swap otomatis di ~/.cache/ryuper/swap; jika crash, pilih pulihkan",
    "  File berubah di disk saat mau simpan akan minta konfirmasi timpa",
];

fn help_total_lines() -> usize {
    HELP_LINES.len()
}

fn help_max_offset(rows: i32) -> usize {
    let body_rows = if rows > 1 { rows - 1 } else { 1 } as usize;
    let total = help_total_lines();
    if total > body_rows {
        total - body_rows
    } else {
        0
    }
}

fn render_help(ed: &mut Editor, out: &mut String, rows: i32, cols: i32) {
    out.push_str("\x1b[?25l\x1b[0m");
    let total = help_total_lines();
    let body_rows = if rows > 1 { rows - 1 } else { 1 } as usize;
    let max_off = help_max_offset(rows);
    if ed.help_offset > max_off {
        ed.help_offset = max_off;
    }
    for r in 0..body_rows {
        cursor_to(out, r as i32 + 1, 1);
        out.push_str("\x1b[0m\x1b[K");
        let idx = ed.help_offset + r;
        let max_w = (cols - 2).max(0) as usize;
        if idx < total {
            let line = HELP_LINES[idx];
            out.push(' ');
            if idx == 0 {
                out.push_str("\x1b[1;38;5;51m");
                append_clipped(out, line.as_bytes(), max_w);
            } else if idx == 1 {
                out.push_str("\x1b[38;5;245m");
                append_clipped(out, line.as_bytes(), max_w);
            } else if line.starts_with("  ") && !line.is_empty() {
                if let Some((key, desc)) = line.split_once('\t') {
                    out.push_str("\x1b[38;5;117m");
                    let key_w = display_width_n(key.as_bytes());
                    append_clipped(out, key.as_bytes(), max_w);
                    if key_w < HELP_KEY_COL && max_w > HELP_KEY_COL {
                        append_spaces(out, HELP_KEY_COL - key_w);
                        out.push_str("\x1b[38;5;252m");
                        let avail = max_w - HELP_KEY_COL;
                        append_clipped(out, desc.as_bytes(), avail);
                    }
                } else {
                    out.push_str("\x1b[38;5;250m");
                    append_clipped(out, line.as_bytes(), max_w);
                }
            } else if !line.is_empty() {
                out.push_str("\x1b[1;38;5;81m");
                append_clipped(out, line.as_bytes(), max_w);
            }
        }
        out.push_str("\x1b[0m");
    }
    cursor_to(out, rows, 1);
    out.push_str("\x1b[48;5;24m\x1b[38;5;231m ");
    let hint = if total > body_rows {
        "PgUp/PgDn/Home/End gulir · Esc atau tombol lain kembali"
    } else {
        "Tekan tombol apa saja untuk kembali"
    };
    append_clipped(out, hint.as_bytes(), (cols - 2).max(0) as usize);
    let hw = display_width_n(hint.as_bytes());
    if cols as usize > hw + 2 {
        append_spaces(out, cols as usize - hw - 2);
    }
    out.push_str(" \x1b[0m");
}

fn render_action_bar(out: &mut String, row: i32, cols: usize) {
    const BUTTONS: &[(&str, u8)] = &[
        ("^S Simpan", 28),
        ("^O Buka", 24),
        ("^F Cari", 25),
        ("^G Bantuan", 60),
        ("^Q Keluar", 88),
    ];
    cursor_to(out, row, 1);
    out.push_str("\x1b[0m\x1b[48;5;235m\x1b[K ");
    let mut used = 1usize;
    for (i, (label, bg)) in BUTTONS.iter().enumerate() {
        let text = format!(" {} ", label);
        let w = display_width_n(text.as_bytes());
        let gap = if i > 0 { 1 } else { 0 };
        if used + gap + w > cols {
            break;
        }
        if gap > 0 {
            out.push(' ');
            used += gap;
        }
        let _ = write!(out, "\x1b[0;1;38;5;231;48;5;{}m{}", bg, text);
        used += w;
    }
    out.push_str("\x1b[0m");
    if used < cols {
        out.push_str("\x1b[0m\x1b[48;5;235m");
        append_spaces(out, cols - used);
    }
    out.push_str("\x1b[0m");
}

fn path_basename(path: &str) -> &str {
    match path.rsplit_once('/') {
        Some((_, name)) => name,
        None => path,
    }
}

fn render_tabline(ed: &Editor, out: &mut String, cols: i32) {
    let cols_sz = cols as usize;
    cursor_to(out, 1, 1);
    out.push_str("\x1b[0m\x1b[48;5;238m\x1b[K");
    let mut used = 0usize;
    for (i, tb) in ed.bufs.iter().enumerate() {
        if used >= cols_sz {
            break;
        }
        let nm = tb
            .filename
            .as_deref()
            .map(path_basename)
            .unwrap_or("[Tanpa nama]");
        let label = format!(" {} {}{} ", i + 1, nm, if tb.dirty { " [+]" } else { "" });
        let w = display_width_n(label.as_bytes());
        let avail = cols_sz - used;
        let draw = w.min(avail);
        if i == ed.active {
            out.push_str("\x1b[0;1;38;5;16;48;5;75m");
        } else {
            out.push_str("\x1b[0;38;5;250;48;5;238m");
        }
        append_clipped(out, label.as_bytes(), draw);
        used += draw;
        if w > avail {
            break;
        }
    }
    out.push_str("\x1b[0;48;5;238m");
    if used < cols_sz {
        append_spaces(out, cols_sz - used);
    }
    out.push_str("\x1b[0m");
}

impl Editor {
    fn selection_bounds(&self) -> (usize, usize, usize, usize) {
        let b = &self.bufs[self.active];
        let mut ar = self.sel_row.min(b.lines.len() - 1);
        let mut ac = buffer::utf8_clamp(&b.lines[ar], self.sel_col);
        let mut br = b.row.min(b.lines.len() - 1);
        let mut bc = buffer::utf8_clamp(&b.lines[br], b.col);
        if ar > br || (ar == br && ac > bc) {
            std::mem::swap(&mut ar, &mut br);
            std::mem::swap(&mut ac, &mut bc);
        }
        (ar, ac, br, bc)
    }

    fn is_pristine_scratch(&self) -> bool {
        let b = &self.bufs[self.active];
        self.bufs.len() == 1
            && b.filename.is_none()
            && !b.dirty
            && b.file_stat.is_none()
            && b.lines.len() == 1
            && b.lines[0].is_empty()
    }

    #[allow(unused_assignments)]
    fn render_editor(&mut self, out: &mut String) {
        let rows = term::term_height();
        let cols = term::term_width().max(4);
        out.push_str("\x1b[?25l");
        if self.show_help {
            render_help(self, out, rows, cols);
            return;
        }
        let (sel_r1, sel_c1, sel_r2, sel_c2, have_sel) = if self.sel_active {
            let (r1, c1, r2, c2) = self.selection_bounds();
            if !(r1 == r2 && c1 == c2) {
                (r1, c1, r2, c2, true)
            } else {
                (0, 0, 0, 0, false)
            }
        } else {
            (0, 0, 0, 0, false)
        };
        let pristine = self.is_pristine_scratch();
        let tab_h = if self.bufs.len() > 1 { 1 } else { 0 };
        if tab_h > 0 {
            render_tabline(self, out, cols);
        }
        let action_h = if rows >= 3 { 1 } else { 0 };
        let text_rows = (rows - 1 - tab_h - action_h).max(1) as usize;

        let mut cur_vx = 0usize;
        let mut cur_row = 0usize;
        let mut cur_row_off = 0usize;
        let mut cur_hscroll = 0usize;
        let mut lw = 0usize;
        let mut ruler = String::new();
        let mut ruler_w = 0usize;
        let mut dirty = false;
        let mut crlf = false;
        let mut invalid_utf8 = false;
        let mut binary = false;
        let mut syn_name = "text";

        {
            let b = &mut self.bufs[self.active];
            buffer::sync_syntax(b);
            if b.row >= b.lines.len() {
                b.row = b.lines.len().saturating_sub(1);
            }
            let cur_line = &b.lines[b.row];
            cur_vx = buffer::visual_width(cur_line, b.col, b.tab_width);
            let mut cur_cw = 1usize;
            if b.col < cur_line.len() {
                let (cp, _) = buffer::utf8_decode(cur_line, b.col);
                if cp == '\t' as u32 {
                    let tw = if b.tab_width > 0 { b.tab_width } else { 4 };
                    cur_cw = tw - (cur_vx % tw);
                } else {
                    cur_cw = buffer::char_width_cp(
                        cp,
                        &cur_line[b.col..(b.col + 1).min(cur_line.len())],
                    );
                }
            }

            lw = lineno_width(b);
            let avail = (cols as i64 - lw as i64).max(1) as usize;
            let text_w = avail;

            if b.row < b.row_off {
                b.row_off = b.row;
            }
            if b.row >= b.row_off + text_rows {
                b.row_off = b.row - text_rows + 1;
            }
            if b.row_off > b.lines.len().saturating_sub(1) {
                b.row_off = b.lines.len().saturating_sub(1);
            }
            if cur_vx < b.hscroll {
                b.hscroll = cur_vx;
            }
            if cur_vx >= b.hscroll + text_w {
                b.hscroll = cur_vx - text_w + 1;
            }
            if cur_cw > 1 && cur_vx + cur_cw > b.hscroll + text_w && cur_cw <= text_w {
                b.hscroll = cur_vx + cur_cw - text_w;
            }

            for r in 0..text_rows {
                let idx = b.row_off + r;
                cursor_to(out, tab_h + r as i32 + 1, 1);
                let is_cur = idx == b.row;
                let row_bg = if is_cur && self.cursorline && idx < b.lines.len() {
                    236
                } else {
                    0
                };
                out.push_str("\x1b[0m");
                if row_bg != 0 {
                    out.push_str("\x1b[48;5;236m");
                }
                out.push_str("\x1b[K");
                if idx >= b.lines.len() {
                    if lw > 0 {
                        append_spaces(out, lw);
                    }
                    out.push_str("\x1b[38;5;75m~\x1b[0m");
                    continue;
                }
                if lw > 0 {
                    let mut num = idx + 1;
                    if b.relative_linenos && idx != b.row {
                        num = if idx > b.row {
                            idx - b.row
                        } else {
                            b.row - idx
                        };
                    }
                    if is_cur {
                        out.push_str("\x1b[1;38;5;252m");
                    } else {
                        out.push_str("\x1b[38;5;240m");
                    }
                    if row_bg != 0 {
                        out.push_str("\x1b[48;5;236m");
                    }
                    let numbuf = format!("{:>width$} ", num, width = lw.saturating_sub(1));
                    out.push_str(&numbuf);
                    if row_bg != 0 {
                        out.push_str("\x1b[0;48;5;236m");
                    } else {
                        out.push_str("\x1b[0m");
                    }
                }
                let mut row_sel = false;
                let mut hs = 0usize;
                let mut he = 0usize;
                let llen = b.lines[idx].len();
                if have_sel && idx >= sel_r1 && idx <= sel_r2 {
                    hs = if idx == sel_r1 { sel_c1 } else { 0 };
                    he = if idx == sel_r2 { sel_c2 } else { llen };
                    hs = hs.min(llen);
                    he = he.min(llen);
                    if hs < he {
                        row_sel = true;
                    }
                }
                if b.syntax.is_some() && llen > 0 {
                    let syn = b.syntax.unwrap();
                    buffer::ensure_tok_kinds(b, llen);
                    let st = if idx > 0 {
                        b.syn_states.get(idx - 1).copied().unwrap_or(0)
                    } else {
                        0
                    };
                    let _ = syntax_lex_line(syn, &b.lines[idx], st, &mut b.tok_kinds[..llen]);
                    let kinds = &b.tok_kinds[..llen];
                    render_line_clipped(
                        out,
                        &b.lines[idx],
                        Some(kinds),
                        b.hscroll,
                        text_w,
                        row_sel,
                        hs,
                        he,
                        row_bg,
                        b.tab_width,
                    );
                } else {
                    render_line_clipped(
                        out,
                        &b.lines[idx],
                        None,
                        b.hscroll,
                        text_w,
                        row_sel,
                        hs,
                        he,
                        row_bg,
                        b.tab_width,
                    );
                }
            }

            let pos = if b.row_off == 0 && b.lines.len() <= text_rows {
                "All".to_string()
            } else if b.row_off == 0 {
                "Top".to_string()
            } else if b.row_off + text_rows >= b.lines.len() {
                "Bot".to_string()
            } else {
                format!("{}%", ((b.row + 1) as u64 * 100) / b.lines.len() as u64)
            };
            ruler = format!("{},{}  {}", b.row + 1, cur_vx + 1, pos);
            ruler_w = display_width_n(ruler.as_bytes());
            cur_row = b.row;
            cur_row_off = b.row_off;
            cur_hscroll = b.hscroll;
            dirty = b.dirty;
            crlf = b.crlf;
            invalid_utf8 = b.invalid_utf8;
            binary = b.binary;
            syn_name = syntax::syntax_name(b.syntax);
        }

        let cols_sz = cols as usize;
        if action_h > 0 {
            render_action_bar(out, rows - 1, cols_sz);
        }
        let status_row = rows;
        cursor_to(out, status_row, 1);
        out.push_str("\x1b[0m\x1b[K");

        let mut show_prompt_cursor = false;
        let mut prompt_cursor_col = 1i32;
        let mut confirm_active = false;
        if matches!(
            self.prompt,
            PromptKind::ConfirmQuit
                | PromptKind::ConfirmDiscard
                | PromptKind::ConfirmOverwrite
                | PromptKind::ConfirmBinary
                | PromptKind::ConfirmRecover
        ) {
            confirm_active = true;
            out.push_str("\x1b[38;5;214m");
            let msg = match self.prompt {
                PromptKind::ConfirmQuit => "(y) Simpan lalu keluar  (n) Keluar tanpa simpan",
                PromptKind::ConfirmOverwrite => {
                    if self.pending_save_path.is_empty() {
                        "(y) Timpa file yang berubah di disk  (n) Batal"
                    } else {
                        "(y) Timpa file yang berubah di disk  (n) Batal"
                    }
                }
                PromptKind::ConfirmBinary => "(y) Buka file biner sebagai teks  (n) Batal",
                PromptKind::ConfirmRecover => "(y) Pulihkan dari swap  (n) Buang swap",
                _ => "(y/n) Buang perubahan?",
            };
            append_clipped(out, msg.as_bytes(), cols_sz.saturating_sub(1));
            out.push_str("\x1b[0m");
        } else if self.prompt != PromptKind::None {
            let label = prompt_label(self.prompt);
            let label_w = display_width_n(label.as_bytes());
            let max_txt = if cols_sz > label_w {
                cols_sz - label_w
            } else {
                1
            };
            let mut start = 0usize;
            while start < self.prompt_cursor
                && display_width_n(&self.prompt_buf[start..self.prompt_cursor]) > max_txt
            {
                start = buffer::utf8_next(&self.prompt_buf, start);
            }
            let before_cursor_w = display_width_n(&self.prompt_buf[start..self.prompt_cursor]);
            out.push_str("\x1b[38;5;252m");
            append_clipped(out, label.as_bytes(), cols_sz);
            append_clipped(out, &self.prompt_buf[start..self.prompt_len], max_txt);
            out.push_str("\x1b[0m");
            show_prompt_cursor = true;
            prompt_cursor_col = (label_w + before_cursor_w + 1).min(cols as usize) as i32;
        } else {
            let mut left_error = false;
            let left: String = if !self.status.is_empty() {
                left_error = self.status_error;
                self.status.clone()
            } else {
                let mut extras = String::new();
                if syn_name != "text" {
                    let _ = write!(extras, " [{}]", syn_name);
                } else {
                    extras.push_str(" [text]");
                }
                if dirty {
                    extras.push_str(" [+]");
                }
                if crlf {
                    extras.push_str(" [CRLF]");
                }
                if invalid_utf8 {
                    extras.push_str(" [!UTF8]");
                }
                if binary {
                    extras.push_str(" [BIN]");
                }
                if pristine && !have_sel {
                    extras.push_str("  ketik langsung · Ctrl+E perintah · F1 bantuan");
                }
                format!(
                    "{}{}",
                    if have_sel {
                        "-- VISUAL --"
                    } else {
                        "-- INSERT --"
                    },
                    extras
                )
            };
            let left_w = display_width_n(left.as_bytes());
            let mut right_total = ruler_w + 1;
            if right_total > cols_sz {
                right_total = cols_sz;
            }
            let max_left = cols_sz - right_total;
            let clipped = left_w > max_left;
            out.push_str(if left_error {
                "\x1b[38;5;203m"
            } else {
                "\x1b[38;5;250m"
            });
            append_clipped(out, left.as_bytes(), max_left);
            out.push_str("\x1b[0m");
            let left_used = if clipped { max_left } else { left_w };
            let pad = if cols_sz > left_used + right_total {
                cols_sz - left_used - right_total
            } else {
                0
            };
            append_spaces(out, pad);
            if right_total > 0 {
                out.push_str("\x1b[38;5;252m");
                if right_total >= ruler_w + 1 {
                    out.push_str(&ruler);
                    out.push(' ');
                } else {
                    append_clipped(out, ruler.as_bytes(), right_total);
                }
                out.push_str("\x1b[0m");
            }
        }

        if show_prompt_cursor {
            cursor_to(out, status_row, prompt_cursor_col);
            out.push_str("\x1b[6 q\x1b[?25h");
        } else if !confirm_active {
            let cur_col = (lw + cur_vx.saturating_sub(cur_hscroll) + 1).min(cols as usize);
            cursor_to(
                out,
                tab_h + (cur_row - cur_row_off) as i32 + 1,
                cur_col as i32,
            );
            out.push_str("\x1b[6 q\x1b[?25h");
        }
    }
}

fn io_err_msg(e: &std::io::Error) -> String {
    let s = e.to_string();
    match s.find(" (os error") {
        Some(i) => s[..i].to_string(),
        None => s,
    }
}

fn same_file_identity(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    if let (Ok(ca), Ok(cb)) = (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        return ca == cb;
    }
    use std::os::unix::fs::MetadataExt;
    match (std::fs::metadata(a), std::fs::metadata(b)) {
        (Ok(ma), Ok(mb)) => ma.dev() == mb.dev() && ma.ino() == mb.ino(),
        _ => false,
    }
}

impl Editor {
    pub fn new() -> Self {
        Editor {
            bufs: vec![Buffer::new()],
            active: 0,
            prompt: PromptKind::None,
            prompt_buf: Vec::new(),
            prompt_len: 0,
            prompt_cursor: 0,
            last_find: Vec::new(),
            status: String::new(),
            status_error: false,
            show_help: false,
            help_offset: 0,
            should_quit: false,
            pending: PendingAction::None,
            pending_path: String::new(),
            pending_save_path: String::new(),
            pending_save_changed: false,
            pending_new_tab: false,
            pending_quiet_missing: false,
            sel_active: false,
            sel_row: 0,
            sel_col: 0,
            clipboard: Vec::new(),
            history: Vec::new(),
            history_pos: 0,
            auto_indent: true,
            auto_close: true,
            cursorline: false,
            tab_width: 4,
            quit_after_save: false,
            discard_on_exit: false,
            saved: Config::default(),
        }
    }

    pub fn apply_config(&mut self, cfg: Config) {
        self.saved = cfg.clone();
        self.cursorline = cfg.cursorline;
        self.auto_indent = cfg.autoindent;
        self.auto_close = cfg.autoclose;
        self.tab_width = if cfg.tabwidth >= 1 && cfg.tabwidth <= 16 {
            cfg.tabwidth
        } else {
            4
        };
        for b in &mut self.bufs {
            b.show_linenos = cfg.linenos;
            b.relative_linenos = cfg.relativenumber;
            b.tab_width = self.tab_width;
        }
        let syntax = cfg.syntax.clone();
        let _ = self.set_syntax(&syntax);
    }

    fn set_status(&mut self, error: bool, msg: String) {
        self.status_error = error;
        self.status = msg;
    }

    fn set_syntax(&mut self, name: &str) -> bool {
        let key = name.trim().to_ascii_lowercase();
        if key.is_empty() {
            return false;
        }
        if key == "auto" {
            let b = &mut self.bufs[self.active];
            b.syntax_forced = false;
            b.syntax = None;
            buffer::syn_invalidate(b);
            self.detect_syntax();
            return true;
        }
        if matches!(key.as_str(), "off" | "none" | "plain" | "text") {
            let b = &mut self.bufs[self.active];
            b.syntax = None;
            b.syntax_forced = true;
            buffer::syn_invalidate(b);
            return true;
        }
        let Some(syn) = syntax::syntax_find(&key) else {
            return false;
        };
        let b = &mut self.bufs[self.active];
        b.syntax = Some(syn);
        b.syntax_forced = true;
        buffer::syn_invalidate(b);
        true
    }

    pub fn editor_set_syntax(&mut self, name: &str) -> bool {
        self.set_syntax(name)
    }

    fn detect_syntax(&mut self) {
        let syn = {
            let b = &self.bufs[self.active];
            if b.syntax_forced {
                return;
            }
            let first: &[u8] = if b.lines.is_empty() { &[] } else { &b.lines[0] };
            syntax::syntax_detect(b.filename.as_deref(), first)
        };
        let b = &mut self.bufs[self.active];
        let same = match (syn, b.syntax) {
            (Some(a), Some(c)) => std::ptr::eq(a, c),
            (None, None) => true,
            _ => false,
        };
        if !same {
            b.syntax = syn;
            buffer::syn_invalidate(b);
        }
    }

    fn add_tab(&mut self, filename: Option<String>) -> usize {
        let (show, rel, forced, syn) = {
            let src = &self.bufs[self.active];
            (
                src.show_linenos,
                src.relative_linenos,
                src.syntax_forced,
                src.syntax,
            )
        };
        let mut dst = Buffer::new();
        dst.show_linenos = show;
        dst.relative_linenos = rel;
        dst.tab_width = if self.tab_width > 0 {
            self.tab_width
        } else {
            4
        };
        if forced {
            dst.syntax = syn;
            dst.syntax_forced = true;
        }
        dst.filename = filename.filter(|s| !s.is_empty());
        self.bufs.push(dst);
        self.active = self.bufs.len() - 1;
        self.sel_active = false;
        self.show_help = false;
        self.detect_syntax();
        self.active
    }

    fn switch_tab(&mut self, idx: usize) {
        if idx >= self.bufs.len() || idx == self.active {
            return;
        }
        self.active = idx;
        self.sel_active = false;
        self.show_help = false;
        self.prompt = PromptKind::None;
        self.prompt_cursor = 0;
        self.set_status(false, String::new());
    }

    fn next_tab(&mut self) {
        if self.bufs.len() > 1 {
            self.switch_tab((self.active + 1) % self.bufs.len());
        }
    }

    fn prev_tab(&mut self) {
        if self.bufs.len() > 1 {
            let idx = if self.active == 0 {
                self.bufs.len() - 1
            } else {
                self.active - 1
            };
            self.switch_tab(idx);
        }
    }

    fn close_tab_now(&mut self) {
        if self.bufs.len() <= 1 {
            self.should_quit = true;
            return;
        }
        let idx = self.active;
        if let Some(name) = self.bufs[idx].filename.clone() {
            let _ = swap::swap_remove_for(&name);
        }
        self.bufs.remove(idx);
        if self.active >= self.bufs.len() {
            self.active = self.bufs.len() - 1;
        }
        self.sel_active = false;
        self.show_help = false;
        self.prompt = PromptKind::None;
        self.prompt_cursor = 0;
        self.quit_after_save = false;
        self.set_status(false, "Tab ditutup".to_string());
    }

    fn close_tab_with_status(&mut self, msg: String) {
        self.close_tab_now();
        self.status = msg;
        self.status_error = true;
    }

    fn close_tab_request(&mut self) {
        if self.bufs.len() <= 1 {
            self.do_quit();
            return;
        }
        if self.bufs[self.active].dirty {
            self.pending = PendingAction::CloseTab;
            self.prompt = PromptKind::ConfirmDiscard;
        } else {
            self.close_tab_now();
        }
    }

    fn reset_to_new(&mut self, filename: Option<String>) {
        {
            let b = &mut self.bufs[self.active];
            b.reset();
            b.filename = filename.filter(|s| !s.is_empty());
        }
        self.prompt = PromptKind::None;
        self.prompt_cursor = 0;
        self.show_help = false;
        self.sel_active = false;
        {
            let b = &mut self.bufs[self.active];
            buffer::syn_invalidate(b);
        }
        self.detect_syntax();
    }

    fn open_path_current(&mut self, path: &str, quiet_missing: bool) -> bool {
        if path.is_empty() {
            self.set_status(true, "Path kosong".to_string());
            return false;
        }
        match std::fs::metadata(path) {
            Ok(md) => {
                if md.is_dir() {
                    self.set_status(true, format!("{} adalah folder", path));
                    return false;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && quiet_missing => {
                self.reset_to_new(Some(path.to_string()));
                self.status.clear();
                self.status_error = false;
                return true;
            }
            Err(e) => {
                self.set_status(true, format!("Gagal membuka {}: {}", path, io_err_msg(&e)));
                return false;
            }
        }
        if let Err(e) = self.bufs[self.active].load(path) {
            self.set_status(true, e);
            return false;
        }
        {
            let b = &mut self.bufs[self.active];
            b.filename = Some(path.to_string());
            b.last_swap_ms = 0;
            b.last_swap_version = 0;
            buffer::syn_invalidate(b);
        }
        self.prompt = PromptKind::None;
        self.prompt_cursor = 0;
        self.show_help = false;
        self.sel_active = false;
        self.detect_syntax();
        self.status.clear();
        self.status_error = false;
        true
    }

    fn cancel_pending_open(&mut self) {
        let new_tab = self.pending_new_tab;
        self.pending = PendingAction::None;
        self.pending_new_tab = false;
        self.pending_quiet_missing = false;
        self.pending_path.clear();
        if new_tab {
            self.close_tab_now();
        }
        self.set_status(false, "Dibatalkan".to_string());
    }

    fn recover_into_current(&mut self, path: &str, quiet_missing: bool) -> bool {
        let mut exists = false;
        match std::fs::metadata(path) {
            Ok(md) => {
                if md.is_dir() {
                    self.set_status(true, format!("{} adalah folder", path));
                    return false;
                }
                exists = true;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                self.set_status(true, format!("Gagal membuka {}: {}", path, io_err_msg(&e)));
                return false;
            }
        }
        if exists {
            if !self.open_path_current(path, false) {
                return false;
            }
        } else {
            if !quiet_missing {
                self.set_status(
                    true,
                    format!("Gagal membuka {}: No such file or directory", path),
                );
                return false;
            }
            self.reset_to_new(Some(path.to_string()));
        }
        let recovered = swap::swap_load_into(&mut self.bufs[self.active], path);
        if !matches!(recovered, Ok(true)) {
            if exists {
                let b = &mut self.bufs[self.active];
                b.refresh_file_stat(path);
            }
            self.detect_syntax();
            self.set_status(
                true,
                format!("Swap gagal dimuat; memakai isi file: {}", path),
            );
            return true;
        }
        {
            let b = &mut self.bufs[self.active];
            b.filename = Some(path.to_string());
            if exists {
                b.refresh_file_stat(path);
            }
            b.dirty = true;
            b.last_swap_ms = 0;
            b.last_swap_version = 0;
            buffer::syn_invalidate(b);
        }
        self.prompt = PromptKind::None;
        self.prompt_cursor = 0;
        self.show_help = false;
        self.sel_active = false;
        self.detect_syntax();
        self.set_status(false, format!("Dipulihkan dari swap: {}", path));
        true
    }

    fn open_start(
        &mut self,
        path: &str,
        quiet_missing: bool,
        new_tab: bool,
        check_binary: bool,
        check_recover: bool,
    ) -> bool {
        if path.is_empty() {
            self.set_status(true, "Path kosong".to_string());
            return false;
        }
        let expanded = expand_tilde_path(path);
        let path = expanded.as_str();
        let md = std::fs::metadata(path).ok();
        let exists = md.is_some();
        if check_binary && exists && !md.as_ref().map(|m| m.is_dir()).unwrap_or(false) {
            match Buffer::detect_binary(path) {
                Ok(true) => {
                    self.pending_path = path.to_string();
                    self.pending_new_tab = new_tab;
                    self.pending_quiet_missing = quiet_missing;
                    self.pending = PendingAction::Binary;
                    self.prompt = PromptKind::ConfirmBinary;
                    self.prompt_len = 0;
                    self.prompt_cursor = 0;
                    return true;
                }
                Ok(false) => {}
                Err(e) => {
                    self.set_status(true, e);
                    return false;
                }
            }
        }
        if check_recover && (exists || quiet_missing) && swap::swap_exists_for(path) {
            self.pending_path = path.to_string();
            self.pending_new_tab = new_tab;
            self.pending_quiet_missing = quiet_missing;
            self.pending = PendingAction::Recover;
            self.prompt = PromptKind::ConfirmRecover;
            self.prompt_len = 0;
            self.prompt_cursor = 0;
            return true;
        }
        self.pending_new_tab = false;
        self.pending_quiet_missing = false;
        self.open_path_current(path, quiet_missing)
    }

    pub fn editor_open_path(&mut self, path: &str, quiet_missing: bool) {
        let _ = self.open_start(path, quiet_missing, false, true, true);
    }

    fn do_save_internal(&mut self, path: &str, force: bool) {
        if path.is_empty() {
            self.quit_after_save = false;
            self.set_status(true, "Nama file kosong".to_string());
            return;
        }
        let expanded = expand_tilde_path(path);
        let path = expanded.as_str();
        if !force {
            let old = self.bufs[self.active].filename.clone();
            let same_as_current = old
                .as_deref()
                .map(|o| same_file_identity(o, path))
                .unwrap_or(false);
            let changed = same_as_current && self.bufs[self.active].file_changed(path);
            let target_exists = std::fs::metadata(path).is_ok();
            if changed || (target_exists && !same_as_current) {
                self.pending_save_path = path.to_string();
                self.pending_save_changed = changed;
                self.prompt = PromptKind::ConfirmOverwrite;
                self.prompt_cursor = 0;
                self.prompt_len = 0;
                return;
            }
        }
        let quit_after = self.quit_after_save;
        self.quit_after_save = false;
        let old_name = self.bufs[self.active].filename.clone();
        let save_result = self.bufs[self.active].save(path);
        if let Err(e) = save_result {
            self.set_status(true, format!("Gagal simpan: {}", e));
            return;
        }
        {
            let b = &mut self.bufs[self.active];
            b.filename = Some(path.to_string());
            b.last_swap_ms = 0;
            b.last_swap_version = 0;
        }
        if let Some(old) = old_name {
            if old != path && !same_file_identity(&old, path) {
                let _ = swap::swap_remove_for(&old);
            }
        }
        let _ = swap::swap_remove_for(path);
        self.detect_syntax();
        self.set_status(false, format!("Tersimpan: {}", path));
        if quit_after {
            self.continue_quit();
        }
    }

    fn do_save(&mut self, path: &str) {
        self.do_save_internal(path, false);
    }

    fn continue_quit(&mut self) {
        for i in 0..self.bufs.len() {
            if !self.bufs[i].dirty {
                continue;
            }
            self.active = i;
            self.sel_active = false;
            self.show_help = false;
            self.prompt = PromptKind::None;
            self.prompt_cursor = 0;
            self.quit_after_save = true;
            if let Some(name) = self.bufs[i].filename.clone() {
                self.do_save_internal(&name, false);
            } else {
                self.prompt_start(PromptKind::SaveAs, None);
            }
            return;
        }
        self.quit_after_save = false;
        self.should_quit = true;
    }

    fn prompt_start(&mut self, kind: PromptKind, prefill: Option<&str>) {
        self.prompt = kind;
        self.prompt_buf.clear();
        if let Some(p) = prefill {
            let mut n = p.len().min(PROMPT_MAX - 1);
            while n > 0 && !p.is_char_boundary(n) {
                n -= 1;
            }
            self.prompt_buf.extend_from_slice(&p.as_bytes()[..n]);
        }
        self.prompt_len = self.prompt_buf.len();
        self.prompt_cursor = self.prompt_len;
        self.history_pos = self.history.len();
    }

    fn execute_pending(&mut self) {
        let pending = self.pending;
        self.pending = PendingAction::None;
        match pending {
            PendingAction::CloseTab => self.close_tab_now(),
            _ => {}
        }
    }

    fn sel_clear(&mut self) {
        self.sel_active = false;
    }

    fn sel_begin(&mut self) {
        if !self.sel_active {
            let b = &self.bufs[self.active];
            self.sel_row = b.row;
            self.sel_col = b.col;
            self.sel_active = true;
        }
    }

    fn sel_finish(&mut self) {
        if !self.sel_active {
            return;
        }
        let (r1, c1, r2, c2) = self.selection_bounds();
        if r1 == r2 && c1 == c2 {
            self.sel_active = false;
        }
    }

    fn clipboard_set(&mut self, data: &[u8]) {
        self.clipboard.clear();
        self.clipboard.extend_from_slice(data);
    }

    fn range_text(
        b: &Buffer,
        r1: usize,
        c1: usize,
        r2: usize,
        c2: usize,
        trailing_nl: bool,
    ) -> Vec<u8> {
        let mut out = Vec::new();
        for r in r1..=r2 {
            let llen = b.lines[r].len();
            let start = if r == r1 { c1.min(llen) } else { 0 };
            let end = if r == r2 { c2.min(llen) } else { llen };
            if end > start {
                out.extend_from_slice(&b.lines[r][start..end]);
            }
            if r < r2 {
                out.push(b'\n');
            }
        }
        if trailing_nl {
            out.push(b'\n');
        }
        out
    }

    fn copy_selection(&mut self) -> usize {
        if !self.sel_active {
            return 0;
        }
        let (r1, c1, r2, c2) = self.selection_bounds();
        if r1 == r2 && c1 == c2 {
            self.sel_clear();
            return 0;
        }
        let txt = {
            let b = &self.bufs[self.active];
            let trailing = r2 + 1 == b.lines.len() && c2 >= b.lines[r2].len() && b.trailing_newline;
            Self::range_text(b, r1, c1, r2, c2, trailing)
        };
        let len = txt.len();
        self.clipboard_set(&txt);
        len
    }

    fn copy_current_line(&mut self) -> usize {
        let (line_bytes, nl) = {
            let b = &mut self.bufs[self.active];
            if b.row >= b.lines.len() {
                b.row = b.lines.len().saturating_sub(1);
            }
            let line = &b.lines[b.row];
            (
                line.clone(),
                b.row + 1 < b.lines.len() || b.trailing_newline,
            )
        };
        let mut tmp = line_bytes;
        if nl {
            tmp.push(b'\n');
        }
        let len = tmp.len();
        self.clipboard_set(&tmp);
        len
    }

    fn delete_selection(&mut self) -> bool {
        if !self.sel_active {
            return false;
        }
        let (r1, c1, r2, c2) = self.selection_bounds();
        self.sel_clear();
        if r1 == r2 && c1 == c2 {
            return false;
        }
        self.bufs[self.active].delete_range(r1, c1, r2, c2);
        true
    }

    fn cut_current_line(&mut self) {
        self.copy_current_line();
        self.bufs[self.active].delete_line();
        self.sel_clear();
        self.set_status(false, "Baris dipotong".to_string());
    }

    fn paste_clipboard(&mut self) {
        if self.clipboard.is_empty() {
            self.set_status(false, "Clipboard kosong".to_string());
            return;
        }
        self.delete_selection();
        let data = self.clipboard.clone();
        self.bufs[self.active].insert_text(&data);
        self.sel_clear();
        self.set_status(false, format!("Ditempel {} karakter", data.len()));
    }

    fn duplicate_selection_or_line(&mut self) {
        if !self.sel_active {
            self.bufs[self.active].duplicate_line();
            return;
        }
        let (r1, c1, r2, c2) = self.selection_bounds();
        if r1 == r2 && c1 == c2 {
            self.sel_clear();
            self.bufs[self.active].duplicate_line();
            return;
        }
        let txt = {
            let b = &self.bufs[self.active];
            Self::range_text(b, r1, c1, r2, c2, false)
        };
        {
            let b = &mut self.bufs[self.active];
            b.set_cursor(r2, c2);
        }
        self.sel_clear();
        self.bufs[self.active].insert_text(&txt);
    }

    fn do_quit(&mut self) {
        let any_dirty = self.bufs.iter().any(|b| b.dirty);
        if any_dirty {
            self.prompt = PromptKind::ConfirmQuit;
        } else {
            self.should_quit = true;
        }
    }

    fn do_open_request(&mut self, path: &str) {
        if path.is_empty() {
            self.set_status(true, "Path kosong".to_string());
            return;
        }
        if self.is_pristine_scratch() {
            let _ = self.open_start(path, false, false, true, true);
            return;
        }
        let old_active = self.active;
        self.add_tab(None);
        if !self.open_start(path, false, true, true, true) {
            self.bufs.pop();
            self.active = old_active;
        }
    }

    fn do_new_request(&mut self, path: Option<&str>) {
        let expanded = path.map(expand_tilde_path);
        let p = expanded.as_deref();
        if self.is_pristine_scratch() {
            self.reset_to_new(p.map(|s| s.to_string()));
        } else {
            self.add_tab(p.map(|s| s.to_string()));
        }
        if let Some(path) = p {
            self.set_status(false, format!("Buffer baru: {}", path));
        } else {
            self.set_status(false, "Buffer baru".to_string());
        }
    }

    fn do_find(&mut self, forward: bool, skip_current: bool) -> bool {
        if self.last_find.is_empty() {
            self.set_status(true, "Belum ada query pencarian".to_string());
            return false;
        }
        let query = self.last_find.clone();
        let found = {
            let b = &self.bufs[self.active];
            if forward {
                b.find_next(&query, skip_current)
            } else {
                b.find_prev(&query, skip_current)
            }
        };
        let Some(found) = found else {
            self.set_status(
                true,
                format!("Tidak ditemukan: {}", String::from_utf8_lossy(&query)),
            );
            return false;
        };
        let vx = {
            let b = &mut self.bufs[self.active];
            b.set_cursor(found.row, found.col);
            buffer::visual_width(&b.lines[found.row], found.col, b.tab_width)
        };
        self.sel_clear();
        self.set_status(
            false,
            format!("Ditemukan di baris {}, kolom {}", found.row + 1, vx + 1),
        );
        true
    }

    fn find_query(&mut self, query: &[u8], skip_current: bool) -> bool {
        if query.is_empty() {
            self.set_status(true, "Query kosong".to_string());
            return false;
        }
        let n = query.len().min(255);
        self.last_find = query[..n].to_vec();
        self.do_find(true, skip_current)
    }

    fn goto_command(&mut self, raw: &str) {
        let s = raw.trim_matches(|c| c == ' ' || c == '\t');
        let bytes = s.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == 0 {
            self.set_status(true, "Nomor baris tidak valid".to_string());
            return;
        }
        let line: usize = match s[..i].parse() {
            Ok(v) if v > 0 => v,
            _ => {
                self.set_status(true, "Nomor baris tidak valid".to_string());
                return;
            }
        };
        let mut col: usize = 0;
        let rest = &s[i..];
        if rest.starts_with(',') || rest.starts_with(':') {
            let cs = &rest[1..];
            let mut j = 0usize;
            let cb = cs.as_bytes();
            while j < cb.len() && cb[j].is_ascii_digit() {
                j += 1;
            }
            if j == 0 {
                self.set_status(true, "Nomor baris tidak valid".to_string());
                return;
            }
            col = match cs[..j].parse() {
                Ok(v) if v > 0 => v,
                _ => {
                    self.set_status(true, "Nomor baris tidak valid".to_string());
                    return;
                }
            };
            let tail = cs[j..].trim_matches(|c| c == ' ' || c == '\t');
            if !tail.is_empty() {
                self.set_status(true, "Nomor baris tidak valid".to_string());
                return;
            }
        } else {
            let tail = rest.trim_matches(|c| c == ' ' || c == '\t');
            if !tail.is_empty() {
                self.set_status(true, "Nomor baris tidak valid".to_string());
                return;
            }
        }
        let b = &mut self.bufs[self.active];
        let row = (line - 1).min(b.lines.len() - 1);
        let c = if col > 0 {
            let target_vx = col - 1;
            let line_bytes = &b.lines[row];
            let mut vx = 0usize;
            let mut idx = 0usize;
            while idx < line_bytes.len() && vx < target_vx {
                let (cp, n) = buffer::utf8_decode(line_bytes, idx);
                if cp == '\t' as u32 {
                    let tw = if b.tab_width > 0 { b.tab_width } else { 4 };
                    vx += tw - (vx % tw);
                } else {
                    vx += buffer::char_width_cp(
                        cp,
                        &line_bytes[idx..(idx + n).min(line_bytes.len())],
                    );
                }
                idx += n;
            }
            idx
        } else {
            0
        };
        b.set_cursor(row, c);
        self.sel_clear();
        self.set_status(false, String::new());
    }

    fn save_request(&mut self) {
        if let Some(name) = self.bufs[self.active].filename.clone() {
            self.do_save(&name);
        } else {
            self.prompt_start(PromptKind::SaveAs, None);
        }
    }

    fn move_lines_request(&mut self, dir: i32) {
        let (r1, r2) = if self.sel_active {
            let (a, _, c, _) = self.selection_bounds();
            (a, c)
        } else {
            let b = &self.bufs[self.active];
            (b.row, b.row)
        };
        let len = self.bufs[self.active].lines.len();
        if (dir < 0 && r1 == 0) || (dir > 0 && r2 + 1 >= len) {
            return;
        }
        self.bufs[self.active].move_lines(r1, r2, dir);
        if self.sel_active {
            if dir < 0 {
                self.sel_row = self.sel_row.saturating_sub(1);
            } else {
                self.sel_row += 1;
            }
            self.sel_finish();
        }
    }

    fn prompt_set_text(&mut self, text: &str) {
        let mut n = text.len().min(PROMPT_MAX - 1);
        while n > 0 && !text.is_char_boundary(n) {
            n -= 1;
        }
        self.prompt_buf.clear();
        self.prompt_buf.extend_from_slice(&text.as_bytes()[..n]);
        self.prompt_len = n;
        self.prompt_cursor = n;
    }

    fn history_push(&mut self, line: &str) {
        if line.is_empty() {
            return;
        }
        if self.history.last().map(|s| s.as_str()) == Some(line) {
            self.history_pos = self.history.len();
            return;
        }
        if self.history.len() < HISTORY_MAX {
            self.history.push(line.to_string());
        } else {
            self.history.remove(0);
            self.history.push(line.to_string());
        }
        self.history_pos = self.history.len();
    }

    fn prompt_delete_at_cursor(&mut self) {
        if self.prompt_cursor >= self.prompt_len {
            return;
        }
        let next = buffer::utf8_next(&self.prompt_buf, self.prompt_cursor);
        let n = next - self.prompt_cursor;
        self.prompt_buf
            .drain(self.prompt_cursor..self.prompt_cursor + n);
        self.prompt_len -= n;
    }

    fn prompt_backspace(&mut self) {
        if self.prompt_cursor == 0 {
            return;
        }
        let prev = buffer::utf8_prev(&self.prompt_buf[..self.prompt_len], self.prompt_cursor);
        let n = self.prompt_cursor - prev;
        self.prompt_buf.drain(prev..self.prompt_cursor);
        self.prompt_len -= n;
        self.prompt_cursor = prev;
    }

    fn prompt_delete_word_left(&mut self) {
        let mut p = self.prompt_cursor;
        while p > 0 {
            let prev = buffer::utf8_prev(&self.prompt_buf[..self.prompt_len], p);
            if !self.prompt_buf[prev].is_ascii_whitespace() {
                break;
            }
            p = prev;
        }
        while p > 0 {
            let prev = buffer::utf8_prev(&self.prompt_buf[..self.prompt_len], p);
            if self.prompt_buf[prev].is_ascii_whitespace() {
                break;
            }
            p = prev;
        }
        if p == self.prompt_cursor {
            return;
        }
        let n = self.prompt_cursor - p;
        self.prompt_buf.drain(p..self.prompt_cursor);
        self.prompt_len -= n;
        self.prompt_cursor = p;
    }

    fn complete_from_choices(&mut self, start: usize, choices: &[&str], add_space: bool) {
        if start > self.prompt_len || choices.is_empty() {
            return;
        }
        let prefix = self.prompt_buf[start..self.prompt_len].to_vec();
        let mut common: Vec<u8> = Vec::new();
        let mut single: Option<&str> = None;
        let mut matches = 0usize;
        for &choice in choices {
            let cb = choice.as_bytes();
            if cb.len() < prefix.len() || &cb[..prefix.len()] != prefix.as_slice() {
                continue;
            }
            if matches == 0 {
                common = cb.to_vec();
                single = Some(choice);
            } else {
                let k = common
                    .iter()
                    .zip(cb.iter())
                    .take_while(|(a, b)| a == b)
                    .count();
                common.truncate(k);
            }
            matches += 1;
        }
        if matches == 0 {
            return;
        }
        let fill: &[u8] = if matches == 1 {
            single.unwrap_or("").as_bytes()
        } else {
            &common
        };
        let fill_len = fill.len();
        if matches > 1 && fill_len <= prefix.len() {
            return;
        }
        let space = matches == 1 && add_space && fill_len > 0 && fill[fill_len - 1] != b' ';
        if matches == 1 && fill_len == prefix.len() && !space {
            return;
        }
        let new_len = start + fill_len + usize::from(space);
        if new_len >= PROMPT_MAX {
            return;
        }
        let mut newbuf = Vec::with_capacity(new_len);
        newbuf.extend_from_slice(&self.prompt_buf[..start]);
        newbuf.extend_from_slice(fill);
        if space {
            newbuf.push(b' ');
        }
        self.prompt_buf = newbuf;
        self.prompt_len = new_len;
        self.prompt_cursor = new_len;
    }

    fn complete_path_at(&mut self, token_start: usize) {
        if token_start > self.prompt_len {
            return;
        }
        let token = self.prompt_buf[token_start..self.prompt_len].to_vec();
        if token == b"~" {
            if std::env::var("HOME")
                .map(|h| !h.is_empty())
                .unwrap_or(false)
                && token_start + 2 < PROMPT_MAX
            {
                self.prompt_buf.truncate(token_start);
                self.prompt_buf.extend_from_slice(b"~/");
                self.prompt_len = self.prompt_buf.len();
                self.prompt_cursor = self.prompt_len;
            }
            return;
        }
        let mut dir_len = 0usize;
        for i in (1..=token.len()).rev() {
            if token[i - 1] == b'/' {
                dir_len = i;
                break;
            }
        }
        let base = &token[dir_len..];
        let base_len = base.len();
        if base_len >= PROMPT_MAX {
            return;
        }
        let tilde = token.len() >= 2 && token[0] == b'~' && token[1] == b'/';
        let (scan_dir, out_dir): (Vec<u8>, Vec<u8>) = if tilde {
            let Ok(home) = std::env::var("HOME") else {
                return;
            };
            if home.is_empty() {
                return;
            }
            let mut sd = home.into_bytes();
            sd.extend_from_slice(&token[1..dir_len]);
            (sd, token[..dir_len].to_vec())
        } else if dir_len == 0 {
            (b".".to_vec(), Vec::new())
        } else {
            (token[..dir_len].to_vec(), token[..dir_len].to_vec())
        };
        let scan_str = String::from_utf8_lossy(&scan_dir).into_owned();
        let Ok(rd) = std::fs::read_dir(&scan_str) else {
            return;
        };
        let mut common = String::new();
        let mut single = String::new();
        let mut matches = 0usize;
        for entry in rd.flatten() {
            let name_os = entry.file_name();
            let name = name_os.to_string_lossy().into_owned();
            if name == "." || name == ".." {
                continue;
            }
            let nb = name.as_bytes();
            if nb.first() == Some(&b'.') && (base_len == 0 || base[0] != b'.') {
                continue;
            }
            if nb.len() < base_len || nb.len() >= PROMPT_MAX {
                continue;
            }
            if &nb[..base_len] != base {
                continue;
            }
            if matches == 0 {
                single = name.clone();
                common = name;
            } else {
                let k = common
                    .as_bytes()
                    .iter()
                    .zip(nb.iter())
                    .take_while(|(a, b)| a == b)
                    .count();
                common.truncate(k);
            }
            matches += 1;
        }
        if matches == 0 {
            return;
        }
        let mut add_slash = false;
        let fill: Vec<u8> = if matches == 1 {
            let full = Path::new(&scan_str).join(&single);
            if let Ok(md) = std::fs::metadata(&full) {
                if md.is_dir() {
                    add_slash = true;
                }
            }
            single.into_bytes()
        } else {
            if common.len() <= base_len {
                return;
            }
            common.into_bytes()
        };
        let fill_len = fill.len();
        if matches == 1 && fill_len == base_len && !add_slash {
            return;
        }
        let new_len = token_start + dir_len + fill_len + usize::from(add_slash);
        if new_len >= PROMPT_MAX {
            return;
        }
        let mut newbuf = Vec::with_capacity(new_len);
        newbuf.extend_from_slice(&self.prompt_buf[..token_start]);
        newbuf.extend_from_slice(&out_dir);
        newbuf.extend_from_slice(&fill);
        if add_slash {
            newbuf.push(b'/');
        }
        self.prompt_buf = newbuf;
        self.prompt_len = new_len;
        self.prompt_cursor = new_len;
    }

    fn complete_command_prompt(&mut self) {
        let buf = self.prompt_buf[..self.prompt_len].to_vec();
        let len = buf.len();
        let mut first = 0usize;
        while first < len && !buf[first].is_ascii_whitespace() {
            first += 1;
        }
        if first == len {
            self.complete_from_choices(0, COMMAND_NAMES, true);
            return;
        }
        let mut start = first;
        while start < len && buf[start].is_ascii_whitespace() {
            start += 1;
        }
        if token_equals(&buf[..first], "set") {
            let opt_start = start;
            let mut opt_end = opt_start;
            while opt_end < len && !buf[opt_end].is_ascii_whitespace() {
                opt_end += 1;
            }
            if opt_end == len {
                self.complete_from_choices(opt_start, SET_OPTION_NAMES, true);
                return;
            }
            let mut val_start = opt_end;
            while val_start < len && buf[val_start].is_ascii_whitespace() {
                val_start += 1;
            }
            let opt = &buf[opt_start..opt_end];
            if token_equals(opt, "syntax") {
                self.complete_from_choices(val_start, SYNTAX_VALUE_NAMES, false);
            } else if token_equals(opt, "fileformat") || token_equals(opt, "ff") {
                self.complete_from_choices(val_start, FILEFORMAT_VALUE_NAMES, false);
            } else if token_equals(opt, "linenos")
                || token_equals(opt, "relativenumber")
                || token_equals(opt, "rnu")
                || token_equals(opt, "cursorline")
                || token_equals(opt, "autoindent")
                || token_equals(opt, "autoclose")
            {
                self.complete_from_choices(val_start, BOOL_VALUE_NAMES, false);
            }
            return;
        }
        if token_equals(&buf[..first], "save")
            || token_equals(&buf[..first], "write")
            || token_equals(&buf[..first], "open")
            || token_equals(&buf[..first], "edit")
            || token_equals(&buf[..first], "new")
            || token_equals(&buf[..first], "tabnew")
        {
            self.complete_path_at(start);
        }
    }

    fn handle_set_command(&mut self, args: &str) {
        let s = args.trim_matches(|c| c == ' ' || c == '\t');
        let mut parts = s.splitn(2, |c: char| c == ' ' || c == '\t');
        let sub = parts.next().unwrap_or("");
        let val = parts
            .next()
            .unwrap_or("")
            .trim_matches(|c| c == ' ' || c == '\t');
        if sub.is_empty() {
            let b = &self.bufs[self.active];
            let msg = format!(
                "linenos={} rnu={} cursorline={} tab={} autoindent={} autoclose={}",
                onoff(b.show_linenos),
                onoff(b.relative_linenos),
                onoff(self.cursorline),
                self.tab_width,
                onoff(self.auto_indent),
                onoff(self.auto_close)
            );
            self.set_status(false, msg);
            return;
        }
        let mut persist = true;
        match sub {
            "linenos" => {
                let Some(on) = parse_bool_value(val, self.bufs[self.active].show_linenos) else {
                    self.set_status(true, "Pakai: set linenos on|off".to_string());
                    return;
                };
                self.bufs[self.active].show_linenos = on;
                self.saved.linenos = on;
                self.set_status(
                    false,
                    format!("Nomor baris: {}", if on { "aktif" } else { "nonaktif" }),
                );
            }
            "relativenumber" | "rnu" => {
                let Some(on) = parse_bool_value(val, self.bufs[self.active].relative_linenos)
                else {
                    self.set_status(true, "Pakai: set relativenumber on|off".to_string());
                    return;
                };
                self.bufs[self.active].relative_linenos = on;
                self.saved.relativenumber = on;
                self.set_status(
                    false,
                    format!("Nomor relatif: {}", if on { "aktif" } else { "nonaktif" }),
                );
            }
            "cursorline" => {
                let Some(on) = parse_bool_value(val, self.cursorline) else {
                    self.set_status(true, "Pakai: set cursorline on|off".to_string());
                    return;
                };
                self.cursorline = on;
                self.saved.cursorline = on;
                self.set_status(
                    false,
                    format!("Cursorline: {}", if on { "aktif" } else { "nonaktif" }),
                );
            }
            "syntax" => {
                if val.is_empty() {
                    let name = syntax::syntax_name(self.bufs[self.active].syntax);
                    self.set_status(
                        false,
                        format!("Sintaks: {} (pakai: set syntax NAMA|off|auto)", name),
                    );
                    return;
                }
                let Some(canon) = config::canonical_syntax(val) else {
                    self.set_status(true, format!("Sintaks tidak dikenal: {}", val));
                    return;
                };
                if !self.set_syntax(&canon) {
                    self.set_status(true, format!("Sintaks tidak dikenal: {}", val));
                    return;
                }
                self.saved.syntax = canon;
                let name = syntax::syntax_name(self.bufs[self.active].syntax);
                self.set_status(false, format!("Sintaks: {}", name));
            }
            "autoindent" => {
                let Some(on) = parse_bool_value(val, self.auto_indent) else {
                    self.set_status(true, "Pakai: set autoindent on|off".to_string());
                    return;
                };
                self.auto_indent = on;
                self.saved.autoindent = on;
                self.set_status(
                    false,
                    format!("Auto-indent: {}", if on { "aktif" } else { "nonaktif" }),
                );
            }
            "autoclose" => {
                let Some(on) = parse_bool_value(val, self.auto_close) else {
                    self.set_status(true, "Pakai: set autoclose on|off".to_string());
                    return;
                };
                self.auto_close = on;
                self.saved.autoclose = on;
                self.set_status(
                    false,
                    format!("Auto-close: {}", if on { "aktif" } else { "nonaktif" }),
                );
            }
            "tabwidth" | "ts" => {
                let parsed = if !val.is_empty() && val.bytes().all(|b| b.is_ascii_digit()) {
                    val.parse::<i64>().ok()
                } else {
                    None
                };
                let Some(v) = parsed else {
                    self.set_status(true, "Pakai: set tabwidth 1..16".to_string());
                    return;
                };
                if !(1..=16).contains(&v) {
                    self.set_status(true, "Pakai: set tabwidth 1..16".to_string());
                    return;
                }
                self.tab_width = v as usize;
                for b in &mut self.bufs {
                    b.tab_width = v as usize;
                }
                self.saved.tabwidth = v as usize;
                self.set_status(false, format!("Lebar tab: {}", v));
            }
            "fileformat" | "ff" => {
                if val.is_empty() {
                    let dos = self.bufs[self.active].crlf;
                    self.set_status(
                        false,
                        format!(
                            "Format file: {}",
                            if dos { "dos (CRLF)" } else { "unix (LF)" }
                        ),
                    );
                    return;
                }
                let dos = match val {
                    "dos" | "crlf" => true,
                    "unix" | "lf" => false,
                    _ => {
                        self.set_status(true, "Pakai: set fileformat unix|dos".to_string());
                        return;
                    }
                };
                let b = &mut self.bufs[self.active];
                if b.crlf != dos {
                    b.crlf = dos;
                    b.dirty = true;
                }
                self.set_status(
                    false,
                    format!(
                        "Format file: {}",
                        if dos { "dos (CRLF)" } else { "unix (LF)" }
                    ),
                );
                persist = false;
            }
            _ => {
                self.set_status(
                    true,
                    "Pakai: set linenos|relativenumber|cursorline|syntax|autoindent|autoclose|tabwidth|fileformat"
                        .to_string(),
                );
                return;
            }
        }
        if persist {
            if let Err(e) = config::save(&self.saved) {
                self.set_status(true, format!("Gagal simpan config: {}", e));
            }
        }
    }

    fn execute_command(&mut self, raw: &str) {
        let trimmed = raw.trim_matches(|c: char| c.is_whitespace());
        if trimmed.is_empty() {
            return;
        }
        self.history_push(trimmed);
        let mut parts = trimmed.splitn(2, |c: char| c.is_whitespace());
        let cmd = parts.next().unwrap_or("");
        let args = parts.next().unwrap_or("").trim();
        match cmd {
            "q" | "quit" | "exit" | "qa" => self.do_quit(),
            "q!" | "quit!" | "qa!" => {
                self.prompt = PromptKind::None;
                self.prompt_cursor = 0;
                self.discard_on_exit = true;
                self.should_quit = true;
            }
            "wq" | "x" => {
                self.quit_after_save = true;
                if let Some(name) = self.bufs[self.active].filename.clone() {
                    self.do_save_internal(&name, false);
                } else if self.bufs[self.active].dirty {
                    self.prompt_start(PromptKind::SaveAs, None);
                } else {
                    self.quit_after_save = false;
                    self.continue_quit();
                }
            }
            "w" | "write" | "save" => {
                if !args.is_empty() {
                    self.do_save(args);
                } else if let Some(name) = self.bufs[self.active].filename.clone() {
                    self.do_save(&name);
                } else {
                    self.prompt_start(PromptKind::SaveAs, None);
                }
            }
            "o" | "open" | "edit" => {
                if !args.is_empty() {
                    self.do_open_request(args);
                } else {
                    self.prompt_start(PromptKind::Open, None);
                }
            }
            "n" | "new" | "tabnew" => {
                let p = if args.is_empty() { None } else { Some(args) };
                self.do_new_request(p);
            }
            "close" | "tabclose" | "close-tab" => self.close_tab_request(),
            "tabnext" | "tn" => self.next_tab(),
            "tabprev" | "tp" => self.prev_tab(),
            "tab" => {
                let parsed = if !args.is_empty() && args.bytes().all(|b| b.is_ascii_digit()) {
                    args.parse::<usize>().ok()
                } else {
                    None
                };
                let count = self.bufs.len();
                match parsed {
                    Some(v) if v >= 1 && v <= count => self.switch_tab(v - 1),
                    _ => self.set_status(true, format!("Pakai: tab N (1-{})", count)),
                }
            }
            "tabs" => self.set_status(
                false,
                format!("Tab {}/{}", self.active + 1, self.bufs.len()),
            ),
            "goto" | "go" => {
                if !args.is_empty() {
                    self.goto_command(args);
                } else {
                    self.prompt_start(PromptKind::Goto, None);
                }
            }
            "find" | "search" => {
                if !args.is_empty() {
                    self.find_query(args.as_bytes(), false);
                } else {
                    self.prompt_start(PromptKind::Find, None);
                }
            }
            "findnext" | "next" => {
                self.do_find(true, true);
            }
            "findprev" | "prev" => {
                self.do_find(false, true);
            }
            "replace" | "sub" => {
                let mut rp = args.splitn(2, |c: char| c.is_whitespace());
                let old = rp.next().unwrap_or("");
                let repl = rp.next().unwrap_or("").trim();
                if old.is_empty() {
                    self.set_status(true, "Pakai: replace LAMA BARU".to_string());
                    return;
                }
                let count = self.bufs[self.active].replace_all(old.as_bytes(), repl.as_bytes());
                self.sel_clear();
                if count == 0 {
                    self.set_status(true, format!("Tidak ditemukan: {}", old));
                } else {
                    self.set_status(false, format!("Diganti {} kemunculan", count));
                }
            }
            "help" => {
                self.show_help = true;
                self.help_offset = 0;
            }
            "undo" => {
                self.sel_clear();
                self.bufs[self.active].undo();
            }
            "redo" => {
                self.sel_clear();
                self.bufs[self.active].redo();
            }
            "version" => self.set_status(false, format!("ryuper {}", VERSION)),
            "set" => self.handle_set_command(args),
            _ => {
                if let Some(hint) = suggest_command(trimmed) {
                    self.set_status(
                        true,
                        format!("Perintah tidak dikenal: {} (mungkin: {})", cmd, hint),
                    );
                } else {
                    self.set_status(
                        true,
                        format!("Perintah tidak dikenal: {} (ketik help)", cmd),
                    );
                }
            }
        }
    }

    fn insert_prompt_bytes(&mut self, bytes: &[u8]) {
        let mut clean = Vec::with_capacity(bytes.len());
        for &b in bytes {
            if b == b'\n' || b == b'\r' || b == b'\t' {
                clean.push(b' ');
            } else if b >= 0x20 || b == 0x7f || b >= 0x80 {
                clean.push(b);
            }
        }
        if clean.is_empty() || self.prompt_len >= PROMPT_MAX - 1 {
            return;
        }
        let limit = PROMPT_MAX - 1 - self.prompt_len;
        let mut take = clean.len().min(limit);
        while take > 0 && (clean[take - 1] & 0xc0) == 0x80 && take < clean.len() {
            take -= 1;
        }
        if take == 0 {
            return;
        }
        let cur = self.prompt_cursor;
        self.prompt_buf
            .splice(cur..cur, clean[..take].iter().copied());
        self.prompt_len += take;
        self.prompt_cursor += take;
    }

    fn handle_prompt_key(&mut self, k: Key) {
        let y =
            k.kind == KeyKind::Char && k.nbytes == 1 && (k.bytes[0] == b'y' || k.bytes[0] == b'Y');
        let n =
            k.kind == KeyKind::Char && k.nbytes == 1 && (k.bytes[0] == b'n' || k.bytes[0] == b'N');
        let esc_or_ctrlc = k.kind == KeyKind::Esc || (k.kind == KeyKind::Ctrl && k.code == 3);
        match self.prompt {
            PromptKind::ConfirmQuit => {
                if y {
                    self.prompt = PromptKind::None;
                    self.prompt_cursor = 0;
                    self.quit_after_save = true;
                    self.continue_quit();
                } else if n {
                    self.prompt = PromptKind::None;
                    self.pending = PendingAction::None;
                    self.quit_after_save = false;
                    self.discard_on_exit = true;
                    self.should_quit = true;
                } else if esc_or_ctrlc {
                    self.prompt = PromptKind::None;
                    self.pending = PendingAction::None;
                    self.quit_after_save = false;
                    self.set_status(false, "Dibatalkan".to_string());
                }
                return;
            }
            PromptKind::ConfirmBinary => {
                if y {
                    let path = self.pending_path.clone();
                    let new_tab = self.pending_new_tab;
                    let quiet = self.pending_quiet_missing;
                    self.prompt = PromptKind::None;
                    self.prompt_cursor = 0;
                    self.pending = PendingAction::None;
                    self.pending_path.clear();
                    self.pending_new_tab = false;
                    self.pending_quiet_missing = false;
                    let ok = self.open_start(&path, quiet, new_tab, false, true);
                    if !ok && new_tab {
                        let msg = self.status.clone();
                        self.close_tab_with_status(msg);
                    }
                } else if n || esc_or_ctrlc {
                    self.prompt = PromptKind::None;
                    self.prompt_cursor = 0;
                    self.cancel_pending_open();
                }
                return;
            }
            PromptKind::ConfirmRecover => {
                let path = self.pending_path.clone();
                let new_tab = self.pending_new_tab;
                let quiet = self.pending_quiet_missing;
                if y {
                    self.prompt = PromptKind::None;
                    self.prompt_cursor = 0;
                    self.pending = PendingAction::None;
                    self.pending_path.clear();
                    self.pending_new_tab = false;
                    self.pending_quiet_missing = false;
                    let ok = self.recover_into_current(&path, quiet);
                    if !ok {
                        let msg = self.status.clone();
                        if new_tab {
                            self.close_tab_with_status(msg);
                        } else {
                            self.status = msg;
                            self.status_error = true;
                        }
                    } else {
                        self.pending_new_tab = false;
                    }
                } else if n {
                    self.prompt = PromptKind::None;
                    self.prompt_cursor = 0;
                    self.pending = PendingAction::None;
                    self.pending_path.clear();
                    self.pending_new_tab = false;
                    self.pending_quiet_missing = false;
                    let _ = swap::swap_remove_for(&path);
                    let ok = self.open_start(&path, quiet, new_tab, false, false);
                    if !ok && new_tab {
                        let msg = self.status.clone();
                        self.close_tab_with_status(msg);
                    }
                } else if esc_or_ctrlc {
                    self.prompt = PromptKind::None;
                    self.prompt_cursor = 0;
                    self.cancel_pending_open();
                }
                return;
            }
            PromptKind::ConfirmOverwrite => {
                if y {
                    self.prompt = PromptKind::None;
                    self.prompt_cursor = 0;
                    let path = self.pending_save_path.clone();
                    self.pending_save_path.clear();
                    self.do_save_internal(&path, true);
                } else if n {
                    self.prompt = PromptKind::None;
                    self.pending_save_path.clear();
                    self.quit_after_save = false;
                    self.set_status(false, "Dibatalkan".to_string());
                } else if esc_or_ctrlc {
                    self.prompt = PromptKind::None;
                    self.pending_save_path.clear();
                    self.quit_after_save = false;
                    self.set_status(false, String::new());
                }
                return;
            }
            PromptKind::ConfirmDiscard => {
                if y {
                    self.prompt = PromptKind::None;
                    self.execute_pending();
                } else if n {
                    self.prompt = PromptKind::None;
                    self.pending = PendingAction::None;
                    self.set_status(false, "Dibatalkan".to_string());
                } else if esc_or_ctrlc {
                    self.prompt = PromptKind::None;
                    self.pending = PendingAction::None;
                    self.set_status(false, String::new());
                }
                return;
            }
            _ => {}
        }

        if esc_or_ctrlc {
            self.prompt = PromptKind::None;
            self.prompt_cursor = 0;
            self.quit_after_save = false;
            self.set_status(false, String::new());
            return;
        }
        if k.kind == KeyKind::Ctrl && k.code == 21 {
            self.prompt_buf.clear();
            self.prompt_len = 0;
            self.prompt_cursor = 0;
            return;
        }
        if k.kind == KeyKind::Ctrl && k.code == 23 {
            self.prompt_delete_word_left();
            return;
        }
        if k.kind == KeyKind::Ctrl && k.code == 1 {
            self.prompt_cursor = 0;
            return;
        }
        if k.kind == KeyKind::Ctrl && k.code == 5 {
            self.prompt_cursor = self.prompt_len;
            return;
        }
        if k.kind == KeyKind::Tab {
            if self.prompt == PromptKind::Command {
                self.complete_command_prompt();
            } else if self.prompt == PromptKind::Open || self.prompt == PromptKind::SaveAs {
                self.complete_path_at(0);
            }
            return;
        }
        if k.kind == KeyKind::Left {
            self.prompt_cursor =
                buffer::utf8_prev(&self.prompt_buf[..self.prompt_len], self.prompt_cursor);
            return;
        }
        if k.kind == KeyKind::Right {
            self.prompt_cursor = buffer::utf8_next(&self.prompt_buf, self.prompt_cursor);
            if self.prompt_cursor > self.prompt_len {
                self.prompt_cursor = self.prompt_len;
            }
            return;
        }
        if k.kind == KeyKind::Home {
            self.prompt_cursor = 0;
            return;
        }
        if k.kind == KeyKind::End {
            self.prompt_cursor = self.prompt_len;
            return;
        }
        if k.kind == KeyKind::Delete {
            self.prompt_delete_at_cursor();
            return;
        }
        if k.kind == KeyKind::Backspace {
            self.prompt_backspace();
            return;
        }
        if k.kind == KeyKind::Up && self.prompt == PromptKind::Command {
            if self.history_pos > 0 {
                self.history_pos -= 1;
                let text = self.history[self.history_pos].clone();
                self.prompt_set_text(&text);
            }
            return;
        }
        if k.kind == KeyKind::Down && self.prompt == PromptKind::Command {
            if self.history_pos + 1 < self.history.len() {
                self.history_pos += 1;
                let text = self.history[self.history_pos].clone();
                self.prompt_set_text(&text);
            } else {
                self.history_pos = self.history.len();
                self.prompt_set_text("");
            }
            return;
        }
        if k.kind == KeyKind::Char {
            if k.mods != 0 {
                return;
            }
            if self.prompt_len + k.nbytes < PROMPT_MAX {
                let cur = self.prompt_cursor;
                self.prompt_buf
                    .splice(cur..cur, k.bytes[..k.nbytes].iter().copied());
                self.prompt_len += k.nbytes;
                self.prompt_cursor += k.nbytes;
            }
            return;
        }
        if k.kind != KeyKind::Enter {
            return;
        }
        let kind = self.prompt;
        match kind {
            PromptKind::SaveAs => {
                let path =
                    String::from_utf8_lossy(&self.prompt_buf[..self.prompt_len]).into_owned();
                self.prompt = PromptKind::None;
                self.prompt_cursor = 0;
                self.do_save(&path);
            }
            PromptKind::Open => {
                if self.prompt_len == 0 {
                    self.prompt = PromptKind::None;
                    self.prompt_cursor = 0;
                    self.set_status(true, "Path kosong".to_string());
                    return;
                }
                let path =
                    String::from_utf8_lossy(&self.prompt_buf[..self.prompt_len]).into_owned();
                self.prompt = PromptKind::None;
                self.prompt_cursor = 0;
                self.do_open_request(&path);
            }
            PromptKind::Find => {
                let repeat = self.prompt_len == 0;
                let qlen = self.prompt_len.min(255);
                let query = self.prompt_buf[..qlen].to_vec();
                self.prompt = PromptKind::None;
                self.prompt_cursor = 0;
                if repeat {
                    self.do_find(true, true);
                } else {
                    self.find_query(&query, false);
                }
            }
            PromptKind::Goto => {
                let line =
                    String::from_utf8_lossy(&self.prompt_buf[..self.prompt_len]).into_owned();
                self.prompt = PromptKind::None;
                self.prompt_cursor = 0;
                self.goto_command(&line);
            }
            PromptKind::Command => {
                let cmd = String::from_utf8_lossy(&self.prompt_buf[..self.prompt_len]).into_owned();
                self.prompt = PromptKind::None;
                self.prompt_cursor = 0;
                self.execute_command(&cmd);
            }
            _ => {}
        }
    }

    fn try_auto_close(&mut self, ch: u8, had_sel: bool) -> bool {
        if !self.auto_close || had_sel {
            return false;
        }
        let row = self.bufs[self.active].row;
        let (line_len, col, next_ch, prev_ch, has_syn, rust) = {
            let b = &self.bufs[self.active];
            let line = &b.lines[b.row];
            let col = b.col.min(line.len());
            (
                line.len(),
                col,
                if col < line.len() { line[col] } else { 0 },
                if col > 0 { line[col - 1] } else { 0 },
                b.syntax.is_some(),
                syntax::syntax_is(b.syntax, "rust"),
            )
        };
        if is_pair_close(ch) && col < line_len && next_ch == ch {
            self.bufs[self.active].move_right();
            return true;
        }
        let close = matching_close(ch);
        if close == 0 {
            return false;
        }
        let is_quote = ch == b'"' || ch == b'\'' || ch == b'`';
        if is_quote {
            if !has_syn {
                return false;
            }
            if ch == b'\'' && rust {
                return false;
            }
            if col > 0 && prev_ch == b'\\' {
                return false;
            }
            if col < line_len && next_ch.is_ascii_alphanumeric() {
                return false;
            }
        }
        if close != ch && col < line_len && next_ch == close {
            let buf = [ch];
            self.bufs[self.active].insert_bytes(&buf);
            return true;
        }
        let pair = [ch, close];
        self.bufs[self.active].insert_bytes(&pair);
        self.bufs[self.active].set_cursor(row, col + 1);
        true
    }

    fn try_pair_backspace(&mut self) -> bool {
        if !self.auto_close {
            return false;
        }
        let b = &self.bufs[self.active];
        let row = b.row;
        let col = b.col;
        let line = &b.lines[row];
        if col == 0 || col >= line.len() {
            return false;
        }
        let prev = line[col - 1];
        let next = line[col];
        let close = matching_close(prev);
        if close == 0 || close != next {
            return false;
        }
        if (prev == b'"' || prev == b'\'' || prev == b'`') && b.syntax.is_none() {
            return false;
        }
        if prev == b'\'' && syntax::syntax_is(b.syntax, "rust") {
            return false;
        }
        self.bufs[self.active].delete_range(row, col - 1, row, col + 1);
        true
    }

    fn insert_enter_smart(&mut self) {
        if !self.auto_indent {
            self.bufs[self.active].enter();
            return;
        }
        let (row, indent, extra_len, expand_pair, tab_width) = {
            let b = &self.bufs[self.active];
            let line = &b.lines[b.row];
            let col = b.col.min(line.len());
            let mut full_indent = 0usize;
            while full_indent < line.len()
                && (line[full_indent] == b' ' || line[full_indent] == b'\t')
            {
                full_indent += 1;
            }
            let indent_len = full_indent.min(col);
            let mut extra = 0usize;
            let mut p = col;
            while p > 0 && (line[p - 1] == b' ' || line[p - 1] == b'\t') {
                p -= 1;
            }
            if p > 0 {
                let last = line[p - 1];
                if last == b'{' || last == b'(' || last == b'[' {
                    extra = 1;
                } else if last == b':' && syntax::syntax_is(b.syntax, "python") {
                    extra = 1;
                }
            }
            let tw = if b.tab_width > 0 { b.tab_width } else { 4 };
            let extra_len = if extra != 0 { tw } else { 0 };
            let mut expand_pair = false;
            if self.auto_close && col < line.len() {
                let prev = if col > 0 { line[col - 1] } else { 0 };
                let next = line[col];
                if (prev == b'{' && next == b'}')
                    || (prev == b'(' && next == b')')
                    || (prev == b'[' && next == b']')
                {
                    expand_pair = true;
                }
            }
            (
                b.row,
                line[..indent_len].to_vec(),
                extra_len,
                expand_pair,
                tw,
            )
        };
        let _ = tab_width;
        let mut ins = Vec::new();
        ins.push(b'\n');
        ins.extend_from_slice(&indent);
        for _ in 0..extra_len {
            ins.push(b' ');
        }
        if expand_pair {
            ins.push(b'\n');
            ins.extend_from_slice(&indent);
        }
        let b = &mut self.bufs[self.active];
        b.insert_text(&ins);
        if expand_pair {
            let target = b.row.saturating_sub(1);
            b.set_cursor(target, indent.len() + extra_len);
        }
        let _ = row;
    }

    fn paste_into_editor(&mut self, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        self.delete_selection();
        self.bufs[self.active].insert_text(data);
        self.sel_clear();
    }

    fn handle_normal_key(&mut self, k: Key) {
        self.status.clear();
        self.status_error = false;
        let tab_h = if self.bufs.len() > 1 { 1 } else { 0 };
        let page = (term::term_height() - 1 - tab_h).max(1) as usize;
        let shift = k.mods & KEY_MOD_SHIFT != 0;
        let alt = k.mods & KEY_MOD_ALT != 0;
        let ctrl = k.mods & KEY_MOD_CTRL != 0;
        let c = k.bytes[0];

        if k.kind == KeyKind::Char && alt && k.nbytes == 1 {
            if (b'1'..=b'9').contains(&c) {
                let idx = (c - b'1') as usize;
                if idx < self.bufs.len() {
                    self.switch_tab(idx);
                }
                return;
            }
            self.sel_clear();
            let b = &mut self.bufs[self.active];
            match c {
                b'f' => b.move_word_right(),
                b'b' => b.move_word_left(),
                b'a' => b.col = 0,
                b'e' => b.move_end(),
                b'F' => {
                    self.prompt_start(PromptKind::Find, None);
                    return;
                }
                b'[' => b.move_doc_start(),
                b']' => b.move_doc_end(),
                b'{' => b.move_paragraph_prev(),
                b'}' => b.move_paragraph_next(),
                _ => {}
            }
            return;
        }
        if k.kind == KeyKind::Backspace && alt {
            if self.sel_active {
                self.delete_selection();
                return;
            }
            let before = {
                let b = &self.bufs[self.active];
                Cursor {
                    row: b.row,
                    col: b.col,
                }
            };
            self.bufs[self.active].move_word_left();
            let target = {
                let b = &self.bufs[self.active];
                Cursor {
                    row: b.row,
                    col: b.col,
                }
            };
            if target.row != before.row || target.col != before.col {
                self.bufs[self.active].delete_range(target.row, target.col, before.row, before.col);
            }
            self.sel_clear();
            return;
        }

        match k.kind {
            KeyKind::Char => {
                if k.mods != 0 {
                    return;
                }
                let had_sel = self.delete_selection();
                if k.nbytes == 1 && self.try_auto_close(c, had_sel) {
                    return;
                }
                let bytes = k.bytes[..k.nbytes].to_vec();
                self.bufs[self.active].insert_bytes(&bytes);
            }
            KeyKind::Enter => {
                self.delete_selection();
                self.insert_enter_smart();
            }
            KeyKind::Tab => {
                if shift {
                    if self.sel_active {
                        let (r1, _, r2, _) = self.selection_bounds();
                        self.bufs[self.active].outdent_range(r1, r2);
                    } else {
                        let row = self.bufs[self.active].row;
                        self.bufs[self.active].outdent_range(row, row);
                    }
                    self.sel_clear();
                } else if self.sel_active {
                    let (r1, _, r2, _) = self.selection_bounds();
                    self.bufs[self.active].indent_range(r1, r2);
                    self.sel_clear();
                } else {
                    self.bufs[self.active].insert_bytes(&[b'\t']);
                }
            }
            KeyKind::Backspace => {
                if self.sel_active {
                    self.delete_selection();
                } else if !self.try_pair_backspace() {
                    self.bufs[self.active].backspace();
                }
            }
            KeyKind::Delete => {
                if self.sel_active {
                    self.delete_selection();
                } else {
                    self.bufs[self.active].delete();
                }
            }
            KeyKind::Left => {
                if shift {
                    self.sel_begin();
                } else {
                    self.sel_clear();
                }
                if alt || ctrl {
                    self.bufs[self.active].move_word_left();
                } else {
                    self.bufs[self.active].move_left();
                }
                if shift {
                    self.sel_finish();
                }
            }
            KeyKind::Right => {
                if shift {
                    self.sel_begin();
                } else {
                    self.sel_clear();
                }
                if alt || ctrl {
                    self.bufs[self.active].move_word_right();
                } else {
                    self.bufs[self.active].move_right();
                }
                if shift {
                    self.sel_finish();
                }
            }
            KeyKind::Up => {
                if alt {
                    self.move_lines_request(-1);
                } else {
                    if shift {
                        self.sel_begin();
                    } else {
                        self.sel_clear();
                    }
                    if ctrl {
                        self.bufs[self.active].move_doc_start();
                    } else {
                        self.bufs[self.active].move_up();
                    }
                    if shift {
                        self.sel_finish();
                    }
                }
            }
            KeyKind::Down => {
                if alt {
                    self.move_lines_request(1);
                } else {
                    if shift {
                        self.sel_begin();
                    } else {
                        self.sel_clear();
                    }
                    if ctrl {
                        self.bufs[self.active].move_doc_end();
                    } else {
                        self.bufs[self.active].move_down();
                    }
                    if shift {
                        self.sel_finish();
                    }
                }
            }
            KeyKind::Home => {
                if shift {
                    self.sel_begin();
                } else {
                    self.sel_clear();
                }
                if ctrl {
                    self.bufs[self.active].move_doc_start();
                } else {
                    self.bufs[self.active].move_line_first_nonspace();
                }
                if shift {
                    self.sel_finish();
                }
            }
            KeyKind::End => {
                if shift {
                    self.sel_begin();
                } else {
                    self.sel_clear();
                }
                if ctrl {
                    self.bufs[self.active].move_doc_end();
                } else {
                    self.bufs[self.active].move_end();
                }
                if shift {
                    self.sel_finish();
                }
            }
            KeyKind::PgUp => {
                if ctrl {
                    self.prev_tab();
                } else {
                    if shift {
                        self.sel_begin();
                    } else {
                        self.sel_clear();
                    }
                    self.bufs[self.active].page_up(page);
                    if shift {
                        self.sel_finish();
                    }
                }
            }
            KeyKind::PgDn => {
                if ctrl {
                    self.next_tab();
                } else {
                    if shift {
                        self.sel_begin();
                    } else {
                        self.sel_clear();
                    }
                    self.bufs[self.active].page_down(page);
                    if shift {
                        self.sel_finish();
                    }
                }
            }
            KeyKind::Esc => {
                self.sel_clear();
                self.show_help = false;
            }
            KeyKind::F1 => {
                self.show_help = true;
                self.help_offset = 0;
            }
            KeyKind::F2 => self.save_request(),
            KeyKind::F3 | KeyKind::F7 => self.prompt_start(PromptKind::Find, None),
            KeyKind::F4 | KeyKind::F10 => self.do_quit(),
            KeyKind::Insert => self.set_status(false, "Mode overwrite belum didukung".to_string()),
            KeyKind::Ctrl => match k.code {
                1 => {
                    self.sel_row = 0;
                    self.sel_col = 0;
                    let last = self.bufs[self.active].lines.len() - 1;
                    let last_len = self.bufs[self.active].lines[last].len();
                    self.bufs[self.active].set_cursor(last, last_len);
                    self.sel_active = true;
                    self.sel_finish();
                }
                3 => {
                    if self.sel_active {
                        let len = self.copy_selection();
                        if len > 0 {
                            self.set_status(false, format!("Disalin {} karakter", len));
                        } else {
                            self.set_status(false, "Tidak ada teks terpilih".to_string());
                        }
                    } else {
                        let len = self.copy_current_line();
                        self.set_status(false, format!("Baris disalin ({} byte)", len));
                    }
                }
                4 => self.duplicate_selection_or_line(),
                5 => self.prompt_start(PromptKind::Command, None),
                6 => self.prompt_start(PromptKind::Find, None),
                7 => {
                    self.show_help = true;
                    self.help_offset = 0;
                }
                11 => self.cut_current_line(),
                12 => self.prompt_start(PromptKind::Goto, None),
                14 => {
                    self.do_find(true, true);
                }
                15 => self.prompt_start(PromptKind::Open, None),
                16 => {
                    self.do_find(false, true);
                }
                17 => self.do_quit(),
                18 => {
                    let b = &mut self.bufs[self.active];
                    b.show_linenos = !b.show_linenos;
                    let msg = format!(
                        "Nomor baris: {}",
                        if b.show_linenos { "aktif" } else { "nonaktif" }
                    );
                    self.set_status(false, msg);
                }
                19 => self.save_request(),
                20 => {
                    self.add_tab(None);
                    self.prompt = PromptKind::None;
                    self.prompt_cursor = 0;
                    self.set_status(false, "Tab baru".to_string());
                }
                21 => self.set_status(false, "Macro belum didukung".to_string()),
                22 => self.paste_clipboard(),
                23 => self.close_tab_request(),
                24 => {
                    if self.sel_active {
                        let len = self.copy_selection();
                        if len > 0 {
                            self.delete_selection();
                            self.set_status(false, format!("Dipotong {} karakter", len));
                        } else {
                            self.sel_clear();
                            self.set_status(false, "Tidak ada teks terpilih".to_string());
                        }
                    } else {
                        self.cut_current_line();
                    }
                }
                25 => {
                    self.sel_clear();
                    self.bufs[self.active].redo();
                }
                26 => {
                    self.sel_clear();
                    self.bufs[self.active].undo();
                }
                _ => {}
            },
            _ => {}
        }
    }
}

const COMMAND_NAMES: &[&str] = &[
    "close",
    "close-tab",
    "edit",
    "exit",
    "find",
    "findnext",
    "findprev",
    "go",
    "goto",
    "help",
    "n",
    "new",
    "next",
    "o",
    "open",
    "prev",
    "q",
    "q!",
    "qa",
    "qa!",
    "quit",
    "quit!",
    "redo",
    "replace",
    "save",
    "search",
    "set",
    "sub",
    "tab",
    "tabclose",
    "tabnew",
    "tabnext",
    "tabprev",
    "tabs",
    "tn",
    "tp",
    "undo",
    "version",
    "w",
    "wq",
    "write",
    "x",
];

const SET_OPTION_NAMES: &[&str] = &[
    "autoclose",
    "autoindent",
    "cursorline",
    "ff",
    "fileformat",
    "linenos",
    "relativenumber",
    "rnu",
    "syntax",
    "tabwidth",
    "ts",
];
const BOOL_VALUE_NAMES: &[&str] = &["off", "on"];
const FILEFORMAT_VALUE_NAMES: &[&str] = &["dos", "unix"];
const SYNTAX_VALUE_NAMES: &[&str] = &[
    "auto",
    "c",
    "cpp",
    "go",
    "javascript",
    "json",
    "make",
    "markdown",
    "off",
    "python",
    "rust",
    "shell",
    "text",
    "typescript",
];

fn token_equals(s: &[u8], name: &str) -> bool {
    s == name.as_bytes()
}

fn onoff(v: bool) -> &'static str {
    if v {
        "on"
    } else {
        "off"
    }
}

fn parse_bool_value(val: &str, current: bool) -> Option<bool> {
    if val.is_empty() {
        return Some(!current);
    }
    match val {
        "on" | "true" | "1" => Some(true),
        "off" | "false" | "0" => Some(false),
        _ => None,
    }
}

fn edit_distance_token(a: &[u8], b: &str) -> i32 {
    let bb = b.as_bytes();
    if a.len() >= 64 || bb.len() >= 64 {
        return 999;
    }
    let mut prev = [0i32; 64];
    let mut cur = [0i32; 64];
    for j in 0..=bb.len() {
        prev[j] = j as i32;
    }
    for i in 1..=a.len() {
        cur[0] = i as i32;
        for j in 1..=bb.len() {
            let cost = if a[i - 1] == bb[j - 1] { 0 } else { 1 };
            let del = prev[j] + 1;
            let ins = cur[j - 1] + 1;
            let sub = prev[j - 1] + cost;
            cur[j] = del.min(ins).min(sub);
        }
        for j in 0..=bb.len() {
            prev[j] = cur[j];
        }
    }
    prev[bb.len()]
}

fn suggest_command(line: &str) -> Option<&'static str> {
    let bytes = line.as_bytes();
    let mut len = 0usize;
    while len < bytes.len() && !bytes[len].is_ascii_whitespace() {
        len += 1;
    }
    if len == 0 || len >= 64 {
        return None;
    }
    let mut best: Option<&'static str> = None;
    let mut best_dist = 999;
    for &name in COMMAND_NAMES {
        let d = edit_distance_token(&bytes[..len], name);
        if d < best_dist {
            best_dist = d;
            best = Some(name);
        }
    }
    if best_dist <= 2 {
        best
    } else {
        None
    }
}

fn matching_close(c: u8) -> u8 {
    match c {
        b'(' => b')',
        b'[' => b']',
        b'{' => b'}',
        b'"' => b'"',
        b'\'' => b'\'',
        b'`' => b'`',
        _ => 0,
    }
}

fn is_pair_close(c: u8) -> bool {
    c == b')' || c == b']' || c == b'}' || c == b'"' || c == b'\'' || c == b'`'
}

fn mono_ms() -> i64 {
    unsafe {
        let mut ts: libc::timespec = std::mem::zeroed();
        if libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) != 0 {
            return 1;
        }
        let ms = ts.tv_sec as i64 * 1000 + ts.tv_nsec as i64 / 1_000_000;
        if ms > 0 {
            ms
        } else {
            1
        }
    }
}

impl Editor {
    fn swap_flush_due(&mut self) {
        let now = mono_ms();
        for i in 0..self.bufs.len() {
            let (filename, dirty, edit_version, last_ms, last_ver) = {
                let b = &self.bufs[i];
                (
                    b.filename.clone(),
                    b.dirty,
                    b.edit_version,
                    b.last_swap_ms,
                    b.last_swap_version,
                )
            };
            let Some(filename) = filename else {
                continue;
            };
            if !dirty {
                if last_ms != 0 {
                    let _ = swap::swap_remove_for(&filename);
                    let b = &mut self.bufs[i];
                    b.last_swap_ms = 0;
                    b.last_swap_version = 0;
                }
                continue;
            }
            if last_ms != 0 {
                if last_ver == edit_version {
                    continue;
                }
                if now - last_ms < SWAP_INTERVAL_MS {
                    continue;
                }
            }
            if swap::swap_write_buffer(&self.bufs[i], &filename).is_ok() {
                let b = &mut self.bufs[i];
                b.last_swap_ms = now;
                b.last_swap_version = edit_version;
            }
        }
    }

    fn swap_finalize(&mut self) {
        for i in 0..self.bufs.len() {
            let Some(filename) = self.bufs[i].filename.clone() else {
                continue;
            };
            if self.discard_on_exit {
                let _ = swap::swap_remove_for(&filename);
            } else if self.bufs[i].dirty {
                let _ = swap::swap_write_buffer(&self.bufs[i], &filename);
            } else {
                let _ = swap::swap_remove_for(&filename);
            }
        }
    }

    pub fn run(&mut self) {
        let mut need_render = true;
        while !self.should_quit {
            if need_render {
                term::term_clear_resized();
                let mut out = String::new();
                self.render_editor(&mut out);
                term::write_out(out.as_bytes());
                need_render = false;
            }
            let k = term::read_key_timeout(SWAP_INTERVAL_MS as i32);
            if term::term_resized() {
                need_render = true;
                continue;
            }
            if k.kind == KeyKind::None {
                self.swap_flush_due();
                continue;
            }
            if k.kind == KeyKind::Eof {
                self.should_quit = true;
                break;
            }
            if self.show_help {
                let mut handled = true;
                let rows = term::term_height();
                let body = if rows > 1 { rows - 1 } else { 1 } as usize;
                let max_off = help_max_offset(rows);
                match k.kind {
                    KeyKind::Up => {
                        if self.help_offset > 0 {
                            self.help_offset -= 1;
                        }
                    }
                    KeyKind::Down => {
                        if self.help_offset < max_off {
                            self.help_offset += 1;
                        }
                    }
                    KeyKind::PgUp => {
                        self.help_offset = self.help_offset.saturating_sub(body);
                    }
                    KeyKind::PgDn => {
                        self.help_offset = (self.help_offset + body).min(max_off);
                    }
                    KeyKind::Home => self.help_offset = 0,
                    KeyKind::End => self.help_offset = max_off,
                    _ => handled = false,
                }
                if handled {
                    need_render = true;
                    continue;
                }
                self.show_help = false;
                self.help_offset = 0;
                need_render = true;
                continue;
            }
            if self.prompt == PromptKind::None && !self.status.is_empty() {
                self.status.clear();
                self.status_error = false;
            }
            if k.kind == KeyKind::PasteStart {
                let paste = term::read_paste();
                if self.prompt != PromptKind::None {
                    self.insert_prompt_bytes(&paste);
                } else {
                    self.paste_into_editor(&paste);
                }
                self.swap_flush_due();
                need_render = true;
                continue;
            }
            if self.prompt != PromptKind::None {
                self.handle_prompt_key(k);
            } else {
                self.handle_normal_key(k);
            }
            self.swap_flush_due();
            need_render = true;
        }
        self.swap_finalize();
    }
}
