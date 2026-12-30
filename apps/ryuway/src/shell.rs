use std::fs;
use std::path::{Path, PathBuf};

pub const FISH: &str = include_str!("../shell-integration/ryuway.fish");
pub const BASH: &str = include_str!("../shell-integration/ryuway.bash");
pub const ZSH: &str = include_str!("../shell-integration/ryuway.zsh");

pub fn normalize_shell(name: &str) -> Option<&'static str> {
    let base = name
        .trim()
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    match base.as_str() {
        "fish" => Some("fish"),
        "bash" | "sh" => Some("bash"),
        "zsh" => Some("zsh"),
        _ => None,
    }
}

pub fn detect_shell() -> Option<&'static str> {
    let raw = std::env::var("SHELL").ok()?;
    normalize_shell(&raw)
}

pub fn script(name: &str) -> Option<&'static str> {
    match normalize_shell(name)? {
        "fish" => Some(FISH),
        "bash" => Some(BASH),
        "zsh" => Some(ZSH),
        _ => None,
    }
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

fn config_home() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME") {
        if !dir.is_empty() {
            return Some(PathBuf::from(dir));
        }
    }
    home_dir().map(|h| h.join(".config"))
}

fn data_home() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("XDG_DATA_HOME") {
        if !dir.is_empty() {
            return Some(PathBuf::from(dir));
        }
    }
    home_dir().map(|h| h.join(".local").join("share"))
}

fn write_file(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    }
    fs::write(path, content).map_err(|e| format!("write {}: {e}", path.display()))
}

fn sh_quote(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let mut out = String::with_capacity(raw.len() + 2);
    out.push('\'');
    for ch in raw.chars() {
        if ch == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

fn source_block(path: &Path) -> String {
    let q = sh_quote(path);
    format!("# ryuway shell integration\nif [ -r {q} ]; then . {q}; fi\n")
}

pub fn install(shell: &str) -> Result<Vec<PathBuf>, String> {
    let shell = normalize_shell(shell)
        .ok_or_else(|| format!("unsupported shell `{shell}` (choose fish, bash, or zsh)"))?;
    let content = script(shell).ok_or("shell script unavailable")?;
    let mut touched = Vec::new();
    match shell {
        "fish" => {
            let dir = config_home().ok_or("cannot determine config directory")?;
            let path = dir.join("fish").join("conf.d").join("ryuway.fish");
            write_file(&path, content)?;
            touched.push(path);
        }
        "bash" | "zsh" => {
            let data = data_home().ok_or("cannot determine data directory")?;
            let script_path = data
                .join("ryuway")
                .join("shell-integration")
                .join(format!("ryuway.{shell}"));
            write_file(&script_path, content)?;
            let rc_name = if shell == "bash" { ".bashrc" } else { ".zshrc" };
            let rc_path = home_dir()
                .ok_or("cannot determine home directory")?
                .join(rc_name);
            let existing = fs::read_to_string(&rc_path).unwrap_or_default();
            let needle = script_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("ryuway");
            if !existing.contains(needle) {
                let mut updated = existing;
                if !updated.is_empty() && !updated.ends_with('\n') {
                    updated.push('\n');
                }
                updated.push('\n');
                updated.push_str(&source_block(&script_path));
                write_file(&rc_path, &updated)?;
            }
            touched.push(script_path);
            touched.push(rc_path);
        }
        _ => unreachable!(),
    }
    Ok(touched)
}

fn desktop_exec_arg(raw: &str) -> String {
    if !raw
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '\\'))
    {
        return raw.to_string();
    }
    let escaped = raw.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

pub fn desktop_entry(exec: &Path) -> String {
    let raw = exec.to_string_lossy();
    let exec_arg = desktop_exec_arg(&raw);
    format!(
        "[Desktop Entry]\nType=Application\nName=RyuWay\nGenericName=Terminal\nComment=Terminal emulator Wayland-only yang ringan berbasis Rust\nExec={exec_arg}\nTryExec={raw}\nIcon=utilities-terminal\nTerminal=false\nStartupNotify=true\nStartupWMClass=ryuway\nCategories=System;TerminalEmulator;\nKeywords=shell;term;prompt;command;wayland;\nActions=NewWindow;\n\n[Desktop Action NewWindow]\nName=New Window\nExec={exec_arg}\n"
    )
}

pub fn install_desktop() -> Result<PathBuf, String> {
    let data = data_home().ok_or("cannot determine data directory")?;
    let exe = std::env::current_exe().map_err(|e| format!("current exe: {e}"))?;
    let path = data.join("applications").join("ryuway.desktop");
    write_file(&path, &desktop_entry(&exe))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_shell_scripts() {
        assert_eq!(normalize_shell("/usr/bin/fish"), Some("fish"));
        assert_eq!(normalize_shell("ZSH"), Some("zsh"));
        assert_eq!(normalize_shell("tcsh"), None);
        assert!(script("bash").unwrap().contains("133;A"));
        assert!(script("fish").unwrap().contains("fish_prompt"));
        assert!(script("zsh").unwrap().contains("add-zsh-hook"));
    }

    #[test]
    fn source_block_quotes_paths() {
        let block = source_block(Path::new("/tmp/a'b/ryuway.bash"));
        assert!(block.contains("'/tmp/a'\\''b/ryuway.bash'"));
        assert!(!block.contains("133;B"));
    }

    #[test]
    fn desktop_entry_has_window_action() {
        let entry = desktop_entry(Path::new("/home/u/.local/bin/ryuway"));
        assert!(entry.contains("Exec=/home/u/.local/bin/ryuway\n"));
        assert!(entry.contains("TryExec=/home/u/.local/bin/ryuway\n"));
        assert!(entry.contains("[Desktop Action NewWindow]"));
        assert!(entry.contains("StartupWMClass=ryuway"));
        let spaced = desktop_entry(Path::new("/home/u/my bin/ryuway"));
        assert!(spaced.contains("Exec=\"/home/u/my bin/ryuway\""));
        assert!(spaced.contains("TryExec=/home/u/my bin/ryuway"));
    }
}
