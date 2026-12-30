use crate::util::shell_split;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowSpec {
    pub title: Option<String>,
    pub cwd: Option<String>,
    pub launch: Option<Vec<String>>,
}

fn unquote(raw: &str) -> String {
    let v = raw.trim();
    if v.len() >= 2 {
        let b = v.as_bytes();
        if (b[0] == b'"' && v.ends_with('"')) || (b[0] == b'\'' && v.ends_with('\'')) {
            return v[1..v.len() - 1].to_string();
        }
    }
    v.to_string()
}

pub fn parse_session(text: &str) -> Result<Vec<WindowSpec>, String> {
    let mut windows = Vec::new();
    let mut current: Option<WindowSpec> = None;
    for (idx, raw) in text.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let split = line.find(char::is_whitespace).unwrap_or(line.len());
        let (cmd, rest) = (&line[..split], line[split..].trim());
        match cmd {
            "new_window" | "new_tab" | "new_os_window" => {
                if let Some(prev) = current.take() {
                    windows.push(prev);
                }
                current = Some(WindowSpec::default());
            }
            "title" => {
                let spec = current.get_or_insert_with(WindowSpec::default);
                let title = unquote(rest);
                spec.title = if title.is_empty() { None } else { Some(title) };
            }
            "cwd" | "cd" => {
                if rest.is_empty() {
                    return Err(format!("line {line_no}: {cmd} needs a directory"));
                }
                let spec = current.get_or_insert_with(WindowSpec::default);
                spec.cwd = Some(unquote(rest));
            }
            "launch" => {
                let args = shell_split(rest);
                if args.is_empty() {
                    return Err(format!("line {line_no}: launch needs a command"));
                }
                let spec = current.get_or_insert_with(WindowSpec::default);
                if spec.launch.is_some() {
                    return Err(format!(
                        "line {line_no}: only one launch per window is supported; add new_window"
                    ));
                }
                spec.launch = Some(args);
            }
            _ => {}
        }
    }
    if let Some(last) = current {
        windows.push(last);
    }
    if windows.is_empty() {
        return Err("session is empty".to_string());
    }
    Ok(windows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_windows_and_ignores_kitty_extras() {
        let specs = parse_session(
            r#"
            # dev session
            new_tab
            title "Dev Shell"
            cwd /tmp
            launch fish -l
            layout tall

            new_window
            cwd '/home/u/My Project'
            launch sh -c "echo hi"
            "#,
        )
        .unwrap();
        assert_eq!(specs.len(), 2);
        assert_eq!(specs[0].title.as_deref(), Some("Dev Shell"));
        assert_eq!(specs[0].cwd.as_deref(), Some("/tmp"));
        assert_eq!(
            specs[0].launch,
            Some(vec!["fish".to_string(), "-l".to_string(),])
        );
        assert_eq!(specs[1].title, None);
        assert_eq!(specs[1].cwd.as_deref(), Some("/home/u/My Project"));
        assert_eq!(
            specs[1].launch,
            Some(vec![
                "sh".to_string(),
                "-c".to_string(),
                "echo hi".to_string()
            ])
        );
    }

    #[test]
    fn implicit_window_and_default_shell() {
        let specs = parse_session("cwd /tmp\n").unwrap();
        assert_eq!(specs.len(), 1);
        assert_eq!(specs[0].cwd.as_deref(), Some("/tmp"));
        assert_eq!(specs[0].launch, None);
        let specs = parse_session("new_window\nnew_tab\nlaunch fish\n").unwrap();
        assert_eq!(specs.len(), 2);
        assert_eq!(specs[1].launch, Some(vec!["fish".to_string()]));
    }

    #[test]
    fn rejects_bad_sessions() {
        assert!(parse_session("# only comment\n").is_err());
        assert!(parse_session("launch\n").is_err());
        assert!(parse_session("launch fish\nlaunch sh\n").is_err());
        assert!(parse_session("cwd\n").is_err());
    }
}
