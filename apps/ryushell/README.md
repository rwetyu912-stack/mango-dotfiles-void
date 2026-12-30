# ryushell

Bar shell Wayland untuk **MangoWC**, ditulis ulang dari blueprint `mangoshell` dengan **Rust murni** (tanpa C bridge). Ringan, hemat RAM/CPU, cocok buat mesin kentang (Xeon E3-1230 v2 / RAM 8GB) dan compositor `wlr-layer-shell`.

## Fitur

- Bar layer-shell di layer `top` (anchor atas kiri-kanan), satu bar per output Wayland, HiDPI scale aware.
- **Tags/workspace**: status aktif, urgent, occupied, hover instan tanpa animasi. Klik tag = `mmsg dispatch view,<N>`. Scroll di area tag = `viewtoleft_have_client` / `viewtoright_have_client` (debounce 70ms).
- **user@host ~** statis (gaya ironbar, opsional underline lewat `host_underline`).
- **Title window aktif** (appid/title via `mmsg watch focusing-client`, fallback `active_client` dari `all-monitors`), auto-truncate pakai `…` biar widget kanan tetap kebaca.
- **Widget kanan**: clock, kernel, RAM (`used/total GiB`) dengan underline warna aksen.
- **Auto-discovery socket MangoWC**: scan `$XDG_RUNTIME_DIR/mango-*.sock` dan pilih yang paling baru/hidup. Env `MANGO_INSTANCE_SIGNATURE` yang basi diabaikan. Semua child `mmsg` dikasih socket yang benar.
- **Hot reload config**: file `config.toml` dicek tiap detik; simpan file = langsung apply. Config invalid / font gagal = tetap pakai config lama, nggak crash. `SIGUSR1`/`SIGHUP` = paksa reload.
- **Auto-sync tema wallpaper & sistem**: baca `~/.config/mango-theme/palette.conf` (palet yang sama dipakai GTK/Foot/Mako/Mango, digenerate `set-wallpaper`) dan pantau perubahannya tiap detik. Ganti wallpaper/tema = warna bar langsung ikut tanpa restart, tanpa nimpa `config.toml`. Kalau `palette.conf` nggak ada, fallback ke warna `[colors]`.
- **Zero spam**: mode normal `stdout`/`stderr` bersih; log cuma keluar kalau pakai `--debug`.
- Shutdown rapi via `SIGINT`/`SIGTERM`, watcher `mmsg` di-child ikut dimatikan (nggak ninggalin proses/zombie).

## Build & install

Butuh Rust toolchain (edition 2024), `mmsg` dari MangoWC, dan fontconfig (`fc-match`).

```fish
cd ~/ryushell
cargo check --offline
cargo test --offline
cargo build --release --offline
install -Dm755 target/release/ryushell ~/.local/bin/ryushell
```

Kalau belum ada config, tulis contoh default:

```fish
~/.local/bin/ryushell --init-config
# atau ke path lain:
~/.local/bin/ryushell --config ~/.config/ryushell/config.toml --init-config
# nimpa file yang sudah ada:
~/.local/bin/ryushell --init-config --force
```

## Pemakaian

```fish
ryushell                       # pakai ~/.config/ryushell/config.toml (atau default kalau belum ada)
ryushell --debug               # log debug ke stderr
ryushell --config path.toml    # config tertentu (bisa sambil --socket path.sock)
ryushell --socket path.sock    # paksa socket IPC MangoWC
ryushell --version / --help
```

Buat autostart MangoWC, tambahkan sendiri di `~/.config/mango/config.conf` (atau `exec-once` sesuai versi Mango):

```
exec-once = ~/.local/bin/ryushell
```

Atau pakai systemd user service (contoh ada di `config/ryushell.service`, lebih rapi buat gantiin bar lama):

```fish
install -Dm644 config/ryushell.service ~/.config/systemd/user/ryushell.service
systemctl --user daemon-reload
systemctl --user disable --now ironbar.service  # matiin bar lama kalau ada
systemctl --user enable --now ryushell.service
```

## Konfigurasi

File TOML, semua field opsional (fallback ke default):

- `[bar]`: `height`, `padding`, `tag_padding_x`, `tag_gap`, `tag_min_width`, `separator`, `separator_padding`, `underline_height`, `host_padding`, `host_underline`, `widget_padding`, `title_max_chars`, `show_title`, `show_host`, `show_ram`, `show_kernel`, `show_clock`, `window_label` (`"appid"`/`"title"`, default `"appid"`), `show_window_icon`, `ram_format` (default `"{used}/{total}G"`), `clock_format` (`strftime`, default `%d %b %Y %H:%M`).
- `[font]`: `family` (default `JetBrainsMono Nerd Font`), `size` (default `13.3`), `bold` (default `true`), `separator_size`, `fallbacks` (font Nerd Symbols dkk).
- `[theme]`: `auto_sync` (default `true`) — ikutin palet `mango-theme/palette.conf` otomatis; `palette_path` (default `""` = `~/.config/mango-theme/palette.conf` / `$XDG_CONFIG_HOME`, bisa diisi path lain, `~/...` didukung). Mapping palet: `bg`→`background`, `accent`→`active`/`hover_text`/`host_underline`, `hover`→`hover_background`, `text`→`occupied`/`title`, `empty`→`inactive`, `urgent`→`urgent`, `net`→`appid`/`cpu`, `sep`→`separator`, `mem`→`ram`, `clock`→`clock` (underline ikut warna masing-masing). `host` tetap dari `[colors]`.
- `[colors]`: warna hex `#RRGGBB` atau `#RRGGBBAA` — `background`, `active`, `hover_text`, `hover_background`, `occupied`, `inactive`, `urgent`, `appid`, `title`, `separator`, `host`, `host_underline`, `ram`, `ram_underline`, `cpu`, `cpu_underline`, `clock`, `clock_underline`.

Contoh lengkap ada di `config/ryushell.toml` (tema default monokrom yang sinkron dengan `palette.conf`, layout mengikuti gaya ironbar: tag rapat 22px di kiri, `user@host ~` tanpa underline, window pakai appid tanpa ikon, widget kanan full-box underline dengan padding 10px, font bold 13.3px).

## Arsitektur singkat

| File | Isi |
|---|---|
| `src/main.rs` | CLI (`--config`, `--socket`, `--init-config`, `--debug`), load config/font, start IPC + Wayland loop |
| `src/app.rs` | State bar per output, handler SCTK (compositor/output/seat/pointer/layer/shm), event loop `poll` + eventfd, hot reload, hit-test klik/hover/scroll |
| `src/render.rs` | Render bar ke `tiny_skia::Pixmap` (RGBA premul), layout rect buat hit-test |
| `src/font.rs` | Load font via `fc-match`, fallback glyph Nerd Font, raster glyph `ab_glyph` langsung ke pixmap |
| `src/mango.rs` | Watcher `mmsg watch all-monitors` & `focusing-client` (reconnect + backoff), dispatch `mmsg`, resolver socket MangoWC |
| `src/sysinfo.rs` | Baca `/proc/meminfo`, kernel, `user@host`, `strftime` lokal |
| `src/config.rs` | Parser + validasi TOML, default tema, path default config |
| `src/theme.rs` | Auto-sync palet `mango-theme/palette.conf` (parser + mapping warna + path resolver) |
| `src/signals.rs` | Handler `SIGINT`/`SIGTERM`/`SIGHUP`/`SIGUSR1` lewat eventfd (async-signal-safe) |
| `src/wake.rs` | Helper eventfd (`create`, `notify`, `drain`) buat bangunin event loop dari thread IPC/signal |

Alur render: `tiny-skia` menghasilkan RGBA premultiplied → swizzle R/B ke `wl_shm::Format::Argb8888` → attach ke `SlotPool` buffer → commit layer surface.

## Cara tes

```fish
cargo test --offline
cargo build --release --offline

# live test: pastikan compositor Mango jalan dan WAYLAND_DISPLAY bener
~/.local/bin/ryushell --debug &   # cek log: bar dibuat untuk output, socket=...
mmsg get all-layers               # harusnya ada name "ryushell" di layer top
grim /tmp/ryushell.png            # cek visual bar
# simpan perubahan config.toml -> cek log "config di-reload"
# tes auto-sync tema: ubah warna di ~/.config/mango-theme/palette.conf
# (atau jalanin `set-wallpaper ~/wallpaper/plain.png`) -> bar ikut berubah <1 detik;
# cek log "tema disinkronkan dari ..." kalau pakai --debug
kill %1                           # atau kirim SIGTERM; cek `pgrep -a mmsg`

# verifikasi mode normal bersih:
~/.local/bin/ryushell >/tmp/out 2>/tmp/err &
sleep 2; kill $!
wc -c /tmp/out /tmp/err           # dua-duanya harus 0
```

## Usulan pengembangan lanjutan

1. **Widget baru**: volume (PipeWire/WirePlumber), baterai (sysfs), status jaringan (netlink/`/sys/class/net`), indikator notifikasi (`makoctl mode`/hitung notif), keyboard layout (`mmsg watch keyboardlayout`) — semua bisa ditambah sebagai widget opsional dengan biaya poll rendah.
2. **Multi-monitor polish**: opsi bar cuma di monitor utama, per-output override config, dan penanganan hotplug/output scale berubah lebih mulus.
3. **Optimasi render**: dirty-rect partial damage (cuma area yang berubah), caching pixmap widget statis, dan opsi `frame` callback buat hindari redraw saat idle.
4. **Animasi opsional** (default mati biar tetap instan): transisi underline pakai `wl_surface.frame` callback.
5. **Packaging**: PKGBUILD lokal (`makepkg -si`), systemd user service atau autostart Mango, plus script migrasi dari `mangoshell`/`ironbar` biar nggak dua bar jalan bareng.
6. **Test & observability**: test integrasi render snapshot (PNG), `--print-layout`/`--dry-run` buat debug posisi tanpa compositor, dan metrik RSS/CPU di `--debug`.
