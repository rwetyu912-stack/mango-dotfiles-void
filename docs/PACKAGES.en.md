# Packages — Void Linux

Everything below is available in Void's official repositories (`main`/`multilib`), with the exact names from the repo index — including the capitalized ones (`Waybar`, `Thunar`) and the ones renamed vs Arch (`mangowc`, `fish-shell`).

## Recommended setup order

Easiest: use the one-command installer (installs packages, runit services, dotfiles, and builds the Rust apps):

```bash
curl -fsSL https://raw.githubusercontent.com/rwetyu912-stack/mango-dotfiles-void/main/install.sh | bash
```

Or manually:

1. `sudo xbps-install -Syu`, then install the packages below.
2. Enable runit services: `seatd`, `dbus`, `sddm` and join groups `seat,video,audio`, then reboot.
3. `git clone ... && ./install.sh` — this also installs `mango.desktop` into `/usr/share/wayland-sessions/`, creates the `~/wallpaper/current.png` symlink, and builds the Rust apps in `apps/` (`cargo build --release --locked`).
4. Log in via SDDM and pick the **MangoWC** session.
5. Verify: `pgrep -a 'waybar|mako|swaybg|pipewire|wireplumber'` and `wpctl status`.

If `sudo -n` was unavailable during install, add the session manually:

```bash
sudo install -Dm644 config/wayland-sessions/mango.desktop /usr/share/wayland-sessions/mango.desktop
```

```bash
sudo xbps-install -Syu
sudo xbps-install mangowc Waybar mako swaybg foot fuzzel fish-shell bash \
    seatd dbus elogind sddm grim slurp wl-clipboard ImageMagick fastfetch \
    wireplumber pipewire swaylock papirus-icon-theme papirus-folders \
    xdg-desktop-portal-wlr wf-recorder cliphist micro sudo rofimoji \
    nerd-fonts Thunar qt6ct firefox-esr libnotify brightnessctl \
    NetworkManager polkit xdg-user-dirs \
    mesa mesa-dri libgbm libglvnd vulkan-loader linux-firmware xorg-server-xwayland
```

> **Required:** `mesa` + `mesa-dri` + `libgbm` are needed by wlroots/scenefx for EGL/GBM.
> Without them MangoWC fails with `EGL_EXT_platform_base not supported` / `Failed to create EGL context` / `couldn't create renderer`.
> `linux-firmware` is needed for AMD GPUs (Oland/Radeon); `xorg-server-xwayland` runs X11 apps under Wayland.

## Rust app build dependencies (Void)

```bash
sudo xbps-install -Sy base-devel rust cargo pkg-config gcc \
    gtk4-devel libxkbcommon-devel wayland-devel wayland-protocols \
    librsvg-devel cairo-devel pango-devel vulkan-loader mesa
```

The installer adds these automatically if missing. Arch equivalents: `base-devel rust pkgconf gtk4 libxkbcommon wayland wayland-protocols librsvg cairo pango libx11 libxcursor libxi libxrandr libxinerama vulkan-icd-loader mesa`.

On Void glibc x86_64 the installer defaults to prebuilt binaries (`prebuilt/ryu-apps-void-glibc-x86_64.tar.gz`), so Rust/cargo and the `-devel` packages above are not downloaded; runtime packages (`gtk4`, `librsvg`) are still installed. On Void musl or with `--from-source`, the build dependencies above are installed and apps are compiled from `apps/`.

## What each package is for

| Package | For |
|---|---|
| `mangowc` | Compositor (0.19.15, XWayland enabled) |
| `Waybar` | 24px status bar |
| `mako` (+ `libnotify`) | Notification daemon + `notify-send` |
| `swaybg` | Wallpaper |
| `foot` | Terminal |
| `fuzzel` | Launcher (also `rofimoji`'s selector) |
| `fish-shell`, `bash` | Interactive shell; `bash` runs every script in `bin/` |
| `seatd` | Wayland seat management without full logind |
| `elogind` | `loginctl` for the power menu |
| `dbus`, `polkit` | Portals, Thunar/GVFS, mount prompts |
| `sddm` | Display manager (MangoWC session) |
| `grim`, `slurp`, `wl-clipboard` | Screenshots + clipboard (`bin/shot`) |
| `ImageMagick` | Palette extraction in `bin/set-wallpaper` |
| `fastfetch` | Terminal system info |
| `pipewire`, `wireplumber` | Audio (`bin/vol-osd` uses `wpctl`) |
| `swaylock` | Lockscreen |
| `papirus-icon-theme`, `papirus-folders` | Icons + folder coloring (`bin/papirus-orange`) |
| `xdg-desktop-portal-wlr` | Screen sharing / Wayland portals |
| `wf-recorder` | Screen recording (`bin/rec-toggle`) |
| `cliphist` | Clipboard history (optional) |
| `micro` | Notes editor (`SUPER+n` bind) |
| `sudo` | `bin/sddm-sync`, `bin/setup-qylock`, power-menu fallback |
| `rofimoji` | Emoji picker (`SUPER+.`) |
| `nerd-fonts` | JetBrainsMono Nerd Font etc. |
| `Thunar` | File manager |
| `qt6ct` | Qt theming |
| `firefox-esr` | Stock Void browser (LibreWolf isn't packaged — manual tarball if wanted) |
| `brightnessctl` | Screen brightness |
| `NetworkManager` | Waybar network widget |
| `xdg-user-dirs` | XDG folders (Pictures/etc.) |

## Things with no Void equivalent

- **LibreWolf** — not in the official repos. Use `firefox-esr` or a manual tarball from the LibreWolf site.
- **`doas`** — use `opendoas` if you want a sudo alternative.
- **`zzz`** — suspend via `loginctl` (elogind) or `zzzy` (`sudo zzzy`); `bin/powermenu` already handles both.
