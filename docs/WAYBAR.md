# Waybar — polish halus (flat orange)

Waybar di repo ini sengaja dipertahankan sebagai bar utama: ringan, stabil,
dan sudah terintegrasi dengan modul `mango/*` lewat IPC MangoWC.

## Filosofi: "feels-like Quickshell, tetap suckless"

Quickshell (Qt/QML) punya animasi spring/easing dan widget transparan yang
mulus. Waybar (GTK/C++) **tidak bisa** meniru animasi penuh tanpa mengganti
toolkit — dan itu berarti menambah dependency besar yang bertentangan dengan
filosofi suckless.

Yang dilakukan di sini adalah **meniru *rasa*-nya saja**, dengan biaya
hampir nol:

| Perilaku | Implementasi | Biaya |
|----------|--------------|-------|
| Hover fade halus | `transition: color/background/border 120ms ease` di `#workspaces button` | 0 dependency, CSS murni |
| Tooltip rapi ala panel | `tooltip { background:#2d120a; border:1px solid #b64c03; }` | CSS, opacity penuh (no blur) |
| Workspace aktif tegas | `font-weight: 900` + garis bawah 2px `#e8810c` | CSS |
| Tanpa glow/shadow | Semua `border-radius:0`, `box-shadow:none` | Sesuai style flat |

Tidak ada `backdrop-filter`, tidak ada blur, tidak ada animasi frame-by-frame.
Itu disengaja supaya tetap ringan di Xeon E3 + Oland XT (dan juga Ryzen Vega).

## Modul

Kiri:
```
mango/workspaces │ custom/host │ mango/window
```

Kanan:
```
network │ custom/notif │ kernel │ cpu │ memory │ clock │
```

- `custom/host` → `whoami@uname -n ~`, dinamis tiap 3600s
- `custom/kernel` → `uname -r` dengan ikon ``
- `custom/cpu` → `~/.local/bin/waybar-cpu` dengan ikon ``
- `memory` → `󰍛 {used:.1f}G`, tooltip `RAM used/total (percentage) swap …`
- `custom/notif` → `~/.local/bin/waybar-notif`, klik = dismiss, klik-kanan = restore
- `network` → tooltip WiFi: `essid · signal% · ifname`
- `clock` → tooltip: `hari, tanggal · jam`

## Warna (dari `orange.png`)

| Peran | Hex |
|---|---|
| Background bar / tooltip | `#2d120a` |
| Teks utama | `#f8d9b6` |
| Aksen, workspace, host, kernel | `#e8810c` |
| Network / CPU | `#e37a0d` |
| Notif / RAM | `#d8670a` |
| Clock | `#cb5902` |
| Separator `│` | `#b64c03` |
| Workspace empty | `#b98567` |
| Urgent | `#eea049` |
| Hover workspace | `#692202` |
