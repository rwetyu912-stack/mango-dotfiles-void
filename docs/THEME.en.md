# Theme sync — one wallpaper, everything follows

Change wallpaper **and** theme in one go:

```bash
set-wallpaper ~/wallpaper/name.png
```

## How it works (manual, but accurate)

1. The script takes the 8 dominant colors from the image via an ImageMagick
   histogram.
2. Colors are mapped per role: `bg`, `text`, `accent`, `net`, `mem`, `clock`,
   `sep`, `empty`, `urgent`, `hover` (`hover` = 25% accent over bg).
3. Text slots (including terminal ANSI) are lightened until their contrast
   against bg reaches ≥ 4.5:1 — so prompts/fastfetch stay readable, not faint.
4. The palette is stored in `~/.config/mango-theme/palette.conf` so the
   script is idempotent (safe to re-run: old → new color replacement).

No guessing: the color order comes from the image's real histogram.

## What syncs

| Target | File | Notes |
|---|---|---|
| Wallpaper | `swaybg.service` | `-m fill`, auto-restart |
| Waybar | `waybar/style.css` | including the bar window `rgba()` background |
| Fuzzel | `fuzzel.ini` | `RRGGBBAA` format |
| MangoWC | `mango/config.conf` | `border_color`, `focus_color`, `urgent_color` |
| Foot | `foot/orange-colors.ini` | `alpha=0.92` (thin transparency + compositor blur) + readable ANSI palette |
| Mako | `mako/config` | bg/text/border |
| GTK3 | `gtk-3.0/orange-colors.css` | per-role `@define-color` |
| GTK4 | `gtk-4.0/gtk.css` | per-role `@define-color` |
| Fish | `fish/colors.fish` | generated, sourced by `config.fish` |
| Swaylock | `swaylock/config` | generated from the palette |
| Papirus folders | `papirus-orange` | `bluegrey` color (user-local, no sudo) |

Notes:

- Running services (Waybar/Mako) are restarted automatically. Already-open
  foot/fish sessions need a reopen/new session to show new colors.
- After `install.sh` on a fresh machine, run `set-wallpaper` once with your
  wallpaper of choice so all colors match its palette.

## Current palette example (`hujan.png`)

| Role | Hex |
|---|---|
| Background | `#05142A` |
| Main text | `#E7DAAC` |
| Accent, workspace, host | `#648D94` |
| Network / CPU | `#4F7A85` |
| Notification / RAM | `#51666C` |
| Clock | `#2A5367` |
| Separator | `#142F4A` |
| Empty workspace | `#A2AC97` |

Dark terminal ANSI slots (`net`/`mem`) are lightened toward the text color
(`#75928F`, `#8A9284`) for foot & fish only, so fastfetch and the prompt stay
clearly readable on the bg.
