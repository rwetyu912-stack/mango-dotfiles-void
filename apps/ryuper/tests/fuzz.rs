use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use ryuper::buffer::{utf8_clamp, utf8_decode, utf8_next, utf8_prev, Buffer};
use ryuper::swap;
use ryuper::syntax::{syntax_find, syntax_lex_line, SYN_LINK};

static RNG: AtomicU64 = AtomicU64::new(0x9e3779b97f4a7c15);

fn rnd() -> u32 {
    let mut x = RNG.load(Ordering::Relaxed);
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    RNG.store(x, Ordering::Relaxed);
    (x >> 16) as u32
}

macro_rules! check {
    ($cond:expr, $($arg:tt)*) => {
        if !$cond {
            panic!($($arg)*);
        }
    };
}

fn check_buffer_invariants(b: &Buffer, ctx: &str) {
    check!(b.len() >= 1, "{}: len == 0", ctx);
    check!(b.row < b.len(), "{}: row {} >= len {}", ctx, b.row, b.len());
    for (i, l) in b.lines.iter().enumerate() {
        check!(
            l.len() <= 1_000_000,
            "{}: runaway line {} len {}",
            ctx,
            i,
            l.len()
        );
    }
    check!(b.col <= b.lines[b.row].len(), "{}: col > line len", ctx);
    check!(b.undo_pos <= 512, "{}: undo_pos {}", ctx, b.undo_pos);
}

fn fuzz_utf8() {
    let mut buf = [0u8; 128];
    for _ in 0..5000 {
        let len = (rnd() as usize) % buf.len();
        for slot in buf.iter_mut().take(len) {
            let r = rnd() % 10;
            *slot = if r < 4 {
                b'a' + (rnd() % 26) as u8
            } else if r < 6 {
                0x80 | (rnd() % 64) as u8
            } else {
                (rnd() & 0xff) as u8
            };
        }
        let s = &buf[..len];
        for i in 0..len {
            let (_cp, n) = utf8_decode(s, i);
            check!(n >= 1 && n <= len - i, "utf8_decode n out of range");
            let next = utf8_next(s, i);
            check!(next > i && next <= len, "utf8_next out of range");
        }
        for c in 0..=len {
            let prev = utf8_prev(s, c);
            let clamp = utf8_clamp(s, c);
            check!(prev <= c && prev <= len, "utf8_prev out of range");
            check!(clamp <= c && clamp <= len, "utf8_clamp out of range");
        }
    }
}

fn fuzz_parse_roundtrip(dir: &PathBuf, iter: usize) {
    let mut data = Vec::with_capacity(1024);
    let target = (rnd() as usize) % 1024;
    while data.len() < target {
        let r = rnd() % 100;
        if r < 50 {
            data.push(b'a' + (rnd() % 26) as u8);
        } else if r < 62 {
            if (rnd() & 1) != 0 && data.len() + 1 < target {
                data.push(b'\r');
            }
            if data.len() < target {
                data.push(b'\n');
            }
        } else if r < 72 {
            data.push(b'\t');
        } else if r < 80 {
            data.push(0);
        } else if r < 88 {
            data.push(0x80 + (rnd() % 128) as u8);
        } else {
            let c = loop {
                let v = (rnd() & 0x1f) as u8;
                if v != b'\n' && v != b'\r' {
                    break v;
                }
            };
            data.push(c);
        }
    }
    let mut a = Buffer::new();
    let mut b = Buffer::new();
    a.load_memory(&data);
    check_buffer_invariants(&a, "parse");
    if data.contains(&0) {
        check!(a.binary, "nul not binary");
    }
    if data.is_empty() {
        check!(a.len() == 1 && a.lines[0].is_empty(), "empty load");
    }

    let path = dir.join(format!("fuzz-{}.txt", iter));
    let p = path.to_str().unwrap();
    a.save(p).unwrap();
    b.load(p).unwrap();
    check!(a.len() == b.len(), "line count mismatch");
    check!(
        a.trailing_newline == b.trailing_newline,
        "trailing mismatch"
    );
    check!(a.crlf == b.crlf, "crlf mismatch");
    for i in 0..a.len() {
        check!(a.lines[i] == b.lines[i], "line {} mismatch", i);
    }
    let _ = fs::remove_file(&path);

    if iter % 5 == 0 {
        const NAMES: &[&str] = &[
            "c",
            "cpp",
            "rust",
            "python",
            "go",
            "javascript",
            "typescript",
            "json",
            "shell",
            "markdown",
            "make",
        ];
        let syn = syntax_find(NAMES[iter % NAMES.len()]).unwrap();
        let mut state = 0u8;
        for line in &a.lines {
            let mut kinds = vec![0u8; line.len()];
            state = syntax_lex_line(syn, line, state, &mut kinds);
            for &k in &kinds {
                check!(k <= SYN_LINK, "invalid syntax kind {}", k);
            }
        }
    }
}

fn fuzz_edit_and_swap(b: &mut Buffer) {
    for _ in 0..30 {
        match rnd() % 12 {
            0 => {
                let n = (rnd() as usize) % 8;
                let mut bytes = Vec::with_capacity(n);
                for _ in 0..n {
                    let c = loop {
                        let v = (rnd() & 0xff) as u8;
                        if v != b'\n' && v != b'\r' {
                            break v;
                        }
                    };
                    bytes.push(c);
                }
                b.insert_bytes(&bytes);
            }
            1 => {
                let n = (rnd() as usize) % 32;
                let mut text = Vec::with_capacity(n);
                for _ in 0..n {
                    let r = rnd() % 10;
                    text.push(if r == 0 {
                        b'\n'
                    } else {
                        b'a' + (rnd() % 26) as u8
                    });
                }
                b.insert_text(&text);
            }
            2 => b.enter(),
            3 => b.backspace(),
            4 => b.delete(),
            5 => b.move_left(),
            6 => b.move_right(),
            7 => b.move_up(),
            8 => b.move_down(),
            9 => b.undo(),
            10 => b.redo(),
            11 => {
                if b.len() > 0 {
                    b.duplicate_line();
                }
            }
            _ => unreachable!(),
        }
        check_buffer_invariants(b, "edit");
    }
    for _ in 0..6 {
        b.undo();
        check_buffer_invariants(b, "undo");
    }
    for _ in 0..6 {
        b.redo();
        check_buffer_invariants(b, "redo");
    }
}

fn expected_swap_view(b: &Buffer) -> (usize, bool) {
    let mut expect_len = b.len();
    let mut expect_trailing = b.trailing_newline;
    if b.len() > 1 && b.lines[b.len() - 1].is_empty() && !b.trailing_newline {
        expect_len = b.len() - 1;
        expect_trailing = true;
    }
    (expect_len, expect_trailing)
}

fn fuzz_edit_loop(dir: &PathBuf) {
    for iter in 0..120 {
        let mut b = Buffer::new();
        let initial = (rnd() as usize) % 64;
        for _ in 0..initial {
            let tmp = [if rnd() % 3 == 0 {
                b'\n'
            } else {
                b'a' + (rnd() % 26) as u8
            }];
            b.insert_text(&tmp);
        }
        fuzz_edit_and_swap(&mut b);
        check_buffer_invariants(&b, "loop");

        if iter % 4 == 0 {
            let path = dir.join(format!("swap-target-{}.txt", iter));
            let p = path.to_str().unwrap();
            b.save(p).unwrap();
            b.insert_bytes(b"!");
            b.dirty = true;
            swap::swap_write_buffer(&b, p).unwrap();
            check!(swap::swap_exists_for(p), "swap missing after write");
            let mut r = Buffer::new();
            check!(swap::swap_load_into(&mut r, p).unwrap(), "swap load failed");
            check!(r.dirty, "recovered buffer not dirty");
            let (expect_len, expect_trailing) = expected_swap_view(&b);
            check!(
                r.len() == expect_len,
                "swap len {} != {}",
                r.len(),
                expect_len
            );
            check!(
                r.trailing_newline == expect_trailing,
                "swap trailing mismatch"
            );
            check!(r.crlf == b.crlf, "swap crlf mismatch");
            for i in 0..expect_len.min(r.len()) {
                check!(r.lines[i] == b.lines[i], "swap line {} mismatch", i);
            }
            swap::swap_remove_for(p).unwrap();
            check!(!swap::swap_exists_for(p), "swap still exists");
            let _ = fs::remove_file(&path);
        }
    }
}

#[test]
fn fuzz_suite() {
    fuzz_utf8();
    let n = std::process::id();
    let dir = std::env::temp_dir().join(format!("ryuper-fuzz-{}", n));
    let swapdir = dir.join("swap");
    fs::create_dir_all(&swapdir).unwrap();
    std::env::set_var("RYUPER_SWAP_DIR", swapdir.to_str().unwrap());
    for i in 0..150 {
        fuzz_parse_roundtrip(&dir, i);
    }
    fuzz_edit_loop(&dir);
    std::env::remove_var("RYUPER_SWAP_DIR");
    fs::remove_dir_all(&dir).unwrap();
}
