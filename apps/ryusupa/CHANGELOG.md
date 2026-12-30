# Changelog

Semua perubahan penting pada ryusupa dicatat di sini. Format mengikuti [Keep a Changelog](https://keepachangelog.com/) dan versi mengikuti [Semantic Versioning](https://semver.org/).

## [2.0.0] - 2026-12-25

### Changed
- Rewrite penuh dari `ruper`: package/binary `ryusupa`, app id & WM class `ryusupa`, folder `~/Projects/ryusupa`, desktop entry + ikon + logo baru.
- File konfigurasi sistem pindah ke nama `ryusupa` (`/etc/sysctl.d/99-ryusupa.conf`, `/etc/udev/rules.d/60-ryusupa-iosched.rules`, `/etc/systemd/journald.conf.d/99-ryusupa.conf`, `/etc/systemd/system/ryusupa-cpu-governor.service`).
- Konfigurasi lama `ruper` tetap terdeteksi saat `detect()` dan dibersihkan/dimigrasi otomatis waktu tuning diterapkan atau dimatikan.

### Added
- CLI flags `--overview`, `--help`/`-h`, `--version`/`-V`, plus validasi argumen tidak dikenal (exit code 2).
- Indikator loading di halaman Overview selama info statis/disk/failed units masih diambil di background.
- Unit test CLI, pemotongan teks (`fit_text`), dan kompatibilitas parser governor unit lama.

### Fixed
- Duplikat nama GPU di `detect_gpu` sekarang di-filter untuk semua kemunculan, bukan cuma yang bersebelahan.
- `fit_text` pakai binary search (lebih cepat untuk teks panjang) dan aman untuk karakter multibyte.
- Hardening error handling di task cleaner/tuning (channel putus tidak bikin UI macet).

## [1.1.1] - 2026-12-24

### Changed
- Modal proses tuning sekarang pakai judul `Menerapkan tuning...` dan menampilkan langkah (`1/3`, `2/3`, ...) beserta pesan spesifik per aksi.
- Pesan progres menyebutkan kalau Ryusupa sedang mengunduh paket `scx-scheds` atau `zram-generator` (butuh internet), plus catatan biar nggak dikira hang.
- Konfirmasi tuning dan modal password menegaskan bahwa password sudo cukup diminta sekali untuk semua perubahan.
- Hint `scx-scheds` / `zram-generator` di halaman Tuning diperjelas bahwa paket diunduh otomatis saat diterapkan.
- Baris log di Monitor (termasuk Recent Activity) sekarang menampilkan tooltip preview pesan lengkap saat hover, kursor pointer, dan header hint `hover preview · klik detail`.

### Added
- Unit test untuk pesan progres aksi (deteksi kebutuhan unduh paket).

## [1.1.0] - 2026-12-24

### Added
- Kartu **CPU Governor** di halaman Tuning: pilih governor cpufreq (`performance`, `schedutil`, `ondemand`, `conservative`, `powersave`, sesuai CPU) untuk semua core, persisten lewat `/etc/systemd/system/ryusupa-cpu-governor.service`.
- Toggle **Batasi log journald**: drop-in `/etc/systemd/journald.conf.d/99-ryusupa.conf` (`SystemMaxUse=200M`, `RuntimeMaxUse=64M`, `SystemMaxFileSize=50M`).
- Profil sysctl desktop diperluas dengan tuning TCP low-latency (fastopen, slow_start_after_idle, mtu_probing, rmem/wmem, backlog, keepalive, tw_reuse, rfc1337, ephemeral port).
- Unit test untuk parser unit governor, urutan pilihan governor, dan profil journald.

### Changed
- Stat card `GOVERNOR` menampilkan status `diatur Ryusupa` kalau service governor aktif.
- Versi naik ke `1.0.0` → `1.1.0`.

## [1.0.0] - 2026-12-24

### Added
- Monitor sistem terintegrasi sebagai halaman 4:
  - **Ringkasan live**: CPU, memory, swap, uptime, load average, disk `/`, throughput disk & jaringan, grafik semua core, process states, Top 5 CPU/MEM yang bisa diklik, Recent Activity.
  - **Processes**: filter `/` atau `Ctrl+F`, sorting via tombol/header kolom dengan indikator arah, Stop (SIGTERM), Force Kill (SIGKILL) dengan konfirmasi, Renice, detail proses terpilih.
  - **System Log**: log internal + `journalctl` warning/error, detail dan salin pesan.
  - Mode CPU Per-core/Normalized, refresh 1s/2s/Pause, panduan `F1`.
- Desktop entry dengan action `Cleaner`, `Tuning`, dan `Monitor`.

### Changed
- Rilis stabil pertama (`1.0.0`); RushManager standalone dipensiunkan dan fiturnya diadaptasi ke tema Ryusupa.
- Pintasan buka cepat halaman: `--cleaner`, `--tuning`, `--monitor`.

## [0.3.1] - sebelumnya

### Changed
- Overview hanya menampilkan spesifikasi & kondisi sistem.
- Logo Arch Linux diperbesar (200 px), teks di bawah logo dihapus.
- Kartu `System` dan `Spesifikasi` digabung jadi satu kartu dengan urutan hardware → sistem → failed units.

## [0.1.0 - 0.3.0] - sebelumnya

### Added
- Halaman **Overview** dengan spesifikasi sistem, logo Arch Linux, status failed systemd units.
- Halaman **Cleaner**: Trash, Thumbnail cache, Pacman package cache, Systemd journal, Orphan packages.
- Halaman **Tuning**: CPU scheduler sched_ext (`scx_lavd`, `scx_bpfland`), profil sysctl desktop, I/O scheduler udev, ZRAM swap.
- Modal password sudo di app (password dikirim via stdin `sudo`, tidak disimpan) dan konfirmasi sebelum apply.
