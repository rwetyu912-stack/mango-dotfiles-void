use crate::util::{base64_decode, clear_release, percent_decode};

const MAX_OSC: usize = 64 * 1024;
const MAX_PENDING_NOTIFICATIONS: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OscEvent {
    Cwd(String),
    Notify { title: String, body: String },
    PromptMark,
}

#[derive(Debug, PartialEq, Eq)]
pub enum OscItem {
    Pass(Vec<u8>),
    Event(OscEvent),
}

struct PendingNotification {
    id: String,
    title: String,
    body: String,
}

pub struct OscFilter {
    pending: Vec<u8>,
    in_osc: bool,
    pending_esc: bool,
    notifications: Vec<PendingNotification>,
}

impl OscFilter {
    pub fn new() -> Self {
        Self {
            pending: Vec::new(),
            in_osc: false,
            pending_esc: false,
            notifications: Vec::new(),
        }
    }

    pub fn is_idle(&self) -> bool {
        !self.in_osc && !self.pending_esc && self.pending.is_empty()
    }

    pub fn feed(&mut self, input: &[u8]) -> Vec<OscItem> {
        let mut items = Vec::new();
        let mut pass = Vec::new();
        let mut i = 0usize;
        while i < input.len() {
            if self.in_osc {
                let b = input[i];
                i += 1;
                self.pending.push(b);
                let term_len = if b == 0x07 {
                    Some(1)
                } else if b == b'\\'
                    && self.pending.len() >= 2
                    && self.pending[self.pending.len() - 2] == 0x1b
                {
                    Some(2)
                } else {
                    None
                };
                if let Some(term_len) = term_len {
                    let end = self.pending.len() - term_len;
                    self.in_osc = false;
                    if let Some(parsed) = self.parse_osc(end) {
                        flush_pass(&mut items, &mut pass);
                        if let Some(event) = parsed {
                            items.push(OscItem::Event(event));
                        }
                    } else {
                        pass.extend_from_slice(&self.pending);
                    }
                    clear_release(&mut self.pending, 4096);
                } else if self.pending.len() > MAX_OSC {
                    pass.extend_from_slice(&self.pending);
                    clear_release(&mut self.pending, 4096);
                    self.in_osc = false;
                }
                continue;
            }
            if self.pending_esc {
                self.pending_esc = false;
                if input[i] == b']' {
                    i += 1;
                    self.in_osc = true;
                    clear_release(&mut self.pending, 4096);
                    self.pending.extend_from_slice(&[0x1b, b']']);
                    continue;
                }
                pass.push(0x1b);
                continue;
            }
            let b = input[i];
            if b == 0x1b {
                if i + 1 < input.len() && input[i + 1] == b']' {
                    self.in_osc = true;
                    clear_release(&mut self.pending, 4096);
                    self.pending.extend_from_slice(&[0x1b, b']']);
                    i += 2;
                } else if i + 1 == input.len() {
                    self.pending_esc = true;
                    i += 1;
                } else {
                    pass.push(b);
                    i += 1;
                }
                continue;
            }
            let next = input[i..]
                .iter()
                .position(|&c| c == 0x1b)
                .map(|p| i + p)
                .unwrap_or(input.len());
            pass.extend_from_slice(&input[i..next]);
            i = next;
        }
        flush_pass(&mut items, &mut pass);
        items
    }

    fn parse_osc(&mut self, end: usize) -> Option<Option<OscEvent>> {
        if end <= 2 {
            return None;
        }
        let body = &self.pending[2..end];
        let semi = body.iter().position(|&b| b == b';')?;
        let code = &body[..semi];
        let rest = &body[semi + 1..];
        match code {
            b"7" => Some(parse_cwd(rest)),
            b"9" => Some(parse_osc9(rest)),
            b"99" => Some(parse_osc99(rest, &mut self.notifications)),
            b"133" => {
                let kind = rest.split(|&b| b == b';').next().unwrap_or(b"");
                Some(if kind == b"A" {
                    Some(OscEvent::PromptMark)
                } else {
                    None
                })
            }
            _ => None,
        }
    }
}

fn flush_pass(items: &mut Vec<OscItem>, pass: &mut Vec<u8>) {
    if pass.is_empty() {
        return;
    }
    if let Some(OscItem::Pass(prev)) = items.last_mut() {
        prev.extend_from_slice(pass);
    } else {
        items.push(OscItem::Pass(std::mem::take(pass)));
        return;
    }
    pass.clear();
}

fn sanitize(input: &str, max_bytes: usize, single_line: bool) -> String {
    let mut out = String::new();
    for ch in input.chars() {
        let ch = match ch {
            '\r' | '\n' if single_line => ' ',
            '\r' => '\n',
            '\n' => '\n',
            '\t' => ' ',
            c if c.is_control() => continue,
            c => c,
        };
        if out.len() + ch.len_utf8() > max_bytes {
            break;
        }
        out.push(ch);
    }
    out.trim().to_string()
}

fn parse_cwd(rest: &[u8]) -> Option<OscEvent> {
    let raw = std::str::from_utf8(rest).ok()?.trim();
    let after_scheme = raw.strip_prefix("file://")?;
    let path = if after_scheme.starts_with('/') {
        after_scheme
    } else {
        let slash = after_scheme.find('/')?;
        &after_scheme[slash..]
    };
    let decoded = percent_decode(path);
    let clean: String = decoded.chars().filter(|c| !c.is_control()).collect();
    if !clean.starts_with('/') || clean.len() > 4096 {
        return None;
    }
    Some(OscEvent::Cwd(clean))
}

fn parse_osc9(rest: &[u8]) -> Option<OscEvent> {
    let raw = std::str::from_utf8(rest).ok()?;
    if raw.starts_with("4;") {
        return None;
    }
    let body = sanitize(raw, 4096, false);
    if body.is_empty() {
        return None;
    }
    Some(OscEvent::Notify {
        title: String::new(),
        body,
    })
}

fn parse_osc99(rest: &[u8], pending: &mut Vec<PendingNotification>) -> Option<OscEvent> {
    let semi = rest.iter().position(|&b| b == b';');
    let (meta_raw, payload_raw) = match semi {
        Some(pos) => (&rest[..pos], &rest[pos + 1..]),
        None => (rest, &[][..]),
    };
    let meta = std::str::from_utf8(meta_raw).ok()?;
    let mut id = "0".to_string();
    let mut done = true;
    let mut payload_type = "title".to_string();
    let mut encoded = false;
    for token in meta.split(':') {
        let Some((key, value)) = token.split_once('=') else {
            continue;
        };
        match key.trim() {
            "i" => {
                let v = sanitize(value, 32, true);
                if !v.is_empty() {
                    id = v;
                }
            }
            "d" => done = value.trim() != "0",
            "p" => payload_type = value.trim().to_ascii_lowercase(),
            "e" => encoded = value.trim() == "1",
            _ => {}
        }
    }
    let decoded = if encoded {
        base64_decode(payload_raw)?
    } else {
        payload_raw.to_vec()
    };
    let payload = String::from_utf8(decoded).ok()?;
    let single_line = payload_type == "title";
    let max = if single_line { 512 } else { 4096 };
    let text = sanitize(&payload, max, single_line);

    let entry = match pending.iter().position(|n| n.id == id) {
        Some(pos) => &mut pending[pos],
        None => {
            if pending.len() >= MAX_PENDING_NOTIFICATIONS {
                pending.remove(0);
            }
            pending.push(PendingNotification {
                id: id.clone(),
                title: String::new(),
                body: String::new(),
            });
            pending.last_mut()?
        }
    };
    match payload_type.as_str() {
        "title" => entry.title = text,
        "body" => entry.body = text,
        _ => {}
    }
    if !done {
        return None;
    }
    let pos = pending.iter().position(|n| n.id == id)?;
    let finished = pending.remove(pos);
    if finished.title.is_empty() && finished.body.is_empty() {
        return None;
    }
    Some(OscEvent::Notify {
        title: finished.title,
        body: finished.body,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_split(filter: &mut OscFilter, chunks: &[&[u8]]) -> Vec<OscItem> {
        let mut all = Vec::new();
        for chunk in chunks {
            all.extend(filter.feed(chunk));
        }
        all
    }

    fn passed(items: &[OscItem]) -> Vec<u8> {
        let mut out = Vec::new();
        for item in items {
            if let OscItem::Pass(bytes) = item {
                out.extend_from_slice(bytes);
            }
        }
        out
    }

    #[test]
    fn passes_normal_and_unknown_osc() {
        let mut f = OscFilter::new();
        let items = f.feed(b"hello\x1b]52;c;aGk=\x07world");
        assert_eq!(passed(&items), b"hello\x1b]52;c;aGk=\x07world");
    }

    #[test]
    fn parses_cwd_and_notifications_when_split() {
        let mut f = OscFilter::new();
        let items = run_split(
            &mut f,
            &[
                b"pre\x1b]7;file://host/tmp/a%20b\x07mid\x1b]9;build done\x1b\\p",
                b"ost\x1b]99;i=1:d=0:e=1;",
                b"VGl0bGU=\x1b\\\x1b]99;i=1:d=1:p=body:e=1;SGVsbG8=\x1b\\tail",
            ],
        );
        assert_eq!(passed(&items), b"premidposttail");
        let events: Vec<_> = items
            .iter()
            .filter_map(|i| match i {
                OscItem::Event(e) => Some(e.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(events[0], OscEvent::Cwd("/tmp/a b".to_string()));
        assert_eq!(
            events[1],
            OscEvent::Notify {
                title: String::new(),
                body: "build done".to_string()
            }
        );
        assert_eq!(
            events[2],
            OscEvent::Notify {
                title: "Title".to_string(),
                body: "Hello".to_string()
            }
        );
    }

    #[test]
    fn prompt_mark_only_on_a() {
        let mut f = OscFilter::new();
        let items = run_split(
            &mut f,
            &[b"\x1b]133;A;k=i\x07x\x1b]133;B\x1b\\y\x1b]133;D;0\x07"],
        );
        assert_eq!(passed(&items), b"xy");
        let count = items
            .iter()
            .filter(|i| matches!(i, OscItem::Event(OscEvent::PromptMark)))
            .count();
        assert_eq!(count, 1);
    }

    #[test]
    fn split_escape_sequences_are_reassembled() {
        let mut f = OscFilter::new();
        let items = run_split(
            &mut f,
            &[b"a\x1b]", b"7;file:///tmp\x07b\x1b", b"]133;A\x07c"],
        );
        assert_eq!(passed(&items), b"abc");
        let events: Vec<_> = items
            .iter()
            .filter_map(|i| match i {
                OscItem::Event(e) => Some(e.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(events[0], OscEvent::Cwd("/tmp".to_string()));
        assert_eq!(events[1], OscEvent::PromptMark);
    }

    #[test]
    fn oversized_osc_passes_through() {
        let mut f = OscFilter::new();
        let mut payload = Vec::new();
        payload.extend_from_slice(b"\x1b]52;c;");
        payload.extend(std::iter::repeat_n(b'A', MAX_OSC + 32));
        payload.push(0x07);
        let items = run_split(&mut f, &[&payload]);
        assert_eq!(passed(&items), payload);
    }
}
