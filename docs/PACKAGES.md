# Paket — Void Linux

Semua paket di bawah ini tersedia di repo resmi Void (`main`/`multilib`), nama persis seperti di index repo — termasuk yang kapital (`Waybar`, `Thunar`) dan yang beda nama dari Arch (`mangowc`, `fish-shell`).

## Urutan setup yang disarankan

Cara paling gampang: jalankan installer satu perintah — dia yang pasang paket, service runit, dotfiles, dan build app Rust:

```bash
curl -fsSL https://raw.githubusercontent.com/rwetyu912-stack/mango-dotfiles-void/main/install.sh | bash
```

Atau manual:

1. `sudo xbps-install -Syu` lalu pasang paket di bawah.
2. Aktifkan service runit: `seatd`, `dbus`, `sddm` + masuk group `seat,video,audio`, lalu reboot.
3. `git clone ... && ./install.sh` — ini juga memasang `mango.desktop` ke `/usr/share/wayland-sessions/`, membuat symlink `~/wallpaper/current.png`, dan build app Rust di `apps/` (`cargo build --release --locked`).
4. Login di SDDM, pilih session **MangoWC**.
5. Cek: `pgrep -a 'waybar|mako|swaybg|pipewire|wireplumber'` dan `wpctl status`.

Kalau `sudo -n` tidak tersedia waktu install, pasang session manual:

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

> **Wajib:** `mesa` + `mesa-dri` + `libgbm` dibutuhkan wlroots/scenefx buat EGL/GBM.
> Tanpa ini MangoWC gagal dengan `EGL_EXT_platform_base not supported` / `Failed to create EGL context` / `couldn't create renderer`.
> `linux-firmware` perlu untuk GPU AMD (Oland/Radeon), `xorg-server-xwayland` untuk app X11 di Wayland.

## Dependency build app Rust (Void)

```bash
sudo xbps-install -Sy base-devel rust cargo pkg-config gcc \
    gtk4-devel libxkbcommon-devel wayland-devel wayland-protocols \
    librsvg-devel cairo-devel pango-devel vulkan-loader mesa
```

Installernya otomatis menambahkan paket ini kalau belum ada. Di Arch padanannya: `base-devel rust pkgconf gtk4 libxkbcommon wayland wayland-protocols librsvg cairo pango libx11 libxcursor libxi libxrandr libxinerama vulkan-icd-loader mesa`.

Di Void glibc x86_64, installer default memakai binary prebuilt (`prebuilt/ryu-apps-void-glibc-x86_64.tar.gz`) sehingga Rust/cargo + deps `-devel` di atas nggak perlu diunduh; runtime yang diperlukan (`gtk4`, `librsvg`) tetap dipasang. Di Void musl atau kalau `--from-source`, dependency build di atas dipasang dan app dikompilasi dari `apps/`.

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
