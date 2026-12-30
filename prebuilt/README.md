# Prebuilt binaries — Void Linux x86_64 (glibc)

`ryu-apps-void-glibc-x86_64.tar.gz` berisi binary release semua app `ryu*` yang di-build langsung di **Void Linux current x86_64 (glibc)**:

- Toolchain: `rustc 1.100.1`, `cargo 1.100.1`
- Libs: `glibc 2.41`, `gtk4 4.22.5`, `librsvg 2.59.2`, `wayland 1.26.0`, `libxkbcommon 1.13.2`
- Binary: `ryufetch`, `ryuper`, `ryusupa`, `ryumart`, `ryumart-askpass`, `ryulaunch`, `ryumoji`, `ryuway`, `ryushell`, `ryuvid`, `ryufimanager`
- Butuh glibc >= 2.41 (Void current) dan GTK4/librsvg runtime; **tidak untuk Void musl** (installer akan build dari source).

`install.sh` otomatis memakai archive ini di Void glibc x86_64 supaya nggak perlu install Rust/cargo + compile. Kalau gagal smoke test, installer fallback build dari `apps/`. Pakai `./install.sh --from-source` kalau mau paksa build sendiri.

Verifikasi checksum:

```bash
sha256sum -c prebuilt/SHA256SUMS
```
