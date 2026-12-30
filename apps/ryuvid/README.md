# RyuVid

Downloader YouTube GUI ringan berbasis Rust (GTK4) + `yt-dlp`.
Blueprint UI-nya ngikut `rudownload`, tapi mesin download-nya `yt-dlp` dan fokus ke video/audio YouTube.

## Fitur

- Mode **Video** (Terbaik/auto, 2160p, 1440p, 1080p, 720p, 480p, 360p) dengan container **MP4** atau **MKV**.
- Mode **Audio** (MP3 kualitas terbaik / 192 kbps, M4A, Opus, FLAC, WAV).
- Progress bar real-time: persen, kecepatan (`MiB/s`), ETA, dan tahap post-processing (merge, konversi audio, embed metadata/thumbnail).
- Tombol **Batal** beneran matiin proses `yt-dlp` + `ffmpeg` (satu process group, `SIGTERM`).
- Playlist opsional. Default cuma video yang dibuka (`--no-playlist`), walau URL punya parameter `list=`.
- Folder output bisa diganti per download; tombol **Buka folder** buka folder aktif pakai `xdg-open`.
- Pengaturan tersimpan otomatis di `~/.config/ryuvid/settings.conf`:
  folder default, mode, kualitas/format, playlist, koneksi paralel (`-N`), batas kecepatan, retry, embed metadata, embed thumbnail.
- Log panel bersih: cuma nampilin langkah penting, warning/error dari `yt-dlp`, dan lokasi file hasil.
- CLI: bisa langsung isi URL dari argumen, plus `--settings`, `--help`, `--version`.
- Single-instance GTK app, ikon sendiri (`assets/ryuvid.svg`).

## Kebutuhan

- `yt-dlp` (wajib)
- `ffmpeg` (wajib buat merge video+audio dan konversi audio)
- GTK4 runtime (buat build butuh development files)

Arch Linux:

```fish
sudo pacman -S yt-dlp ffmpeg gtk4
```

Kalau YouTube berubah dan download gagal, update dulu:

```fish
sudo pacman -Syu yt-dlp
# atau: yt-dlp -U (kalau install-nya bukan dari package manager)
```

## Build

```fish
cd ~/ryuvid
cargo build --release
```

Binary: `target/release/ryuvid` (~550 KB, release + LTO + strip).

## Jalanin

```fish
./target/release/ryuvid
./target/release/ryuvid "https://www.youtube.com/watch?v=..."
./target/release/ryuvid --settings
```

## Install (user lokal)

```fish
install -Dm755 target/release/ryuvid ~/.local/bin/ryuvid
install -Dm644 assets/ryuvid.svg ~/.local/share/icons/hicolor/scalable/apps/ryuvid.svg
install -Dm644 assets/id.topi.RyuVid.desktop ~/.local/share/applications/id.topi.RyuVid.desktop
```

Atau langsung jalanin `ryuvid` kalau `~/.local/bin` udah ada di `PATH`.

## Cara Pakai Singkat

1. Tempel URL YouTube di kolom **URL YouTube**.
2. Pilih **Video** atau **Audio**, lalu atur kualitas/format (dan container kalau Video).
3. Centang **Unduh seluruh playlist** cuma kalau memang mau semua video dalam daftar putar ikut diunduh.
4. Tentukan folder output (default `~/Downloads`).
5. Klik **Download**. Tekan **Batal** kalau mau berhenti di tengah jalan.

## Konfigurasi

File: `~/.config/ryuvid/settings.conf` (format `key=value`).

| Key | Default | Keterangan |
| --- | --- | --- |
| `folder` | `~/Downloads` | Folder default |
| `mode` | `video` | `video` atau `audio` |
| `video_quality` | `1080` | `best`, `2160`, `1440`, `1080`, `720`, `480`, `360` |
| `video_container` | `mp4` | `mp4` atau `mkv` |
| `audio_format` | `mp3_best` | `mp3_best`, `mp3_192`, `m4a`, `opus`, `flac`, `wav` |
| `playlist` | `false` | `true` = unduh seluruh playlist |
| `connections` | `4` | Koneksi paralel per video (`1-16`) |
| `speed_limit` | `0` | `0` = tanpa batas, contoh `2M`, `500K` |
| `max_tries` | `10` | Maks percobaan ulang (`0-50`) |
| `embed_metadata` | `true` | Sematkan metadata ke file |
| `embed_thumbnail` | `true` | Sematkan thumbnail untuk audio MP3/M4A |

## Catatan Teknis

- Thumbnail audio cuma di-embed untuk **MP3** dan **M4A**; Opus/FLAC butuh modul Python `mutagen` yang nggak selalu terpasang, jadi sengaja dilewati biar nggak gagal di post-processing.
- Mode MP4 pakai `--merge-output-format mp4` + `--remux-video mp4`. Buat kualitas tinggi yang codec-nya nggak muat di MP4, pilih container MKV.
- Format selector video: utamakan stream MP4 + audio M4A kalau container MP4; fallback ke stream terbaik yang tersedia di bawah batas resolusi.
- Progress dan metadata diambil lewat `--print` / `--progress-template` dengan prefix `RYUVID|`, lalu diparse di Rust.
- Nggak ada telemetry / network call selain ke `yt-dlp`.

## Struktur

```text
ryuvid/
├── assets/
│   ├── id.topi.RyuVid.desktop
│   └── ryuvid.svg
├── Cargo.toml
├── Cargo.lock
├── README.md
└── src/
    └── main.rs
```

## Tes

```fish
cargo test
cargo check
cargo build --release
```
