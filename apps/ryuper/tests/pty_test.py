#!/usr/bin/env python3
import fcntl
import os
import pty
import select
import shutil
import signal
import struct
import sys
import tempfile
import termios
import time

BIN = os.environ.get("RYUPER_BIN", os.path.abspath("target/release/ryuper"))
TEST_CFG_DIR = None
_CFG_COUNTER = 0


def spawn(args, rows=24, cols=80, env=None):
    global _CFG_COUNTER
    _CFG_COUNTER += 1
    pid, fd = pty.fork()
    if pid == 0:
        child_env = os.environ.copy()
        base_dir = TEST_CFG_DIR or tempfile.gettempdir()
        child_env["RYUPER_CONFIG"] = os.path.join(base_dir, f"cfg-auto-{_CFG_COUNTER}.toml")
        child_env["RYUPER_SWAP_DIR"] = os.path.join(base_dir, f"swap-auto-{_CFG_COUNTER}")
        if env:
            child_env.update(env)
        os.execve(BIN, [BIN] + args, child_env)
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
    os.kill(pid, signal.SIGWINCH)
    return pid, fd


def drain(fd, timeout=0.15):
    out = b""
    end = time.time() + timeout
    while time.time() < end:
        ready, _, _ = select.select([fd], [], [], max(0, end - time.time()))
        if not ready:
            break
        try:
            chunk = os.read(fd, 65536)
        except OSError:
            break
        if not chunk:
            break
        out += chunk
        end = time.time() + 0.03
    return out


def wait_exit(pid, timeout=3):
    end = time.time() + timeout
    while time.time() < end:
        found, status = os.waitpid(pid, os.WNOHANG)
        if found == pid:
            return os.waitstatus_to_exitcode(status)
        time.sleep(0.02)
    os.kill(pid, signal.SIGKILL)
    os.waitpid(pid, 0)
    return None


def run(args, keys, rows=24, cols=80, env=None):
    pid, fd = spawn(args, rows, cols, env)
    out = drain(fd, 0.3)
    for key in keys:
        if isinstance(key, (int, float)):
            time.sleep(key)
            continue
        os.write(fd, key.encode() if isinstance(key, str) else key)
        out += drain(fd, 0.08)
    time.sleep(0.1)
    code = wait_exit(pid)
    try:
        out += drain(fd, 0.1)
        os.close(fd)
    except OSError:
        pass
    return code, out


def check(name, cond, detail=""):
    if cond:
        print(f"PASS {name}")
    else:
        print(f"FAIL {name} {detail}")
        raise SystemExit(1)


def read_bytes(path):
    with open(path, "rb") as handle:
        return handle.read()


def write_bytes(path, data):
    with open(path, "wb") as handle:
        handle.write(data)


def main():
    global TEST_CFG_DIR
    base = tempfile.mkdtemp(prefix="ryuper-pty-")
    TEST_CFG_DIR = base
    try:
        path = os.path.join(base, "new.txt")
        code, _ = run([path], ["hello\r", "world", "\x13", "\x11"])
        check("new file exit", code == 0, f"code={code}")
        check("new file saved", read_bytes(path) == b"hello\nworld", repr(read_bytes(path)))

        path2 = os.path.join(base, "edit.txt")
        write_bytes(path2, b"one\ntwo\n")
        code, _ = run([path2], ["\x1b[F", "!", "\x1b[B", "\x1b[F", "?", "\x7f", "\x13", "\x11"])
        check("edit exit", code == 0, f"code={code}")
        check("edit saved", read_bytes(path2) == b"one!\ntwo\n", repr(read_bytes(path2)))

        path3 = os.path.join(base, "undo.txt")
        write_bytes(path3, b"abc")
        code, _ = run([path3], ["X", "Y", "\x1a", "\x19", "\x1a", "\x13", "\x11"])
        check("undo/redo", read_bytes(path3) == b"abc", repr(read_bytes(path3)))

        path4 = os.path.join(base, "savedas.txt")
        code, _ = run([], ["data", "\x13", path4, "\r", "\x11"])
        check("save-as exit", code == 0, f"code={code}")
        check("save-as saved", read_bytes(path4) == b"data", repr(read_bytes(path4)))

        path5 = os.path.join(base, "dirty.txt")
        write_bytes(path5, b"base")
        code, _ = run([path5], ["Z", "\x11", "\x1b", "W", "\x13", "\x11"])
        check("dirty quit esc cancels stays", code == 0 and read_bytes(path5) == b"ZWbase",
              repr(read_bytes(path5)))
        write_bytes(path5, b"base")
        code, _ = run([path5], ["Z", "\x11", "n"])
        check("dirty quit n discards exits", code == 0 and read_bytes(path5) == b"base",
              repr(read_bytes(path5)))
        write_bytes(path5, b"base")
        code, _ = run([path5], ["Z", "\x11", "y"])
        check("dirty quit y saves exits", code == 0 and read_bytes(path5) == b"Zbase",
              repr(read_bytes(path5)))
        quit_saveas = os.path.join(base, "quit-saveas.txt")
        code, _ = run([], ["hi", "\x11", "y", quit_saveas, "\r"])
        check("dirty quit y unnamed save-as exits",
              code == 0 and read_bytes(quit_saveas) == b"hi",
              repr(read_bytes(quit_saveas) if os.path.exists(quit_saveas) else None))
        quit_cancel = os.path.join(base, "quit-cancel.txt")
        code, _ = run([], ["hi", "\x11", "y", "\x1b", "\x13", quit_cancel, "\r", "\x11"])
        check("dirty quit y unnamed cancel stays",
              code == 0 and read_bytes(quit_cancel) == b"hi",
              repr(read_bytes(quit_cancel) if os.path.exists(quit_cancel) else None))

        path6 = os.path.join(base, "search.txt")
        write_bytes(path6, b"alpha beta\ngamma alpha\ndelta\n")
        code, _ = run([path6], ["\x06", "alpha", "\r", "\x06", "\r", "M", "\x13", "\x11"])
        check("search next", read_bytes(path6) == b"alpha beta\ngamma Malpha\ndelta\n", repr(read_bytes(path6)))
        code, _ = run([path6], ["\x0c", "3", "\r", "X", "\x13", "\x11"])
        check("goto line", read_bytes(path6).split(b"\n")[2] == b"Xdelta", repr(read_bytes(path6)))

        path7 = os.path.join(base, "nab.txt")
        write_bytes(path7, b"xx\nxx\n")
        path7b = os.path.join(base, "nab2.txt")
        code, _ = run([path7], ["\x05new\r", "hi\r", "\x13", path7b, "\r", "\x11"])
        check("command new save as", read_bytes(path7b) == b"hi\n", repr(read_bytes(path7b)))

        path8 = os.path.join(base, "open.txt")
        write_bytes(path8, b"opened\n")
        code, _ = run([path7], ["\x0f", path8, "\r", "!", "\x13", "\x11"])
        check("ctrl+o then save", read_bytes(path8) == b"!opened\n" and read_bytes(path7) == b"xx\nxx\n", repr(read_bytes(path8)))

        path9 = os.path.join(base, "utf8.txt")
        write_bytes(path9, b"")
        text = "h\u00e9llo \u4e16\u754c"
        code, _ = run([path9], [text, "\x13", "\x11"])
        check("utf8 saved", read_bytes(path9).decode() == text, repr(read_bytes(path9)))

        path10 = os.path.join(base, "join.txt")
        write_bytes(path10, b"ab\ncd\n")
        code, _ = run([path10], ["\x1b[B", "\x1b[H", "\x7f", "\x1b[F", "\x1b[3~", "\x13", "\x11"])
        check("join lines", read_bytes(path10) == b"abcd\n", repr(read_bytes(path10)))

        path11 = os.path.join(base, "small-prompt.txt")
        code, _ = run([], ["hi", "\x13", path11, "\r", "\x11"], rows=6, cols=20)
        check("narrow terminal save-as", code == 0 and read_bytes(path11) == b"hi", repr(read_bytes(path11) if os.path.exists(path11) else None))

        path12 = os.path.join(base, "empty-arg.txt")
        code, _ = run([""], ["\x13", path12, "\r", "\x11"])
        check("empty path arg still allows save-as", code == 0 and os.path.exists(path12) and read_bytes(path12) == b"", repr(read_bytes(path12) if os.path.exists(path12) else None))

        write_bytes(path10, b"abcd\n")
        code, _ = run([path10], ["!", "\x11", "\x03", "\x11", "n"])
        check("ctrl+c cancels quit prompt", code == 0 and read_bytes(path10) == b"abcd\n", repr(read_bytes(path10)))
        write_bytes(path10, b"abcd\n")

        micro = os.path.join(base, "micro.txt")
        write_bytes(micro, b"one\ntwo\n")
        code, _ = run([micro], ["\x0b", "\x16", "\x13", "\x11"])
        check("ctrl+k cut line ctrl+v paste line", read_bytes(micro) == b"one\ntwo\n", repr(read_bytes(micro)))

        write_bytes(micro, b"dup\n")
        code, _ = run([micro], ["\x04", "\x13", "\x11"])
        check("ctrl+d duplicate line", read_bytes(micro) == b"dup\ndup\n", repr(read_bytes(micro)))

        write_bytes(micro, b"abcd\n")
        code, _ = run([micro], ["\x1b[1;2C", "\x1b[1;2C", "\x03", "\x1b[F", "\x16", "\x13", "\x11"])
        check("shift select copy paste", read_bytes(micro) == b"abcdab\n", repr(read_bytes(micro)))

        write_bytes(micro, b"abcdef\n")
        code, _ = run([micro], ["\x1b[1;2F", "\x18", "\x16", "\x13", "\x11"])
        check("shift end select cut paste", read_bytes(micro) == b"abcdef\n", repr(read_bytes(micro)))

        write_bytes(micro, b"hello")
        code, _ = run([micro], ["\x01", "X", "\x13", "\x11"])
        check("ctrl+a select all then type replaces", read_bytes(micro) == b"X", repr(read_bytes(micro)))

        write_bytes(micro, b"one\ntwo\n")
        code, _ = run([micro], ["\x1b[1;3B", "\x1b[1;3A", "\x13", "\x11"])
        check("alt+down/up move line", read_bytes(micro) == b"one\ntwo\n", repr(read_bytes(micro)))

        write_bytes(micro, b"one\ntwo\n")
        code, _ = run([micro], ["\x1b[1;3B", "\x13", "\x11"])
        check("alt+down moves line down", read_bytes(micro) == b"two\none\n", repr(read_bytes(micro)))

        write_bytes(micro, b"foo bar baz\n")
        code, _ = run([micro], ["\x1bf", "X", "\x13", "\x11"])
        check("alt+f word right", read_bytes(micro) == b"foo Xbar baz\n", repr(read_bytes(micro)))

        write_bytes(micro, b"foo bar\n")
        code, _ = run([micro], ["\x1b[F", "\x1b\x7f", "\x13", "\x11"])
        check("alt+backspace delete word", read_bytes(micro) == b"foo \n", repr(read_bytes(micro)))

        write_bytes(micro, b"foo foo\nbar foo\n")
        code, _ = run([micro], ["\x05", "replace foo baz\r", "\x13", "\x11"])
        check("command replace all", read_bytes(micro) == b"baz baz\nbar baz\n", repr(read_bytes(micro)))

        write_bytes(micro, b"l1\nl2\nl3\n")
        code, _ = run([micro], ["\x05", "goto 2\r", "X", "\x13", "\x11"])
        check("command goto line", read_bytes(micro).split(b"\n")[1] == b"Xl2", repr(read_bytes(micro)))

        cmd_save = os.path.join(base, "cmd-save.txt")
        code, _ = run([], ["hi", "\x05", "save " + cmd_save + "Z", "\x1b[D", "\x1b[3~", "\r", "\x11"])
        check("command prompt edit + save", code == 0 and read_bytes(cmd_save) == b"hi", repr(read_bytes(cmd_save) if os.path.exists(cmd_save) else None))

        cmd_open = os.path.join(base, "cmd-open.txt")
        write_bytes(cmd_open, b"opened\n")
        code, _ = run([], ["\x05", "open " + cmd_open + "\r", "!", "\x13", "\x11"])
        check("command open then save", read_bytes(cmd_open) == b"!opened\n", repr(read_bytes(cmd_open)))

        write_bytes(micro, b"x")
        code, _ = run([micro], ["!", "\x1b[12~", "\x11"])
        check("F2 saves", read_bytes(micro) == b"!x", repr(read_bytes(micro)))

        write_bytes(micro, b"x")
        code, _ = run([micro], ["\x1b[14~"])
        check("F4 quits clean buffer", code == 0 and read_bytes(micro) == b"x", f"code={code}")

        write_bytes(micro, b"alpha\nbeta alpha\n")
        code, _ = run([micro], ["\x06", "alpha", "\r", "\x0e", "M", "\x10", "P", "\x13", "\x11"])
        check("ctrl+n find next ctrl+p find prev", read_bytes(micro) == b"Palpha\nbeta Malpha\n", repr(read_bytes(micro)))

        code, _ = run([path10], ["\x07", "x", "\x13", "\x11"])
        check("ctrl+g help closes without edit", code == 0 and read_bytes(path10) == b"abcd\n", repr(read_bytes(path10)))

        code, _ = run([path10], ["\x1bOP", "x", "\x13", "\x11"])
        check("F1 help closes without edit", code == 0 and read_bytes(path10) == b"abcd\n", repr(read_bytes(path10)))

        code, out = run([path10], ["\x12", "\x13", "\x11"])
        check("ctrl+r toggle linenos", code == 0 and read_bytes(path10) == b"abcd\n", repr(read_bytes(path10)))

        syn_c = os.path.join(base, "syntax.c")
        write_bytes(syn_c, b"/* multi\nstill comment\n*/\nint main(void) {\n    return 42;\n}\n")
        code, out = run([syn_c], ["\x11"])
        check("syntax status detected", code == 0 and b"[c]" in out, repr(out[-200:]))
        check("syntax colors rendered",
              b"\x1b[0;38;5;81m" in out and b"\x1b[0;38;5;244m" in out and
              b"\x1b[0;38;5;209m" in out and b"\x1b[0;38;5;114m" in out,
              repr(out[:400]))

        syn_txt = os.path.join(base, "override.txt")
        write_bytes(syn_txt, b"fn main() {\n    let x = 1;\n}\n")
        code, out = run(["--syntax", "rust", syn_txt], ["\x11"])
        check("cli syntax override", code == 0 and b"[rust]" in out and b"38;5;81" in out,
              repr(out[-200:]))
        code, out = run(["--syntax=off", syn_c], ["\x11"])
        check("cli syntax off", code == 0 and b"[text]" in out and b"38;5;81" not in out,
              repr(out[-200:]))

        syn_py = os.path.join(base, "cmd-syntax.txt")
        write_bytes(syn_py, b"def f():\n    return 1\n")
        code, out = run([syn_py], ["\x05", "set syntax python\r", "\x1b[D", "\x11"])
        check("command set syntax python",
              code == 0 and b"Sintaks: python" in out and
              b"[python]" in out and b"38;5;81" in out,
              repr(out[-200:]))
        code, out = run([syn_c], ["\x05", "set syntax off\r", "\x11"])
        last_frame = out.rsplit(b"\x1b[?25l", 1)[-1]
        check("command set syntax off", code == 0 and
              b"Sintaks: text" in last_frame and b"38;5;81" not in last_frame,
              repr(last_frame[:300]))

        syn_bin = os.path.join(base, "runme")
        write_bytes(syn_bin, b"#!/bin/sh\nif true; then echo hi; fi\n")
        code, out = run([syn_bin], ["\x11"])
        check("shebang syntax detect", code == 0 and b"[shell]" in out and b"38;5;81" in out,
              repr(out[-200:]))

        syn_save = os.path.join(base, "detected.rs")
        code, out = run([], ["fn main() {}\r", "\x05",
                             "save " + syn_save + "\r", "\x1b[D", "\x11"])
        check("save-as detects syntax", code == 0 and read_bytes(syn_save) == b"fn main() {}\n" and
              b"Tersimpan:" in out and b"[rust]" in out and b"38;5;81" in out,
              repr(out[-200:]))

        indent = os.path.join(base, "indent.c")
        write_bytes(indent, b"int main() {\n}\n")
        code, _ = run([indent], ["\x1b[F", "\r", "x", "\x13", "\x11"])
        check("auto-indent after brace", read_bytes(indent) == b"int main() {\n    x\n}\n",
              repr(read_bytes(indent)))

        pair = os.path.join(base, "pair.c")
        write_bytes(pair, b"")
        code, _ = run([pair], ["int main() {", "\r", "return 0;", "\x13", "\x11"])
        check("auto-close + expand enter", read_bytes(pair) == b"int main() {\n    return 0;\n}",
              repr(read_bytes(pair)))

        write_bytes(pair, b"")
        code, _ = run([pair], ["\x05", "set autoclose off\r", "(", "\x13", "\x11"])
        check("command set autoclose off", read_bytes(pair) == b"(", repr(read_bytes(pair)))

        write_bytes(indent, b"int main() {\n}\n")
        code, _ = run([indent], ["\x05", "set autoindent off\r", "\x1b[F", "\r", "x", "\x13", "\x11"])
        check("command set autoindent off", read_bytes(indent) == b"int main() {\nx\n}\n",
              repr(read_bytes(indent)))

        write_bytes(pair, b"")
        code, _ = run([pair], ["(", ")", "\x13", "\x11"])
        check("auto-close overtype skip", read_bytes(pair) == b"()", repr(read_bytes(pair)))

        write_bytes(pair, b"")
        code, _ = run([pair], ["(", "\x7f", "\x13", "\x11"])
        check("auto-close pair backspace", read_bytes(pair) == b"", repr(read_bytes(pair)))

        code, out = run([], ["\x11"])
        check("empty scratch friendly hint",
              code == 0 and b"ketik langsung" in out and
              b"F1 bantuan" in out,
              repr(out[-240:]))

        dirty_marker = os.path.join(base, "dirty-marker.txt")
        write_bytes(dirty_marker, b"base\n")
        code, out = run([dirty_marker], ["X", "\x11", "n"])
        check("dirty marker in statusline",
              code == 0 and b"[+]" in out and
              read_bytes(dirty_marker) == b"base\n",
              repr(out[-260:]))

        code, out = run([dirty_marker], ["\x05", "set\r", "\x11"])
        check("set with no args shows summary",
              code == 0 and b"linenos=off" in out and b"rnu=off" in out and
              b"tab=4" in out and b"autoindent=on" in out and
              b"autoclose=on" in out,
              repr(out[-300:]))

        comp_save = os.path.join(base, "complete-save.txt")
        write_bytes(comp_save, b"base\n")
        code, out = run([comp_save], ["X", "\x05", "sav\t", "\r", "\x11"])
        check("command completion saves",
              code == 0 and read_bytes(comp_save) == b"Xbase\n" and
              b":save " in out,
              repr((read_bytes(comp_save), out[-240:])))

        comp_fmt = os.path.join(base, "complete-format.txt")
        write_bytes(comp_fmt, b"a\nb\n")
        code, out = run([comp_fmt], ["\x05", "set filef\t", "d\t", "\r",
                                     "\x13", "\x11"])
        check("set option/value completion",
              code == 0 and read_bytes(comp_fmt) == b"a\r\nb\r\n" and
              b"Format file: dos" in out,
              repr((read_bytes(comp_fmt), out[-260:])))

        code, out = run([dirty_marker], ["\x05", "savx\r", "\x1b", "\x11"])
        check("unknown command suggests fix",
              code == 0 and b"Perintah tidak dikenal: savx" in out and
              b"mungkin: save" in out,
              repr(out[-260:]))

        wq_file = os.path.join(base, "wq.txt")
        write_bytes(wq_file, b"base\n")
        code, out = run([wq_file], ["X", "\x05", "wq\r"])
        check("wq saves and exits",
              code == 0 and read_bytes(wq_file) == b"Xbase\n",
              repr((read_bytes(wq_file), out[-200:])))

        force_file = os.path.join(base, "force-quit.txt")
        write_bytes(force_file, b"base\n")
        code, out = run([force_file], ["X", "\x05", "q!\r"])
        check("q! discards and exits",
              code == 0 and read_bytes(force_file) == b"base\n",
              repr((read_bytes(force_file), out[-200:])))

        nav_dir = os.path.join(base, "nav-unique-dir")
        os.mkdir(nav_dir)
        nav_file = os.path.join(nav_dir, "inside.txt")
        write_bytes(nav_file, b"inside\n")
        code, out = run([], [
            "\x05", "open " + base + "/nav-unique-\t", "in\t", "\r",
            "Z", "\x13", "\x11"])
        check("path completion opens file",
              code == 0 and read_bytes(nav_file) == b"Zinside\n",
              repr((read_bytes(nav_file), out[-260:])))

        home_dir = os.path.join(base, "home")
        os.mkdir(home_dir)
        code, out = run([], ["hi", "\x05", "save ~/note.txt\r", "\x11"],
                        env={"HOME": home_dir})
        check("tilde path expands on save",
              code == 0 and
              read_bytes(os.path.join(home_dir, "note.txt")) == b"hi",
              repr((read_bytes(os.path.join(home_dir, "note.txt"))
                    if os.path.exists(os.path.join(home_dir, "note.txt"))
                    else None, out[-240:])))

        pid, fd = spawn([dirty_marker])
        drain(fd, 0.25)
        os.write(fd, b"\x05version\r")
        drain(fd, 0.15)
        os.write(fd, b"\x05\x1b[A")
        hist_out = drain(fd, 0.2)
        hist_frame = hist_out.rsplit(b"\x1b[?25l", 1)[-1]
        os.write(fd, b"\x1b")
        drain(fd, 0.15)
        os.write(fd, b"\x11")
        hist_code = wait_exit(pid)
        try:
            os.close(fd)
        except OSError:
            pass
        check("command history up recalls last",
              hist_code == 0 and b":version" in hist_frame,
              repr(hist_frame[-180:]))

        code, out = run([dirty_marker], ["\x1bOP", "\x1b[F", "x", "\x11"],
                        rows=10, cols=60)
        check("help overlay scrolls to bottom",
              code == 0 and b"PANDUAN CEPAT" in out and
              b"Simpan file" in out and
              b"Konfigurasi disimpan" in out and
              read_bytes(dirty_marker) == b"base\n",
              repr(out[-300:]))

        layout = os.path.join(base, "layout.c")
        write_bytes(layout, b"int x;\nint y;\n")
        code, out = run([layout], ["\x11"], rows=10, cols=60)
        last_frame = out.rsplit(b"\x1b[?25l", 1)[-1]
        check("vim minimal statusline layout",
              code == 0 and b"[c]" in last_frame and
              b"-- INSERT --" in last_frame and
              b"1,1  All" in last_frame and
              b"\x1b[10;1H\x1b[0m\x1b[K" in last_frame and
              b"layout.c" not in last_frame and
              b"\x1b[9;1H\x1b[0m\x1b[48;5;235m\x1b[K" in last_frame and
              b"\x1b[0;1;38;5;231;48;5;28m ^S Simpan " in last_frame and
              b"\x1b[0;1;38;5;231;48;5;88m ^Q Keluar " in last_frame,
              repr(last_frame[-320:]))
        check("vim gutter tilde default clean",
              b"\x1b[38;5;75m~" in last_frame and
              b"48;5;236" not in last_frame and
              b"| " not in last_frame,
              repr(last_frame[:260]))
        check("steady vertical cursor",
              b"\x1b[6 q" in out and b"\x1b[0 q" in out and
              b"\x1b[6 q\x1b[?25h" in out, repr(out[:120]))
        check("bright cursor color set and reset",
              b"\x1b]12;#ffffff\x1b\\" in out and b"\x1b]112\x1b\\" in out,
              repr(out[:120]))

        code, out = run([layout], ["\x05", "\x1b", "\x11"], rows=10, cols=60)
        prompt_frame = out.rsplit(b"\x1b[?25l", 1)[-1]
        check("command prompt on bottom cmdline",
              code == 0 and b"\x1b[10;1H\x1b[0m\x1b[K\x1b[38;5;252m:" in out and
              b"\x1b[10;1H" in prompt_frame,
              repr(prompt_frame[-180:]))

        code, out = run([layout], ["\x05", "set cursorline off\r", "\x11"],
                        rows=10, cols=60)
        frame = out.rsplit(b"\x1b[?25l", 1)[-1]
        check("command set cursorline off",
              code == 0 and b"Cursorline: nonaktif" in frame and
              b"48;5;236" not in frame, repr(frame[:260]))

        rel = os.path.join(base, "rel.txt")
        write_bytes(rel, b"aa\nbb\ncc\n")
        code, out = run([rel], ["\x12", "\x1b[B", "\x11"], rows=10, cols=60)
        frame = out.rsplit(b"\x1b[?25l", 1)[-1]
        check("absolute numbers rendered", code == 0 and b"  3 " in frame,
              repr(frame[:220]))
        code, out = run([rel], ["\x12", "\x1b[B", "\x05",
                                "set relativenumber on\r", "\x11"],
                        rows=10, cols=60)
        frame = out.rsplit(b"\x1b[?25l", 1)[-1]
        check("command set relativenumber on",
              code == 0 and b"Nomor relatif: aktif" in frame and
              b"  3 " not in frame, repr(frame[:260]))

        rust_q = os.path.join(base, "quote.rs")
        write_bytes(rust_q, b"")
        code, _ = run([rust_q], ["'", "'", "\x1b[D", "\x7f", "\x13", "\x11"])
        check("rust single quote backspace guard", read_bytes(rust_q) == b"'",
              repr(read_bytes(rust_q)))

        cfg_path = os.path.join(base, "config.toml")
        cfg_target = os.path.join(base, "cfg-target.txt")
        write_bytes(cfg_target, b"def f():\n    pass\n")
        code, out = run([cfg_target], [
            "\x05", "set syntax python\r",
            "\x05", "set relativenumber on\r",
            "\x05", "set cursorline off\r",
            "\x05", "set tabwidth 2\r",
            "\x05", "set autoclose off\r",
            "\x11"], env={"RYUPER_CONFIG": cfg_path})
        cfg_text = read_bytes(cfg_path).decode() if os.path.exists(cfg_path) else ""
        check("config persisted",
              code == 0 and 'syntax = "python"' in cfg_text and
              "relativenumber = true" in cfg_text and "cursorline = false" in cfg_text and
              "tabwidth = 2" in cfg_text and "autoclose = false" in cfg_text,
              cfg_text)
        code, out = run([cfg_target], ["\x11"], env={"RYUPER_CONFIG": cfg_path})
        frame = out.rsplit(b"\x1b[?25l", 1)[-1]
        check("config loaded on startup",
              code == 0 and b"[python]" in frame and
              b"48;5;236" not in frame and b"38;5;81" in frame,
              repr(frame[:300]))

        tab_a = os.path.join(base, "tab-a.txt")
        tab_c = os.path.join(base, "tab-c.txt")
        write_bytes(tab_a, b"aaa\n")
        code, out = run([tab_a], [
            "\x14", "new",
            "\x1b[5;5~", "Z", "\x13",
            "\x1b[6;5~", "\x13", tab_c, "\r",
            "\x11"])
        check("multi-tab new switch save",
              code == 0 and read_bytes(tab_a) == b"Zaaa\n" and
              read_bytes(tab_c) == b"new" and
              b"1 tab-a.txt" in out and b"2 [Tanpa nama]" in out,
              repr((read_bytes(tab_a),
                    read_bytes(tab_c) if os.path.exists(tab_c) else None)))

        write_bytes(tab_a, b"aaa\n")
        tab_c2 = os.path.join(base, "tab-c2.txt")
        code, out = run([tab_a], [
            "X", "\x14", "Y", "\x11", "y", tab_c2, "\r"])
        check("multi-tab quit y saves all dirty",
              code == 0 and read_bytes(tab_a) == b"Xaaa\n" and
              read_bytes(tab_c2) == b"Y",
              repr((read_bytes(tab_a),
                    read_bytes(tab_c2) if os.path.exists(tab_c2) else None)))

        write_bytes(tab_a, b"aaa\n")
        code, out = run([tab_a], ["\x14", "tmp", "\x17", "y", "\x11"])
        check("multi-tab close dirty discard",
              code == 0 and read_bytes(tab_a) == b"aaa\n" and
              b"2 [Tanpa nama]" in out,
              repr(out[-200:]))

        ext = os.path.join(base, "external.txt")
        write_bytes(ext, b"one\n")
        pid, fd = spawn([ext])
        drain(fd, 0.25)
        write_bytes(ext, b"external-change\n")
        os.write(fd, b"X\x13")
        out = drain(fd, 0.25)
        check("external change prompts overwrite",
              b"Timpa file" in out and read_bytes(ext) == b"external-change\n",
              repr(out[-220:]))
        os.write(fd, b"n")
        out2 = drain(fd, 0.2)
        check("external overwrite cancel keeps disk",
              read_bytes(ext) == b"external-change\n" and b"Dibatalkan" in out2,
              repr(out2[-160:]))
        os.write(fd, b"\x13")
        out3 = drain(fd, 0.2)
        os.write(fd, b"y")
        drain(fd, 0.2)
        os.write(fd, b"\x11")
        code = wait_exit(pid)
        try:
            os.close(fd)
        except OSError:
            pass
        check("external overwrite confirm saves",
              code == 0 and read_bytes(ext) == b"Xone\n" and
              b"Timpa file" in out3,
              repr((read_bytes(ext), out3[-200:])))

        crlf = os.path.join(base, "crlf.txt")
        write_bytes(crlf, b"one\r\ntwo\r\n")
        code, out = run([crlf], ["X", "\x13", "\x11"])
        check("crlf preserved on save",
              code == 0 and read_bytes(crlf) == b"Xone\r\ntwo\r\n" and
              b"[CRLF]" in out,
              repr((read_bytes(crlf), out[-200:])))
        write_bytes(crlf, b"one\r\ntwo\r\n")
        code, out = run([crlf], ["\x05", "set fileformat unix\r", "\x13", "\x11"])
        check("crlf convert to lf",
              code == 0 and read_bytes(crlf) == b"one\ntwo\n" and
              b"Format file: unix" in out,
              repr((read_bytes(crlf), out[-240:])))
        lf = os.path.join(base, "lf-to-crlf.txt")
        write_bytes(lf, b"a\nb\n")
        code, out = run([lf], ["\x05", "set fileformat dos\r", "\x13", "\x11"])
        check("lf convert to crlf",
              code == 0 and read_bytes(lf) == b"a\r\nb\r\n" and
              b"Format file: dos" in out,
              repr((read_bytes(lf), out[-240:])))

        bad_utf = os.path.join(base, "bad-utf8.txt")
        bad_data = b"ok\xffbad\n"
        write_bytes(bad_utf, bad_data)
        code, out = run([bad_utf], ["\x11"])
        check("invalid utf8 flagged and preserved",
              code == 0 and b"[!UTF8]" in out and
              read_bytes(bad_utf) == bad_data,
              repr((read_bytes(bad_utf), out[-200:])))

        bin_file = os.path.join(base, "data.bin")
        bin_data = b"abc\x00def\n"
        write_bytes(bin_file, bin_data)
        pid, fd = spawn([bin_file])
        out = drain(fd, 0.3)
        check("binary open prompts", b"Buka file biner" in out and
              read_bytes(bin_file) == bin_data, repr(out[-220:]))
        os.write(fd, b"n")
        out2 = drain(fd, 0.2)
        os.write(fd, b"\x11")
        code = wait_exit(pid)
        try:
            os.close(fd)
        except OSError:
            pass
        check("binary open cancel keeps file",
              code == 0 and read_bytes(bin_file) == bin_data and
              b"Dibatalkan" in out2, repr(out2[-180:]))

        write_start = os.path.join(base, "start-tab.txt")
        write_bytes(write_start, b"start\n")
        pid, fd = spawn([write_start])
        drain(fd, 0.25)
        os.write(fd, ("\x0f" + bin_file + "\r").encode())
        out = drain(fd, 0.3)
        check("binary open via ctrl+o prompts", b"Buka file biner" in out,
              repr(out[-220:]))
        os.write(fd, b"n")
        out2 = drain(fd, 0.2)
        os.write(fd, b"\x11")
        code = wait_exit(pid)
        try:
            os.close(fd)
        except OSError:
            pass
        check("binary ctrl+o cancel closes new tab",
              code == 0 and read_bytes(write_start) == b"start\n" and
              b"Dibatalkan" in out2 and b"2 data.bin" not in
              out2.rsplit(b"\x1b[?25l", 1)[-1],
              repr(out2[-220:]))

        code, out = run([bin_file], ["y", "\x13", "\x11"])
        check("binary open confirm saves text",
              code == 0 and read_bytes(bin_file) == bin_data and
              b"[BIN]" in out,
              repr((read_bytes(bin_file), out[-220:])))

        swap_root = os.path.join(base, "swap-recover")
        swap_env = {"RYUPER_SWAP_DIR": swap_root}
        recover_file = os.path.join(base, "recover.txt")
        write_bytes(recover_file, b"base\n")
        pid, fd = spawn([recover_file], env=swap_env)
        drain(fd, 0.3)
        os.write(fd, b"Z")
        drain(fd, 0.15)
        os.kill(pid, signal.SIGKILL)
        try:
            os.close(fd)
        except OSError:
            pass
        try:
            os.waitpid(pid, 0)
        except ChildProcessError:
            pass
        swap_files = os.listdir(swap_root) if os.path.isdir(swap_root) else []
        check("swap file created before crash",
              any(name.endswith(".swp") for name in swap_files),
              repr(swap_files))
        code, out = run([recover_file], ["y", "\x13", "\x11"], env=swap_env)
        check("crash recovery restores and saves",
              code == 0 and b"Pulihkan dari swap" in out and
              read_bytes(recover_file) == b"Zbase\n",
              repr((read_bytes(recover_file), out[-260:])))
        leftovers = [n for n in os.listdir(swap_root)
                     if n.endswith(".swp")] if os.path.isdir(swap_root) else []
        check("swap removed after save", leftovers == [], repr(leftovers))

        write_bytes(recover_file, b"base\n")
        pid, fd = spawn([recover_file], env=swap_env)
        drain(fd, 0.3)
        os.write(fd, b"Z")
        drain(fd, 0.15)
        os.kill(pid, signal.SIGKILL)
        try:
            os.close(fd)
        except OSError:
            pass
        try:
            os.waitpid(pid, 0)
        except ChildProcessError:
            pass
        pid, fd = spawn([recover_file], env=swap_env)
        out = drain(fd, 0.3)
        os.write(fd, b"n")
        drain(fd, 0.2)
        os.write(fd, b"\x11")
        code = wait_exit(pid)
        try:
            os.close(fd)
        except OSError:
            pass
        check("crash recovery decline loads disk",
              code == 0 and b"Pulihkan dari swap" in out and
              read_bytes(recover_file) == b"base\n",
              repr((read_bytes(recover_file), out[-220:])))
        code, out = run([recover_file], ["\x11"], env=swap_env)
        check("declined swap is removed",
              code == 0 and b"Pulihkan dari swap" not in out,
              repr(out[-180:]))

        code, out = run([path10], ["\x1b[5~", "\x1b[6~", "\x14", "\x11"])
        check("page keys quit", code == 0 and read_bytes(path10) == b"abcd\n", repr(read_bytes(path10)))

        # --- audit regression tests ---
        audit_cfg = os.path.join(base, "audit-config.toml")
        audit_cfg_text = 'linenos = false\nsyntax = "auto"\n'
        write_bytes(audit_cfg, audit_cfg_text.encode())
        audit_doc = os.path.join(base, "audit-isolation.txt")
        write_bytes(audit_doc, b"hello\n")
        code, out = run(["--syntax", "rust", "--no-linenos", audit_doc],
                        ["\x12", "\x05", "set\r",
                         "\x05", "set fileformat dos\r",
                         "\x13", "\x11"],
                        env={"RYUPER_CONFIG": audit_cfg})
        check("session toggles do not overwrite config",
              code == 0 and read_bytes(audit_cfg) == audit_cfg_text.encode(),
              repr(read_bytes(audit_cfg)))

        code, out = run([audit_doc], ["\x05", "set linenos on\r", "\x11"],
                        env={"RYUPER_CONFIG": "/dev/null/config.toml"})
        check("config save error surfaced",
              code == 0 and b"Gagal simpan config" in out, repr(out[-220:]))

        overwrite_a = os.path.join(base, "overwrite-a.txt")
        overwrite_b = os.path.join(base, "overwrite-b.txt")
        write_bytes(overwrite_a, b"aaa\n")
        write_bytes(overwrite_b, b"bbb\n")
        pid, fd = spawn([overwrite_a])
        drain(fd, 0.25)
        os.write(fd, ("X\x05save " + overwrite_b + "\r").encode())
        out = drain(fd, 0.3)
        check("save to existing target prompts overwrite",
              b"Timpa file" in out and read_bytes(overwrite_b) == b"bbb\n",
              repr(out[-220:]))
        os.write(fd, b"n")
        out2 = drain(fd, 0.2)
        os.write(fd, b"\x11n")
        code = wait_exit(pid)
        try:
            os.close(fd)
        except OSError:
            pass
        check("save-as overwrite cancel keeps both",
              code == 0 and b"Dibatalkan" in out2 and
              read_bytes(overwrite_a) == b"aaa\n" and
              read_bytes(overwrite_b) == b"bbb\n",
              repr((read_bytes(overwrite_a), read_bytes(overwrite_b))))
        code, out = run([overwrite_a],
                        ["X", "\x05", "save " + overwrite_b + "\r", "y", "\x11"])
        check("save-as overwrite confirm writes target",
              code == 0 and read_bytes(overwrite_b) == b"Xaaa\n" and
              read_bytes(overwrite_a) == b"aaa\n",
              repr((read_bytes(overwrite_a), read_bytes(overwrite_b))))

        sym_real = os.path.join(base, "sym-real.txt")
        sym_link = os.path.join(base, "sym-link.txt")
        write_bytes(sym_real, b"base\n")
        try:
            os.symlink(sym_real, sym_link)
        except FileExistsError:
            pass
        code, out = run([sym_link],
                        ["X", "\x05", "save " + sym_real + "\r", "\x11"])
        check("save via symlink to same file skips overwrite prompt",
              code == 0 and b"Timpa file" not in out and
              read_bytes(sym_real) == b"Xbase\n" and os.path.islink(sym_link),
              repr((read_bytes(sym_real), out[-260:])))

        empty_clip = os.path.join(base, "empty-clip.txt")
        write_bytes(empty_clip, b"abc\n")
        pid, fd = spawn([empty_clip])
        drain(fd, 0.2)
        os.write(fd, b"\x1b[1;2C\x1b[1;2C")
        drain(fd, 0.15)
        os.write(fd, b"\x16")
        out = drain(fd, 0.2)
        os.write(fd, b"\x03")
        out2 = drain(fd, 0.2)
        frame2 = out2.rsplit(b"\x1b[?25l", 1)[-1]
        os.write(fd, b"\x1b")
        drain(fd, 0.1)
        os.write(fd, b"\x11")
        code = wait_exit(pid)
        try:
            os.close(fd)
        except OSError:
            pass
        check("empty clipboard paste keeps selection",
              code == 0 and b"Clipboard kosong" in out and
              b"Disalin 2 karakter" in frame2 and
              read_bytes(empty_clip) == b"abc\n",
              repr(frame2[-240:]))

        mid_indent = os.path.join(base, "mid-indent.txt")
        write_bytes(mid_indent, b"    foo\n")
        code, _ = run([mid_indent],
                      ["\x1b[C", "\x1b[C", "\r", "\x13", "\x11"])
        check("auto-indent inside leading whitespace",
              code == 0 and read_bytes(mid_indent) == b"  \n    foo\n",
              repr(read_bytes(mid_indent)))

        goto_neg = os.path.join(base, "goto-neg.txt")
        write_bytes(goto_neg, b"line1\nline2\n")
        code, out = run([goto_neg], ["\x0c", "-1\r", "X", "\x13", "\x11"])
        check("goto rejects negative line",
              code == 0 and b"Nomor baris tidak valid" in out and
              read_bytes(goto_neg) == b"Xline1\nline2\n",
              repr((read_bytes(goto_neg), out[-200:])))

        goto_vis = os.path.join(base, "goto-vis.txt")
        write_bytes(goto_vis, b"\t\xe4\xb8\x96x\n")
        code, _ = run([goto_vis], ["\x0c", "1,7\r", "Z", "\x13", "\x11"])
        check("goto column is visual column",
              code == 0 and read_bytes(goto_vis) == b"\t\xe4\xb8\x96Zx\n",
              repr(read_bytes(goto_vis)))

        page_tabs = os.path.join(base, "page-tabs.txt")
        write_bytes(page_tabs, b"l1\nl2\nl3\nl4\nl5\nl6\nl7\n")
        code, _ = run([page_tabs],
                      ["\x14", "\x1b[5;5~", "\x1b[6~", "X", "\x13", "\x11"],
                      rows=6, cols=50)
        check("page size accounts for tabline",
              code == 0 and read_bytes(page_tabs).split(b"\n")[4] == b"Xl5",
              repr(read_bytes(page_tabs)))

        close_tab = os.path.join(base, "close-tab.txt")
        write_bytes(close_tab, b"x\n")
        code, out = run([close_tab], ["\x05", "close-t\t", "\x1b", "\x11"])
        check("close-tab command completion",
              code == 0 and b":close-tab " in out, repr(out[-240:]))

        code, out = run([], [b"\x1b[200~hello\rworld\x1b[201~", "\x13",
                             os.path.join(base, "bracketed.txt"), "\r", "\x11"])
        check("bracketed paste in editor",
              code == 0 and read_bytes(os.path.join(base, "bracketed.txt")) == b"hello\nworld",
              repr(read_bytes(os.path.join(base, "bracketed.txt"))
                   if os.path.exists(os.path.join(base, "bracketed.txt")) else None))

        bracket_cmd = os.path.join(base, "bracketed-cmd.txt")
        code, out = run([], [b"\x05",
                             b"\x1b[200~save " + bracket_cmd.encode() + b"\x1b[201~",
                             b"\r", b"\x11"])
        check("bracketed paste in prompt",
              code == 0 and os.path.exists(bracket_cmd) and read_bytes(bracket_cmd) == b"",
              repr(out[-200:]))

        cursor_doc = os.path.join(base, "cursor-confirm.txt")
        write_bytes(cursor_doc, b"base\n")
        pid, fd = spawn([cursor_doc])
        drain(fd, 0.2)
        os.write(fd, b"X")
        drain(fd, 0.15)
        os.write(fd, b"\x11")
        out = drain(fd, 0.2)
        frame = out.rsplit(b"\x1b[?25l", 1)[-1]
        os.write(fd, b"\x1b")
        drain(fd, 0.1)
        os.write(fd, b"\x11")
        drain(fd, 0.15)
        os.write(fd, b"n")
        code = wait_exit(pid)
        try:
            os.close(fd)
        except OSError:
            pass
        check("cursor hidden during confirmation",
              code == 0 and b"(y) Simpan" in frame and b"\x1b[?25h" not in frame,
              repr(frame[-200:]))

        throttle_swap_root = os.path.join(base, "swap-throttle")
        throttle_file = os.path.join(base, "swap-throttle.txt")
        write_bytes(throttle_file, b"base\n")
        pid, fd = spawn([throttle_file], env={"RYUPER_SWAP_DIR": throttle_swap_root})
        drain(fd, 0.25)
        os.write(fd, b"Z")
        drain(fd, 0.15)
        time.sleep(0.35)
        swp = [os.path.join(throttle_swap_root, n)
               for n in os.listdir(throttle_swap_root)
               if n.endswith(".swp")] if os.path.isdir(throttle_swap_root) else []
        check("swap exists before throttle check", len(swp) == 1, repr(swp))
        st1 = os.stat(swp[0])
        time.sleep(0.65)
        st2 = os.stat(swp[0])
        check("swap idle does not rewrite",
              st1.st_ino == st2.st_ino and st1.st_mtime_ns == st2.st_mtime_ns,
              repr((st1.st_mtime_ns, st2.st_mtime_ns)))
        os.write(fd, b"Y")
        drain(fd, 0.2)
        st3 = os.stat(swp[0])
        os.write(fd, b"\x11n")
        code = wait_exit(pid)
        try:
            os.close(fd)
        except OSError:
            pass
        check("swap rewrites after new edit",
              code == 0 and (st3.st_ino != st2.st_ino or
                             st3.st_mtime_ns != st2.st_mtime_ns),
              repr((st2.st_mtime_ns, st3.st_mtime_ns)))

        code, out = run([path10], ["\x11"])
        check("clean quit leaves alt screen", code == 0 and b"\x1b[?1049l" in out, repr(out[-40:]))

        pid, fd = spawn([path10])
        drain(fd, 0.2)
        fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 30, 100, 0, 0))
        os.kill(pid, signal.SIGWINCH)
        time.sleep(0.1)
        out = drain(fd, 0.2)
        os.write(fd, b"\x11")
        code = wait_exit(pid)
        try:
            os.close(fd)
        except OSError:
            pass
        check("resize redraw then quit", code == 0 and len(out) > 0, f"code={code}")

        pid, fd = spawn([])
        drain(fd, 0.2)
        os.close(fd)
        code = wait_exit(pid, 2)
        check("EOF exits without hang", code is not None, f"code={code}")

        pid, fd = spawn([path10])
        drain(fd, 0.2)
        os.kill(pid, signal.SIGTERM)
        code = wait_exit(pid, 2)
        out = b""
        try:
            out = drain(fd, 0.2)
            os.close(fd)
        except OSError:
            pass
        check("SIGTERM exits and restores screen", code == 0 and b"\x1b[?1049l" in out, f"code={code}")
    finally:
        shutil.rmtree(base, ignore_errors=True)
    print("PTY tests: OK")


if __name__ == "__main__":
    main()
