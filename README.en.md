# mango-dotfiles — Arch + Void Linux

[English](README.en.md) · [Bahasa Indonesia](README.md)

Full backup of my **MangoWC + Waybar + Mako** desktop setup (flat monochrome theme, wallpaper-synced palette) plus all **ryu\*** Rust projects (`ryufetch`, `ryuper`, `ryusupa`, `ryumart`, `ryulaunch`, `ryumoji`, `ryuway`, `ryushell`, `ryuvid`, `ryufimanager`, `ryucat`) in one repo.

One-command, idempotent installer for **Arch Linux** (pacman/systemd) and **Void Linux** (xbps/runit). Existing configs are backed up to `~/.config-backup-<timestamp>`.

## One-command install

```bash
curl -fsSL https://raw.githubusercontent.com/rwetyu912-stack/mango-dotfiles-void/main/install.sh | bash
```

Or clone and run:

```bash
git clone https://github.com/rwetyu912-stack/mango-dotfiles-void
cd mango-dotfiles-void && ./install.sh
```

Options:

```bash
./install.sh --no-packages   # skip system package install
./install.sh --no-apps       # skip Rust app install/build
./install.sh --from-source   # force building Rust apps from source
```

What the installer does:

1. Detects Arch/Void, installs system packages + build dependencies (Rust/cargo, GTK4, Wayland, xkbcommon). On Void glibc x86_64 it uses the prebuilt `prebuilt/ryu-apps-void-glibc-x86_64.tar.gz` (no Rust/cargo download); on musl or incompatible libc it falls back to a source build.
2. Backs up and copies configs to `~/.config`, scripts to `~/.local/bin`, wallpapers to `~/wallpaper`.
3. Void: appends an `exec_once` block to `config/mango/config.conf`, enables runit `seatd/dbus/sddm`, adds user to `seat,video,audio`.
4. Arch: installs `systemd --user` units and enables `waybar`, `mako`, `swaybg`, `cliphist`, update/wallpaper timers.
5. Installs every Rust app to `~/.local/bin` (prebuilt Void glibc or `cargo build --release --locked` from `apps/`), plus `ryucat` and `ryumart-askpass`.
6. Installs the `mango.desktop` Wayland session.

Log in to the **MangoWC/MangoWM** SDDM session (or run `mangowc` from a TTY on Void / `mango` on Arch). Change wallpaper + sync theme:

```bash
set-wallpaper ~/wallpaper/plain.png
```

## Rust apps in `apps/`

| App | Purpose | Backend / notes |
|---|---|---|
| `ryufetch` | System info | Distro logo (incl. Void), package count for pacman/xbps/dpkg/apk/flatpak |
| `ryuper` | TUI text editor | Pure Rust, TOML config |
| `ryusupa` | Cleaner/tuning/monitor GUI (egui/wgpu) | Arch: pacman/paccache/systemd. Void: xbps cache/orphans; systemd-only tuning returns clear error |
| `ryumart` | GTK4 app store | Arch: pacman + paru/AUR. Void: `xbps-query`/`xbps-install`/`xbps-remove` (AUR page disabled) |
| `ryulaunch` | Wayland launcher + `--dmenu` | Used by `powermenu`, `wallpaper-pick` |
| `ryumoji` | Emoji picker | 1,914 embedded emojis |
| `ryuway` | Wayland terminal | Default terminal in active keybinds |
| `ryushell` | Wayland status bar | Auto-syncs wallpaper palette |
| `ryuvid` | GTK4 video downloader | Config in `~/.config/ryuvid/settings.conf` |
| `ryufimanager` | GTK4 file manager | Needs `gtk4-devel`, `gcc`, `pkg-config` |
| `ryucat` | `ryufetch` theme pack | Non-Rust, 73 themes |

Build deps installed by the script:

- **Arch**: `base-devel rust pkgconf gtk4 libxkbcommon wayland wayland-protocols librsvg cairo pango libx11 libxcursor libxi libxrandr libxinerama vulkan-icd-loader mesa`
- **Void**: `base-devel rust cargo pkg-config gcc gtk4-devel libxkbcommon-devel wayland-devel wayland-protocols librsvg-devel cairo-devel pango-devel vulkan-loader mesa`

## Arch vs Void differences

| Thing | Arch | Void |
|---|---|---|
| Packages | `pacman` / `paru` | `xbps-install` |
| Bar, wallpaper, notifications | systemd user services | `exec_once` in `config/mango/config.conf` |
| Power menu | `systemctl` | `loginctl` (elogind) + `zzzy`/`sudo` fallback |
| Restart SDDM | `systemctl restart sddm` | `sv restart sddm` |
| Package names | `mangowm`, `fish` | `mangowc`, `fish-shell` |
| Browser | LibreWolf | `firefox-esr` (LibreWolf not packaged in Void) |
| Update check | `checkupdates` + `paru -Qu` | `xbps-install -un` |
| Auto update | `paru -Syu --noconfirm` | `sudo xbps-install -Suy` |
| `ryumart` | pacman + AUR/paru | xbps (no AUR) |
| `ryusupa` | pacman + systemd tuning | xbps cache/orphans (systemd tuning disabled) |

## Repo layout

```
install.sh          # universal Arch + Void installer (+ curl bootstrap)
config/             # active configs: waybar, mako, mango, foot, fuzzel, gtk, fish,
                    # fastfetch, ryufetch/ryulaunch/ryuway/ryushell/ryuper/ryuvid,
                    # mango-theme, matugen, systemd user units, wayland-sessions
bin/                # daily scripts: shot, set-wallpaper, wallpaper-pick, powermenu,
                    # mango-menu, auto-update, check-updates-notify, waybar-*, etc.
wallpaper/          # active wallpaper collection (default plain.png)
apps/               # sources of all ryu* projects (no target/ or .git)
prebuilt/           # prebuilt Void Linux x86_64 glibc binaries (see prebuilt/README.md)
docs/               # PACKAGES.md, SYSTEM.md, THEME.md, WAYBAR.md
```

Details: [`docs/PACKAGES.md`](docs/PACKAGES.md) · services/autostart: [`docs/SYSTEM.md`](docs/SYSTEM.md) · theme: [`docs/THEME.en.md`](docs/THEME.en.md).

Maintained by [@rwetyu912-stack](https://github.com/rwetyu912-stack).
