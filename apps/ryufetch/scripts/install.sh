#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT_DIR=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)

MODE=user
PREFIX=""
BINDIR=""
NO_BUILD=0
WITH_CONFIG=0
INSTALL_COMPLETIONS=1
INSTALL_MAN=1

usage() {
    cat <<'EOF'
Pemakaian: scripts/install.sh [OPSI]

Install ryufetch + shell completion + man page.

OPSI:
    --user                 Install untuk user saat ini (default, ~/.local)
    --system               Install system-wide (/usr/local, butuh root)
    --prefix <DIR>         Ganti prefix install (default ~/.local atau /usr/local)
    --bindir <DIR>         Ganti folder binary (default <prefix>/bin)
    --no-build             Pakai binary yang sudah ada di target/release
    --with-config          Salin config default kalau config belum ada
    --no-completions       Jangan install completion fish/bash/zsh
    --no-man               Jangan install man page
    -h, --help             Tampilkan bantuan ini

Contoh:
    scripts/install.sh
    scripts/install.sh --no-build --with-config
    sudo scripts/install.sh --system --no-build
EOF
}

while [ "$#" -gt 0 ]; do
    case "$1" in
        --user) MODE=user ;;
        --system) MODE=system ;;
        --prefix)
            [ "$#" -ge 2 ] || { echo "install.sh: --prefix butuh nilai" >&2; exit 2; }
            PREFIX=$2
            shift
            ;;
        --prefix=*) PREFIX=${1#*=} ;;
        --bindir)
            [ "$#" -ge 2 ] || { echo "install.sh: --bindir butuh nilai" >&2; exit 2; }
            BINDIR=$2
            shift
            ;;
        --bindir=*) BINDIR=${1#*=} ;;
        --no-build) NO_BUILD=1 ;;
        --with-config) WITH_CONFIG=1 ;;
        --no-completions) INSTALL_COMPLETIONS=0 ;;
        --no-man) INSTALL_MAN=0 ;;
        -h|--help) usage; exit 0 ;;
        *)
            echo "install.sh: opsi tidak dikenal: $1" >&2
            usage >&2
            exit 2
            ;;
    esac
    shift
done

if [ "$MODE" = system ]; then
    [ -n "$PREFIX" ] || PREFIX=/usr/local
    DATADIR=${DATADIR:-$PREFIX/share}
    BINDIR=${BINDIR:-$PREFIX/bin}
    FISH_DIR=${FISH_COMPLETION_DIR:-$DATADIR/fish/vendor_completions.d}
    BASH_DIR=${BASH_COMPLETION_DIR:-$DATADIR/bash-completion/completions}
    ZSH_DIR=${ZSH_COMPLETION_DIR:-$DATADIR/zsh/site-functions}
    MAN_DIR=${MAN_DIR:-$DATADIR/man/man1}
    CONFIG_FILE=${CONFIG_FILE:-${SYSCONFDIR:-/etc}/ryufetch/config.toml}
else
    [ -n "$PREFIX" ] || PREFIX="$HOME/.local"
    BINDIR=${BINDIR:-$PREFIX/bin}
    FISH_DIR=${FISH_COMPLETION_DIR:-${XDG_CONFIG_HOME:-$HOME/.config}/fish/completions}
    BASH_DIR=${BASH_COMPLETION_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/bash-completion/completions}
    ZSH_DIR=${ZSH_COMPLETION_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/zsh/site-functions}
    MAN_DIR=${MAN_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/man/man1}
    CONFIG_FILE=${CONFIG_FILE:-${XDG_CONFIG_HOME:-$HOME/.config}/ryufetch/config.toml}
fi

BIN="$ROOT_DIR/target/release/ryufetch"

if [ "$NO_BUILD" -eq 0 ]; then
    if ! command -v cargo >/dev/null 2>&1; then
        echo "install.sh: cargo tidak ditemukan; install Rust dulu atau pakai --no-build" >&2
        exit 1
    fi
    echo "Build release (offline)..."
    (cd "$ROOT_DIR" && cargo build --release --offline --quiet)
fi

if [ ! -x "$BIN" ]; then
    echo "install.sh: binary belum ada: $BIN (jalankan tanpa --no-build)" >&2
    exit 1
fi

install -Dm755 "$BIN" "$BINDIR/ryufetch"
echo "binary     : $BINDIR/ryufetch"

if [ "$INSTALL_COMPLETIONS" -eq 1 ]; then
    install -Dm644 "$ROOT_DIR/completions/ryufetch.fish" "$FISH_DIR/ryufetch.fish"
    install -Dm644 "$ROOT_DIR/completions/ryufetch.bash" "$BASH_DIR/ryufetch"
    install -Dm644 "$ROOT_DIR/completions/_ryufetch" "$ZSH_DIR/_ryufetch"
    echo "fish       : $FISH_DIR/ryufetch.fish"
    echo "bash       : $BASH_DIR/ryufetch"
    echo "zsh        : $ZSH_DIR/_ryufetch"
fi

if [ "$INSTALL_MAN" -eq 1 ]; then
    install -Dm644 "$ROOT_DIR/man/ryufetch.1" "$MAN_DIR/ryufetch.1"
    echo "man        : $MAN_DIR/ryufetch.1"
fi

if [ "$WITH_CONFIG" -eq 1 ]; then
    if [ -e "$CONFIG_FILE" ]; then
        echo "config     : dilewati (sudah ada: $CONFIG_FILE)"
    else
        "$BINDIR/ryufetch" --gen-config "$CONFIG_FILE" >/dev/null
        echo "config     : $CONFIG_FILE"
    fi
fi

case ":$PATH:" in
    *":$BINDIR:"*) ;;
    *)
        echo
        echo "Catatan: $BINDIR belum ada di PATH."
        echo "Di fish: fish_add_path $BINDIR"
        ;;
esac

echo "Selesai. Cek dengan: ryufetch --check"
