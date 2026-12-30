# ryufetch

System info fetch tool cepat untuk Linux, ditulis pakai **Rust**. Ini rewrite total dari `rushfetch` dengan tampilan, modul, dan CLI yang sebisa mungkin mirip `fastfetch`, tapi config-nya pakai **TOML**.

## Fitur

- Layout ala fastfetch: logo ASCII/PNG di kiri, info di kanan, padding & alignment rapi; logo dan blok info otomatis disejajarkan tengah secara vertikal kalau tingginya beda
- Logo PNG lewat Kitty graphics protocol (ryuway, kitty, wezterm, ghostty) + fallback placeholder teks otomatis di terminal lain; ukuran sel bisa diatur via `[logo]` (`width`/`height`) atau CLI `--logo-width`/`--logo-height`/`--logo-protocol`
- Warna ANSI otomatis (aktif di TTY, mati saat output di-pipe), persen berwarna hijau/kuning/merah
- Warna fleksibel buat ricing: global `[colors]` (`key`, `title`, `logo`, `output`, `separator`), warna title terpisah (`title_user`/`title_at`/`title_host`), warna per-modul lewat `[colors.modules]` / `[colors.values]` (termasuk `custom0`, `custom1`, ...), plus override cepat via CLI `--accent`, `--key-color`, `--value-color`, `--title-color`, `--separator-color`, `--logo-color` (nama ANSI, `38;5;N`, `38;2;R;G;B`, atau hex `#RRGGBB`)
- 543 logo bawaan (dikurasi dari logo built-in fastfetch, lengkap dengan alias, urut abjad): mulai dari `Adélie`, `Alpine`, `Arch`, `CachyOS`, `Debian`, `Deepin`, `EndeavourOS`, `Fedora`, `Garuda`, `Gentoo`, `MX`, `NixOS`, `openSUSE`, `Parrot`, `Slackware`, `Solus`, `Ubuntu`, `Void`, `Zorin`, dll — cek semua lewat `ryufetch --list-logos`
- Logo custom dari file ASCII/PNG, folder logo custom (`~/.config/ryufetch/logos`, `~/.local/share/ryufetch/logos`, `/usr/local/share/ryufetch/logos`, `/usr/share/ryufetch/logos`), atau auto pakai `~/.config/ryufetch/logo.txt`
- Auto logo nyocokin ID/alias distro ke logo bawaan yang tersedia
- 76 modul: `title`, `separator`, `os`, `host`, `bios`, `bootmgr`, `board`, `chassis`, `kernel`, `initsystem`, `uptime`, `loadavg`, `processes`, `packages`, `shell`, `editor`, `display`, `brightness`, `monitor`, `lm`, `de`, `wm`, `wmtheme`, `theme`, `icons`, `font`, `cursor`, `wallpaper`, `terminal`, `terminalfont`, `terminalsize`, `terminaltheme`, `cpu`, `cpucache`, `cpuusage`, `gpu`, `top`, `codec`, `memory`, `physicalmemory`, `swap`, `disk`, `btrfs`, `zpool`, `battery`, `poweradapter`, `powerprofile`, `player`, `media`, `publicip`, `localip`, `dns`, `wifi`, `datetime`, `locale`, `vulkan`, `opencl`, `users`, `bluetooth`, `bluetoothradio`, `sound`, `camera`, `gamepad`, `mouse`, `keyboard`, `npu`, `weather`, `netio`, `diskio`, `physicaldisk`, `tpm`, `version`, `user`, `custom`, `break`, `colors` — detailnya cek `ryufetch --list-modules`
- Config TOML di `~/.config/ryufetch/config.toml` (atau `-c <path>`), default module & struktur mirip fastfetch
- CLI mirip fastfetch: `-s`, `-l`, `--pipe`, `--key-type`, `--json`, `--gen-config`, `--check`, `--list-modules`, `--list-logos`, `--print-logos`, dll
- Deteksi sistem langsung baca `/proc`, `/sys`, DMI/EDID, PCI, dan GTK settings; subprocess cuma dipakai kalau perlu (versi shell, `playerctl` buat player/media, `curl` buat publicip/weather, dan command custom)
- Ekosistem lengkap: installer/uninstaller, shell completion fish/bash/zsh, man page, doctor (`--check`), dan `PKGBUILD` Arch
- Build release LTO fat, strip, binary kecil

## Pemakaian

```fish
ryufetch                          # tampilan default (config aktif)
ryufetch -c none                  # pakai default bawaan tanpa config
ryufetch -l Tux                   # logo Tux
ryufetch -l Arch_small --no-logo  # sembunyiin logo
ryufetch --logo ~/logo.txt        # logo dari file ASCII
ryufetch --logo ~/logo.png --logo-width 24 --logo-height 12
ryufetch -s title:os:kernel:cpu:memory
ryufetch --key-type both          # nerd font icon + label
ryufetch --accent '#ff79c6'       # ganti accent key/title/separator sekali jalan
ryufetch --key-color 38;5;210 --value-color 39
ryufetch --pipe                   # tanpa warna
ryufetch -j                       # output JSON
ryufetch --gen-config             # generate config default
ryufetch --gen-config ~/ryu.toml
ryufetch --check                  # cek config, modul, logo, warna
ryufetch --list-modules
ryufetch --list-logos
ryufetch --print-structure
```

## Config TOML

Lokasi pencarian config:

1. `$XDG_CONFIG_HOME/ryufetch/config.toml` (default `~/.config/ryufetch/config.toml`)
2. `/etc/ryufetch/config.toml`
3. `--config none` / `-c none` = pakai default bawaan tanpa baca file

### Generator interaktif (`--gen-config`)

Jalankan `ryufetch --gen-config` (atau `ryufetch --gen-config ~/ryu.toml`) di terminal buat buka TUI generator config yang simpel dan tertata buat pemula:

- Bagian `1. Logo`: pilih `auto` (ikut logo distro) atau `none` (tanpa logo)
- Bagian `2. Gaya config`: `ringkas` (cuma daftar modul + logo) atau `lengkap` (semua opsi + komentar)
- Bagian `3. Modul`: centang/lepas semua modul yang mau ditampilkan, ada counter terpilih dan scroll otomatis
- Bagian bawah nampilin bantuan konteks sesuai posisi kursor, ringkasan pilihan, dan status

Kontrol: `Tab` / panah / `hjkl` buat pindah bagian, `1`-`3` lompat langsung ke bagian, `Spasi` buat ubah pilihan/centang modul, `a` pilih semua modul, `u` kosongkan semua, `PageUp`/`PageDown` scroll cepat, `s`/`Enter` simpan, `q`/`Esc` batal. Kalau file tujuan sudah ada, tekan `s`/`Enter` sekali lagi buat overwrite. Di non-TTY (pipe/script), `--gen-config` otomatis nulis template lengkap tanpa TUI.

Contoh lengkap (semua opsional, `ryufetch --gen-config` nulis template lengkap):

```toml
modules = [
  "title", "separator", "os", "host", "kernel", "uptime", "packages", "shell",
  "display", "de", "wm", "wmtheme", "theme", "icons", "font", "cursor",
  "terminal", "terminalfont", "cpu", "gpu", "memory", "swap", "disk",
  "localip", "battery", "poweradapter", "locale", "break", "colors",
]
logo = "Arch_small"   # "auto" | "none" | nama logo bawaan | path file ASCII/PNG | nama di folder logos

# Alternatif buat logo PNG (ukuran dalam sel terminal, opsional):
# [logo]
# source = "~/logo.png"
# width = 24
# height = 12

[logo_padding]
top = 0
left = 0
right = 4
bottom = 0

[display]
separator = ": "
key_type = "string"   # string | icon | both
key_width = 0         # 0 = otomatis
color = "auto"        # auto | true | false
bright = true
pipe = false          # true = matikan warna
# logo_protocol = "auto"  # auto | kitty | off (off = placeholder teks)
# colors_symbol = "block"  # block | circle | diamond | star | square | triangle
# colors_padding_left = 0
# colors_padding_right = 0

[colors]
key = "cyan"
title = "cyan"
# title_user = "red"  # opsional: pecah warna user / "@" / host
# title_at = "yellow"
# title_host = "blue"
# logo = "blue"       # kosong = warna bawaan logo
# output = ""
# separator = ""

# Warna per-modul (override key/value buat modul tertentu):
[colors.modules]
os = "38;5;210"
kernel = { key = "38;5;84", value = "bright_white" }

[colors.values]
cpu = "38;5;75"

[keys]
os = "OS"
kernel = "Krn"
wm = "WM"
terminal = "Trm"
cpu = "CPU"
gpu = "GPU"
memory = "RAM"

[disk]
mount = "/"

[datetime]
format = "%Y-%m-%d %H:%M:%S"

# Custom module (tambah "custom" di modules buat nampilin):
[[custom]]
key = "Arch?"
value = "BTW I use Arch"

[[custom]]
key = "Kernel Cmd"
command = "uname -r"
```

Key modul juga bisa pakai placeholder `{icon}` (diganti ikon modul, misal `os = "{icon} OS"`). Custom module juga mendukung placeholder `{user}`, `{host}`, `{distro}`, `{kernel}`, `{uptime}`, `{shell}`. Kalau `value` diawali `$`, sisanya dijalankan sebagai shell command (kompatibel sama perilaku `rushfetch` lama). Buat nampilin satu entri custom di posisi tertentu, pakai `custom0`, `custom1`, ... di `modules` (tanpa angka = semua entri custom).

Logo custom bisa ditaruh sebagai file ASCII (`.txt`) atau PNG (`.png`) di `~/.config/ryufetch/logos/`, `~/.local/share/ryufetch/logos/`, `/usr/local/share/ryufetch/logos/`, atau `/usr/share/ryufetch/logos/`. Logo PNG otomatis memakai Kitty graphics protocol di terminal yang mendukung (`RYUWAY_GRAPHICS=kitty`, `TERM_PROGRAM` kitty/wezterm/ghostty/ryuway, dll); kalau tidak didukung atau saat `--pipe`/output di-pipe, logo PNG diganti placeholder teks biar layout tetap rapi. Ukuran logo PNG diatur lewat `[logo]` (`width`/`height` dalam sel) atau `--logo-width`, `--logo-height`, `--logo-protocol auto|kitty|off`. Semua logo (bawaan + custom + alias) muncul di `ryufetch --list-logos`; `--print-logos` nge-print ASCII art-nya (logo PNG ditampilkan info ukurannya).

Nilai `logo = "small"` (atau `auto_small`) bakal milih varian `*_small` dari logo distro yang terdeteksi (fallback `Linux_small`). `logo = "auto"` tetap nyocokin logo distro penuh.

## Build & Install

```fish
cd ~/Projects/ryufetch
cargo test --offline
cargo build --release --offline
install -Dm755 target/release/ryufetch ~/.local/bin/ryufetch
```

Atau pakai installer ekosistem (build + binary + completion + man page sekaligus):

```fish
./scripts/install.sh                          # user (~/.local), build dulu
./scripts/install.sh --no-build               # pakai binary yang sudah dibuild
./scripts/install.sh --no-build --with-config # sekalian tulis config kalau belum ada
sudo ./scripts/install.sh --system --no-build # system-wide (/usr/local)
```

Yang di-install oleh `scripts/install.sh`:

- binary → `~/.local/bin/ryufetch` (atau `<prefix>/bin`)
- completion fish → `${XDG_CONFIG_HOME:-~/.config}/fish/completions/ryufetch.fish`
- completion bash → `${XDG_DATA_HOME:-~/.local/share}/bash-completion/completions/ryufetch`
- completion zsh → `${XDG_DATA_HOME:-~/.local/share}/zsh/site-functions/_ryufetch`
- man page → `${XDG_DATA_HOME:-~/.local/share}/man/man1/ryufetch.1` (lihat `man ryufetch`)

Uninstall:

```fish
./scripts/uninstall.sh                        # hapus binary + completion + man page
./scripts/uninstall.sh --purge                # hapus juga config + logo custom (minta konfirmasi)
sudo ./scripts/uninstall.sh --system          # versi system-wide
```

## Doctor (`--check`)

Cek cepat apakah config aktif sehat:

```fish
ryufetch --check
```

Outputnya ngecek path config yang dipakai, jumlah modul valid/tidak dikenal, validitas semua warna (`[colors]`, `[colors.modules]`, `[colors.values]`), hasil resolve logo, dan jumlah custom entry. Exit code `0` kalau aman, `1` kalau ada masalah — cocok buat hook shell atau CI.

## Packaging Arch

`scripts/package.sh` bikin tarball source bersih ke `dist/`, lalu `PKGBUILD` di `packaging/` siap dipakai `makepkg`:

```fish
./scripts/package.sh
cp dist/ryufetch-1.0.0.tar.gz packaging/
cd packaging
makepkg -si
```

## Struktur

- `src/main.rs` — entry point, orkestrasi, doctor (`--check`)
- `src/cli.rs` — parser CLI, help, list/print
- `src/config.rs` — config TOML + default + render config pilihan
- `src/genconfig.rs` — TUI generator config interaktif (`--gen-config`)
- `src/facts.rs` — fakta dasar OS/user/host/kernel/uptime, deteksi WM/DE/terminal
- `src/modules.rs` — deteksi semua modul + custom
- `src/logo.rs`, `src/logos.rs` — resolver logo + logo bawaan
- `src/extra_logos.rs` — 507 logo distro tambahan hasil kurasi dari fastfetch
- `src/render.rs` — layout, warna ANSI, JSON, render logo PNG
- `src/graphics.rs` — deteksi protocol grafis + escape sequence Kitty graphics
- `completions/` — completion fish (`ryufetch.fish`), bash (`ryufetch.bash`), zsh (`_ryufetch`)
- `man/ryufetch.1` — manual page roff
- `scripts/` — `install.sh`, `uninstall.sh`, `package.sh`
- `packaging/PKGBUILD` — paket Arch Linux
