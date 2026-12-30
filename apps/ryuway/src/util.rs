const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn clear_release(buf: &mut Vec<u8>, retain: usize) {
    buf.clear();
    if buf.capacity() > retain {
        *buf = Vec::new();
    }
}

pub fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64[((n >> 18) & 63) as usize] as char);
        out.push(B64[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

pub fn base64_decode(data: &[u8]) -> Option<Vec<u8>> {
    let mut vals = Vec::with_capacity(data.len());
    for &b in data {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            break;
        }
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        vals.push(v);
    }
    let mut out = Vec::with_capacity(vals.len() / 4 * 3 + 3);
    let mut i = 0;
    while i < vals.len() {
        let rem = vals.len() - i;
        if rem == 1 {
            return None;
        }
        let n = ((vals[i] as u32) << 18)
            | ((vals[i + 1] as u32) << 12)
            | ((vals.get(i + 2).copied().unwrap_or(0) as u32) << 6)
            | (vals.get(i + 3).copied().unwrap_or(0) as u32);
        out.push(((n >> 16) & 0xff) as u8);
        if rem >= 3 {
            out.push(((n >> 8) & 0xff) as u8);
        }
        if rem >= 4 {
            out.push((n & 0xff) as u8);
        }
        i += 4;
    }
    Some(out)
}

pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(hi), Some(lo)) = (hi, lo) {
                out.push((hi * 16 + lo) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn shell_split(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut started = false;
    for ch in input.chars() {
        match quote {
            Some(q) => {
                if ch == q {
                    quote = None;
                } else {
                    cur.push(ch);
                }
            }
            None => match ch {
                '\'' | '"' => {
                    quote = Some(ch);
                    started = true;
                }
                c if c.is_whitespace() => {
                    if !cur.is_empty() || started {
                        out.push(std::mem::take(&mut cur));
                        started = false;
                    }
                }
                c => {
                    cur.push(c);
                    started = true;
                }
            },
        }
    }
    if !cur.is_empty() || started {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_release_frees_large_buffer() {
        let mut buf = Vec::with_capacity(128 * 1024);
        buf.extend_from_slice(b"data");
        clear_release(&mut buf, 4096);
        assert!(buf.is_empty());
        assert_eq!(buf.capacity(), 0);
        let mut small = Vec::with_capacity(64);
        small.extend_from_slice(b"x");
        clear_release(&mut small, 4096);
        assert!(small.is_empty());
        assert!(small.capacity() >= 64);
    }

    #[test]
    fn base64_roundtrip() {
        for sample in [b"".as_slice(), b"a", b"ab", b"abc", b"hello world"] {
            let encoded = base64_encode(sample);
            assert_eq!(base64_decode(encoded.as_bytes()).as_deref(), Some(sample));
        }
        assert_eq!(base64_decode(b"!"), None);
    }

    #[test]
    fn percent_decode_handles_utf8_and_spaces() {
        assert_eq!(percent_decode("/tmp/a%20b"), "/tmp/a b");
        assert_eq!(percent_decode("/tmp/50%25"), "/tmp/50%");
        assert_eq!(percent_decode("/tmp/%E2%9C%93"), "/tmp/✓");
    }

    #[test]
    fn shell_split_handles_quotes() {
        assert_eq!(
            shell_split("/usr/bin/fish -l"),
            vec!["/usr/bin/fish".to_string(), "-l".to_string()]
        );
        assert_eq!(
            shell_split("sh -c \"echo hi\""),
            vec!["sh".to_string(), "-c".to_string(), "echo hi".to_string()]
        );
        assert_eq!(shell_split("   "), Vec::<String>::new());
    }
}
