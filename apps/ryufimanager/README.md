# ryufimanager

> **Status: Pre-alpha** — masih tahap pengembangan awal, fitur dan perilaku bisa berubah.

File manager GUI untuk Linux, ditulis pakai **Rust** + GTK4 (C shim tipis `src/shim.c` untuk binding GTK, logika file system dan state di Rust `src/main.rs`). Tema night zen, native Wayland.

## Build & Install

Butuh `cargo`, `cc`, `ar`, `pkg-config`, dan GTK4 development files (`gtk4`).

```fish
cd ~/Projects/ryufimanager
cargo build --release --offline
install -Dm755 target/release/ryufimanager ~/.local/bin/ryufimanager
```

Jalanin:

```fish
ryufimanager                  # buka current directory
ryufimanager ~/Downloads      # buka folder tertentu
```

## Fitur

- Sidebar places (Home, Documents, Downloads, Pictures, Videos, Music, Desktop, Trash, Filesystem)
- Navigasi history (back/forward/up/home), path entry (`Ctrl+L`)
- Filter live di search box, toggle hidden files
- Double click / Enter buka folder atau file (teks pakai `foot -e micro`, video/audio dibuka di **mpv** kalau ada di `PATH`, lainnya `xdg-open`)
- Integrasi **mpv**: item video/audio punya menu klik kanan **Putar di mpv**; kalau `mpv` belum terpasang otomatis fallback ke `xdg-open`
- Folder baru, file baru, rename, copy/cut/paste (rekursif untuk folder), buang ke trash
- Drag & drop file: drag keluar aplikasi, drag ke folder/sidebar (pindah), drop file eksternal ke folder aktif (copy)
- Menu klik kanan: item (Buka, Ekstrak ke folder / di sini via bsdtar, Copy, Cut, Paste, Rename, Trash, Properties) dan area kosong (Folder/File baru, Paste, Refresh, Terminal), plus pilihan ganti Tampilan Grid/List
- Dialog **Properties** (`Alt+Enter` atau klik kanan di grid/list): ukuran (folder dihitung di background), tipe, izin akses (`rwxr-xr-x` + octal), pemilik/grup, lokasi, dan waktu modifikasi
- Buka terminal (`foot`) di folder aktif
- Sorting folder dulu lalu nama (case-insensitive), tampilan ukuran + waktu modifikasi
- Default tampilan **Grid** ala GNOME Files: ikon berwarna besar, sel transparan tanpa kartu, label nama di tengah; ukuran + waktu muncul di tooltip. Mode **List** (baris detail ukuran + waktu) tetap tersedia. Toggle lewat tombol header, `Ctrl+G`, atau menu klik kanan; item terpilih tetap dipertahankan saat ganti mode. Hanya view aktif yang dibangun supaya tetap ringan
- Total ukuran folder (rekursif) di kanan bawah action bar

## Keybind

| Tombol | Aksi |
| --- | --- |
| `Alt+Left` / `Alt+Right` | Back / forward |
| `Alt+Up` / `Backspace` | Folder atas |
| `Ctrl+L` | Fokus ke path entry |
| `Ctrl+H` | Toggle hidden files |
| `Ctrl+G` | Toggle tampilan list / grid |
| `Ctrl+R` | Refresh |
| `Ctrl+C` / `Ctrl+X` / `Ctrl+V` | Copy / cut / paste |
| `Ctrl+Shift+N` / `Ctrl+N` | Folder baru / file baru |
| `F2` | Rename |
| `Alt+Enter` | Buka Properties item terpilih |
| `Delete` | Buang ke trash |
| `Enter` | Buka item terpilih |
| `Esc` | Balik fokus ke list |
