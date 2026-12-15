# Sync theme — satu wallpaper, semua ikut berubah

Ganti wallpaper **dan** tema sekaligus:

```bash
set-wallpaper ~/wallpaper/nama.png
```

## Cara kerjanya (manual tapi akurat)

1. Script mengambil 8 warna dominan dari gambar pakai histogram ImageMagick.
2. Warna dipetakan per peran: `bg`, `text`, `accent`, `net`, `mem`, `clock`,
   `sep`, `empty`, `urgent`, `hover` (`hover` = 25% aksen di atas bg).
3. Slot teks (termasuk ANSI terminal) diterangkan sampai kontrasnya
   ≥ 4.5:1 terhadap bg — jadi tes/fastfetch tetap terbaca, bukan samar.
4. Palet disimpan ke `~/.config/mango-theme/palette.conf` supaya script
   idempoten (ganti warna lama → baru, aman dijalankan ulang).

Bukan auto-detect asal: urutan warna ditentukan dari histogram asli gambar,
bukan tebakan.

## Yang ikut tersinkron

| Target | File | Catatan |
|---|---|---|
| Wallpaper | `swaybg.service` | `-m fill`, restart otomatis |
| Waybar | `waybar/style.css` | termasuk background `rgba()` jendela bar |
| Fuzzel | `fuzzel.ini` | format `RRGGBBAA` |
| MangoWC | `mango/config.conf` | `border_color`, `focus_color`, `urgent_color` |
| Foot | `foot/orange-colors.ini` | `alpha=0.92` (transparan tipis + blur compositor) + palet ANSI terbaca |
| Mako | `mako/config` | bg/teks/border |
| GTK3 | `gtk-3.0/orange-colors.css` | `@define-color` per peran |
| GTK4 | `gtk-4.0/gtk.css` | `@define-color` per peran |
| Fish | `fish/colors.fish` | di-generate, di-source `config.fish` |
| Swaylock | `swaylock/config` | di-generate dari palet |
| Folder Papirus | `papirus-orange` | warna `bluegrey` (user-local, tanpa sudo) |

Catatan:

- Fasilitas yang sedang berjalan (Waybar/Mako) di-restart otomatis. Foot &
  fish yang sedang terbuka perlu dibuka ulang / sesi baru supaya warna
  barunya kelihatan.
- Setelah `install.sh` di mesin baru, jalankan `set-wallpaper` sekali
  dengan wallpaper pilihanmu supaya semua warna cocok paletnya.

## Contoh palet saat ini (`hujan.png`)

| Peran | Hex |
|---|---|
| Background | `#05142A` |
| Teks utama | `#E7DAAC` |
| Aksen, workspace, host | `#648D94` |
| Network / CPU | `#4F7A85` |
| Notif / RAM | `#51666C` |
| Clock | `#2A5367` |
| Separator | `#142F4A` |
| Workspace kosong | `#A2AC97` |

Slot ANSI terminal yang gelap (`net`/`mem`) diterangkan ke arah teks
(`#75928F`, `#8A9284`) khusus untuk foot & fish supaya fastfetch dan
prompt tetap terbaca jelas di atas bg.
