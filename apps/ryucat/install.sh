#!/usr/bin/env bash
# Installer ryucat untuk ryufetch.
# Pasang launcher `ryucat` ke ~/.local/bin dan theme pack ke ~/.local/share/ryucat/themes
set -euo pipefail

APP="ryucat"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
BIN_DIR="${RYUCAT_BIN_DIR:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/ryucat"
THEMES_DEST="$DATA_DIR/themes"

usage() {
    cat <<EOF
Pemakaian: bash install.sh [--uninstall]

  (tanpa opsi)  install/update ryucat ke $BIN_DIR/ryucat
                  + themes ke $THEMES_DEST
  --uninstall   hapus binary + themes terpasang (backup config tetap disimpan)
  -h, --help    tampilkan bantuan ini

Catatan: script ini nggak install ryufetch otomatis.
Pastikan `ryufetch` sudah ada di PATH (~/.local/bin/ryufetch).
EOF
}

uninstall() {
    local removed=0
    if [[ -f "$BIN_DIR/ryucat" ]]; then
        rm -f "$BIN_DIR/ryucat"
        echo "Dihapus: $BIN_DIR/ryucat"
        removed=1
    fi
    if [[ -d "$THEMES_DEST" ]]; then
        rm -rf "$THEMES_DEST"
        echo "Dihapus: $THEMES_DEST"
        removed=1
    fi
    for extra in "$DATA_DIR/backup.sh" "$DATA_DIR/LICENSE"; do
        if [[ -f "$extra" ]]; then
            rm -f "$extra"
            echo "Dihapus: $extra"
        fi
    done
    rmdir "$DATA_DIR" 2>/dev/null || true
    if [[ $removed -eq 0 ]]; then
        echo "ryucat belum terpasang."
    else
        echo "Uninstall selesai. Backup di $DATA_DIR/backups (kalau ada) nggak dihapus."
    fi
}

case "${1:-}" in
    --uninstall)
        uninstall
        exit 0 ;;
    -h|--help)
        usage
        exit 0 ;;
    "")
        ;;
    *)
        echo "Opsi nggak dikenal: $1" >&2
        usage >&2
        exit 2 ;;
esac

if [[ ! -f "$SCRIPT_DIR/ryucat.sh" || ! -d "$SCRIPT_DIR/themes" ]]; then
    echo "File repo ryucat nggak lengkap (butuh ryucat.sh + themes/)." >&2
    exit 1
fi

mkdir -p "$BIN_DIR" "$DATA_DIR"
install -m755 "$SCRIPT_DIR/ryucat.sh" "$BIN_DIR/ryucat"
install -m755 "$SCRIPT_DIR/backup.sh" "$DATA_DIR/backup.sh"

rm -rf "$THEMES_DEST"
cp -a "$SCRIPT_DIR/themes" "$THEMES_DEST"
if [[ -f "$SCRIPT_DIR/LICENSE" ]]; then
    cp -a "$SCRIPT_DIR/LICENSE" "$DATA_DIR/LICENSE"
fi

echo "ryucat terpasang:"
echo "  launcher : $BIN_DIR/ryucat"
echo "  themes   : $THEMES_DEST (small: $(find "$THEMES_DEST/small" -mindepth 1 -maxdepth 1 -type d | wc -l), large: $(find "$THEMES_DEST/large" -mindepth 1 -maxdepth 1 -type d | wc -l), visuals: $(find "$THEMES_DEST/visuals" -mindepth 1 -maxdepth 1 -type d 2>/dev/null | wc -l))"
echo "  backup   : $DATA_DIR/backups"

if ! command -v ryufetch >/dev/null 2>&1; then
    echo
    echo "PERINGATAN: 'ryufetch' belum ada di PATH."
    echo "Build/install dulu dari ~/Projects/ryufetch:"
    echo "  cargo build --release --offline && install -Dm755 target/release/ryufetch ~/.local/bin/ryufetch"
fi

case ":$PATH:" in
    *":$BIN_DIR:"*)
        echo
        echo "Jalanin: ryucat"
        ;;
    *)
        echo
        echo "PERINGATAN: $BIN_DIR belum masuk PATH."
        echo "Tambahkan di fish: fish_add_path $BIN_DIR"
        echo "Atau jalanin langsung: $BIN_DIR/ryucat"
        ;;
esac
