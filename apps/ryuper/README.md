# ryuper

Editor teks terminal (TUI) kecil yang ditulis murni dalam **Rust** + `termios`/ANSI.
Ringan dan cepat start, tampilan minimal ala **Vim/Neovim** (baris kosong `~`,
statusline di bawah), tapi kontrol tetap ala **micro/nano** (langsung ketik,
tanpa mode Normal/Insert). Versi **1.0.0** ini adalah port penuh dari cyper 1.0.0
ke Rust dengan konfigurasi **TOML** dan perbaikan hasil audit.

## Fitur

- Edit teks UTF-8, dukungan karakter lebar (CJK/emoji via `unicode-width`), lebar
  tab default 4 kolom (`set tabwidth 1..16`).
- Deteksi & pelestarian line ending CRLF/LF saat load/save; konversi lewat
  `set fileformat unix|dos`. Validasi UTF-8 dan deteksi file biner: status
  menandai `[CRLF]`, `[!UTF8]`, `[BIN]`; file biner minta konfirmasi sebelum
  dibuka sebagai teks.
- Syntax highlighting ringan untuk C, C++, Rust, Python, Go, JavaScript,
  TypeScript, JSON, shell, Markdown, dan Makefile.
- Deteksi bahasa otomatis dari ekstensi file atau shebang (`#!/usr/bin/env python3`,
  `#!/bin/bash`, dll); bisa dipaksa lewat `--syntax` atau command `set syntax`.
- Lexer per baris dengan state multi-baris (komentar blok, triple quote Python,
  template string JS, code fence Markdown), hanya baris terdampak yang dihitung ulang.
- Auto-indent saat Enter (mewarisi indent baris + tambah spasi setelah `{`, `(`,
  `[`, atau `:` di Python), auto-close pasangan `()`, `[]`, `{}`, `""`, `''`, `` `` ``,
  skip kurung penutup yang sudah ada, dan Backspace menghapus pasangan kosong.
  Enter di tengah leading whitespace tidak menggandakan indent berlebih.
- Indikator bahasa di statusline (`[c]`, `[rust]`, `[text]`, ...).
- Tampilan minimal ala Vim: baris kosong `~` biru, bar aksi di bawah berisi
  tombol terpisah `^S Simpan`, `^O Buka`, `^F Cari`, `^G Bantuan`, dan
  `^Q Keluar`, lalu statusline satu baris di paling bawah berisi mode
  (`-- INSERT --` / `-- VISUAL --`) + indikator sintaks/encoding dan ruler
  `baris,kolom  All/Top/Bot/persen` di kanan; prompt dan pesan status tampil
  di baris yang sama. Kursor disembunyikan saat prompt konfirmasi. Daftar
  tombol lengkap ada di layar bantuan (`F1`/`Ctrl+G`).
- Kursor selalu berupa garis tegak steady (tidak berkedip) berwarna putih terang
  (`OSC 12`) selama di editor/prompt, dan warna kursor terminal dipulihkan saat keluar.
- Default bersih tanpa nomor baris dan cursorline; aktifkan lewat `Ctrl+R`
  (`--no-linenos` tetap tersedia), `set linenos on|off`,
  `set relativenumber on|off`, dan `set cursorline on|off`.
- Friendly & produktif: hint singkat di buffer kosong, penanda dirty `[+]` di
  statusline, typo command dikasih saran, dan bantuan bisa digulir
  (`PgUp`/`PgDn`/`Home`/`End`).
- Undo/redo (`Ctrl+Z` / `Ctrl+Y`) dengan batas 512 langkah.
- Seleksi teks (`Shift+Panah`, `Shift+Home/End`, `Shift+PgUp/PgDn`, `Ctrl+A`) dengan highlight.
- Clipboard internal: salin (`Ctrl+C`), potong (`Ctrl+X`), tempel (`Ctrl+V`),
  potong baris (`Ctrl+K`). Paste dengan clipboard kosong tidak menghapus seleksi.
- Duplikat baris/seleksi (`Ctrl+D`), geser baris (`Alt+Atas/Bawah`), indent/outdent (`Tab`/`Shift+Tab`).
- Navigasi per kata (`Alt+Kiri/Kanan`, `Alt+f`/`Alt+b`) dan hapus kata (`Alt+Backspace`).
- Cari teks (`Ctrl+F`), cari berikutnya (`Ctrl+N`), cari sebelumnya (`Ctrl+P`), wrap-around.
- Command mode ala micro (`Ctrl+E`): `save`, `open`, `new`, `goto`, `find`,
  `replace`, dll. Lengkapi dengan `Tab` (nama perintah termasuk `close-tab`,
  opsi/nilai `set`, dan path file termasuk direktori), riwayat 16 perintah lewat
  `Panah Atas/Bawah`, serta `set` tanpa argumen untuk melihat ringkasan setting.
  Path `~/...` otomatis diperluas ke folder home.
- Bracketed paste (`\x1b[200~...\x1b[201~`) didukung di editor maupun prompt;
  line ending CR/CRLF di dalam paste dinormalkan ke LF dan newline di prompt
  diubah jadi spasi.
- Simpan atomik (file sementara `mkstemp` + `fsync` + `rename` + `fsync` direktori),
  izin file dipertahankan, dan symlink tetap menunjuk ke target aslinya
  (termasuk symlink menggantung).
- Proteksi file berubah di disk & overwrite: kalau file yang sedang dibuka
  diubah program lain, atau target save-as sudah ada, muncul konfirmasi timpa
  (`y` timpa, `n`/`Esc` batal). Identitas file dicek lewat canonical path/dev+ino,
  jadi menyimpan lewat symlink ke file yang sama tidak salah dianggap beda file.
- Crash recovery: buffer bernama yang dirty ditulis ke swap file otomatis
  (`~/.cache/ryuper/swap`, override lewat `RYUPER_SWAP_DIR`). Swap ditulis
  throttled (±250 ms) dan tidak ditulis ulang saat buffer idle. Kalau proses mati
  mendadak, saat file dibuka lagi muncul prompt pulihkan (`y`) atau buang swap
  (`n`); swap dihapus otomatis setelah simpan/keluar normal.
- Multi-tab/buffer minimal dengan tabline: `Ctrl+T` tab baru, `Ctrl+W` tutup tab,
  `Ctrl+PgUp`/`Ctrl+PgDn` atau `Alt+1`..`Alt+9` pindah tab. `Ctrl+O` / `open`
  membuka file di tab baru (tab kosong yang belum disentuh dipakai ulang).
  Saat keluar dengan beberapa tab dirty, pilihan `y` menyimpan semua tab yang berubah.
  Ukuran halaman `PgUp`/`PgDn` memperhitungkan tabline.
- Buka file (`Ctrl+O`), buffer baru lewat `Ctrl+T` atau command `new`, save-as
  otomatis kalau buffer belum bernama.
- Konfigurasi persisten **TOML** di `~/.config/ryuper/config.toml` (atau
  `$XDG_CONFIG_HOME/ryuper/config.toml`, override lewat env `RYUPER_CONFIG`):
  `linenos`, `relativenumber`, `cursorline`, `autoindent`, `autoclose`,
  `tabwidth`, `syntax`. Perintah `set ...` langsung menyimpan config; opsi CLI
  (`--syntax`, `--no-linenos`), `Ctrl+R`, ringkasan `set`, dan `set fileformat`
  hanya mengubah sesi/buffer dan tidak menimpa config tersimpan. Kalau config
  gagal disimpan, error ditampilkan di statusline.
- Konfirmasi sebelum keluar/membuang perubahan: kalau ada buffer dirty saat keluar,
  `y` = simpan semua tab yang dirty lalu keluar, `n` = keluar tanpa simpan,
  `Esc`/`Ctrl+C` = batal. Tab tanpa nama akan minta path save-as dulu saat memilih `y`.
  Menutup satu tab dirty (`Ctrl+W`) meminta konfirmasi buang perubahan juga.
- Layar bantuan (`F1` / `Ctrl+G`) dengan panduan cepat untuk pemula, bagian
  terpisah, dan kolom tombol–fungsi yang sejajar serta berwarna.
- Menangani resize terminal (`SIGWINCH`), EOF, dan `SIGTERM`/`SIGHUP` dengan bersih
  (terminal selalu dipulihkan, layar alternatif ditutup).

## Ekosistem

File pendukung ada di folder `contrib/`:

- `editor.fish` — set `EDITOR`, `VISUAL`, dan `SUDO_EDITOR` ke `ryuper`
  (install ke `~/.config/fish/conf.d/ryuper.fish`).
- `ryuper.fish` — completion flag `--syntax` dan path untuk fish
  (install ke `~/.config/fish/completions/ryuper.fish`).
- `ryudo` — edit file sistem memakai `ryuper` + `doas` ala `sudoedit`
  (install ke `~/.local/bin/ryudo`). File disalin ke temp, diedit sebagai user,
  lalu ditulis balik lewat `doas` hanya kalau berubah. Prasyarat: user ada di
  grup yang diizinkan `/etc/doas.conf` (mis. `permit persist :wheel`) dan
  `ryuper` ada di `PATH`.
- `ryuper.desktop` — entri launcher terminal (`foot -e ryuper`) untuk asosiasi
  file teks di desktop.
- `config.toml` — contoh config default di `~/.config/ryuper/config.toml`.

Contoh integrasi shell:

```fish
# ~/.config/fish/conf.d/ryuper.fish
set -gx EDITOR ryuper
set -gx VISUAL ryuper
set -gx SUDO_EDITOR ryuper
```

Pakai:

```sh
ryuper file.txt
ryudo /etc/doas.conf      # edit file root lewat doas
pm /etc/doas.conf         # abbr fish kalau sudah dipasang
```

Default editor di git juga bisa diset: `git config --global core.editor ryuper`.

## Build & Install

```sh
cargo build --release
cargo test
./tests/smoke.sh
install -Dm755 target/release/ryuper "$HOME/.local/bin/ryuper"
```

Butuh toolchain Rust (`cargo`/`rustc`) dan opsional `python3` untuk tes integrasi PTY.
Dependensi eksternal minimal: `libc`, `serde`, `toml`, `unicode-width`.

## Pemakaian

```sh
ryuper [opsi] [file]
ryuper catatan.txt
```

Opsi:

- `-h`, `--help` — bantuan
- `-v`, `--version` — versi
- `--no-linenos` — paksa tanpa nomor baris (menimpa config untuk sesi ini)
- `--syntax NAMA` — paksa sintaks: `auto`, `off`, `c`, `cpp`, `rust`, `python`,
  `go`, `javascript`, `typescript`, `json`, `shell`, `markdown`, `make`
  (alias: `py`, `rs`, `js`, `ts`, `c++`, `bash`, `zsh`, `fish`, `md`)
- `--` — akhiri daftar opsi

Kalau file belum ada, `ryuper` langsung membuka buffer baru dengan nama tersebut.
Tanpa `--syntax`, bahasa dideteksi otomatis dari ekstensi atau shebang; buffer
tanpa nama berstatus `[text]` sampai disimpan dengan ekstensi yang dikenali.
Pengaturan dari `~/.config/ryuper/config.toml` dimuat saat start; `--syntax` dan
`--no-linenos` menimpanya untuk sesi berjalan tanpa mengubah file config.

## Konfigurasi

File config TOML ditulis otomatis setiap kali command `set ...` berhasil dijalankan:

```toml
# Konfigurasi ryuper
linenos = false
relativenumber = false
cursorline = false
autoindent = true
autoclose = true
tabwidth = 4
syntax = "auto"
```

Lokasi default `~/.config/ryuper/config.toml` (atau
`$XDG_CONFIG_HOME/ryuper/config.toml`). Set `RYUPER_CONFIG=/path/ke/config.toml`
untuk memakai file lain. Nilai boolean di command tetap menerima `on`/`off`
(`true`/`false`, `1`/`0` juga diterima). Nilai `tabwidth` di luar 1..16 dan nama
sintaks tidak dikenal di file config otomatis dikembalikan ke default (`4`/`auto`).

## Line ending, encoding & recovery

- File CRLF (`\r\n`) atau LF (`\n`) dideteksi saat dibuka dan ditulis kembali
  dengan format yang sama. Format campuran mengikuti mayoritas.
- `set fileformat unix|dos` (alias `ff`) mengubah format simpan buffer aktif
  (`unix` = LF, `dos` = CRLF); perubahan format menandai buffer dirty.
- UTF-8 divalidasi saat load; byte tidak valid ditandai `[!UTF8]` dan tetap
  dipertahankan saat disimpan.
- File dengan NUL byte atau banyak karakter kontrol dianggap biner; buka file
  biner meminta konfirmasi `(y)` buka sebagai teks / `(n)` batal.
- Swap recovery: perubahan pada buffer bernama ditulis throttled (±250 ms) ke
  swap dir (`$XDG_CACHE_HOME/ryuper/swap` atau `~/.cache/ryuper/swap`, override
  `RYUPER_SWAP_DIR`). Saat membuka file yang punya swap, pilih `y` untuk
  memulihkan perubahan atau `n` untuk membuang swap dan memuat isi disk.

## Sintaks & indentasi

| Bahasa | Ekstensi / nama file |
|---|---|
| C | `.c`, `.h` |
| C++ | `.cpp`, `.cc`, `.cxx`, `.hpp`, `.hh`, `.hxx` |
| Rust | `.rs` |
| Python | `.py`, `.pyw`, `.pyi` |
| Go | `.go` |
| JavaScript | `.js`, `.mjs`, `.cjs`, `.jsx` |
| TypeScript | `.ts`, `.tsx`, `.mts`, `.cts` |
| JSON | `.json` |
| Shell | `.sh`, `.bash`, `.zsh`, `.fish`, `.ksh` |
| Markdown | `.md`, `.markdown`, `.mdx` |
| Makefile | `Makefile`, `makefile`, `GNUmakefile`, `.mk` |

Warna token: keyword, tipe, string, komentar, angka, preprocessor/dekorator,
heading Markdown, dan link. Seleksi tetap terlihat di atas warna sintaks.
Auto-indent dan auto-close aktif secara default; matikan sementara lewat
`Ctrl+E` lalu `set autoindent off` / `set autoclose off`.

## Shortcut

### Navigasi & seleksi

| Tombol | Fungsi |
|---|---|
| Panah / PgUp / PgDn | pindah kursor |
| Home | awal teks baris (toggle ke kolom 0) |
| End | akhir baris |
| Ctrl+Home / Ctrl+End, Ctrl+Up / Ctrl+Down | awal / akhir file |
| Alt+Kiri/Kanan, `Alt+f`/`Alt+b` | per kata |
| Alt+`{` / Alt+`}` | paragraf sebelumnya / berikutnya |
| Shift+Panah / Shift+Home / Shift+End / Shift+PgUp/PgDn | pilih teks |
| Ctrl+A | pilih semua |
| Esc | batalkan pilihan / tutup bantuan |
| Ctrl+L | lompat ke nomor baris |

### Edit & clipboard

| Tombol | Fungsi |
|---|---|
| Ketik langsung, Enter, Backspace, Del, Tab | edit teks (auto-indent & auto-close) |
| Shift+Tab | outdent baris/seleksi |
| Ctrl+Z / Ctrl+Y | undo / redo |
| Ctrl+C | salin seleksi (tanpa seleksi: salin baris) |
| Ctrl+X | potong seleksi (tanpa seleksi: potong baris) |
| Ctrl+K | potong baris |
| Ctrl+V | tempel |
| Ctrl+D | duplikat seleksi / baris |
| Alt+Atas / Alt+Bawah | geser baris/seleksi naik/turun |
| Alt+Backspace | hapus kata ke kiri |

### File, cari & function keys

| Tombol | Fungsi |
|---|---|
| Ctrl+S | simpan (buffer tanpa nama: tanya path) |
| Ctrl+O | buka file di tab baru |
| Ctrl+T | tab/buffer baru |
| Ctrl+W | tutup tab aktif (tab terakhir: keluar) |
| Ctrl+PgUp / Ctrl+PgDn | tab sebelumnya / berikutnya |
| Alt+1 .. Alt+9 | lompat ke tab nomor tersebut |
| Ctrl+Q | keluar |
| Ctrl+F | cari teks (Enter kosong = cari berikutnya) |
| Ctrl+N / Ctrl+P | cari kemunculan berikutnya / sebelumnya |
| Ctrl+E | command mode (`:`) |
| Ctrl+G / F1 | layar bantuan |
| Ctrl+R | nomor baris on/off (sesi saja) |
| F2 | simpan |
| F3 / F7 | cari |
| F4 / F10 | keluar |

Prompt muncul di statusline paling bawah (`:` command, `/` cari, `:w` save-as,
`:e` buka file, `:goto` lompat baris). Status/error singkat juga tampil di
baris yang sama. Di prompt: panah kiri/kanan, Home/End, Del, Backspace,
`Ctrl+U` (hapus semua), `Ctrl+W` (hapus kata), `Ctrl+A`/`Ctrl+E` (awal/akhir),
`Ctrl+C`/`Esc` batal. Di command mode: `Tab` untuk completion, panah atas/bawah
untuk riwayat perintah, dan `Tab` di prompt open/save-as untuk completion path.

## Command mode (`Ctrl+E`)

| Perintah | Fungsi |
|---|---|
| `save [path]`, `write [path]` | simpan ke path (atau tanya path kalau kosong) |
| `open [path]`, `edit [path]` | buka file di tab baru (atau prompt path) |
| `new [path]`, `tabnew [path]` | tab/buffer baru, opsional dengan nama file |
| `close`, `close-tab`, `tabclose` | tutup tab aktif |
| `tabnext`, `tn` / `tabprev`, `tp` | tab berikutnya / sebelumnya |
| `tab N` | pindah ke tab nomor N (mulai 1) |
| `tabs` | tampilkan posisi tab aktif |
| `goto N[,K]` | lompat ke baris N, kolom visual K opsional (nilai negatif ditolak) |
| `find TEKS` | cari teks |
| `findnext`, `findprev` | cari berikutnya / sebelumnya |
| `replace LAMA BARU` | ganti semua `LAMA` dengan `BARU` (`BARU` boleh kosong) |
| `set linenos on\|off` | nomor baris on/off |
| `set relativenumber on\|off` | nomor relatif (hybrid ala Neovim) on/off; alias `rnu` |
| `set cursorline on\|off` | highlight baris kursor on/off |
| `set syntax NAMA` | paksa sintaks (`off` = polos, `auto` = deteksi ulang) |
| `set autoindent on\|off` | auto-indent saat Enter on/off |
| `set autoclose on\|off` | auto-close pasangan bracket/quote on/off |
| `set tabwidth N` | lebar tab 1..16 kolom (alias `ts`) |
| `set fileformat unix\|dos` | format line ending LF / CRLF untuk buffer aktif (alias `ff`, tidak mengubah config) |
| `set` (tanpa argumen) | tampilkan ringkasan setting aktif (tidak mengubah config) |
| `undo`, `redo` | undo / redo |
| `help` | layar bantuan (bisa digulir) |
| `version` | versi ryuper |
| `quit`, `q`, `exit`, `qa` | keluar (konfirmasi jika ada perubahan) |
| `q!`, `quit!`, `qa!` | keluar tanpa menyimpan perubahan |
| `wq`, `x` | simpan semua perubahan lalu keluar |

## Perbedaan dengan micro

- Ryuper punya multi-tab minimal ala `Ctrl+T`/`Ctrl+W`, tapi tidak punya split
  pane, terminal/shell, macro, mouse, multi-cursor, atau plugin. Shortcut yang
  tidak didukung (`Ctrl+U` macro) menampilkan status saja.
- `Ctrl+G` = bantuan (seperti micro), jadi lompat baris pakai `Ctrl+L` atau command `goto`.
- `Ctrl+N` = Find Next (seperti micro); buffer/tab baru pakai `Ctrl+T` atau
  `Ctrl+E` lalu `new`.
- `F2` = simpan, `F3`/`F7` = cari, `F4`/`F10` = keluar; nomor baris pakai `Ctrl+R`
  atau `--no-linenos`.
- Clipboard internal ryuper (tidak memakai clipboard sistem).
- Syntax highlighting ryuper memakai lexer ringan per baris, bukan parser penuh;
  tidak ada LSP, autocomplete, atau formatter otomatis.

## Struktur

- `src/lib.rs` — expose modul library untuk dipakai binary & tes.
- `src/buffer.rs` — model teks, edit, undo/redo, UTF-8, replace, load/save.
- `src/config.rs` — baca/tulis config TOML (`~/.config/ryuper/config.toml`).
- `src/swap.rs` — swap file untuk crash recovery (`RYUPER_SWAP_DIR`).
- `src/syntax.rs` — tabel bahasa, deteksi ekstensi/shebang, lexer token per baris.
- `src/term.rs` — mode raw, input key/escape sequence + modifier, bracketed paste, output ANSI.
- `src/ui.rs` — render layar + warna sintaks, seleksi, clipboard, auto-indent/auto-close, command mode, prompt, event handler.
- `src/main.rs` — parsing argumen CLI dan entry point.
- `tests/unit.rs` — unit test buffer, syntax, config, swap.
- `tests/fuzz.rs` — fuzz test deterministik UTF-8, roundtrip file, edit, swap.
- `tests/pty_test.py` — tes integrasi PTY + regresi audit.
- `tests/smoke.sh` — smoke test CLI dan menjalankan tes PTY.
