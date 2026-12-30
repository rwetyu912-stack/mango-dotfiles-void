# RyuMart

Toko aplikasi Arch Linux berbasis **Rust + GTK4**, tanpa Flatpak/Snap/Electron.
Backend paket memakai `pacman` (repo resmi) dan `paru` (AUR).

## Fitur

- Katalog repo resmi Arch (`core`, `extra`, `multilib`, `testing`) dengan pencarian instan dan filter kategori.
- Pencarian AUR lewat `paru -Ss --aur` dengan debounce dan batas hasil.
- Halaman **Terpasang** (repo + AUR) dengan aksi hapus.
- Halaman **Update** dari `pacman -Qu` dan `paru -Qua`, update satu paket, serta **Update Semua** (`pacman -Syu` lalu `paru -Sua` bila perlu).
- Halaman **Instalasi** di sidebar: status transaksi berjalan, kartu progress per paket, dan riwayat transaksi (install, hapus, update) selama sesi. Operasi yang dimulai otomatis membuka halaman ini.
- Kartu progress per paket untuk install, hapus, update satu paket, dan Update Semua (streaming output pacman/paru: unduh, pasang/hapus, selesai/gagal).
- Banner in-app + notifikasi desktop (`notify-send`/mako) setiap refresh menemukan update.
- Dialog konfirmasi GTK dan helper `ryumart-askpass` untuk autentikasi `sudo -A`.
- Halaman **Aktivitas** berisi log operasi.
- Command asinkron lewat thread ringan + `glib::MainContext::invoke`, UI tetap responsif.
- Sudut semi-round/flat, palet gelap.

## Build & Jalankan

Butuh Rust (stable), GTK4 dev (`gtk4`), `pacman`, `paru`.

```sh
cargo test
cargo build --release
./target/release/ryumart
```

Install ke `~/.local` (binary + helper + desktop entry + ikon):

```sh
install -Dm755 target/release/ryumart ~/.local/bin/ryumart
install -Dm755 target/release/ryumart-askpass ~/.local/bin/ryumart-askpass
install -Dm644 assets/id.topi.RyuMart.desktop ~/.local/share/applications/id.topi.RyuMart.desktop
install -Dm644 assets/ryumart.svg ~/.local/share/icons/hicolor/scalable/apps/ryumart.svg
install -Dm644 assets/ryumart-256.png ~/.local/share/icons/hicolor/256x256/apps/ryumart.png
install -Dm644 assets/ryumart.svg ~/.local/share/ryumart/ryumart.svg
```

CLI opsional untuk membuka halaman tertentu:

```sh
ryumart --page aur --query neovim
ryumart --page updates
ryumart --page instalasi
ryumart --page installed
ryumart --page about
```

## Struktur

- `src/main.rs` — UI GTK4, state, render halaman, aksi backend.
- `src/parsers.rs` — parser output pacman/paru + unit test.
- `src/exec.rs` — eksekutor perintah asinkron (pipe + poll + timeout, callback via GLib main context).
- `src/bin/ryumart-askpass.rs` — dialog kata sandi sudo.
- `assets/` — logo SVG/PNG dan desktop entry.
- `legacy-zig/` — kode Zig lama (arsip, tidak ikut dibangun).
