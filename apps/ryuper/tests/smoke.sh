#!/bin/sh
set -eu

BIN=${RYUPER_BIN:-./target/release/ryuper}

[ -x "$BIN" ]

"$BIN" --version | grep -q '^ryuper '
"$BIN" --help | grep -q 'Pemakaian:'
"$BIN" --help | grep -q -- '--syntax'
"$BIN" --help | grep -q 'config.toml'
if "$BIN" --tidak-ada >/dev/null 2>&1; then
    echo "opsi tak dikenal seharusnya gagal" >&2
    exit 1
fi
if "$BIN" --syntax tidak-ada >/dev/null 2>&1; then
    echo "sintaks tak dikenal seharusnya gagal" >&2
    exit 1
fi
if "$BIN" /tmp </dev/null >/dev/null 2>&1; then
    echo "mode non-TTY seharusnya gagal" >&2
    exit 1
fi

if command -v python3 >/dev/null 2>&1; then
    case "$BIN" in
        /*) ABS_BIN="$BIN" ;;
        *) ABS_BIN="$(pwd)/$BIN" ;;
    esac
    RYUPER_BIN="$ABS_BIN" python3 tests/pty_test.py
else
    echo "python3 tidak ada; tes PTY dilewati"
fi

echo "smoke tests: OK"
