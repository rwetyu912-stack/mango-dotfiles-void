use std::cmp::Ordering;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::config::Config;
use crate::desktop;
use crate::search;
use crate::types::{category_label, App, Category, ResultItem, GROUP_ORDER};

pub const QUERY_MAX: usize = 256;

pub fn now_epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn mono_ns() -> u64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe {
        libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts);
    }
    (ts.tv_sec as u64).wrapping_mul(1_000_000_000) + ts.tv_nsec as u64
}

fn getenv_nonempty(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn write_file_atomic(path: &str, data: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = Path::new(path).parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = format!("{}.tmp.{}", path, std::process::id());
    fs::write(&tmp, data)?;
    match fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

pub struct State {
    pub cfg: Config,
    pub apps: Vec<App>,
    pub visible: Vec<ResultItem>,
    pub categories: Vec<Category>,
    pub category: Category,
    pub category_labels: Vec<String>,
    pub custom_categories: bool,
    pub custom_category_index: usize,

    query_buf: [u8; QUERY_MAX],
    pub query_len: usize,
    pub cursor: usize,

    pub selected: usize,
    pub view_start: usize,
    pub hover_chip: Option<usize>,
    pub hover_row: Option<usize>,

    pending_launch: Option<usize>,
    pub last_search_ns: u64,
}

impl State {
    pub fn new(cfg: Config) -> State {
        let apps = desktop::discover();
        Self::from_apps(cfg, apps)
    }

    pub fn from_apps(cfg: Config, apps: Vec<App>) -> State {
        let mut state = State {
            cfg,
            apps,
            visible: Vec::new(),
            categories: Vec::new(),
            category: Category::All,
            category_labels: Vec::new(),
            custom_categories: false,
            custom_category_index: 0,
            query_buf: [0u8; QUERY_MAX],
            query_len: 0,
            cursor: 0,
            selected: 0,
            view_start: 0,
            hover_chip: None,
            hover_row: None,
            pending_launch: None,
            last_search_ns: 0,
        };
        state.load_favorites();
        state.load_usage();
        state.build_categories();
        state.refresh_results();
        state
    }

    pub fn from_dmenu(
        mut cfg: Config,
        apps: Vec<App>,
        mut groups: Option<Vec<String>>,
    ) -> State {
        let mut custom_categories = false;
        let mut category_labels = Vec::new();
        if let Some(ref mut given) = groups {
            custom_categories = true;
            cfg.categories_enabled = true;
            let mut labels = vec!["Semua".to_string()];
            for raw in given.drain(..) {
                let label = raw.trim();
                if label.is_empty()
                    || label == "Semua"
                    || labels.iter().any(|existing| existing == label)
                {
                    continue;
                }
                if labels.len() >= 12 {
                    break;
                }
                labels.push(label.to_string());
            }
            for app in &apps {
                let label = app.group_label.trim();
                if !label.is_empty()
                    && label != "Semua"
                    && !labels.iter().any(|existing| existing == label)
                    && labels.len() < 12
                {
                    labels.push(label.to_string());
                }
            }
            category_labels = labels;
        }
        let mut state = State {
            cfg,
            apps,
            visible: Vec::new(),
            categories: Vec::new(),
            category: Category::All,
            category_labels,
            custom_categories,
            custom_category_index: 0,
            query_buf: [0u8; QUERY_MAX],
            query_len: 0,
            cursor: 0,
            selected: 0,
            view_start: 0,
            hover_chip: None,
            hover_row: None,
            pending_launch: None,
            last_search_ns: 0,
        };
        state.refresh_results();
        state
    }

    pub fn query(&self) -> &[u8] {
        &self.query_buf[..self.query_len]
    }

    #[allow(dead_code)]
    pub fn query_str(&self) -> std::borrow::Cow<'_, str> {
        String::from_utf8_lossy(self.query())
    }

    pub fn build_categories(&mut self) {
        self.categories.clear();
        self.categories.push(Category::All);
        self.categories.push(Category::Favorites);
        for g in GROUP_ORDER {
            if self.apps.iter().any(|app| app.group == g) {
                self.categories.push(g);
            }
        }
        self.category_labels = self
            .categories
            .iter()
            .map(|&cat| {
                if cat == Category::Favorites {
                    format!("\u{f005} {}", category_label(cat))
                } else {
                    category_label(cat).to_string()
                }
            })
            .collect();
    }

    pub fn category_count(&self, cat: Category) -> usize {
        self.apps
            .iter()
            .filter(|app| match cat {
                Category::All => true,
                Category::Favorites => app.favorite,
                other => app.group == other,
            })
            .count()
    }

    pub fn active_category_index(&self) -> usize {
        if self.custom_categories {
            return self
                .custom_category_index
                .min(self.category_labels.len().saturating_sub(1));
        }
        self.categories
            .iter()
            .position(|&c| c == self.category)
            .unwrap_or(0)
    }

    pub fn is_active_category_index(&self, idx: usize) -> bool {
        if self.custom_categories {
            self.custom_category_index == idx
        } else {
            self.categories.get(idx) == Some(&self.category)
        }
    }

    pub fn is_favorites_category(&self) -> bool {
        !self.custom_categories && self.category == Category::Favorites
    }

    fn matches_category(&self, app: &App, cat: Category) -> bool {
        if self.custom_categories {
            if self.custom_category_index == 0 {
                return true;
            }
            return self
                .category_labels
                .get(self.custom_category_index)
                .map_or(true, |label| app.group_label == *label);
        }
        match cat {
            Category::All => true,
            Category::Favorites => app.favorite,
            other => app.group == other,
        }
    }

    pub fn refresh_results(&mut self) {
        let t0 = mono_ns();
        let source = self.query().to_vec();
        let mut fold_buf = [0u8; QUERY_MAX];
        let n = search::fold_ascii(&mut fold_buf, &source);
        let q = search::parse_query(&fold_buf[..n]);
        let now = now_epoch();
        self.visible.clear();
        for (i, app) in self.apps.iter().enumerate() {
            if !self.matches_category(app, self.category) {
                continue;
            }
            if let Some(sc) = search::score_app(app, &q, now) {
                self.visible.push(ResultItem {
                    app_index: i,
                    score: sc.score,
                    mask: sc.mask,
                });
            }
        }
        self.visible.sort_by(search::result_less_than);
        if self.visible.is_empty() {
            self.selected = 0;
        } else if self.selected >= self.visible.len() {
            self.selected = self.visible.len() - 1;
        }
        self.view_start = 0;
        self.ensure_visible();
        self.last_search_ns = mono_ns().saturating_sub(t0);
    }

    pub fn ensure_visible(&mut self) {
        if self.visible.is_empty() {
            self.view_start = 0;
            return;
        }
        if self.cfg.grid {
            let cols = self.cfg.grid_cols.clamp(1, 8) as usize;
            let rows = self.cfg.grid_rows.clamp(1, 6) as usize;
            let page = cols * rows;
            if self.selected < self.view_start {
                self.view_start = (self.selected / cols) * cols;
            }
            if self.selected >= self.view_start + page {
                self.view_start = ((self.selected / cols) + 1 - rows) * cols;
            }
            let total_rows = (self.visible.len() + cols - 1) / cols;
            let max_start = total_rows.saturating_sub(rows) * cols;
            if self.view_start > max_start {
                self.view_start = max_start;
            }
            return;
        }
        let rows = self.cfg.lines.max(1) as usize;
        if self.selected < self.view_start {
            self.view_start = self.selected;
        }
        if self.selected >= self.view_start + rows {
            self.view_start = self.selected + 1 - rows;
        }
        let max_start = self.visible.len().saturating_sub(rows);
        if self.view_start > max_start {
            self.view_start = max_start;
        }
    }

    pub fn move_selection(&mut self, delta: i32) -> bool {
        if self.visible.is_empty() {
            return false;
        }
        let old = self.selected;
        let cur = self.selected as i64;
        let max_i = (self.visible.len() - 1) as i64;
        self.selected = (cur + delta as i64).clamp(0, max_i) as usize;
        self.ensure_visible();
        self.selected != old
    }

    pub fn scroll_view(&mut self, delta: i32) -> bool {
        if self.cfg.grid {
            let cols = self.cfg.grid_cols.clamp(1, 8) as usize;
            let rows = self.cfg.grid_rows.clamp(1, 6) as usize;
            let page = cols * rows;
            if self.visible.len() <= page {
                return false;
            }
            let total_rows = (self.visible.len() + cols - 1) / cols;
            let max_start_row = total_rows.saturating_sub(rows) as i64;
            let cur = (self.view_start / cols) as i64;
            let next = (cur + delta as i64).clamp(0, max_start_row) as usize * cols;
            if next == self.view_start {
                return false;
            }
            self.view_start = next;
            if self.selected < self.view_start {
                self.selected = self.view_start;
            }
            if self.selected >= self.view_start + page {
                self.selected = self.view_start + page - 1;
            }
            return true;
        }
        let rows = self.cfg.lines.max(1) as usize;
        if self.visible.len() <= rows {
            return false;
        }
        let max_start = self.visible.len() - rows;
        let cur = self.view_start as i64;
        let max_i = max_start as i64;
        let next = (cur + delta as i64).clamp(0, max_i) as usize;
        if next == self.view_start {
            return false;
        }
        self.view_start = next;
        if self.selected < self.view_start {
            self.selected = self.view_start;
        }
        if self.selected >= self.view_start + rows {
            self.selected = self.view_start + rows - 1;
        }
        true
    }

    pub fn select_row(&mut self, row: usize) -> bool {
        let cap = if self.cfg.grid {
            self.cfg.grid_cols.clamp(1, 8) as usize * self.cfg.grid_rows.clamp(1, 6) as usize
        } else {
            self.cfg.lines.max(1) as usize
        };
        if row >= cap {
            return false;
        }
        let idx = self.view_start + row;
        if idx >= self.visible.len() {
            return false;
        }
        self.hover_row = Some(row);
        if self.selected == idx {
            return false;
        }
        self.selected = idx;
        self.ensure_visible();
        true
    }

    pub fn activate_selected(&mut self) {
        if self.visible.is_empty() {
            return;
        }
        self.pending_launch = Some(self.visible[self.selected].app_index);
    }

    pub fn take_pending_launch(&mut self) -> Option<usize> {
        self.pending_launch.take()
    }

    pub fn record_launch(&mut self, app_index: usize) {
        if app_index >= self.apps.len() {
            return;
        }
        let app = &mut self.apps[app_index];
        if app.use_count < u32::MAX {
            app.use_count += 1;
        }
        app.last_used = now_epoch();
        self.save_usage();
    }

    pub fn toggle_favorite_selected(&mut self) -> bool {
        if self.visible.is_empty() {
            return false;
        }
        let app_index = self.visible[self.selected].app_index;
        self.apps[app_index].favorite = !self.apps[app_index].favorite;
        self.save_favorites();
        self.refresh_results();
        true
    }

    pub fn set_category_index(&mut self, idx: usize) -> bool {
        if self.custom_categories {
            if idx >= self.category_labels.len() || idx == self.custom_category_index {
                return false;
            }
            self.custom_category_index = idx;
            self.selected = 0;
            self.view_start = 0;
            self.hover_chip = Some(idx);
            self.refresh_results();
            return true;
        }
        if idx >= self.categories.len() {
            return false;
        }
        if self.categories[idx] == self.category {
            return false;
        }
        self.category = self.categories[idx];
        self.selected = 0;
        self.view_start = 0;
        self.hover_chip = Some(idx);
        self.refresh_results();
        true
    }

    pub fn cycle_category(&mut self, step: i32) -> bool {
        let count = if self.custom_categories {
            self.category_labels.len()
        } else {
            self.categories.len()
        };
        if count == 0 {
            return false;
        }
        let cur = self.active_category_index() as i64;
        let next_i = (cur + step as i64).rem_euclid(count as i64);
        self.set_category_index(next_i as usize)
    }

    pub fn set_hover_chip(&mut self, idx: Option<usize>) -> bool {
        if self.hover_chip == idx {
            return false;
        }
        self.hover_chip = idx;
        true
    }

    pub fn set_hover_row(&mut self, row: Option<usize>) -> bool {
        if self.hover_row == row {
            return false;
        }
        self.hover_row = row;
        true
    }

    pub fn insert_text(&mut self, text: &[u8]) -> bool {
        if text.is_empty() || self.query_len + text.len() > QUERY_MAX {
            return false;
        }
        let cursor = self.cursor;
        let qlen = self.query_len;
        if cursor < qlen {
            self.query_buf
                .copy_within(cursor..qlen, cursor + text.len());
        }
        self.query_buf[cursor..cursor + text.len()].copy_from_slice(text);
        self.query_len += text.len();
        self.cursor += text.len();
        self.selected = 0;
        self.view_start = 0;
        self.refresh_results();
        true
    }

    #[allow(dead_code)]
    pub fn insert_text_str(&mut self, text: &str) -> bool {
        self.insert_text(text.as_bytes())
    }

    fn prev_codepoint(&self, pos: usize) -> usize {
        if pos == 0 {
            return 0;
        }
        let mut p = pos - 1;
        while p > 0 && (self.query_buf[p] & 0xC0) == 0x80 {
            p -= 1;
        }
        p
    }

    fn next_codepoint(&self, pos: usize) -> usize {
        if pos >= self.query_len {
            return self.query_len;
        }
        let mut p = pos + 1;
        while p < self.query_len && (self.query_buf[p] & 0xC0) == 0x80 {
            p += 1;
        }
        p
    }

    pub fn backspace(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        let start = self.prev_codepoint(self.cursor);
        let n = self.cursor - start;
        let tail = self.query_len - self.cursor;
        if tail > 0 {
            self.query_buf
                .copy_within(self.cursor..self.query_len, start);
        }
        self.query_len -= n;
        self.cursor = start;
        self.selected = 0;
        self.view_start = 0;
        self.refresh_results();
        true
    }

    pub fn delete_forward(&mut self) -> bool {
        if self.cursor >= self.query_len {
            return false;
        }
        let end = self.next_codepoint(self.cursor);
        let n = end - self.cursor;
        let tail = self.query_len - end;
        if tail > 0 {
            self.query_buf
                .copy_within(end..self.query_len, self.cursor);
        }
        self.query_len -= n;
        self.selected = 0;
        self.view_start = 0;
        self.refresh_results();
        true
    }

    pub fn delete_word_back(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        let mut start = self.cursor;
        while start > 0 && self.query_buf[start - 1] == b' ' {
            start -= 1;
        }
        while start > 0 && self.query_buf[start - 1] != b' ' {
            start -= 1;
        }
        let n = self.cursor - start;
        let tail = self.query_len - self.cursor;
        if tail > 0 {
            self.query_buf
                .copy_within(self.cursor..self.query_len, start);
        }
        self.query_len -= n;
        self.cursor = start;
        self.selected = 0;
        self.view_start = 0;
        self.refresh_results();
        true
    }

    pub fn kill_to_end(&mut self) -> bool {
        if self.cursor >= self.query_len {
            return false;
        }
        self.query_len = self.cursor;
        self.selected = 0;
        self.view_start = 0;
        self.refresh_results();
        true
    }

    pub fn clear_query(&mut self) -> bool {
        if self.query_len == 0 {
            return false;
        }
        self.query_len = 0;
        self.cursor = 0;
        self.selected = 0;
        self.view_start = 0;
        self.refresh_results();
        true
    }

    pub fn cursor_left(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.cursor = self.prev_codepoint(self.cursor);
        true
    }

    pub fn cursor_right(&mut self) -> bool {
        if self.cursor >= self.query_len {
            return false;
        }
        self.cursor = self.next_codepoint(self.cursor);
        true
    }

    pub fn cursor_home(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.cursor = 0;
        true
    }

    pub fn cursor_end(&mut self) -> bool {
        if self.cursor == self.query_len {
            return false;
        }
        self.cursor = self.query_len;
        true
    }

    fn config_home() -> String {
        let home = getenv_nonempty("HOME").unwrap_or_else(|| "/home".to_string());
        getenv_nonempty("XDG_CONFIG_HOME").unwrap_or_else(|| format!("{}/.config", home))
    }

    fn cache_home() -> String {
        let home = getenv_nonempty("HOME").unwrap_or_else(|| "/home".to_string());
        getenv_nonempty("XDG_CACHE_HOME").unwrap_or_else(|| format!("{}/.cache", home))
    }

    pub fn favorites_path(&self) -> String {
        format!("{}/ryulaunch/favorites", Self::config_home())
    }

    fn legacy_favorites_path() -> String {
        format!("{}/rushlaunch/favorites", Self::config_home())
    }

    pub fn usage_path(&self) -> String {
        format!("{}/ryulaunch/usage.tsv", Self::cache_home())
    }

    fn legacy_usage_path() -> String {
        format!("{}/rushlaunch/usage.tsv", Self::cache_home())
    }

    fn read_state_file(primary: &str, legacy: &str, max_bytes: usize) -> Option<String> {
        for path in [primary, legacy] {
            let Ok(meta) = fs::metadata(path) else {
                continue;
            };
            if meta.len() > max_bytes as u64 {
                continue;
            }
            if let Ok(data) = fs::read(path) {
                if !data.is_empty() || Path::new(primary).exists() {
                    return Some(String::from_utf8_lossy(&data).into_owned());
                }
            }
        }
        None
    }

    pub fn load_favorites(&mut self) {
        let primary = self.favorites_path();
        let legacy = Self::legacy_favorites_path();
        let Some(data) = Self::read_state_file(&primary, &legacy, 512 * 1024) else {
            return;
        };
        for raw in data.split('\n') {
            let id = raw.trim_matches(|c| c == ' ' || c == '\t' || c == '\r');
            if id.is_empty() {
                continue;
            }
            for app in &mut self.apps {
                if app.id == id {
                    app.favorite = true;
                }
            }
        }
    }

    pub fn save_favorites(&mut self) {
        let path = self.favorites_path();
        let mut buf = String::new();
        for app in &self.apps {
            if !app.favorite {
                continue;
            }
            buf.push_str(&app.id);
            buf.push('\n');
        }
        let _ = write_file_atomic(&path, buf.as_bytes());
    }

    pub fn load_usage(&mut self) {
        let primary = self.usage_path();
        let legacy = Self::legacy_usage_path();
        let Some(data) = Self::read_state_file(&primary, &legacy, 1024 * 1024) else {
            return;
        };
        for raw in data.split('\n') {
            let line = raw.trim_matches(|c| c == ' ' || c == '\t' || c == '\r');
            if line.is_empty() {
                continue;
            }
            let mut cols = line.split('\t');
            let Some(id) = cols.next() else {
                continue;
            };
            let Some(count_s) = cols.next() else {
                continue;
            };
            let last_s = cols.next().unwrap_or("0");
            let Ok(count) = count_s.parse::<u32>() else {
                continue;
            };
            let last = last_s.parse::<i64>().unwrap_or(0);
            for app in &mut self.apps {
                if app.id == id {
                    app.use_count = count;
                    app.last_used = last;
                }
            }
        }
    }

    pub fn save_usage(&mut self) {
        let path = self.usage_path();
        let mut buf = String::new();
        for app in &self.apps {
            if app.use_count == 0 {
                continue;
            }
            buf.push_str(&format!("{}\t{}\t{}\n", app.id, app.use_count, app.last_used));
        }
        let _ = write_file_atomic(&path, buf.as_bytes());
    }
}

pub fn parse_dmenu_lines(input: &str) -> Vec<App> {
    let mut apps = Vec::new();
    for raw in input.lines() {
        let line = raw.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        let (icon, label) = match line.split_once('\t') {
            Some((icon, label)) => (icon.trim(), label.trim()),
            None => ("", line.trim()),
        };
        if label.is_empty() {
            continue;
        }
        let mut app = App::blank(
            &format!("dmenu:{}", apps.len()),
            label,
            "",
            "",
            "",
            Category::Utilities,
        );
        app.icon = icon.to_string();
        apps.push(app);
    }
    apps
}

pub fn parse_dmenu_lines_grouped(input: &str) -> Vec<App> {
    let mut apps = Vec::new();
    for raw in input.lines() {
        let line = raw.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        let mut fields = line.split('\t');
        let label = fields.next().unwrap_or("").trim();
        if label.is_empty() {
            continue;
        }
        let group = fields.next().unwrap_or("").trim();
        let keywords = fields.next().unwrap_or("").trim();
        let mut app = App::blank(
            &format!("dmenu:{}", apps.len()),
            label,
            "",
            "",
            keywords,
            Category::Utilities,
        );
        app.group_label = group.to_string();
        apps.push(app);
    }
    apps
}

#[allow(dead_code)]
fn _ordering_hint(a: &ResultItem, b: &ResultItem) -> Ordering {
    search::result_less_than(a, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_state() -> State {
        let mut s = State {
            cfg: Config::default(),
            apps: Vec::new(),
            visible: Vec::new(),
            categories: Vec::new(),
            category: Category::All,
            category_labels: Vec::new(),
            custom_categories: false,
            custom_category_index: 0,
            query_buf: [0u8; QUERY_MAX],
            query_len: 0,
            cursor: 0,
            selected: 0,
            view_start: 0,
            hover_chip: None,
            hover_row: None,
            pending_launch: None,
            last_search_ns: 0,
        };
        s.apps = Vec::new();
        s
    }

    #[test]
    fn query_editing_and_cursor_utf8() {
        let mut state = test_state();
        assert!(state.insert_text_str("abc"));
        assert_eq!(state.query(), b"abc");
        assert!(state.cursor_left());
        assert!(state.insert_text_str("é"));
        assert_eq!(state.query_str(), "abéc");
        assert_eq!(state.cursor, 4);
        assert!(state.backspace());
        assert_eq!(state.query_str(), "abc");
        assert!(state.cursor_left());
        assert!(state.delete_forward());
        assert_eq!(state.query_str(), "ac");
        assert!(state.clear_query());
        assert_eq!(state.query(), b"");
    }

    #[test]
    fn scroll_view_clamps_window_and_selection() {
        let mut state = test_state();
        state.cfg.lines = 3;
        for i in 0..10 {
            state.visible.push(ResultItem {
                app_index: i,
                score: 0.0,
                mask: 0,
            });
        }
        state.selected = 0;
        assert!(state.scroll_view(2));
        assert_eq!(state.view_start, 2);
        assert_eq!(state.selected, 2);
        assert!(state.scroll_view(100));
        assert_eq!(state.view_start, 7);
        assert_eq!(state.selected, 7);
        assert!(state.scroll_view(-100));
        assert_eq!(state.view_start, 0);
        assert_eq!(state.selected, 2);
        assert!(!state.scroll_view(-1));
    }

    #[test]
    fn dmenu_lines_parse_optional_icon_and_skip_empty() {
        let apps = parse_dmenu_lines("Lock\nsystem-reboot\tReboot\n\n  \nsystem-shutdown\tShutdown\r\n");
        assert_eq!(apps.len(), 3);
        assert_eq!(apps[0].name, "Lock");
        assert_eq!(apps[0].icon, "");
        assert_eq!(apps[1].name, "Reboot");
        assert_eq!(apps[1].icon, "system-reboot");
        assert_eq!(apps[2].name, "Shutdown");
        assert_eq!(apps[2].icon, "system-shutdown");
    }

    #[test]
    fn dmenu_state_filters_with_query() {
        let mut cfg = Config::default();
        cfg.categories_enabled = false;
        let apps = parse_dmenu_lines("Lock\nLogout\nReboot\n");
        let mut state = State::from_dmenu(cfg, apps, None);
        assert_eq!(state.visible.len(), 3);
        state.insert_text_str("reb");
        assert_eq!(state.visible.len(), 1);
        assert_eq!(state.apps[state.visible[0].app_index].name, "Reboot");
    }

    #[test]
    fn grouped_dmenu_parses_category_keywords_and_filters() {
        let apps = parse_dmenu_lines_grouped(
            "😀 grinning face\tEkspresi\tface, grin, laugh\n🔥 fire\tSimbol\tburn, flame\n",
        );
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].name, "😀 grinning face");
        assert_eq!(apps[0].group_label, "Ekspresi");
        assert_eq!(apps[0].keywords_fold, "face, grin, laugh");
        let cfg = Config::default();
        let mut state = State::from_dmenu(
            cfg,
            apps,
            Some(vec!["Ekspresi".to_string(), "Simbol".to_string()]),
        );
        assert_eq!(state.category_labels, vec!["Semua", "Ekspresi", "Simbol"]);
        assert_eq!(state.visible.len(), 2);
        assert!(state.set_category_index(2));
        assert_eq!(state.visible.len(), 1);
        assert_eq!(state.apps[state.visible[0].app_index].name, "🔥 fire");
        assert!(state.cycle_category(1));
        assert_eq!(state.active_category_index(), 0);
        state.insert_text_str("laugh");
        assert_eq!(state.visible.len(), 1);
        assert_eq!(state.apps[state.visible[0].app_index].name, "😀 grinning face");
    }

    #[test]
    fn category_cycling_wraps() {
        let mut state = test_state();
        state.categories = vec![Category::All, Category::Internet, Category::System];
        state.category = Category::All;
        assert!(state.cycle_category(1));
        assert_eq!(state.category, Category::Internet);
        assert!(state.cycle_category(-1));
        assert_eq!(state.category, Category::All);
        assert!(state.cycle_category(-1));
        assert_eq!(state.category, Category::System);
    }
}
