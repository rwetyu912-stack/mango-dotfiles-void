use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};

const VERSION: &str = env!("CARGO_PKG_VERSION");

const BUILTIN_FILES: &[(&str, &str, &str)] = &[
    (
        "emojis_smileys_emotion",
        "Ekspresi",
        include_str!("../data/emojis_smileys_emotion.csv"),
    ),
    (
        "emojis_people_body",
        "Orang",
        include_str!("../data/emojis_people_body.csv"),
    ),
    (
        "emojis_animals_nature",
        "Hewan",
        include_str!("../data/emojis_animals_nature.csv"),
    ),
    (
        "emojis_food_drink",
        "Makanan",
        include_str!("../data/emojis_food_drink.csv"),
    ),
    (
        "emojis_activities",
        "Aktivitas",
        include_str!("../data/emojis_activities.csv"),
    ),
    (
        "emojis_travel_places",
        "Perjalanan",
        include_str!("../data/emojis_travel_places.csv"),
    ),
    (
        "emojis_objects",
        "Objek",
        include_str!("../data/emojis_objects.csv"),
    ),
    (
        "emojis_symbols",
        "Simbol",
        include_str!("../data/emojis_symbols.csv"),
    ),
    (
        "emojis_flags",
        "Bendera",
        include_str!("../data/emojis_flags.csv"),
    ),
];

const DEFAULT_ORDER: &[&str] = &[
    "emojis_smileys_emotion",
    "emojis_people_body",
    "emojis_animals_nature",
    "emojis_food_drink",
    "emojis_activities",
    "emojis_travel_places",
    "emojis_objects",
    "emojis_symbols",
    "emojis_flags",
];

const SKIN_TONE_SELECTABLE: &str = include_str!("../data/skin_tone_selectable.txt");

#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    character: String,
    description: String,
    keywords: String,
    category: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Copy,
    Type,
    Clipboard,
    Print,
    Unicode,
    CopyUnicode,
    TypeNumerical,
    Menu,
}

impl Action {
    fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "copy" => Some(Self::Copy),
            "type" => Some(Self::Type),
            "clipboard" => Some(Self::Clipboard),
            "print" | "stdout" => Some(Self::Print),
            "unicode" => Some(Self::Unicode),
            "copy-unicode" => Some(Self::CopyUnicode),
            "type-numerical" => Some(Self::TypeNumerical),
            "menu" => Some(Self::Menu),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Copy => "copy",
            Self::Type => "type",
            Self::Clipboard => "clipboard",
            Self::Print => "print",
            Self::Unicode => "unicode",
            Self::CopyUnicode => "copy-unicode",
            Self::TypeNumerical => "type-numerical",
            Self::Menu => "menu",
        }
    }
}

struct Options {
    actions: Vec<Action>,
    prompt: String,
    skin_tone: String,
    files: Vec<String>,
    typer: String,
    clipboarder: String,
    frecency: bool,
    show_description: bool,
    list: bool,
    debug: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            actions: vec![Action::Copy],
            prompt: "Emoji".to_string(),
            skin_tone: "neutral".to_string(),
            files: Vec::new(),
            typer: "wtype".to_string(),
            clipboarder: "wl-copy".to_string(),
            frecency: true,
            show_description: true,
            list: false,
            debug: false,
        }
    }
}

enum Cli {
    Run(Options),
    Help,
    Version,
}

fn help_text() -> String {
    format!(
        "ryumoji {VERSION} — emoji picker Wayland pakai ryulaunch\n\n\
         Pemakaian: ryumoji [opsi]\n\n\
         Opsi:\n  \
         -a, --action ACTION...   Aksi setelah memilih: copy (default), type, clipboard,\n                           \
         print, unicode, copy-unicode, type-numerical, menu\n  \
         -r, --prompt TEXT        Teks prompt ryulaunch (default: Emoji)\n  \
         -s, --skin-tone TONE     neutral (default), light, medium-light, moderate,\n                           \
         dark brown, black, ask\n  \
         -f, --files FILE...      Baca emoji dari file CSV/teks (default: emoji Unicode bawaan)\n      \
         --no-frecency        Jangan urutkan berdasarkan yang sering dipakai\n      \
         --hidden-descriptions Tampilkan emoji saja tanpa deskripsi\n      \
         --clipboarder CMD    Clipboarder (default: wl-copy)\n      \
         --typer CMD          Typer untuk --action type (default: wtype)\n      \
         --list               Cetak daftar emoji yang akan dipakai\n      \
         --debug              Log debug ke stderr\n  \
         -h, --help               Tampilkan bantuan ini\n  \
         -V, --version            Tampilkan versi\n\n\
         Opsi kompatibilitas rofimoji (--selector, --selector-args, --only-official,\n\
         --use-icons, --max-recent) diterima tapi diabaikan.\n"
    )
}

fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Result<Cli, String> {
    let args: Vec<String> = args.into_iter().collect();
    let mut opt = Options::default();
    let mut i = 1usize;

    let take_value = |args: &[String], i: &mut usize, flag: &str| -> Result<String, String> {
        if *i + 1 >= args.len() {
            return Err(format!("opsi {flag} butuh nilai"));
        }
        *i += 1;
        Ok(args[*i].clone())
    };

    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "-h" | "--help" => return Ok(Cli::Help),
            "-V" | "--version" => return Ok(Cli::Version),
            "--list" => opt.list = true,
            "--debug" => opt.debug = true,
            "--no-frecency" => opt.frecency = false,
            "--hidden-descriptions" => opt.show_description = false,
            "--only-official" | "--use-icons" => {}
            "--action" | "-a" => {
                let mut actions = Vec::new();
                while i + 1 < args.len() && !args[i + 1].starts_with('-') {
                    i += 1;
                    let raw = &args[i];
                    let action = Action::parse(raw)
                        .ok_or_else(|| format!("aksi tidak dikenal: {raw}"))?;
                    if !actions.contains(&action) {
                        actions.push(action);
                    }
                }
                if actions.is_empty() {
                    return Err(format!("opsi {arg} butuh minimal satu aksi"));
                }
                opt.actions = actions;
            }
            "--prompt" | "-r" => opt.prompt = take_value(&args, &mut i, arg)?,
            "--skin-tone" | "-s" => {
                let mut tone = take_value(&args, &mut i, arg)?;
                if tone == "dark" && i + 1 < args.len() && args[i + 1] == "brown" {
                    i += 1;
                    tone = "dark brown".to_string();
                }
                opt.skin_tone = tone;
            }
            "--files" | "-f" => {
                let mut files = Vec::new();
                while i + 1 < args.len() && !args[i + 1].starts_with('-') {
                    i += 1;
                    files.push(args[i].clone());
                }
                if files.is_empty() {
                    return Err(format!("opsi {arg} butuh minimal satu file"));
                }
                opt.files = files;
            }
            "--clipboarder" => opt.clipboarder = take_value(&args, &mut i, arg)?,
            "--typer" => opt.typer = take_value(&args, &mut i, arg)?,
            // Kompatibilitas rofimoji: selector selalu ryulaunch.
            "--selector" | "--selector-args" | "--max-recent" => {
                let _ = take_value(&args, &mut i, arg)?;
            }
            other if other.starts_with("--prompt=") => {
                opt.prompt = other["--prompt=".len()..].to_string();
            }
            other if other.starts_with("--skin-tone=") => {
                opt.skin_tone = other["--skin-tone=".len()..].to_string();
            }
            other if other.starts_with("--action=") => {
                let raw = &other["--action=".len()..];
                let action =
                    Action::parse(raw).ok_or_else(|| format!("aksi tidak dikenal: {raw}"))?;
                opt.actions = vec![action];
            }
            other if other.starts_with("--clipboarder=") => {
                opt.clipboarder = other["--clipboarder=".len()..].to_string();
            }
            other if other.starts_with("--typer=") => {
                opt.typer = other["--typer=".len()..].to_string();
            }
            other => return Err(format!("argumen tidak dikenal: {other}")),
        }
        i += 1;
    }

    validate_options(&opt)?;
    Ok(Cli::Run(opt))
}

fn validate_options(opt: &Options) -> Result<(), String> {
    let tones = [
        "neutral",
        "light",
        "medium-light",
        "moderate",
        "dark brown",
        "dark",
        "black",
        "ask",
    ];
    if !tones.contains(&opt.skin_tone.to_ascii_lowercase().as_str()) {
        return Err(format!("skin tone tidak dikenal: {}", opt.skin_tone));
    }
    Ok(())
}

fn parse_description(raw: &str) -> (String, String) {
    let raw = raw.trim();
    if let Some(idx) = raw.find("<small>") {
        let name = raw[..idx].trim();
        let rest = &raw[idx + "<small>".len()..];
        let rest = rest
            .strip_suffix("</small>")
            .unwrap_or(rest)
            .trim()
            .trim_start_matches('(')
            .trim_end_matches(')')
            .trim();
        (name.to_string(), rest.to_string())
    } else {
        (raw.to_string(), String::new())
    }
}

fn parse_entries(
    text: &str,
    category: &str,
    entries: &mut Vec<Entry>,
    seen: &mut HashSet<String>,
) {
    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        let Some(pos) = line.find(|c: char| c == ' ' || c == '\t') else {
            continue;
        };
        let character = line[..pos].trim();
        let (description, keywords) = parse_description(&line[pos + 1..]);
        if character.is_empty() || description.is_empty() {
            continue;
        }
        if seen.insert(character.to_string()) {
            entries.push(Entry {
                character: character.to_string(),
                description,
                keywords,
                category: category.to_string(),
            });
        }
    }
}

fn builtin_file(name: &str) -> Option<(&'static str, &'static str)> {
    if name == "all" {
        return None;
    }
    BUILTIN_FILES
        .iter()
        .find(|(file_name, _, _)| *file_name == name)
        .map(|(_, label, content)| (*label, *content))
}

fn load_entries(files: &[String]) -> Result<Vec<Entry>, String> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    if files.is_empty() {
        for name in DEFAULT_ORDER {
            if let Some((label, content)) = builtin_file(name) {
                parse_entries(content, label, &mut entries, &mut seen);
            }
        }
        return Ok(entries);
    }

    for raw in files {
        let mut name = raw.as_str();
        if let Some(stripped) = name.strip_suffix(".csv") {
            name = stripped;
        }
        if name == "all" {
            for builtin in DEFAULT_ORDER {
                if let Some((label, content)) = builtin_file(builtin) {
                    parse_entries(content, label, &mut entries, &mut seen);
                }
            }
            continue;
        }
        if let Some((label, content)) = builtin_file(name) {
            parse_entries(content, label, &mut entries, &mut seen);
            continue;
        }
        let path = expand_tilde(raw);
        let content = std::fs::read_to_string(&path)
            .map_err(|e| format!("gagal baca {}: {e}", path.display()))?;
        parse_entries(&content, "Lainnya", &mut entries, &mut seen);
    }
    Ok(entries)
}

fn collect_categories(entries: &[Entry]) -> Vec<String> {
    let mut categories = Vec::new();
    for entry in entries {
        if !entry.category.is_empty() && !categories.contains(&entry.category) {
            categories.push(entry.category.clone());
        }
    }
    categories
}

fn expand_tilde(input: &str) -> PathBuf {
    if input == "~" {
        return home_dir();
    }
    if let Some(rest) = input.strip_prefix("~/") {
        return home_dir().join(rest);
    }
    PathBuf::from(input)
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn data_home() -> PathBuf {
    match std::env::var_os("XDG_DATA_HOME") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => home_dir().join(".local").join("share"),
    }
}

fn frecency_path() -> PathBuf {
    data_home().join("ryumoji").join("frecency")
}

fn rofimoji_frecency_path() -> PathBuf {
    data_home().join("rofimoji").join("frecency")
}

fn load_frecency() -> HashMap<String, u32> {
    let own = frecency_path();
    let path = if own.exists() {
        own
    } else {
        let legacy = rofimoji_frecency_path();
        if legacy.exists() {
            legacy
        } else {
            return HashMap::new();
        }
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return HashMap::new();
    };
    let mut map = HashMap::new();
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        let Some((score_raw, character)) = line.split_once(' ') else {
            continue;
        };
        let Ok(score) = score_raw.trim().parse::<f64>() else {
            continue;
        };
        if character.is_empty() || !score.is_finite() || score <= 0.0 {
            continue;
        }
        map.insert(character.to_string(), score.floor().max(1.0) as u32);
    }
    map
}

fn save_frecency(map: &HashMap<String, u32>) {
    let path = frecency_path();
    let Some(parent) = path.parent() else {
        return;
    };
    if let Err(err) = std::fs::create_dir_all(parent) {
        eprintln!("ryumoji: gagal buat folder {}: {err}", parent.display());
        return;
    }
    let mut pairs: Vec<(&String, &u32)> = map.iter().collect();
    pairs.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    let mut text = String::new();
    for (character, score) in pairs {
        text.push_str(&format!("{score} {character}\n"));
    }
    let tmp = path.with_extension("tmp");
    if let Err(err) = std::fs::write(&tmp, text) {
        eprintln!("ryumoji: gagal simpan frecency: {err}");
        return;
    }
    if let Err(err) = std::fs::rename(&tmp, &path) {
        eprintln!("ryumoji: gagal update frecency: {err}");
    }
}

fn ordered_indices(entries: &[Entry], frecency: &HashMap<String, u32>, use_frecency: bool) -> Vec<usize> {
    let mut order: Vec<usize> = (0..entries.len()).collect();
    if use_frecency && !frecency.is_empty() {
        order.sort_by(|&a, &b| {
            let sa = frecency.get(&entries[a].character).copied().unwrap_or(0);
            let sb = frecency.get(&entries[b].character).copied().unwrap_or(0);
            sb.cmp(&sa)
        });
    }
    order
}

fn display_line(entry: &Entry, show_description: bool) -> String {
    if show_description && !entry.description.is_empty() {
        format!("{} {}", entry.character, entry.description)
    } else {
        entry.character.clone()
    }
}

fn dmenu_line(entry: &Entry, displayed: &str) -> String {
    if entry.keywords.is_empty() {
        format!("{displayed}\t{}", entry.category)
    } else {
        format!("{displayed}\t{}\t{}", entry.category, entry.keywords)
    }
}

fn skin_modifier(tone: &str) -> Option<&'static str> {
    match tone.trim().to_ascii_lowercase().as_str() {
        "neutral" | "none" => Some(""),
        "light" => Some("\u{1f3fb}"),
        "medium-light" | "medium_light" => Some("\u{1f3fc}"),
        "moderate" => Some("\u{1f3fd}"),
        "dark brown" | "dark_brown" | "dark" => Some("\u{1f3fe}"),
        "black" => Some("\u{1f3ff}"),
        _ => None,
    }
}

fn is_skin_selectable(character: &str) -> bool {
    SKIN_TONE_SELECTABLE
        .lines()
        .any(|line| line.trim() == character)
}

fn apply_skin_tone(character: &str, tone: &str) -> String {
    let Some(modifier) = skin_modifier(tone) else {
        return character.to_string();
    };
    if modifier.is_empty() || !is_skin_selectable(character) {
        return character.to_string();
    }
    format!("{character}{modifier}")
}

fn launcher_bin() -> String {
    std::env::var("RYUMOJI_LAUNCHER").unwrap_or_else(|_| "ryulaunch".to_string())
}

fn pick_with_ryulaunch(
    prompt: &str,
    placeholder: &str,
    lines: &[String],
    categories: Option<&[String]>,
) -> Result<Option<String>, String> {
    let bin = launcher_bin();
    let mut cmd = Command::new(&bin);
    cmd.arg("--dmenu");
    if let Some(categories) = categories {
        if !categories.is_empty() {
            cmd.arg("--dmenu-categories")
                .arg(categories.join(","));
        }
    }
    let mut child = cmd
        .arg("--prompt")
        .arg(prompt)
        .arg("--placeholder")
        .arg(placeholder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| format!("gagal menjalankan {bin}: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        for line in lines {
            if writeln!(stdin, "{line}").is_err() {
                break;
            }
        }
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("gagal menunggu {bin}: {e}"))?;
    if !output.status.success() {
        return Err(format!("{bin} keluar dengan status {}", output.status));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let selected = text.trim_end_matches(['\r', '\n']);
    if selected.is_empty() {
        Ok(None)
    } else {
        Ok(Some(selected.to_string()))
    }
}

fn resolve_selection(
    selected: &str,
    lines: &[String],
    ordered: &[usize],
    entries: &[Entry],
) -> Option<usize> {
    if let Some(pos) = lines.iter().position(|line| line == selected) {
        return ordered.get(pos).copied();
    }
    let first = selected.split_whitespace().next()?;
    entries.iter().position(|entry| entry.character == first)
}

fn choose_skin_tone(fallback: &str) -> Result<Option<String>, String> {
    let options = [
        ("neutral", "neutral"),
        ("light", "light skin"),
        ("medium-light", "medium-light skin"),
        ("moderate", "moderate skin"),
        ("dark brown", "dark brown skin"),
        ("black", "black skin"),
    ];
    let lines: Vec<String> = options
        .iter()
        .map(|(value, label)| format!("{value} {label}"))
        .collect();
    let Some(selected) =
        pick_with_ryulaunch(fallback, "Pilih skin tone...", &lines, None)?
    else {
        return Ok(None);
    };
    let value = selected.split_whitespace().next().unwrap_or("neutral");
    if value == "medium-light" {
        // Label "medium-light skin" -> nilai utuh sebelum spasi pertama sudah benar.
        return Ok(Some("medium-light".to_string()));
    }
    if selected.starts_with("dark brown") {
        return Ok(Some("dark brown".to_string()));
    }
    Ok(Some(value.to_string()))
}

fn copy_to_clipboard(text: &str, clipboarder: &str) -> Result<(), String> {
    let mut child = Command::new(clipboarder)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| format!("gagal menjalankan {clipboarder}: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(text.as_bytes())
            .map_err(|e| format!("gagal kirim ke {clipboarder}: {e}"))?;
    }
    let status = child
        .wait()
        .map_err(|e| format!("gagal menunggu {clipboarder}: {e}"))?;
    if !status.success() {
        return Err(format!("{clipboarder} keluar dengan status {status}"));
    }
    Ok(())
}

fn type_text(typer: &str, text: &str) -> Result<(), String> {
    let status = Command::new(typer)
        .arg(text)
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .status()
        .map_err(|e| format!("gagal menjalankan {typer}: {e}"))?;
    if !status.success() {
        return Err(format!("{typer} keluar dengan status {status}"));
    }
    Ok(())
}

fn paste_clipboard(typer: &str) -> Result<(), String> {
    let status = Command::new(typer)
        .args(["-M", "ctrl", "v", "-m", "ctrl"])
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .status()
        .map_err(|e| format!("gagal menjalankan {typer}: {e}"))?;
    if !status.success() {
        return Err(format!("{typer} keluar dengan status {status}"));
    }
    Ok(())
}

fn codepoint_string(text: &str) -> String {
    text.chars()
        .map(|c| format!("{:x}", c as u32))
        .collect::<Vec<_>>()
        .join("-")
}

fn execute_actions(actions: &[Action], text: &str, opt: &Options) -> Result<(), String> {
    for action in actions {
        match action {
            Action::Copy => copy_to_clipboard(text, &opt.clipboarder)?,
            Action::Print => {
                let stdout = std::io::stdout();
                let mut out = stdout.lock();
                let _ = writeln!(out, "{text}");
            }
            Action::Type => type_text(&opt.typer, text)?,
            Action::Clipboard => {
                copy_to_clipboard(text, &opt.clipboarder)?;
                paste_clipboard(&opt.typer)?;
            }
            Action::Unicode => type_text(&opt.typer, &codepoint_string(text))?,
            Action::CopyUnicode => copy_to_clipboard(&codepoint_string(text), &opt.clipboarder)?,
            Action::TypeNumerical => {
                return Err("aksi type-numerical belum didukung; pakai type atau copy".to_string())
            }
            Action::Menu => {}
        }
    }
    Ok(())
}

fn list_entries(entries: &[Entry], frecency: &HashMap<String, u32>, opt: &Options) {
    let order = ordered_indices(entries, frecency, opt.frecency);
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    for idx in order {
        let entry = &entries[idx];
        if writeln!(out, "{}", display_line(entry, opt.show_description)).is_err() {
            break;
        }
    }
}

fn run(mut opt: Options) -> Result<(), String> {
    let entries = load_entries(&opt.files)?;
    if entries.is_empty() {
        return Err("nggak ada data emoji yang bisa dibaca".to_string());
    }
    let mut frecency = if opt.frecency {
        load_frecency()
    } else {
        HashMap::new()
    };

    if opt.list {
        list_entries(&entries, &frecency, &opt);
        return Ok(());
    }

    if opt.actions.contains(&Action::Menu) {
        let menu_options: Vec<String> = [
            Action::Copy,
            Action::Type,
            Action::Clipboard,
            Action::Print,
            Action::Unicode,
            Action::CopyUnicode,
        ]
        .iter()
        .map(|a| format!("{} {}", a.name(), action_label(*a)))
        .collect();
        let Some(selected) =
            pick_with_ryulaunch("Aksi", "Pilih aksi...", &menu_options, None)?
        else {
            return Ok(());
        };
        let action_name = selected.split_whitespace().next().unwrap_or("");
        let Some(action) = Action::parse(action_name) else {
            return Err(format!("aksi tidak dikenal: {action_name}"));
        };
        opt.actions = vec![action];
    }

    let categories = collect_categories(&entries);
    let order = ordered_indices(&entries, &frecency, opt.frecency);
    let displayed: Vec<String> = order
        .iter()
        .map(|&idx| display_line(&entries[idx], opt.show_description))
        .collect();
    let lines: Vec<String> = order
        .iter()
        .zip(displayed.iter())
        .map(|(&idx, shown)| dmenu_line(&entries[idx], shown))
        .collect();

    if opt.debug {
        eprintln!(
            "ryumoji: {} emoji, {} kategori, {} frecent, launcher={}",
            entries.len(),
            categories.len(),
            frecency.len(),
            launcher_bin()
        );
    }

    let Some(selected) = pick_with_ryulaunch(
        &opt.prompt,
        "Cari emoji...",
        &lines,
        Some(&categories),
    )?
    else {
        return Ok(());
    };
    let Some(entry_idx) = resolve_selection(&selected, &displayed, &order, &entries) else {
        return Err(format!("pilihan tidak dikenali: {selected}"));
    };
    let entry = &entries[entry_idx];

    let mut tone = opt.skin_tone.clone();
    if tone.eq_ignore_ascii_case("ask") && is_skin_selectable(&entry.character) {
        let Some(chosen) = choose_skin_tone(&opt.prompt)? else {
            return Ok(());
        };
        tone = chosen;
    }
    let text = apply_skin_tone(&entry.character, &tone);

    let count = frecency.entry(entry.character.clone()).or_insert(0);
    *count = count.saturating_add(1);
    save_frecency(&frecency);

    execute_actions(&opt.actions, &text, &opt)
}

fn action_label(action: Action) -> &'static str {
    match action {
        Action::Copy => "salin ke clipboard",
        Action::Type => "ketik langsung",
        Action::Clipboard => "salin lalu tempel",
        Action::Print => "cetak ke stdout",
        Action::Unicode => "ketik codepoint unicode",
        Action::CopyUnicode => "salin codepoint unicode",
        Action::TypeNumerical => "ketik numerik",
        Action::Menu => "menu",
    }
}

fn main() -> ExitCode {
    let cli = match parse_args(std::env::args()) {
        Ok(cli) => cli,
        Err(err) => {
            eprintln!("ryumoji: {err}\n\n{}", help_text());
            return ExitCode::from(2);
        }
    };
    match cli {
        Cli::Help => {
            print!("{}", help_text());
            ExitCode::SUCCESS
        }
        Cli::Version => {
            println!("ryumoji {VERSION}");
            ExitCode::SUCCESS
        }
        Cli::Run(opt) => match run(opt) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("ryumoji: {err}");
                ExitCode::FAILURE
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_defaults_and_rofimoji_compat() {
        let Cli::Run(opt) = parse_args(args(&["ryumoji"])).unwrap() else {
            panic!("harus Run");
        };
        assert_eq!(opt.actions, vec![Action::Copy]);
        assert_eq!(opt.skin_tone, "neutral");
        assert!(opt.frecency);

        let Cli::Run(opt) = parse_args(args(&[
            "ryumoji",
            "--selector",
            "fuzzel",
            "--action",
            "copy",
            "--clipboarder",
            "wl-copy",
            "--prompt",
            "Emoji",
        ]))
        .unwrap()
        else {
            panic!("harus Run");
        };
        assert_eq!(opt.actions, vec![Action::Copy]);
        assert_eq!(opt.prompt, "Emoji");
    }

    #[test]
    fn parses_multiple_actions_and_skin_tone() {
        let Cli::Run(opt) = parse_args(args(&[
            "ryumoji",
            "-a",
            "copy",
            "print",
            "-s",
            "dark",
            "brown",
        ]))
        .unwrap()
        else {
            panic!("harus Run");
        };
        assert_eq!(opt.actions, vec![Action::Copy, Action::Print]);
        assert_eq!(opt.skin_tone, "dark brown");
    }

    #[test]
    fn parses_entries_and_cleans_markup() {
        let mut entries = Vec::new();
        let mut seen = HashSet::new();
        parse_entries(
            "😀 grinning face <small>(face, grin)</small>\n\n😀 duplicate\n🔥 fire\n",
            "Ekspresi",
            &mut entries,
            &mut seen,
        );
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].character, "😀");
        assert_eq!(entries[0].description, "grinning face");
        assert_eq!(entries[0].keywords, "face, grin");
        assert_eq!(entries[0].category, "Ekspresi");
        assert_eq!(entries[1].character, "🔥");
        assert_eq!(entries[1].category, "Ekspresi");
    }

    #[test]
    fn dmenu_line_and_builtin_categories_order() {
        let entry = Entry {
            character: "😀".to_string(),
            description: "grinning face".to_string(),
            keywords: "face, grin".to_string(),
            category: "Ekspresi".to_string(),
        };
        assert_eq!(
            dmenu_line(&entry, "😀 grinning face"),
            "😀 grinning face\tEkspresi\tface, grin"
        );
        let entries = load_entries(&[]).unwrap();
        assert_eq!(
            collect_categories(&entries),
            vec![
                "Ekspresi",
                "Orang",
                "Hewan",
                "Makanan",
                "Aktivitas",
                "Perjalanan",
                "Objek",
                "Simbol",
                "Bendera"
            ]
        );
    }

    #[test]
    fn resolves_selected_line_and_fallback() {
        let entries = vec![
            Entry {
                character: "😀".to_string(),
                description: "grinning face".to_string(),
                keywords: String::new(),
                category: "Ekspresi".to_string(),
            },
            Entry {
                character: "🔥".to_string(),
                description: "fire".to_string(),
                keywords: String::new(),
                category: "Simbol".to_string(),
            },
        ];
        let lines = vec![
            "🔥 fire".to_string(),
            "😀 grinning face".to_string(),
        ];
        let order = vec![1, 0];
        assert_eq!(resolve_selection("😀 grinning face", &lines, &order, &entries), Some(0));
        assert_eq!(resolve_selection("😀", &lines, &order, &entries), Some(0));
        assert_eq!(resolve_selection("😀 unknown", &lines, &order, &entries), Some(0));
    }

    #[test]
    fn skin_tone_only_applies_to_selectable_emoji() {
        assert_eq!(apply_skin_tone("👋", "light"), "👋🏻");
        assert_eq!(apply_skin_tone("👋", "neutral"), "👋");
        assert_eq!(apply_skin_tone("😀", "black"), "😀");
    }

    #[test]
    fn frecency_orders_entries_first() {
        let entries = vec![
            Entry {
                character: "😀".to_string(),
                description: "grin".to_string(),
                keywords: String::new(),
                category: "Ekspresi".to_string(),
            },
            Entry {
                character: "🔥".to_string(),
                description: "fire".to_string(),
                keywords: String::new(),
                category: "Simbol".to_string(),
            },
        ];
        let mut map = HashMap::new();
        map.insert("🔥".to_string(), 5);
        let order = ordered_indices(&entries, &map, true);
        assert_eq!(order, vec![1, 0]);
        let order2 = ordered_indices(&entries, &map, false);
        assert_eq!(order2, vec![0, 1]);
    }
}
