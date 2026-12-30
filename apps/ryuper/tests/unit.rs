use std::fs;
use std::os::unix::fs::{symlink, MetadataExt};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use ryuper::buffer::{utf8_clamp, utf8_decode, utf8_next, utf8_prev, Buffer, Cursor, UNDO_MAX};
use ryuper::config::{self, Config};
use ryuper::swap;
use ryuper::syntax::{
    syntax_detect, syntax_find, syntax_is, syntax_lex_line, syntax_name, SYN_COMMENT, SYN_HEADING,
    SYN_KEYWORD, SYN_LINK, SYN_NORMAL, SYN_NUMBER, SYN_PREPROC, SYN_STRING, SYN_TYPE,
};

static TMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn tmp_dir(label: &str) -> PathBuf {
    let n = TMP_COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("ryuper-{}-{}-{}", label, std::process::id(), n));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn type_bytes(b: &mut Buffer, s: &[u8]) {
    b.insert_bytes(s);
}

fn line(b: &Buffer, i: usize) -> &[u8] {
    &b.lines[i]
}

fn write_file(path: &PathBuf, data: &[u8]) {
    fs::write(path, data).unwrap();
}

fn file_equals(path: &PathBuf, data: &[u8]) -> bool {
    fs::read(path).map(|d| d == data).unwrap_or(false)
}

#[test]
fn edit_basics() {
    let mut b = Buffer::new();
    type_bytes(&mut b, b"hello");
    b.enter();
    type_bytes(&mut b, b"world");
    assert_eq!(b.len(), 2);
    assert_eq!(line(&b, 0), b"hello");
    assert_eq!(line(&b, 1), b"world");
    assert_eq!((b.row, b.col), (1, 5));

    b.backspace();
    assert_eq!(line(&b, 1), b"worl");
    b.delete();
    assert_eq!(line(&b, 1), b"worl");
    b.move_left();
    b.delete();
    assert_eq!(line(&b, 1), b"wor");
    b.set_cursor(1, 0);
    b.backspace();
    assert_eq!(b.len(), 1);
    assert_eq!(line(&b, 0), b"hellowor");
    assert_eq!((b.row, b.col), (0, 5));

    b.move_end();
    b.enter();
    assert_eq!(b.len(), 2);
    assert_eq!((b.row, b.col), (1, 0));
    b.backspace();
    assert_eq!(b.len(), 1);
    assert_eq!((b.row, b.col), (0, 8));
    assert_eq!(line(&b, 0), b"hellowor");
}

#[test]
fn undo_redo() {
    let mut b = Buffer::new();
    type_bytes(&mut b, b"abc");
    assert_eq!(b.undo_pos, 1);
    b.undo();
    assert_eq!(line(&b, 0), b"");
    b.redo();
    assert_eq!(line(&b, 0), b"abc");
    assert_eq!((b.row, b.col), (0, 3));

    b.enter();
    type_bytes(&mut b, b"de");
    assert_eq!(b.len(), 2);
    assert_eq!(line(&b, 1), b"de");
    b.undo();
    assert_eq!(line(&b, 1), b"");
    b.undo();
    assert_eq!(b.len(), 1);
    assert_eq!(line(&b, 0), b"abc");
    b.redo();
    b.redo();
    assert_eq!(b.len(), 2);
    assert_eq!(line(&b, 1), b"de");

    b.undo();
    b.undo();
    assert_eq!(b.len(), 1);
    type_bytes(&mut b, b"Z");
    assert_eq!(b.undo_pos, 1);
    b.redo();
    assert_eq!(line(&b, 0), b"abcZ");
    assert_eq!(b.undo_pos, 1);

    for _ in 0..700 {
        b.enter();
        type_bytes(&mut b, b"x");
    }
    assert!(b.undo_pos <= UNDO_MAX);
    while b.undo_pos > 0 {
        b.undo();
    }
    assert!(b.len() >= 1);
}

#[test]
fn joins_undo() {
    let mut b = Buffer::new();
    type_bytes(&mut b, b"ab");
    b.enter();
    type_bytes(&mut b, b"cd");
    b.enter();
    type_bytes(&mut b, b"ef");
    assert_eq!(b.len(), 3);

    b.set_cursor(2, 0);
    b.backspace();
    assert_eq!(b.len(), 2);
    assert_eq!(line(&b, 1), b"cdef");
    assert_eq!((b.row, b.col), (1, 2));
    b.undo();
    assert_eq!(b.len(), 3);
    assert_eq!(line(&b, 1), b"cd");
    assert_eq!(line(&b, 2), b"ef");
    b.redo();
    assert_eq!(b.len(), 2);
    assert_eq!(line(&b, 1), b"cdef");

    b.move_up();
    b.delete();
    assert_eq!(b.len(), 1);
    assert_eq!(line(&b, 0), b"abcdef");
    assert_eq!(b.col, 2);
    b.undo();
    assert_eq!(b.len(), 2);
    assert_eq!(line(&b, 0), b"ab");
    assert_eq!(line(&b, 1), b"cdef");
    assert_eq!((b.row, b.col), (0, 2));
    b.redo();
    assert_eq!(b.len(), 1);
    assert_eq!(line(&b, 0), b"abcdef");
    assert_eq!((b.row, b.col), (0, 2));
}

#[test]
fn utf8_helpers() {
    let mut b = Buffer::new();
    let s = "a\u{e9}\u{4e16}z".as_bytes();
    type_bytes(&mut b, s);
    assert_eq!(b.col, s.len());
    b.move_left();
    assert_eq!(b.col, s.len() - 1);
    b.move_left();
    assert_eq!(b.col, 3);
    assert_eq!(utf8_prev(s, 3), 1);
    assert_eq!(utf8_next(s, 1), 3);
    assert_eq!(utf8_clamp(s, 2), 1);
    b.backspace();
    assert_eq!(b.col, 1);
    assert_eq!(line(&b, 0), "a\u{4e16}z".as_bytes());
    b.delete();
    assert_eq!(line(&b, 0), b"az");

    let (cp, n) = utf8_decode("\u{4e16}".as_bytes(), 0);
    assert_eq!((cp, n), (0x4e16, 3));
    let (cp, n) = utf8_decode(&[0xff], 0);
    assert_eq!((cp, n), (0xfffd, 1));
    let (cp, n) = utf8_decode("\u{0410}".as_bytes(), 0);
    assert_eq!((cp, n), (0x0410, 2));
}

#[test]
fn search_and_micro_ops() {
    let mut b = Buffer::new();
    type_bytes(&mut b, b"alpha beta");
    b.enter();
    type_bytes(&mut b, b"gamma alpha");
    b.enter();
    type_bytes(&mut b, b"delta");
    b.set_cursor(0, 0);

    assert_eq!(
        b.find_next(b"alpha", false),
        Some(Cursor { row: 0, col: 0 })
    );
    b.set_cursor(0, 0);
    assert_eq!(b.find_next(b"alpha", true), Some(Cursor { row: 1, col: 6 }));
    b.set_cursor(1, 6);
    assert_eq!(b.find_next(b"alpha", true), Some(Cursor { row: 0, col: 0 }));
    assert_eq!(b.find_next(b"tidak", false), None);

    b.set_cursor(0, 1);
    assert_eq!(b.find_next(b"lpha", true), Some(Cursor { row: 1, col: 7 }));

    b.reset();
    type_bytes(&mut b, b"foo foo");
    b.enter();
    type_bytes(&mut b, b"bar foo");
    assert_eq!(b.replace_all(b"foo", b"baz"), 3);
    assert_eq!(line(&b, 0), b"baz baz");
    assert_eq!(line(&b, 1), b"bar baz");
    assert_eq!(b.replace_all(b"zzz", b"x"), 0);
    b.undo();
    assert_eq!(line(&b, 0), b"foo foo");
    assert_eq!(line(&b, 1), b"bar foo");
    b.redo();
    assert_eq!(line(&b, 0), b"baz baz");

    b.reset();
    type_bytes(&mut b, b"a");
    b.enter();
    type_bytes(&mut b, b"b");
    b.enter();
    type_bytes(&mut b, b"c");
    b.set_cursor(0, 0);
    b.move_lines(0, 0, 1);
    assert_eq!(line(&b, 0), b"b");
    assert_eq!(line(&b, 1), b"a");
    assert_eq!(b.row, 1);
    b.undo();
    assert_eq!(line(&b, 0), b"a");
    assert_eq!((b.row, b.col), (0, 0));

    b.reset();
    type_bytes(&mut b, b"abcd");
    b.enter();
    type_bytes(&mut b, b"efgh");
    b.delete_range(0, 2, 1, 2);
    assert_eq!(b.len(), 1);
    assert_eq!(line(&b, 0), b"abgh");
    assert_eq!((b.row, b.col), (0, 2));
    b.undo();
    assert_eq!(b.len(), 2);
    assert_eq!(line(&b, 0), b"abcd");
    assert_eq!(line(&b, 1), b"efgh");

    b.reset();
    type_bytes(&mut b, b"  hi");
    b.set_cursor(0, 0);
    b.move_line_first_nonspace();
    assert_eq!(b.col, 2);
    b.move_line_first_nonspace();
    assert_eq!(b.col, 0);
}

#[test]
fn syntax_detect_and_lex() {
    let c = syntax_detect(Some("src/main.c"), b"").unwrap();
    assert!(syntax_is(Some(c), "c"));
    assert!(!syntax_is(syntax_detect(Some("a.unknown"), b""), "c"));
    assert!(syntax_detect(Some("a.unknown"), b"").is_none());
    assert!(syntax_is(syntax_detect(Some("x.RS"), b""), "rust"));
    assert!(syntax_is(syntax_detect(Some("/dir/Makefile"), b""), "make"));
    assert!(syntax_is(
        syntax_detect(Some("script"), b"#!/usr/bin/env python3"),
        "python"
    ));
    assert!(syntax_is(
        syntax_detect(Some("script"), b"#!/bin/bash"),
        "shell"
    ));
    assert!(syntax_is(
        syntax_detect(Some("script"), b"#!/usr/bin/env node"),
        "javascript"
    ));
    assert!(syntax_is(syntax_find("py"), "python"));
    assert!(syntax_is(syntax_find("c++"), "cpp"));
    assert!(syntax_is(syntax_find("bash"), "shell"));
    assert!(syntax_is(syntax_find("md"), "markdown"));
    assert!(syntax_find("tidak-ada").is_none());
    assert_eq!(syntax_name(None), "text");
    assert_eq!(syntax_name(Some(c)), "c");

    let mut kinds = [0u8; 128];
    let cline = b"int x = 42; // hi";
    let st = syntax_lex_line(c, cline, 0, &mut kinds);
    assert_eq!(st, 0);
    assert_eq!(kinds[0], SYN_TYPE);
    assert_eq!(kinds[2], SYN_TYPE);
    assert_eq!(kinds[4], SYN_NORMAL);
    assert_eq!(kinds[8], SYN_NUMBER);
    assert_eq!(kinds[9], SYN_NUMBER);
    assert_eq!(kinds[12], SYN_COMMENT);
    assert_eq!(kinds[16], SYN_COMMENT);

    let open = b"/* open";
    let block_state = syntax_lex_line(c, open, 0, &mut kinds);
    assert_ne!(block_state, 0);
    assert_eq!(kinds[0], SYN_COMMENT);
    assert_eq!(kinds[6], SYN_COMMENT);
    let mid = b"still comment";
    let st = syntax_lex_line(c, mid, block_state, &mut kinds);
    assert_eq!(st, block_state);
    assert_eq!(kinds[0], SYN_COMMENT);
    assert_eq!(kinds[12], SYN_COMMENT);
    let close = b"*/ int x;";
    let st = syntax_lex_line(c, close, block_state, &mut kinds);
    assert_eq!(st, 0);
    assert_eq!(kinds[0], SYN_COMMENT);
    assert_eq!(kinds[1], SYN_COMMENT);
    assert_eq!(kinds[3], SYN_TYPE);
    assert_eq!(kinds[5], SYN_TYPE);

    let py = syntax_find("python").unwrap();
    let triple = b"s = \"\"\"doc";
    let py_state = syntax_lex_line(py, triple, 0, &mut kinds);
    assert_ne!(py_state, 0);
    assert_eq!(kinds[4], SYN_STRING);
    assert_eq!(kinds[6], SYN_STRING);
    let triple_mid = b"still doc";
    let st = syntax_lex_line(py, triple_mid, py_state, &mut kinds);
    assert_eq!(st, py_state);
    assert_eq!(kinds[0], SYN_STRING);
    let triple_end = b"\"\"\"";
    let st = syntax_lex_line(py, triple_end, py_state, &mut kinds);
    assert_eq!(st, 0);
    assert_eq!(kinds[0], SYN_STRING);
    assert_eq!(kinds[2], SYN_STRING);
    let deco = b"@decorator";
    syntax_lex_line(py, deco, 0, &mut kinds);
    assert_eq!(kinds[0], SYN_PREPROC);
    assert_eq!(kinds[1], SYN_PREPROC);

    let rs = syntax_find("rust").unwrap();
    let rsline = b"fn f<'a>(x: &'a str) { let c = 'x'; }";
    syntax_lex_line(rs, rsline, 0, &mut kinds);
    let lt = 5;
    assert_eq!(kinds[lt], SYN_TYPE);
    let ch = rsline.windows(3).position(|w| w == b"'x'").unwrap();
    assert_eq!(kinds[ch], SYN_STRING);
    assert_eq!(kinds[ch + 2], SYN_STRING);

    let json = syntax_find("json").unwrap();
    let jline = b"{\"key\": 12, \"ok\": true}";
    syntax_lex_line(json, jline, 0, &mut kinds);
    assert_eq!(kinds[1], SYN_STRING);
    assert_eq!(kinds[5], SYN_STRING);
    assert_eq!(kinds[8], SYN_NUMBER);
    assert_eq!(kinds[9], SYN_NUMBER);
    let jt = jline.windows(4).position(|w| w == b"true").unwrap();
    assert_eq!(kinds[jt], SYN_KEYWORD);

    let sh = syntax_find("shell").unwrap();
    let shline = b"echo $HOME ${USER} 'hi' # note";
    syntax_lex_line(sh, shline, 0, &mut kinds);
    let var1 = shline.windows(5).position(|w| w == b"$HOME").unwrap();
    let var2 = shline.windows(7).position(|w| w == b"${USER}").unwrap();
    let strp = shline.windows(4).position(|w| w == b"'hi'").unwrap();
    let comment = shline.windows(6).position(|w| w == b"# note").unwrap();
    assert_eq!(kinds[var1], SYN_TYPE);
    assert_eq!(kinds[var1 + 4], SYN_TYPE);
    assert_eq!(kinds[var2], SYN_TYPE);
    assert_eq!(kinds[var2 + 6], SYN_TYPE);
    assert_eq!(kinds[strp], SYN_STRING);
    assert_eq!(kinds[strp + 3], SYN_STRING);
    assert_eq!(kinds[comment], SYN_COMMENT);
    assert_eq!(kinds[0], SYN_TYPE);

    let md = syntax_find("markdown").unwrap();
    let head = b"## Judul";
    syntax_lex_line(md, head, 0, &mut kinds);
    assert_eq!(kinds[0], SYN_HEADING);
    let link = "lihat [situs](https://x) dan `kode`".as_bytes();
    syntax_lex_line(md, link, 0, &mut kinds);
    let lk = link.windows(7).position(|w| w == b"[situs]").unwrap();
    let code = link.windows(6).position(|w| w == b"`kode`").unwrap();
    assert_eq!(kinds[lk], SYN_LINK);
    assert_eq!(kinds[lk + 6], SYN_LINK);
    assert_eq!(kinds[code], SYN_STRING);
    assert_eq!(kinds[code + 5], SYN_STRING);
    let fence = b"```c";
    let md_state = syntax_lex_line(md, fence, 0, &mut kinds);
    assert_ne!(md_state, 0);
    assert_eq!(kinds[0], SYN_PREPROC);
    let fence_mid = b"int x;";
    let st = syntax_lex_line(md, fence_mid, md_state, &mut kinds);
    assert_eq!(st, md_state);
    assert_eq!(kinds[0], SYN_STRING);
    let fence_close = b"```";
    let st = syntax_lex_line(md, fence_close, md_state, &mut kinds);
    assert_eq!(st, 0);
    assert_eq!(kinds[0], SYN_PREPROC);

    let mk = syntax_find("make").unwrap();
    let mkline = b"include other.mk # komentar";
    syntax_lex_line(mk, mkline, 0, &mut kinds);
    assert_eq!(kinds[0], SYN_KEYWORD);
    assert_eq!(kinds[6], SYN_KEYWORD);
    let mkc = mkline.windows(10).position(|w| w == b"# komentar").unwrap();
    assert_eq!(kinds[mkc], SYN_COMMENT);
}

#[test]
fn files_save_load_symlink_stats() {
    let dir = tmp_dir("files");
    let mut b = Buffer::new();

    let p = dir.join("trail.txt");
    write_file(&p, b"one\ntwo\n");
    b.load(p.to_str().unwrap()).unwrap();
    assert_eq!(b.len(), 2);
    assert!(b.trailing_newline);
    assert!(!b.dirty);
    assert_eq!(line(&b, 0), b"one");
    assert_eq!(line(&b, 1), b"two");
    b.save(p.to_str().unwrap()).unwrap();
    assert!(file_equals(&p, b"one\ntwo\n"));

    let p = dir.join("notrail.txt");
    write_file(&p, b"a\nb");
    b.load(p.to_str().unwrap()).unwrap();
    assert_eq!(b.len(), 2);
    assert!(!b.trailing_newline);
    b.set_cursor(0, 0);
    type_bytes(&mut b, b"!");
    b.save(p.to_str().unwrap()).unwrap();
    assert!(file_equals(&p, b"!a\nb"));

    let p = dir.join("empty.txt");
    write_file(&p, b"");
    b.load(p.to_str().unwrap()).unwrap();
    assert_eq!(b.len(), 1);
    assert!(line(&b, 0).is_empty());
    assert!(!b.trailing_newline);
    type_bytes(&mut b, b"new");
    b.save(p.to_str().unwrap()).unwrap();
    assert!(file_equals(&p, b"new"));

    let p = dir.join("bin.dat");
    let bin = [b'a', 0, b'b', b'\n'];
    write_file(&p, &bin);
    b.load(p.to_str().unwrap()).unwrap();
    assert_eq!(b.len(), 1);
    assert_eq!(line(&b, 0).len(), 3);
    assert!(b.trailing_newline);
    b.save(p.to_str().unwrap()).unwrap();
    assert!(file_equals(&p, &bin));

    let p = dir.join("newfile.txt");
    b.reset();
    type_bytes(&mut b, b"fresh");
    b.save(p.to_str().unwrap()).unwrap();
    assert!(file_equals(&p, b"fresh"));
    let md = fs::metadata(&p).unwrap();
    assert!(md.is_file());
    assert_ne!(md.mode() & 0o777, 0);

    let missing_dir = dir.join("missing").join("x.txt");
    assert!(b.save(missing_dir.to_str().unwrap()).is_err());
    assert!(b.save("").is_err());
    assert!(b.save(dir.to_str().unwrap()).is_err());
    assert!(b.load(dir.to_str().unwrap()).is_err());

    let realp = dir.join("real.txt");
    let linkp = dir.join("link.txt");
    write_file(&realp, b"old\n");
    symlink(&realp, &linkp).unwrap();
    b.reset();
    b.load(linkp.to_str().unwrap()).unwrap();
    type_bytes(&mut b, b"new\n");
    b.save(linkp.to_str().unwrap()).unwrap();
    assert!(fs::symlink_metadata(&linkp)
        .unwrap()
        .file_type()
        .is_symlink());
    assert!(file_equals(&realp, b"new\nold\n"));

    let p = dir.join("rel.txt");
    write_file(&p, b"x\n");
    b.relative_linenos = true;
    b.load(p.to_str().unwrap()).unwrap();
    assert!(b.relative_linenos);
    b.reset();
    assert!(b.relative_linenos);

    let p = dir.join("tab.txt");
    write_file(&p, b"  x\n");
    b.tab_width = 2;
    b.load(p.to_str().unwrap()).unwrap();
    assert_eq!(b.tab_width, 2);
    b.outdent_range(0, 0);
    assert_eq!(line(&b, 0), b"x");
    b.save(p.to_str().unwrap()).unwrap();
    assert!(file_equals(&p, b"x\n"));
    assert_eq!(b.tab_width, 2);

    let p = dir.join("changed.txt");
    write_file(&p, b"orig\n");
    b.load(p.to_str().unwrap()).unwrap();
    assert!(!b.file_changed(p.to_str().unwrap()));
    write_file(&p, b"changed-longer\n");
    assert!(b.file_changed(p.to_str().unwrap()));

    let p2 = dir.join("appeared.txt");
    b.reset();
    write_file(&p2, b"x");
    assert!(b.file_changed(p2.to_str().unwrap()));

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn encoding_and_swap() {
    let dir = tmp_dir("encoding");
    let mut b = Buffer::new();

    let crlf = dir.join("crlf.txt");
    write_file(&crlf, b"one\r\ntwo\r\n");
    b.load(crlf.to_str().unwrap()).unwrap();
    assert_eq!(b.len(), 2);
    assert!(b.crlf);
    assert!(b.trailing_newline);
    assert!(!b.invalid_utf8);
    assert!(!b.binary);
    assert_eq!(line(&b, 0), b"one");
    assert_eq!(line(&b, 1), b"two");
    type_bytes(&mut b, b"X");
    b.save(crlf.to_str().unwrap()).unwrap();
    assert!(file_equals(&crlf, b"Xone\r\ntwo\r\n"));
    assert!(b.crlf);
    b.crlf = false;
    b.dirty = true;
    b.save(crlf.to_str().unwrap()).unwrap();
    assert!(file_equals(&crlf, b"Xone\ntwo\n"));
    b.reset();

    let lf = dir.join("lf.txt");
    write_file(&lf, b"a\nb\n");
    b.load(lf.to_str().unwrap()).unwrap();
    assert!(!b.crlf);
    b.crlf = true;
    b.dirty = true;
    b.save(lf.to_str().unwrap()).unwrap();
    assert!(file_equals(&lf, b"a\r\nb\r\n"));

    let bad = dir.join("bad.txt");
    let badutf = [b'o', b'k', 0xff, b'x', b'\n'];
    write_file(&bad, &badutf);
    b.reset();
    b.load(bad.to_str().unwrap()).unwrap();
    assert!(b.invalid_utf8);
    assert!(!b.binary);
    b.save(bad.to_str().unwrap()).unwrap();
    assert!(file_equals(&bad, &badutf));

    let nul = dir.join("nul.bin");
    let nlbin = [b'a', 0, b'b', b'\n'];
    write_file(&nul, &nlbin);
    assert!(Buffer::detect_binary(nul.to_str().unwrap()).unwrap());
    b.reset();
    b.load(nul.to_str().unwrap()).unwrap();
    assert!(b.binary);
    assert_eq!(line(&b, 0).len(), 3);
    b.save(nul.to_str().unwrap()).unwrap();
    assert!(file_equals(&nul, &nlbin));

    let plain = dir.join("plain.txt");
    write_file(&plain, b"hello\n");
    assert!(!Buffer::detect_binary(plain.to_str().unwrap()).unwrap());

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn config_and_swap_env() {
    let dir = tmp_dir("env");
    let cfg = dir.join("config.toml");
    let swapdir = dir.join("swap");

    std::env::set_var("RYUPER_CONFIG", cfg.to_str().unwrap());
    std::env::set_var("RYUPER_SWAP_DIR", swapdir.to_str().unwrap());

    let default = config::load();
    assert!(!default.linenos);
    assert!(default.autoindent);
    assert!(default.autoclose);
    assert_eq!(default.tabwidth, 4);
    assert_eq!(default.syntax, "auto");

    let c = Config {
        linenos: true,
        relativenumber: true,
        cursorline: true,
        autoindent: false,
        autoclose: false,
        tabwidth: 2,
        syntax: "python".to_string(),
    };
    config::save(&c).unwrap();
    let text = fs::read_to_string(&cfg).unwrap();
    assert!(text.contains("linenos = true"));
    assert!(text.contains("syntax = \"python\""));
    let loaded = config::load();
    assert!(loaded.linenos);
    assert!(loaded.relativenumber);
    assert!(loaded.cursorline);
    assert!(!loaded.autoindent);
    assert!(!loaded.autoclose);
    assert_eq!(loaded.tabwidth, 2);
    assert_eq!(loaded.syntax, "python");

    assert_eq!(config::canonical_syntax("PY").as_deref(), Some("python"));
    assert_eq!(config::canonical_syntax("off").as_deref(), Some("off"));
    assert_eq!(config::canonical_syntax("auto").as_deref(), Some("auto"));
    assert_eq!(config::canonical_syntax("bogus"), None);
    let sanitized = Config {
        tabwidth: 0,
        syntax: "bogus".to_string(),
        ..Config::default()
    }
    .sanitize();
    assert_eq!(sanitized.tabwidth, 4);
    assert_eq!(sanitized.syntax, "auto");

    let p = dir.join("swapfile.txt");
    write_file(&p, b"orig\n");
    let mut b = Buffer::new();
    b.load(p.to_str().unwrap()).unwrap();
    type_bytes(&mut b, b"junk");
    swap::swap_write_buffer(&b, p.to_str().unwrap()).unwrap();
    assert!(swap::swap_exists_for(p.to_str().unwrap()));
    let mut r = Buffer::new();
    assert!(swap::swap_load_into(&mut r, p.to_str().unwrap()).unwrap());
    assert!(r.dirty);
    assert_eq!(line(&r, 0), line(&b, 0));
    swap::swap_remove_for(p.to_str().unwrap()).unwrap();
    assert!(!swap::swap_exists_for(p.to_str().unwrap()));

    std::env::remove_var("RYUPER_CONFIG");
    std::env::remove_var("RYUPER_SWAP_DIR");
    fs::remove_dir_all(&dir).unwrap();
}
