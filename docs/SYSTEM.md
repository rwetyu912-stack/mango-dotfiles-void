# Sistem — Void Linux (runit)

Repo ini sekarang mendukung **Arch dan Void** sekaligus. `install.sh` mendeteksi distro: di Arch dia memasang unit `systemd --user` (`config/systemd/user/*`) dan meng-enable service/timer; di Void dia menambahkan blok `exec_once` ke `config/mango/config.conf` dan memakai runit. Bagian di bawah ini menjelaskan sisi Void.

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

Di versi Arch, `waybar.service`, `mako.service`, dan `swaybg.service` jalan sebagai systemd user service. Di Void semuanya autostart lewat `exec_once` di `config/mango/config.conf`:

```ini
exec_once=swaybg -i /home/topi/wallpaper/current.png -m fill
exec_once=waybar
exec_once=mako
exec_once=pipewire
exec_once=wireplumber
exec_once=xdg-user-dirs-update
```

> **Kenapa path mutlak?** MangoWC menjalankan `exec_once` tanpa shell, jadi `~` tidak diekspansi. `install.sh` mengganti `/home/topi` dengan `$HOME` lewat `sed`.

`exec_once` hanya jalan sekali saat MangoWC start (bukan tiap reload config). `bin/set-wallpaper` cukup mengganti symlink `~/wallpaper/current.png` (baris `exec_once` tidak perlu diubah), lalu me-restart proses `swaybg` dan `waybar` langsung (`pkill` + `setsid`), tanpa lewat init system. Pilihan wallpaper dengan demikian bertahan antar-reboot.

Session SDDM dikirim dari `config/wayland-sessions/mango.desktop` — `install.sh` memasangnya ke `/usr/share/wayland-sessions/mango.desktop` (butuh sudo). Tanpa itu session MangoWC tidak muncul di greeter.

## Power menu

`bin/powermenu` di versi ini:

- Lock → `swaylock -f`
- Suspend → `loginctl suspend`, fallback `sudo zzzy`
- Reboot → `loginctl reboot`, fallback `sudo reboot`
- Shutdown → `loginctl poweroff`, fallback `sudo poweroff`

Dengan `elogind` terinstall dan sesi lokal aktif, `loginctl` langsung bekerja untuk user biasa. Fallback `sudo` butuh user di group `wheel` dengan sudoers yang sesuai.

## Login

1. **Via SDDM**: pilih session MangoWC di greeter.
2. **Via TTY**: login di console, jalankan `mangowc`. `seatd` mengurus akses seat-nya; tidak perlu `seatd-launch` selama daemon seatd aktif dan user ada di group `seat`.

### Error EGL / `couldn't create renderer`

Kalau muncul:
```
EGL_EXT_platform_base not supported
Failed to create EGL context
Could not initialize EGL
couldn't create renderer
```
berarti Mesa EGL/DRI belum lengkap. Pasang:
```bash
sudo xbps-install -Sy mesa mesa-dri libgbm libglvnd linux-firmware
```
Cek juga `/dev/dri` ada dan user masuk group `video`, lalu cek driver GPU:
```bash
ls -l /dev/dri
eglinfo 2>/dev/null | head -20   # dari paket eglinfo (opsional)
```

## Audio

PipeWire + WirePlumber menyala lewat `exec_once` di config MangoWC (default repo ini). Alternatif service sistem runit — **jangan dua-duanya**:

```bash
sudo ln -s /etc/sv/pipewire /var/service/
sudo ln -s /etc/sv/wireplumber /var/service/
# lalu hapus baris exec_once=pipewire / exec_once=wireplumber dari config.conf
```

`bin/vol-osd` memakai `wpctl` (dari WirePlumber) — sama seperti versi Arch.
