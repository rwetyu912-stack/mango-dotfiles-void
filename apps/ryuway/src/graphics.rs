use std::collections::HashMap;
use std::io::{Cursor, Read};

pub const MAX_IMAGE_SIDE: u32 = 8192;
pub const MAX_IMAGE_PIXELS: usize = 16 * 1024 * 1024;
pub const MAX_STORED_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_IMAGES: usize = 128;
pub const MAX_PLACEMENTS: usize = 512;
const MAX_APC: usize = 1024 * 1024;
const MAX_PENDING_BYTES: usize = 64 * 1024 * 1024;
const MAX_SPAN: u32 = 4096;

#[derive(Debug, PartialEq, Eq)]
pub enum ApcItem {
    Pass(Vec<u8>),
    Kitty(Vec<u8>),
}

pub struct ApcFilter {
    pending: Vec<u8>,
    in_apc: bool,
    pending_esc: bool,
}

impl ApcFilter {
    pub fn new() -> Self {
        Self {
            pending: Vec::new(),
            in_apc: false,
            pending_esc: false,
        }
    }

    pub fn is_idle(&self) -> bool {
        !self.in_apc && !self.pending_esc && self.pending.is_empty()
    }

    pub fn feed(&mut self, input: &[u8]) -> Vec<ApcItem> {
        let mut items = Vec::new();
        let mut pass = Vec::new();
        let mut i = 0usize;
        while i < input.len() {
            if self.in_apc {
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
                    self.in_apc = false;
                    let body = &self.pending[2..end];
                    if body.first() == Some(&b'G') {
                        flush_pass(&mut items, &mut pass);
                        items.push(ApcItem::Kitty(body[1..].to_vec()));
                    } else {
                        pass.extend_from_slice(&self.pending);
                    }
                    crate::util::clear_release(&mut self.pending, 4096);
                } else if self.pending.len() > MAX_APC {
                    pass.extend_from_slice(&self.pending);
                    crate::util::clear_release(&mut self.pending, 4096);
                    self.in_apc = false;
                }
                continue;
            }
            if self.pending_esc {
                self.pending_esc = false;
                let b = input[i];
                if b == b'_' {
                    i += 1;
                    self.in_apc = true;
                    crate::util::clear_release(&mut self.pending, 4096);
                    self.pending.extend_from_slice(&[0x1b, b'_']);
                    continue;
                }
                pass.push(0x1b);
            }
            let b = input[i];
            if b == 0x1b {
                if i + 1 < input.len() && input[i + 1] == b'_' {
                    self.in_apc = true;
                    crate::util::clear_release(&mut self.pending, 4096);
                    self.pending.extend_from_slice(&[0x1b, b'_']);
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
}

fn flush_pass(items: &mut Vec<ApcItem>, pass: &mut Vec<u8>) {
    if pass.is_empty() {
        return;
    }
    if let Some(ApcItem::Pass(prev)) = items.last_mut() {
        prev.extend_from_slice(pass);
    } else {
        items.push(ApcItem::Pass(std::mem::take(pass)));
        return;
    }
    pass.clear();
}

#[derive(Clone)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u32>,
    used: u64,
}

#[derive(Clone, Debug)]
pub struct Placement {
    pub image_id: u32,
    pub placement_id: u32,
    pub line: u64,
    pub col: usize,
    pub alt: bool,
    pub x_off: i32,
    pub y_off: i32,
    pub cols: Option<u32>,
    pub rows: Option<u32>,
    pub display_rows: usize,
    pub z: i32,
}

pub struct PlacementContext {
    pub line: u64,
    pub col: usize,
    pub alt: bool,
    pub cell_w: u32,
    pub cell_h: u32,
}

impl PlacementContext {
    #[cfg(test)]
    pub fn for_test(line: u64, col: usize, cell_w: u32, cell_h: u32) -> Self {
        Self {
            line,
            col,
            alt: false,
            cell_w: cell_w.max(1),
            cell_h: cell_h.max(1),
        }
    }
}

#[derive(Default)]
pub struct Outcome {
    pub response: Vec<u8>,
    pub changed: bool,
    pub cursor_move: Option<(usize, usize)>,
}

struct Pending {
    control: String,
    direct: bool,
    data: Vec<u8>,
    carry: Vec<u8>,
    raw: Vec<u8>,
}

struct Control {
    action: char,
    format: u32,
    medium: char,
    compression: Option<char>,
    width: Option<u32>,
    height: Option<u32>,
    image_id: u32,
    placement_id: u32,
    x: i32,
    y: i32,
    cols: Option<u32>,
    rows: Option<u32>,
    z: i32,
    quiet: u8,
    more: bool,
    cursor_policy: u8,
    delete: Option<char>,
}

fn parse_num<T: std::str::FromStr>(raw: &str) -> Option<T> {
    raw.trim().parse::<T>().ok()
}

fn parse_control(text: &str) -> Control {
    let mut c = Control {
        action: 't',
        format: 32,
        medium: 'd',
        compression: None,
        width: None,
        height: None,
        image_id: 0,
        placement_id: 0,
        x: 0,
        y: 0,
        cols: None,
        rows: None,
        z: 0,
        quiet: 0,
        more: false,
        cursor_policy: 0,
        delete: None,
    };
    for token in text.split(',') {
        let Some((key, value)) = token.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        match key {
            "a" => {
                if let Some(ch) = value.chars().next() {
                    c.action = ch;
                }
            }
            "f" => {
                if let Some(v) = parse_num::<u32>(value) {
                    c.format = v;
                }
            }
            "t" => {
                if let Some(ch) = value.chars().next() {
                    c.medium = ch;
                }
            }
            "o" => c.compression = value.chars().next(),
            "s" => c.width = parse_num::<u32>(value),
            "v" => c.height = parse_num::<u32>(value),
            "i" => c.image_id = parse_num::<u32>(value).unwrap_or(0),
            "p" => c.placement_id = parse_num::<u32>(value).unwrap_or(0),
            "x" => c.x = parse_num::<i32>(value).unwrap_or(0),
            "y" => c.y = parse_num::<i32>(value).unwrap_or(0),
            "c" => c.cols = parse_num::<u32>(value),
            "r" => c.rows = parse_num::<u32>(value),
            "z" => c.z = parse_num::<i32>(value).unwrap_or(0),
            "q" => c.quiet = parse_num::<u8>(value).unwrap_or(0),
            "m" => c.more = parse_num::<u8>(value).unwrap_or(0) != 0,
            "C" => c.cursor_policy = parse_num::<u8>(value).unwrap_or(0),
            "d" => c.delete = value.chars().next(),
            _ => {}
        }
    }
    c
}

fn quad_value(b: u8) -> Option<u8> {
    match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

fn decode_quad(q: &[u8], out: &mut Vec<u8>) -> bool {
    let v0 = quad_value(q[0]);
    let v1 = quad_value(q[1]);
    let (Some(v0), Some(v1)) = (v0, v1) else {
        return false;
    };
    let n = ((v0 as u32) << 18) | ((v1 as u32) << 12);
    let pad2 = q[2] == b'=';
    let pad3 = q[3] == b'=';
    if pad2 && !pad3 {
        return false;
    }
    if pad2 {
        out.push((n >> 16) as u8);
        return true;
    }
    let Some(v2) = quad_value(q[2]) else {
        return false;
    };
    let n = n | ((v2 as u32) << 6);
    if pad3 {
        out.push((n >> 16) as u8);
        out.push((n >> 8) as u8);
        return true;
    }
    let Some(v3) = quad_value(q[3]) else {
        return false;
    };
    let n = n | (v3 as u32);
    out.push((n >> 16) as u8);
    out.push((n >> 8) as u8);
    out.push(n as u8);
    true
}

fn feed_b64(carry: &mut Vec<u8>, data: &mut Vec<u8>, chunk: &[u8]) -> bool {
    if data.len() > MAX_PENDING_BYTES {
        return false;
    }
    carry.extend(chunk.iter().copied().filter(|b| !b.is_ascii_whitespace()));
    let whole = carry.len() / 4 * 4;
    let mut i = 0usize;
    while i < whole {
        let mut q = [0u8; 4];
        q.copy_from_slice(&carry[i..i + 4]);
        if !decode_quad(&q, data) {
            return false;
        }
        i += 4;
        if data.len() > MAX_PENDING_BYTES {
            return false;
        }
    }
    if i > 0 {
        carry.drain(..i);
    }
    true
}

fn flush_b64(carry: &mut Vec<u8>, data: &mut Vec<u8>) -> bool {
    if carry.is_empty() {
        return true;
    }
    if carry.len() == 1 {
        return false;
    }
    let mut q = [0u8; 4];
    q[..carry.len()].copy_from_slice(carry);
    for slot in q.iter_mut().skip(carry.len()) {
        *slot = b'=';
    }
    carry.clear();
    decode_quad(&q, data)
}

fn check_dims(w: u32, h: u32) -> Result<usize, String> {
    if w == 0 || h == 0 || w > MAX_IMAGE_SIDE || h > MAX_IMAGE_SIDE {
        return Err("image dimensions out of range".to_string());
    }
    let pixels = (w as usize)
        .checked_mul(h as usize)
        .ok_or("image dimensions overflow")?;
    if pixels > MAX_IMAGE_PIXELS {
        return Err("image too large".to_string());
    }
    Ok(pixels)
}

fn inflate_zlib(data: &[u8]) -> Result<Vec<u8>, String> {
    let decoder = flate2::read::ZlibDecoder::new(data);
    let mut out = Vec::new();
    decoder
        .take((MAX_IMAGE_PIXELS * 4 + 1024) as u64)
        .read_to_end(&mut out)
        .map_err(|e| format!("zlib: {e}"))?;
    Ok(out)
}

fn decode_raw(ctrl: &Control, data: &[u8]) -> Result<(u32, u32, Vec<u32>), String> {
    let (Some(w), Some(h)) = (ctrl.width, ctrl.height) else {
        return Err("raw image needs s and v".to_string());
    };
    let count = check_dims(w, h)?;
    let decoded;
    let bytes = if ctrl.compression == Some('z') {
        decoded = inflate_zlib(data)?;
        &decoded[..]
    } else {
        data
    };
    let mut pixels = Vec::with_capacity(count);
    match ctrl.format {
        24 => {
            if bytes.len() < count * 3 {
                return Err("short RGB payload".to_string());
            }
            for px in bytes[..count * 3].chunks_exact(3) {
                pixels.push(0xff00_0000 | ((px[0] as u32) << 16) | ((px[1] as u32) << 8) | px[2] as u32);
            }
        }
        32 => {
            if bytes.len() < count * 4 {
                return Err("short RGBA payload".to_string());
            }
            for px in bytes[..count * 4].chunks_exact(4) {
                pixels.push(((px[3] as u32) << 24) | ((px[0] as u32) << 16) | ((px[1] as u32) << 8) | px[2] as u32);
            }
        }
        other => return Err(format!("unsupported image format {other}")),
    }
    Ok((w, h, pixels))
}

fn decode_png(data: &[u8]) -> Result<(u32, u32, Vec<u32>), String> {
    let mut decoder = png::Decoder::new(Cursor::new(data));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    decoder.set_limits(png::Limits {
        bytes: 80 * 1024 * 1024,
    });
    let mut reader = decoder.read_info().map_err(|e| format!("png: {e}"))?;
    let (w, h, color, depth) = {
        let info = reader.info();
        (info.width, info.height, info.color_type, info.bit_depth)
    };
    check_dims(w, h)?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut buf).map_err(|e| format!("png: {e}"))?;
    let bytes = &buf[..frame.buffer_size()];
    let out_color = frame.color_type;
    let out_depth = frame.bit_depth;
    let _ = (color, depth);
    if out_depth != png::BitDepth::Eight {
        return Err("unsupported PNG bit depth".to_string());
    }
    let count = (w as usize) * (h as usize);
    let mut pixels = Vec::with_capacity(count);
    match out_color {
        png::ColorType::Rgb => {
            if bytes.len() < count * 3 {
                return Err("short PNG RGB data".to_string());
            }
            for px in bytes[..count * 3].chunks_exact(3) {
                pixels.push(0xff00_0000 | ((px[0] as u32) << 16) | ((px[1] as u32) << 8) | px[2] as u32);
            }
        }
        png::ColorType::Rgba => {
            if bytes.len() < count * 4 {
                return Err("short PNG RGBA data".to_string());
            }
            for px in bytes[..count * 4].chunks_exact(4) {
                pixels.push(((px[3] as u32) << 24) | ((px[0] as u32) << 16) | ((px[1] as u32) << 8) | px[2] as u32);
            }
        }
        png::ColorType::Grayscale => {
            if bytes.len() < count {
                return Err("short PNG grayscale data".to_string());
            }
            for &g in &bytes[..count] {
                pixels.push(0xff00_0000 | ((g as u32) << 16) | ((g as u32) << 8) | g as u32);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            if bytes.len() < count * 2 {
                return Err("short PNG grayscale-alpha data".to_string());
            }
            for px in bytes[..count * 2].chunks_exact(2) {
                let g = px[0] as u32;
                let a = px[1] as u32;
                pixels.push((a << 24) | (g << 16) | (g << 8) | g);
            }
        }
        png::ColorType::Indexed => return Err("palette PNG not expanded".to_string()),
    }
    Ok((w, h, pixels))
}

pub struct GraphicsState {
    images: HashMap<u32, Image>,
    pub placements: Vec<Placement>,
    pending: Option<Pending>,
    next_id: u32,
    stored_bytes: usize,
    tick: u64,
}

impl GraphicsState {
    pub fn new() -> Self {
        Self {
            images: HashMap::new(),
            placements: Vec::new(),
            pending: None,
            next_id: 1,
            stored_bytes: 0,
            tick: 0,
        }
    }

    pub fn image(&self, id: u32) -> Option<&Image> {
        self.images.get(&id)
    }

    pub fn has_placements(&self) -> bool {
        !self.placements.is_empty()
    }

    pub fn clear(&mut self) {
        self.images.clear();
        self.placements.clear();
        self.pending = None;
        self.stored_bytes = 0;
        self.next_id = 1;
    }

    pub fn clear_alt_placements(&mut self) {
        self.placements.retain(|p| !p.alt);
    }

    pub fn drop_before(&mut self, offset: u64) {
        self.placements.retain(|p| {
            p.alt
                || p.line
                    .saturating_add(p.display_rows.max(1) as u64)
                    > offset
        });
    }

    pub fn clip_before(&mut self, cutoff: u64) {
        self.placements.retain(|p| p.alt || p.line >= cutoff);
    }

    pub fn clear_range(&mut self, first: u64, last: u64, alt: bool) {
        if last <= first {
            return;
        }
        self.placements.retain(|p| {
            if p.alt != alt {
                return true;
            }
            let start = p.line;
            let end = p.line.saturating_add(p.display_rows.max(1) as u64);
            end <= first || start >= last
        });
    }

    pub fn relayout(&mut self, cell_w: u32, cell_h: u32) {
        let images = &self.images;
        for p in &mut self.placements {
            if let Some(img) = images.get(&p.image_id) {
                p.display_rows = display_rows_for(img, &p, cell_w, cell_h);
            }
        }
    }

    fn response(&self, id: u32, quiet: u8, ok: bool, msg: &str) -> Vec<u8> {
        if quiet >= 2 || (ok && quiet >= 1) {
            return Vec::new();
        }
        let mut out = Vec::new();
        out.extend_from_slice(b"\x1b_G");
        if id != 0 {
            out.extend_from_slice(format!("i={id};").as_bytes());
        }
        out.extend_from_slice(msg.as_bytes());
        out.extend_from_slice(b"\x1b\\");
        out
    }

    pub fn handle_packet(&mut self, body: &[u8], ctx: &PlacementContext) -> Outcome {
        let mut out = Outcome::default();
        let (control_bytes, payload) = match body.iter().position(|&b| b == b';') {
            Some(pos) => (&body[..pos], &body[pos + 1..]),
            None => (body, &[][..]),
        };
        let Ok(control_text) = std::str::from_utf8(control_bytes) else {
            let ctrl = parse_control("");
            out.response = self.response(0, ctrl.quiet, false, "EINVAL:non-UTF8 control data");
            return out;
        };
        let ctrl = parse_control(control_text);
        if let Some(pending) = self.pending.as_mut() {
            let accepted = if pending.direct {
                feed_b64(&mut pending.carry, &mut pending.data, payload)
            } else if pending.raw.len() + payload.len() > MAX_PENDING_BYTES {
                false
            } else {
                pending.raw.extend_from_slice(payload);
                true
            };
            if !accepted {
                self.pending = None;
                out.response = self.response(
                    ctrl.image_id,
                    ctrl.quiet,
                    false,
                    "EINVAL:payload too large or bad base64",
                );
                return out;
            }
            if ctrl.more {
                return out;
            }
            let Some(mut pending) = self.pending.take() else {
                return out;
            };
            let first = parse_control(&pending.control);
            let mut bytes = pending.data;
            if pending.direct && !flush_b64(&mut pending.carry, &mut bytes) {
                out.response = self.response(first.image_id, first.quiet, false, "EINVAL:bad base64");
                return out;
            }
            if bytes.len() > MAX_PENDING_BYTES {
                out.response = self.response(first.image_id, first.quiet, false, "EFBIG:payload too large");
                return out;
            }
            return self.process(first, bytes, &pending.raw, ctx, out);
        }
        if ctrl.more {
            if payload.len() > MAX_PENDING_BYTES {
                out.response = self.response(
                    ctrl.image_id,
                    ctrl.quiet,
                    false,
                    "EINVAL:payload too large",
                );
                return out;
            }
            let mut data = Vec::new();
            let mut carry = Vec::new();
            let direct = ctrl.medium == 'd';
            let ok = if direct {
                feed_b64(&mut carry, &mut data, payload)
            } else {
                true
            };
            if !ok {
                out.response = self.response(ctrl.image_id, ctrl.quiet, false, "EINVAL:bad base64");
                return out;
            }
            self.pending = Some(Pending {
                control: control_text.to_string(),
                direct,
                data,
                carry,
                raw: if direct { Vec::new() } else { payload.to_vec() },
            });
            return out;
        }
        let mut bytes = Vec::new();
        let mut raw = Vec::new();
        if ctrl.medium == 'd' {
            let mut carry = Vec::new();
            if !feed_b64(&mut carry, &mut bytes, payload) || !flush_b64(&mut carry, &mut bytes) {
                out.response = self.response(ctrl.image_id, ctrl.quiet, false, "EINVAL:bad base64");
                return out;
            }
        } else {
            raw.extend_from_slice(payload);
        }
        self.process(ctrl, bytes, &raw, ctx, out)
    }

    fn process(
        &mut self,
        ctrl: Control,
        bytes: Vec<u8>,
        raw_payload: &[u8],
        ctx: &PlacementContext,
        mut out: Outcome,
    ) -> Outcome {
        let mut id = ctrl.image_id;
        match ctrl.action {
            't' | 'T' => {
                let source: Vec<u8>;
                let data: &[u8] = match ctrl.medium {
                    'd' => &bytes,
                    'f' | 't' => {
                        let raw = match std::str::from_utf8(raw_payload) {
                            Ok(s) => s.trim().to_string(),
                            Err(_) => {
                                out.response = self.response(id, ctrl.quiet, false, "EINVAL:bad file path");
                                return out;
                            }
                        };
                        let path = if std::path::Path::new(&raw).exists() {
                            raw
                        } else {
                            match crate::util::base64_decode(raw.as_bytes())
                                .and_then(|b| String::from_utf8(b).ok())
                            {
                                Some(s) => s,
                                None => {
                                    out.response = self.response(id, ctrl.quiet, false, "ENOENT:file not found");
                                    return out;
                                }
                            }
                        };
                        let meta = match std::fs::metadata(&path) {
                            Ok(m) => m,
                            Err(_) => {
                                out.response = self.response(id, ctrl.quiet, false, "ENOENT:file not found");
                                return out;
                            }
                        };
                        if meta.len() as usize > MAX_STORED_BYTES {
                            out.response = self.response(id, ctrl.quiet, false, "EFBIG:file too large");
                            return out;
                        }
                        let read = match std::fs::read(&path) {
                            Ok(b) => b,
                            Err(_) => {
                                out.response = self.response(id, ctrl.quiet, false, "EIO:cannot read file");
                                return out;
                            }
                        };
                        if ctrl.medium == 't' {
                            let _ = std::fs::remove_file(&path);
                        }
                        source = read;
                        &source
                    }
                    _ => {
                        out.response = self.response(id, ctrl.quiet, false, "ENOTSUP:transmission medium");
                        return out;
                    }
                };
                let decoded = if ctrl.format == 100 {
                    decode_png(data)
                } else {
                    decode_raw(&ctrl, data)
                };
                let (w, h, pixels) = match decoded {
                    Ok(v) => v,
                    Err(e) => {
                        out.response = self.response(id, ctrl.quiet, false, &format!("EINVAL:{e}"));
                        return out;
                    }
                };
                if id == 0 {
                    id = self.next_id.max(1);
                    while self.images.contains_key(&id) {
                        id = id.wrapping_add(1).max(1);
                    }
                    self.next_id = id.wrapping_add(1).max(1);
                }
                let byte_len = pixels.len() * 4;
                if !self.make_room(id, byte_len) {
                    out.response = self.response(id, ctrl.quiet, false, "EFBIG:image storage full");
                    return out;
                }
                self.tick = self.tick.wrapping_add(1);
                if let Some(old) = self.images.remove(&id) {
                    self.stored_bytes = self.stored_bytes.saturating_sub(old.pixels.len() * 4);
                }
                self.stored_bytes += byte_len;
                let used = self.tick;
                self.images.insert(
                    id,
                    Image {
                        width: w,
                        height: h,
                        pixels,
                        used,
                    },
                );
                out.changed = true;
                if ctrl.action == 'T' {
                    if self.place_with_ctx(id, &ctrl, ctx) {
                        if ctrl.cursor_policy != 1 {
                            out.cursor_move = self.cursor_move_for(id, &ctrl, ctx);
                        }
                    } else {
                        out.response = self.response(id, ctrl.quiet, false, "EINVAL:cannot place");
                        return out;
                    }
                }
                let ok_resp = self.response(id, ctrl.quiet, true, "OK");
                if out.response.is_empty() {
                    out.response = ok_resp;
                }
            }
            'p' => {
                if id == 0 || !self.images.contains_key(&id) {
                    out.response = self.response(id, ctrl.quiet, false, "ENOENT:unknown image id");
                    return out;
                }
                self.tick = self.tick.wrapping_add(1);
                if !self.place_with_ctx(id, &ctrl, ctx) {
                    out.response = self.response(id, ctrl.quiet, false, "EINVAL:cannot place");
                    return out;
                }
                out.changed = true;
                if ctrl.cursor_policy != 1 {
                    out.cursor_move = self.cursor_move_for(id, &ctrl, ctx);
                }
                out.response = self.response(id, ctrl.quiet, true, "OK");
            }
            'd' => {
                let spec = ctrl.delete.unwrap_or('a');
                match spec {
                    'a' | 'A' => {
                        if spec == 'A' {
                            self.placements.clear();
                        } else {
                            self.clear();
                        }
                    }
                    'i' | 'I' => {
                        if spec == 'i' && ctrl.placement_id != 0 {
                            self.placements.retain(|p| {
                                !(p.image_id == id && p.placement_id == ctrl.placement_id)
                            });
                        } else {
                            self.remove_image(id);
                        }
                    }
                    'p' | 'P' => {
                        let pid = ctrl.placement_id;
                        self.placements
                            .retain(|p| !((pid == 0 || p.placement_id == pid) && (id == 0 || p.image_id == id)));
                    }
                    _ => {
                        out.response = self.response(id, ctrl.quiet, false, "EINVAL:unsupported delete spec");
                        return out;
                    }
                }
                out.changed = true;
                out.response = self.response(id, ctrl.quiet, true, "OK");
            }
            'q' => {
                out.response = self.query_response(id, ctrl.quiet);
            }
            other => {
                out.response = self.response(
                    id,
                    ctrl.quiet,
                    false,
                    &format!("ENOTSUP:action {other}"),
                );
            }
        }
        out
    }

    fn query_response(&self, id: u32, quiet: u8) -> Vec<u8> {
        if quiet >= 2 {
            return Vec::new();
        }
        let mut out = Vec::new();
        out.extend_from_slice(b"\x1b_G");
        if id != 0 {
            out.extend_from_slice(format!("i={id};").as_bytes());
        }
        out.extend_from_slice(b"OK");
        out.extend_from_slice(b"\x1b\\");
        out
    }

    fn make_room(&mut self, replacing: u32, new_bytes: usize) -> bool {
        if new_bytes > MAX_STORED_BYTES {
            return false;
        }
        let reclaim = if self.images.contains_key(&replacing) {
            self.images.get(&replacing).map(|i| i.pixels.len() * 4).unwrap_or(0)
        } else {
            0
        };
        let mut need_bytes = self.stored_bytes.saturating_sub(reclaim) + new_bytes > MAX_STORED_BYTES;
        let mut need_count = !self.images.contains_key(&replacing) && self.images.len() >= MAX_IMAGES;
        while need_bytes || need_count {
            let mut candidate: Option<(u32, u64)> = None;
            for (id, img) in &self.images {
                if *id == replacing {
                    continue;
                }
                let placed = self.placements.iter().any(|p| p.image_id == *id);
                if placed {
                    continue;
                }
                if candidate.is_none_or(|(_, used)| img.used < used) {
                    candidate = Some((*id, img.used));
                }
            }
            let Some((victim, _)) = candidate else {
                return false;
            };
            self.remove_image(victim);
            need_bytes = self.stored_bytes.saturating_sub(reclaim) + new_bytes > MAX_STORED_BYTES;
            need_count = !self.images.contains_key(&replacing) && self.images.len() >= MAX_IMAGES;
        }
        true
    }

    fn remove_image(&mut self, id: u32) {
        if let Some(old) = self.images.remove(&id) {
            self.stored_bytes = self.stored_bytes.saturating_sub(old.pixels.len() * 4);
        }
        self.placements.retain(|p| p.image_id != id);
    }

    fn place_with_ctx(&mut self, id: u32, ctrl: &Control, ctx: &PlacementContext) -> bool {
        let Some(img) = self.images.get_mut(&id) else {
            return false;
        };
        img.used = self.tick;
        let cols = ctrl.cols.filter(|&v| v > 0).map(|v| v.min(MAX_SPAN));
        let rows = ctrl.rows.filter(|&v| v > 0).map(|v| v.min(MAX_SPAN));
        let p = Placement {
            image_id: id,
            placement_id: ctrl.placement_id,
            line: ctx.line,
            col: ctx.col,
            alt: ctx.alt,
            x_off: ctrl.x,
            y_off: ctrl.y,
            cols,
            rows,
            display_rows: 1,
            z: ctrl.z,
        };
        let display_rows = display_rows_for(img, &p, ctx.cell_w, ctx.cell_h);
        let p = Placement {
            display_rows,
            ..p
        };
        if let Some(pos) = self
            .placements
            .iter()
            .position(|old| old.image_id == id && old.placement_id == ctrl.placement_id)
        {
            self.placements[pos] = p;
        } else {
            if self.placements.len() >= MAX_PLACEMENTS {
                self.placements.remove(0);
            }
            self.placements.push(p);
        }
        true
    }

    fn cursor_move_for(
        &self,
        id: u32,
        ctrl: &Control,
        ctx: &PlacementContext,
    ) -> Option<(usize, usize)> {
        let img = self.images.get(&id)?;
        let p = self
            .placements
            .iter()
            .rfind(|p| p.image_id == id && p.placement_id == ctrl.placement_id)?;
        let cols = display_cols_for(img, p, ctx.cell_w, ctx.cell_h);
        Some((cols.max(1), p.display_rows.max(1)))
    }
}

fn display_cols_for(img: &Image, p: &Placement, cell_w: u32, cell_h: u32) -> usize {
    let cw = cell_w.max(1) as u64;
    let ch = cell_h.max(1) as u64;
    let ih = img.height.max(1) as u64;
    let iw = img.width.max(1) as u64;
    if let Some(cols) = p.cols {
        return cols.max(1) as usize;
    }
    if let Some(rows) = p.rows {
        let target_h = rows.max(1) as u64 * ch;
        let target_w = (target_h * iw + ih - 1) / ih;
        return (((target_w + cw - 1) / cw).max(1)) as usize;
    }
    (((iw + cw - 1) / cw).max(1)) as usize
}

fn display_rows_for(img: &Image, p: &Placement, cell_w: u32, cell_h: u32) -> usize {
    let cw = cell_w.max(1) as u64;
    let ch = cell_h.max(1) as u64;
    let ih = img.height.max(1) as u64;
    let iw = img.width.max(1) as u64;
    if let Some(rows) = p.rows {
        return rows.max(1) as usize;
    }
    if let Some(cols) = p.cols {
        let target_w = cols.max(1) as u64 * cw;
        let target_h = (target_w * ih + iw - 1) / iw;
        return (((target_h + ch - 1) / ch).max(1)) as usize;
    }
    (((ih + ch - 1) / ch).max(1)) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::base64_encode;

    fn run_split(f: &mut ApcFilter, chunks: &[&[u8]]) -> Vec<ApcItem> {
        let mut all = Vec::new();
        for chunk in chunks {
            all.extend(f.feed(chunk));
        }
        all
    }

    #[test]
    fn apc_filter_extracts_kitty_and_passes_other_data() {
        let mut f = ApcFilter::new();
        let items = run_split(
            &mut f,
            &[
                b"pre\x1b_Gf=100,a=q\x1b\\mid\x1b_",
                b"Gf=32,a=T;AAAA\x1b",
                b"\\post",
            ],
        );
        let mut passed = Vec::new();
        let mut kitty = Vec::new();
        for item in items {
            match item {
                ApcItem::Pass(b) => passed.extend_from_slice(&b),
                ApcItem::Kitty(b) => kitty.push(b),
            }
        }
        assert_eq!(passed, b"premidpost");
        assert_eq!(kitty.len(), 2);
        assert_eq!(kitty[0], b"f=100,a=q");
        assert_eq!(kitty[1], b"f=32,a=T;AAAA");
    }

    #[test]
    fn apc_passes_non_kitty() {
        let mut f = ApcFilter::new();
        let items = f.feed(b"\x1b_Other;data\x1b\\");
        let mut passed = Vec::new();
        for item in items {
            if let ApcItem::Pass(b) = item {
                passed.extend_from_slice(&b);
            }
        }
        assert_eq!(passed, b"\x1b_Other;data\x1b\\");
    }

    #[test]
    fn raw_rgba_image_and_placement() {
        let mut g = GraphicsState::new();
        let ctx = PlacementContext::for_test(0, 0, 10, 20);
        let mut body = b"f=32,s=2,v=2,a=T,i=7;".to_vec();
        let rgba = [
            255u8, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 0, 1, 2, 3, 255,
        ];
        body.extend_from_slice(base64_encode(&rgba).as_bytes());
        let out = g.handle_packet(&body, &ctx);
        assert!(out.changed);
        assert!(out.response.starts_with(b"\x1b_Gi=7;OK"));
        let img = g.image(7).unwrap();
        assert_eq!((img.width, img.height), (2, 2));
        assert_eq!(img.pixels[0], 0xffff_0000);
        assert_eq!(img.pixels[1], 0x8000_ff00);
        assert_eq!(img.pixels[2], 0x0000_00ff);
        assert_eq!(img.pixels[3], 0xff01_0203);
        assert_eq!(g.placements.len(), 1);
        assert_eq!(g.placements[0].display_rows, 1);
    }

    #[test]
    fn chunked_transmit_and_place() {
        let mut g = GraphicsState::new();
        let ctx = PlacementContext::for_test(4, 2, 8, 8);
        let rgba = [10u8, 20, 30, 255, 40, 50, 60, 255, 70, 80, 90, 255, 1, 2, 3, 255];
        let encoded = base64_encode(&rgba);
        let split = 8;
        let part1 = &encoded[..split];
        let part2 = &encoded[split..];
        let p1 = format!("f=32,s=2,v=2,a=t,i=9,m=1;{part1}");
        let r1 = g.handle_packet(p1.as_bytes(), &ctx);
        assert!(r1.response.is_empty());
        let p2 = format!("m=0;{part2}");
        let r2 = g.handle_packet(p2.as_bytes(), &ctx);
        assert!(r2.changed);
        assert!(g.image(9).is_some());
        assert!(g.placements.is_empty());
        let p3 = b"a=p,i=9,c=2,r=2,q=1";
        let r3 = g.handle_packet(p3, &ctx);
        assert!(r3.changed);
        assert!(r3.response.is_empty());
        assert_eq!(g.placements.len(), 1);
        assert_eq!(g.placements[0].line, 4);
        assert_eq!(g.placements[0].display_rows, 2);
        let d = b"a=d,d=i,i=9,q=1";
        g.handle_packet(d, &ctx);
        assert!(g.image(9).is_none());
        assert!(g.placements.is_empty());
    }

    #[test]
    fn zlib_raw_and_errors() {
        use flate2::write::ZlibEncoder;
        use std::io::Write;
        let mut enc = ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(&[255, 255, 255, 255]).unwrap();
        let compressed = enc.finish().unwrap();
        let mut g = GraphicsState::new();
        let ctx = PlacementContext::for_test(0, 0, 8, 8);
        let mut body = b"f=32,o=z,s=1,v=1,a=t,i=3;".to_vec();
        body.extend_from_slice(base64_encode(&compressed).as_bytes());
        let out = g.handle_packet(&body, &ctx);
        assert!(g.image(3).is_some(), "response={:?}", String::from_utf8_lossy(&out.response));
        let bad = g.handle_packet(b"a=p,i=99", &ctx);
        assert!(bad.response.windows(6).any(|w| w == b"ENOENT"));
        let query = g.handle_packet(b"a=q,i=31", &ctx);
        assert_eq!(query.response, b"\x1b_Gi=31;OK\x1b\\".to_vec());
    }

    #[test]
    fn png_decodes_rgba() {
        let mut png_bytes = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png_bytes, 1, 1);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut writer = enc.write_header().unwrap();
            writer.write_image_data(&[1, 2, 3, 128]).unwrap();
        }
        let mut g = GraphicsState::new();
        let ctx = PlacementContext::for_test(0, 0, 8, 8);
        let mut body = b"f=100,a=t,i=4;".to_vec();
        body.extend_from_slice(base64_encode(&png_bytes).as_bytes());
        let out = g.handle_packet(&body, &ctx);
        assert!(g.image(4).is_some(), "response={:?}", String::from_utf8_lossy(&out.response));
        assert_eq!(g.image(4).unwrap().pixels[0], 0x8001_0203);
    }

    #[test]
    fn prunes_dead_placements() {
        let mut g = GraphicsState::new();
        let ctx = PlacementContext::for_test(2, 0, 10, 10);
        let mut body = b"f=32,s=1,v=1,a=T,i=1;".to_vec();
        body.extend_from_slice(base64_encode(&[1, 2, 3, 255]).as_bytes());
        g.handle_packet(&body, &ctx);
        assert_eq!(g.placements.len(), 1);
        g.drop_before(3);
        assert_eq!(g.placements.len(), 0);
        assert!(g.image(1).is_some());
    }
}
