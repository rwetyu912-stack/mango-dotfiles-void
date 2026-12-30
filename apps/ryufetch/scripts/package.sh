#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT_DIR=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT_DIR/Cargo.toml" | head -n 1)
[ -n "$VERSION" ] || { echo "package.sh: gagal baca versi dari Cargo.toml" >&2; exit 1; }

DIST_DIR="$ROOT_DIR/dist"
OUT="$DIST_DIR/ryufetch-$VERSION.tar.gz"
STAGE=$(mktemp -d "${TMPDIR:-/tmp}/ryufetch-package.XXXXXX")
trap 'rm -rf "$STAGE"' EXIT INT TERM

DEST="$STAGE/ryufetch-$VERSION"
mkdir -p "$DEST" "$DIST_DIR"

for item in .gitignore Cargo.toml Cargo.lock LICENSE README.md src completions man scripts packaging; do
    if [ -e "$ROOT_DIR/$item" ]; then
        cp -a "$ROOT_DIR/$item" "$DEST/$item"
    fi
done

tar -czf "$OUT" -C "$STAGE" "ryufetch-$VERSION"
echo "$OUT"
