# RyuWay

Terminal emulator Wayland-only yang ringan buat Linux, ditulis pakai Rust. Rewrite dari ryuterm dengan fokus hemat RAM: tanpa X11, font di-mmap, parser TOML mini tanpa dependency eksternal, dan buffer `wl_shm` dipakai ulang.

## Build

```fish
cargo build --release --offline
```

Binary: `target/release/ryuway` (~1.1 MB).

## Jalanin

```fish
ryuway                    # Wayland-only (wajib WAYLAND_DISPLAY / WAYLAND_SOCKET)
ryuway -e fish            # jalanin command tertentu
ryuway -e sh -c "echo hi"
ryuway --cwd /tmp --title "Dev" -e fish
ryuway --init-config      # bikin contoh config
ryuway --help
ryuway --version
```

X11 nggak didukung (flag `--x11` bakal error).

## Ekosistem ala kitty

- **Shell integration** (OSC 7 cwd, OSC 133 prompt marks, judul dinamis):
  ```fish
  ryuway --install-shell-integration fish    # atau bash / zsh (auto-detect dari $SHELL)
  ryuway --shell-integration fish            # cetak script ke stdout
  ```
  `Ctrl+Shift+Up` / `Ctrl+Shift+Down` lompat ke prompt sebelumnya/berikutnya, plus `cwd` kerapihan di `ryuwayctl info`.
- **Remote control** lewat Unix socket (`$XDG_RUNTIME_DIR/ryuway/ryuway-<pid>.sock`, symlink `ryuway.sock`; `RYUWAY_SOCKET` buat override):
  ```fish
  ryuwayctl list
  ryuwayctl info
  ryuwayctl set-title "Build"
  ryuwayctl send-text "ls -la" --enter
  ryuwayctl send-key ctrl-c
  ryuwayctl reload-config
  ryuwayctl zoom in               # in | out | reset
  ryuwayctl scroll-prompt up      # up | down
  ryuwayctl new-window --cwd /tmp --title "Log" -e fish
  ryuwayctl close
  ```
  Semua command juga bisa lewat `ryuway ctl ...` atau `ryuway @ ...`; `ryuwayctl` cuma symlink/multicall ke binary yang sama. Pilih instance tertentu pakai `--socket PATH` atau `--pid PID`.
- **Notifikasi desktop**: OSC 9 (`ESC ] 9 ; text`) dan OSC 99 (kitty notification protocol, chunked + base64) diteruskan ke `notify-send` (app `ryuway`). Bisa dimatikan lewat `notifications = false` di config. Helper:
  ```fish
  ryuway +kitten notify --title "Build" --body "Selesai"
  ```
- **Clipboard helper**: `ryuway +kitten clipboard "teks"` (OSC 52; `-p` untuk primary, stdin kalau tanpa argumen).
- **Gambar (Kitty graphics protocol)**: APC `ESC _ G ... ESC \` didukung buat nampilin gambar di terminal:
  ```fish
  chafa -f kitty --size 40x20 ~/foto.png
  # atau dari program apa pun yang emit APC G (a=T / a=t / a=p / a=d / a=q)
  ```
  Format raw RGB/RGBA (`f=24`/`f=32`), PNG (`f=100`), kompresi zlib (`o=z`), transfer chunked (`m=1`), media direct/file/temp (`t=d/f/t`), placement `c`/`r`/`x`/`y`/`z`/`p`, cursor policy `C=1` (default menggeser kursor setelah gambar), dan hapus gambar/placement (`a=d`). Gambar disimpan dengan batas memori (maks 64 MB / 128 gambar), placement ikut scrollback dan otomatis dibersihkan saat keluar alt screen/reset. Env `RYUWAY_GRAPHICS=kitty` diekspor ke child process. Belum ada decode sixel atau iTerm2 inline image.
- **Tema**: `ryuway --list-themes`, `ryuway --set-theme tokyo-night` (ditulis ke config, lalu reload), `ryuway --theme nord` (override sekali jalan), `RYUWAY_THEME=dracula`, atau `ryuway +kitten themes set gruvbox-dark`. Tersedia 18 tema: `default`, `catppuccin-latte/frappe/macchiato/mocha`, `dracula`, `nord`, `gruvbox-dark/light`, `tokyo-night`, `solarized-dark`, `one-dark`, `rose-pine`, `rose-pine-moon`, `everforest`, `kanagawa`, `monokai`, `github-light`.
- **Session file** ala kitty:
  ```fish
  ryuway --session dev.session
  ```
  Format per baris: `new_window` / `new_tab`, `title TEXT`, `cwd DIR`, `launch cmd args...` (baris `layout` dll diabaikan). `--session -` baca dari stdin.
- **Desktop entry**: `ryuway --install-desktop` regenerasi `~/.local/share/applications/ryuway.desktop` (ada action New Window).

## Config

- Lokasi utama: `~/.config/ryuway/config.toml` (atau `$XDG_CONFIG_HOME/ryuway/config.toml`).
- Fallback: `~/.config/ryuway/config`.
- Kalau config RyuWay belum ada, otomatis baca config lama `~/.config/ryuterm/config.toml` (lalu `~/.config/ryuterm/config`) biar setting lama langsung kebawa.
- Override path: `RYUWAY_CONFIG=/path/config.toml`.
- Override skala: `RYUWAY_SCALE=1.5`.
- Format tetap kompatibel dengan config ryuterm (TOML sederhana, komentar `#`, string, angka, boolean, array string).

## Fitur

- Wayland native: `xdg-shell` + `wl_shm` software rendering (tanpa GPU/EGL), keyboard via xkbcommon + keymap dari compositor, cursor shape (`wp_cursor_shape_v1`), `wp_fractional_scale_v1` + `wp_viewporter`, key repeat native (`wl_keyboard.repeat_info`), IME `zwp_text_input_v3`.
- Core terminal: PTY `forkpty`, parser ANSI pakai crate `vte`, grid + scrollback (default 2000 baris, buffer baris dipakai ulang), alternate screen, warna 16/256/truecolor, bold/dim/italic/underline/strike/reverse/hidden, wide char, resize (`TIOCSWINSZ` + ukuran pixel), title via OSC, charset DEC special graphics, OSC 4/10/11/12 dynamic color + reset.
- Config: `font`, `font_size`, `fallback_fonts`, `bold_font`/`italic_font`/`bold_italic_font`, `line_height`, `letter_spacing`, `padding*`, `opacity` (ARGB), `theme` + `background`/`foreground`/`cursor`/`selection*`/`color0`..`color15`, `cursor_shape`, `cursor_blink` + interval, `columns`/`rows`, `shell`, `scrollback`, `scale`, `bell`, `notifications`.
- Tema siap pakai: 18 tema bawaan (lihat `ryuway --list-themes`).
- Zoom font runtime: `Ctrl+Shift++` / `Ctrl+Shift+-` / `Ctrl+Shift+0`.
- Reload config runtime: `Ctrl+Shift+R` baca ulang config tanpa restart (font, ukuran font, fallback/bold/italic, line height, letter spacing, padding, opacity, tema + palette, cursor shape/blink, visual bell, scrollback, scale). Config invalid dibiarkan pakai config lama dan error ditulis ke stderr. `columns`/`rows`/`shell` cuma dipakai saat startup.
- Font: `fc-match` + fallback lazy per glyph, rasterisasi `ab_glyph`, file font di-mmap read-only (page cache dipakai bareng, bukan salinan heap), varian bold/italic dimuat lazy.
- Search scrollback: `Ctrl+Shift+F`, ketik langsung (incremental), `Enter`/`Shift+Enter` pindah match, `Esc` tutup.
- Selection & clipboard: drag seleksi, double-click pilih kata, triple-click pilih baris, primary selection otomatis, middle-click paste primary. `Ctrl+Shift+C` copy, `Ctrl+Shift+V` / `Shift+Insert` paste (bracketed paste mode 2004), `Ctrl+Shift+A` select all. OSC 52 store/load didukung.
- Drag-and-drop: lepas file/teks ke terminal via `wl_data_device` + `text/uri-list`; path di-quote otomatis.
- URL: deteksi `http(s)://`, `ftp://`, `file://`, `www.` + OSC 8 hyperlink; `Ctrl+Click` buka pakai `xdg-open`.
- Mouse reporting: mode 9/1000/1002/1003, encoding 1005/1006/1015/1016, fokus 1004, scroll alternate screen 1007; tahan Shift buat bypass.
- Scrollback indicator tipis di tepi kanan, visual bell, cursor shape DECSCUSR (`CSI Ps SP q`).
- OSC 7 (cwd), OSC 9/99 (desktop notification), OSC 133 (prompt marks + jump antar prompt), judul window otomatis fallback ke nama direktori cwd.
- Gambar: Kitty graphics protocol (PNG/raw RGB/RGBA, zlib, chunked, placement/hapus/query); compositing alpha di renderer software.
- Remote control socket nonblocking di event loop yang sama (tanpa thread tambahan), jadi tetap hemat RAM.

## Hemat RAM

- X11 dan dependency `x11rb` dibuang total.
- Font dibaca via `mmap(MAP_PRIVATE)` + `ab_glyph::FontRef`, jadi data font nggak masuk heap anon dan halaman yang nggak kepakai nggak di-resident.
- Parser TOML diganti parser internal kecil; dependency `toml`/`serde`/`toml_edit` hilang.
- `wl_shm` single-buffer reuse: buffer cuma dialokasikan ulang kalau ukuran/format berubah; redraw partial pakai damage row.
- Varian bold/italic/bold-italic dan fallback font dimuat lazy saat glyph-nya benar-benar dipakai.

## Keterangan

- RSS idle Wayland sekitar **6.4 MB** (uji window 730x740, font 20 px) vs ryuterm sekitar 9.1 MB; buffer `wl_shm` ikut ukuran window jadi angka bisa naik dikit kalau window diperbesar.
- CPU idle 0%.
- Emoji berwarna (bitmap/COLR seperti Noto Color Emoji) belum didukung karena `ab_glyph` hanya outline; fallback pakai font outline yang punya glyph-nya. CJK butuh font CJK terpasang.
