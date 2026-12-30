#!/usr/bin/env python3
"""Konversi theme ASCII FastCat (JSONC) jadi theme ryufetch (TOML).

Usage: convert_fastcat.py <FastCat-dir> <output-themes-dir> [ryufetch-binary]
"""
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
from collections import Counter

PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"
PNG_MAX_SIDE = 1024

ANSI_RE = re.compile(r"\x1b\[[0-9;]*[A-Za-z]")
SGR_RE = re.compile(r"\x1b\[([0-9;]*)m")
FASTFETCH_COLOR_PH = re.compile(r"\{[#$][^}]*\}")
CONST_RE = re.compile(r"\{\$(\d+)\}")

NAMED_COLORS = {
    "black": "black",
    "red": "red",
    "green": "green",
    "yellow": "yellow",
    "blue": "blue",
    "magenta": "magenta",
    "purple": "magenta",
    "cyan": "cyan",
    "white": "white",
    "gray": "gray",
    "grey": "gray",
    "bright_black": "bright_black",
    "bright_red": "bright_red",
    "bright_green": "bright_green",
    "bright_yellow": "bright_yellow",
    "bright_blue": "bright_blue",
    "bright_magenta": "bright_magenta",
    "bright_purple": "bright_magenta",
    "bright_cyan": "bright_cyan",
    "bright_white": "bright_white",
}


def strip_jsonc(text):
    out = []
    i = 0
    n = len(text)
    in_string = False
    escape = False
    while i < n:
        c = text[i]
        if in_string:
            out.append(c)
            if escape:
                escape = False
            elif c == "\\":
                escape = True
            elif c == '"':
                in_string = False
            i += 1
            continue
        if c == '"':
            in_string = True
            out.append(c)
            i += 1
            continue
        if c == "/" and i + 1 < n and text[i + 1] == "/":
            while i < n and text[i] != "\n":
                i += 1
            continue
        if c == "/" and i + 1 < n and text[i + 1] == "*":
            i += 2
            while i + 1 < n and not (text[i] == "*" and text[i + 1] == "/"):
                i += 1
            i += 2
            continue
        out.append(c)
        i += 1
    return re.sub(r",\s*([}\]])", r"\1", "".join(out))


def is_png_file(path):
    try:
        with open(path, "rb") as f:
            return f.read(8) == PNG_SIGNATURE
    except OSError:
        return False


def png_size(path):
    import struct
    with open(path, "rb") as f:
        head = f.read(24)
    if len(head) < 24 or head[:8] != PNG_SIGNATURE or head[12:16] != b"IHDR":
        raise ValueError(f"PNG tidak valid: {path}")
    return struct.unpack(">II", head[16:24])


def prepare_png(src, dst):
    w, h = png_size(src)
    if w <= PNG_MAX_SIDE and h <= PNG_MAX_SIDE:
        shutil.copyfile(src, dst)
        return True
    tool = shutil.which("magick") or shutil.which("convert")
    if tool:
        res = subprocess.run(
            [tool, src, "-resize", f"{PNG_MAX_SIDE}x{PNG_MAX_SIDE}>", "-strip", dst],
            capture_output=True,
            text=True,
        )
        if res.returncode == 0:
            return True
        print(f"warning: gagal resize {src}: {res.stderr.strip()}", file=sys.stderr)
    else:
        print(f"warning: {src} ({w}x{h}) kegedean dan ImageMagick nggak ada; disalin apa adanya", file=sys.stderr)
    shutil.copyfile(src, dst)
    return True


def toml_str(value):
    return json.dumps(str(value), ensure_ascii=False)


def norm_token(value):
    return re.sub(r"[^a-z0-9]", "", value.lower())


def load_builtin_logos(ryufetch):
    try:
        out = subprocess.check_output([ryufetch, "--list-logos"], text=True)
    except Exception:
        return {}
    mapping = {}
    for line in out.splitlines():
        m = re.match(r"^\d+\)\s+(.*)$", line)
        if not m:
            continue
        names = re.findall(r'"([^"]+)"', m.group(1))
        if not names:
            continue
        canonical = names[0]
        for name in names:
            mapping[norm_token(name)] = canonical
    return mapping


def clean_color(value):
    if value is None:
        return ""
    s = str(value).strip()
    if not s:
        return ""
    lower = s.lower()
    if lower in NAMED_COLORS:
        return NAMED_COLORS[lower]
    if re.fullmatch(r"[0-9;]+", s):
        # 0/39/49 = reset/default, digit tunggal = atribut SGR (bold/dim/...), bukan warna.
        if s in ("0", "39", "49") or (len(s) == 1 and s.isdigit()):
            return ""
        # Normalisasi prefix reset SGR (mis. "0;38;2;r;g;b" -> "38;2;r;g;b").
        s = re.sub(r"^(?:0;)+", "", s)
        if not s or s in ("0", "39", "49"):
            return ""
        return s
    if re.fullmatch(r"#[0-9a-fA-F]{6}", s):
        return s
    return ""


def expand_constants(text, constants):
    if text is None:
        return ""
    text = str(text)

    def repl(m):
        idx = int(m.group(1)) - 1
        if 0 <= idx < len(constants):
            return str(constants[idx])
        return ""

    return CONST_RE.sub(repl, text)


def clean_text(text, constants=None):
    text = expand_constants(text, constants or [])
    text = ANSI_RE.sub("", text)
    text = FASTFETCH_COLOR_PH.sub("", text)
    text = text.replace("{icon}", "")
    return text


def clean_key_text(text, constants=None):
    text = expand_constants(text, constants or [])
    text = ANSI_RE.sub("", text)
    text = FASTFETCH_COLOR_PH.sub("", text)
    return text

def icon_only_key(text):
    if not text:
        return text
    if not re.search(r"[^\W\d_]", text.replace("{icon}", "")) and "(" not in text:
        return text
    lead = re.match(r"^\s*", text).group(0)
    core = text[len(lead):]
    core = re.sub(r"\([^)]*\)", " ", core)
    placeholder = "\x00\x01\x00"
    core = core.replace("{icon}", placeholder)
    core = re.sub(r"[^\W\d_]+", " ", core, flags=re.UNICODE)
    core = re.sub(r"\s+", " ", core).strip()
    core = re.sub(r"(?:^|(?<=\s))[()/\\.,:;_-]+(?=\s|$)", "", core).strip()
    core = re.sub(r"\s+", " ", core)
    if not core or placeholder not in core and not re.sub(
        r"[\u2500-\u257f\s()/\\.,:;_-]+", "", core
    ):
        base = core if core else ""
        core = (base + " {icon}").strip() if base else "{icon}"
    return lead + core.replace(placeholder, "{icon}")


def clean_icon_key(text, constants=None):
    return icon_only_key(clean_key_text(text, constants))


def extract_inline_color(text):
    for m in re.finditer(r"\{#([^}]*)\}", str(text or "")):
        token = m.group(1).strip()
        if not token:
            continue
        low = token.lower()
        if low in ("keys", "separator", "title", "output", "icon"):
            continue
        if token.isdigit() and len(token) == 1:
            continue
        mapped = clean_color(token)
        if mapped:
            return mapped
    return ""


def extract_ansi_color(text):
    for m in SGR_RE.finditer(str(text or "")):
        parts = [p for p in m.group(1).split(";") if p != ""]
        i = 0
        while i < len(parts):
            p = parts[i]
            if p == "38":
                if i + 2 < len(parts) and parts[i + 1] == "5":
                    return f"38;5;{parts[i + 2]}"
                if i + 4 < len(parts) and parts[i + 1] == "2":
                    return f"38;2;{parts[i + 2]};{parts[i + 3]};{parts[i + 4]}"
                i += 1
                continue
            if p.isdigit():
                v = int(p)
                if 30 <= v <= 37 or 90 <= v <= 97:
                    return str(v)
            i += 1
    return ""


def logo_color(logo_cfg):
    if not isinstance(logo_cfg, dict):
        return ""
    color = logo_cfg.get("color")
    if isinstance(color, dict):
        items = sorted(
            color.items(),
            key=lambda kv: (0, int(kv[0])) if str(kv[0]).isdigit() else (1, str(kv[0])),
        )
        for _, value in items:
            mapped = clean_color(value)
            if mapped:
                return mapped
    elif color:
        return clean_color(color)
    return ""


def parse_display_colors(display):
    out = {}

    def put(key, raw):
        if isinstance(raw, str):
            mapped = clean_color(raw)
            if mapped:
                out[key] = mapped

    dc = display.get("color")
    if isinstance(dc, str):
        put("key", dc)
    elif isinstance(dc, dict):
        for k, v in dc.items():
            kl = str(k).lower()
            if kl in ("keys", "key"):
                put("key", v)
            elif kl in ("output", "value", "values"):
                put("output", v)
            elif kl in ("separator", "sep"):
                put("separator", v)
            elif kl == "title":
                put("title", v)
            elif kl == "logo":
                put("logo", v)
    dk = display.get("key")
    if isinstance(dk, dict):
        put("key", dk.get("color"))
    return out


def parse_title_inline_colors(fmt):
    colors = {"user": "", "at": "", "host": ""}
    cur = ""
    tokens = re.split(
        r"(\x1b\[[0-9;]*[A-Za-z]|\{#[^}]*\}|\{user-name-colored\}|\{host-name-colored\}"
        r"|\{at-symbol-colored\}|\{user-name\}|\{host-name\}|\{user-shell\}"
        r"|\{user\}|\{host\}|\{[1-8]\}|@)",
        fmt or "",
    )
    seen_user = False
    for tok in tokens:
        if not tok:
            continue
        if tok.startswith("\x1b["):
            outer = extract_ansi_color(tok)
            if outer:
                cur = outer
            elif tok.endswith("m") and re.search(r"(?:^|\[|;)(?:0|39|49)(?:;|m)", tok[1:]):
                cur = ""
            continue
        if tok.startswith("{#"):
            name = tok[2:-1].strip()
            low = name.lower()
            if (
                not name
                or low in ("keys", "separator", "title", "output", "icon")
                or (name.isdigit() and len(name) == 1)
            ):
                cur = ""
            else:
                cur = clean_color(name)
        elif tok in ("{user-name}", "{user}", "{user-name-colored}", "{1}", "{6}"):
            if not colors["user"]:
                colors["user"] = cur
            seen_user = True
        elif tok in ("{host-name}", "{host}", "{host-name-colored}", "{2}", "{8}"):
            if not colors["host"]:
                colors["host"] = cur
        elif tok in ("{7}",):
            if not colors["at"]:
                colors["at"] = cur
        elif tok == "@" and seen_user:
            if not colors["at"]:
                colors["at"] = cur
    return colors


def fastfetch_title_text(fmt, constants):
    text = expand_constants(fmt or "{user-name}@{host-name}", constants)
    text = ANSI_RE.sub("", text)
    text = FASTFETCH_COLOR_PH.sub("", text)
    for token, repl in (
        ("{user-name-colored}", "{user}"),
        ("{host-name-colored}", "{host}"),
        ("{at-symbol-colored}", "@"),
        ("{user-name}", "{user}"),
        ("{host-name}", "{host}"),
    ):
        text = text.replace(token, repl)
    numeric = {
        "1": "{user}",
        "2": "{host}",
        "6": "{user}",
        "7": "@",
        "8": "{host}",
    }
    text = re.sub(
        r"\{(\d+)\}",
        lambda m: numeric.get(m.group(1), m.group(0)),
        text,
    )
    return text


def fastfetch_datetime_format(fmt):
    if not isinstance(fmt, str) or not fmt:
        return ""
    token_map = {
        "1": "%Y",
        "year": "%Y",
        "2": "%y",
        "year-short": "%y",
        "3": "%-m",
        "month": "%-m",
        "4": "%m",
        "month-pretty": "%m",
        "5": "%B",
        "month-name": "%B",
        "6": "%b",
        "month-name-short": "%b",
        "7": "%V",
        "week": "%V",
        "8": "%A",
        "weekday": "%A",
        "9": "%a",
        "weekday-short": "%a",
        "10": "%j",
        "day-in-year": "%j",
        "11": "%-d",
        "day-in-month": "%-d",
        "12": "%w",
        "day-in-week": "%w",
        "13": "%-H",
        "hour": "%-H",
        "14": "%H",
        "hour-pretty": "%H",
        "15": "%-I",
        "hour-12": "%-I",
        "16": "%I",
        "hour-12-pretty": "%I",
        "17": "%-M",
        "minute": "%-M",
        "18": "%M",
        "minute-pretty": "%M",
        "19": "%-S",
        "second": "%-S",
        "20": "%S",
        "second-pretty": "%S",
        "21": "%:z",
        "offset-from-utc": "%:z",
        "22": "%Z",
        "timezone-name": "%Z",
        "23": "%d",
        "day-pretty": "%d",
        "24": "%p",
        "am-pm": "%p",
    }
    text = fmt.replace("%", "%%")
    return re.sub(
        r"\{([0-9]+|[a-z0-9-]+)\}",
        lambda m: token_map.get(m.group(1), m.group(0)),
        text,
    )


def resolve_logo(logo_cfg, src_theme_dir, slug, builtin_map, category):
    fallback = "Linux_small" if category == "small" else "Tux"

    def from_source(source):
        if not isinstance(source, str) or not source.strip():
            return None
        source = source.strip()
        candidate = os.path.join(src_theme_dir, os.path.basename(source))
        if os.path.isfile(candidate):
            if is_png_file(candidate):
                return (f"ryucat-{slug}", candidate)
            with open(candidate, "rb") as f:
                data = f.read(4096)
            if b"\x00" not in data:
                return (f"ryucat-{slug}", candidate)
        key = norm_token(source)
        if key in builtin_map:
            return (builtin_map[key], None)
        lower = source.lower()
        if lower in ("none", "auto"):
            return ("none" if lower == "none" else fallback, None)
        if lower in ("small",):
            return ("small", None)
        return None

    if logo_cfg is None:
        return (fallback, None)
    if isinstance(logo_cfg, str):
        return from_source(logo_cfg) or (fallback, None)
    if isinstance(logo_cfg, dict):
        if isinstance(logo_cfg.get("source"), str):
            return from_source(logo_cfg["source"]) or (fallback, None)
        ltype = logo_cfg.get("type")
        if isinstance(ltype, str) and ltype.strip():
            lower = ltype.strip().lower()
            if lower == "none":
                return ("none", None)
            if lower == "small":
                return ("small", None)
            if lower == "auto":
                return (fallback, None)
            if lower != "file":
                return from_source(ltype) or (fallback, None)
        return (fallback, None)
    return (fallback, None)


def slugify(name):
    slug = re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")
    return slug or "theme"


def module_sort_key(name):
    m = re.fullmatch(r"custom(\d+)", name)
    if m:
        return ("custom", int(m.group(1)))
    return (name, 0)


def convert_theme(src_theme_dir, dst_theme_dir, slug, builtin_map, supported, category):
    cfg_path = os.path.join(src_theme_dir, "config.jsonc")
    with open(cfg_path, encoding="utf-8", errors="replace") as f:
        raw = f.read()
    try:
        cfg = json.loads(strip_jsonc(raw))
    except Exception as exc:
        print(f"skip {cfg_path}: {exc}", file=sys.stderr)
        return False

    logo_cfg = cfg.get("logo")
    logo_value, custom_logo_file = resolve_logo(
        logo_cfg, src_theme_dir, slug, builtin_map, category
    )
    has_logo_file = custom_logo_file is not None
    logo_is_image = has_logo_file and is_png_file(custom_logo_file)
    logo_width = 0
    logo_height = 0
    if isinstance(logo_cfg, dict):
        for field in ("width", "height"):
            try:
                val = int(logo_cfg.get(field, 0))
            except Exception:
                val = 0
            if val > 0:
                if field == "width":
                    logo_width = val
                else:
                    logo_height = val
    if logo_is_image:
        logo_lines = ["[logo]", f"source = {toml_str(logo_value)}"]
        if logo_width:
            logo_lines.append(f"width = {logo_width}")
        if logo_height:
            logo_lines.append(f"height = {logo_height}")
    else:
        logo_lines = [f"logo = {toml_str(logo_value)}"]
    if isinstance(logo_cfg, dict) and isinstance(logo_cfg.get("padding"), dict):
        pad = logo_cfg["padding"]
        vals = {
            k: int(pad.get(k, default))
            for k, default in (("top", 0), ("left", 0), ("right", 4), ("bottom", 0))
        }
    else:
        vals = {"top": 0, "left": 0, "right": 4, "bottom": 0}

    display = cfg.get("display") if isinstance(cfg.get("display"), dict) else {}
    constants = display.get("constants")
    if not isinstance(constants, list):
        constants = []
    constants = [str(c) for c in constants]
    separator_raw = display.get("separator", ": ")
    if not isinstance(separator_raw, str):
        separator_raw = ": "
    separator = clean_text(separator_raw, constants)
    key_cfg = display.get("key") if isinstance(display.get("key"), dict) else {}
    key_width = key_cfg.get("width", display.get("keyWidth", 0))
    try:
        key_width = max(0, int(key_width))
    except Exception:
        key_width = 0
    if key_width <= 0:
        # FastCat width 0 = tanpa padding; ryufetch width 0 = auto align.
        # Pakai 1 supaya label lebih lebar nggak dipadding (spacing asli FastCat).
        key_width = 1
    key_type = ""
    raw_key_type = key_cfg.get("type")
    if isinstance(raw_key_type, str):
        kt = raw_key_type.strip().lower()
        if kt in ("string", "text", "key"):
            key_type = "string"
        elif kt == "icon":
            key_type = "icon"
        elif kt == "both":
            key_type = "both"
    display_colors = parse_display_colors(display)
    if not display_colors.get("separator"):
        sep_col = extract_ansi_color(separator_raw) or extract_inline_color(separator_raw)
        if sep_col:
            display_colors["separator"] = sep_col

    modules = []
    keys = {}
    module_key_colors = {}
    module_value_colors = {}
    title_parts = {"user": "", "at": "", "host": ""}
    customs = []
    mount = "/"
    colors_symbol = ""
    colors_padding_left = 0
    colors_padding_right = 0
    datetime_format = ""

    def remember_key(module, col):
        if col and module not in module_key_colors:
            module_key_colors[module] = col

    def remember_value(module, col):
        if col and module not in module_value_colors:
            module_value_colors[module] = col

    def add_custom(kind, key_text, value_text, key_col, val_col=""):
        custom_idx = len(customs)
        customs.append((kind, key_text, value_text))
        module = f"custom{custom_idx}"
        modules.append(module)
        remember_key(module, key_col)
        remember_value(module, val_col)
        return module

    for item in cfg.get("modules", []):
        if isinstance(item, str):
            name = item.strip().lower()
            obj = {}
        elif isinstance(item, dict):
            name = str(item.get("type", "")).strip().lower()
            obj = item
        else:
            continue
        if not name:
            continue

        if name == "command":
            raw_text = obj.get("text") or obj.get("format") or ""
            text = clean_text(raw_text, constants)
            if not text:
                continue
            raw_key = obj.get("key") if isinstance(obj.get("key"), str) else ""
            key_text = clean_icon_key(raw_key, constants)
            add_custom(
                "key",
                key_text,
                text,
                clean_color(obj.get("keyColor") or obj.get("keycolor"))
                or extract_inline_color(raw_key)
                or extract_ansi_color(raw_key),
                clean_color(
                    obj.get("outputColor") or obj.get("valueColor") or obj.get("valuecolor")
                )
                or extract_ansi_color(raw_text),
            )
            continue

        if name == "custom":
            raw_fmt = obj.get("format")
            if not isinstance(raw_fmt, str):
                raw_fmt = obj.get("text")
            if not isinstance(raw_fmt, str):
                raw_fmt = ""
            raw_key = obj.get("key") if isinstance(obj.get("key"), str) else ""
            key_text = clean_icon_key(raw_key, constants)
            if raw_fmt.strip():
                value_text = clean_text(raw_fmt, constants)
                kind = "value"
            elif raw_key.strip():
                # Custom key-only (mis. border box): jadikan value line.
                value_text = clean_text(raw_key, constants)
                key_text = ""
                kind = "value"
            else:
                continue
            if not value_text:
                continue
            add_custom(
                kind,
                key_text,
                value_text,
                clean_color(obj.get("keyColor") or obj.get("keycolor"))
                or extract_inline_color(raw_key)
                or extract_ansi_color(raw_key),
                clean_color(
                    obj.get("outputColor") or obj.get("valueColor") or obj.get("valuecolor")
                )
                or extract_ansi_color(raw_fmt)
                or extract_inline_color(raw_fmt),
            )
            continue

        if name == "separator":
            modules.append("separator")
            continue

        if name == "colors":
            sym = obj.get("symbol")
            if isinstance(sym, str) and sym.strip():
                colors_symbol = sym.strip().lower()
            try:
                pad_l = int(obj.get("paddingLeft", 0))
                pad_r = int(obj.get("paddingRight", 0))
            except Exception:
                pad_l = pad_r = 0
            if pad_l > 0:
                colors_padding_left = pad_l
            if pad_r > 0:
                colors_padding_right = pad_r

        if name == "title":
            raw_key = obj.get("key") if isinstance(obj.get("key"), str) else ""
            raw_fmt = obj.get("format") if isinstance(obj.get("format"), str) else ""
            key_col = (
                clean_color(obj.get("keyColor") or obj.get("keycolor"))
                or extract_inline_color(raw_key)
                or extract_ansi_color(raw_key)
            )
            parts = {"user": "", "at": "", "host": ""}
            color_cfg = obj.get("color")
            if isinstance(color_cfg, dict):
                for ck, cv in color_cfg.items():
                    mapped = clean_color(cv)
                    if not mapped:
                        continue
                    kl = str(ck).lower()
                    if kl in ("user", "user-name", "user_name"):
                        parts["user"] = mapped
                    elif kl in ("at", "at_symbol", "at-symbol"):
                        parts["at"] = mapped
                    elif kl in ("host", "host-name", "host_name"):
                        parts["host"] = mapped
            inline = parse_title_inline_colors(raw_fmt)
            for p in ("user", "at", "host"):
                if not parts[p] and inline.get(p):
                    parts[p] = inline[p]
            if key_col:
                for p in ("user", "at", "host"):
                    if not parts[p]:
                        parts[p] = key_col
            title_text = fastfetch_title_text(raw_fmt, constants)
            key_text = clean_icon_key(raw_key, constants)
            out_col = clean_color(
                obj.get("outputColor") or obj.get("valueColor") or obj.get("valuecolor")
            )
            if key_text and title_text.strip():
                if not out_col:
                    out_col = parts["user"] or parts["host"] or parts["at"] or key_col
                add_custom("value", key_text, title_text, key_col, out_col)
                continue
            if title_text == "{user}":
                modules.append("user")
                remember_key("user", key_col)
                remember_value("user", out_col)
                continue
            if title_text == "{host}":
                modules.append("host")
                remember_key("host", key_col)
                remember_value("host", out_col)
                continue
            if title_text == "{user}@{host}":
                modules.append("title")
                for p in ("user", "at", "host"):
                    if parts[p] and not title_parts[p]:
                        title_parts[p] = parts[p]
                continue
            if title_text.strip():
                if not out_col:
                    out_col = parts["user"] or parts["at"] or parts["host"] or key_col
                add_custom("value", "", title_text, "", out_col)
            continue

        if name == "disk":
            raw_fmt = obj.get("format") if isinstance(obj.get("format"), str) else ""
            raw_key = obj.get("key") if isinstance(obj.get("key"), str) else ""
            key_text = clean_icon_key(raw_key, constants)
            if "{days}" in raw_fmt or "os age" in key_text.lower():
                folder = obj.get("folders")
                if not isinstance(folder, str) or not folder.startswith("/"):
                    folder = "/"
                fmt = raw_fmt if raw_fmt else "{days} days"
                printf_fmt = fmt.replace("%", "%%").replace("{days}", "%s")
                cmd = (
                    f"p={shlex.quote(folder)}; "
                    'b=$(stat -c %W "$p" 2>/dev/null || echo 0); '
                    'case "$b" in ""|*[!0-9]*) b=0;; esac; '
                    'if [ "$b" -le 0 ]; then b=$(stat -c %Z "$p" 2>/dev/null || date +%s); fi; '
                    f'd=$(( ($(date +%s) - b) / 86400 )); printf {shlex.quote(printf_fmt)} "$d"'
                )
                key_col = (
                    clean_color(obj.get("keyColor") or obj.get("keycolor"))
                    or extract_inline_color(raw_key)
                    or extract_ansi_color(raw_key)
                )
                out_col = clean_color(
                    obj.get("outputColor") or obj.get("valueColor") or obj.get("valuecolor")
                )
                add_custom("key", key_text, cmd, key_col, out_col)
                continue

        if name == "gpu":
            raw_fmt = obj.get("format") if isinstance(obj.get("format"), str) else ""
            raw_key = obj.get("key") if isinstance(obj.get("key"), str) else ""
            key_text = clean_icon_key(raw_key, constants)
            if (
                "{3}" in raw_fmt
                or "{driver}" in raw_fmt
                or "driver" in key_text.lower()
            ):
                cmd = (
                    'for f in /sys/class/drm/card*/device/uevent; do '
                    '[ -r "$f" ] || continue; '
                    'd=$(sed -n "s/^DRIVER=//p" "$f" | head -n 1); '
                    '[ -n "$d" ] && { printf "%s\\n" "$d"; break; }; '
                    "done"
                )
                key_col = (
                    clean_color(obj.get("keyColor") or obj.get("keycolor"))
                    or extract_inline_color(raw_key)
                    or extract_ansi_color(raw_key)
                )
                out_col = clean_color(
                    obj.get("outputColor") or obj.get("valueColor") or obj.get("valuecolor")
                )
                add_custom("key", key_text, cmd, key_col, out_col)
                continue

        if name not in supported:
            continue

        if name == "datetime":
            fmt = obj.get("format")
            if isinstance(fmt, str) and fmt.strip() and not datetime_format:
                mapped = fastfetch_datetime_format(fmt.strip())
                if mapped:
                    datetime_format = mapped

        modules.append(name)
        raw_key = obj.get("key") if isinstance(obj.get("key"), str) else ""
        if raw_key:
            cleaned_key = clean_icon_key(raw_key, constants)
            if cleaned_key:
                keys.setdefault(name, cleaned_key)
        key_col = (
            clean_color(obj.get("keyColor") or obj.get("keycolor"))
            or extract_inline_color(raw_key)
            or extract_ansi_color(raw_key)
        )
        val_col = clean_color(
            obj.get("outputColor") or obj.get("valueColor") or obj.get("valuecolor")
        )
        remember_key(name, key_col)
        remember_value(name, val_col)

    if not modules and not customs:
        modules = ["os", "kernel", "cpu", "memory"]

    lines = []
    lines.append("# Theme ryucat hasil port dari FastCat (MIT, m3tozz/FastCat).")
    lines.append("# Generate otomatis oleh tools/convert_fastcat.py; edit manual boleh.")
    lines.append("")
    lines.append("modules = [")
    row = "  "
    for m in modules:
        chunk = f"{toml_str(m)}, "
        if len(row) + len(chunk) > 96:
            lines.append(row.rstrip())
            row = "  "
        row += chunk
    if row.strip():
        lines.append(row.rstrip().rstrip(","))
    lines.append("]")
    lines.append("")
    lines.extend(logo_lines)
    lines.append("")
    lines.append("[logo_padding]")
    for k in ("top", "left", "right", "bottom"):
        lines.append(f"{k} = {vals[k]}")
    lines.append("")
    lines.append("[display]")
    lines.append(f"separator = {toml_str(separator)}")
    if key_type:
        lines.append(f"key_type = {toml_str(key_type)}")
    if key_width:
        lines.append(f"key_width = {key_width}")
    if colors_symbol and colors_symbol != "block":
        lines.append(f"colors_symbol = {toml_str(colors_symbol)}")
    if colors_padding_left:
        lines.append(f"colors_padding_left = {colors_padding_left}")
    if colors_padding_right:
        lines.append(f"colors_padding_right = {colors_padding_right}")
    lines.append("")

    color_entries = []
    key_fallback = display_colors.get("key", "")
    if not key_fallback and module_key_colors:
        mode = Counter(module_key_colors.values()).most_common(1)
        if mode:
            key_fallback = mode[0][0]
    if key_fallback:
        color_entries.append(("key", key_fallback))
    for part in ("user", "at", "host"):
        if title_parts[part]:
            color_entries.append((f"title_{part}", title_parts[part]))
    if display_colors.get("title"):
        color_entries.append(("title", display_colors["title"]))
    if display_colors.get("output"):
        color_entries.append(("output", display_colors["output"]))
    if display_colors.get("separator"):
        color_entries.append(("separator", display_colors["separator"]))
    lc = logo_color(logo_cfg) or display_colors.get("logo", "")
    if lc:
        color_entries.append(("logo", lc))

    if color_entries:
        lines.append("[colors]")
        for k, v in color_entries:
            lines.append(f"{k} = {toml_str(v)}")
        lines.append("")

    if module_key_colors:
        lines.append("[colors.modules]")
        for k in sorted(module_key_colors, key=module_sort_key):
            lines.append(f"{k} = {toml_str(module_key_colors[k])}")
        lines.append("")

    if module_value_colors:
        lines.append("[colors.values]")
        for k in sorted(module_value_colors, key=module_sort_key):
            lines.append(f"{k} = {toml_str(module_value_colors[k])}")
        lines.append("")

    if keys:
        lines.append("[keys]")
        for k in sorted(keys):
            lines.append(f"{k} = {toml_str(keys[k])}")
        lines.append("")

    if mount:
        lines.append("[disk]")
        lines.append(f"mount = {toml_str(mount)}")
        lines.append("")

    if datetime_format:
        lines.append("[datetime]")
        lines.append(f"format = {toml_str(datetime_format)}")
        lines.append("")

    for kind, key, text in customs:
        lines.append("[[custom]]")
        if key:
            lines.append(f"key = {toml_str(key)}")
        if kind == "key":
            lines.append(f"command = {toml_str(text)}")
        else:
            lines.append(f"value = {toml_str(text)}")
        lines.append("")

    text = "\n".join(lines).rstrip() + "\n"
    os.makedirs(dst_theme_dir, exist_ok=True)
    with open(os.path.join(dst_theme_dir, "config.toml"), "w", encoding="utf-8") as f:
        f.write(text)
    dst_logo_txt = os.path.join(dst_theme_dir, "logo.txt")
    dst_logo_png = os.path.join(dst_theme_dir, "logo.png")
    if has_logo_file and logo_is_image:
        prepare_png(custom_logo_file, dst_logo_png)
        if os.path.isfile(dst_logo_txt):
            os.remove(dst_logo_txt)
    elif has_logo_file:
        shutil.copyfile(custom_logo_file, dst_logo_txt)
        if os.path.isfile(dst_logo_png):
            os.remove(dst_logo_png)
    else:
        for path in (dst_logo_txt, dst_logo_png):
            if os.path.isfile(path):
                os.remove(path)
    return True


def main():
    if len(sys.argv) < 3:
        print(__doc__, file=sys.stderr)
        return 2
    fastcat = sys.argv[1]
    out = sys.argv[2]
    ryufetch = sys.argv[3] if len(sys.argv) > 3 else "ryufetch"
    builtin = load_builtin_logos(ryufetch)
    supported = set("""
        title separator os host bios bootmgr board chassis kernel initsystem uptime loadavg
        processes packages shell editor display brightness monitor lm de wm wmtheme theme icons
        font cursor wallpaper terminal terminalfont terminalsize terminaltheme cpu cpucache cpuusage
        gpu top codec memory physicalmemory swap disk btrfs zpool battery poweradapter powerprofile
        player media publicip localip dns wifi datetime locale vulkan opencl users bluetooth
        bluetoothradio sound camera gamepad mouse keyboard npu weather netio diskio physicaldisk tpm
        version user custom break colors
    """.split())

    categories = [
        ("Small-Themes", "small"),
        ("Large-Themes", "large"),
        ("Visuals-Themes", "visuals"),
    ]
    total = 0
    for src_cat, dst_cat in categories:
        src_root = os.path.join(fastcat, src_cat)
        if not os.path.isdir(src_root):
            continue
        for theme in sorted(os.listdir(src_root), key=str.lower):
            src_theme = os.path.join(src_root, theme, "fastfetch")
            if not os.path.isdir(src_theme):
                continue
            slug = f"{dst_cat}-{slugify(theme)}"
            dst = os.path.join(out, dst_cat, theme)
            if convert_theme(src_theme, dst, slug, builtin, supported, dst_cat):
                total += 1
                print(f"ok {dst_cat}/{theme}")
    print(f"converted {total} themes ke {out}")


if __name__ == "__main__":
    raise SystemExit(main())
