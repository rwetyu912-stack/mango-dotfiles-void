use std::collections::HashSet;
use std::ffi::{CStr, CString};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use crate::types::{group_from_desktop_categories, App, Category};

fn getenv_nonempty(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn truncate_string(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

struct Locale {
    lang: Vec<u8>,
    country: Vec<u8>,
}

fn current_locale() -> Locale {
    let mut loc = Locale {
        lang: Vec::new(),
        country: Vec::new(),
    };
    let Some(raw) = getenv_nonempty("LC_ALL")
        .or_else(|| getenv_nonempty("LC_MESSAGES"))
        .or_else(|| getenv_nonempty("LANG"))
    else {
        return loc;
    };
    let mut tag = raw.as_str();
    if let Some(i) = tag.find(|c| c == '.' || c == '@') {
        tag = &tag[..i];
    }
    let sep = tag.find(|c| c == '_' || c == '-');
    let lang_part = match sep {
        Some(i) => &tag[..i],
        None => tag,
    };
    if lang_part == "C" || lang_part == "POSIX" {
        return loc;
    }
    if !lang_part.is_empty() && lang_part.len() <= 32 {
        loc.lang = lang_part.as_bytes().iter().map(|b| b.to_ascii_lowercase()).collect();
    }
    if let Some(i) = sep {
        let mut country_part = &tag[i + 1..];
        if let Some(j) = country_part.find('@') {
            country_part = &country_part[..j];
        }
        if !country_part.is_empty() && country_part.len() <= 16 {
            loc.country = country_part
                .as_bytes()
                .iter()
                .map(|b| b.to_ascii_uppercase())
                .collect();
        }
    }
    loc
}

fn locale_rank(key: &str, loc: &Locale) -> u8 {
    if loc.lang.is_empty() {
        return 0;
    }
    let mut base = key;
    let mut country: &str = "";
    if let Some(i) = base.find('@') {
        base = &base[..i];
    }
    if let Some(i) = base.find(|c| c == '_' || c == '-') {
        country = &base[i + 1..];
        base = &base[..i];
    }
    if base.len() != loc.lang.len() {
        return 0;
    }
    for (a, b) in base.bytes().zip(loc.lang.iter()) {
        if a.to_ascii_lowercase() != *b {
            return 0;
        }
    }
    if country.is_empty() {
        return 1;
    }
    if country.len() == loc.country.len() {
        let same = country.bytes().zip(loc.country.iter()).all(|(a, b)| a.to_ascii_uppercase() == *b);
        if same {
            return 3;
        }
    }
    0
}

fn append_unescaped(list: &mut String, val: &str) {
    let mut chars = val.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            if let Some(next) = chars.next() {
                let esc = match next {
                    's' => ' ',
                    'n' => '\n',
                    't' => '\t',
                    'r' => '\r',
                    '\\' => '\\',
                    other => other,
                };
                list.push(esc);
            } else {
                list.push('\\');
            }
        } else {
            list.push(ch);
        }
    }
}

fn pick_strings(localized: &str, base: &str) -> String {
    if localized.is_empty() {
        base.to_string()
    } else {
        localized.to_string()
    }
}

fn list_contains_token(list: &str, token: &str, sep: char) -> bool {
    list.split(sep).any(|raw| {
        let t = raw.trim_matches(|c| c == ' ' || c == '\t');
        t == token
    })
}

fn current_desktop_in_list(list: &str, xdg_current: &str) -> bool {
    xdg_current
        .split(':')
        .any(|desktop| !desktop.is_empty() && list_contains_token(list, desktop, ';'))
}

fn try_exec_exists(try_exec: &str) -> bool {
    if try_exec.is_empty() {
        return true;
    }
    if try_exec.contains('/') {
        let Ok(cpath) = CString::new(try_exec) else {
            return false;
        };
        return unsafe { libc::access(cpath.as_ptr(), libc::X_OK) == 0 };
    }
    let path_env = getenv_nonempty("PATH")
        .unwrap_or_else(|| "/usr/local/bin:/usr/bin:/bin".to_string());
    for dir in path_env.split(':') {
        if dir.is_empty() {
            continue;
        }
        let full = format!("{}/{}", dir, try_exec);
        let Ok(cpath) = CString::new(full) else {
            continue;
        };
        if unsafe { libc::access(cpath.as_ptr(), libc::X_OK) == 0 } {
            return true;
        }
    }
    false
}

/// Parse one .desktop file's [Desktop Entry] group. Returns None for entries
/// that should not be shown in the launcher.
pub fn parse_desktop_entry(id: &str, data: &str, xdg_current: &str) -> Option<App> {
    let mut name_base = String::new();
    let mut name_loc = String::new();
    let mut generic_base = String::new();
    let mut generic_loc = String::new();
    let mut comment_base = String::new();
    let mut comment_loc = String::new();
    let mut keywords_base = String::new();
    let mut keywords_loc = String::new();
    let mut exec_buf = String::new();
    let mut icon_buf = String::new();
    let mut path_buf = String::new();
    let mut categories_buf = String::new();
    let mut only_show = String::new();
    let mut not_show = String::new();
    let mut try_exec_buf = String::new();

    let mut name_rank: u8 = 0;
    let mut generic_rank: u8 = 0;
    let mut comment_rank: u8 = 0;
    let mut keywords_rank: u8 = 0;
    let mut type_ok = false;
    let mut no_display = false;
    let mut hidden = false;
    let mut terminal = false;

    let loc = current_locale();
    let mut in_entry = false;
    for raw_line in data.split('\n') {
        let line = raw_line.trim_matches(|c| c == ' ' || c == '\t' || c == '\r');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some(eq) = line.find('=') else {
            continue;
        };
        let key = line[..eq].trim_matches(|c| c == ' ' || c == '\t');
        let val = line[eq + 1..].trim_matches(|c| c == ' ' || c == '\t');
        if val.is_empty() {
            continue;
        }

        match key {
            "Type" => type_ok = val == "Application",
            "Name" => {
                name_base.clear();
                append_unescaped(&mut name_base, val);
            }
            "GenericName" => {
                generic_base.clear();
                append_unescaped(&mut generic_base, val);
            }
            "Comment" => {
                comment_base.clear();
                append_unescaped(&mut comment_base, val);
            }
            "Keywords" => {
                keywords_base.clear();
                append_unescaped(&mut keywords_base, val);
            }
            "Exec" => {
                exec_buf.clear();
                exec_buf.push_str(val);
            }
            "Icon" => {
                icon_buf.clear();
                icon_buf.push_str(val);
            }
            "Path" => {
                path_buf.clear();
                append_unescaped(&mut path_buf, val);
            }
            "Categories" => {
                categories_buf.clear();
                categories_buf.push_str(val);
            }
            "OnlyShowIn" => {
                only_show.clear();
                only_show.push_str(val);
            }
            "NotShowIn" => {
                not_show.clear();
                not_show.push_str(val);
            }
            "TryExec" => {
                try_exec_buf.clear();
                try_exec_buf.push_str(val);
            }
            "NoDisplay" => no_display = val == "true",
            "Hidden" => hidden = val == "true",
            "Terminal" => terminal = val == "true",
            _ => {
                if let Some(inner) = key.strip_prefix("Name[").and_then(|s| s.strip_suffix(']')) {
                    let rank = locale_rank(inner, &loc);
                    if rank > name_rank {
                        name_rank = rank;
                        name_loc.clear();
                        append_unescaped(&mut name_loc, val);
                    }
                } else if let Some(inner) = key
                    .strip_prefix("GenericName[")
                    .and_then(|s| s.strip_suffix(']'))
                {
                    let rank = locale_rank(inner, &loc);
                    if rank > generic_rank {
                        generic_rank = rank;
                        generic_loc.clear();
                        append_unescaped(&mut generic_loc, val);
                    }
                } else if let Some(inner) =
                    key.strip_prefix("Comment[").and_then(|s| s.strip_suffix(']'))
                {
                    let rank = locale_rank(inner, &loc);
                    if rank > comment_rank {
                        comment_rank = rank;
                        comment_loc.clear();
                        append_unescaped(&mut comment_loc, val);
                    }
                } else if let Some(inner) =
                    key.strip_prefix("Keywords[").and_then(|s| s.strip_suffix(']'))
                {
                    let rank = locale_rank(inner, &loc);
                    if rank > keywords_rank {
                        keywords_rank = rank;
                        keywords_loc.clear();
                        append_unescaped(&mut keywords_loc, val);
                    }
                }
            }
        }
    }

    if !type_ok || no_display || hidden {
        return None;
    }
    if name_base.is_empty() && name_loc.is_empty() {
        return None;
    }
    if exec_buf.is_empty() {
        return None;
    }
    if !only_show.is_empty() && !current_desktop_in_list(&only_show, xdg_current) {
        return None;
    }
    if !not_show.is_empty() && current_desktop_in_list(&not_show, xdg_current) {
        return None;
    }
    if !try_exec_exists(&try_exec_buf) {
        return None;
    }

    let name = pick_strings(&name_loc, &name_base);
    let generic = pick_strings(&generic_loc, &generic_base);
    let comment = pick_strings(&comment_loc, &comment_base);
    let keywords = pick_strings(&keywords_loc, &keywords_base);

    let mut kw_all = keywords;
    if !categories_buf.is_empty() {
        kw_all.push(' ');
        for ch in categories_buf.chars() {
            kw_all.push(if ch == ';' { ' ' } else { ch });
        }
    }
    let keywords_fold = kw_all.to_ascii_lowercase();
    let group = group_from_desktop_categories(&categories_buf);
    let icon = truncate_string(&icon_buf, 512);
    let exec = truncate_string(&exec_buf, 2048);
    let workdir = truncate_string(&path_buf, 1024);

    Some(App {
        id: id.to_string(),
        id_fold: id.to_ascii_lowercase(),
        name_fold: name.to_ascii_lowercase(),
        generic_fold: generic.to_ascii_lowercase(),
        comment_fold: comment.to_ascii_lowercase(),
        keywords_fold,
        name,
        generic,
        comment,
        icon,
        icon_path: None,
        icon_checked: false,
        exec,
        workdir,
        terminal,
        group,
        group_label: String::new(),
        favorite: false,
        use_count: 0,
        last_used: 0,
    })
}

/// Scan XDG application directories, honoring desktop-file precedence.
pub fn discover() -> Vec<App> {
    let mut dirs: Vec<String> = Vec::new();
    let home = getenv_nonempty("HOME").unwrap_or_else(|| "/home".to_string());
    if let Some(data_home) = getenv_nonempty("XDG_DATA_HOME") {
        dirs.push(format!("{}/applications", data_home));
    } else {
        dirs.push(format!("{}/.local/share/applications", home));
    }
    dirs.push(format!("{}/.local/share/flatpak/exports/share/applications", home));

    let data_dirs =
        getenv_nonempty("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".to_string());
    for raw in data_dirs.split(':') {
        let d = raw.trim_matches(|c| c == ' ' || c == '\t');
        if d.is_empty() {
            continue;
        }
        dirs.push(format!("{}/applications", d));
    }
    dirs.push("/var/lib/flatpak/exports/share/applications".to_string());
    dirs.push("/var/lib/snapd/desktop/applications".to_string());

    let xdg_current = getenv_nonempty("XDG_CURRENT_DESKTOP").unwrap_or_default();

    let mut apps: Vec<App> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for dir in &dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let os_name = entry.file_name();
            let filename = os_name.to_string_lossy().into_owned();
            if !filename.ends_with(".desktop") {
                continue;
            }
            if seen.contains(&filename) {
                continue;
            }
            seen.insert(filename.clone());
            let path = Path::new(dir).join(&filename);
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            if meta.len() > 512 * 1024 {
                continue;
            }
            let Ok(data) = std::fs::read(&path) else {
                continue;
            };
            let text = String::from_utf8_lossy(&data);
            if let Some(app) = parse_desktop_entry(&filename, &text, &xdg_current) {
                apps.push(app);
            }
        }
    }

    apps.sort_by(|a, b| a.name_fold.cmp(&b.name_fold));
    apps
}

fn file_exists(path: &str) -> bool {
    Path::new(path).exists()
}

fn dir_exists(path: &str) -> bool {
    Path::new(path).is_dir()
}

/// Resolve an app icon to a file path, cached on the App. Returns None when no
/// icon file can be found (the UI then draws a category glyph fallback).
pub fn resolve_icon(app: &mut App) -> Option<&str> {
    if app.icon_checked {
        return app.icon_path.as_deref();
    }
    app.icon_checked = true;

    if app.icon.starts_with('/') && file_exists(&app.icon) {
        app.icon_path = Some(app.icon.clone());
        return app.icon_path.as_deref();
    }

    const THEMES: [&str; 7] = [
        "Papirus",
        "hicolor",
        "Papirus-Dark",
        "Adwaita",
        "breeze",
        "Papirus-Light",
        "default",
    ];
    const SIZES: [&str; 10] = [
        "64x64", "48x48", "128x128", "32x32", "256x256", "scalable", "24x24", "512x512",
        "96x96", "72x72",
    ];
    const EXTS: [&str; 2] = [".svg", ".png"];

    let home = getenv_nonempty("HOME").unwrap_or_else(|| "/home".to_string());
    let mut roots: Vec<String> = Vec::new();
    if let Some(data_home) = getenv_nonempty("XDG_DATA_HOME") {
        roots.push(format!("{}/icons", data_home));
    } else {
        roots.push(format!("{}/.local/share/icons", home));
    }
    roots.push(format!("{}/.icons", home));
    let data_dirs =
        getenv_nonempty("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".to_string());
    for raw in data_dirs.split(':') {
        let d = raw.trim_matches(|c| c == ' ' || c == '\t');
        if d.is_empty() || roots.len() >= 8 {
            continue;
        }
        roots.push(format!("{}/icons", d));
    }

    let fallback_cat = match app.group {
        Category::Development => "applications-development",
        Category::Graphics => "applications-graphics",
        Category::Internet => "applications-internet",
        Category::Multimedia => "applications-multimedia",
        Category::Office => "applications-office",
        Category::Games => "applications-games",
        Category::System => "applications-system",
        Category::Utilities => "applications-utilities",
        Category::Education => "applications-education",
        Category::Settings => "preferences-system",
        _ => "application-x-executable",
    };
    let mut names: Vec<&str> = Vec::new();
    if !app.icon.is_empty() {
        names.push(&app.icon);
    }
    names.push(fallback_cat);

    for icon in names {
        if icon.is_empty() {
            continue;
        }
        if icon.starts_with('/') {
            if file_exists(icon) {
                app.icon_path = Some(icon.to_string());
                return app.icon_path.as_deref();
            }
            continue;
        }
        for root in &roots {
            if !dir_exists(root) {
                continue;
            }
            for theme in THEMES {
                for size in SIZES {
                    if icon.ends_with(".svg") || icon.ends_with(".png") || icon.ends_with(".xpm") {
                        let p = format!("{}/{}/{}/apps/{}", root, theme, size, icon);
                        if file_exists(&p) {
                            app.icon_path = Some(p);
                            return app.icon_path.as_deref();
                        }
                    } else {
                        for ext in EXTS {
                            let p = format!("{}/{}/{}/apps/{}{}", root, theme, size, icon, ext);
                            if file_exists(&p) {
                                app.icon_path = Some(p);
                                return app.icon_path.as_deref();
                            }
                        }
                    }
                }
            }
        }
        for ext in [".png", ".svg"] {
            let p = format!("/usr/share/pixmaps/{}{}", icon, ext);
            if file_exists(&p) {
                app.icon_path = Some(p);
                return app.icon_path.as_deref();
            }
        }
    }
    None
}

fn expand_field_codes(token: &str, app: &App, out: &mut Vec<String>) {
    if token == "%i" {
        if !app.icon.is_empty() {
            out.push("--icon".to_string());
            out.push(app.icon.clone());
        }
        return;
    }
    let bytes = token.as_bytes();
    let mut buf: Vec<u8> = Vec::new();
    let mut i: usize = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 1 < bytes.len() {
            let code = bytes[i + 1] as char;
            i += 2;
            match code {
                '%' => buf.push(b'%'),
                'c' => buf.extend_from_slice(app.name.as_bytes()),
                'k' => buf.extend_from_slice(app.id.as_bytes()),
                _ => {}
            }
        } else {
            buf.push(bytes[i]);
            i += 1;
        }
    }
    if !buf.is_empty() {
        out.push(String::from_utf8_lossy(&buf).into_owned());
    }
}

fn split_exec_tokens(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else if ch == '\\' && q == '"' {
                if let Some(next) = chars.next() {
                    cur.push(next);
                }
            } else {
                cur.push(ch);
            }
        } else if ch == '"' || ch == '\'' {
            quote = Some(ch);
        } else if ch == '\\' {
            if let Some(next) = chars.next() {
                cur.push(next);
            }
        } else if ch == ' ' || ch == '\t' {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Build the final argv for launching an app, including field-code expansion
/// and terminal wrapping when Terminal=true.
pub fn build_argv(app: &App, terminal_tpl: &str) -> Result<Vec<String>, &'static str> {
    let exec_tokens = split_exec_tokens(&app.exec);
    let mut app_argv: Vec<String> = Vec::new();
    for tok in &exec_tokens {
        expand_field_codes(tok, app, &mut app_argv);
    }
    if app_argv.is_empty() {
        return Err("EmptyExec");
    }
    if !app.terminal {
        return Ok(app_argv);
    }
    let term_tokens = split_exec_tokens(terminal_tpl);
    let mut final_argv: Vec<String> = Vec::new();
    let mut substituted = false;
    for tok in term_tokens {
        if tok == "{cmd}" {
            substituted = true;
            final_argv.extend(app_argv.iter().cloned());
        } else {
            final_argv.push(tok);
        }
    }
    if !substituted {
        final_argv.extend(app_argv);
    }
    Ok(final_argv)
}

pub fn launch(app: &App, terminal_tpl: &str) -> Result<(), &'static str> {
    let argv = build_argv(app, terminal_tpl)?;
    let c_args: Vec<CString> = argv
        .iter()
        .map(|a| CString::new(a.as_str()).map_err(|_| "BadArg"))
        .collect::<Result<_, _>>()?;
    if c_args.is_empty() {
        return Err("EmptyExec");
    }
    let mut ptrs: Vec<*const libc::c_char> = Vec::with_capacity(c_args.len() + 1);
    for a in &c_args {
        ptrs.push(a.as_ptr());
    }
    ptrs.push(std::ptr::null());
    let workdir = if app.workdir.is_empty() {
        None
    } else {
        CString::new(app.workdir.as_str()).ok()
    };

    let pid = unsafe { libc::fork() };
    if pid < 0 {
        return Err("ForkFailed");
    }
    if pid == 0 {
        unsafe {
            let _ = libc::setsid();
            if let Some(wz) = &workdir {
                let _ = libc::chdir(wz.as_ptr());
            }
            let devnull = libc::open(b"/dev/null\0".as_ptr() as *const libc::c_char, libc::O_RDWR);
            if devnull >= 0 {
                let _ = libc::dup2(devnull, 0);
                let _ = libc::dup2(devnull, 1);
                let _ = libc::dup2(devnull, 2);
                if devnull > 2 {
                    let _ = libc::close(devnull);
                }
            }
            libc::execvp(ptrs[0], ptrs.as_ptr());
            libc::_exit(127);
        }
    }
    Ok(())
}

#[allow(dead_code)]
fn _osstr_bytes(s: &std::ffi::OsStr) -> &[u8] {
    s.as_bytes()
}

#[allow(dead_code)]
fn _cstr_roundtrip(s: &CStr) -> &[u8] {
    s.to_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Category;

    #[test]
    fn parse_desktop_entry_and_skip_nodisplay_hidden() {
        let sample = "[Desktop Entry]\n\
Type=Application\n\
Name=Foot\n\
Name[id]=Foot ID\n\
GenericName=Terminal\n\
Comment=A wayland native terminal emulator\n\
Exec=foot -e %f\n\
Icon=foot\n\
Terminal=true\n\
Categories=System;TerminalEmulator;\n\
Keywords=shell;prompt;command;\n\
NoDisplay=false\n";
        let app = parse_desktop_entry("foot.desktop", sample, "mango").expect("entry");
        assert_eq!(app.id, "foot.desktop");
        assert_eq!(app.name, "Foot");
        assert_eq!(app.group, Category::System);
        assert!(app.terminal);

        let hidden = "[Desktop Entry]\nType=Application\nName=Hidden\nExec=hidden\nNoDisplay=true\n";
        assert!(parse_desktop_entry("hidden.desktop", hidden, "mango").is_none());

        let localized = "[Desktop Entry]\nType=Application\nName=Editor\nName[id_ID]=Penyunting\nExec=editor\nCategories=Development;\n";
        let loc_app = parse_desktop_entry("editor.desktop", localized, "mango").expect("entry");
        assert_eq!(loc_app.id, "editor.desktop");
    }

    #[test]
    fn build_argv_expands_field_codes_and_wraps_terminal_apps() {
        let mut app = App::blank(
            "wolf.desktop",
            "LibreWolf",
            "",
            "",
            "",
            Category::Internet,
        );
        app.icon = "librewolf".to_string();
        app.exec = "/usr/lib/librewolf/librewolf --name \"My Wolf\" %u".to_string();
        let argv = build_argv(&app, "foot -e {cmd}").expect("argv");
        assert_eq!(argv.len(), 3);
        assert_eq!(argv[0], "/usr/lib/librewolf/librewolf");
        assert_eq!(argv[1], "--name");
        assert_eq!(argv[2], "My Wolf");

        let mut term_app = App::blank("htop.desktop", "Htop", "", "", "", Category::System);
        term_app.icon = "htop".to_string();
        term_app.exec = "htop %U".to_string();
        term_app.terminal = true;
        let argv2 = build_argv(&term_app, "foot -e {cmd}").expect("argv");
        assert_eq!(argv2.len(), 3);
        assert_eq!(argv2[0], "foot");
        assert_eq!(argv2[1], "-e");
        assert_eq!(argv2[2], "htop");
    }
}
