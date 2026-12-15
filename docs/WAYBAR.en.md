# Waybar — subtle polish (flat orange)

The Waybar in this repo is intentionally kept as the primary bar: lightweight,
stable, and integrated with `mango/*` modules over MangoWC IPC.

## Philosophy: "feels-like Quickshell, still suckless"

Quickshell (Qt/QML) has spring/easing animations and translucent widgets.
Waybar (GTK/C++) **cannot** reproduce full animation without swapping
toolkits — which means pulling in a large dependency, against the suckless
spirit.

What we do here is **imitate the feel only**, at near-zero cost:

| Behavior | Implementation | Cost |
|----------|----------------|------|
| Smooth hover fade | `transition: color/background/border 120ms ease` on `#workspaces button` | 0 deps, pure CSS |
| Neat Quickshell-like tooltip | `tooltip { background:#2d120a; border:1px solid #b64c03; }` | CSS, fully opaque (no blur) |
| Crisper active workspace | `font-weight: 900` + 2px `#e8810c` underline | CSS |
| No glow/shadow | All `border-radius:0`, `box-shadow:none` | Matches the flat style |

No `backdrop-filter`, no blur, no frame-by-frame animation — deliberately, so
it stays light on the Xeon E3 + Oland XT (and Ryzen Vega too).

## Modules

Left:
```
mango/workspaces │ custom/host │ mango/window
```

Right:
```
network │ custom/notif │ kernel │ cpu │ memory │ clock │
```

- `custom/host` → `whoami@uname -n ~`, refreshed every 3600s
- `custom/kernel` → `uname -r` with `` icon
- `custom/cpu` → `~/.local/bin/waybar-cpu` with `` icon
- `memory` → `󰍛 {used:.1f}G`, tooltip `RAM used/total (percentage) swap …`
- `custom/notif` → `~/.local/bin/waybar-notif`, click = dismiss, right-click = restore
- `network` → WiFi tooltip: `essid · signal% · ifname`
- `clock` → tooltip: `weekday, date · time`

## Colors (from `orange.png`)

| Role | Hex |
|---|---|
| Bar / tooltip background | `#2d120a` |
| Main text | `#f8d9b6` |
| Accent, workspace, host, kernel | `#e8810c` |
| Network / CPU | `#e37a0d` |
| Notification / RAM | `#d8670a` |
| Clock | `#cb5902` |
| Separator `│` | `#b64c03` |
| Empty workspace | `#b98567` |
| Urgent | `#eea049` |
| Workspace hover | `#692202` |
