#!/usr/bin/env bash
# Backup config ryufetch ke ~/.local/share/ryucat/backups/Backup-YYYY-MM-DD-HHMMSS
set -u

CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/ryufetch"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/ryucat"
BACKUP_ROOT="$DATA_DIR/backups"

if [[ ! -d "$CONFIG_DIR" ]]; then
    echo "Belum ada config ryufetch di $CONFIG_DIR"
    exit 0
fi

stamp="$(date +%Y-%m-%d-%H%M%S)"
backup_dir="$BACKUP_ROOT/Backup-$stamp"
mkdir -p "$BACKUP_ROOT"
if [[ -e "$backup_dir" ]]; then
    backup_dir="$backup_dir-$$"
fi
cp -a "$CONFIG_DIR" "$backup_dir"
echo "Backed Up!"
echo "Saved to: $backup_dir"
