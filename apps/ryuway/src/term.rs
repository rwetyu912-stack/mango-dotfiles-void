use std::collections::{HashMap, VecDeque};

use unicode_width::UnicodeWidthChar;
use vte::ansi::{
    Attr, CharsetIndex, ClearMode, Color, CursorShape as VteCursorShape, CursorStyle, Handler,
    Hyperlink, LineClearMode, Mode, NamedColor, PrivateMode, Processor, Rgb, StandardCharset,
    TabulationClearMode,
};

use crate::config::{Config, CursorShape, DEFAULT_FG, Theme, rgb};
use crate::graphics::{ApcFilter, ApcItem, GraphicsState, Placement, PlacementContext};
use crate::osc::{OscEvent, OscFilter, OscItem};
use crate::util::{base64_decode, base64_encode};

pub const FLAG_BOLD: u8 = 1;
pub const FLAG_UNDERLINE: u8 = 2;
pub const FLAG_REVERSE: u8 = 4;
pub const FLAG_HIDDEN: u8 = 8;
pub const FLAG_ITALIC: u8 = 16;
pub const FLAG_STRIKE: u8 = 32;
pub const FLAG_DIM: u8 = 64;

#[derive(Clone, Copy)]
pub struct Cell {
    pub ch: char,
    pub fg: u32,
    bg_flags: u32,
}

impl Cell {
    #[inline]
    fn new(ch: char, fg: u32, bg: u32, flags: u8) -> Self {
        Self {
            ch,
            fg,
            bg_flags: (bg & 0x00ff_ffff) | ((flags as u32) << 24),
        }
    }

    #[inline]
    pub fn bg(&self) -> u32 {
        self.bg_flags & 0x00ff_ffff
    }

    #[inline]
    pub fn flags(&self) -> u8 {
        (self.bg_flags >> 24) as u8
    }

    fn blank(bg: u32) -> Self {
        Self::new(' ', DEFAULT_FG, bg, 0)
    }
}

#[derive(Clone, Copy)]
struct Pen {
    fg: u32,
    bg: u32,
    flags: u8,
}

impl Default for Pen {
    fn default() -> Self {
        Self {
            fg: DEFAULT_FG,
            bg: crate::config::DEFAULT_BG,
            flags: 0,
        }
    }
}

#[derive(Clone, Copy)]
pub struct SearchMatch {
    pub line: u64,
    pub start: usize,
    pub end: usize,
}

struct Search {
    query: String,
    matches: Vec<SearchMatch>,
    current: usize,
    head: usize,
}

struct Screen {
    cols: usize,
    rows: usize,
    lines: Vec<Vec<Cell>>,
    cur_row: usize,
    cur_col: usize,
    saved_row: usize,
    saved_col: usize,
}

impl Screen {
    fn new(cols: usize, rows: usize, bg: u32) -> Self {
        let mut lines = Vec::with_capacity(rows);
        for _ in 0..rows {
            lines.push(vec![Cell::blank(bg); cols]);
        }
        Self {
            cols,
            rows,
            lines,
            cur_row: 0,
            cur_col: 0,
            saved_row: 0,
            saved_col: 0,
        }
    }
}

struct Modes {
    cursor_keys_app: bool,
    bracketed_paste: bool,
    show_cursor: bool,
    auto_wrap: bool,
    insert_mode: bool,
    newline_mode: bool,
    mouse_tracking: u16,
    mouse_encoding: u16,
    focus_events: bool,
    alt_scroll: bool,
}

impl Default for Modes {
    fn default() -> Self {
        Self {
            cursor_keys_app: false,
            bracketed_paste: false,
            show_cursor: true,
            auto_wrap: true,
            insert_mode: false,
            newline_mode: false,
            mouse_tracking: 0,
            mouse_encoding: 0,
            focus_events: false,
            alt_scroll: true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Pos {
    pub line: usize,
    pub col: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    pub start: Pos,
    pub end: Pos,
}

impl Selection {
    fn ordered(&self) -> (Pos, Pos) {
        if (self.start.line, self.start.col) <= (self.end.line, self.end.col) {
            (self.start, self.end)
        } else {
            (self.end, self.start)
        }
    }
}

pub struct Terminal {
    main: Screen,
    alt: Option<Screen>,
    scrollback: VecDeque<Vec<Cell>>,
    view_offset: usize,
    max_scrollback: usize,
    pen: Pen,
    saved_pen: Option<Pen>,
    modes: Modes,
    scroll_top: usize,
    scroll_bottom: usize,
    tabstops: Vec<bool>,
    charsets: [StandardCharset; 4],
    active_charset: CharsetIndex,
    palette: [u32; 256],
    pub title: String,
    title_stack: Vec<String>,
    title_dirty: bool,
    response: Vec<u8>,
    dirty_all: bool,
    dirty_rows: Vec<bool>,
    last_cursor: (usize, usize),
    last_cursor_visible: bool,
    pixels: (u16, u16),
    cell_px: (usize, usize),
    pending_wrap: bool,
    selection: Option<Selection>,
    preedit: String,
    theme: Theme,
    base_theme: Theme,
    bell_visual: bool,
    bell_pending: bool,
    bell_active: bool,
    default_cursor_shape: CursorShape,
    cursor_shape_override: Option<CursorShape>,
    hyperlinks: HashMap<u64, String>,
    line_offset: usize,
    current_link: Option<String>,
    search: Option<Search>,
    clipboard_store: Option<(bool, String)>,
    clipboard_load: Option<(bool, u8)>,
    cwd: Option<String>,
    prompt_marks: VecDeque<u64>,
    notifications: VecDeque<(String, String)>,
    notifications_enabled: bool,
    graphics: GraphicsState,
}

pub struct Emulator {
    pub term: Terminal,
    parser: Processor,
    osc: OscFilter,
    apc: ApcFilter,
}

impl Emulator {
    #[cfg(test)]
    pub fn new(cols: usize, rows: usize) -> Self {
        Self::new_with_config(cols, rows, &Config::default())
    }

    pub fn new_with_config(cols: usize, rows: usize, cfg: &Config) -> Self {
        Self {
            term: Terminal::new_with_config(cols, rows, cfg),
            parser: Processor::new(),
            osc: OscFilter::new(),
            apc: ApcFilter::new(),
        }
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        if self.osc.is_idle() {
            if !bytes.contains(&0x1b) {
                if self.apc.is_idle() {
                    self.parser.advance(&mut self.term, bytes);
                } else {
                    self.feed_pass(bytes);
                }
                return;
            }
            if !may_start_escape(bytes, b']') {
                self.feed_pass(bytes);
                return;
            }
        }
        for item in self.osc.feed(bytes) {
            match item {
                OscItem::Pass(data) => self.feed_pass(&data),
                OscItem::Event(event) => self.term.apply_osc_event(event),
            }
        }
    }

    fn feed_pass(&mut self, data: &[u8]) {
        if self.apc.is_idle() {
            if !data.contains(&0x1b) || !may_start_escape(data, b'_') {
                self.parser.advance(&mut self.term, data);
                return;
            }
        }
        for item in self.apc.feed(data) {
            match item {
                ApcItem::Pass(bytes) => self.parser.advance(&mut self.term, &bytes),
                ApcItem::Kitty(body) => self.term.apply_graphics_packet(&body),
            }
        }
    }
}

fn may_start_escape(bytes: &[u8], marker: u8) -> bool {
    bytes.last() == Some(&0x1b)
        || bytes
            .windows(2)
            .any(|w| w[0] == 0x1b && w[1] == marker)
}

impl Terminal {
    pub fn new_with_config(cols: usize, rows: usize, cfg: &Config) -> Self {
        let cols = cols.max(1);
        let rows = rows.max(1);
        let mut tabstops = vec![false; cols];
        for (i, stop) in tabstops.iter_mut().enumerate() {
            *stop = i % 8 == 0;
        }
        let max_scrollback = cfg.scrollback;
        let theme = cfg.theme.clone();
        Self {
            main: Screen::new(cols, rows, theme.bg),
            alt: None,
            scrollback: VecDeque::new(),
            view_offset: 0,
            max_scrollback,
            pen: Pen {
                fg: theme.fg,
                bg: theme.bg,
                flags: 0,
            },
            saved_pen: None,
            modes: Modes::default(),
            scroll_top: 0,
            scroll_bottom: rows - 1,
            tabstops,
            charsets: [StandardCharset::Ascii; 4],
            active_charset: CharsetIndex::G0,
            palette: crate::config::palette_from(theme.palette),
            title: String::new(),
            title_stack: Vec::new(),
            title_dirty: false,
            response: Vec::new(),
            dirty_all: true,
            dirty_rows: vec![false; rows],
            last_cursor: (0, 0),
            last_cursor_visible: false,
            pixels: (0, 0),
            cell_px: (1, 1),
            pending_wrap: false,
            selection: None,
            preedit: String::new(),
            theme: theme.clone(),
            base_theme: theme,
            bell_visual: cfg.bell,
            bell_pending: false,
            bell_active: false,
            default_cursor_shape: cfg.cursor_shape,
            cursor_shape_override: None,
            hyperlinks: HashMap::new(),
            line_offset: 0,
            current_link: None,
            search: None,
            clipboard_store: None,
            clipboard_load: None,
            cwd: None,
            prompt_marks: VecDeque::new(),
            notifications: VecDeque::new(),
            notifications_enabled: cfg.notifications,
            graphics: GraphicsState::new(),
        }
    }

    fn default_pen(&self) -> Pen {
        Pen {
            fg: self.theme.fg,
            bg: self.theme.bg,
            flags: 0,
        }
    }

    fn recolor_lines(&mut self, old_fg: u32, new_fg: u32, old_bg: u32, new_bg: u32) {
        let map = |cell: &mut Cell| {
            let fg = if cell.fg == old_fg { new_fg } else { cell.fg };
            let bg = if cell.bg() == old_bg {
                new_bg
            } else {
                cell.bg()
            };
            if fg != cell.fg || bg != cell.bg() {
                *cell = Cell::new(cell.ch, fg, bg, cell.flags());
            }
        };
        for line in self.main.lines.iter_mut() {
            for cell in line.iter_mut() {
                map(cell);
            }
        }
        if let Some(alt) = self.alt.as_mut() {
            for line in alt.lines.iter_mut() {
                for cell in line.iter_mut() {
                    map(cell);
                }
            }
        }
        for line in self.scrollback.iter_mut() {
            for cell in line.iter_mut() {
                map(cell);
            }
        }
        if self.pen.fg == old_fg {
            self.pen.fg = new_fg;
        }
        if self.pen.bg == old_bg {
            self.pen.bg = new_bg;
        }
        if let Some(pen) = self.saved_pen.as_mut() {
            if pen.fg == old_fg {
                pen.fg = new_fg;
            }
            if pen.bg == old_bg {
                pen.bg = new_bg;
            }
        }
    }

    fn apply_dynamic_color(&mut self, idx: usize, color: u32) {
        let old_fg = self.theme.fg;
        let old_bg = self.theme.bg;
        match idx {
            i if i == NamedColor::Foreground as usize => self.theme.fg = color,
            i if i == NamedColor::Background as usize => self.theme.bg = color,
            i if i == NamedColor::Cursor as usize => self.theme.cursor = color,
            _ => return,
        }
        if old_fg != self.theme.fg || old_bg != self.theme.bg {
            let fg = self.theme.fg;
            let bg = self.theme.bg;
            self.recolor_lines(old_fg, fg, old_bg, bg);
        }
        self.mark_all();
    }

    fn mark_all(&mut self) {
        self.dirty_all = true;
    }

    fn mark_row(&mut self, row: usize) {
        if self.dirty_all {
            return;
        }
        if row < self.dirty_rows.len() {
            self.dirty_rows[row] = true;
        } else {
            self.dirty_all = true;
        }
    }

    pub fn cols(&self) -> usize {
        self.screen().cols
    }

    pub fn rows(&self) -> usize {
        self.screen().rows
    }

    fn screen(&self) -> &Screen {
        self.alt.as_ref().unwrap_or(&self.main)
    }

    fn screen_mut(&mut self) -> &mut Screen {
        match self.alt.as_mut() {
            Some(s) => s,
            None => &mut self.main,
        }
    }

    pub fn cursor(&self) -> (usize, usize) {
        let s = self.screen();
        (s.cur_row, s.cur_col)
    }

    pub fn cursor_visible(&self) -> bool {
        self.modes.show_cursor && self.view_offset == 0
    }

    pub fn cursor_keys_app(&self) -> bool {
        self.modes.cursor_keys_app
    }

    /// Returns the cells of the visible row `row` (0 = top of viewport).
    pub fn visible_line(&self, row: usize) -> Option<&[Cell]> {
        let scr = self.screen();
        let total = self.scrollback.len() + scr.rows;
        let offset = self.view_offset.min(self.scrollback.len());
        let start = total - offset - scr.rows;
        let index = start + row;
        if index < self.scrollback.len() {
            self.scrollback.get(index).map(|l| l.as_slice())
        } else {
            scr.lines
                .get(index - self.scrollback.len())
                .map(|l| l.as_slice())
        }
    }

    pub fn scroll_view_up(&mut self, lines: usize) {
        let max = self.scrollback.len();
        let next = (self.view_offset + lines).min(max);
        if next != self.view_offset {
            self.view_offset = next;
            self.mark_all();
        }
    }

    pub fn scroll_view_down(&mut self, lines: usize) {
        let next = self.view_offset.saturating_sub(lines);
        if next != self.view_offset {
            self.view_offset = next;
            self.mark_all();
        }
    }

    pub fn scroll_view_reset(&mut self) {
        if self.view_offset != 0 {
            self.view_offset = 0;
            self.mark_all();
        }
    }

    pub fn set_cell_size(&mut self, w: usize, h: usize) {
        let w = w.max(1);
        let h = h.max(1);
        if self.cell_px != (w, h) {
            self.cell_px = (w, h);
            if self.graphics.has_placements() {
                self.graphics.relayout(w as u32, h as u32);
                self.mark_all();
            }
        }
    }

    pub fn graphics(&self) -> &GraphicsState {
        &self.graphics
    }

    pub fn placement_view_row(&self, p: &Placement) -> Option<i64> {
        if p.alt {
            if self.alt.is_some() && self.view_offset == 0 {
                Some(p.line as i64)
            } else {
                None
            }
        } else if self.alt.is_some() {
            None
        } else {
            let abs = p.line.checked_sub(self.line_offset as u64)? as i64;
            let sb = self.scrollback.len() as i64;
            let offset = self.view_offset.min(self.scrollback.len()) as i64;
            Some(abs - (sb - offset))
        }
    }

    fn cursor_logical_line(&self) -> u64 {
        if let Some(alt) = self.alt.as_ref() {
            alt.cur_row as u64
        } else {
            self.line_offset as u64 + (self.scrollback.len() + self.main.cur_row) as u64
        }
    }

    pub fn apply_graphics_packet(&mut self, body: &[u8]) {
        let ctx = PlacementContext {
            line: self.cursor_logical_line(),
            col: self.screen().cur_col,
            alt: self.alt.is_some(),
            cell_w: self.cell_px.0 as u32,
            cell_h: self.cell_px.1 as u32,
        };
        let out = self.graphics.handle_packet(body, &ctx);
        if !out.response.is_empty() && self.response.len() < 1024 * 1024 {
            self.response.extend_from_slice(&out.response);
        }
        if out.changed {
            self.mark_all();
        }
        if let Some((cols, rows)) = out.cursor_move {
            for _ in 0..rows.max(1) {
                self.line_feed();
            }
            let max_col = self.screen().cols.saturating_sub(1);
            let col = self.screen().cur_col.saturating_add(cols);
            self.screen_mut().cur_col = col.min(max_col);
            self.pending_wrap = false;
            self.mark_all();
        }
    }

    pub fn cursor_shape(&self) -> CursorShape {
        self.cursor_shape_override
            .unwrap_or(self.default_cursor_shape)
    }

    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    pub fn apply_config(&mut self, cfg: &Config) {
        let old_theme = self.theme.clone();
        let new_theme = cfg.theme.clone();
        let new_palette = crate::config::palette_from(new_theme.palette);
        let colors_changed = old_theme.fg != new_theme.fg
            || old_theme.bg != new_theme.bg
            || old_theme.cursor != new_theme.cursor
            || old_theme.selection_bg != new_theme.selection_bg
            || old_theme.selection_fg != new_theme.selection_fg
            || self.palette != new_palette;
        if colors_changed {
            let mut old_palette = [0u32; 16];
            old_palette.copy_from_slice(&self.palette[..16]);
            for line in self.main.lines.iter_mut() {
                recolor_line(line, &old_theme, &new_theme, &old_palette, &new_palette);
            }
            if let Some(alt) = self.alt.as_mut() {
                for line in alt.lines.iter_mut() {
                    recolor_line(line, &old_theme, &new_theme, &old_palette, &new_palette);
                }
            }
            for line in self.scrollback.iter_mut() {
                recolor_line(line, &old_theme, &new_theme, &old_palette, &new_palette);
            }
            let map = |c: u32| -> u32 {
                if c == old_theme.fg {
                    new_theme.fg
                } else if c == old_theme.bg {
                    new_theme.bg
                } else if c == old_theme.cursor {
                    new_theme.cursor
                } else if let Some(i) = old_palette.iter().position(|x| *x == c) {
                    new_palette[i]
                } else {
                    c
                }
            };
            self.pen.fg = map(self.pen.fg);
            self.pen.bg = map(self.pen.bg);
            if let Some(pen) = self.saved_pen.as_mut() {
                pen.fg = map(pen.fg);
                pen.bg = map(pen.bg);
            }
        }
        self.theme = new_theme.clone();
        self.base_theme = new_theme;
        self.palette = new_palette;
        self.bell_visual = cfg.bell;
        self.notifications_enabled = cfg.notifications;
        if !self.notifications_enabled {
            self.notifications.clear();
        }
        self.default_cursor_shape = cfg.cursor_shape;
        self.cursor_shape_override = None;

        self.max_scrollback = cfg.scrollback;
        let mut trimmed = false;
        while self.scrollback.len() > self.max_scrollback {
            self.scrollback.pop_front();
            self.drop_first_line_index();
            let mut clear_sel = false;
            if let Some(sel) = self.selection.as_mut() {
                if sel.start.line == 0 || sel.end.line == 0 {
                    clear_sel = true;
                } else {
                    sel.start.line -= 1;
                    sel.end.line -= 1;
                }
            }
            if clear_sel {
                self.selection = None;
            }
            trimmed = true;
        }
        if trimmed {
            self.view_offset = self.view_offset.min(self.scrollback.len());
        }
        self.mark_all();
    }

    pub fn scroll_offset(&self) -> (usize, usize) {
        (self.view_offset, self.scrollback.len())
    }

    pub fn take_bell(&mut self) -> bool {
        std::mem::take(&mut self.bell_pending)
    }

    pub fn clear_bell(&mut self) {
        if self.bell_active {
            self.bell_active = false;
            self.mark_all();
        }
    }

    pub fn bell_active(&self) -> bool {
        self.bell_active
    }

    pub fn cwd(&self) -> Option<&str> {
        self.cwd.as_deref()
    }

    pub fn set_cwd(&mut self, cwd: String) {
        if !cwd.is_empty() && cwd.len() <= 4096 {
            self.cwd = Some(cwd);
            self.title_dirty = true;
        }
    }

    pub fn take_notification(&mut self) -> Option<(String, String)> {
        self.notifications.pop_front()
    }

    pub fn apply_osc_event(&mut self, event: OscEvent) {
        match event {
            OscEvent::Cwd(path) => self.set_cwd(path),
            OscEvent::Notify { title, body } => {
                if self.notifications_enabled && (!title.is_empty() || !body.is_empty()) {
                    if self.notifications.len() >= 8 {
                        self.notifications.pop_front();
                    }
                    self.notifications.push_back((title, body));
                }
            }
            OscEvent::PromptMark => {
                if self.alt.is_some() {
                    return;
                }
                let line =
                    self.line_offset as u64 + (self.scrollback.len() + self.main.cur_row) as u64;
                if self.prompt_marks.back().copied() != Some(line) {
                    if self.prompt_marks.len() >= 4096 {
                        self.prompt_marks.pop_front();
                    }
                    self.prompt_marks.push_back(line);
                }
            }
        }
    }

    pub fn jump_prompt(&mut self, backwards: bool) -> bool {
        let sb = self.scrollback.len();
        let rows = self.screen().rows;
        let logical_offset = self.line_offset as u64;
        let top_index = self.view_to_abs(0);
        let top_logical = logical_offset + top_index as u64;
        let bottom_logical = top_logical + rows.saturating_sub(1) as u64;
        let target = if backwards {
            self.prompt_marks
                .iter()
                .rev()
                .copied()
                .find(|&m| m >= logical_offset && m < top_logical)
        } else {
            self.prompt_marks
                .iter()
                .copied()
                .find(|&m| m > bottom_logical)
        };
        let Some(mark) = target else {
            return false;
        };
        let line = mark.saturating_sub(logical_offset) as usize;
        if line > sb + self.screen().rows {
            return false;
        }
        self.scroll_abs_into_view(line);
        true
    }

    pub fn select_all(&mut self) {
        let cols = self.screen().cols;
        if cols == 0 {
            return;
        }
        let start = if self.alt.is_some() {
            self.scrollback.len()
        } else {
            0
        };
        let total = self.scrollback.len() + self.screen().rows;
        if total == 0 || start >= total {
            return;
        }
        self.selection = Some(Selection {
            start: Pos {
                line: start,
                col: 0,
            },
            end: Pos {
                line: total - 1,
                col: cols - 1,
            },
        });
        self.mark_all();
    }

    fn abs_line_count(&self) -> usize {
        self.scrollback.len() + self.screen().rows
    }

    fn scroll_abs_into_view(&mut self, line: usize) {
        let sb = self.scrollback.len();
        let rows = self.screen().rows;
        let desired_start = line.saturating_sub(rows / 2).min(sb);
        let offset = sb - desired_start;
        if offset != self.view_offset {
            self.view_offset = offset;
            self.mark_all();
        }
    }

    pub fn search_start(&mut self) {
        self.search = Some(Search {
            query: String::new(),
            matches: Vec::new(),
            current: 0,
            head: 0,
        });
        self.mark_all();
    }

    pub fn search_cancel(&mut self) {
        if self.search.take().is_some() {
            self.mark_all();
        }
    }

    pub fn search_active(&self) -> bool {
        self.search.is_some()
    }

    pub fn search_query(&self) -> &str {
        self.search.as_ref().map(|s| s.query.as_str()).unwrap_or("")
    }

    pub fn search_counts(&self) -> (usize, usize) {
        match self.search.as_ref() {
            Some(s) if s.matches.len() > s.head => {
                let total = s.matches.len() - s.head;
                let cur = s.current.saturating_sub(s.head).min(total - 1);
                (cur + 1, total)
            }
            _ => (0, 0),
        }
    }

    pub fn search_row_matches(&self, view_row: usize) -> &[SearchMatch] {
        let Some(search) = self.search.as_ref() else {
            return &[];
        };
        if search.head >= search.matches.len() {
            return &[];
        }
        let target = self.view_to_abs(view_row) as u64 + self.line_offset as u64;
        let matches = &search.matches[search.head..];
        let lo = matches.partition_point(|m| m.line < target);
        let hi = lo + matches[lo..].partition_point(|m| m.line == target);
        &matches[lo..hi]
    }

    #[cfg(test)]
    pub fn search_highlight_at(&self, view_row: usize, col: usize) -> bool {
        self.search_row_matches(view_row)
            .iter()
            .any(|m| col >= m.start && col <= m.end)
    }

    pub fn search_push(&mut self, text: &str) {
        let Some(search) = self.search.as_mut() else {
            return;
        };
        let before = search.query.len();
        for ch in text.chars() {
            if !ch.is_control() {
                search.query.push(ch);
            }
        }
        if search.query.len() != before {
            self.recompute_search(true);
        }
    }

    pub fn search_backspace(&mut self) {
        let Some(search) = self.search.as_mut() else {
            return;
        };
        if search.query.pop().is_some() {
            self.recompute_search(true);
        }
    }

    pub fn search_next(&mut self, backwards: bool) {
        self.recompute_search(false);
        let Some(search) = self.search.as_mut() else {
            return;
        };
        let len = search.matches.len();
        if search.head >= len {
            search.current = search.head;
            self.mark_all();
            return;
        }
        if search.current < search.head || search.current >= len {
            search.current = search.head;
        }
        if backwards {
            search.current = if search.current == search.head {
                len - 1
            } else {
                search.current - 1
            };
        } else {
            search.current = if search.current + 1 >= len {
                search.head
            } else {
                search.current + 1
            };
        }
        let logical = search.matches[search.current].line;
        let line = logical.saturating_sub(self.line_offset as u64) as usize;
        self.scroll_abs_into_view(line);
        self.mark_all();
    }

    fn recompute_search(&mut self, jump: bool) {
        let query: Vec<char> = match self.search.as_ref() {
            Some(s) if !s.query.is_empty() => s.query.to_lowercase().chars().collect(),
            Some(_) => {
                if let Some(s) = self.search.as_mut() {
                    s.matches.clear();
                    s.current = 0;
                    s.head = 0;
                }
                self.mark_all();
                return;
            }
            None => return,
        };
        let total = self.abs_line_count();
        let offset = self.line_offset as u64;
        let mut matches = Vec::new();
        for line in 0..total {
            let Some(cells) = self.line_cells(line) else {
                continue;
            };
            let mut chars: Vec<(usize, char)> = Vec::with_capacity(cells.len());
            for (c, cell) in cells.iter().enumerate() {
                if cell.ch == '\0' {
                    continue;
                }
                for lower in cell.ch.to_lowercase() {
                    chars.push((c, lower));
                }
            }
            let qlen = query.len();
            if qlen == 0 || chars.len() < qlen {
                continue;
            }
            let mut i = 0;
            while i + qlen <= chars.len() {
                let mut ok = true;
                for j in 0..qlen {
                    if chars[i + j].1 != query[j] {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    matches.push(SearchMatch {
                        line: line as u64 + offset,
                        start: chars[i].0,
                        end: chars[i + qlen - 1].0,
                    });
                    i += qlen;
                } else {
                    i += 1;
                }
            }
        }
        let count = matches.len();
        let mut current = 0;
        if let Some(search) = self.search.as_mut() {
            search.matches = matches;
            search.head = 0;
            if search.current >= count {
                search.current = 0;
            }
            current = search.current;
        }
        if jump && count > 0 {
            let logical = self
                .search
                .as_ref()
                .map(|s| s.matches[current].line)
                .unwrap_or(0);
            let line = logical.saturating_sub(offset) as usize;
            self.scroll_abs_into_view(line);
        }
        self.mark_all();
    }

    pub fn url_at(&self, view_row: usize, col: usize) -> Option<String> {
        let abs = self.view_to_abs(view_row);
        let key = (((abs as u64) + self.line_offset as u64) << 32) | col as u64;
        if let Some(uri) = self.hyperlinks.get(&key) {
            if !uri.is_empty() {
                return Some(uri.clone());
            }
        }
        let cells = self.line_cells(abs)?;
        let mut text = String::new();
        let mut col_map: Vec<usize> = Vec::new();
        for (c, cell) in cells.iter().enumerate() {
            if cell.ch == '\0' {
                continue;
            }
            let mut buf = [0u8; 4];
            let piece = cell.ch.encode_utf8(&mut buf);
            text.push_str(piece);
            for _ in 0..piece.len() {
                col_map.push(c);
            }
        }
        let bytes = text.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            let start = i;
            while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if start == i {
                continue;
            }
            let raw = &text[start..i];
            let lower = raw.to_ascii_lowercase();
            let candidates = ["https://", "http://", "ftp://", "file://", "www."];
            let mut pos: Option<usize> = None;
            for pat in candidates {
                if let Some(p) = lower.find(pat) {
                    pos = Some(match pos {
                        Some(old) => old.min(p),
                        None => p,
                    });
                }
            }
            let Some(offset) = pos else {
                continue;
            };
            let sub = &raw[offset..];
            let mut end = sub.len();
            while end > 0
                && matches!(
                    sub.as_bytes()[end - 1],
                    b'.' | b',' | b';' | b':' | b'!' | b'?' | b')' | b']' | b'}' | b'"' | b'\''
                )
            {
                end -= 1;
            }
            if end == 0 {
                continue;
            }
            let abs_start = start + offset;
            let c_start = col_map.get(abs_start).copied().unwrap_or(0);
            let c_end = col_map.get(abs_start + end - 1).copied().unwrap_or(c_start);
            if col >= c_start && col <= c_end {
                let token = &sub[..end];
                if token.to_ascii_lowercase().starts_with("www.") {
                    return Some(format!("https://{token}"));
                }
                return Some(token.to_string());
            }
        }
        None
    }

    pub fn take_clipboard_store(&mut self) -> Option<(bool, String)> {
        self.clipboard_store.take()
    }

    pub fn take_clipboard_load(&mut self) -> Option<(bool, u8)> {
        self.clipboard_load.take()
    }

    pub fn respond_clipboard(&mut self, selector: u8, text: &str) {
        let b64 = base64_encode(text.as_bytes());
        self.response.extend_from_slice(b"\x1b]52;");
        self.response.push(selector);
        self.response.push(b';');
        self.response.extend_from_slice(b64.as_bytes());
        self.response.push(0x07);
    }

    pub fn preedit(&self) -> &str {
        &self.preedit
    }

    pub fn set_preedit(&mut self, text: String) {
        if self.preedit != text {
            self.preedit = text;
            self.mark_all();
        }
    }

    pub fn alternate_screen(&self) -> bool {
        self.alt.is_some()
    }

    pub fn alt_scroll_enabled(&self) -> bool {
        self.modes.alt_scroll
    }

    fn view_to_abs(&self, row: usize) -> usize {
        let scr = self.screen();
        let total = self.scrollback.len() + scr.rows;
        let offset = self.view_offset.min(self.scrollback.len());
        let start = total - offset - scr.rows;
        start + row.min(scr.rows.saturating_sub(1))
    }

    fn line_cells(&self, line: usize) -> Option<&[Cell]> {
        if line < self.scrollback.len() {
            self.scrollback.get(line).map(|l| l.as_slice())
        } else {
            self.screen()
                .lines
                .get(line - self.scrollback.len())
                .map(|l| l.as_slice())
        }
    }

    pub fn selection_row_range(&self, view_row: usize) -> Option<(usize, usize)> {
        let (start, end) = self.selection?.ordered();
        let line = self.view_to_abs(view_row);
        if line < start.line || line > end.line {
            return None;
        }
        let c0 = if line == start.line { start.col } else { 0 };
        let c1 = if line == end.line {
            end.col
        } else {
            self.screen().cols.saturating_sub(1)
        };
        if c0 <= c1 { Some((c0, c1)) } else { None }
    }

    #[cfg(test)]
    pub fn selection_contains(&self, view_row: usize, col: usize) -> bool {
        self.selection_row_range(view_row)
            .is_some_and(|(start, end)| col >= start && col <= end)
    }

    pub fn has_selection(&self) -> bool {
        self.selection.is_some()
    }

    pub fn clear_selection(&mut self) {
        if self.selection.take().is_some() {
            self.mark_all();
        }
    }

    pub fn start_selection(&mut self, view_row: usize, col: usize) {
        let line = self.view_to_abs(view_row);
        let col = col.min(self.screen().cols - 1);
        self.selection = Some(Selection {
            start: Pos { line, col },
            end: Pos { line, col },
        });
        self.mark_all();
    }

    pub fn update_selection(&mut self, view_row: usize, col: usize) {
        let line = self.view_to_abs(view_row);
        let col = col.min(self.screen().cols - 1);
        if let Some(sel) = self.selection.as_mut() {
            let pos = Pos { line, col };
            if sel.end != pos {
                sel.end = pos;
                self.mark_all();
            }
        }
    }

    pub fn select_word(&mut self, view_row: usize, col: usize) {
        let line = self.view_to_abs(view_row);
        let Some(cells) = self.line_cells(line) else {
            return;
        };
        if cells.is_empty() {
            return;
        }
        let col = col.min(cells.len() - 1);
        let class = |c: char| -> u8 {
            if c == '\0' {
                1
            } else if c.is_whitespace() {
                0
            } else if c.is_alphanumeric() || c == '_' {
                1
            } else {
                2
            }
        };
        let target = class(cells[col].ch);
        let mut s = col;
        while s > 0 && class(cells[s - 1].ch) == target {
            s -= 1;
        }
        let mut e = col;
        while e + 1 < cells.len() && class(cells[e + 1].ch) == target {
            e += 1;
        }
        self.selection = Some(Selection {
            start: Pos { line, col: s },
            end: Pos { line, col: e },
        });
        self.mark_all();
    }

    pub fn select_line(&mut self, view_row: usize) {
        let line = self.view_to_abs(view_row);
        let cols = self.screen().cols;
        self.selection = Some(Selection {
            start: Pos { line, col: 0 },
            end: Pos {
                line,
                col: cols.saturating_sub(1),
            },
        });
        self.mark_all();
    }

    pub fn selection_text(&self) -> Option<String> {
        let sel = self.selection?;
        let (start, end) = sel.ordered();
        let total = self.scrollback.len() + self.screen().rows;
        if start.line >= total {
            return None;
        }
        let end_line = end.line.min(total - 1);
        let mut out = String::new();
        for line in start.line..=end_line {
            let Some(cells) = self.line_cells(line) else {
                break;
            };
            if cells.is_empty() {
                continue;
            }
            if line > start.line {
                out.push('\n');
            }
            let c0 = if line == start.line {
                start.col.min(cells.len() - 1)
            } else {
                0
            };
            let c1 = if line == end_line {
                end.col.min(cells.len() - 1)
            } else {
                cells.len() - 1
            };
            if c0 <= c1 {
                let mut part = String::new();
                for cell in &cells[c0..=c1] {
                    if cell.ch != '\0' {
                        part.push(cell.ch);
                    }
                }
                out.push_str(part.trim_end());
            }
        }
        Some(out)
    }

    pub fn paste_bytes(&self, text: &str) -> Vec<u8> {
        let mut normalized = String::with_capacity(text.len());
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    normalized.push('\r');
                }
                '\n' => normalized.push('\r'),
                _ => normalized.push(c),
            }
        }
        if self.modes.bracketed_paste {
            let mut v = Vec::with_capacity(normalized.len() + 12);
            v.extend_from_slice(b"\x1b[200~");
            v.extend_from_slice(normalized.as_bytes());
            v.extend_from_slice(b"\x1b[201~");
            v
        } else {
            normalized.into_bytes()
        }
    }

    pub fn mouse_reporting(&self) -> bool {
        self.modes.mouse_tracking != 0
    }

    pub fn focus_report(&mut self, focused: bool) {
        if self.modes.focus_events {
            self.response
                .extend_from_slice(if focused { b"\x1b[I" } else { b"\x1b[O" });
        }
    }

    fn encode_mouse(&mut self, cb: u8, col: usize, row: usize, release_sgr: bool) {
        let (cx, cy) = if self.modes.mouse_encoding == 1016 {
            (col * self.cell_px.0, row * self.cell_px.1)
        } else {
            (col + 1, row + 1)
        };
        match self.modes.mouse_encoding {
            1006 | 1016 => {
                let final_byte = if release_sgr { 'm' } else { 'M' };
                let s = format!("\x1b[<{};{};{}{}", cb, cx, cy, final_byte);
                self.response.extend_from_slice(s.as_bytes());
            }
            1015 => {
                let s = format!("\x1b[{};{};{}M", cb as u32 + 32, cx.min(2015), cy.min(2015));
                self.response.extend_from_slice(s.as_bytes());
            }
            1005 => {
                self.response.extend_from_slice(b"\x1b[M");
                for v in [cb as u32 + 32, cx.min(2015) as u32, cy.min(2015) as u32] {
                    if let Some(c) = char::from_u32(v) {
                        let mut b = [0u8; 4];
                        self.response
                            .extend_from_slice(c.encode_utf8(&mut b).as_bytes());
                    }
                }
            }
            _ => {
                let bx = (cx.min(223) as u8).saturating_add(32);
                let by = (cy.min(223) as u8).saturating_add(32);
                let cb = cb.saturating_add(32);
                self.response
                    .extend_from_slice(&[0x1b, b'[', b'M', cb, bx, by]);
            }
        }
    }

    /// Returns true when the event was consumed by mouse reporting.
    pub fn mouse_button(
        &mut self,
        btn: u8,
        pressed: bool,
        col: usize,
        row: usize,
        mods: u8,
    ) -> bool {
        let tracking = self.modes.mouse_tracking;
        if tracking == 0 || !(1..=3).contains(&btn) {
            return false;
        }
        if tracking == 9 && !pressed {
            return true;
        }
        let base = btn - 1 + mods;
        if pressed {
            self.encode_mouse(base, col, row, false);
        } else {
            match self.modes.mouse_encoding {
                1006 | 1016 => self.encode_mouse(base, col, row, true),
                _ => self.encode_mouse(3u8.saturating_add(mods), col, row, false),
            }
        }
        true
    }

    /// Returns true when the motion was consumed by mouse reporting.
    pub fn mouse_motion(&mut self, col: usize, row: usize, held: Option<u8>, mods: u8) -> bool {
        let tracking = self.modes.mouse_tracking;
        let code = match tracking {
            1003 => Some(32 + held.map(|b| b.saturating_sub(1)).unwrap_or(3) + mods),
            1002 => held.map(|b| 32 + b.saturating_sub(1) + mods),
            _ => None,
        };
        if let Some(cb) = code {
            self.encode_mouse(cb, col, row, false);
            true
        } else {
            tracking != 0 && held.is_some()
        }
    }

    /// Returns true when the wheel event was consumed by mouse reporting.
    pub fn mouse_wheel(&mut self, up: bool, col: usize, row: usize, mods: u8) -> bool {
        if self.modes.mouse_tracking == 0 {
            return false;
        }
        let cb = 64 + if up { 0 } else { 1 } + mods;
        self.encode_mouse(cb, col, row, false);
        true
    }

    pub fn take_damage(&mut self, out: &mut Vec<usize>) -> bool {
        out.clear();
        let rows = self.rows();
        let cursor = self.cursor();
        let visible = self.cursor_visible();
        let mut any = false;
        if self.dirty_all {
            out.extend(0..rows);
            self.dirty_rows.clear();
            self.dirty_rows.resize(rows, false);
            self.dirty_all = false;
            any = true;
        } else {
            if self.dirty_rows.len() != rows {
                self.dirty_rows.resize(rows, false);
            }
            if self.last_cursor != cursor || self.last_cursor_visible != visible {
                if self.last_cursor_visible && self.last_cursor.0 < rows {
                    self.dirty_rows[self.last_cursor.0] = true;
                }
                if visible && cursor.0 < rows {
                    self.dirty_rows[cursor.0] = true;
                }
            }
            for (r, dirty) in self.dirty_rows.iter_mut().enumerate() {
                if *dirty {
                    *dirty = false;
                    out.push(r);
                    any = true;
                }
            }
        }
        self.last_cursor = cursor;
        self.last_cursor_visible = visible;
        any
    }

    pub fn take_title(&mut self) -> Option<String> {
        if self.title_dirty {
            self.title_dirty = false;
            Some(self.title.clone())
        } else {
            None
        }
    }

    pub fn take_response(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.response)
    }

    pub fn resize(&mut self, cols: usize, rows: usize, pixel_w: u16, pixel_h: u16) {
        let cols = cols.max(1);
        let rows = rows.max(1);
        self.pixels = (pixel_w, pixel_h);
        self.selection = None;
        let same = self.main.cols == cols && self.main.rows == rows;
        if same {
            self.mark_all();
            return;
        }
        let bg = self.theme.bg;
        resize_screen(&mut self.main, cols, rows, bg);
        if let Some(alt) = self.alt.as_mut() {
            resize_screen(alt, cols, rows, bg);
        }
        self.hyperlinks.clear();
        self.current_link = None;
        self.scroll_top = 0;
        self.scroll_bottom = rows - 1;
        self.tabstops = vec![false; cols];
        for (i, stop) in self.tabstops.iter_mut().enumerate() {
            *stop = i % 8 == 0;
        }
        self.pending_wrap = false;
        self.view_offset = self.view_offset.min(self.scrollback.len());
        self.dirty_rows.clear();
        self.dirty_rows.resize(rows, false);
        self.mark_all();
    }

    pub fn set_pixel_size(&mut self, w: u16, h: u16) {
        self.pixels = (w, h);
    }

    fn blank(&self) -> Cell {
        Cell::blank(self.pen.bg)
    }

    fn resolve(&self, color: Color) -> u32 {
        match color {
            Color::Spec(Rgb { r, g, b }) => rgb(r, g, b),
            Color::Indexed(i) => self.palette[i as usize],
            Color::Named(n) => {
                let idx = n as usize;
                if idx < 16 {
                    self.palette[idx]
                } else {
                    match n {
                        vte::ansi::NamedColor::Foreground => self.theme.fg,
                        vte::ansi::NamedColor::Background => self.theme.bg,
                        vte::ansi::NamedColor::Cursor => self.theme.cursor,
                        _ => self.theme.fg,
                    }
                }
            }
        }
    }

    fn scroll_region_up(&mut self, count: usize) {
        let scr = self.screen();
        let rows = scr.rows;
        let cols = scr.cols;
        let top = self.scroll_top.min(rows - 1);
        let bottom = self.scroll_bottom.min(rows - 1);
        if top > bottom {
            return;
        }
        let n = count.min(bottom - top + 1);
        let to_scrollback = self.alt.is_none() && top == 0 && bottom + 1 == rows;
        let bg = self.pen.bg;
        for _ in 0..n {
            let removed = self.screen_mut().lines.remove(top);
            let mut reuse: Option<Vec<Cell>> = None;
            if to_scrollback {
                if self.max_scrollback == 0 {
                    self.drop_first_line_index();
                } else if self.scrollback.len() >= self.max_scrollback {
                    reuse = self.scrollback.pop_front();
                    self.drop_first_line_index();
                    let mut clear_sel = false;
                    if let Some(sel) = self.selection.as_mut() {
                        if sel.start.line == 0 || sel.end.line == 0 {
                            clear_sel = true;
                        } else {
                            sel.start.line -= 1;
                            sel.end.line -= 1;
                        }
                    }
                    if clear_sel {
                        self.selection = None;
                    }
                }
                if self.max_scrollback > 0 {
                    self.scrollback.push_back(removed);
                } else {
                    reuse = Some(removed);
                }
                if self.view_offset > 0 {
                    self.view_offset = (self.view_offset + 1).min(self.scrollback.len());
                }
            } else {
                reuse = Some(removed);
                self.hyperlinks.clear();
            }
            let blank = Cell::blank(bg);
            let mut line = reuse.unwrap_or_default();
            line.resize(cols, blank);
            line.fill(blank);
            self.screen_mut().lines.insert(bottom, line);
        }
        self.mark_all();
    }

    fn drop_first_line_index(&mut self) {
        self.line_offset = self.line_offset.saturating_add(1);
        let offset = self.line_offset as u64;
        self.graphics.drop_before(offset);
        if !self.hyperlinks.is_empty() && ((offset & 63) == 0 || self.hyperlinks.len() > 65_536) {
            self.hyperlinks.retain(|key, _| (key >> 32) >= offset);
        }
        if let Some(search) = self.search.as_mut() {
            while search.head < search.matches.len() && search.matches[search.head].line < offset {
                search.head += 1;
            }
            if search.current < search.head {
                search.current = search.head;
            }
        }
        while self.prompt_marks.front().is_some_and(|&m| m < offset) {
            self.prompt_marks.pop_front();
        }
    }

    fn scroll_region_down(&mut self, count: usize) {
        let scr = self.screen();
        let rows = scr.rows;
        let cols = scr.cols;
        let top = self.scroll_top.min(rows - 1);
        let bottom = self.scroll_bottom.min(rows - 1);
        if top > bottom {
            return;
        }
        let n = count.min(bottom - top + 1);
        let bg = self.pen.bg;
        self.hyperlinks.clear();
        let blank = Cell::blank(bg);
        for _ in 0..n {
            let mut line = self.screen_mut().lines.remove(bottom);
            line.resize(cols, blank);
            line.fill(blank);
            self.screen_mut().lines.insert(top, line);
        }
        self.mark_all();
    }

    fn line_feed(&mut self) {
        let scr = self.screen();
        let rows = scr.rows;
        let row = scr.cur_row;
        let bottom = self.scroll_bottom.min(rows - 1);
        if row == bottom {
            self.scroll_region_up(1);
        } else if row + 1 < rows {
            self.screen_mut().cur_row = row + 1;
        }
        if self.modes.newline_mode {
            self.screen_mut().cur_col = 0;
        }
        self.pending_wrap = false;
    }

    fn enter_alt(&mut self, save_cursor: bool) {
        if self.alt.is_some() {
            return;
        }
        if save_cursor {
            let row = self.main.cur_row;
            let col = self.main.cur_col;
            self.main.saved_row = row;
            self.main.saved_col = col;
            self.saved_pen = Some(self.pen);
        }
        let cols = self.main.cols;
        let rows = self.main.rows;
        self.alt = Some(Screen::new(cols, rows, self.theme.bg));
        self.graphics.clear_alt_placements();
        self.hyperlinks.clear();
        self.current_link = None;
        self.pending_wrap = false;
        self.view_offset = 0;
        self.selection = None;
        self.mark_all();
    }

    fn leave_alt(&mut self, restore_cursor: bool) {
        if self.alt.take().is_none() {
            return;
        }
        self.graphics.clear_alt_placements();
        if restore_cursor {
            let row = self.main.saved_row.min(self.main.rows - 1);
            let col = self.main.saved_col.min(self.main.cols - 1);
            self.main.cur_row = row;
            self.main.cur_col = col;
            if let Some(pen) = self.saved_pen {
                self.pen = pen;
            }
        }
        self.pending_wrap = false;
        self.view_offset = 0;
        self.selection = None;
        self.mark_all();
    }

    fn set_or_unset_private(&mut self, mode: PrivateMode, on: bool) {
        match mode.raw() {
            1 => self.modes.cursor_keys_app = on,
            25 => self.modes.show_cursor = on,
            7 => self.modes.auto_wrap = on,
            2004 => self.modes.bracketed_paste = on,
            1004 => self.modes.focus_events = on,
            1007 => self.modes.alt_scroll = on,
            9 | 1000 | 1002 | 1003 => {
                let m = mode.raw();
                if on {
                    self.modes.mouse_tracking = m;
                } else if self.modes.mouse_tracking == m {
                    self.modes.mouse_tracking = 0;
                }
            }
            1005 | 1006 | 1015 | 1016 => {
                let m = mode.raw();
                if on {
                    self.modes.mouse_encoding = m;
                } else if self.modes.mouse_encoding == m {
                    self.modes.mouse_encoding = 0;
                }
            }
            1049 => {
                if on {
                    self.enter_alt(true);
                } else {
                    self.leave_alt(true);
                }
            }
            47 | 1047 => {
                if on {
                    self.enter_alt(false);
                } else {
                    self.leave_alt(false);
                }
            }
            1048 => {
                if on {
                    self.save_cursor_position();
                } else {
                    self.restore_cursor_position();
                }
            }
            _ => {}
        }
    }
}

fn recolor_line(
    line: &mut [Cell],
    old_theme: &Theme,
    new_theme: &Theme,
    old_palette: &[u32; 16],
    new_palette: &[u32; 256],
) {
    let map = |c: u32| -> u32 {
        if c == old_theme.fg {
            new_theme.fg
        } else if c == old_theme.bg {
            new_theme.bg
        } else if c == old_theme.cursor {
            new_theme.cursor
        } else if let Some(i) = old_palette.iter().position(|x| *x == c) {
            new_palette[i]
        } else {
            c
        }
    };
    for cell in line.iter_mut() {
        let fg = map(cell.fg);
        let bg = map(cell.bg());
        if fg != cell.fg || bg != cell.bg() {
            *cell = Cell::new(cell.ch, fg, bg, cell.flags());
        }
    }
}

fn resize_screen(scr: &mut Screen, cols: usize, rows: usize, bg: u32) {
    scr.cols = cols;
    scr.rows = rows;
    while scr.lines.len() > rows {
        scr.lines.pop();
    }
    while scr.lines.len() < rows {
        scr.lines.push(vec![Cell::blank(bg); cols]);
    }
    for line in scr.lines.iter_mut() {
        if line.len() > cols {
            line.truncate(cols);
        } else {
            line.resize(cols, Cell::blank(bg));
        }
    }
    scr.cur_row = scr.cur_row.min(rows - 1);
    scr.cur_col = scr.cur_col.min(cols - 1);
    scr.saved_row = scr.saved_row.min(rows - 1);
    scr.saved_col = scr.saved_col.min(cols - 1);
}

impl Handler for Terminal {
    fn set_cursor_style(&mut self, style: Option<CursorStyle>) {
        let shape = style.map(|s| match s.shape {
            VteCursorShape::Block => CursorShape::Block,
            VteCursorShape::Underline => CursorShape::Underline,
            VteCursorShape::Beam => CursorShape::Beam,
            VteCursorShape::HollowBlock => CursorShape::HollowBlock,
            VteCursorShape::Hidden => CursorShape::Hidden,
        });
        if self.cursor_shape_override != shape {
            self.cursor_shape_override = shape;
            self.mark_all();
        }
    }

    fn set_cursor_shape(&mut self, shape: VteCursorShape) {
        let shape = Some(match shape {
            VteCursorShape::Block => CursorShape::Block,
            VteCursorShape::Underline => CursorShape::Underline,
            VteCursorShape::Beam => CursorShape::Beam,
            VteCursorShape::HollowBlock => CursorShape::HollowBlock,
            VteCursorShape::Hidden => CursorShape::Hidden,
        });
        if self.cursor_shape_override != shape {
            self.cursor_shape_override = shape;
            self.mark_all();
        }
    }

    fn set_hyperlink(&mut self, link: Option<Hyperlink>) {
        self.current_link = link.map(|l| l.uri).filter(|u| !u.is_empty());
    }

    fn clipboard_store(&mut self, prefix: u8, data: &[u8]) {
        let Some(decoded) = base64_decode(data) else {
            return;
        };
        let Ok(text) = String::from_utf8(decoded) else {
            return;
        };
        let primary = prefix == b'p' || prefix == b's';
        self.clipboard_store = Some((primary, text));
    }

    fn clipboard_load(&mut self, prefix: u8, _terminator: &str) {
        let primary = prefix == b'p' || prefix == b's';
        self.clipboard_load = Some((primary, prefix));
    }

    fn set_title(&mut self, title: Option<String>) {
        self.title = title
            .unwrap_or_default()
            .chars()
            .filter(|c| !c.is_control())
            .take(512)
            .collect();
        self.title_dirty = true;
    }

    fn push_title(&mut self) {
        if self.title_stack.len() >= 64 {
            self.title_stack.remove(0);
        }
        self.title_stack.push(self.title.clone());
    }

    fn pop_title(&mut self) {
        if let Some(t) = self.title_stack.pop() {
            self.title = t;
            self.title_dirty = true;
        }
    }

    fn input(&mut self, c: char) {
        let c = if self.charsets[self.active_charset as usize] == StandardCharset::Ascii {
            c
        } else {
            self.charsets[self.active_charset as usize].map(c)
        };
        let width = if c.is_ascii() {
            if (c as u32) < 0x20 || c == '\x7f' {
                0
            } else {
                1
            }
        } else {
            UnicodeWidthChar::width(c).unwrap_or(0)
        };
        if width == 0 {
            return;
        }
        if self.pending_wrap {
            self.pending_wrap = false;
            self.screen_mut().cur_col = 0;
            self.line_feed();
        }
        let cols = self.screen().cols;
        let rows = self.screen().rows;
        if width == 2 && self.screen().cur_col + 2 > cols {
            if self.modes.auto_wrap {
                self.screen_mut().cur_col = 0;
                self.line_feed();
            } else {
                let c2 = cols.saturating_sub(2);
                self.screen_mut().cur_col = c2;
            }
        }
        let r = self.screen().cur_row.min(rows - 1);
        let col = self.screen().cur_col.min(cols - 1);
        let bg = self.pen.bg;
        if self.modes.insert_mode && col + width <= cols {
            let line = &mut self.screen_mut().lines[r];
            line.copy_within(col..cols - width, col + width);
            line[col..col + width].fill(Cell::blank(bg));
        }
        let pen = self.pen;
        let auto_wrap = self.modes.auto_wrap;
        let mut set_pending = false;
        {
            let scr = self.screen_mut();
            let line = &mut scr.lines[r];
            if col < cols {
                line[col] = Cell::new(c, pen.fg, pen.bg, pen.flags);
            }
            if width == 2 && col + 1 < cols {
                line[col + 1] = Cell::new('\0', pen.fg, pen.bg, pen.flags);
            }
            if col + width >= cols {
                scr.cur_col = cols - 1;
                set_pending = auto_wrap;
            } else {
                scr.cur_col = col + width;
            }
        }
        if set_pending {
            self.pending_wrap = true;
        }
        if self.current_link.is_some() || !self.hyperlinks.is_empty() {
            let abs = self.scrollback.len() + r;
            let width_cells = if width == 2 { 2 } else { 1 };
            let line_key = (abs as u64 + self.line_offset as u64) << 32;
            for offset in 0..width_cells {
                let c = col + offset;
                if c >= cols {
                    break;
                }
                let key = line_key | c as u64;
                if let Some(uri) = self.current_link.as_deref() {
                    self.hyperlinks.insert(key, uri.to_string());
                } else {
                    self.hyperlinks.remove(&key);
                }
            }
        }
        self.mark_row(r);
    }

    fn goto(&mut self, line: i32, col: usize) {
        let scr = self.screen_mut();
        let r = line.max(0) as usize;
        scr.cur_row = r.min(scr.rows - 1);
        scr.cur_col = col.min(scr.cols - 1);
        self.pending_wrap = false;
    }

    fn goto_line(&mut self, line: i32) {
        let scr = self.screen_mut();
        let r = line.max(0) as usize;
        scr.cur_row = r.min(scr.rows - 1);
        self.pending_wrap = false;
    }

    fn goto_col(&mut self, col: usize) {
        let scr = self.screen_mut();
        scr.cur_col = col.min(scr.cols - 1);
        self.pending_wrap = false;
    }

    fn insert_blank(&mut self, count: usize) {
        let cell = self.blank();
        let scr = self.screen_mut();
        let r = scr.cur_row;
        let col = scr.cur_col;
        let cols = scr.cols;
        if col < cols {
            let n = count.min(cols - col);
            let line = &mut scr.lines[r];
            line.copy_within(col..cols - n, col + n);
            line[col..col + n].fill(cell);
        }
        self.mark_row(r);
    }

    fn move_up(&mut self, rows: usize) {
        let scr_rows = self.screen().rows;
        let cur_row = self.screen().cur_row;
        let top = self.scroll_top.min(scr_rows - 1);
        let min_row = if cur_row >= top { top } else { 0 };
        self.screen_mut().cur_row = cur_row.saturating_sub(rows).max(min_row);
        self.pending_wrap = false;
    }

    fn move_down(&mut self, rows: usize) {
        let scr_rows = self.screen().rows;
        let cur_row = self.screen().cur_row;
        let bottom = self.scroll_bottom.min(scr_rows - 1);
        let max_row = if cur_row <= bottom {
            bottom
        } else {
            scr_rows - 1
        };
        self.screen_mut().cur_row = (cur_row + rows).min(max_row);
        self.pending_wrap = false;
    }

    fn identify_terminal(&mut self, intermediate: Option<char>) {
        if intermediate == Some('>') {
            self.response.extend_from_slice(b"\x1b[>1;10;0c");
        } else {
            self.response.extend_from_slice(b"\x1b[?1;2c");
        }
    }

    fn device_status(&mut self, arg: usize) {
        match arg {
            5 => self.response.extend_from_slice(b"\x1b[0n"),
            6 => {
                let (r, c) = self.cursor();
                let s = format!("\x1b[{};{}R", r + 1, c + 1);
                self.response.extend_from_slice(s.as_bytes());
            }
            _ => {}
        }
    }

    fn move_forward(&mut self, cols: usize) {
        let scr = self.screen_mut();
        scr.cur_col = (scr.cur_col + cols).min(scr.cols - 1);
        self.pending_wrap = false;
    }

    fn move_backward(&mut self, cols: usize) {
        let scr = self.screen_mut();
        scr.cur_col = scr.cur_col.saturating_sub(cols);
        self.pending_wrap = false;
    }

    fn move_down_and_cr(&mut self, rows: usize) {
        self.move_down(rows);
        self.screen_mut().cur_col = 0;
    }

    fn move_up_and_cr(&mut self, rows: usize) {
        self.move_up(rows);
        self.screen_mut().cur_col = 0;
    }

    fn put_tab(&mut self, count: u16) {
        self.move_forward_tabs(count);
    }

    fn backspace(&mut self) {
        let scr = self.screen_mut();
        scr.cur_col = scr.cur_col.saturating_sub(1);
        self.pending_wrap = false;
    }

    fn carriage_return(&mut self) {
        self.screen_mut().cur_col = 0;
        self.pending_wrap = false;
    }

    fn linefeed(&mut self) {
        self.line_feed();
    }

    fn newline(&mut self) {
        self.line_feed();
        self.screen_mut().cur_col = 0;
    }

    fn set_horizontal_tabstop(&mut self) {
        let scr = self.screen();
        let col = scr.cur_col;
        if col < self.tabstops.len() {
            self.tabstops[col] = true;
        }
    }

    fn scroll_up(&mut self, rows: usize) {
        self.scroll_region_up(rows);
    }

    fn scroll_down(&mut self, rows: usize) {
        self.scroll_region_down(rows);
    }

    fn insert_blank_lines(&mut self, count: usize) {
        let scr = self.screen();
        let rows = scr.rows;
        let cols = scr.cols;
        let row = scr.cur_row;
        let bottom = self.scroll_bottom.min(rows - 1);
        let top = self.scroll_top.min(bottom);
        if row < top || row > bottom {
            return;
        }
        let bg = self.pen.bg;
        let n = count.min(bottom - row + 1);
        for _ in 0..n {
            self.screen_mut().lines.remove(bottom);
            self.screen_mut()
                .lines
                .insert(row, vec![Cell::blank(bg); cols]);
        }
        self.pending_wrap = false;
        self.mark_all();
    }

    fn delete_lines(&mut self, count: usize) {
        let scr = self.screen();
        let rows = scr.rows;
        let cols = scr.cols;
        let row = scr.cur_row;
        let bottom = self.scroll_bottom.min(rows - 1);
        let top = self.scroll_top.min(bottom);
        if row < top || row > bottom {
            return;
        }
        let bg = self.pen.bg;
        let n = count.min(bottom - row + 1);
        for _ in 0..n {
            self.screen_mut().lines.remove(row);
            self.screen_mut()
                .lines
                .insert(bottom, vec![Cell::blank(bg); cols]);
        }
        self.pending_wrap = false;
        self.mark_all();
    }

    fn erase_chars(&mut self, count: usize) {
        let cell = self.blank();
        let scr = self.screen_mut();
        let r = scr.cur_row;
        let col = scr.cur_col;
        let cols = scr.cols;
        if col < cols {
            let end = col.saturating_add(count).min(cols);
            scr.lines[r][col..end].fill(cell);
        }
        self.pending_wrap = false;
        self.mark_row(r);
    }

    fn delete_chars(&mut self, count: usize) {
        let cell = self.blank();
        let scr = self.screen_mut();
        let r = scr.cur_row;
        let col = scr.cur_col;
        let cols = scr.cols;
        if col >= cols {
            return;
        }
        let n = count.min(cols - col);
        let line = &mut scr.lines[r];
        line.copy_within(col + n..cols, col);
        line[cols - n..cols].fill(cell);
        self.pending_wrap = false;
        self.mark_row(r);
    }

    fn move_backward_tabs(&mut self, count: u16) {
        let cols = self.screen().cols;
        let mut col = self.screen().cur_col;
        for _ in 0..count {
            let mut found = 0;
            let mut i = col;
            while i > 0 {
                i -= 1;
                if self.tabstops.get(i).copied().unwrap_or(false) {
                    found = i;
                    break;
                }
            }
            col = found;
        }
        self.screen_mut().cur_col = col.min(cols - 1);
        self.pending_wrap = false;
    }

    fn move_forward_tabs(&mut self, count: u16) {
        let cols = self.screen().cols;
        let mut col = self.screen().cur_col;
        for _ in 0..count {
            let mut found = cols - 1;
            for i in (col + 1)..cols {
                if self.tabstops.get(i).copied().unwrap_or(false) {
                    found = i;
                    break;
                }
            }
            col = found;
            if col >= cols - 1 {
                break;
            }
        }
        self.screen_mut().cur_col = col.min(cols - 1);
        self.pending_wrap = false;
    }

    fn save_cursor_position(&mut self) {
        let saved = Some(self.pen);
        self.saved_pen = saved;
        let scr = self.screen_mut();
        scr.saved_row = scr.cur_row;
        scr.saved_col = scr.cur_col;
    }

    fn restore_cursor_position(&mut self) {
        let scr = self.screen_mut();
        scr.cur_row = scr.saved_row.min(scr.rows - 1);
        scr.cur_col = scr.saved_col.min(scr.cols - 1);
        if let Some(pen) = self.saved_pen {
            self.pen = pen;
        }
        self.pending_wrap = false;
    }

    fn clear_line(&mut self, mode: LineClearMode) {
        let cell = self.blank();
        let scr = self.screen_mut();
        let r = scr.cur_row;
        let col = scr.cur_col;
        let cols = scr.cols;
        let line = &mut scr.lines[r];
        match mode {
            LineClearMode::Right => {
                line[col.min(cols)..cols].fill(cell);
            }
            LineClearMode::Left => {
                line[..=col.min(cols - 1)].fill(cell);
            }
            LineClearMode::All => {
                line.fill(cell);
            }
        }
        self.pending_wrap = false;
        self.mark_row(r);
    }

    fn clear_screen(&mut self, mode: ClearMode) {
        let cell = self.blank();
        let alt = self.alt.is_some();
        let view_top = if alt {
            0
        } else {
            self.line_offset as u64 + self.scrollback.len() as u64
        };
        let scr = self.screen_mut();
        let rows = scr.rows;
        let cols = scr.cols;
        let cur_row = scr.cur_row;
        let cur_col = scr.cur_col;
        let mut erased: Option<(u64, u64)> = None;
        match mode {
            ClearMode::All => {
                for line in scr.lines.iter_mut() {
                    line.fill(cell);
                }
                erased = Some((view_top, view_top + rows as u64));
            }
            ClearMode::Below => {
                scr.lines[cur_row][cur_col.min(cols)..cols].fill(cell);
                for line in scr.lines.iter_mut().skip(cur_row + 1).take(rows) {
                    line.fill(cell);
                }
                erased = Some((view_top + cur_row as u64, view_top + rows as u64));
            }
            ClearMode::Above => {
                for line in scr.lines.iter_mut().take(cur_row) {
                    line.fill(cell);
                }
                scr.lines[cur_row][..=cur_col.min(cols - 1)].fill(cell);
                erased = Some((view_top, view_top + cur_row as u64 + 1));
            }
            ClearMode::Saved => {
                self.graphics.clip_before(view_top);
                self.scrollback.clear();
                self.view_offset = 0;
                self.selection = None;
                self.prompt_marks.clear();
            }
        }
        if let Some((first, last)) = erased {
            self.graphics.clear_range(first, last, alt);
        }
        self.pending_wrap = false;
        self.hyperlinks.clear();
        self.mark_all();
    }

    fn clear_tabs(&mut self, mode: TabulationClearMode) {
        match mode {
            TabulationClearMode::Current => {
                let col = self.screen().cur_col;
                if col < self.tabstops.len() {
                    self.tabstops[col] = false;
                }
            }
            TabulationClearMode::All => {
                for t in self.tabstops.iter_mut() {
                    *t = false;
                }
            }
        }
    }

    fn set_tabs(&mut self, interval: u16) {
        let cols = self.screen().cols;
        let interval = interval.max(1) as usize;
        self.tabstops = vec![false; cols];
        let mut i = interval;
        while i < cols {
            self.tabstops[i] = true;
            i += interval;
        }
    }

    fn reset_state(&mut self) {
        let cols = self.screen().cols;
        let rows = self.screen().rows;
        self.alt = None;
        self.theme = self.base_theme.clone();
        self.charsets = [StandardCharset::Ascii; 4];
        self.active_charset = CharsetIndex::G0;
        self.main = Screen::new(cols, rows, self.theme.bg);
        self.scrollback.clear();
        self.view_offset = 0;
        self.pen = self.default_pen();
        self.bell_active = false;
        self.bell_pending = false;
        self.saved_pen = None;
        self.modes = Modes::default();
        self.scroll_top = 0;
        self.scroll_bottom = rows - 1;
        self.tabstops = vec![false; cols];
        for (i, stop) in self.tabstops.iter_mut().enumerate() {
            *stop = i % 8 == 0;
        }
        self.pending_wrap = false;
        self.palette = crate::config::palette_from(self.theme.palette);
        self.selection = None;
        self.preedit.clear();
        self.cursor_shape_override = None;
        self.hyperlinks.clear();
        self.current_link = None;
        self.search = None;
        self.prompt_marks.clear();
        self.notifications.clear();
        self.graphics.clear();
        self.dirty_rows.clear();
        self.dirty_rows.resize(rows, false);
        self.mark_all();
    }

    fn reverse_index(&mut self) {
        let scr = self.screen();
        let row = scr.cur_row;
        let top = self.scroll_top.min(scr.rows - 1);
        if row == top {
            self.scroll_region_down(1);
        } else if row > 0 {
            self.screen_mut().cur_row = row - 1;
        }
        self.pending_wrap = false;
    }

    fn terminal_attribute(&mut self, attr: Attr) {
        match attr {
            Attr::Reset => self.pen = self.default_pen(),
            Attr::Bold => self.pen.flags |= FLAG_BOLD,
            Attr::Dim => self.pen.flags |= FLAG_DIM,
            Attr::Italic => self.pen.flags |= FLAG_ITALIC,
            Attr::Underline
            | Attr::DoubleUnderline
            | Attr::Undercurl
            | Attr::DottedUnderline
            | Attr::DashedUnderline => self.pen.flags |= FLAG_UNDERLINE,
            Attr::BlinkSlow | Attr::BlinkFast => {}
            Attr::Reverse => self.pen.flags |= FLAG_REVERSE,
            Attr::Hidden => self.pen.flags |= FLAG_HIDDEN,
            Attr::Strike => self.pen.flags |= FLAG_STRIKE,
            Attr::CancelBold => self.pen.flags &= !FLAG_BOLD,
            Attr::CancelBoldDim => self.pen.flags &= !(FLAG_BOLD | FLAG_DIM),
            Attr::CancelItalic => self.pen.flags &= !FLAG_ITALIC,
            Attr::CancelUnderline => self.pen.flags &= !FLAG_UNDERLINE,
            Attr::CancelBlink => {}
            Attr::CancelReverse => self.pen.flags &= !FLAG_REVERSE,
            Attr::CancelHidden => self.pen.flags &= !FLAG_HIDDEN,
            Attr::CancelStrike => self.pen.flags &= !FLAG_STRIKE,
            Attr::Foreground(color) => {
                let v = self.resolve(color);
                self.pen.fg = v;
            }
            Attr::Background(color) => {
                let v = self.resolve(color);
                self.pen.bg = v;
            }
            Attr::UnderlineColor(_) => {}
        }
    }

    fn set_mode(&mut self, mode: Mode) {
        match mode.raw() {
            4 => self.modes.insert_mode = true,
            20 => self.modes.newline_mode = true,
            _ => {}
        }
    }

    fn unset_mode(&mut self, mode: Mode) {
        match mode.raw() {
            4 => self.modes.insert_mode = false,
            20 => self.modes.newline_mode = false,
            _ => {}
        }
    }

    fn set_private_mode(&mut self, mode: PrivateMode) {
        self.set_or_unset_private(mode, true);
    }

    fn unset_private_mode(&mut self, mode: PrivateMode) {
        self.set_or_unset_private(mode, false);
    }

    fn set_scrolling_region(&mut self, top: usize, bottom: Option<usize>) {
        let rows = self.screen().rows;
        let t = top.saturating_sub(1).min(rows - 1);
        let b = bottom
            .map(|b| b.saturating_sub(1).min(rows - 1))
            .unwrap_or(rows - 1);
        if t < b {
            self.scroll_top = t;
            self.scroll_bottom = b;
            let scr = self.screen_mut();
            scr.cur_row = t;
            scr.cur_col = 0;
            self.pending_wrap = false;
        }
    }

    fn set_active_charset(&mut self, index: CharsetIndex) {
        self.active_charset = index;
    }

    fn configure_charset(&mut self, index: CharsetIndex, charset: StandardCharset) {
        self.charsets[index as usize] = charset;
    }

    fn set_color(&mut self, idx: usize, color: Rgb) {
        let c = rgb(color.r, color.g, color.b);
        if idx < 256 {
            self.palette[idx] = c;
        } else if (NamedColor::Foreground as usize..=NamedColor::Cursor as usize).contains(&idx) {
            self.apply_dynamic_color(idx, c);
        }
    }

    fn reset_color(&mut self, idx: usize) {
        if idx < 256 {
            self.palette[idx] = crate::config::palette_from(self.base_theme.palette)[idx];
        } else {
            let c = match idx {
                i if i == NamedColor::Foreground as usize => self.base_theme.fg,
                i if i == NamedColor::Background as usize => self.base_theme.bg,
                i if i == NamedColor::Cursor as usize => self.base_theme.cursor,
                _ => return,
            };
            self.apply_dynamic_color(idx, c);
        }
    }

    fn dynamic_color_sequence(&mut self, prefix: String, idx: usize, terminator: &str) {
        let color = if idx < 256 {
            self.palette[idx]
        } else if idx == NamedColor::Foreground as usize {
            self.theme.fg
        } else if idx == NamedColor::Background as usize {
            self.theme.bg
        } else if idx == NamedColor::Cursor as usize {
            self.theme.cursor
        } else {
            return;
        };
        let r = (color >> 16) & 0xff;
        let g = (color >> 8) & 0xff;
        let b = color & 0xff;
        let s = format!(
            "\x1b]{};rgb:{:02x}{:02x}/{:02x}{:02x}/{:02x}{:02x}{}",
            prefix, r, r, g, g, b, b, terminator
        );
        self.response.extend_from_slice(s.as_bytes());
    }

    fn bell(&mut self) {
        if self.bell_visual {
            self.bell_active = true;
            self.bell_pending = true;
            self.mark_all();
        }
    }

    fn decaln(&mut self) {
        let fg = self.theme.fg;
        let bg = self.theme.bg;
        let scr = self.screen_mut();
        for line in scr.lines.iter_mut() {
            for c in line.iter_mut() {
                *c = Cell::new('E', fg, bg, 0);
            }
        }
        self.mark_all();
    }

    fn text_area_size_pixels(&mut self) {
        let (w, h) = self.pixels;
        let s = format!("\x1b[4;{};{}t", h, w);
        self.response.extend_from_slice(s.as_bytes());
    }

    fn text_area_size_chars(&mut self) {
        let s = format!("\x1b[8;{};{}t", self.rows(), self.cols());
        self.response.extend_from_slice(s.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line_text(term: &Terminal, row: usize) -> String {
        term.visible_line(row)
            .map(|cells| {
                cells
                    .iter()
                    .filter(|c| c.ch != '\0')
                    .map(|c| c.ch)
                    .collect::<String>()
                    .trim_end()
                    .to_string()
            })
            .unwrap_or_default()
    }

    #[test]
    fn fast_path_keeps_split_osc_and_apc() {
        let mut e = Emulator::new(20, 4);
        e.feed(b"hi\x1b");
        e.feed(b"]7;file:///tmp\x07");
        assert_eq!(e.term.cwd(), Some("/tmp"));
        e.feed(b"\x1b");
        e.feed(b"_Ga=q,i=9\x1b\\");
        assert!(!e.term.take_response().is_empty());
    }

    #[test]
    fn prints_text() {
        let mut e = Emulator::new(20, 4);
        e.feed(b"hello");
        assert_eq!(line_text(&e.term, 0), "hello");
        assert_eq!(e.term.cursor(), (0, 5));
        e.feed(b"\r\nworld");
        assert_eq!(line_text(&e.term, 1), "world");
    }

    #[test]
    fn sgr_colors_and_attrs() {
        let mut e = Emulator::new(20, 4);
        e.feed(b"\x1b[1;31mR\x1b[0mN");
        let line = e.term.visible_line(0).unwrap();
        assert_eq!(line[0].ch, 'R');
        assert_eq!(line[0].fg, crate::config::PALETTE[1]);
        assert_eq!(line[0].flags() & FLAG_BOLD, FLAG_BOLD);
        assert_eq!(line[1].ch, 'N');
        assert_eq!(line[1].fg, DEFAULT_FG);
        assert_eq!(line[1].flags(), 0);
    }

    #[test]
    fn wraps_at_last_column() {
        let mut e = Emulator::new(5, 4);
        e.feed(b"abcde");
        assert_eq!(line_text(&e.term, 0), "abcde");
        assert_eq!(e.term.cursor(), (0, 4));
        e.feed(b"f");
        assert_eq!(line_text(&e.term, 1), "f");
        assert_eq!(e.term.cursor(), (1, 1));
    }

    #[test]
    fn scrolls_into_scrollback() {
        let mut e = Emulator::new(10, 3);
        e.feed(b"a\r\nb\r\nc\r\nd");
        assert_eq!(e.term.scrollback.len(), 1);
        assert_eq!(line_text(&e.term, 0), "b");
        assert_eq!(line_text(&e.term, 2), "d");
        let mut old = String::new();
        for c in &e.term.scrollback[0] {
            old.push(c.ch);
        }
        assert_eq!(old.trim_end(), "a");
    }

    #[test]
    fn alt_screen_restores_main() {
        let mut e = Emulator::new(10, 4);
        e.feed(b"main");
        e.feed(b"\x1b[?1049h");
        assert_eq!(line_text(&e.term, 0), "");
        e.feed(b"alt");
        assert_eq!(line_text(&e.term, 0), "alt");
        e.feed(b"\x1b[?1049l");
        assert_eq!(line_text(&e.term, 0), "main");
        assert_eq!(e.term.cursor(), (0, 4));
    }

    #[test]
    fn clear_screen_and_erase() {
        let mut e = Emulator::new(10, 4);
        e.feed(b"abcdef");
        e.feed(b"\x1b[3D\x1b[K");
        assert_eq!(line_text(&e.term, 0), "abc");
        e.feed(b"\x1b[2J");
        assert_eq!(line_text(&e.term, 0), "");
    }

    #[test]
    fn wide_char_takes_two_cells() {
        let mut e = Emulator::new(10, 4);
        e.feed("中".as_bytes());
        let line = e.term.visible_line(0).unwrap();
        assert_eq!(line[0].ch, '中');
        assert_eq!(line[1].ch, '\0');
        assert_eq!(e.term.cursor(), (0, 2));
    }

    #[test]
    fn device_status_reports_cursor() {
        let mut e = Emulator::new(20, 4);
        e.feed(b"ab\x1b[6n");
        assert_eq!(e.term.take_response(), b"\x1b[1;3R".to_vec());
    }

    #[test]
    fn selection_text_and_word() {
        let mut e = Emulator::new(30, 4);
        e.feed(b"hello world\r\nsecond line");
        e.term.start_selection(0, 0);
        e.term.update_selection(1, 5);
        assert_eq!(
            e.term.selection_text().as_deref(),
            Some("hello world\nsecond")
        );
        assert!(e.term.selection_contains(0, 0));
        assert!(e.term.selection_contains(1, 5));
        assert!(!e.term.selection_contains(1, 6));
        assert!(!e.term.selection_contains(2, 0));
        e.term.select_word(0, 7);
        assert_eq!(e.term.selection_text().as_deref(), Some("world"));
        e.term.select_word(0, 2);
        assert_eq!(e.term.selection_text().as_deref(), Some("hello"));
        e.term.select_line(1);
        assert_eq!(e.term.selection_text().as_deref(), Some("second line"));
        e.term.clear_selection();
        assert_eq!(e.term.selection_text(), None);
    }

    #[test]
    fn selection_survives_output_scroll() {
        let mut e = Emulator::new(10, 3);
        e.feed(b"aaa\r\nbbb\r\nccc");
        e.term.start_selection(0, 0);
        e.term.update_selection(0, 2);
        e.feed(b"\r\nddd");
        // "aaa" moved into scrollback; selection follows it.
        assert_eq!(e.term.selection_text().as_deref(), Some("aaa"));
        assert!(!e.term.selection_contains(0, 0));
    }

    #[test]
    fn selection_mouse_reports() {
        let mut e = Emulator::new(20, 4);
        e.term.set_cell_size(8, 16);
        // no reporting by default
        assert!(!e.term.mouse_button(1, true, 2, 1, 0));
        assert!(e.term.take_response().is_empty());
        // SGR + normal tracking
        e.feed(b"\x1b[?1000h\x1b[?1006h");
        assert!(e.term.mouse_button(1, true, 2, 1, 0));
        assert_eq!(e.term.take_response(), b"\x1b[<0;3;2M".to_vec());
        assert!(e.term.mouse_button(1, false, 2, 1, 0));
        assert_eq!(e.term.take_response(), b"\x1b[<0;3;2m".to_vec());
        assert!(e.term.mouse_wheel(true, 2, 1, 4));
        assert_eq!(e.term.take_response(), b"\x1b[<68;3;2M".to_vec());
        // legacy encoding with button-event tracking motion
        e.feed(b"\x1b[?1006l\x1b[?1000l\x1b[?1002h");
        assert!(e.term.mouse_button(3, true, 0, 0, 0));
        assert_eq!(e.term.take_response(), vec![0x1b, b'[', b'M', 34, 33, 33]);
        assert!(e.term.mouse_motion(4, 2, Some(3), 0));
        assert_eq!(e.term.take_response(), vec![0x1b, b'[', b'M', 66, 37, 35]);
        assert!(!e.term.mouse_motion(4, 2, None, 0));
        // pixels mode
        e.feed(b"\x1b[?1002l\x1b[?1003h\x1b[?1016h");
        assert!(e.term.mouse_motion(2, 1, None, 0));
        assert_eq!(e.term.take_response(), b"\x1b[<35;16;16M".to_vec());
    }

    #[test]
    fn paste_and_focus_and_preedit() {
        let mut e = Emulator::new(20, 4);
        assert_eq!(e.term.paste_bytes("a\nb\r\nc"), b"a\rb\rc".to_vec());
        e.feed(b"\x1b[?2004h");
        assert_eq!(e.term.paste_bytes("hi"), b"\x1b[200~hi\x1b[201~".to_vec());
        e.term.focus_report(true);
        assert!(e.term.take_response().is_empty());
        e.feed(b"\x1b[?1004h");
        e.term.focus_report(true);
        e.term.focus_report(false);
        assert_eq!(e.term.take_response(), b"\x1b[I\x1b[O".to_vec());
        e.term.set_preedit("ab".to_string());
        assert_eq!(e.term.preedit(), "ab");
        e.term.set_preedit(String::new());
        assert!(e.term.preedit().is_empty());
    }

    #[test]
    fn cell_is_packed_to_12_bytes() {
        assert_eq!(std::mem::size_of::<Cell>(), 12);
    }

    #[test]
    fn damage_tracks_dirty_rows_and_cursor() {
        let mut e = Emulator::new(10, 3);
        let mut rows = Vec::new();
        assert!(e.term.take_damage(&mut rows));
        assert_eq!(rows, vec![0, 1, 2]);
        assert!(!e.term.take_damage(&mut rows));
        e.feed(b"hi");
        assert!(e.term.take_damage(&mut rows));
        assert_eq!(rows, vec![0]);
        e.feed(b"\r\n");
        assert!(e.term.take_damage(&mut rows));
        assert!(rows.contains(&0) && rows.contains(&1));
        e.term.scroll_view_up(1);
        assert!(!e.term.take_damage(&mut rows));
    }

    #[test]
    fn search_finds_matches_and_cycles() {
        let mut e = Emulator::new(30, 5);
        e.feed(b"alpha beta\r\nfoo bar foo\r\nend");
        e.term.search_start();
        e.term.search_push("foo");
        assert_eq!(e.term.search_counts(), (1, 2));
        assert!(e.term.search_highlight_at(1, 0));
        assert!(!e.term.search_highlight_at(0, 0));
        e.term.search_next(false);
        assert_eq!(e.term.search_counts(), (2, 2));
        e.term.search_next(false);
        assert_eq!(e.term.search_counts(), (1, 2));
        e.term.search_backspace();
        assert_eq!(e.term.search_query(), "fo");
        assert_eq!(e.term.search_counts().1, 2);
        e.term.search_cancel();
        assert!(!e.term.search_active());
    }

    #[test]
    fn detects_urls_and_osc8_links() {
        let mut e = Emulator::new(40, 4);
        e.feed(b"see (https://example.com/path).");
        assert_eq!(
            e.term.url_at(0, 10).as_deref(),
            Some("https://example.com/path")
        );
        assert_eq!(e.term.url_at(0, 0), None);
        e.feed(b"\r\nwww.test.org");
        assert_eq!(e.term.url_at(1, 2).as_deref(), Some("https://www.test.org"));
        e.feed(b"\r\n\x1b]8;;https://link.example\x07click\x1b]8;;\x07");
        assert_eq!(e.term.url_at(2, 1).as_deref(), Some("https://link.example"));
    }

    #[test]
    fn osc52_store_load_and_cursor_shape() {
        let mut e = Emulator::new(20, 4);
        e.feed(b"\x1b]52;c;aGVsbG8=\x07");
        assert_eq!(
            e.term.take_clipboard_store(),
            Some((false, "hello".to_string()))
        );
        e.feed(b"\x1b]52;p;?\x07");
        assert_eq!(e.term.take_clipboard_load(), Some((true, b'p')));
        e.term.respond_clipboard(b'p', "hello");
        assert_eq!(
            String::from_utf8(e.term.take_response()).unwrap(),
            "\x1b]52;p;aGVsbG8=\x07"
        );
        assert_eq!(e.term.cursor_shape(), crate::config::CursorShape::Block);
        e.feed(b"\x1b[5 q");
        assert_eq!(e.term.cursor_shape(), crate::config::CursorShape::Beam);
        e.feed(b"\x1b[4 q");
        assert_eq!(e.term.cursor_shape(), crate::config::CursorShape::Underline);
        e.feed(b"\x1b[0 q");
        assert_eq!(e.term.cursor_shape(), crate::config::CursorShape::Block);
    }

    #[test]
    fn osc_cwd_notifications_and_title_sanitizing() {
        let mut e = Emulator::new(20, 4);
        e.feed(b"\x1b]7;file://host/tmp/a%20b\x07");
        assert_eq!(e.term.cwd(), Some("/tmp/a b"));
        assert_eq!(e.term.take_title(), Some(String::new()));
        e.feed(b"\x1b]99;i=1:d=0;Build\x07\x1b]99;i=1:d=1:p=body;Done\x07");
        assert_eq!(
            e.term.take_notification(),
            Some(("Build".to_string(), "Done".to_string()))
        );
        e.feed(b"\x1b]9;hello\x1b\\");
        assert_eq!(
            e.term.take_notification(),
            Some((String::new(), "hello".to_string()))
        );
        e.feed(b"\x1b]2;bad\x01title \r\nname\x1b\\");
        assert_eq!(e.term.title, "badtitle name");
        let mut cfg = Config::default();
        cfg.notifications = false;
        let mut e = Emulator::new_with_config(20, 4, &cfg);
        e.feed(b"\x1b]9;hidden\x07");
        assert!(e.term.take_notification().is_none());
    }

    #[test]
    fn jumps_between_prompt_marks() {
        let mut e = Emulator::new(20, 5);
        e.feed(b"\x1b]133;A\x07first\r\n");
        for i in 0..20 {
            e.feed(format!("line {i}\r\n").as_bytes());
        }
        e.feed(b"\x1b]133;A\x07prompt");
        assert_eq!(e.term.scroll_offset().0, 0);
        assert!(e.term.jump_prompt(true));
        assert!(e.term.scroll_offset().0 > 0);
        assert!(e.term.jump_prompt(false));
        assert_eq!(e.term.scroll_offset().0, 0);
        assert!(!e.term.jump_prompt(false));
    }

    #[test]
    fn select_all_copies_visible_screen() {
        let mut e = Emulator::new(20, 3);
        e.feed(b"one\r\ntwo\r\nthree");
        e.term.select_all();
        assert!(e.term.has_selection());
        let text = e.term.selection_text().unwrap_or_default();
        assert!(text.contains("one") && text.contains("three"));
    }

    #[test]
    fn sgr_italic_strike_dim_and_bell() {
        let mut e = Emulator::new(20, 4);
        e.feed(b"\x1b[3;9;2mX\x1b[23;29;22mY\x07");
        let line = e.term.visible_line(0).unwrap();
        assert_eq!(line[0].flags(), FLAG_ITALIC | FLAG_STRIKE | FLAG_DIM);
        assert_eq!(line[1].flags(), 0);
        assert!(e.term.take_bell());
        assert!(e.term.bell_active());
        assert!(!e.term.take_bell());
        e.term.clear_bell();
        assert!(!e.term.bell_active());
    }

    #[test]
    fn osc_dynamic_colors_set_query_and_reset() {
        let mut e = Emulator::new(20, 4);
        // query palette entry 1
        e.feed(b"\x1b]4;1;?\x07");
        assert_eq!(
            String::from_utf8(e.term.take_response()).unwrap(),
            "\x1b]4;1;rgb:f3f3/8b8b/a8a8\x07"
        );
        // set palette entry and use it
        e.feed(b"\x1b]4;1;#102030\x07\x1b[38;5;1mA\x1b[0m");
        let line = e.term.visible_line(0).unwrap();
        assert_eq!(line[0].fg, 0x10_2030);
        e.feed(b"\x1b]104;1\x07");
        e.feed(b"\x1b[38;5;1mB\x1b[0m");
        let line = e.term.visible_line(0).unwrap();
        assert_eq!(line[1].fg, crate::config::PALETTE[1]);
        // dynamic foreground/background/cursor
        e.feed(b"\x1b]10;#112233\x07\x1b]11;#445566\x07\x1b]12;#778899\x07");
        assert_eq!(e.term.theme().fg, 0x11_2233);
        assert_eq!(e.term.theme().bg, 0x44_5566);
        assert_eq!(e.term.theme().cursor, 0x77_8899);
        e.feed(b"\x1b]11;?\x07");
        assert_eq!(
            String::from_utf8(e.term.take_response()).unwrap(),
            "\x1b]11;rgb:4444/5555/6666\x07"
        );
        // recolors cells using old default fg/bg
        e.feed(b"Z");
        let line = e.term.visible_line(0).unwrap();
        assert_eq!(line[3].fg, 0x11_2233);
        assert_eq!(line[3].bg(), 0x44_5566);
        e.feed(b"\x1b]110\x07\x1b]111\x07\x1b]112\x07");
        assert_eq!(e.term.theme().fg, crate::config::DEFAULT_FG);
        assert_eq!(e.term.theme().bg, crate::config::DEFAULT_BG);
        assert_eq!(e.term.theme().cursor, crate::config::CURSOR_COLOR);
    }

    #[test]
    fn dec_line_drawing_charset() {
        let mut e = Emulator::new(20, 4);
        e.feed(b"\x1b(0lqk\x1b(Bx");
        assert_eq!(line_text(&e.term, 0), "┌─┐x");
        // SO/SI switches between G1 and G0
        e.feed(b"\x1b)0\x0eq\x0fq");
        assert_eq!(line_text(&e.term, 0), "┌─┐x─q");
    }

    #[test]
    fn apply_config_updates_theme_scrollback_and_cursor() {
        let mut cfg = Config::default();
        cfg.scrollback = 3;
        let mut e = Emulator::new_with_config(4, 2, &cfg);
        for _ in 0..6 {
            e.feed(b"x\r\n");
        }
        e.feed(b"\x1b[32mgreen");
        assert_eq!(e.term.scrollback.len(), 3);
        let mut next = Config::default();
        next.scrollback = 1;
        next.bell = false;
        next.cursor_shape = crate::config::CursorShape::Beam;
        next.theme.bg = 0x010203;
        next.theme.fg = 0x0a0b0c;
        next.theme.palette[2] = 0x11ee22;
        e.term.apply_config(&next);
        assert_eq!(e.term.scrollback.len(), 1);
        assert_eq!(e.term.theme().bg, 0x010203);
        assert_eq!(e.term.theme().fg, 0x0a0b0c);
        assert_eq!(e.term.cursor_shape(), crate::config::CursorShape::Beam);
        let line = e.term.visible_line(0).unwrap();
        assert!(line.iter().any(|c| c.fg == 0x11ee22));
    }

    #[test]
    fn scrollback_reuses_lines_and_caps() {
        let mut e = Emulator::new(5, 2);
        e.feed(b"\x1b[?25l");
        let mut data = Vec::new();
        for i in 0..2100 {
            data.extend_from_slice(format!("{}\r\n", i % 10).as_bytes());
        }
        e.feed(&data);
        assert_eq!(e.term.scrollback.len(), crate::config::SCROLLBACK_LINES);
    }

    #[test]
    fn kitty_graphics_payload_without_esc_is_not_printed() {
        let mut e = Emulator::new(10, 2);
        let b64 = base64_encode(&[255, 0, 0, 255]);
        let seq = format!("\x1b_Gf=32,s=1,v=1,a=t,i=6;{b64}\x1b\\");
        let payload = seq.find(&b64).unwrap();
        e.feed(&seq.as_bytes()[..payload + 2]);
        e.feed(&seq.as_bytes()[payload + 2..payload + b64.len()]);
        e.feed(&seq.as_bytes()[payload + b64.len()..]);
        assert!(e.term.graphics().image(6).is_some());
        let line = e.term.visible_line(0).unwrap();
        assert!(line.iter().all(|c| c.ch == ' '));
    }

    #[test]
    fn kitty_graphics_apc_places_and_moves_cursor() {
        let mut e = Emulator::new(10, 4);
        e.term.set_cell_size(8, 16);
        let b64 = crate::util::base64_encode(&[255, 0, 0, 255]);
        let seq = format!("\x1b_Gf=32,s=1,v=1,a=T,i=5;{b64}\x1b\\");
        let split = seq.len() / 2;
        e.feed(&seq.as_bytes()[..split]);
        assert!(e.term.graphics().image(5).is_none());
        e.feed(&seq.as_bytes()[split..]);
        let img = e.term.graphics().image(5).expect("image stored");
        assert_eq!((img.width, img.height), (1, 1));
        assert_eq!(img.pixels[0], 0xffff_0000);
        assert_eq!(e.term.graphics().placements.len(), 1);
        let p = &e.term.graphics().placements[0];
        assert_eq!((p.line, p.col, p.display_rows), (0, 0, 1));
        assert_eq!(e.term.placement_view_row(p), Some(0));
        assert_eq!(e.term.cursor(), (1, 1));
        assert_eq!(e.term.take_response(), b"\x1b_Gi=5;OK\x1b\\".to_vec());
    }

    #[test]
    fn kitty_graphics_cursor_policy_c1_stays_put() {
        let mut e = Emulator::new(10, 4);
        e.term.set_cell_size(8, 16);
        let b64 = crate::util::base64_encode(&[255, 0, 0, 255]);
        let seq = format!("\x1b_Gf=32,s=1,v=1,a=T,i=5,C=1;{b64}\x1b\\");
        e.feed(seq.as_bytes());
        assert_eq!(e.term.cursor(), (0, 0));
        assert_eq!(e.term.graphics().placements.len(), 1);
    }

    #[test]
    fn kitty_graphics_alt_placements_clear_on_leave() {
        let mut e = Emulator::new(8, 3);
        e.term.set_cell_size(8, 8);
        e.feed(b"\x1b[?1049h");
        let b64 = crate::util::base64_encode(&[1, 2, 3, 255]);
        let seq = format!("\x1b_Gf=32,s=1,v=1,a=T,i=1;{b64}\x1b\\");
        e.feed(seq.as_bytes());
        assert_eq!(e.term.graphics().placements.len(), 1);
        assert!(e.term.graphics().placements[0].alt);
        e.feed(b"\x1b[?1049l");
        assert!(e.term.graphics().placements.is_empty());
        assert!(e.term.graphics().image(1).is_some());
    }

    #[test]
    fn kitty_graphics_clear_screen_removes_visible_placements() {
        let mut e = Emulator::new(8, 3);
        e.term.set_cell_size(8, 8);
        let b64 = crate::util::base64_encode(&[1, 2, 3, 255]);
        let seq = format!("\x1b_Gf=32,s=1,v=1,a=T,i=3;{b64}\x1b\\");
        e.feed(seq.as_bytes());
        assert_eq!(e.term.graphics().placements.len(), 1);
        e.feed(b"\x1b[H\x1b[2J");
        assert!(e.term.graphics().placements.is_empty());
        assert!(e.term.graphics().image(3).is_some());
    }

    #[test]
    fn kitty_graphics_scrollback_clear_keeps_visible_screen_placement() {
        let mut e = Emulator::new(8, 3);
        e.term.set_cell_size(8, 8);
        let b64 = crate::util::base64_encode(&[1, 2, 3, 255]);
        let seq = format!("\x1b_Gf=32,s=1,v=1,a=T,i=4;{b64}\x1b\\");
        e.feed(seq.as_bytes());
        e.feed(b"\x1b[3J");
        assert_eq!(e.term.graphics().placements.len(), 1);
    }

    #[test]
    fn kitty_graphics_prune_with_scrollback() {
        let mut cfg = Config::default();
        cfg.scrollback = 1;
        let mut e = Emulator::new_with_config(4, 2, &cfg);
        e.term.set_cell_size(8, 8);
        e.feed(b"\x1b[2;1H");
        let b64 = crate::util::base64_encode(&[1, 2, 3, 255]);
        let seq = format!("\x1b_Gf=32,s=1,v=1,a=T,i=2,C=1;{b64}\x1b\\");
        e.feed(seq.as_bytes());
        assert_eq!(e.term.graphics().placements.len(), 1);
        e.feed(b"\r\n\r\n");
        assert_eq!(e.term.graphics().placements.len(), 1);
        e.feed(b"\r\n");
        assert!(e.term.graphics().placements.is_empty());
        assert!(e.term.graphics().image(2).is_some());
    }
}
