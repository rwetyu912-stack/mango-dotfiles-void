use crate::types::{category_search_words, App, Category, ResultItem};

pub struct Query<'a> {
    tokens: [&'a [u8]; 8],
    len: usize,
}

impl<'a> Query<'a> {
    fn new() -> Self {
        Query {
            tokens: [&[]; 8],
            len: 0,
        }
    }
}

pub fn fold_ascii(out: &mut [u8], input: &[u8]) -> usize {
    let n = out.len().min(input.len());
    for i in 0..n {
        out[i] = input[i].to_ascii_lowercase();
    }
    n
}

pub fn parse_query(folded: &[u8]) -> Query<'_> {
    let mut q = Query::new();
    let mut start: Option<usize> = None;
    for (i, &b) in folded.iter().enumerate() {
        let is_sep = b == b' ' || b == b'\t' || b == b'\r' || b == b'\n';
        if is_sep {
            if let Some(s) = start.take() {
                if q.len < q.tokens.len() {
                    q.tokens[q.len] = &folded[s..i];
                    q.len += 1;
                }
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    if let Some(s) = start {
        if q.len < q.tokens.len() {
            q.tokens[q.len] = &folded[s..];
            q.len += 1;
        }
    }
    q
}

#[derive(Clone, Copy)]
pub struct Scored {
    pub score: f32,
    pub mask: u64,
}

fn is_boundary(text: &[u8], idx: usize) -> bool {
    if idx == 0 {
        return true;
    }
    matches!(
        text[idx - 1],
        b' ' | b'-' | b'_' | b'.' | b'/' | b':' | b'(' | b'['
    )
}

#[derive(Clone, Copy)]
struct Match {
    score: f32,
    mask: u64,
}

fn low_mask(n: usize) -> u64 {
    if n >= 64 {
        u64::MAX
    } else {
        (1u64 << n) - 1
    }
}

fn find_from(text: &[u8], start: usize, needle: u8) -> Option<usize> {
    if start >= text.len() {
        return None;
    }
    text[start..].iter().position(|&b| b == needle).map(|p| p + start)
}

fn find_subslice(text: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    if needle.len() > text.len() {
        return None;
    }
    text.windows(needle.len()).position(|w| w == needle)
}

fn fuzzy_subseq(token: &[u8], text: &[u8], weight: f32, base_mask: usize) -> Option<Match> {
    if token.len() < 2 || text.len() < token.len() {
        return None;
    }
    let mut score: f32 = weight + 520.0;
    let mut mask: u64 = 0;
    let mut pos: usize = 0;
    let mut prev: Option<usize> = None;
    for &ch in token {
        let found_rel = find_from(text, pos, ch)?;
        if let Some(p) = prev {
            if found_rel == p + 1 {
                score += 30.0;
            } else {
                let gap = (found_rel - p - 1) as f32;
                score -= gap.mul_add(11.0, 0.0).min(80.0);
            }
        }
        if is_boundary(text, found_rel) {
            score += 38.0;
        }
        let bit = base_mask + found_rel;
        if bit < 64 {
            mask |= 1u64 << bit;
        }
        prev = Some(found_rel);
        pos = found_rel + 1;
    }
    if let Some(p) = prev {
        score -= (p as f32) * 1.5;
    }
    Some(Match { score, mask })
}

fn is_word_delim(ch: u8) -> bool {
    matches!(
        ch,
        b' ' | b'\t'
            | b';'
            | b','
            | b'/'
            | b'('
            | b')'
            | b'['
            | b']'
            | b':'
            | b'.'
            | b'-'
            | b'_'
            | b'\n'
    )
}

/// Fuzzy fallback limited to a single word, so long comments/category word
/// lists don't produce accidental cross-word subsequence hits.
fn fuzzy_match_words(token: &[u8], text: &[u8], weight: f32) -> Option<Match> {
    if token.len() < 2 {
        return None;
    }
    let mut best: Option<Match> = None;
    let mut i: usize = 0;
    while i < text.len() {
        while i < text.len() && is_word_delim(text[i]) {
            i += 1;
        }
        let start = i;
        while i < text.len() && !is_word_delim(text[i]) {
            i += 1;
        }
        if i == start {
            break;
        }
        if i - start < token.len() {
            continue;
        }
        if let Some(m) = fuzzy_subseq(token, &text[start..i], weight, start) {
            if best.map_or(true, |b| m.score > b.score) {
                best = Some(m);
            }
        }
    }
    best
}

fn match_token(
    token: &[u8],
    text: &[u8],
    weight: f32,
    allow_cross_word_fuzzy: bool,
) -> Option<Match> {
    if token.is_empty() || text.len() < token.len() {
        return None;
    }
    let highlight_len = text.len().min(64);

    if token == text {
        return Some(Match {
            score: weight + 1700.0,
            mask: low_mask(highlight_len),
        });
    }
    if text.starts_with(token) {
        let ratio = token.len() as f32 / text.len() as f32;
        return Some(Match {
            score: weight + 1200.0 + ratio * 130.0,
            mask: low_mask(token.len()),
        });
    }
    if let Some(idx) = find_subslice(text, token) {
        let start_f = idx as f32;
        let mut score = weight + 700.0 - (start_f * 2.0).min(60.0);
        if is_boundary(text, idx) {
            score += 200.0;
        }
        let end = idx + token.len();
        let mask: u64 = if idx < 64 {
            low_mask(end.min(64) - idx) << idx
        } else {
            0
        };
        return Some(Match { score, mask });
    }

    if allow_cross_word_fuzzy {
        fuzzy_subseq(token, text, weight, 0)
    } else {
        fuzzy_match_words(token, text, weight)
    }
}

pub fn usage_boost(app: &App, now: i64) -> f32 {
    if app.use_count == 0 {
        return 0.0;
    }
    let count = app.use_count as f32;
    let count_term = (1.0 + count).ln().mul_add(95.0, 0.0).min(350.0);
    let mut recency: f32 = 0.0;
    if app.last_used > 0 && now > 0 {
        let age_sec = (now - app.last_used).max(0) as f32;
        let age_days = age_sec / 86400.0;
        recency = 140.0 / (1.0 + age_days / 7.0);
    }
    count_term + recency
}

pub fn score_app(app: &App, q: &Query<'_>, now: i64) -> Option<Scored> {
    let usage = usage_boost(app, now);
    if q.len == 0 {
        let fav_bonus: f32 = if app.favorite { 1_000_000.0 } else { 0.0 };
        return Some(Scored {
            score: fav_bonus + usage,
            mask: 0,
        });
    }

    let cat_words = category_search_words(app.group).as_bytes();
    let mut total: f32 = 0.0;
    let mut name_mask: u64 = 0;
    for tok in &q.tokens[..q.len] {
        let mut best: f32 = -1.0e30;
        if let Some(m) = match_token(tok, app.name_fold.as_bytes(), 1600.0, true) {
            if m.score > best {
                best = m.score;
            }
            name_mask |= m.mask;
        }
        if let Some(m) = match_token(tok, app.keywords_fold.as_bytes(), 600.0, false) {
            if m.score > best {
                best = m.score;
            }
        }
        if let Some(m) = match_token(tok, app.generic_fold.as_bytes(), 450.0, false) {
            if m.score > best {
                best = m.score;
            }
        }
        if let Some(m) = match_token(tok, app.comment_fold.as_bytes(), 350.0, false) {
            if m.score > best {
                best = m.score;
            }
        }
        if let Some(m) = match_token(tok, app.id_fold.as_bytes(), 160.0, false) {
            if m.score > best {
                best = m.score;
            }
        }
        if let Some(m) = match_token(tok, cat_words, 220.0, false) {
            if m.score > best {
                best = m.score;
            }
        }
        if best < -1.0e20 {
            return None;
        }
        total += best;
    }

    if app.favorite {
        total += 180.0;
    }
    total += usage * 0.55;
    Some(Scored {
        score: total,
        mask: name_mask,
    })
}

pub fn result_less_than(a: &ResultItem, b: &ResultItem) -> std::cmp::Ordering {
    if a.score != b.score {
        b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal)
    } else {
        a.app_index.cmp(&b.app_index)
    }
}

#[allow(dead_code)]
pub fn query_from_str(s: &str) -> Query<'_> {
    parse_query(s.as_bytes())
}

#[allow(dead_code)]
fn category_search_all(cat: Category) -> &'static str {
    category_search_words(cat)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{App, Category, ResultItem};

    fn test_app(
        name: &str,
        generic: &str,
        comment: &str,
        keywords: &str,
        group: Category,
    ) -> App {
        App::blank(name, name, generic, comment, keywords, group)
    }

    #[test]
    fn prefix_and_substring_ranking() {
        let mut apps = [
            test_app(
                "librewolf",
                "web browser",
                "browse the world wide web",
                "internet www browser web explorer",
                Category::Internet,
            ),
            test_app(
                "foot",
                "terminal",
                "a wayland native terminal emulator",
                "shell prompt command commandline",
                Category::System,
            ),
        ];
        // Match Zig behavior where test App uses same lower-case strings.
        // name_fold is generated lowercase of name already.
        apps[0].id_fold = apps[0].name_fold.clone();
        let q = parse_query(b"lib");
        let s0 = score_app(&apps[0], &q, 0).unwrap();
        assert!(score_app(&apps[1], &q, 0).is_none());
        assert_eq!(s0.mask, 0b111);

        let q_web = parse_query(b"web");
        let sw = score_app(&apps[0], &q_web, 0).unwrap();
        assert!(sw.score > 1000.0);

        let q_fuzzy = parse_query(b"lw");
        let sf = score_app(&apps[0], &q_fuzzy, 0).unwrap();
        assert_eq!(sf.mask, (1u64 << 0) | (1u64 << 5));
    }

    #[test]
    fn multi_token_requires_all_tokens() {
        let apps = [
            test_app(
                "foot",
                "terminal",
                "a wayland native terminal emulator",
                "shell prompt command commandline",
                Category::System,
            ),
            test_app(
                "librewolf",
                "web browser",
                "browse the world wide web",
                "internet browser",
                Category::Internet,
            ),
        ];
        let q = parse_query(b"foot terminal");
        assert!(score_app(&apps[0], &q, 0).is_some());
        assert!(score_app(&apps[1], &q, 0).is_none());
    }

    #[test]
    fn favorites_and_usage_reorder_empty_query() {
        let a = test_app("alpha", "", "", "", Category::Utilities);
        let mut b = test_app("beta", "", "", "", Category::Utilities);
        let mut c = test_app("gamma", "", "", "", Category::Utilities);
        b.favorite = true;
        c.use_count = 50;
        c.last_used = 1_000_000;
        let now: i64 = 1_000_000 + 3600;
        let q = parse_query(b"");
        let sa = score_app(&a, &q, now).unwrap();
        let sb = score_app(&b, &q, now).unwrap();
        let sc = score_app(&c, &q, now).unwrap();
        assert!(sb.score > sc.score);
        assert!(sc.score > sa.score);

        let mut list = [
            ResultItem {
                app_index: 0,
                score: sa.score,
                mask: 0,
            },
            ResultItem {
                app_index: 1,
                score: sb.score,
                mask: 0,
            },
            ResultItem {
                app_index: 2,
                score: sc.score,
                mask: 0,
            },
        ];
        list.sort_by(result_less_than);
        assert_eq!(list[0].app_index, 1);
        assert_eq!(list[1].app_index, 2);
        assert_eq!(list[2].app_index, 0);
    }

    #[test]
    fn exact_name_beats_keyword_match() {
        let exact = test_app("web", "", "", "", Category::Internet);
        let keyword = test_app("librewolf", "browser", "", "web internet", Category::Internet);
        let q = parse_query(b"web");
        let a = score_app(&exact, &q, 0).unwrap();
        let b = score_app(&keyword, &q, 0).unwrap();
        assert!(a.score > b.score);
    }
}
