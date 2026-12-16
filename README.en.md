# mango-dotfiles — Void Linux

[Bahasa Indonesia](README.md) · [English](README.en.md)

[![Void Linux](https://img.shields.io/badge/Void%20Linux-rolling%20curated-478061?logo=voidlinux&logoColor=white)](https://voidlinux.org/) [![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

A **Void Linux** port of [`mango-dotfiles`](https://github.com/rwetyu912-stack/mango-dotfiles) (the Arch Linux version): a **MangoWC + Waybar + Mako** desktop with a flat theme (palette synced from the wallpaper), plus daily-driver scripts (`shot`, `set-wallpaper`, `powermenu`, etc.). Look and keybinds match the Arch version — only the system layer underneath differs.

## Differences from the Arch version

| Thing | Arch (`mango-dotfiles`) | Void (this repo) |
|---|---|---|
| Packages | pacman/paru | `xbps-install` |
| Bar, wallpaper, notifications | systemd user services | `exec_once` in the MangoWC config |
| Power menu | `systemctl poweroff/reboot/suspend` | `loginctl` (elogind) or `sudo` fallback |
| Restarting SDDM | `systemctl restart sddm` | `sv restart sddm` (runit) |
| MangoWC package name | `mangowm` | `mangowc` (still 0.19.15) |
| Shell | `fish` | `fish-shell` |
| Browser | LibreWolf | Not in Void repos — use stock `firefox-esr`, or a manual tarball |

The systemd-only `extras/` scripts (`journal-cap`, `switch-network`, `peras-disk`, `zram-max`) were **dropped** from this port.

## Install

### 1. Packages

```bash
sudo xbps-install -Syu
sudo xbps-install mangowc Waybar mako swaybg foot fuzzel fish-shell bash \
    seatd dbus elogind sddm grim slurp wl-clipboard ImageMagick fastfetch \
    wireplumber pipewire swaylock papirus-icon-theme papirus-folders \
    xdg-desktop-portal-wlr wf-recorder cliphist micro sudo rofimoji \
    nerd-fonts Thunar qt6ct firefox-esr libnotify brightnessctl \
    NetworkManager polkit xdg-user-dirs
```

Void package-name notes: `Waybar` and `Thunar` are capitalized, `fish-shell` (not `fish`), and MangoWC ships as `mangowc`.

### 2. runit services + seat group (once, as root)

```bash
sudo ln -s /etc/sv/seatd /var/service/
sudo ln -s /etc/sv/dbus /var/service/
sudo ln -s /etc/sv/sddm /var/service/
sudo usermod -aG seat,video,audio <your-user>
```

Then **reboot**. `elogind` provides `loginctl` (used by the power menu); MangoWC gets its seat via `seatd`.

### 3. Dotfiles

```bash
git clone https://github.com/rwetyu912-stack/mango-dotfiles-void
cd mango-dotfiles-void && ./install.sh
```

`install.sh` copies all configs + scripts into `$HOME` (old files are backed up to `~/.config-backup-<timestamp>`). Waybar, Mako, swaybg, PipeWire, WirePlumber, and `xdg-user-dirs-update` use **no services** — they autostart via `exec_once` in `config/mango/config.conf`, so there is nothing to enable manually.

It also:

- creates the `~/wallpaper/current.png` symlink used by `exec_once=swaybg`,
- installs `mango.desktop` into `/usr/share/wayland-sessions/` when `sudo -n` works. Otherwise run it yourself:

```bash
sudo install -Dm644 config/wayland-sessions/mango.desktop /usr/share/wayland-sessions/mango.desktop
```

### 4. Login

Pick the **MangoWC** session in SDDM (it shows up once `mango.desktop` is installed). Without a display manager it also works: from a TTY after login, run `mango` (seatd brokers device access).

### Quick troubleshooting

| Symptom | Check |
|---|---|
| MangoWC session missing in SDDM | `ls /usr/share/wayland-sessions/mango.desktop` — install manually as above |
| Bar/notifications/wallpaper missing | `pgrep -a 'waybar\|mako\|swaybg'`; check `exec_once` lines in `~/.config/mango/config.conf` |
| Wallpaper reverts after reboot | `readlink ~/wallpaper/current.png` must point to the chosen file; use `set-wallpaper` |
| No audio | `pgrep -a 'pipewire\|wireplumber'`; `wpctl status` |
| Keybind scripts do nothing | paths in `config.conf` are absolute after `install.sh`; log out and back in |

## Repo contents

```
config/
├── waybar/        # flat 24px bar, │ separators, opacity 1
├── mako/config    # flat notifications
├── mango/config.conf   # compositor + binds + exec_once autostart
├── foot/ fuzzel/ gtk-3.0/ gtk-4.0/ fish/ swaylock/ fastfetch/
└── applications/  # NoDisplay entries for terminal launchers
bin/               # shot, set-wallpaper, powermenu, waybar-*, etc.
wallpaper/         # current.png (active symlink; swap + sync theme via set-wallpaper)
docs/              # PACKAGES.md, SYSTEM.md, THEME.md
```

Swap wallpaper + sync the whole theme in one command:

```bash
set-wallpaper ~/wallpaper/name.png
```

Details in [`docs/THEME.en.md`](docs/THEME.en.md). Package & service lists: [`docs/PACKAGES.en.md`](docs/PACKAGES.en.md) and [`docs/SYSTEM.en.md`](docs/SYSTEM.en.md).

Maintained by [@rwetyu912-stack](https://github.com/rwetyu912-stack).
