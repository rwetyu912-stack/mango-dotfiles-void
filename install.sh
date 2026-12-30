#!/usr/bin/env bash
# Installer serbaguna MangoWC + ryu* stack untuk Arch Linux & Void Linux.
# Pemakaian:
#   ./install.sh            # paket + dotfiles + build app Rust
#   ./install.sh --no-apps  # lewati build Rust
#   ./install.sh --no-packages
#   curl -fsSL https://raw.githubusercontent.com/rwetyu912-stack/mango-dotfiles-void/main/install.sh | bash

set -euo pipefail

REPO_URL="https://github.com/rwetyu912-stack/mango-dotfiles-void"
NEW_HOME="$HOME"
BACKUP_DIR="$HOME/.config-backup-$(date +%Y%m%d-%H%M%S)"

log()  { printf '\033[1;32m==>\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33m[!]\033[0m %s\n' "$*"; }

# --- Bootstrap saat dijalankan lewat curl | bash ---
if [[ -z "${BASH_SOURCE[0]:-}" || ! -f "${BASH_SOURCE[0]:-}" || ! -d "$(dirname "${BASH_SOURCE[0]}")/apps" ]]; then
    command -v curl >/dev/null 2>&1 || { echo "Butuh curl buat bootstrap" >&2; exit 1; }
    command -v tar >/dev/null 2>&1 || { echo "Butuh tar buat bootstrap" >&2; exit 1; }
    tmp="${XDG_CACHE_HOME:-$HOME/.cache}/mango-dotfiles-src"
    log "Mengunduh repo ke $tmp"
    rm -rf "$tmp"; mkdir -p "$tmp"
    curl -fsSL "$REPO_URL/archive/refs/heads/main.tar.gz" | tar -xz -C "$tmp" --strip-components=1
    exec bash "$tmp/install.sh" "$@"
fi

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Deteksi path lama yang dipakai template repo (mis. /home/topi)
OLD_HOME="$(grep -rhoE '/home/[a-zA-Z0-9._-]+' "$REPO_DIR/config" "$REPO_DIR/bin" 2>/dev/null \
    | sort -u | head -1 || true)"
[[ -n "$OLD_HOME" && "$OLD_HOME" != "$NEW_HOME" ]] || OLD_HOME="/home/topi"
log "Template path: $OLD_HOME -> $NEW_HOME"

DO_PACKAGES=1
DO_APPS=1
FORCE_SOURCE=0
for arg in "$@"; do
    case "$arg" in
        --no-packages) DO_PACKAGES=0 ;;
        --no-apps) DO_APPS=0 ;;
        --from-source) FORCE_SOURCE=1 ;;
        -h|--help)
            sed -n '2,8p' "${BASH_SOURCE[0]}"
            exit 0 ;;
        *) echo "Opsi tidak dikenal: $arg" >&2; exit 2 ;;
    esac
done

# --- Deteksi distro ---
DISTRO="other"
if [[ -r /etc/os-release ]]; then
    # shellcheck disable=SC1091
    . /etc/os-release
    case "${ID:-} ${ID_LIKE:-}" in
        *void*) DISTRO="void" ;;
        *arch*) DISTRO="arch" ;;
    esac
fi
if [[ "$DISTRO" == "other" ]]; then
    if command -v xbps-install >/dev/null 2>&1; then DISTRO="void"
    elif command -v pacman >/dev/null 2>&1; then DISTRO="arch"
    fi
fi
[[ -n "${MANGO_DISTRO:-}" ]] && DISTRO="$MANGO_DISTRO"
log "Distro terdeteksi: $DISTRO (HOME=$HOME)"

as_root() {
    if [[ $EUID -eq 0 ]]; then
        "$@"
    elif command -v sudo >/dev/null 2>&1; then
        sudo "$@"
    elif command -v doas >/dev/null 2>&1; then
        doas "$@"
    else
        return 1
    fi
}

backup() {
    local dest="$1"
    [[ -e "$dest" || -L "$dest" ]] || return 0
    mkdir -p "$BACKUP_DIR/$(dirname "${dest#$HOME/}")"
    cp -a "$dest" "$BACKUP_DIR/${dest#$HOME/}"
}

install_text() {
    local src="$1" dest="$2"
    [[ -f "$REPO_DIR/$src" ]] || return 0
    mkdir -p "$(dirname "$dest")"
    backup "$dest"
    sed "s|${OLD_HOME}|${NEW_HOME}|g" "$REPO_DIR/$src" > "$dest"
}

install_bin() {
    local src="$1" name dest
    name="$(basename "$src")"
    dest="$HOME/.local/bin/$name"
    mkdir -p "$(dirname "$dest")"
    backup "$dest"
    if head -c 2 "$src" 2>/dev/null | grep -q '^#!'; then
        sed "s|${OLD_HOME}|${NEW_HOME}|g" "$src" > "$dest"
    else
        cp -f "$src" "$dest"
    fi
    chmod 755 "$dest"
}

# --- Paket sistem ---
PREBUILT_TAR="$REPO_DIR/prebuilt/ryu-apps-void-glibc-x86_64.tar.gz"
USE_PREBUILT=0
if [[ "$DISTRO" == "void" && "$(uname -m)" == "x86_64" ]] \
    && [[ -e /lib64/ld-linux-x86-64.so.2 || -e /usr/lib/ld-linux-x86-64.so.2 || -e /lib/ld-linux-x86-64.so.2 ]] \
    && [[ -f "$PREBUILT_TAR" ]] && (( DO_APPS && ! FORCE_SOURCE )); then
    USE_PREBUILT=1
fi

install_void_build_deps() {
    command -v xbps-install >/dev/null 2>&1 || return 0
    local build=(base-devel pkg-config gcc gtk4-devel libxkbcommon-devel wayland-devel
        wayland-protocols librsvg-devel cairo-devel pango-devel vulkan-loader mesa rust cargo)
    local missing=() p
    for p in "${build[@]}"; do
        xbps-query "$p" >/dev/null 2>&1 || missing+=("$p")
    done
    if ! command -v rustc >/dev/null 2>&1 || ! command -v cargo >/dev/null 2>&1; then
        for p in rust cargo; do
            [[ " ${missing[*]} " == *" $p "* ]] || missing+=("$p")
        done
    fi
    ((${#missing[@]})) || return 0
    log "Install dependency build Void: ${missing[*]}"
    as_root xbps-install -Sy "${missing[@]}" || \
        warn "Batch paket build Void gagal; coba pasang satu-satu..."
    for p in "${missing[@]}"; do
        if ! xbps-query "$p" >/dev/null 2>&1; then
            as_root xbps-install -Sy "$p" >/dev/null 2>&1 || \
                warn "Paket Void tidak tersedia/gagal: $p"
        fi
    done
}

install_pkgs_arch() {
    command -v pacman >/dev/null 2>&1 || { warn "pacman tidak ada"; return 0; }
    local pkgs=(base-devel git curl tar
        mangowm waybar mako swaybg foot fuzzel fish bash seatd dbus sddm
        grim slurp wl-clipboard imagemagick fastfetch wireplumber pipewire
        swaylock papirus-icon-theme xdg-desktop-portal-wlr wf-recorder cliphist
        micro sudo noto-fonts-emoji ttf-jetbrains-mono-nerd thunar libnotify
        brightnessctl networkmanager polkit xdg-user-dirs jq python playerctl
        qt6-5compat qt6-svg matugen)
    local build=(pkgconf gtk4 libxkbcommon wayland wayland-protocols
        librsvg cairo pango libx11 libxcursor libxi libxrandr libxinerama vulkan-icd-loader mesa)
    local missing=()
    local p
    for p in "${pkgs[@]}" "${build[@]}"; do
        pacman -Qq "$p" >/dev/null 2>&1 || missing+=("$p")
    done
    if ! command -v rustc >/dev/null 2>&1; then missing+=(rust); fi
    if ((${#missing[@]})); then
        log "Install paket Arch: ${missing[*]}"
        as_root pacman -S --needed --noconfirm "${missing[@]}" || \
            warn "Sebagian paket gagal dipasang; cek nama paket di AUR/paket manual."
    else
        log "Paket sistem Arch sudah lengkap"
    fi
    if ! command -v papirus-folders >/dev/null 2>&1; then
        if command -v paru >/dev/null 2>&1; then
            paru -S --needed --noconfirm papirus-folders || warn "papirus-folders (AUR) gagal dipasang"
        elif command -v yay >/dev/null 2>&1; then
            yay -S --needed --noconfirm papirus-folders || warn "papirus-folders (AUR) gagal dipasang"
        else
            warn "papirus-folders (AUR) belum terpasang; install manual kalau mau folder Papirus putih"
        fi
    fi
    if ! command -v librewolf >/dev/null 2>&1 && ! pacman -Qq librewolf >/dev/null 2>&1; then
        as_root pacman -S --needed --noconfirm librewolf >/dev/null 2>&1 || \
            warn "librewolf tidak tersedia di repo; pasang manual bila mau"
    fi
}

install_pkgs_void() {
    command -v xbps-install >/dev/null 2>&1 || { warn "xbps-install tidak ada"; return 0; }
    local pkgs=(git curl tar
        mangowc Waybar mako swaybg foot fuzzel fish-shell bash seatd dbus elogind sddm
        grim slurp wl-clipboard ImageMagick fastfetch wireplumber pipewire
        swaylock papirus-icon-theme papirus-folders xdg-desktop-portal-wlr
        wf-recorder cliphist micro sudo rofimoji nerd-fonts Thunar qt6ct
        firefox-esr libnotify brightnessctl NetworkManager polkit xdg-user-dirs
        python3 jq playerctl qt6-qt5compat qt6-svg gtk4 librsvg
        mesa mesa-dri libgbm libglvnd vulkan-loader linux-firmware xorg-server-xwayland)
    local missing=()
    local p
    if (( USE_PREBUILT )); then
        log "Mode prebuilt Void aktif: rust/cargo & deps build tidak dipasang (Mesa/EGL tetap dipasang)"
    else
        pkgs+=(base-devel pkg-config gcc gtk4-devel libxkbcommon-devel wayland-devel
            wayland-protocols librsvg-devel cairo-devel pango-devel)
        if ! command -v rustc >/dev/null 2>&1 || ! command -v cargo >/dev/null 2>&1; then
            pkgs+=(rust cargo)
        fi
    fi
    for p in "${pkgs[@]}"; do
        xbps-query "$p" >/dev/null 2>&1 || missing+=("$p")
    done
    if ((${#missing[@]})); then
        log "Install paket Void: ${missing[*]}"
        as_root xbps-install -Sy "${missing[@]}" || \
            warn "Batch paket Void gagal; coba pasang satu-satu..."
        for p in "${missing[@]}"; do
            if ! xbps-query "$p" >/dev/null 2>&1; then
                as_root xbps-install -Sy "$p" >/dev/null 2>&1 || \
                    warn "Paket Void tidak tersedia/gagal: $p"
            fi
        done
    else
        log "Paket sistem Void sudah lengkap"
    fi
}

if (( DO_PACKAGES )); then
    case "$DISTRO" in
        arch) install_pkgs_arch ;;
        void) install_pkgs_void ;;
        *) warn "Distro selain Arch/Void: lewati instal paket otomatis" ;;
    esac
fi

# --- Dotfiles ---
log "Backup config lama -> $BACKUP_DIR"
mkdir -p "$BACKUP_DIR"

for f in config.jsonc config-mango.jsonc config-sway.jsonc style.css style-mango.css colors.css; do
    install_text "config/waybar/$f" "$HOME/.config/waybar/$f"
done
install_text "config/mako/config" "$HOME/.config/mako/config"

for desktop in lstopo qv4l2 qvidcap xgps xgpsspeed foot footclient foot-server \
               assistant designer linguist qdbusviewer; do
    install_text "config/applications/$desktop.desktop" \
                 "$HOME/.local/share/applications/$desktop.desktop"
done
command -v update-desktop-database >/dev/null 2>&1 && \
    update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true

install_text "config/fuzzel/fuzzel.ini" "$HOME/.config/fuzzel/fuzzel.ini"
for f in foot.ini colors.ini night-colors.ini orange-colors.ini; do
    install_text "config/foot/$f" "$HOME/.config/foot/$f"
done
install_text "config/gtk-3.0/settings.ini" "$HOME/.config/gtk-3.0/settings.ini"
install_text "config/gtk-3.0/gtk.css" "$HOME/.config/gtk-3.0/gtk.css"
install_text "config/gtk-3.0/orange-colors.css" "$HOME/.config/gtk-3.0/orange-colors.css"
install_text "config/gtk-4.0/settings.ini" "$HOME/.config/gtk-4.0/settings.ini"
install_text "config/gtk-4.0/gtk.css" "$HOME/.config/gtk-4.0/gtk.css"

install_text "config/mango/config.conf" "$HOME/.config/mango/config.conf"
install_text "config/mango-theme/palette.conf" "$HOME/.config/mango-theme/palette.conf"

install_text "config/fish/config.fish" "$HOME/.config/fish/config.fish"
install_text "config/fish/colors.fish" "$HOME/.config/fish/colors.fish"
for f in "$REPO_DIR"/config/fish/conf.d/*.fish; do
    [[ -f "$f" ]] || continue
    install_text "config/fish/conf.d/$(basename "$f")" "$HOME/.config/fish/conf.d/$(basename "$f")"
done
install_text "config/swaylock/config" "$HOME/.config/swaylock/config"
install_text "config/fastfetch/config.jsonc" "$HOME/.config/fastfetch/config.jsonc"

for dir in ryufetch ryulaunch ryuper ryushell ryuway ryuvid; do
    for f in "$REPO_DIR/config/$dir"/*; do
        [[ -f "$f" ]] || continue
        install_text "config/$dir/$(basename "$f")" "$HOME/.config/$dir/$(basename "$f")"
    done
done
for f in "$REPO_DIR"/config/matugen/templates/*; do
    [[ -f "$f" ]] || continue
    install_text "config/matugen/templates/$(basename "$f")" "$HOME/.config/matugen/templates/$(basename "$f")"
done

for f in "$REPO_DIR"/bin/*; do
    [[ -f "$f" ]] && install_bin "$f"
done
log "Scripts -> $HOME/.local/bin ($(ls "$REPO_DIR"/bin | wc -l) file)"

# Wallpaper
mkdir -p "$HOME/wallpaper"
cp -f "$REPO_DIR"/wallpaper/* "$HOME/wallpaper/" 2>/dev/null || true
log "wallpaper -> $HOME/wallpaper ($(ls "$REPO_DIR"/wallpaper | wc -l) file)"
if [[ ! -e "$HOME/wallpaper/current.png" || ! -f "$HOME/wallpaper/current.png" ]]; then
    if [[ -f "$HOME/wallpaper/plain.png" ]]; then
        ln -sfn plain.png "$HOME/wallpaper/current.png"
    elif [[ -f "$HOME/wallpaper/hujan.png" ]]; then
        ln -sfn hujan.png "$HOME/wallpaper/current.png"
    elif [[ -f "$HOME/wallpaper/orange.png" ]]; then
        ln -sfn orange.png "$HOME/wallpaper/current.png"
    fi
fi
log "wallpaper aktif: $HOME/wallpaper/current.png -> $(readlink "$HOME/wallpaper/current.png" 2>/dev/null || echo '?')"

# --- Penyesuaian distro ---
if [[ "$DISTRO" == "void" ]]; then
    MC="$HOME/.config/mango/config.conf"
    # Kalau blok exec_once sudah ada tapi masih nunjuk path lama, perbarui path-nya
    if [[ -f "$MC" ]] && grep -q '^exec_once=swaybg' "$MC"; then
        sed -i "s|^exec_once=swaybg -i .* -m fill|exec_once=swaybg -i $HOME/wallpaper/current.png -m fill|" "$MC"
        log "Autostart Void (exec_once) path disesuaikan ke $HOME"
    elif [[ -f "$MC" ]]; then
        cat >> "$MC" <<EOF

# === Autostart Void (pengganti systemd user service) ===
exec_once=swaybg -i $HOME/wallpaper/current.png -m fill
exec_once=waybar
exec_once=mako
exec_once=pipewire
exec_once=wireplumber
exec_once=xdg-user-dirs-update
EOF
        log "Autostart Void (exec_once) ditambahkan ke config MangoWC"
    fi
else
    for unit in "$REPO_DIR"/config/systemd/user/*.service "$REPO_DIR"/config/systemd/user/*.timer; do
        [[ -f "$unit" ]] || continue
        install_text "config/systemd/user/$(basename "$unit")" \
                     "$HOME/.config/systemd/user/$(basename "$unit")"
    done
    if [[ -f "$HOME/.config/systemd/user/mako.service" && ! -x "$HOME/.local/bin/mako" ]]; then
        sed -i "s|${HOME}/.local/bin/mako|/usr/bin/mako|g" "$HOME/.config/systemd/user/mako.service"
    fi
fi

# --- Sesi Wayland (SDDM) ---
SESSION_SRC="$REPO_DIR/config/wayland-sessions/mango.desktop"
if [[ -f "$SESSION_SRC" ]]; then
    if as_root install -Dm644 "$SESSION_SRC" /usr/share/wayland-sessions/mango.desktop 2>/dev/null; then
        log "session SDDM -> /usr/share/wayland-sessions/mango.desktop"
    else
        warn "Session SDDM belum terpasang. Jalankan manual sebagai root:"
        warn "  install -Dm644 $SESSION_SRC /usr/share/wayland-sessions/mango.desktop"
    fi
fi

# --- Build & install proyek Rust (apps/) ---
install_ryucat() {
    if [[ -f "$REPO_DIR/apps/ryucat/install.sh" ]]; then
        log "Install ryucat (theme pack ryufetch)"
        (cd "$REPO_DIR/apps/ryucat" && bash install.sh >/dev/null) || warn "ryucat gagal dipasang"
    fi
}

install_prebuilt_void() {
    local tar="$PREBUILT_TAR" tmp bin
    [[ -f "$tar" ]] || return 1
    log "Pasang binary prebuilt Void glibc x86_64..."
    tmp="$(mktemp -d)"
    if ! tar -xzf "$tar" -C "$tmp"; then
        rm -rf "$tmp"
        warn "Gagal extract prebuilt Void"
        return 1
    fi
    if ! "$tmp/ryufetch" --version >/dev/null 2>&1 \
        || ! "$tmp/ryulaunch" --help >/dev/null 2>&1; then
        rm -rf "$tmp"
        warn "Prebuilt Void tidak cocok dengan sistem ini (cek glibc/lib)"
        return 1
    fi
    mkdir -p "$HOME/.local/bin"
    for bin in ryufetch ryuper ryusupa ryumart ryumart-askpass ryulaunch ryumoji \
               ryuway ryushell ryuvid ryufimanager; do
        [[ -f "$tmp/$bin" ]] || continue
        backup "$HOME/.local/bin/$bin"
        install -Dm755 "$tmp/$bin" "$HOME/.local/bin/$bin"
    done
    rm -rf "$tmp"
    log "Binary prebuilt Void -> ~/.local/bin"
}

build_apps() {
    if (( USE_PREBUILT )); then
        if install_prebuilt_void; then
            install_ryucat
            return 0
        fi
        warn "Fallback ke build dari source..."
        if (( DO_PACKAGES )); then
            install_void_build_deps
        fi
    fi
    if ! command -v cargo >/dev/null 2>&1; then
        warn "cargo tidak ada; lewati build app Rust (install rust/cargo dulu)"
        return 0
    fi
    mkdir -p "$HOME/.local/bin"
    local app dir bin
    for app in ryufetch ryuper ryulaunch ryumoji ryuway ryushell ryuvid ryufimanager ryumart ryusupa; do
        dir="$REPO_DIR/apps/$app"
        [[ -f "$dir/Cargo.toml" ]] || continue
        log "Build $app (cargo build --release)..."
        if (cd "$dir" && cargo build --release --locked); then
            for bin in "$app" ryumart-askpass; do
                if [[ -x "$dir/target/release/$bin" ]]; then
                    backup "$HOME/.local/bin/$bin"
                    install -Dm755 "$dir/target/release/$bin" "$HOME/.local/bin/$bin"
                    log "install $bin -> ~/.local/bin/$bin"
                fi
            done
        else
            warn "Gagal build $app; app lain tetap dilanjutkan"
        fi
    done
    install_ryucat
}

if (( DO_APPS )); then
    build_apps
fi

# --- Service / autostart ---
if [[ "$DISTRO" == "void" ]]; then
    for svc in seatd dbus sddm; do
        if [[ -d "/etc/sv/$svc" && ! -e "/var/service/$svc" ]]; then
            as_root ln -s "/etc/sv/$svc" "/var/service/$svc" 2>/dev/null || \
                warn "Aktifkan manual: ln -s /etc/sv/$svc /var/service/"
        fi
    done
    if command -v usermod >/dev/null 2>&1; then
        login_user="${USER:-$(id -un)}"
        as_root usermod -aG seat,video,audio "$login_user" 2>/dev/null || \
            warn "Tambahkan user ke group seat,video,audio: usermod -aG seat,video,audio $login_user"
    fi
    warn "Void (runit): waybar/mako/swaybg jalan via exec_once di MangoWC. Reboot untuk sesi baru."
else
    if command -v systemctl >/dev/null 2>&1; then
        if systemctl --user is-system-running >/dev/null 2>&1 || [[ -n "${XDG_RUNTIME_DIR:-}" ]]; then
            systemctl --user daemon-reload 2>/dev/null || true
            systemctl --user enable --now waybar.service mako.service swaybg.service \
                cliphist.service arch-update-check.timer wallpaper-rotate.timer \
                auto-update.timer 2>/dev/null || \
                warn "Sebagian service user gagal di-enable; cek systemctl --user status"
            log "Service systemd user aktif & enabled"
        else
            warn "User systemd belum jalan. Login sesi Wayland lalu jalankan:"
            warn "  systemctl --user daemon-reload && systemctl --user enable --now waybar.service mako.service swaybg.service cliphist.service arch-update-check.timer wallpaper-rotate.timer auto-update.timer"
        fi
        as_root systemctl enable sddm 2>/dev/null || true
    fi
fi

log "Selesai! Pilih session MangoWM di SDDM (atau jalankan 'mango' dari TTY)."
log "Kalau ada keybind/app yang belum ada, cek PATH: ~/.local/bin"
