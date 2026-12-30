<div align="center">

# ryusupa

**Cleaner · Tuning · Monitor — satu aplikasi GUI ringan buat Arch Linux vanilla.**

[![Status](https://img.shields.io/badge/status-stable-4ade80?style=flat-square)](#status-pengembangan-stable-)
[![Release](https://img.shields.io/github/v/release/rwetyu912-stack/ryusupa?style=flat-square&label=release&color=5eead4)](https://github.com/rwetyu912-stack/ryusupa/releases)
[![License](https://img.shields.io/github/license/rwetyu912-stack/ryusupa?style=flat-square&color=5eead4)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2021-orange?style=flat-square&logo=rust&logoColor=white)](Cargo.toml)
[![Arch Linux](https://img.shields.io/badge/Arch_Linux-x86__64-1793d1?style=flat-square&logo=archlinux&logoColor=white)](https://archlinux.org)
[![UI](https://img.shields.io/badge/UI-egui_0.38-5eead4?style=flat-square)](https://github.com/emilk/egui)
[![Display](https://img.shields.io/badge/Wayland_%7C_X11-native-5eead4?style=flat-square)](#kompatibilitas)
[![Binary](https://img.shields.io/badge/binary-~8.2_MB-7ee0d0?style=flat-square)](#build--ukuran)

![Ryusupa — Overview](docs/screenshots/overview.png)

</div>

> **Status pengembangan: Stable (v2.0.0)** — fitur inti udah lengkap, UI stabil, dan siap dipakai harian di Arch Linux vanilla. Detail di [Status Pengembangan](#status-pengembangan-stable-).

Ryusupa (baca: *ryu-su-pa*) adalah aplikasi desktop Rust + `eframe`/`egui` (backend wgpu, native Wayland/X11) buat ngurusin tiga hal dalam satu tempat: **bersihin file & cache**, **tuning sistem esensial ala CachyOS tanpa ganti kernel**, dan **monitor sistem real-time**. Semua dalam tema gelap yang konsisten, tanpa runtime berat, tanpa telemetry.

> Rewrite dari `ruper` (v2.0.0): nama aplikasi, binary, app id, desktop entry, ikon, dan file konfigurasi sistem sudah pindah ke `ryusupa`. Konfigurasi lama `ruper` (`/etc/sysctl.d/99-ruper.conf`, udev, journald, unit CPU governor) tetap terdeteksi dan otomatis dimigrasi waktu tuning diterapkan ulang.

---

## Daftar Isi

- [Screenshot](#screenshot)
- [Fitur](#fitur)
  - [1. Overview](#1-overview)
  - [2. Cleaner](#2-cleaner)
  - [3. Tuning](#3-tuning)
  - [4. Monitor](#4-monitor)
- [Keamanan & Privasi](#keamanan--privasi)
- [Instalasi](#instalasi)
- [Pemakaian & CLI](#pemakaian--cli)
- [File Sistem yang Ditulis](#file-sistem-yang-ditulis)
- [Build & Ukuran](#build--ukuran)
- [Struktur Proyek](#struktur-proyek)
- [Kompatibilitas](#kompatibilitas)
- [Status Pengembangan: Stable](#status-pengembangan-stable-)
- [Changelog](#changelog)
- [Lisensi](#lisensi)

---

## Screenshot

| Overview — spek & kondisi sistem | Cleaner — bersihin file & cache |
| :---: | :---: |
| ![Overview](docs/screenshots/overview.png) | ![Cleaner](docs/screenshots/cleaner.png) |
| **Tuning** — scheduler, governor, sysctl, I/O, ZRAM, journald | **Monitor** — Ringkasan live |
| ![Tuning](docs/screenshots/tuning.png) | ![Monitor](docs/screenshots/monitor.png) |

**Monitor — Processes & System Log**

![Processes](docs/screenshots/processes.png)

---

## Fitur

### 1. Overview

Halaman pembuka yang nunjukin **spesifikasi komputer dan kondisi sistem** aja — bersih tanpa kartu statistik live (statistik live ada di halaman Monitor).

- Logo Arch Linux besar di kartu kiri.
- Satu kartu gabungan di kanan dengan urutan rapi:
  1. CPU
  2. Core / thread
  3. RAM
  4. Swap
  5. Disk `/`
  6. Arsitektur
  7. OS
  8. Kernel
  9. Hostname
  10. Packages (pacman)
  11. Failed units + status systemd
- Info disk & failed units di-refresh tiap 20 detik hanya saat halaman Overview aktif.
- Badge hostname di pojok kanan atas.

### 2. Cleaner

Scan ukuran lalu bersihkan yang penting aja. Ukuran dihitung ulang tiap scan.

| Target | Lokasi / Aksi | sudo | Catatan |
| --- | --- | :---: | --- |
| Trash | `~/.local/share/Trash` | — | File yang sudah dibuang ke tempat sampah |
| Thumbnail cache | `~/.cache/thumbnails` | — | Cache preview gambar & video, dibuat ulang otomatis |
| Pacman package cache | `paccache -rk0` (fallback `pacman -Scc`) | ya | Hapus semua cache paket, aman diunduh ulang |
| Systemd journal | `journalctl --vacuum-size=100M` | ya | Log journal dipotong, sisakan 100 MiB terakhir |
| Orphan packages | `pacman -Qtdq` + `pacman -Rns` | ya | Dependency yang sudah tidak dipakai — default tidak dipilih |

### 3. Tuning

Optimasi esensial ala CachyOS, **tanpa ganti kernel**. Setiap opsi punya toggle/choice, konfirmasi sebelum apply, dan status aktif yang dibaca langsung dari sistem.

| Tuning | Yang diatur | Persistensi |
| --- | --- | --- |
| **CPU Scheduler (sched_ext)** | Default (EEVDF/BORE), `scx_lavd`, atau `scx_bpfland` | `/etc/default/scx` + `scx.service` |
| **CPU Governor** | Pilih governor cpufreq (`performance`, `schedutil`, `ondemand`, `conservative`, `powersave`, sesuai dukungan CPU) untuk semua core | `/etc/systemd/system/ryusupa-cpu-governor.service` |
| **Profil sysctl desktop** | swappiness adaptif (180 kalau zram, 10 kalau swap disk), page-cluster, vfs_cache_pressure, watermark, dirty bytes, slice CFS, BBR + fq, TCP low-latency | `/etc/sysctl.d/99-ryusupa.conf` |
| **I/O scheduler otomatis** | NVMe `none`, SSD `mq-deadline`, HDD `bfq` + read-ahead | `/etc/udev/rules.d/60-ryusupa-iosched.rules` |
| **Batas journald** | `SystemMaxUse=200M`, `RuntimeMaxUse=64M`, `SystemMaxFileSize=50M` | `/etc/systemd/journald.conf.d/99-ryusupa.conf` |
| **ZRAM swap** | zstd, ukuran setengah RAM, priority 100 | `/etc/systemd/zram-generator.conf` |

Detail:

- **CPU Scheduler** — `scx-scheds` diunduh otomatis lewat `pacman` kalau `scx_lavd`/`scx_bpfland` belum ada. Butuh kernel dengan `CONFIG_SCHED_CLASS_EXT` (kernel Arch official modern sudah support). Pilihan Default mematikan `scx.service` dan balik ke scheduler kernel.
- **CPU Governor** — daftar pilihan diambil dari `scaling_available_governors` CPU kamu. Pilihan `Bawaan` melepas aturan Ryusupa (governor aktif tetap sampai reboot).
- **Profil sysctl** — swappiness otomatis nyesuain: 180 kalau swap zram aktif, 10 kalau swap disk. Termasuk tuning TCP low-latency (fastopen, slow_start_after_idle, mtu_probing, rmem/wmem, backlog, keepalive, tw_reuse, rfc1337). Toggle off = file Ryusupa dihapus dan sysctl sistem di-reload.
- **I/O scheduler** — aturan udev langsung di-reload (`udevadm control --reload-rules` + trigger). Ringkasan scheduler disk aktif ditampilkan di kartu.
- **Batas journald** — drop-in journald, journald di-restart otomatis, lalu vacuum ke 200M.
- **ZRAM swap** — deteksi zram aktif (ukuran + algoritma). Kalau belum ada, install `zram-generator` otomatis, tulis konfigurasi, lalu start `systemd-zram-setup@zram0.service`.

> Saat tuning diterapkan, modal progres nunjukin langkah (`1/3`, `2/3`, ...) dan pesan jelas kalau Ryusupa sedang mengunduh paket (`scx-scheds` / `zram-generator`) — jadi nggak dikira hang kalau internet lambat.

### 4. Monitor

Monitor sistem real-time dengan data langsung dari `/proc`, `/sys`, `/etc/passwd`, dan `journalctl` di background thread — tanpa dependency berat.

- **Ringkasan** — kartu CPU usage, Memory, Swap, Uptime + load average; strip pemakaian disk `/`, throughput disk read/write, network RX/TX; grafik riwayat semua core; ringkasan state proses (Running, Sleeping, Disk wait, Zombie, Idle); Top 5 CPU & Top 5 Memory (klik baris langsung buka prosesnya di tabel Processes); Recent Activity log (hover preview, klik detail, salin pesan).
- **Processes** — tabel proses custom dengan filter nama command/user, sorting via tombol atau klik header kolom (klik ulang buat balik arah), detail proses terpilih (PID, user, state, CPU%, MEM, nice, command lengkap), aksi Stop (SIGTERM), Force Kill (SIGKILL) dengan dialog konfirmasi, dan Renice (-20..19).
- **System Log** — panel log internal + warning/error `journalctl` di background; klik baris untuk detail dan salin pesan.
- **Mode CPU** — Per-core (Irix) atau Normalized (Solaris).
- **Refresh adaptif** — 1 detik, 2 detik, atau Pause; hemat repaint saat idle.
- **Panduan** — dialog `F1` berisi penjelasan tampilan, state proses, Stop vs Force Kill, dan daftar shortcut.

#### Shortcut (halaman Monitor)

Tombol shortcut aktif saat kotak filter nggak fokus.

| Tombol | Aksi |
| --- | --- |
| `/` atau `Ctrl+F` | Fokus ke kotak Cari di tampilan Processes |
| `C` / `M` / `P` / `N` | Urutkan CPU / Memory / PID / Command (ulang = balik arah) |
| `X` / `K` / `R` | Stop (SIGTERM) / Force Kill (SIGKILL) / Renice proses terpilih |
| `V` | Ganti tampilan Ringkasan / Processes |
| `L` | Toggle panel System Log |
| `I` | Toggle mode CPU (Per-core / Normalized) |
| `1` / `2` / `0` | Interval refresh 1s / 2s / Pause |
| `Enter` | Buka detail log terpilih (saat log tampil) |
| `Esc` | Hapus filter / lepas fokus / tutup dialog |
| `F1` | Buka / tutup panduan |
| `Q` | Keluar |

---

## Keamanan & Privasi

- **Tanpa telemetry / jaringan tersembunyi.** Ryusupa cuma menyentuh jaringan saat `pacman` mengunduh paket opsional (`scx-scheds`, `zram-generator`) yang kamu pilih.
- **Password sudo diminta sekali** lewat modal di app untuk semua perubahan yang dipilih. Password cuma dikirim ke stdin `sudo` dan **nggak disimpan**; setelah autentikasi, aksi lain memakai sesi sudo yang sama.
- **Konfirmasi sebelum apply** — daftar aksi tuning dan target cleaner ditampilkan dulu sebelum dieksekusi.
- **Hasil per aksi** ditampilkan setelah selesai, termasuk detail error kalau ada yang gagal.
- **Semua file konfigurasi Ryusupa** ditulis ke path yang jelas dan bisa dilepas lewat toggle di halaman Tuning (lihat [File Sistem yang Ditulis](#file-sistem-yang-ditulis)).

---

## Instalasi

### Dari Release (binary siap pakai)

```fish
curl -LO https://github.com/rwetyu912-stack/ryusupa/releases/download/v2.0.0/ryusupa-2.0.0-linux-x86_64.tar.gz
tar -xzf ryusupa-2.0.0-linux-x86_64.tar.gz
install -Dm755 ryusupa-2.0.0-linux-x86_64/ryusupa ~/.local/bin/ryusupa
```

Cek checksum (opsional):

```fish
cd ryusupa-2.0.0-linux-x86_64
sha256sum -c SHA256SUMS
```

### Dari Source (Arch Linux)

Butuh Rust toolchain (`rust` atau rustup) + runtime library desktop standar (`wayland`, `libxkbcommon`, `libx11`, `libgl`).

```fish
sudo pacman -S --needed base-devel rust
git clone https://github.com/rwetyu912-stack/ryusupa.git
cd ryusupa
cargo build --release
install -Dm755 target/release/ryusupa ~/.local/bin/ryusupa
```

### Desktop Entry & Ikon (opsional)

```fish
cd ~/Projects/ryusupa
install -Dm644 packaging/ryusupa.desktop ~/.local/share/applications/ryusupa.desktop
install -Dm644 packaging/ryusupa.svg ~/.local/share/icons/hicolor/scalable/apps/ryusupa.svg
update-desktop-database ~/.local/share/applications
```

Pastikan `~/.local/bin` ada di `PATH`. Kalau nggak, ganti `Exec=ryusupa` di file desktop jadi path absolut.

### Tool opsional

| Tool | Dipakai untuk | Catatan |
| --- | --- | --- |
| `pacman-contrib` (`paccache`) | Cleaner pacman cache | Fallback otomatis ke `pacman -Scc` kalau nggak ada |
| `zram-generator` | Tuning ZRAM | Diinstall otomatis lewat `pacman` saat diaktifkan |
| `scx-scheds` | CPU scheduler sched_ext | Diinstall otomatis lewat `pacman` saat scheduler scx dipilih |

---

## Pemakaian & CLI

```fish
ryusupa              # buka halaman Overview
ryusupa --cleaner    # langsung ke halaman Cleaner
ryusupa --tuning     # langsung ke halaman Tuning
ryusupa --monitor    # langsung ke halaman Monitor
```

Halaman juga bisa dipindah lewat sidebar kiri: `01 Overview`, `02 Cleaner`, `03 Tuning`, `04 Monitor`.

Aksi yang butuh root (cleaner systemd/pacman/orphan, semua tuning) akan minta password sudo lewat modal. Aksi non-root (trash, thumbnail) jalan langsung.

---

## File Sistem yang Ditulis

Semua perubahan root cuma terjadi setelah kamu klik **Terapkan** dan memasukkan password sudo.

| Path | Ditulis saat | Efek / revert |
| --- | --- | --- |
| `/etc/default/scx` | Pilih scheduler scx | `SCX_SCHEDULER=...`; pilih Default = matikan `scx.service` |
| `/etc/systemd/system/ryusupa-cpu-governor.service` | Pilih CPU governor | Oneshot service set governor semua core; pilih Bawaan = disable + hapus unit |
| `/etc/sysctl.d/99-ryusupa.conf` | Toggle profil sysctl | Toggle off = hapus file + `sysctl --system` |
| `/etc/udev/rules.d/60-ryusupa-iosched.rules` | Toggle I/O scheduler | Aturan udev; toggle off = hapus + reload udev |
| `/etc/systemd/journald.conf.d/99-ryusupa.conf` | Toggle batas journald | Drop-in journald; toggle off = hapus + restart journald |
| `/etc/systemd/zram-generator.conf` | Aktifkan ZRAM (kalau belum ada konfigurasi) | Konfigurasi zram-generator zstd setengah RAM |

Journal systemd (cleaner) di-vacuum lewat `journalctl --vacuum-size=100M`, dan cache/orphan dihapus lewat `pacman`/`paccache`.

---

## Build & Ukuran

```fish
cargo check
cargo test          # 20 unit test
cargo build --release
```

Konfigurasi release (`Cargo.toml`): `opt-level = "z"`, LTO, `codegen-units = 1`, `panic = "abort"`, `strip = true`. Binary release sekitar **8.2 MB**.

Dependency utama: `eframe 0.38.1` + `egui 0.38.1` (wgpu, wayland, x11, default fonts) dan `libc`. Tanpa async runtime, tanpa tokio, tanpa framework web. Logo Arch dirender dari masker alpha RLE 128×128 yang di-embed langsung di binary.

---

## Struktur Proyek

```text
ryusupa/
├── src/
│   ├── main.rs      # entry point + opsi window 1120×760 (min 900×620)
│   ├── app.rs       # state aplikasi, modal, task async, polling
│   ├── ui.rs        # tema, sidebar, Overview, Cleaner, Tuning, modal
│   ├── system.rs    # info statis sistem, disk usage, failed units
│   ├── targets.rs   # scan & bersihkan target cleaner + sudo helper
│   ├── tuning.rs    # deteksi & apply tuning (scx, governor, sysctl, udev, journald, zram)
│   └── monitor.rs   # monitor /proc, proses, log, grafik, dialog
├── docs/screenshots/
├── packaging/
│   ├── ryusupa.desktop
│   ├── ryusupa.svg
│   └── ryusupa-icon.rgba
├── CHANGELOG.md
├── Cargo.toml
└── LICENSE
```

---

## Kompatibilitas

- **OS:** Arch Linux vanilla (x86_64). Cocok juga di turunan Arch yang punya `pacman`, `systemd`, dan `journalctl`.
- **Display:** Wayland native dan X11 (dukungan `eframe`/`winit`).
- **GPU:** WebGPU/wgpu (software fallback tetap jalan di GPU lama).
- **Kernel sched_ext:** butuh kernel ≥ 6.12 dengan `CONFIG_SCHED_CLASS_EXT`; kalau nggak ada, pilihan scx di-disable dan Default tetap bisa dipakai.
- **CPU governor:** pilihan mengikuti `scaling_available_governors` CPU masing-masing (bisa beda tiap hardware).
- **Dites di:** Arch Linux, kernel `7.4.0-273-tkg-bore`, Intel Xeon E3-1230 v2, 8 GB RAM, AMD Radeon R5 340X, Wayland (MangoWM), HDD XFS.

---

## Status Pengembangan: Stable

**v2.x = Stable.** Maksudnya:

- Fitur inti (Overview, Cleaner, Tuning, Monitor) udah lengkap dan saling terintegrasi.
- Format file konfigurasi, nama service systemd, dan CLI flag dianggap stabil untuk seri 2.x — nggak ada breaking change yang direncanakan; rilis berikutnya fokus bugfix, polish UI, dan perbaikan kompatibilitas.
- Test suite (`cargo test`), pemeriksaan kompilasi (`cargo check`), dan build release lolos tanpa warning.

Yang masih mungkin berubah sesuai kebutuhan sistem: daftar governor/scheduler tergantung dukungan kernel & CPU, dan penambahan tuning baru bersifat aditif (nggak mengubah perilaku default).

Punya ide fitur atau nemu bug? Buka [Issues](https://github.com/rwetyu912-stack/ryusupa/issues) atau kirim PR.

---

## Changelog

Lihat [CHANGELOG.md](CHANGELOG.md) untuk riwayat rilis lengkap.

- **v2.0.0** — rewrite penuh dari `ruper`: rename package/binary/app id/desktop/ikon/file konfigurasi, migrasi otomatis konfigurasi lama, CLI `--help`/`--version` + validasi argumen, state loading di Overview, parser GPU anti-duplikat, pemotongan teks lebih cepat, dan hardening error handling.
- **v1.1.0** — CPU Governor, batas journald, profil sysctl diperluas (TCP low-latency).
- **v1.0.0** — rilis stabil pertama: monitor sistem terintegrasi penuh (Ringkasan, Processes, System Log, mode CPU, panduan).

---

## Lisensi

[MIT](LICENSE) © 2026 topi

Logo Arch Linux adalah milik proyek Arch Linux dan dipakai di sini sebagai identitas distro.
