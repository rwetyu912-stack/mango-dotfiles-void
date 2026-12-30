# RyuCat

Theme pack buat [ryufetch](../ryufetch) — port dari [FastCat](https://github.com/m3tozz/FastCat) (FastFetch Theme Pack) dengan config TOML + logo ASCII/PNG.

Isinya **73 theme** hasil konversi otomatis dari FastCat:

- **Small Themes**: 21 theme (ringkas, cocok buat terminal kecil)
- **Large Themes**: 35 theme (ASCII art gede + section custom)
- **Visuals Themes**: 17 theme (logo PNG, tampil pakai Kitty graphics protocol di ryuway/kitty/wezterm/ghostty; di terminal lain ryufetch nampilin placeholder teks)

## Fitur

- Menu interaktif mirip FastCat: pilih nomor theme, preview, search, random, color/accent, balik ke default
- Apply theme otomatis backup config lama dulu ke `~/.local/share/ryucat/backups/`
- Logo custom tiap theme disimpan ke `~/.config/ryufetch/logos/ryucat-<kategori>-<nama>.txt` (ASCII) atau `.png` (Visuals), nggak nimpa logo custom lain
- Logo PNG Visuals dibatasi maks 1024px sisi waktu konversi biar ringan dan lolos limit memori ryufetch/ryuway; ukuran tampilan (`width`/`height` sel) ikut config FastCat
- Logo selalu di-map ke logo yang cocok: logo file FastCat → custom logo, logo bawaan → nama ryufetch, `"type": "small"` → varian `*_small` distro, theme tanpa logo → fallback minimal (`Linux_small` / `Tux`), nggak ada lagi yang nyangkut di `auto`
- Warna FastCat dipertahankan detail: warna key per-modul, warna value/output (`bar`/custom), warna title terpisah (user/`@`/host), warna logo, `constants` (`{$1}`), dan placeholder `{#...}`/ANSI
- Override warna/accent buat ricing lewat flag `--accent`/`--color` dkk atau env `RYUCAT_ACCENT`, juga menu `[C]` di kategori
- Bisa dipakai non-interaktif buat scripting (`--apply`, `--preview`, `--list`); `--preview` nggak nunggu tombol dan nggak emit `clear` kalau stdout bukan TTY
- Theme asli tetap ditaruh di repo, jadi aman buat reinstall/update

## Install

```fish
cd ~/Projects/ryucat
bash install.sh
```

Yang dipasang:

- `~/.local/bin/ryucat` (launcher)
- `~/.local/share/ryucat/themes/` (73 theme: 56 ASCII + 17 PNG Visuals)
- `~/.local/share/ryucat/backup.sh`

Pastikan `ryufetch` sudah ada di PATH. Kalau `~/.local/bin` belum masuk PATH di fish:

```fish
fish_add_path ~/.local/bin
```

Uninstall:

```fish
bash ~/Projects/ryucat/install.sh --uninstall
```

Uninstall bersihin launcher, themes, `backup.sh`, dan `LICENSE`; backup config tetap disimpan di `~/.local/share/ryucat/backups/`.

## Pemakaian

```fish
ryucat                        # buka menu interaktif
ryucat --list                 # daftar semua theme
ryucat --apply large/Anchor   # langsung apply theme
ryucat --preview small/Arch   # preview tanpa ngubah config
ryucat --preview visuals/Dragon  # preview theme logo PNG
ryucat --preview visuals/Dragon --logo-protocol kitty
ryucat --apply visuals/hyprland --logo-width 36 --logo-height 18
ryucat --backup               # backup config ryufetch sekarang
ryucat --default              # balik ke default bawaan ryufetch (config dihapus, backup dulu)
ryucat --about
ryucat --help
```

`--apply` / `--preview` juga terima `Small-Themes/Arch`, `large/Anchor`, `Visuals-Themes/Dragon`, atau nama theme aja (misal `Anchor`, dicari di small, large, lalu visuals).

Override warna tanpa ngedit TOML:

```fish
ryucat --apply large/Anchor --accent '#ff79c6'
ryucat --preview small/Blocks --accent 38;5;210
ryucat --apply large/Casual --key-color bright_magenta --value-color bright_white
ryucat --apply large/Anchor --logo-color blue --title-color cyan
set -x RYUCAT_ACCENT '#89b4fa' && ryucat --apply large/Groups
```

Format warna yang didukung: nama ANSI (`red`, `bright_cyan`), 256-color (`38;5;210`), truecolor (`38;2;R;G;B`), atau hex (`#RRGGBB`). Flag warna bisa digabung dengan `--apply`, `--preview`, atau `--default`. `--accent`/`--color` ngubah key, title, separator, dan semua key modul; flag lain override bagian masing-masing. Flag warna dan `--logo-protocol/--logo-width/--logo-height` divalidasi sebelum theme diterapkan; override CLI/menu `[C]`/`[T]` cuma berlaku buat sesi itu (config hasil `--apply` tetap nyimpen nilai asli theme).

## Menu interaktif

Menu utama:

- `[01]` Small Themes
- `[02]` Large Themes
- `[03]` Visuals Themes (logo PNG)
- `[A]` About, `[B]` Backup, `[L]` List, `[X]` Exit

Di dalam kategori:

- Ketik nomor theme buat apply
- `[P]` Preview loop (ketik nomor, `Q` balik)
- `[S]` Search nama theme
- `[R]` Random theme
- `[C]` Warna/Accent (override accent buat preview/apply di sesi itu)
- `[T]` Protokol logo PNG (auto / kitty / off, mirip prompt protokol di FastCat Visuals)
- `[D]` Default theme (balik ke default ryufetch)
- `[00]` balik ke menu utama
- `[X]` keluar

Apply theme otomatis:

1. Backup `~/.config/ryufetch/` ke `~/.local/share/ryucat/backups/Backup-YYYY-MM-DD-HHMMSS/`
2. Copy `config.toml` theme ke `~/.config/ryufetch/config.toml`
3. Copy `logo.txt` / `logo.png` (kalau ada) ke `~/.config/ryufetch/logos/ryucat-<slug>.txt` / `.png`
4. Jalanin `ryufetch`

## Struktur

```text
ryucat/
├── install.sh              # installer launcher + themes
├── ryucat.sh               # main script / menu interaktif
├── backup.sh               # backup manual config ryufetch
├── tools/
│   └── convert_fastcat.py  # converter JSONC FastCat -> TOML ryufetch
├── themes/
│   ├── small/<Theme>/config.toml (+ logo.txt)
│   ├── large/<Theme>/config.toml (+ logo.txt)
│   └── visuals/<Theme>/config.toml (+ logo.png)
├── LICENSE                 # MIT (FastCat, Metin Zühre)
└── README.md
```

## Regenerate themes

Kalau mau convert ulang dari repo FastCat lokal:

```fish
git clone --depth 1 https://github.com/m3tozz/FastCat.git /tmp/FastCat
cd ~/Projects/ryucat
python3 tools/convert_fastcat.py /tmp/FastCat themes ~/.local/bin/ryufetch
```

Konverter mapping:

- `config.jsonc` FastCat → `config.toml` ryufetch (modul, `[keys]`, separator, padding logo); urutan & modul duplikat dipertahankan
- Warna: `keyColor`/`keycolor` + ANSI/placeholder di key → `[colors.modules]`, `outputColor`/`valueColor` → `[colors.values]`, `display.color`/`display.key.color` → fallback `[colors]`, warna title (termasuk ANSI inline) → `title_user`/`title_at`/`title_host`, warna logo → `logo`
- `display.key.width` → `[display] key_width` (nilai `0` di FastCat berarti tanpa alignment, dipetakan ke `1` biar `ryufetch` nggak auto-align), `display.key.type` → `key_type`; separator dibersihin dari ANSI dan warnanya dipetakan ke `[colors] separator`
- Title: format standar `user@host` tetap jadi modul `title`; format berdekorasi/ber-key (emoji, wrapper, `{1}`/`{2}`/`{6}{7}{8}`, `user-name-colored`) jadi `[[custom]]` value pakai placeholder `{user}`/`{host}` supaya teks & key-nya nggak hilang
- Format datetime FastCat (`{1}-{3}-{11}`, `{year}`, dst) dipetakan ke strftime `[datetime] format`
- Modul `disk` dengan `{days}`/key `OS Age` → `[[custom]]` command hitung umur root filesystem; modul `gpu` format driver (`{3}`/`{driver}`) → `[[custom]]` command baca driver dari `/sys/class/drm/card*/device/uevent`
- Logo ASCII (`ascii.txt`, `anchor.txt`, dll) → `logo.txt` + `logo = "ryucat-<kategori>-<slug>"`
- Logo PNG (`.png`/`.icon` yang isinya PNG) → `logo.png` + `[logo] source = "ryucat-<kategori>-<slug>"`, `width`/`height` sel dari config FastCat; gambar > 1024px di-resize pakai ImageMagick kalau tersedia
- Logo bawaan fastfetch (`arch_small`, `linux`, dll) → dicocokkan ke nama/alias logo ryufetch
- `"logo": {"type": "small"}` → `logo = "small"` (auto pilih varian `*_small` distro), theme tanpa logo → `Linux_small` (small) / `Tux` (large)
- Modul `custom`/`command` FastCat → `[[custom]]` + referensi `custom0`, `custom1`, ... di `modules`
- `display.constants` (`{$1}`, dst) di-expand, ANSI escape/`{#...}` dibersihin, `{icon}` di key dipertahankan biar diganti ikon modul pas render; warna dari ANSI/placeholder dipakai sebagai warna modul
- Label teks di key (mis. `Chassis`, `OS`, `GPU Driver`) dibuang supaya key cuma nampilin ikon/emoji; kalau key aslinya cuma teks pakai `{icon}`, indentasi + border box dipertahankan biar layout tetap rapi
- `colors` symbol (`circle`/`diamond`/`star`/`block`) + padding kiri/kanan ikut dipetakan ke `[display]`, key `colors` dipakai jadi label palette

Limitasi yang belum bisa direpresentasikan 1:1 di `ryufetch` (didokumentasikan, bukan bug konversi):

- Opsi format `display.bar`/`percent`/`brightColor`, `display.key.paddingLeft` (`DeadPool`), dan `separator.string` custom selain `─` (`Genhode`) diabaikan
- Format nilai modul FastCat yang spesifik (mis. `cpu {1} ({3})`, `host {5} {1}`, `memory {1} / {2}` di `Pentagram`/`Zenith-Hum`/`fluid_nature` dll) belum dipetakan; `ryufetch` nampilin format bawaannya
- `[[custom]]` title berdekorasi cuma bawa satu warna value (warna terpisah user/`@`/host cuma pas format standar `title`)
- `disk` duplikat dengan mount beda (`Casual` `/home`) dan `os` duplikat (`Rei_Ayanami` format `{2}`) tetap ditampilkan, tapi berbagi mount/key yang sama karena `ryufetch` cuma punya satu global `[disk] mount` dan satu key per nama modul
- Opsi modul FastCat `temp`, `percent`, `hideType`, `ignoreMissing`, `compact`, `compactType`, `timeout`, `showPeCoreCount` belum dipetakan
- Spasi leading/trailing di `key`/`value` `[[custom]]` dipertahankan buat layout border, tapi output command `[[custom]]` tetap di-trim

## Kredit & Lisensi

- Theme & ide awal: [FastCat](https://github.com/m3tozz/FastCat) by Metin Zühre (m3tozz), MIT License
- Port & script: RyuCat untuk [ryufetch](../ryufetch)
- Lisensi: MIT (lihat `LICENSE`)
