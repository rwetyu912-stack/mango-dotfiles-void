#!/usr/bin/env bash
# Install dotfiles MangoWC untuk Void Linux (Waybar + Mako + swaybg + scripts)
# Berbasis mango-dotfiles (Arch) — systemd user service diganti exec_once MangoWC.
# Usage: sudo xbps-install <paket di README> && ./install.sh

set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OLD_HOME="/home/topi"
NEW_HOME="$HOME"
BACKUP_DIR="$HOME/.config-backup-$(date +%Y%m%d-%H%M%S)"

log() { printf '\033[1;32m==>\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33m[!]\033[0m %s\n' "$*"; }

# Backup file lama sebelum ditimpa
backup() {
    local dest="$1"
    [[ -e "$dest" ]] || return 0
    mkdir -p "$BACKUP_DIR/$(dirname "${dest#$HOME/}")"
    cp -a "$dest" "$BACKUP_DIR/${dest#$HOME/}"
}

# Copy file teks + ganti path lama dengan $HOME
install_text() {
    local src="$1" dest="$2"
    mkdir -p "$(dirname "$dest")"
    backup "$dest"
    sed "s|${OLD_HOME}|${NEW_HOME}|g" "$REPO_DIR/$src" > "$dest"
    log "config  $dest"
}

# Copy script executable
install_bin() {
    local name="$1"
    local src="$REPO_DIR/bin/$name"
    [[ -f "$src" ]] || return 0
    local dest="$HOME/.local/bin/$name"
    backup "$dest"
    mkdir -p "$(dirname "$dest")"
    cp "$src" "$dest"
    chmod 755 "$dest"
    log "script  $dest"
}

# Cek dependensi dasar
for cmd in mango waybar mako swaybg bash; do
    command -v "$cmd" >/dev/null 2>&1 || warn "$cmd belum terinstall (sudo xbps-install $cmd — lihat README untuk daftar lengkap)"
done

log "Backup lama di: $BACKUP_DIR"

# --- Waybar ---
install_text "config/waybar/config.jsonc" "$HOME/.config/waybar/config.jsonc"
install_text "config/waybar/style.css"   "$HOME/.config/waybar/style.css"

# --- Mako ---
install_text "config/mako/config" "$HOME/.config/mako/config"

# --- Sembunyikan launcher terminal dari Fuzzel ---
for desktop in foot footclient foot-server; do
    install_text "config/applications/$desktop.desktop" \
                 "$HOME/.local/share/applications/$desktop.desktop"
done
command -v update-desktop-database >/dev/null 2>&1 && \
    update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true

# --- Theme sistem: fuzzel (juga dipakai rofimoji), foot, GTK ---
install_text "config/fuzzel/fuzzel.ini" "$HOME/.config/fuzzel/fuzzel.ini"
install_text "config/foot/foot.ini" "$HOME/.config/foot/foot.ini"
install_text "config/foot/orange-colors.ini" "$HOME/.config/foot/orange-colors.ini"
install_text "config/gtk-3.0/settings.ini" "$HOME/.config/gtk-3.0/settings.ini"
install_text "config/gtk-3.0/gtk.css" "$HOME/.config/gtk-3.0/gtk.css"
install_text "config/gtk-3.0/orange-colors.css" "$HOME/.config/gtk-3.0/orange-colors.css"
install_text "config/gtk-4.0/settings.ini" "$HOME/.config/gtk-4.0/settings.ini"
install_text "config/gtk-4.0/gtk.css" "$HOME/.config/gtk-4.0/gtk.css"

# --- MangoWM ---
install_text "config/mango/config.conf" "$HOME/.config/mango/config.conf"

# --- Fish & Swaylock (warna dari palet wallpaper, lihat docs/THEME.md) ---
install_text "config/fish/config.fish" "$HOME/.config/fish/config.fish"
install_text "config/fish/colors.fish" "$HOME/.config/fish/colors.fish"
install_text "config/swaylock/config" "$HOME/.config/swaylock/config"
install_text "config/fastfetch/config.jsonc" "$HOME/.config/fastfetch/config.jsonc"

# --- Scripts ---
for name in waybar-cpu waybar-notif waybar-window waybar-focus \
            rec-toggle clip-show powermenu shot vol-osd sddm-sync \
            setup-qylock papirus-orange set-wallpaper apply-fastfetch; do
    install_bin "$name"
done

# --- Wallpaper (semua file di wallpaper/) ---
mkdir -p "$HOME/wallpaper"
cp "$REPO_DIR"/wallpaper/* "$HOME/wallpaper/"
log "wallpaper -> $HOME/wallpaper/ ($(ls "$REPO_DIR"/wallpaper | wc -l) file)"

# Symlink stabil: exec_once di config MangoWC selalu nunjuk ke current.png,
# set-wallpaper tinggal mengganti symlink ini. Tanpa ini swaybg gagal start
# di instalasi fresh.
if [[ -f "$HOME/wallpaper/hujan.png" ]]; then
    ln -sfn hujan.png "$HOME/wallpaper/current.png"
elif [[ -f "$HOME/wallpaper/orange.png" ]]; then
    ln -sfn orange.png "$HOME/wallpaper/current.png"
fi
log "wallpaper aktif: $HOME/wallpaper/current.png -> $(readlink "$HOME/wallpaper/current.png" 2>/dev/null || echo '?')"

# --- Sesi SDDM (Wayland) ---
# SDDM hanya membaca /usr/share/wayland-sessions (atau /usr/local/share).
# Pasang otomatis kalau sudo sudah terverifikasi, kalau tidak kasih perintahnya.
SESSION_SRC="$REPO_DIR/config/wayland-sessions/mango.desktop"
if command -v sudo >/dev/null 2>&1 && sudo -n true 2>/dev/null; then
    sudo install -Dm644 "$SESSION_SRC" /usr/share/wayland-sessions/mango.desktop
    log "session SDDM -> /usr/share/wayland-sessions/mango.desktop"
else
    warn "Session SDDM belum terpasang. Jalankan sebagai root:"
    warn "  sudo install -Dm644 config/wayland-sessions/mango.desktop /usr/share/wayland-sessions/mango.desktop"
fi

# --- Autostart (Void/runit: tanpa systemd user service) ---
# waybar, mako, swaybg, pipewire, wireplumber jalan lewat exec_once di config MangoWC.
warn "Service sistem (sekali saja, sebagai root):"
warn "  ln -s /etc/sv/seatd /var/service/ && ln -s /etc/sv/dbus /var/service/ && ln -s /etc/sv/sddm /var/service/"
warn "  usermod -aG seat,video,audio $USER   (lalu login ulang)"
warn "Detail lengkap di README.md."

log "Selesai! Sesuaikan config/mango/config.conf kalau hardware/keybind beda."
