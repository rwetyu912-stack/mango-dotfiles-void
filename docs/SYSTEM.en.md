# System — Void Linux (runit)

The Arch version (`SYSTEM.md` in `mango-dotfiles`) is systemd-based. This Void port replaces it as follows:

## System services (runit)

Enable once as root, then reboot:

```bash
sudo ln -s /etc/sv/seatd /var/service/
sudo ln -s /etc/sv/dbus /var/service/
sudo ln -s /etc/sv/sddm /var/service/
sudo usermod -aG seat,video,audio <your-user>
```

| Service | Role |
|---|---|
| `seatd` | Seat/DRM/input access for MangoWC (wlroots without logind) |
| `dbus` | Session bus for portals, Thunar, NetworkManager applets, etc. |
| `sddm` | Display manager; the MangoWC session registers via `mango.desktop` |
| `elogind` | Provides `loginctl` for the power menu (optional but recommended) |

Manage services with `sv`: `sudo sv restart sddm`, `sudo sv status sddm`, etc. There is no `systemctl` and no user-service concept in runit — per-session daemons are started by the compositor directly (below).

## Session autostart (replaces systemd user services)

In the Arch version, `waybar.service`, `mako.service`, and `swaybg.service` run as systemd user services. On Void they all autostart via `exec_once` in `config/mango/config.conf`:

```ini
exec_once=swaybg -i /home/topi/wallpaper/current.png -m fill
exec_once=waybar
exec_once=mako
exec_once=pipewire
exec_once=wireplumber
exec_once=xdg-user-dirs-update
```

> **Why absolute paths?** MangoWC runs `exec_once` without a shell, so `~` is not expanded. `install.sh` replaces `/home/topi` with `$HOME` via `sed`.

`exec_once` runs only once when MangoWC starts (not on every config reload). `bin/set-wallpaper` only swaps the `~/wallpaper/current.png` symlink (the `exec_once` line stays unchanged), then restarts `swaybg` and `waybar` directly (`pkill` + `setsid`) — so the choice survives reboots without an init system.

The SDDM session comes from `config/wayland-sessions/mango.desktop` — `install.sh` installs it to `/usr/share/wayland-sessions/mango.desktop` (needs sudo). Without it, MangoWC will not appear in the greeter.

## Power menu

`bin/powermenu` in this version:

- Lock → `swaylock -f`
- Suspend → `loginctl suspend`, fallback `sudo zzzy`
- Reboot → `loginctl reboot`, fallback `sudo reboot`
- Shutdown → `loginctl poweroff`, fallback `sudo poweroff`

With `elogind` installed and an active local session, `loginctl` works for regular users out of the box. The `sudo` fallback needs the user in the `wheel` group with suitable sudoers rules.

## Login

1. **Via SDDM**: pick the MangoWC session in the greeter.
2. **Via TTY**: log in on the console, run `mangowc`. `seatd` brokers seat access; no `seatd-launch` needed as long as the seatd daemon runs and the user is in the `seat` group.

### EGL / `couldn't create renderer` error

If you see:
```
EGL_EXT_platform_base not supported
Failed to create EGL context
Could not initialize EGL
couldn't create renderer
```
your Mesa EGL/DRI stack is incomplete. Install:
```bash
sudo xbps-install -Sy mesa mesa-dri libgbm libglvnd linux-firmware
```
Also check `/dev/dri` exists and your user is in the `video` group:
```bash
ls -l /dev/dri
eglinfo 2>/dev/null | head -20   # optional, from package eglinfo
```

## Audio

PipeWire + WirePlumber start via `exec_once` in the MangoWC config (repo default). Alternative runit system services — **don't use both**:

```bash
sudo ln -s /etc/sv/pipewire /var/service/
sudo ln -s /etc/sv/wireplumber /var/service/
# then remove the exec_once=pipewire / exec_once=wireplumber lines from config.conf
```

`bin/vol-osd` uses `wpctl` (from WirePlumber) — same as the Arch version.
