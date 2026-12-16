# mango-dotfiles — Void Linux

[English](README.en.md) · [Bahasa Indonesia](README.md)

[![Void Linux](https://img.shields.io/badge/Void%20Linux-rolling%20curated-478061?logo=voidlinux&logoColor=white)](https://voidlinux.org/) [![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

Porting **Void Linux** dari [`mango-dotfiles`](https://github.com/rwetyu912-stack/mango-dotfiles) (versi Arch Linux): desktop **MangoWC + Waybar + Mako** tema flat (palet sinkron dari wallpaper), plus script harian (`shot`, `set-wallpaper`, `powermenu`, dll). Tampilan & keybind sama seperti versi Arch — bedanya cuma lapisan sistem di bawahnya.

## Bedanya dari versi Arch

| Hal | Arch (`mango-dotfiles`) | Void (repo ini) |
|---|---|---|
| Paket | pacman/paru | `xbps-install` |
| Bar, wallpaper, notif | systemd user service | `exec_once` di config MangoWC |
| Power menu | `systemctl poweroff/reboot/suspend` | `loginctl` (elogind) atau fallback `sudo` |
| Restart SDDM | `systemctl restart sddm` | `sv restart sddm` (runit) |
| Nama MangoWC | `mangowm` | `mangowc` (tetap 0.19.15) |
| Shell | `fish` | `fish-shell` |
| Browser | LibreWolf | LibreWolf tidak ada di repo Void — pakai `firefox-esr` bawaan, atau tarball manual |

Script `extras/` yang khusus systemd (`journal-cap`, `switch-network`, `peras-disk`, `zram-max`) **dibuang** dari porting ini.

## Install

### 1. Paket

```bash
sudo xbps-install -Syu
sudo xbps-install mangowc Waybar mako swaybg foot fuzzel fish-shell bash \
    seatd dbus elogind sddm grim slurp wl-clipboard ImageMagick fastfetch \
    wireplumber pipewire swaylock papirus-icon-theme papirus-folders \
    xdg-desktop-portal-wlr wf-recorder cliphist micro sudo rofimoji \
    nerd-fonts Thunar qt6ct firefox-esr libnotify brightnessctl \
    NetworkManager polkit xdg-user-dirs
```

Catatan nama paket Void: `Waybar` dan `Thunar` kapital, `fish-shell` (bukan `fish`), MangoWC dipaketkan sebagai `mangowc`.

### 2. Service runit + group seat (sekali saja, sebagai root)

```bash
sudo ln -s /etc/sv/seatd /var/service/
sudo ln -s /etc/sv/dbus /var/service/
sudo ln -s /etc/sv/sddm /var/service/
sudo usermod -aG seat,video,audio <user-kamu>
```

Lalu **reboot**. `elogind` diinstall untuk `loginctl` (power menu); seat MangoWC jalan lewat `seatd`.

### 3. Dotfiles

```bash
git clone https://github.com/rwetyu912-stack/mango-dotfiles-void
cd mango-dotfiles-void && ./install.sh
```

`install.sh` menyalin semua config + script ke `$HOME` (versi lama di-backup ke `~/.config-backup-<timestamp>`). Waybar, Mako, swaybg, PipeWire, WirePlumber, dan `xdg-user-dirs-update` **tidak** pakai service — semuanya autostart lewat `exec_once` di `config/mango/config.conf`, jadi tidak ada yang perlu di-enable manual.

Skrip juga:

- membuat symlink `~/wallpaper/current.png` (dipakai `exec_once=swaybg`),
- memasang `mango.desktop` ke `/usr/share/wayland-sessions/` kalau `sudo -n` tersedia. Kalau tidak, jalankan manual:

```bash
sudo install -Dm644 config/wayland-sessions/mango.desktop /usr/share/wayland-sessions/mango.desktop
```

### 4. Login

Pilih session **MangoWC** di SDDM (muncul setelah `mango.desktop` terpasang). Tanpa display manager juga bisa: dari TTY setelah login, jalankan `mango` (seatd yang mengurus akses perangkatnya).

### Troubleshooting cepat

| Gejala | Cek |
|---|---|
| Session MangoWC tidak muncul di SDDM | `ls /usr/share/wayland-sessions/mango.desktop` — pasang manual seperti di atas |
| Waybar/notifikasi/wallpaper tidak jalan | `pgrep -a 'waybar\|mako\|swaybg'`; lihat baris `exec_once` di `~/.config/mango/config.conf` |
| Wallpaper balik ke lama setelah reboot | `readlink ~/wallpaper/current.png` harus nunjuk file yang dipilih; pakai `set-wallpaper` |
| Tidak ada suara | `pgrep -a 'pipewire\|wireplumber'`; `wpctl status` |
| Script keybind tidak jalan | path di `config.conf` sudah absolut hasil `install.sh`; logout/login ulang sesi MangoWC |

## Isi repo

```
config/
├── waybar/        # bar flat 24px, separator │ , opacity 1
├── mako/config    # notifikasi flat
├── mango/config.conf   # compositor + binds + autostart exec_once
├── foot/ fuzzel/ gtk-3.0/ gtk-4.0/ fish/ swaylock/ fastfetch/
└── applications/  # NoDisplay untuk entri launcher terminal
bin/               # shot, set-wallpaper, powermenu, waybar-*, dll.
wallpaper/         # current.png (symlink aktif; ganti + sync tema via set-wallpaper)
docs/              # PACKAGES.md, SYSTEM.md, THEME.md
```

Tema diganti + disinkronkan sekali jalan:

```bash
set-wallpaper ~/wallpaper/nama.png
```

Detailnya di [`docs/THEME.md`](docs/THEME.md). Daftar paket & service: [`docs/PACKAGES.md`](docs/PACKAGES.md) dan [`docs/SYSTEM.md`](docs/SYSTEM.md).

Maintained by [@rwetyu912-stack](https://github.com/rwetyu912-stack).
