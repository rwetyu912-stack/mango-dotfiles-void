#!/bin/sh
set -eu

MODE=user
PREFIX=""
BINDIR=""
PURGE=0
YES=0

usage() {
    cat <<'EOF'
Pemakaian: scripts/uninstall.sh [OPSI]

Hapus ryufetch + shell completion + man page yang di-install scripts/install.sh.

OPSI:
    --user                 Uninstall user install (default, ~/.local)
    --system               Uninstall system-wide (/usr/local)
    --prefix <DIR>         Ganti prefix install
    --bindir <DIR>         Ganti folder binary
    --purge                Hapus juga config dan logo custom ryufetch
    --yes                  Jangan tanya konfirmasi saat --purge
    -h, --help             Tampilkan bantuan ini

Contoh:
    scripts/uninstall.sh
    scripts/uninstall.sh --purge
    sudo scripts/uninstall.sh --system
EOF
}

while [ "$#" -gt 0 ]; do
    case "$1" in
        --user) MODE=user ;;
        --system) MODE=system ;;
        --prefix)
            [ "$#" -ge 2 ] || { echo "uninstall.sh: --prefix butuh nilai" >&2; exit 2; }
            PREFIX=$2
            shift
            ;;
        --prefix=*) PREFIX=${1#*=} ;;
        --bindir)
            [ "$#" -ge 2 ] || { echo "uninstall.sh: --bindir butuh nilai" >&2; exit 2; }
            BINDIR=$2
            shift
            ;;
        --bindir=*) BINDIR=${1#*=} ;;
        --purge) PURGE=1 ;;
        --yes|-y) YES=1 ;;
        -h|--help) usage; exit 0 ;;
        *)
            echo "uninstall.sh: opsi tidak dikenal: $1" >&2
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
    CONFIG_DIR=${CONFIG_DIR:-${SYSCONFDIR:-/etc}/ryufetch}
    DATA_DIR=${DATA_DIR:-$DATADIR/ryufetch}
else
    [ -n "$PREFIX" ] || PREFIX="$HOME/.local"
    BINDIR=${BINDIR:-$PREFIX/bin}
    FISH_DIR=${FISH_COMPLETION_DIR:-${XDG_CONFIG_HOME:-$HOME/.config}/fish/completions}
    BASH_DIR=${BASH_COMPLETION_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/bash-completion/completions}
    ZSH_DIR=${ZSH_COMPLETION_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/zsh/site-functions}
    MAN_DIR=${MAN_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/man/man1}
    CONFIG_DIR=${CONFIG_DIR:-${XDG_CONFIG_HOME:-$HOME/.config}/ryufetch}
    DATA_DIR=${DATA_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/ryufetch}
fi

remove_file() {
    if [ -e "$1" ] || [ -L "$1" ]; then
        rm -f -- "$1"
        echo "hapus      : $1"
    fi
}

if [ "$PURGE" -eq 1 ] && [ "$YES" -ne 1 ]; then
    if [ -t 0 ] && [ -t 1 ]; then
        printf 'Hapus juga config dan logo custom ryufetch? [y/N] '
        read -r answer || answer=
        case "$answer" in
            y|Y|yes|YES) ;;
            *) PURGE=0 ;;
        esac
    else
        echo "uninstall.sh: --purge di non-interaktif butuh --yes" >&2
        exit 2
    fi
fi

remove_file "$BINDIR/ryufetch"
remove_file "$FISH_DIR/ryufetch.fish"
remove_file "$BASH_DIR/ryufetch"
remove_file "$ZSH_DIR/_ryufetch"
remove_file "$MAN_DIR/ryufetch.1"

if [ "$PURGE" -eq 1 ]; then
    for dir in "$CONFIG_DIR" "$DATA_DIR"; do
        case "$dir" in
            ""|"/"|"$HOME")
                echo "lewati      : $dir (path tidak aman)" >&2
                ;;
            *)
                if [ -d "$dir" ]; then
                    rm -rf -- "$dir"
                    echo "hapus dir  : $dir"
                fi
                ;;
        esac
    done
fi

echo "Selesai."
