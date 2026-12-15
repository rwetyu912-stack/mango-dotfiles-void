# Sistem — Void Linux (runit)

Versi Arch-nya (`SYSTEM.md` di `mango-dotfiles`) berbasis systemd. Di porting Void ini penggantinya:

## Service sistem (runit)

Aktifkan sekali sebagai root, lalu reboot:

```bash
sudo ln -s /etc/sv/seatd /var/service/
sudo ln -s /etc/sv/dbus /var/service/
sudo ln -s /etc/sv/sddm /var/service/
sudo usermod -aG seat,video,audio <user-kamu>
```

| Service | Peran |
|---|---|
| `seatd` | Akses seat/DRM/input untuk MangoWC (wlroots tanpa logind) |
| `dbus` | Sesi D-Bus untuk portal, Thunar, NetworkManager applet, dll. |
| `sddm` | Display manager, session MangoWC terdaftar via `mango.desktop` |
| `elogind` | Menyediakan `loginctl` untuk power menu (opsional tapi direkomendasikan) |

Kelola service dengan `sv`: `sudo sv restart sddm`, `sudo sv status sddm`, dst. Tidak ada `systemctl` dan tidak ada konsep user-service di runit — daemon per-sesi dihidupkan compositornya langsung (lihat bawah).

## Autostart sesi (pengganti systemd user service)

Di versi Arch, `waybar.service`, `mako.service`, dan `swaybg.service` jalan sebagai systemd user service. Di Void ketiganya autostart lewat `exec_once` di `config/mango/config.conf`:

```ini
exec_once=swaybg -i ~/wallpaper/orange.png -m fill
exec_once=waybar
exec_once=mako
```

`exec_once` hanya jalan sekali saat MangoWC start (bukan tiap reload config). `bin/set-wallpaper` memperbarui baris swaybg di file yang sama agar pilihan wallpaper bertahan antar-reboot, lalu me-restart proses `swaybg` dan `waybar` langsung (`pkill` + `setsid`), tanpa lewat init system.

## Power menu

`bin/powermenu` di versi ini:

- Lock → `swaylock -f`
- Suspend → `loginctl suspend`, fallback `sudo zzzy`
- Reboot → `loginctl reboot`, fallback `sudo reboot`
- Shutdown → `loginctl poweroff`, fallback `sudo poweroff`

Dengan `elogind` terinstall dan sesi lokal aktif, `loginctl` langsung bekerja untuk user biasa. Fallback `sudo` butuh user di group `wheel` dengan sudoers yang sesuai.

## Login

1. **Via SDDM**: pilih session MangoWC di greeter.
2. **Via TTY**: login di console, jalankan `mango`. `seatd` mengurus akses seat-nya; tidak perlu `seatd-launch` selama daemon seatd aktif dan user ada di group `seat`.

## Audio

PipeWire + WirePlumber sebagai service user lewat autostart MangoWC bila perlu, atau service sistem runit:

```bash
sudo ln -s /etc/sv/pipewire /var/service/
sudo ln -s /etc/sv/wireplumber /var/service/
```

`bin/vol-osd` memakai `wpctl` (dari WirePlumber) — sama seperti versi Arch.
