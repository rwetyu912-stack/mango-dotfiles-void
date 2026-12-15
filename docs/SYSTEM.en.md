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

In the Arch version, `waybar.service`, `mako.service`, and `swaybg.service` run as systemd user services. On Void all three autostart via `exec_once` in `config/mango/config.conf`:

```ini
exec_once=swaybg -i ~/wallpaper/orange.png -m fill
exec_once=waybar
exec_once=mako
```

`exec_once` runs only once when MangoWC starts (not on every config reload). `bin/set-wallpaper` updates the swaybg line in that same file so the wallpaper choice survives reboots, then restarts the `swaybg` and `waybar` processes directly (`pkill` + `setsid`) without going through an init system.

## Power menu

`bin/powermenu` in this version:

- Lock → `swaylock -f`
- Suspend → `loginctl suspend`, fallback `sudo zzzy`
- Reboot → `loginctl reboot`, fallback `sudo reboot`
- Shutdown → `loginctl poweroff`, fallback `sudo poweroff`

With `elogind` installed and an active local session, `loginctl` works for regular users out of the box. The `sudo` fallback needs the user in the `wheel` group with suitable sudoers rules.

## Login

1. **Via SDDM**: pick the MangoWC session in the greeter.
2. **Via TTY**: log in on the console, run `mango`. `seatd` brokers seat access; no `seatd-launch` needed as long as the seatd daemon runs and the user is in the `seat` group.

## Audio

PipeWire + WirePlumber as user autostart from MangoWC if preferred, or as runit system services:

```bash
sudo ln -s /etc/sv/pipewire /var/service/
sudo ln -s /etc/sv/wireplumber /var/service/
```

`bin/vol-osd` uses `wpctl` (from WirePlumber) — same as the Arch version.
