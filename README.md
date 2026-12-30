# mango-dotfiles — Arch + Void Linux

[English](README.en.md) · [Bahasa Indonesia](README.md)

Backup lengkap setup desktop **MangoWC + Waybar + Mako** (tema flat monochrome, palet sinkron wallpaper) plus semua proyek **ryu\*** (`ryufetch`, `ryuper`, `ryusupa`, `ryumart`, `ryulaunch`, `ryumoji`, `ryuway`, `ryushell`, `ryuvid`, `ryufimanager`, `ryucat`) dalam satu repo.

Installer satu perintah, idempotent, mendukung **Arch Linux** (pacman/systemd) dan **Void Linux** (xbps/runit). Config lama otomatis dibackup ke `~/.config-backup-<timestamp>`.

## Install satu perintah

```bash
curl -fsSL https://raw.githubusercontent.com/rwetyu912-stack/mango-dotfiles-void/main/install.sh | bash
```

Atau clone biasa:

```bash
git clone https://github.com/rwetyu912-stack/mango-dotfiles-void
cd mango-dotfiles-void && ./install.sh
```

Opsi:

```bash
./install.sh --no-packages   # lewati install paket sistem
./install.sh --no-apps       # lewati build/pasang proyek Rust
./install.sh --from-source   # paksa build Rust dari source (jangan pakai prebuilt)
```

Yang dilakukan installer:

1. Deteksi distro (Arch/Void), install paket sistem + dependency build (Rust/cargo, GTK4, Wayland, xkbcommon). Di Void glibc x86_64, installer pakai binary prebuilt `prebuilt/ryu-apps-void-glibc-x86_64.tar.gz` (tanpa install Rust/cargo); kalau tidak cocok/musl, fallback build dari source.
2. Backup lalu salin semua config ke `~/.config`, script ke `~/.local/bin`, wallpaper ke `~/wallpaper`.
3. Void: tambahkan blok `exec_once` ke `config/mango/config.conf` (pengganti systemd user service), aktifkan service runit `seatd/dbus/sddm`, tambahkan user ke group `seat,video,audio`.
4. Arch: pasang unit `systemd --user` lalu enable `waybar`, `mako`, `swaybg`, `cliphist`, timer update/wallpaper.
5. Pasang semua app Rust ke `~/.local/bin` (prebuilt Void glibc atau `cargo build --release --locked` dari `apps/`), termasuk `ryucat` dan `ryumart-askpass`.
6. Pasang session `mango.desktop` ke `/usr/share/wayland-sessions/`.

Setelah install, login session **MangoWC/MangoWM** di SDDM (atau jalankan `mangowc` dari TTY di Void / `mango` di Arch). Ganti wallpaper + sinkron tema:

```bash
set-wallpaper ~/wallpaper/plain.png
```

## Proyek Rust di `apps/`

| App | Fungsi | Backend / Catatan |
|---|---|---|
| `ryufetch` | System info | Deteksi logo distro (termasuk Void), hitung paket pacman/xbps/dpkg/apk/flatpak |
| `ryuper` | Editor teks TUI | Murni Rust, config TOML |
| `ryusupa` | Cleaner, tuning, monitor GUI (egui/wgpu) | Arch: pacman/paccache/systemd. Void: xbps cache/orphan; fitur systemd menampilkan error jelas |
| `ryumart` | Toko aplikasi GTK4 | Arch: pacman + paru/AUR. Void: `xbps-query`/`xbps-install`/`xbps-remove` (halaman AUR dinonaktifkan) |
| `ryulaunch` | Launcher Wayland + `--dmenu` | Dipakai `powermenu`, `wallpaper-pick` |
| `ryumoji` | Emoji picker Wayland | 1.914 emoji embedded |
| `ryuway` | Terminal emulator Wayland | Pengganti foot di keybind aktif |
| `ryushell` | Bar status Wayland | Auto-sync palet wallpaper |
| `ryuvid` | GUI downloader video GTK4 | Settings di `~/.config/ryuvid/settings.conf` |
| `ryufimanager` | File manager GUI GTK4 | Butuh `gtk4-devel` + `gcc` + `pkg-config` |
| `ryucat` | Theme pack `ryufetch` | Non-Rust, 73 theme |

Build dependency yang dipasang installer:

- **Arch**: `base-devel rust pkgconf gtk4 libxkbcommon wayland wayland-protocols librsvg cairo pango libx11 libxcursor libxi libxrandr libxinerama vulkan-icd-loader mesa`
- **Void**: `base-devel rust cargo pkg-config gcc gtk4-devel libxkbcommon-devel wayland-devel wayland-protocols librsvg-devel cairo-devel pango-devel vulkan-loader mesa`

## Bedanya Arch vs Void

| Hal | Arch | Void |
|---|---|---|
| Paket | `pacman` / `paru` | `xbps-install` |
| Bar, wallpaper, notif | systemd user service | `exec_once` di `config/mango/config.conf` |
| Power menu | `systemctl` | `loginctl` (elogind) + fallback `zzzy`/`sudo` |
| Restart SDDM | `systemctl restart sddm` | `sv restart sddm` |
| Nama paket | `mangowm`, `fish` | `mangowc`, `fish-shell` |
| Browser | LibreWolf | `firefox-esr` (LibreWolf tidak ada di repo Void) |
| Update checker | `checkupdates` + `paru -Qu` | `xbps-install -un` |
| Auto update | `paru -Syu --noconfirm` | `sudo xbps-install -Suy` |
| `ryumart` | pacman + AUR/paru | xbps (tanpa AUR) |
| `ryusupa` | pacman + systemd tuning | xbps cache/orphan (fitur systemd dinonaktifkan) |

## Struktur repo

```
install.sh          # installer universal Arch + Void (+ bootstrap curl)
config/             # config aktif: waybar, mako, mango, foot, fuzzel, gtk, fish,
                    # fastfetch, ryufetch/ryulaunch/ryuway/ryushell/ryuper/ryuvid,
                    # mango-theme, matugen, systemd user units, wayland-sessions
bin/                # script harian: shot, set-wallpaper, wallpaper-pick, powermenu,
                    # mango-menu, auto-update, check-updates-notify, waybar-*, dll
wallpaper/          # koleksi wallpaper aktif (default plain.png)
apps/               # source semua proyek ryu* (tanpa target/ dan .git)
prebuilt/           # binary jadi Void Linux x86_64 glibc (lihat prebuilt/README.md)
docs/               # PACKAGES.md, SYSTEM.md, THEME.md, WAYBAR.md
```

Detail paket: [`docs/PACKAGES.md`](docs/PACKAGES.md) · service/autostart: [`docs/SYSTEM.md`](docs/SYSTEM.md) · tema: [`docs/THEME.md`](docs/THEME.md).

Maintained by [@rwetyu912-stack](https://github.com/rwetyu912-stack).
