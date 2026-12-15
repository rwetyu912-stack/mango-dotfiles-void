# Paket — Void Linux

Semua paket di bawah ini tersedia di repo resmi Void (`main`/`multilib`), nama persis seperti di index repo — termasuk yang kapital (`Waybar`, `Thunar`) dan yang beda nama dari Arch (`mangowc`, `fish-shell`).

```bash
sudo xbps-install -Syu
sudo xbps-install mangowc Waybar mako swaybg foot fuzzel fish-shell bash \
    seatd dbus elogind sddm grim slurp wl-clipboard ImageMagick fastfetch \
    wireplumber pipewire swaylock papirus-icon-theme papirus-folders \
    xdg-desktop-portal-wlr wf-recorder cliphist micro sudo rofimoji \
    nerd-fonts Thunar qt6ct firefox-esr libnotify brightnessctl \
    NetworkManager polkit xdg-user-dirs
```

## Peran tiap paket

| Paket | Untuk |
|---|---|
| `mangowc` | Compositor (0.19.15, XWayland aktif) |
| `Waybar` | Status bar 24px |
| `mako` (+ `libnotify`) | Daemon notifikasi + `notify-send` |
| `swaybg` | Wallpaper |
| `foot` | Terminal |
| `fuzzel` | Launcher (juga selector emoji via `rofimoji`) |
| `fish-shell`, `bash` | Shell interaktif; `bash` untuk semua script di `bin/` |
| `seatd` | Seat management Wayland tanpa logind penuh |
| `elogind` | `loginctl` untuk power menu |
| `dbus`, `polkit` | Portal, Thunar/GVFS, mount prompt |
| `sddm` | Display manager (session MangoWC) |
| `grim`, `slurp`, `wl-clipboard` | Screenshot + clipboard (`bin/shot`) |
| `ImageMagick` | Ekstraksi palet di `bin/set-wallpaper` |
| `fastfetch` | Info sistem terminal |
| `pipewire`, `wireplumber` | Audio (`bin/vol-osd` pakai `wpctl`) |
| `swaylock` | Lockscreen |
| `papirus-icon-theme`, `papirus-folders` | Ikon + pewarnaan folder (`bin/papirus-orange`) |
| `xdg-desktop-portal-wlr` | Screen sharing / portal Wayland |
| `wf-recorder` | Perekaman layar (`bin/rec-toggle`) |
| `cliphist` | Riwayat clipboard (opsional) |
| `micro` | Editor catatan (bind `SUPER+n`) |
| `sudo` | `bin/sddm-sync`, `bin/setup-qylock`, fallback power menu |
| `rofimoji` | Emoji picker (`SUPER+.`) |
| `nerd-fonts` | JetBrainsMono Nerd Font dkk. |
| `Thunar` | File manager |
| `qt6ct` | Tema Qt |
| `firefox-esr` | Browser bawaan Void (LibreWolf tidak dipaketkan — pasang manual bila mau) |
| `brightnessctl` | Kecerahan layar |
| `NetworkManager` | Widget network Waybar |
| `xdg-user-dirs` | Folder XDG (Pictures/dll.) |

## Yang tidak ada padanannya di Void

- **LibreWolf** — tidak di repo resmi. Pakai `firefox-esr` atau tarball manual dari situs LibreWolf.
- **`doas`** — diganti `opendoas` bila mau jadi sudo alternative.
- **`zzz`** — suspend lewat `loginctl` (elogind) atau `zzzy` (`sudo zzzy`), sudah ditangani `bin/powermenu`.
