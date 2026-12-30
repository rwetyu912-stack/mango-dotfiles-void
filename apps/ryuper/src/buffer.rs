use crate::syntax::{syntax_lex_line, SyntaxDef};

pub const UNDO_MAX: usize = 512;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cursor {
    pub row: usize,
    pub col: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndoKind {
    Other,
    Insert,
    Delete,
}

#[derive(Clone)]
struct UndoEntry {
    row: usize,
    old_lines: Vec<Vec<u8>>,
    new_lines: Vec<Vec<u8>>,
    cur_before: Cursor,
    cur_after: Cursor,
    kind: UndoKind,
    trailing_before: bool,
    trailing_after: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FileStat {
    dev: u64,
    ino: u64,
    size: u64,
    mtime_sec: i64,
    mtime_nsec: i64,
}

pub struct Buffer {
    pub lines: Vec<Vec<u8>>,
    pub trailing_newline: bool,
    pub row: usize,
    pub col: usize,
    pub row_off: usize,
    pub hscroll: usize,
    pub filename: Option<String>,
    pub dirty: bool,
    pub show_linenos: bool,
    pub relative_linenos: bool,
    pub tab_width: usize,
    pub crlf: bool,
    pub invalid_utf8: bool,
    pub binary: bool,
    pub file_stat: Option<FileStat>,
    undo: Vec<UndoEntry>,
    pub undo_pos: usize,
    pub edit_version: u64,
    pub edit_row: Option<usize>,
    pub syntax: Option<&'static SyntaxDef>,
    pub syntax_forced: bool,
    pub syn_states: Vec<u8>,
    pub syn_valid: usize,
    pub syn_version: u64,
    pub tok_kinds: Vec<u8>,
    pub last_swap_ms: i64,
    pub last_swap_version: u64,
}

impl Buffer {
    pub fn new() -> Self {
        Buffer {
            lines: vec![Vec::new()],
            trailing_newline: false,
            row: 0,
            col: 0,
            row_off: 0,
            hscroll: 0,
            filename: None,
            dirty: false,
            show_linenos: false,
            relative_linenos: false,
            tab_width: 4,
            crlf: false,
            invalid_utf8: false,
            binary: false,
            file_stat: None,
            undo: Vec::new(),
            undo_pos: 0,
            edit_version: 0,
            edit_row: None,
            syntax: None,
            syntax_forced: false,
            syn_states: Vec::new(),
            syn_valid: 0,
            syn_version: 0,
            tok_kinds: Vec::new(),
            last_swap_ms: 0,
            last_swap_version: 0,
        }
    }

    pub fn reset(&mut self) {
        let show = self.show_linenos;
        let relative = self.relative_linenos;
        let tab_width = self.tab_width;
        let syntax = self.syntax;
        let syntax_forced = self.syntax_forced;
        *self = Buffer::new();
        self.show_linenos = show;
        self.relative_linenos = relative;
        self.tab_width = tab_width;
        self.syntax = syntax;
        self.syntax_forced = syntax_forced;
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    fn mark_edit(&mut self, row: usize) {
        let row = row.min(self.lines.len());
        self.edit_row = Some(match self.edit_row {
            Some(er) => er.min(row),
            None => row,
        });
        self.edit_version = self.edit_version.wrapping_add(1);
        if self.edit_version == 0 {
            self.edit_version = 1;
        }
    }

    fn undo_truncate_redo(&mut self) {
        self.undo.truncate(self.undo_pos);
    }

    fn undo_drop_oldest(&mut self) {
        if self.undo.is_empty() {
            return;
        }
        self.undo.remove(0);
        if self.undo_pos > 0 {
            self.undo_pos -= 1;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn undo_push(
        &mut self,
        row: usize,
        old_lines: Vec<Vec<u8>>,
        new_lines: Vec<Vec<u8>>,
        before: Cursor,
        after: Cursor,
        kind: UndoKind,
        trailing_after: bool,
    ) {
        self.undo_truncate_redo();
        let trailing_before = self.trailing_newline;

        if kind != UndoKind::Other && self.undo_pos > 0 {
            let prev = &mut self.undo[self.undo_pos - 1];
            if prev.kind == kind
                && prev.row == row
                && prev.old_lines.len() == 1
                && prev.new_lines.len() == 1
                && old_lines.len() == 1
                && new_lines.len() == 1
                && prev.cur_after == before
            {
                prev.new_lines = new_lines;
                prev.cur_after = after;
                prev.trailing_after = trailing_after;
                return;
            }
        }

        if self.undo.len() >= UNDO_MAX {
            self.undo_drop_oldest();
        }
        self.undo.push(UndoEntry {
            row,
            old_lines,
            new_lines,
            cur_before: before,
            cur_after: after,
            kind,
            trailing_before,
            trailing_after,
        });
        self.undo_pos = self.undo.len();
    }

    fn splice_range(&mut self, row: usize, del_count: usize, ins: &[Vec<u8>]) {
        self.mark_edit(row);
        let row = row.min(self.lines.len());
        let del_count = del_count.min(self.lines.len() - row);
        let mut copy: Vec<Vec<u8>> = ins.to_vec();
        if del_count == 0 && copy.is_empty() {
            return;
        }
        if self.lines.len() - del_count + copy.len() == 0 {
            copy.push(Vec::new());
        }
        self.lines.splice(row..row + del_count, copy);
    }

    pub fn undo(&mut self) {
        if self.undo_pos == 0 {
            return;
        }
        let e = self.undo[self.undo_pos - 1].clone();
        self.splice_range(e.row, e.new_lines.len(), &e.old_lines);
        self.row = e.cur_before.row;
        self.col = e.cur_before.col;
        self.trailing_newline = e.trailing_before;
        self.undo_pos -= 1;
        self.dirty = true;
    }

    pub fn redo(&mut self) {
        if self.undo_pos >= self.undo.len() {
            return;
        }
        let e = self.undo[self.undo_pos].clone();
        self.splice_range(e.row, e.old_lines.len(), &e.new_lines);
        self.row = e.cur_after.row;
        self.col = e.cur_after.col;
        self.trailing_newline = e.trailing_after;
        self.undo_pos += 1;
        self.dirty = true;
    }

    fn cursor_clamp(&mut self) {
        if self.lines.is_empty() {
            self.lines.push(Vec::new());
        }
        if self.row >= self.lines.len() {
            self.row = self.lines.len() - 1;
        }
        let len = self.lines[self.row].len();
        self.col = utf8_clamp(&self.lines[self.row], self.col.min(len));
    }

    pub fn set_cursor(&mut self, row: usize, col: usize) {
        self.cursor_clamp();
        let row = row.min(self.lines.len() - 1);
        self.row = row;
        self.col = utf8_clamp(&self.lines[row], col.min(self.lines[row].len()));
    }

    pub fn insert_bytes(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        self.cursor_clamp();
        let row = self.row;
        let len = self.lines[row].len();
        let col = self.col.min(len);
        self.mark_edit(row);
        let old_line = self.lines[row].clone();
        self.lines[row].splice(col..col, bytes.iter().copied());
        self.col = col + bytes.len();
        let new_line = self.lines[row].clone();
        let before = Cursor { row, col };
        let after = Cursor { row, col: self.col };
        let trailing = self.trailing_newline;
        self.undo_push(
            row,
            vec![old_line],
            vec![new_line],
            before,
            after,
            UndoKind::Insert,
            trailing,
        );
        self.dirty = true;
    }

    pub fn insert_text(&mut self, text: &[u8]) {
        if text.is_empty() {
            return;
        }
        let newlines = text.iter().filter(|&&b| b == b'\n').count();
        if newlines == 0 {
            self.insert_bytes(text);
            return;
        }
        self.cursor_clamp();
        let row = self.row;
        let col = self.col.min(self.lines[row].len());
        let left = self.lines[row][..col].to_vec();
        let right = self.lines[row][col..].to_vec();
        let old_line = self.lines[row].clone();

        let new_count = newlines + 1;
        let mut new_arr: Vec<Vec<u8>> = Vec::with_capacity(new_count);
        let mut seg = 0usize;
        let mut start = 0usize;
        let mut last_len = 0usize;
        for i in 0..=text.len() {
            if i != text.len() && text[i] != b'\n' {
                continue;
            }
            let part = &text[start..i];
            if seg == 0 {
                let mut line = Vec::with_capacity(left.len() + part.len());
                line.extend_from_slice(&left);
                line.extend_from_slice(part);
                new_arr.push(line);
            } else if seg == new_count - 1 {
                last_len = part.len();
                let mut line = Vec::with_capacity(part.len() + right.len());
                line.extend_from_slice(part);
                line.extend_from_slice(&right);
                new_arr.push(line);
            } else {
                new_arr.push(part.to_vec());
            }
            seg += 1;
            start = i + 1;
        }

        let before = Cursor { row, col };
        let after = Cursor {
            row: row + newlines,
            col: last_len,
        };
        let trailing = self.trailing_newline;
        self.splice_range(row, 1, &new_arr);
        self.row = after.row;
        self.col = after.col;
        self.undo_push(
            before.row,
            vec![old_line],
            new_arr,
            before,
            after,
            UndoKind::Other,
            trailing,
        );
        self.dirty = true;
    }

    pub fn delete_range(&mut self, mut r1: usize, mut c1: usize, mut r2: usize, mut c2: usize) {
        if self.lines.is_empty() {
            return;
        }
        r1 = r1.min(self.lines.len() - 1);
        r2 = r2.min(self.lines.len() - 1);
        c1 = c1.min(self.lines[r1].len());
        c2 = c2.min(self.lines[r2].len());
        if r1 > r2 || (r1 == r2 && c1 > c2) {
            std::mem::swap(&mut r1, &mut r2);
            std::mem::swap(&mut c1, &mut c2);
        }
        if r1 == r2 && c1 == c2 {
            return;
        }
        let count = r2 - r1 + 1;
        let old_arr = self.lines[r1..=r2].to_vec();
        let mut merged = Vec::with_capacity(c1 + self.lines[r2].len() - c2);
        merged.extend_from_slice(&self.lines[r1][..c1]);
        merged.extend_from_slice(&self.lines[r2][c2..]);

        let before = Cursor {
            row: self.row,
            col: self.col,
        };
        let after = Cursor { row: r1, col: c1 };
        self.splice_range(r1, count, &[merged.clone()]);
        self.row = after.row;
        self.col = after.col;
        let mut trailing_after = self.trailing_newline;
        if self.lines.len() == 1 && self.lines[0].is_empty() {
            trailing_after = false;
        }
        self.undo_push(
            r1,
            old_arr,
            vec![merged],
            before,
            after,
            UndoKind::Other,
            trailing_after,
        );
        self.trailing_newline = trailing_after;
        self.dirty = true;
    }

    pub fn enter(&mut self) {
        self.cursor_clamp();
        let row = self.row;
        let at = self.col.min(self.lines[row].len());
        let old_line = self.lines[row].clone();
        let first = self.lines[row][..at].to_vec();
        let second = self.lines[row][at..].to_vec();
        let before = Cursor { row, col: at };
        let after = Cursor {
            row: row + 1,
            col: 0,
        };
        let trailing = self.trailing_newline;
        let new_arr = vec![first, second];
        self.splice_range(row, 1, &new_arr);
        self.row = after.row;
        self.col = 0;
        self.undo_push(
            before.row,
            vec![old_line],
            new_arr,
            before,
            after,
            UndoKind::Other,
            trailing,
        );
        self.dirty = true;
    }

    pub fn backspace(&mut self) {
        self.cursor_clamp();
        let row = self.row;
        self.mark_edit(row.saturating_sub(1));
        if self.col > 0 {
            let prev = utf8_prev(&self.lines[row], self.col);
            let n = self.col - prev;
            let before = Cursor { row, col: self.col };
            let old_line = self.lines[row].clone();
            self.lines[row].drain(prev..prev + n);
            self.col = prev;
            let new_line = self.lines[row].clone();
            let after = Cursor { row, col: self.col };
            let trailing = self.trailing_newline;
            self.undo_push(
                row,
                vec![old_line],
                vec![new_line],
                before,
                after,
                UndoKind::Delete,
                trailing,
            );
            self.dirty = true;
            return;
        }
        if row == 0 {
            return;
        }
        let before = Cursor { row, col: 0 };
        let old_arr = vec![self.lines[row - 1].clone(), self.lines[row].clone()];
        let mut merged = Vec::with_capacity(old_arr[0].len() + old_arr[1].len());
        merged.extend_from_slice(&old_arr[0]);
        merged.extend_from_slice(&old_arr[1]);
        let new_col = old_arr[0].len();
        let trailing = self.trailing_newline;
        self.splice_range(row - 1, 2, &[merged.clone()]);
        self.row = row - 1;
        self.col = new_col;
        let after = Cursor {
            row: self.row,
            col: self.col,
        };
        self.undo_push(
            self.row,
            old_arr,
            vec![merged],
            before,
            after,
            UndoKind::Other,
            trailing,
        );
        self.dirty = true;
    }

    pub fn delete(&mut self) {
        self.cursor_clamp();
        let row = self.row;
        self.mark_edit(row);
        if self.col < self.lines[row].len() {
            let next = utf8_next(&self.lines[row], self.col);
            let n = next - self.col;
            let before = Cursor { row, col: self.col };
            let old_line = self.lines[row].clone();
            self.lines[row].drain(self.col..self.col + n);
            let new_line = self.lines[row].clone();
            let after = before;
            let trailing = self.trailing_newline;
            self.undo_push(
                row,
                vec![old_line],
                vec![new_line],
                before,
                after,
                UndoKind::Delete,
                trailing,
            );
            self.dirty = true;
            return;
        }
        if row + 1 >= self.lines.len() {
            return;
        }
        let before = Cursor { row, col: self.col };
        let old_arr = vec![self.lines[row].clone(), self.lines[row + 1].clone()];
        let mut merged = Vec::with_capacity(old_arr[0].len() + old_arr[1].len());
        merged.extend_from_slice(&old_arr[0]);
        merged.extend_from_slice(&old_arr[1]);
        let new_col = old_arr[0].len();
        let trailing = self.trailing_newline;
        self.splice_range(row, 2, &[merged.clone()]);
        self.col = new_col;
        let after = Cursor { row, col: new_col };
        self.undo_push(
            row,
            old_arr,
            vec![merged],
            before,
            after,
            UndoKind::Other,
            trailing,
        );
        self.dirty = true;
    }

    pub fn move_left(&mut self) {
        self.cursor_clamp();
        if self.col > 0 {
            self.col = utf8_prev(&self.lines[self.row], self.col);
        } else if self.row > 0 {
            self.row -= 1;
            self.col = self.lines[self.row].len();
        }
    }

    pub fn move_right(&mut self) {
        self.cursor_clamp();
        let row = self.row;
        if self.col < self.lines[row].len() {
            self.col = utf8_next(&self.lines[row], self.col);
        } else if row + 1 < self.lines.len() {
            self.row += 1;
            self.col = 0;
        }
    }

    pub fn move_up(&mut self) {
        self.cursor_clamp();
        if self.row > 0 {
            self.row -= 1;
        }
        let len = self.lines[self.row].len();
        self.col = utf8_clamp(&self.lines[self.row], self.col.min(len));
    }

    pub fn move_down(&mut self) {
        self.cursor_clamp();
        if self.row + 1 < self.lines.len() {
            self.row += 1;
        }
        let len = self.lines[self.row].len();
        self.col = utf8_clamp(&self.lines[self.row], self.col.min(len));
    }

    pub fn move_end(&mut self) {
        self.cursor_clamp();
        self.col = self.lines[self.row].len();
    }

    pub fn page_up(&mut self, page: usize) {
        self.cursor_clamp();
        if page > self.row {
            self.row = 0;
        } else {
            self.row -= page;
        }
        let len = self.lines[self.row].len();
        self.col = utf8_clamp(&self.lines[self.row], self.col.min(len));
    }

    pub fn page_down(&mut self, page: usize) {
        self.cursor_clamp();
        if self.row + page >= self.lines.len() {
            self.row = self.lines.len() - 1;
        } else {
            self.row += page;
        }
        let len = self.lines[self.row].len();
        self.col = utf8_clamp(&self.lines[self.row], self.col.min(len));
    }

    pub fn move_doc_start(&mut self) {
        self.row = 0;
        self.col = 0;
    }

    pub fn move_doc_end(&mut self) {
        self.row = self.lines.len().saturating_sub(1);
        self.col = self.lines[self.row].len();
    }

    pub fn move_line_first_nonspace(&mut self) {
        self.cursor_clamp();
        let line = &self.lines[self.row];
        let mut i = 0;
        while i < line.len() && (line[i] == b' ' || line[i] == b'\t') {
            i += 1;
        }
        self.col = if self.col == i { 0 } else { i };
    }

    pub fn move_word_right(&mut self) {
        self.cursor_clamp();
        let mut first = true;
        loop {
            let row = self.row;
            if self.col >= self.lines[row].len() {
                if row + 1 >= self.lines.len() {
                    return;
                }
                self.row += 1;
                self.col = 0;
                first = false;
                continue;
            }
            let (cp, n) = utf8_decode(&self.lines[row], self.col);
            if first && is_word_cp(cp) {
                while self.col < self.lines[row].len() {
                    let (cp2, n2) = utf8_decode(&self.lines[row], self.col);
                    if !is_word_cp(cp2) {
                        break;
                    }
                    self.col += n2;
                }
                first = false;
                continue;
            }
            first = false;
            if is_word_cp(cp) {
                return;
            }
            self.col += n;
        }
    }

    pub fn move_word_left(&mut self) {
        self.cursor_clamp();
        loop {
            let row = self.row;
            if self.col == 0 {
                if row == 0 {
                    return;
                }
                self.row -= 1;
                self.col = self.lines[self.row].len();
                continue;
            }
            let prev = utf8_prev(&self.lines[row], self.col);
            let (cp, _) = utf8_decode(&self.lines[row], prev);
            self.col = prev;
            if !is_word_cp(cp) {
                continue;
            }
            while self.col > 0 {
                let p = utf8_prev(&self.lines[row], self.col);
                let (pcp, _) = utf8_decode(&self.lines[row], p);
                if !is_word_cp(pcp) {
                    break;
                }
                self.col = p;
            }
            return;
        }
    }

    pub fn move_paragraph_prev(&mut self) {
        self.cursor_clamp();
        for r in (1..=self.row).rev() {
            if self.lines[r - 1].is_empty() {
                self.row = r - 1;
                self.col = 0;
                return;
            }
        }
        self.row = 0;
        self.col = 0;
    }

    pub fn move_paragraph_next(&mut self) {
        self.cursor_clamp();
        for r in self.row + 1..self.lines.len() {
            if self.lines[r].is_empty() {
                self.row = r;
                self.col = 0;
                return;
            }
        }
        self.move_doc_end();
    }

    pub fn delete_line(&mut self) {
        self.cursor_clamp();
        let row = self.row;
        let before = Cursor {
            row: self.row,
            col: self.col,
        };
        let old_arr = vec![self.lines[row].clone()];
        let trailing_after;
        if self.lines.len() == 1 {
            let empty = Vec::new();
            self.splice_range(0, 1, &[empty.clone()]);
            self.row = 0;
            self.col = 0;
            trailing_after = false;
            let after = Cursor { row: 0, col: 0 };
            self.undo_push(
                0,
                old_arr,
                vec![empty],
                before,
                after,
                UndoKind::Other,
                trailing_after,
            );
            self.trailing_newline = trailing_after;
        } else {
            self.splice_range(row, 1, &[]);
            let new_len = self.lines.len();
            let after_row = if row < new_len { row } else { new_len - 1 };
            let len = self.lines[after_row].len();
            let after_col = utf8_clamp(&self.lines[after_row], before.col.min(len));
            self.row = after_row;
            self.col = after_col;
            trailing_after = self.trailing_newline;
            let after = Cursor {
                row: after_row,
                col: after_col,
            };
            self.undo_push(
                row,
                old_arr,
                Vec::new(),
                before,
                after,
                UndoKind::Other,
                trailing_after,
            );
        }
        self.dirty = true;
    }

    pub fn duplicate_line(&mut self) {
        self.cursor_clamp();
        let row = self.row;
        let before = Cursor {
            row: self.row,
            col: self.col,
        };
        let new_arr = vec![self.lines[row].clone()];
        let trailing = self.trailing_newline;
        self.splice_range(row + 1, 0, &new_arr);
        let after = Cursor {
            row: row + 1,
            col: before.col,
        };
        self.row = after.row;
        self.col = after.col;
        self.undo_push(
            row + 1,
            Vec::new(),
            new_arr,
            before,
            after,
            UndoKind::Other,
            trailing,
        );
        self.dirty = true;
    }

    pub fn move_lines(&mut self, r1: usize, r2: usize, dir: i32) {
        self.cursor_clamp();
        if dir != -1 && dir != 1 {
            return;
        }
        if r1 > r2 || r2 >= self.lines.len() {
            return;
        }
        let before = Cursor {
            row: self.row,
            col: self.col,
        };
        let trailing = self.trailing_newline;
        if dir < 0 {
            if r1 == 0 {
                return;
            }
            let row = r1 - 1;
            let count = r2 - r1 + 2;
            let block = count - 1;
            let old_arr = self.lines[row..row + count].to_vec();
            let mut new_arr = Vec::with_capacity(count);
            for i in 0..block {
                new_arr.push(old_arr[i + 1].clone());
            }
            new_arr.push(old_arr[0].clone());
            self.splice_range(row, count, &new_arr);
            let after = Cursor {
                row: before.row - 1,
                col: before.col,
            };
            self.row = after.row;
            self.col = after.col;
            self.undo_push(
                row,
                old_arr,
                new_arr,
                before,
                after,
                UndoKind::Other,
                trailing,
            );
        } else {
            if r2 + 1 >= self.lines.len() {
                return;
            }
            let row = r1;
            let count = r2 - r1 + 2;
            let block = count - 1;
            let old_arr = self.lines[row..row + count].to_vec();
            let mut new_arr = Vec::with_capacity(count);
            new_arr.push(old_arr[block].clone());
            for i in 0..block {
                new_arr.push(old_arr[i].clone());
            }
            self.splice_range(row, count, &new_arr);
            let after = Cursor {
                row: before.row + 1,
                col: before.col,
            };
            self.row = after.row;
            self.col = after.col;
            self.undo_push(
                row,
                old_arr,
                new_arr,
                before,
                after,
                UndoKind::Other,
                trailing,
            );
        }
        self.dirty = true;
    }

    pub fn indent_range(&mut self, r1: usize, r2: usize) {
        self.cursor_clamp();
        if r1 > r2 || r1 >= self.lines.len() {
            return;
        }
        let r2 = r2.min(self.lines.len() - 1);
        let count = r2 - r1 + 1;
        let before = Cursor {
            row: self.row,
            col: self.col,
        };
        let old_arr = self.lines[r1..=r2].to_vec();
        let mut new_arr = Vec::with_capacity(count);
        for line in &old_arr {
            let mut nl = Vec::with_capacity(line.len() + 1);
            nl.push(b'\t');
            nl.extend_from_slice(line);
            new_arr.push(nl);
        }
        let mut after = before;
        if before.row >= r1 && before.row <= r2 && before.col > 0 {
            after.col += 1;
        }
        let trailing = self.trailing_newline;
        self.splice_range(r1, count, &new_arr);
        self.row = after.row;
        self.col = after.col;
        self.undo_push(
            r1,
            old_arr,
            new_arr,
            before,
            after,
            UndoKind::Other,
            trailing,
        );
        self.dirty = true;
    }

    pub fn outdent_range(&mut self, r1: usize, r2: usize) {
        self.cursor_clamp();
        if r1 > r2 || r1 >= self.lines.len() {
            return;
        }
        let r2 = r2.min(self.lines.len() - 1);
        let count = r2 - r1 + 1;
        let before = Cursor {
            row: self.row,
            col: self.col,
        };
        let old_arr = self.lines[r1..=r2].to_vec();
        let mut new_arr = Vec::with_capacity(count);
        let mut changed = false;
        for line in &old_arr {
            let cut = outdent_prefix(line, self.tab_width);
            if cut > 0 {
                changed = true;
            }
            new_arr.push(line[cut..].to_vec());
        }
        if !changed {
            return;
        }
        let mut after = before;
        if before.row >= r1 && before.row <= r2 {
            let cut = outdent_prefix(&old_arr[before.row - r1], self.tab_width);
            after.col = before.col.saturating_sub(cut);
        }
        let trailing = self.trailing_newline;
        self.splice_range(r1, count, &new_arr);
        self.row = after.row;
        self.col = after.col;
        self.undo_push(
            r1,
            old_arr,
            new_arr,
            before,
            after,
            UndoKind::Other,
            trailing,
        );
        self.dirty = true;
    }

    pub fn replace_all(&mut self, query: &[u8], repl: &[u8]) -> usize {
        if query.is_empty() || self.lines.is_empty() {
            return 0;
        }
        if query == repl {
            return 0;
        }
        let qlen = query.len();
        let rlen = repl.len();
        let mut counts = vec![0usize; self.lines.len()];
        let mut total = 0usize;
        for (i, line) in self.lines.iter().enumerate() {
            let mut count = 0;
            let mut j = 0;
            while j + qlen <= line.len() {
                if &line[j..j + qlen] == query {
                    count += 1;
                    j += qlen;
                } else {
                    j += 1;
                }
            }
            counts[i] = count;
            total += count;
        }
        if total == 0 {
            return 0;
        }
        let before = Cursor {
            row: self.row,
            col: self.col,
        };
        let old_arr = self.lines.clone();
        let mut new_arr = Vec::with_capacity(self.lines.len());
        for (i, line) in self.lines.iter().enumerate() {
            if counts[i] == 0 {
                new_arr.push(line.clone());
                continue;
            }
            let mut out = Vec::with_capacity(line.len() + counts[i] * (rlen.max(qlen)));
            let mut src = 0;
            while src < line.len() {
                if src + qlen <= line.len() && &line[src..src + qlen] == query {
                    out.extend_from_slice(repl);
                    src += qlen;
                } else {
                    out.push(line[src]);
                    src += 1;
                }
            }
            new_arr.push(out);
        }
        let old_len = self.lines.len();
        let trailing = self.trailing_newline;
        self.splice_range(0, old_len, &new_arr);
        if self.row >= self.lines.len() {
            self.row = self.lines.len() - 1;
        }
        let len = self.lines[self.row].len();
        self.col = utf8_clamp(&self.lines[self.row], self.col.min(len));
        let after = Cursor {
            row: self.row,
            col: self.col,
        };
        self.undo_push(
            0,
            old_arr,
            new_arr,
            before,
            after,
            UndoKind::Other,
            trailing,
        );
        self.dirty = true;
        total
    }

    pub fn find_next(&self, query: &[u8], skip_current: bool) -> Option<Cursor> {
        if query.is_empty() || self.lines.is_empty() {
            return None;
        }
        let qlen = query.len();
        let start_row = self.row % self.lines.len();
        for step in 0..=self.lines.len() {
            let row = (start_row + step) % self.lines.len();
            let line = &self.lines[row];
            let start = if step == 0 && skip_current {
                if self.col < line.len() {
                    utf8_next(line, self.col)
                } else {
                    line.len()
                }
            } else {
                0
            };
            if let Some(pos) = find_in_line(line, query, start) {
                let _ = qlen;
                return Some(Cursor { row, col: pos });
            }
        }
        None
    }

    pub fn find_prev(&self, query: &[u8], skip_current: bool) -> Option<Cursor> {
        if query.is_empty() || self.lines.is_empty() {
            return None;
        }
        let qlen = query.len();
        let start_row = self.row % self.lines.len();
        for step in 0..=self.lines.len() {
            let row = (start_row + self.lines.len() - step) % self.lines.len();
            let line = &self.lines[row];
            let mut limit = line.len();
            if step == 0 && skip_current && self.col < limit {
                limit = self.col;
            }
            if limit < qlen {
                continue;
            }
            for pos in (0..=limit - qlen).rev() {
                if &line[pos..pos + qlen] == query {
                    return Some(Cursor { row, col: pos });
                }
            }
        }
        None
    }

    pub fn load_memory(&mut self, data: &[u8]) {
        self.reset();
        let probe = data.len().min(8192);
        self.binary = data_looks_binary(&data[..probe]);
        self.invalid_utf8 = !utf8_valid_data(data);
        let mut crlf_count = 0usize;
        let mut lf_count = 0usize;
        for i in 0..data.len() {
            if data[i] == b'\n' {
                if i > 0 && data[i - 1] == b'\r' {
                    crlf_count += 1;
                } else {
                    lf_count += 1;
                }
            }
        }
        self.crlf = crlf_count > lf_count;
        self.trailing_newline = data.last() == Some(&b'\n');
        self.lines.clear();
        if data.is_empty() {
            self.lines.push(Vec::new());
        } else {
            let mut start = 0usize;
            for i in 0..data.len() {
                if data[i] != b'\n' {
                    continue;
                }
                let mut end = i;
                if end > start && data[end - 1] == b'\r' {
                    end -= 1;
                }
                self.lines.push(data[start..end].to_vec());
                start = i + 1;
            }
            if start < data.len() {
                self.lines.push(data[start..].to_vec());
            }
        }
        self.row = 0;
        self.col = 0;
        self.row_off = 0;
        self.hscroll = 0;
        self.dirty = false;
        self.mark_edit(0);
    }

    pub fn load(&mut self, path: &str) -> Result<(), String> {
        if let Ok(md) = std::fs::metadata(path) {
            if md.is_dir() {
                return Err(format!("{} adalah folder", path));
            }
        }
        let data = std::fs::read(path).map_err(|e| format!("{}: {}", path, e))?;
        self.load_memory(&data);
        self.record_file_stat(path);
        Ok(())
    }

    pub fn detect_binary(path: &str) -> Result<bool, String> {
        use std::io::Read;
        let mut f = std::fs::File::open(path).map_err(|e| format!("{}: {}", path, e))?;
        let mut buf = [0u8; 8192];
        let n = f.read(&mut buf).map_err(|e| format!("{}: {}", path, e))?;
        Ok(data_looks_binary(&buf[..n]))
    }

    fn record_file_stat(&mut self, path: &str) {
        use std::os::unix::fs::MetadataExt;
        match std::fs::metadata(path) {
            Ok(md) => {
                self.file_stat = Some(FileStat {
                    dev: md.dev(),
                    ino: md.ino(),
                    size: md.size(),
                    mtime_sec: md.mtime(),
                    mtime_nsec: md.mtime_nsec(),
                });
            }
            Err(_) => self.file_stat = None,
        }
    }

    pub fn refresh_file_stat(&mut self, path: &str) {
        self.record_file_stat(path);
    }

    pub fn file_changed(&self, path: &str) -> bool {
        use std::os::unix::fs::MetadataExt;
        if path.is_empty() {
            return false;
        }
        let md = match std::fs::metadata(path) {
            Ok(md) => md,
            Err(_) => return self.file_stat.is_some(),
        };
        let Some(st) = self.file_stat else {
            return true;
        };
        md.dev() != st.dev
            || md.ino() != st.ino
            || md.size() != st.size
            || md.mtime() != st.mtime_sec
            || md.mtime_nsec() != st.mtime_nsec
    }

    pub fn save(&mut self, path: &str) -> Result<(), String> {
        use std::ffi::{CStr, CString};
        use std::io::Write;
        use std::os::fd::FromRawFd;
        use std::os::unix::ffi::OsStrExt;
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        use std::path::{Path, PathBuf};

        if path.is_empty() {
            return Err("Nama file kosong".to_string());
        }
        let target = resolve_symlink_target(Path::new(path))?;
        let exists = match std::fs::metadata(&target) {
            Ok(md) => {
                if md.is_dir() {
                    return Err(format!("{} adalah folder", path));
                }
                Some(md)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(format!("{}: {}", path, e)),
        };
        if exists.is_some() {
            let ctarget = CString::new(target.as_os_str().as_bytes())
                .map_err(|_| "Path mengandung NUL".to_string())?;
            let ok = unsafe { libc::access(ctarget.as_ptr(), libc::W_OK) };
            if ok != 0 {
                let e = std::io::Error::last_os_error();
                return Err(format!("{}: {}", path, e));
            }
        }

        let dir: PathBuf = match target.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
            _ => PathBuf::from("."),
        };
        let mut tmpl = dir.as_os_str().as_bytes().to_vec();
        if !tmpl.ends_with(b"/") {
            tmpl.push(b'/');
        }
        tmpl.extend_from_slice(b".ryuper.tmp.XXXXXX\0");
        let fd = unsafe { libc::mkstemp(tmpl.as_mut_ptr() as *mut libc::c_char) };
        if fd < 0 {
            return Err(format!(
                "Gagal membuat file sementara: {}",
                std::io::Error::last_os_error()
            ));
        }
        let tmp_bytes = unsafe { CStr::from_ptr(tmpl.as_ptr() as *const libc::c_char) }.to_bytes();
        let tmp_path = PathBuf::from(std::ffi::OsStr::from_bytes(tmp_bytes));

        let mode: libc::mode_t = if let Some(md) = &exists {
            (md.permissions().mode() & 0o7777) as libc::mode_t
        } else {
            let mask = unsafe {
                let m = libc::umask(0);
                libc::umask(m);
                m
            };
            ((0o666 & !mask) as u32) as libc::mode_t
        };
        if unsafe { libc::fchmod(fd, mode) } != 0 {
            let err = std::io::Error::last_os_error();
            unsafe {
                libc::close(fd);
                libc::unlink(tmpl.as_ptr() as *const libc::c_char);
            }
            return Err(format!("Gagal mengatur izin file sementara: {}", err));
        }
        if let Some(md) = &exists {
            unsafe {
                libc::fchown(fd, md.uid(), md.gid());
            }
        }

        let mut file = unsafe { std::fs::File::from_raw_fd(fd) };
        let nl: &[u8] = if self.crlf { b"\r\n" } else { b"\n" };
        let mut write_result = Ok(());
        for (i, line) in self.lines.iter().enumerate() {
            if let Err(e) = file.write_all(line) {
                write_result = Err(e);
                break;
            }
            if i + 1 < self.lines.len() {
                if let Err(e) = file.write_all(nl) {
                    write_result = Err(e);
                    break;
                }
            }
        }
        if write_result.is_ok() && self.trailing_newline {
            if let Err(e) = file.write_all(nl) {
                write_result = Err(e);
            }
        }
        if write_result.is_ok() {
            if let Err(e) = file.flush() {
                write_result = Err(e);
            }
        }
        if write_result.is_ok() {
            if let Err(e) = file.sync_all() {
                write_result = Err(e);
            }
        }
        drop(file);
        if let Err(e) = write_result {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(format!("Gagal menulis {}: {}", path, e));
        }
        if let Err(e) = std::fs::rename(&tmp_path, &target) {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(format!("Gagal menyimpan {}: {}", path, e));
        }
        if let Ok(dirf) = std::fs::File::open(&dir) {
            let _ = dirf.sync_all();
        }
        self.dirty = false;
        if let Some(done) = self.undo.get_mut(self.undo_pos.saturating_sub(1)) {
            if self.undo_pos > 0 && done.kind != UndoKind::Other {
                done.kind = UndoKind::Other;
            }
        }
        self.record_file_stat(&target.to_string_lossy());
        Ok(())
    }
}

impl Default for Buffer {
    fn default() -> Self {
        Self::new()
    }
}

fn resolve_symlink_target(path: &std::path::Path) -> Result<std::path::PathBuf, String> {
    use std::path::PathBuf;
    let mut p: PathBuf = path.to_path_buf();
    for _ in 0..40 {
        match std::fs::symlink_metadata(&p) {
            Ok(md) if md.file_type().is_symlink() => {
                let link = std::fs::read_link(&p)
                    .map_err(|e| format!("Gagal membaca symlink {}: {}", p.display(), e))?;
                p = if link.is_absolute() {
                    link
                } else {
                    match p.parent() {
                        Some(parent) if !parent.as_os_str().is_empty() => parent.join(link),
                        _ => PathBuf::from(".").join(link),
                    }
                };
            }
            Ok(_) => return Ok(p),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(p),
            Err(e) => return Err(format!("{}: {}", p.display(), e)),
        }
    }
    Err(format!("Terlalu banyak level symlink: {}", path.display()))
}

fn find_in_line(line: &[u8], query: &[u8], start: usize) -> Option<usize> {
    let qlen = query.len();
    if qlen == 0 || qlen > line.len() || start > line.len() - qlen {
        return None;
    }
    (start..=line.len() - qlen).find(|&i| &line[i..i + qlen] == query)
}

fn outdent_prefix(line: &[u8], tab_width: usize) -> usize {
    if line.is_empty() {
        return 0;
    }
    if line[0] == b'\t' {
        return 1;
    }
    let width = if tab_width > 0 { tab_width } else { 4 };
    let mut n = 0;
    while n < line.len() && n < width && line[n] == b' ' {
        n += 1;
    }
    n
}

fn is_word_cp(cp: u32) -> bool {
    if cp == '_' as u32 {
        return true;
    }
    if cp < 0x80 {
        return (cp as u8).is_ascii_alphanumeric();
    }
    true
}

pub fn utf8_seq_len(c: u8) -> usize {
    if c < 0x80 {
        1
    } else if c & 0xe0 == 0xc0 {
        2
    } else if c & 0xf0 == 0xe0 {
        3
    } else if c & 0xf8 == 0xf0 {
        4
    } else {
        0
    }
}

pub fn utf8_clamp(s: &[u8], mut col: usize) -> usize {
    if col > s.len() {
        col = s.len();
    }
    while col > 0 && col < s.len() && (s[col] & 0xc0) == 0x80 {
        col -= 1;
    }
    col
}

pub fn utf8_prev(s: &[u8], mut col: usize) -> usize {
    if col == 0 {
        return 0;
    }
    if col > s.len() {
        col = s.len();
    }
    col -= 1;
    while col > 0 && (s[col] & 0xc0) == 0x80 {
        col -= 1;
    }
    col
}

pub fn utf8_next(s: &[u8], col: usize) -> usize {
    if col >= s.len() {
        return s.len();
    }
    let n = utf8_seq_len(s[col]);
    if n == 0 || col + n > s.len() {
        return col + 1;
    }
    for k in 1..n {
        if (s[col + k] & 0xc0) != 0x80 {
            return col + 1;
        }
    }
    col + n
}

pub fn utf8_decode(s: &[u8], i: usize) -> (u32, usize) {
    if i >= s.len() {
        return (0xfffd, 1);
    }
    let c = s[i];
    if c < 0x80 {
        return (c as u32, 1);
    }
    let n = utf8_seq_len(c);
    if n < 2 || i + n > s.len() {
        return (0xfffd, 1);
    }
    let mut v = (c & (0x7f >> n)) as u32;
    for j in 1..n {
        let b = s[i + j];
        if (b & 0xc0) != 0x80 {
            return (0xfffd, 1);
        }
        v = (v << 6) | (b & 0x3f) as u32;
    }
    (v, n)
}

pub fn utf8_valid_data(s: &[u8]) -> bool {
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if c < 0x80 {
            i += 1;
            continue;
        }
        let need: usize;
        let lo: u8;
        let hi: u8;
        if (0xc2..=0xdf).contains(&c) {
            need = 1;
            lo = 0x80;
            hi = 0xbf;
        } else if c == 0xe0 {
            need = 2;
            lo = 0xa0;
            hi = 0xbf;
        } else if (0xe1..=0xec).contains(&c) || (0xee..=0xef).contains(&c) {
            need = 2;
            lo = 0x80;
            hi = 0xbf;
        } else if c == 0xed {
            need = 2;
            lo = 0x80;
            hi = 0x9f;
        } else if c == 0xf0 {
            need = 3;
            lo = 0x90;
            hi = 0xbf;
        } else if (0xf1..=0xf3).contains(&c) {
            need = 3;
            lo = 0x80;
            hi = 0xbf;
        } else if c == 0xf4 {
            need = 3;
            lo = 0x80;
            hi = 0x8f;
        } else {
            return false;
        }
        if i + need >= s.len() {
            return false;
        }
        if s[i + 1] < lo || s[i + 1] > hi {
            return false;
        }
        for k in 2..=need {
            if (s[i + k] & 0xc0) != 0x80 {
                return false;
            }
        }
        i += need + 1;
    }
    true
}

pub fn data_looks_binary(buf: &[u8]) -> bool {
    if buf.is_empty() {
        return false;
    }
    if buf.contains(&0) {
        return true;
    }
    let mut ctrl = 0usize;
    for &c in buf {
        if c < 0x20 && !matches!(c, b'\n' | b'\r' | b'\t' | 0x0c | 0x08) {
            ctrl += 1;
        }
    }
    ctrl * 10 > buf.len()
}

pub fn visual_width(line: &[u8], upto: usize, tab_width: usize) -> usize {
    let upto = upto.min(line.len());
    let mut vcol = 0usize;
    let mut i = 0usize;
    while i < upto {
        let (cp, n) = utf8_decode(line, i);
        if cp == '\t' as u32 {
            let tw = if tab_width > 0 { tab_width } else { 4 };
            vcol += tw - (vcol % tw);
        } else {
            vcol += char_width_cp(cp, &line[i..(i + n).min(line.len())]);
        }
        i += n;
    }
    vcol
}

pub fn char_width_cp(cp: u32, raw: &[u8]) -> usize {
    if raw.len() == 1 && raw[0] >= 0x80 {
        return 1;
    }
    if cp == '\t' as u32 {
        return 1;
    }
    if cp < 0x20 || cp == 0x7f {
        return 1;
    }
    match char::from_u32(cp) {
        Some(ch) => {
            use unicode_width::UnicodeWidthChar;
            ch.width().unwrap_or(1)
        }
        None => 1,
    }
}

pub fn ensure_syn_states(b: &mut Buffer, n: usize) {
    if n > b.syn_states.len() {
        b.syn_states.resize(n, 0);
    }
}

pub fn ensure_tok_kinds(b: &mut Buffer, n: usize) {
    if n > b.tok_kinds.len() {
        b.tok_kinds.resize(n, 0);
    }
}

pub fn syn_invalidate(b: &mut Buffer) {
    b.syn_valid = 0;
    b.syn_version = 0;
}

pub fn sync_syntax(b: &mut Buffer) {
    let syn = match b.syntax {
        Some(s) if !b.lines.is_empty() => s,
        _ => {
            if b.syn_valid != 0 {
                b.syn_valid = 0;
            }
            b.syn_version = b.edit_version;
            b.edit_row = None;
            return;
        }
    };
    if b.syn_valid > b.lines.len() {
        b.syn_valid = b.lines.len();
    }
    if b.syn_valid == 0 || b.syn_version != b.edit_version {
        let start = if b.syn_valid == 0 {
            0
        } else {
            let er = b.edit_row.unwrap_or(b.syn_valid);
            er.min(b.syn_valid)
        };
        ensure_syn_states(b, b.lines.len());
        let mut st = if start > 0 {
            b.syn_states[start - 1]
        } else {
            0
        };
        for r in start..b.lines.len() {
            let mut dummy: [u8; 0] = [];
            st = syntax_lex_line(syn, &b.lines[r], st, &mut dummy);
            b.syn_states[r] = st;
        }
        b.syn_valid = b.lines.len();
        b.syn_version = b.edit_version;
        b.edit_row = None;
    }
}
