# ryumoji

Emoji picker Wayland untuk `ryulaunch` — pengganti ringan `rofimoji` yang ditulis
di Rust tanpa dependency eksternal.

## Fitur

- Pakai `ryulaunch --dmenu` sebagai pemilih (bukan fuzzel/rofi), tanpa ikon
  toolbox di baris emoji.
- Chip kategori ala keyboard HP: Semua, Ekspresi, Orang, Hewan, Makanan,
  Aktivitas, Perjalanan, Objek, Simbol, Bendera (Tab / Ctrl+angka / klik).
- 1.914 emoji Unicode bawaan di-embed ke binary.
- Urutan frecency: emoji yang sering dipakai otomatis naik ke atas.
  Membaca `~/.local/share/rofimoji/frecency` kalau frecency sendiri belum ada.
- Aksi: `copy` (default, via `wl-copy`), `type` (via `wtype`), `clipboard`,
  `print`, `unicode`, `copy-unicode`, `menu`.
- Skin tone: `neutral`, `light`, `medium-light`, `moderate`, `dark brown`,
  `black`, `ask`.
- File emoji custom lewat `--files`.

## Build & install

```fish
cd ~/Projects/ryumoji
cargo build --release --offline
install -Dm755 target/release/ryumoji ~/.local/bin/ryumoji
```

## Pemakaian

```fish
ryumoji
ryumoji --prompt Emoji --action copy
ryumoji --skin-tone ask
ryumoji --files ~/.local/share/ryumoji/kustom.csv
ryumoji --list | head
```

Contoh binding MangoWM:

```
bind=SUPER,period,spawn,ryumoji --action copy --prompt Emoji
```

Format file custom mengikuti CSV rofimoji: satu baris `karakter deskripsi`,
misalnya `😀 grinning face <small>(face, grin)</small>` (tag `<small>` dibuang
otomatis).
