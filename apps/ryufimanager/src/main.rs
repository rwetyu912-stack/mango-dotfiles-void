use std::cell::UnsafeCell;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_longlong, c_void};
use std::os::unix::ffi::OsStrExt;
use std::ptr;
use std::sync::atomic::{AtomicU64, Ordering};

// UI bridge (GTK in shim.c; core logic and filesystem flow in Rust)
extern "C" {
    fn ui_run() -> c_int;
    fn ui_set_title(title: *const c_char);
    fn ui_set_path_text(path: *const c_char);
    fn ui_set_status(text: *const c_char);
    fn ui_set_total_loading(gen: u64);
    fn ui_set_total_size_async(gen: u64, text: *const c_char);
    fn ui_show_properties(
        icon: *const c_char,
        name: *const c_char,
        size_text: *const c_char,
        type_text: *const c_char,
        perm_text: *const c_char,
        owner_text: *const c_char,
        path_text: *const c_char,
        mtime_text: *const c_char,
        gen: u64,
    );
    fn ui_set_prop_size_async(gen: u64, text: *const c_char);
    fn ui_set_nav_state(can_back: c_int, can_forward: c_int, can_up: c_int);
    fn ui_focus_list();
    fn ui_clear_places();
    fn ui_add_place(icon: *const c_char, label: *const c_char);
    fn ui_clear_list();
    fn ui_add_row(
        icon: *const c_char,
        name: *const c_char,
        size_text: *const c_char,
        mtime_text: *const c_char,
    );
    fn ui_show_prompt(title: *const c_char, initial: *const c_char, ok_label: *const c_char);

    // OS / filesystem helpers from shim.c
    fn fs_opendir(path: *const c_char) -> *mut c_void;
    fn fs_readdir(handle: *mut c_void) -> *const c_char;
    fn fs_closedir(handle: *mut c_void);
    fn fs_stat_info(path: *const c_char, out: *mut FsInfo) -> c_int;
    fn fs_uid_name(uid: u32, out: *mut c_char, cap: usize) -> c_int;
    fn fs_gid_name(gid: u32, out: *mut c_char, cap: usize) -> c_int;
    fn fs_realpath(path: *const c_char, out: *mut c_char, cap: usize) -> c_int;
    fn fs_exists(path: *const c_char) -> c_int;
    fn fs_is_text(path: *const c_char) -> c_int;
    fn fs_getcwd(out: *mut c_char, cap: usize) -> c_int;
    fn fs_home() -> *const c_char;
    fn fs_mkdir(path: *const c_char) -> c_int;
    fn fs_create_file(path: *const c_char) -> c_int;
    fn fs_rename_path(old_path: *const c_char, new_path: *const c_char) -> c_int;
    fn fs_trash(path: *const c_char) -> c_int;
    fn fs_spawn_detached(argv: *const *const c_char) -> c_int;
    fn fs_spawn_wait(argv: *const *const c_char) -> c_int;
    fn fs_format_time(mtime: c_longlong, out: *mut c_char, cap: usize);
}

#[repr(C)]
struct FsInfo {
    is_dir: c_int,
    is_file: c_int,
    is_link: c_int,
    size: c_longlong,
    mtime: c_longlong,
    mode: u32,
    uid: u32,
    gid: u32,
}

struct Entry {
    name: CString,
    name_lower: Vec<u8>,
    path: CString,
    is_dir: bool,
    is_symlink: bool,
    size_text: String,
    time_text: String,
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum PromptKind {
    None,
    NewFolder,
    NewFile,
    Rename,
}

struct State {
    entries: Vec<Entry>,
    visible: Vec<usize>,
    places: Vec<CString>,
    history: Vec<CString>,
    clip_paths: Vec<CString>,
    initial_path: Option<CString>,
    current_dir: Option<CString>,
    filter_buf: Option<CString>,
    hist_index: usize,
    show_hidden: bool,
    selected_idx: i32,
    clip_cut: bool,
    prompt_kind: PromptKind,
    prompt_target: Option<CString>,
    total_gen: u64,
}

impl State {
    const fn new() -> Self {
        Self {
            entries: Vec::new(),
            visible: Vec::new(),
            places: Vec::new(),
            history: Vec::new(),
            clip_paths: Vec::new(),
            initial_path: None,
            current_dir: None,
            filter_buf: None,
            hist_index: 0,
            show_hidden: false,
            selected_idx: -1,
            clip_cut: false,
            prompt_kind: PromptKind::None,
            prompt_target: None,
            total_gen: 0,
        }
    }
}

struct SyncCell<T>(UnsafeCell<T>);
unsafe impl<T> Sync for SyncCell<T> {}

static STATE: SyncCell<State> = SyncCell(UnsafeCell::new(State::new()));
static TOTAL_LATEST: AtomicU64 = AtomicU64::new(0);
static PROP_NEXT: AtomicU64 = AtomicU64::new(1);
static PROP_LATEST: AtomicU64 = AtomicU64::new(0);

fn state() -> &'static mut State {
    unsafe { &mut *STATE.0.get() }
}

unsafe fn cbytes<'a>(p: *const c_char) -> &'a [u8] {
    if p.is_null() {
        &[]
    } else {
        CStr::from_ptr(p).to_bytes()
    }
}

fn to_cstring(s: &[u8]) -> CString {
    match CString::new(s) {
        Ok(c) => c,
        Err(_) => {
            let cleaned: Vec<u8> = s.iter().copied().filter(|&b| b != 0).collect();
            CString::new(cleaned).unwrap_or_else(|_| CString::new(Vec::new()).unwrap())
        }
    }
}

fn dup_z(s: &[u8]) -> Option<CString> {
    CString::new(s).ok()
}

fn lossy(s: &[u8]) -> String {
    String::from_utf8_lossy(s).into_owned()
}

fn home_bytes() -> &'static [u8] {
    unsafe { CStr::from_ptr(fs_home()).to_bytes() }
}

fn trim_ascii(mut s: &[u8]) -> &[u8] {
    while let Some((&first, rest)) = s.split_first() {
        if matches!(first, b' ' | b'\t' | b'\r' | b'\n') {
            s = rest;
        } else {
            break;
        }
    }
    while let Some((&last, rest)) = s.split_last() {
        if matches!(last, b' ' | b'\t' | b'\r' | b'\n') {
            s = rest;
        } else {
            break;
        }
    }
    s
}

fn set_status(msg: &str) {
    let c = to_cstring(msg.as_bytes());
    unsafe { ui_set_status(c.as_ptr()) };
}

fn update_title() {
    let dir = state().current_dir.as_ref().map(|d| d.as_bytes().to_vec());
    match dir {
        Some(d) => {
            let title = to_cstring(format!("ryufimanager — {}", lossy(&d)).as_bytes());
            unsafe { ui_set_title(title.as_ptr()) };
        }
        None => unsafe { ui_set_title(c"ryufimanager".as_ptr()) },
    }
}

fn update_nav() {
    let (can_back, can_forward, can_up) = {
        let st = state();
        let cb = st.hist_index > 0;
        let cf = st.hist_index + 1 < st.history.len();
        let cu = st
            .current_dir
            .as_ref()
            .map(|d| d.as_bytes().len() > 1)
            .unwrap_or(false);
        (cb as c_int, cf as c_int, cu as c_int)
    };
    unsafe { ui_set_nav_state(can_back, can_forward, can_up) };
}

fn clear_entries() {
    let st = state();
    st.entries.clear();
    st.visible.clear();
    st.selected_idx = -1;
}

fn clear_places() {
    state().places.clear();
}

fn clear_clip() {
    state().clip_paths.clear();
}

fn free_filter() {
    state().filter_buf = None;
}

fn join_path(dir: &[u8], name: &[u8]) -> Result<CString, ()> {
    let mut out = Vec::with_capacity(dir.len() + 1 + name.len());
    out.extend_from_slice(dir);
    if dir != b"/" {
        out.push(b'/');
    }
    out.extend_from_slice(name);
    CString::new(out).map_err(|_| ())
}

fn parent_path(path: &[u8]) -> &[u8] {
    if path.len() <= 1 {
        return b"/";
    }
    let mut i = path.len();
    while i > 1 {
        i -= 1;
        if path[i] == b'/' {
            return &path[..i];
        }
    }
    b"/"
}

fn base_name(path: &[u8]) -> &[u8] {
    let mut end = path.len();
    while end > 0 && path[end - 1] == b'/' {
        end -= 1;
    }
    let mut start = end;
    while start > 0 && path[start - 1] != b'/' {
        start -= 1;
    }
    &path[start..end]
}

fn file_ext(name: &[u8]) -> &[u8] {
    let mut i = name.len();
    while i > 0 {
        i -= 1;
        if name[i] == b'/' {
            return b"";
        }
        if name[i] == b'.' {
            if i == 0 {
                return b"";
            }
            return &name[i..];
        }
    }
    b""
}

fn entry_less(a: &Entry, b: &Entry) -> std::cmp::Ordering {
    if a.is_dir != b.is_dir {
        return b.is_dir.cmp(&a.is_dir);
    }
    a.name_lower.cmp(&b.name_lower)
}

fn format_mode(mode: u32) -> String {
    let kind = match mode & 0o170000 {
        0o040000 => 'd',
        0o120000 => 'l',
        0o020000 => 'c',
        0o060000 => 'b',
        0o010000 => 'p',
        0o140000 => 's',
        _ => '-',
    };
    let mut s = String::with_capacity(13);
    s.push(kind);
    let groups = [
        (0o400, 0o200, 0o100, 0o4000, 's'),
        (0o040, 0o020, 0o010, 0o2000, 's'),
        (0o004, 0o002, 0o001, 0o1000, 't'),
    ];
    for (r, w, x, special, special_ch) in groups {
        s.push(if mode & r != 0 { 'r' } else { '-' });
        s.push(if mode & w != 0 { 'w' } else { '-' });
        let has_x = mode & x != 0;
        let has_special = mode & special != 0;
        let ch = match (has_x, has_special) {
            (true, true) => special_ch,
            (false, true) => special_ch.to_ascii_uppercase(),
            (true, false) => 'x',
            (false, false) => '-',
        };
        s.push(ch);
    }
    format!("{s} ({:04o})", mode & 0o7777)
}

fn id_name(id: u32, group: bool) -> String {
    let mut buf = [0 as c_char; 128];
    let ok = unsafe {
        if group {
            fs_gid_name(id, buf.as_mut_ptr(), buf.len())
        } else {
            fs_uid_name(id, buf.as_mut_ptr(), buf.len())
        }
    };
    if ok == 0 {
        unsafe { CStr::from_ptr(buf.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    } else {
        id.to_string()
    }
}

fn entry_type_text(name: &[u8], is_dir: bool, is_link: bool) -> String {
    if is_link {
        return if is_dir {
            "Symlink (folder)".to_string()
        } else {
            "Symlink (file)".to_string()
        };
    }
    if is_dir {
        return "Folder".to_string();
    }
    let ext = file_ext(name);
    if ext.len() > 1 {
        let ext_upper = String::from_utf8_lossy(&ext[1..]).to_uppercase();
        return format!("File {ext_upper}");
    }
    "File".to_string()
}

fn format_size(size: u64, is_dir: bool) -> String {
    if is_dir {
        return "-".to_string();
    }
    if size < 1024 {
        return format!("{size} B");
    }
    const UNITS: [&str; 4] = ["KiB", "MiB", "GiB", "TiB"];
    let mut val = size as f64;
    let mut idx = 0usize;
    while val >= 1024.0 && idx < UNITS.len() {
        val /= 1024.0;
        idx += 1;
    }
    format!("{:.1} {}", val, UNITS[idx - 1])
}

fn is_executable_ext(ext: &[u8]) -> bool {
    ext.eq_ignore_ascii_case(b".sh")
        || ext.eq_ignore_ascii_case(b".fish")
        || ext.eq_ignore_ascii_case(b".bash")
        || ext.eq_ignore_ascii_case(b".zsh")
        || ext.eq_ignore_ascii_case(b".AppImage")
}

const VIDEO_EXTS: &[&[u8]] = &[
    b".mp4", b".m4v", b".mkv", b".webm", b".mov", b".avi", b".wmv", b".flv", b".ts", b".m2ts",
    b".mts", b".mpg", b".mpeg", b".mpe", b".3gp", b".3g2", b".ogv", b".vob", b".divx", b".rm",
    b".rmvb", b".asf",
];

const AUDIO_EXTS: &[&[u8]] = &[
    b".mp3", b".flac", b".wav", b".ogg", b".oga", b".opus", b".m4a", b".aac", b".wma", b".alac",
    b".aiff", b".aif", b".ac3", b".dts", b".mka", b".amr", b".ape", b".wv", b".mpc",
];

fn ext_in(ext: &[u8], list: &[&[u8]]) -> bool {
    list.iter().any(|e| ext.eq_ignore_ascii_case(e))
}

fn is_media_file(name: &[u8], is_dir: bool) -> bool {
    if is_dir {
        return false;
    }
    let ext = file_ext(name);
    ext_in(ext, VIDEO_EXTS) || ext_in(ext, AUDIO_EXTS)
}

fn icon_for(name: &[u8], is_dir: bool) -> &'static CStr {
    if is_dir {
        return c"folder-symbolic";
    }
    let ext = file_ext(name);
    if ext.is_empty() {
        return c"text-x-generic-symbolic";
    }
    let is = |e: &[u8]| ext.eq_ignore_ascii_case(e);
    if is(b".png")
        || is(b".jpg")
        || is(b".jpeg")
        || is(b".webp")
        || is(b".gif")
        || is(b".svg")
        || is(b".bmp")
        || is(b".ico")
    {
        return c"image-x-generic-symbolic";
    }
    if ext_in(ext, VIDEO_EXTS) {
        return c"video-x-generic-symbolic";
    }
    if ext_in(ext, AUDIO_EXTS) {
        return c"audio-x-generic-symbolic";
    }
    if is(b".zip")
        || is(b".tar")
        || is(b".gz")
        || is(b".zst")
        || is(b".xz")
        || is(b".7z")
        || is(b".rar")
    {
        return c"package-x-generic-symbolic";
    }
    if is(b".pdf") || is(b".odt") || is(b".doc") || is(b".xls") {
        return c"x-office-document-symbolic";
    }
    if is_executable_ext(ext) {
        return c"application-x-executable-symbolic";
    }
    c"text-x-generic-symbolic"
}

const ARCHIVE_EXTS: &[&[u8]] = &[
    b".tar.gz",
    b".tar.bz2",
    b".tar.xz",
    b".tar.zst",
    b".tar.lz4",
    b".tgz",
    b".tbz2",
    b".tbz",
    b".txz",
    b".tzst",
    b".zip",
    b".tar",
    b".7z",
    b".rar",
    b".gz",
    b".bz2",
    b".xz",
    b".zst",
    b".lz4",
];

fn is_archive_lower(name_lower: &[u8], is_dir: bool) -> bool {
    if is_dir {
        return false;
    }
    ARCHIVE_EXTS.iter().any(|ext| name_lower.ends_with(ext))
}

fn archive_stem<'a>(name: &'a [u8], name_lower: &[u8]) -> &'a [u8] {
    for ext in ARCHIVE_EXTS {
        if name_lower.ends_with(ext) {
            if name.len() > ext.len() {
                return &name[..name.len() - ext.len()];
            }
            return b"";
        }
    }
    name
}

fn is_text_file(path: &CStr, name: &[u8]) -> bool {
    const TEXT_EXTS: &[&[u8]] = &[
        b".txt", b".md", b".rst", b".rs", b".zig", b".c", b".h", b".cpp", b".hpp", b".py",
        b".js", b".ts", b".tsx", b".jsx", b".json", b".toml", b".yaml", b".yml", b".ini",
        b".conf", b".cfg", b".sh", b".fish", b".bash", b".zsh", b".css", b".scss", b".html",
        b".htm", b".xml", b".csv", b".log", b".lock", b".nix", b".lua", b".go", b".java",
        b".kt", b".sql", b".diff", b".patch",
    ];
    const BINARY_EXTS: &[&[u8]] = &[
        b".png", b".jpg", b".jpeg", b".webp", b".gif", b".bmp", b".ico", b".pdf", b".mp3",
        b".flac", b".wav", b".ogg", b".m4a", b".opus", b".mp4", b".mkv", b".webm", b".mov",
        b".avi", b".zip", b".tar", b".gz", b".zst", b".xz", b".7z", b".rar", b".so", b".a",
        b".o", b".bin", b".exe", b".wasm",
    ];
    let ext = file_ext(name);
    if !ext.is_empty() {
        if TEXT_EXTS.iter().any(|te| ext.eq_ignore_ascii_case(te)) {
            return true;
        }
        if BINARY_EXTS.iter().any(|be| ext.eq_ignore_ascii_case(be)) {
            return false;
        }
    }
    unsafe { fs_is_text(path.as_ptr()) != 0 }
}

fn load_dir(path: &[u8]) -> bool {
    clear_entries();
    let Some(pz) = dup_z(path) else {
        return false;
    };
    let handle = unsafe { fs_opendir(pz.as_ptr()) };
    if handle.is_null() {
        return false;
    }

    let mut new_entries: Vec<Entry> = Vec::new();
    loop {
        let name_ptr = unsafe { fs_readdir(handle) };
        if name_ptr.is_null() {
            break;
        }
        let name = unsafe { cbytes(name_ptr) };
        let Ok(name_z) = CString::new(name) else {
            continue;
        };
        let name_lower: Vec<u8> = name.iter().map(|b| b.to_ascii_lowercase()).collect();
        let Ok(full) = join_path(path, name) else {
            continue;
        };
        let mut info: FsInfo = unsafe { std::mem::zeroed() };
        if unsafe { fs_stat_info(full.as_ptr(), &mut info) } != 0 {
            continue;
        }
        let size_val = if info.size < 0 { 0 } else { info.size as u64 };
        let size_text = format_size(size_val, info.is_dir != 0);
        let mut time_buf = [0 as c_char; 24];
        unsafe { fs_format_time(info.mtime, time_buf.as_mut_ptr(), time_buf.len()) };
        let time_text = unsafe { CStr::from_ptr(time_buf.as_ptr()) }
            .to_string_lossy()
            .into_owned();
        new_entries.push(Entry {
            name: name_z,
            name_lower,
            path: full,
            is_dir: info.is_dir != 0,
            is_symlink: info.is_link != 0,
            size_text,
            time_text,
        });
    }
    unsafe { fs_closedir(handle) };

    new_entries.sort_by(entry_less);
    state().entries = new_entries;
    true
}

struct RowData {
    icon: &'static CStr,
    name: CString,
    size: CString,
    time: CString,
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    if needle.len() > haystack.len() {
        return false;
    }
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn rebuild_rows() {
    unsafe { ui_clear_list() };

    let (rows, count) = {
        let st = state();
        st.visible.clear();
        st.selected_idx = -1;

        let filter_lower: Vec<u8> = st
            .filter_buf
            .as_ref()
            .map(|f| {
                f.as_bytes()
                    .iter()
                    .take(1024)
                    .map(|b| b.to_ascii_lowercase())
                    .collect()
            })
            .unwrap_or_default();
        let filter = filter_lower.as_slice();

        let mut vis: Vec<usize> = Vec::with_capacity(st.entries.len());
        if filter.is_empty() {
            for (i, e) in st.entries.iter().enumerate() {
                let bytes = e.name.as_bytes();
                if !st.show_hidden && !bytes.is_empty() && bytes[0] == b'.' {
                    continue;
                }
                vis.push(i);
            }
        } else {
            // Prefix matches first, then the rest of substring matches.
            for (i, e) in st.entries.iter().enumerate() {
                let bytes = e.name.as_bytes();
                if !st.show_hidden && !bytes.is_empty() && bytes[0] == b'.' {
                    continue;
                }
                if e.name_lower.starts_with(filter) {
                    vis.push(i);
                }
            }
            for (i, e) in st.entries.iter().enumerate() {
                let bytes = e.name.as_bytes();
                if !st.show_hidden && !bytes.is_empty() && bytes[0] == b'.' {
                    continue;
                }
                if e.name_lower.starts_with(filter) {
                    continue;
                }
                if !contains_bytes(&e.name_lower, filter) {
                    continue;
                }
                vis.push(i);
            }
        }

        let count = vis.len();
        let rows: Vec<RowData> = vis
            .iter()
            .map(|&ei| {
                let e = &st.entries[ei];
                RowData {
                    icon: icon_for(e.name.as_bytes(), e.is_dir),
                    name: e.name.clone(),
                    size: to_cstring(e.size_text.as_bytes()),
                    time: to_cstring(e.time_text.as_bytes()),
                }
            })
            .collect();
        st.visible = vis;
        (rows, count)
    };

    for row in &rows {
        unsafe {
            ui_add_row(
                row.icon.as_ptr(),
                row.name.as_ptr(),
                row.size.as_ptr(),
                row.time.as_ptr(),
            )
        };
    }
    set_status(&format!("{count} item"));
}

fn entry_total(path: &[u8], depth: usize, gen: u64, latest: &AtomicU64) -> u64 {
    if depth > 64 {
        return 0;
    }
    if latest.load(Ordering::SeqCst) != gen {
        return 0;
    }
    let Some(pz) = dup_z(path) else {
        return 0;
    };
    let handle = unsafe { fs_opendir(pz.as_ptr()) };
    if handle.is_null() {
        return 0;
    }
    let mut total: u64 = 0;
    let mut canceled = false;
    loop {
        if latest.load(Ordering::SeqCst) != gen {
            canceled = true;
            break;
        }
        let name_ptr = unsafe { fs_readdir(handle) };
        if name_ptr.is_null() {
            break;
        }
        let name = unsafe { cbytes(name_ptr) };
        let Ok(full) = join_path(path, name) else {
            continue;
        };
        let mut info: FsInfo = unsafe { std::mem::zeroed() };
        if unsafe { fs_stat_info(full.as_ptr(), &mut info) } != 0 {
            continue;
        }
        if info.is_dir != 0 && info.is_link == 0 {
            total = total.saturating_add(entry_total(full.as_bytes(), depth + 1, gen, latest));
        } else if info.is_file != 0 && info.size > 0 {
            total = total.saturating_add(info.size as u64);
        }
    }
    unsafe { fs_closedir(handle) };
    if canceled {
        0
    } else {
        total
    }
}

fn total_worker(path: CString, gen: u64) {
    let total = entry_total(path.as_bytes(), 0, gen, &TOTAL_LATEST);
    if TOTAL_LATEST.load(Ordering::SeqCst) != gen {
        return;
    }
    let msg = format!("Total: {}", format_size(total, false));
    let Ok(cmsg) = CString::new(msg) else {
        return;
    };
    unsafe { ui_set_total_size_async(gen, cmsg.as_ptr()) };
}

fn prop_size_text(total: u64) -> String {
    format!("{} ({} byte)", format_size(total, false), total)
}

fn prop_size_worker(path: CString, gen: u64) {
    let total = entry_total(path.as_bytes(), 0, gen, &PROP_LATEST);
    if PROP_LATEST.load(Ordering::SeqCst) != gen {
        return;
    }
    let Ok(msg) = CString::new(prop_size_text(total)) else {
        return;
    };
    unsafe { ui_set_prop_size_async(gen, msg.as_ptr()) };
}

fn update_total_size(dir: &[u8]) {
    let gen;
    {
        let st = state();
        st.total_gen += 1;
        gen = st.total_gen;
    }
    TOTAL_LATEST.store(gen, Ordering::SeqCst);
    unsafe { ui_set_total_loading(gen) };
    let Some(path_copy) = dup_z(dir) else {
        return;
    };
    let _ = std::thread::Builder::new().spawn(move || total_worker(path_copy, gen));
}

fn apply_resolved_path(resolved: &[u8], add_history: bool) -> bool {
    let Some(rz) = dup_z(resolved) else {
        return false;
    };
    let mut info: FsInfo = unsafe { std::mem::zeroed() };
    if unsafe { fs_stat_info(rz.as_ptr(), &mut info) } != 0 || info.is_dir == 0 {
        set_status(&format!("Bukan folder: {}", lossy(resolved)));
        return false;
    }
    if !load_dir(rz.as_bytes()) {
        set_status(&format!("Gagal membuka folder: {}", lossy(resolved)));
        return false;
    }

    {
        let st = state();
        st.current_dir = Some(rz.clone());
        if add_history {
            if let Some(h) = dup_z(rz.as_bytes()) {
                if st.hist_index + 1 < st.history.len() {
                    st.history.truncate(st.hist_index + 1);
                }
                st.history.push(h);
                if !st.history.is_empty() {
                    st.hist_index = st.history.len() - 1;
                }
            }
        }
    }

    let path_for_ui = state().current_dir.as_ref().unwrap().clone();
    unsafe { ui_set_path_text(path_for_ui.as_ptr()) };
    update_title();
    update_nav();
    update_total_size(path_for_ui.as_bytes());
    rebuild_rows();
    true
}

fn navigate_to(input_raw: &[u8], add_history: bool) -> bool {
    let trimmed = trim_ascii(input_raw);
    if trimmed.is_empty() {
        return false;
    }

    let home = home_bytes();
    let expanded: Vec<u8>;
    if trimmed[0] == b'~' {
        if trimmed.len() == 1 {
            expanded = home.to_vec();
        } else if trimmed[1] == b'/' {
            let mut v = Vec::with_capacity(home.len() + trimmed.len());
            v.extend_from_slice(home);
            v.extend_from_slice(&trimmed[1..]);
            expanded = v;
        } else {
            set_status(&format!("Path tidak ditemukan: {}", lossy(trimmed)));
            return false;
        }
    } else if trimmed[0] != b'/' {
        let base: Vec<u8> = state()
            .current_dir
            .as_ref()
            .map(|d| d.as_bytes().to_vec())
            .unwrap_or_else(|| home.to_vec());
        let mut v = Vec::with_capacity(base.len() + 1 + trimmed.len());
        v.extend_from_slice(&base);
        v.push(b'/');
        v.extend_from_slice(trimmed);
        expanded = v;
    } else {
        expanded = trimmed.to_vec();
    }

    let Some(ez) = dup_z(&expanded) else {
        return false;
    };
    let mut out_buf = [0 as c_char; 4096];
    if unsafe { fs_realpath(ez.as_ptr(), out_buf.as_mut_ptr(), out_buf.len()) } != 0 {
        set_status(&format!("Path tidak ditemukan: {}", lossy(trimmed)));
        return false;
    }
    let resolved = unsafe { CStr::from_ptr(out_buf.as_ptr()).to_bytes() }.to_vec();
    apply_resolved_path(&resolved, add_history)
}

fn reload_current() {
    let dir = state().current_dir.clone();
    if let Some(d) = dir {
        let _ = apply_resolved_path(d.as_bytes(), false);
    }
}

fn play_with_mpv(path: &CString) {
    let argv: [*const c_char; 4] = [c"mpv".as_ptr(), c"--".as_ptr(), path.as_ptr(), ptr::null()];
    if unsafe { fs_spawn_detached(argv.as_ptr()) } != 0 {
        let fallback: [*const c_char; 3] = [c"xdg-open".as_ptr(), path.as_ptr(), ptr::null()];
        unsafe { fs_spawn_detached(fallback.as_ptr()) };
    }
}

fn open_entry(path: &CString, name: &[u8], is_dir: bool) {
    if is_dir {
        let _ = navigate_to(path.as_bytes(), true);
        return;
    }
    if is_media_file(name, is_dir) {
        play_with_mpv(path);
        return;
    }
    if is_text_file(path, name) {
        let argv: [*const c_char; 5] = [
            c"foot".as_ptr(),
            c"-e".as_ptr(),
            c"micro".as_ptr(),
            path.as_ptr(),
            ptr::null(),
        ];
        unsafe { fs_spawn_detached(argv.as_ptr()) };
    } else {
        let argv: [*const c_char; 3] = [c"xdg-open".as_ptr(), path.as_ptr(), ptr::null()];
        unsafe { fs_spawn_detached(argv.as_ptr()) };
    }
}

fn selected_idx_in(st: &State) -> Option<usize> {
    if st.selected_idx < 0 {
        return None;
    }
    let vi = st.selected_idx as usize;
    let &ei = st.visible.get(vi)?;
    if ei < st.entries.len() {
        Some(ei)
    } else {
        None
    }
}

fn unique_target(dir: &[u8], name: &[u8]) -> Result<CString, ()> {
    let first = join_path(dir, name)?;
    if unsafe { fs_exists(first.as_ptr()) } == 0 {
        return Ok(first);
    }

    let ext = file_ext(name);
    let stem = &name[..name.len() - ext.len()];
    let mut n: usize = 1;
    while n < 10000 {
        let mut cand_name = Vec::with_capacity(stem.len() + 32 + ext.len());
        cand_name.extend_from_slice(stem);
        if n == 1 {
            cand_name.extend_from_slice(b" (copy)");
        } else {
            cand_name.extend_from_slice(format!(" (copy {n})").as_bytes());
        }
        cand_name.extend_from_slice(ext);
        let cand = join_path(dir, &cand_name)?;
        if unsafe { fs_exists(cand.as_ptr()) } == 0 {
            return Ok(cand);
        }
        n += 1;
    }
    Err(())
}

fn unique_dir_path(dir: &[u8], name: &[u8]) -> Result<CString, ()> {
    let first = join_path(dir, name)?;
    if unsafe { fs_exists(first.as_ptr()) } == 0 {
        return Ok(first);
    }

    let mut n: usize = 2;
    while n < 10000 {
        let mut cand_name = Vec::with_capacity(name.len() + 16);
        cand_name.extend_from_slice(name);
        cand_name.extend_from_slice(format!(" ({n})").as_bytes());
        let cand = join_path(dir, &cand_name)?;
        if unsafe { fs_exists(cand.as_ptr()) } == 0 {
            return Ok(cand);
        }
        n += 1;
    }
    Err(())
}

fn paste_one(src: &CString, cut: bool) -> bool {
    let Some(dir) = state().current_dir.clone() else {
        return false;
    };
    let name = base_name(src.as_bytes()).to_vec();
    let dst = match unique_target(dir.as_bytes(), &name) {
        Ok(d) => d,
        Err(_) => {
            set_status("Nama terlalu panjang");
            return false;
        }
    };
    if src.as_bytes() == dst.as_bytes() {
        set_status("Sumber dan tujuan sama");
        return false;
    }
    let rc: c_int = if cut {
        let argv: [*const c_char; 5] = [
            c"mv".as_ptr(),
            c"--".as_ptr(),
            src.as_ptr(),
            dst.as_ptr(),
            ptr::null(),
        ];
        unsafe { fs_spawn_wait(argv.as_ptr()) }
    } else {
        let argv: [*const c_char; 6] = [
            c"cp".as_ptr(),
            c"-a".as_ptr(),
            c"--".as_ptr(),
            src.as_ptr(),
            dst.as_ptr(),
            ptr::null(),
        ];
        unsafe { fs_spawn_wait(argv.as_ptr()) }
    };
    if rc == 0 {
        set_status(&format!(
            "{}: {}",
            if cut { "Dipindah" } else { "Disalin" },
            lossy(base_name(dst.as_bytes()))
        ));
        true
    } else {
        set_status(&format!(
            "Gagal {}: {}",
            if cut { "memindah" } else { "menyalin" },
            lossy(&name)
        ));
        false
    }
}

fn add_place_if_exists(sub: &[u8], icon: &'static CStr, label: &'static CStr) {
    let home = home_bytes();
    let p: Vec<u8> = if sub.is_empty() {
        home.to_vec()
    } else {
        let mut v = Vec::with_capacity(home.len() + 1 + sub.len());
        v.extend_from_slice(home);
        v.push(b'/');
        v.extend_from_slice(sub);
        v
    };
    let Some(pz) = dup_z(&p) else {
        return;
    };
    if unsafe { fs_exists(pz.as_ptr()) } == 0 {
        return;
    }
    state().places.push(pz);
    unsafe { ui_add_place(icon.as_ptr(), label.as_ptr()) };
}

// Exported callbacks called by GTK shim
#[no_mangle]
pub extern "C" fn zig_start() {
    clear_places();
    unsafe { ui_clear_places() };
    add_place_if_exists(b"", c"user-home-symbolic", c"Home");
    add_place_if_exists(b"Documents", c"folder-documents-symbolic", c"Documents");
    add_place_if_exists(b"Downloads", c"folder-download-symbolic", c"Downloads");
    add_place_if_exists(b"Pictures", c"folder-pictures-symbolic", c"Pictures");
    add_place_if_exists(b"Videos", c"folder-videos-symbolic", c"Videos");
    add_place_if_exists(b"Music", c"folder-music-symbolic", c"Music");
    add_place_if_exists(b"Desktop", c"user-desktop-symbolic", c"Desktop");
    add_place_if_exists(
        b".local/share/Trash/files",
        c"user-trash-symbolic",
        c"Trash",
    );
    if let Some(r) = dup_z(b"/") {
        state().places.push(r);
        unsafe { ui_add_place(c"drive-harddisk-symbolic".as_ptr(), c"Filesystem".as_ptr()) };
    }

    let initial = state().initial_path.clone();
    if let Some(p) = initial {
        if navigate_to(p.as_bytes(), true) {
            unsafe { ui_focus_list() };
            return;
        }
    }
    let mut cwd_buf = [0 as c_char; 4096];
    if unsafe { fs_getcwd(cwd_buf.as_mut_ptr(), cwd_buf.len()) } == 0 {
        let cwd = unsafe { CStr::from_ptr(cwd_buf.as_ptr()).to_bytes() }.to_vec();
        if navigate_to(&cwd, true) {
            unsafe { ui_focus_list() };
            return;
        }
    }
    let home = home_bytes().to_vec();
    let _ = navigate_to(&home, true);
    unsafe { ui_focus_list() };
}

#[no_mangle]
pub extern "C" fn zig_navigate_requested(path_c: *const c_char) {
    let p = unsafe { cbytes(path_c) }.to_vec();
    if navigate_to(&p, true) {
        unsafe { ui_focus_list() };
    } else {
        let cur = state().current_dir.clone();
        if let Some(d) = cur {
            unsafe { ui_set_path_text(d.as_ptr()) };
        }
    }
}

#[no_mangle]
pub extern "C" fn zig_cancel_path_edit() {
    let cur = state().current_dir.clone();
    if let Some(d) = cur {
        unsafe { ui_set_path_text(d.as_ptr()) };
    }
    unsafe { ui_focus_list() };
}

#[no_mangle]
pub extern "C" fn zig_back() {
    let old = state().hist_index;
    if old == 0 {
        return;
    }
    let new_idx = old - 1;
    let path = {
        let st = state();
        match st.history.get(new_idx) {
            Some(p) => p.as_bytes().to_vec(),
            None => return,
        }
    };
    state().hist_index = new_idx;
    if !apply_resolved_path(&path, false) {
        state().hist_index = old;
        return;
    }
    unsafe { ui_focus_list() };
}

#[no_mangle]
pub extern "C" fn zig_forward() {
    let old = state().hist_index;
    let path = {
        let st = state();
        if old + 1 >= st.history.len() {
            return;
        }
        st.history[old + 1].as_bytes().to_vec()
    };
    state().hist_index = old + 1;
    if !apply_resolved_path(&path, false) {
        state().hist_index = old;
        return;
    }
    unsafe { ui_focus_list() };
}

#[no_mangle]
pub extern "C" fn zig_up() {
    let Some(d) = state().current_dir.clone() else {
        return;
    };
    if d.as_bytes().len() <= 1 {
        return;
    }
    let parent = parent_path(d.as_bytes()).to_vec();
    if navigate_to(&parent, true) {
        unsafe { ui_focus_list() };
    }
}

#[no_mangle]
pub extern "C" fn zig_home() {
    let home = home_bytes().to_vec();
    if navigate_to(&home, true) {
        unsafe { ui_focus_list() };
    }
}

#[no_mangle]
pub extern "C" fn zig_refresh() {
    reload_current();
}

#[no_mangle]
pub extern "C" fn zig_rebuild_view() {
    rebuild_rows();
}

#[no_mangle]
pub extern "C" fn zig_hidden_toggled(active: c_int) {
    state().show_hidden = active != 0;
    rebuild_rows();
}

#[no_mangle]
pub extern "C" fn zig_filter_changed(text_c: *const c_char) {
    let t = unsafe { cbytes(text_c) }.to_vec();
    {
        let st = state();
        match &st.filter_buf {
            Some(f) => {
                if f.as_bytes() == t.as_slice() {
                    return;
                }
            }
            None => {
                if t.is_empty() {
                    return;
                }
            }
        }
    }
    free_filter();
    if !t.is_empty() {
        state().filter_buf = dup_z(&t);
    }
    rebuild_rows();
}

#[no_mangle]
pub extern "C" fn zig_place_clicked(idx: c_int) {
    if idx < 0 {
        return;
    }
    let path = {
        let st = state();
        match st.places.get(idx as usize) {
            Some(p) => p.clone(),
            None => return,
        }
    };
    if navigate_to(path.as_bytes(), true) {
        unsafe { ui_focus_list() };
    }
}

#[no_mangle]
pub extern "C" fn zig_row_activated(idx: c_int) {
    if idx < 0 {
        return;
    }
    let info = {
        let st = state();
        let vi = idx as usize;
        let Some(&ei) = st.visible.get(vi) else {
            return;
        };
        let Some(e) = st.entries.get(ei) else {
            return;
        };
        (e.path.clone(), e.name.clone(), e.is_dir)
    };
    open_entry(&info.0, info.1.as_bytes(), info.2);
}

#[no_mangle]
pub extern "C" fn zig_selection_changed(idx: c_int) {
    if idx < 0 {
        state().selected_idx = -1;
        let count = state().visible.len();
        set_status(&format!("{count} item"));
        return;
    }
    let info = {
        let st = state();
        let vi = idx as usize;
        let Some(&ei) = st.visible.get(vi) else {
            st.selected_idx = -1;
            return;
        };
        let Some(e) = st.entries.get(ei) else {
            st.selected_idx = -1;
            return;
        };
        st.selected_idx = idx;
        (e.name.clone(), e.is_dir, e.is_symlink, e.size_text.clone())
    };
    let kind = if info.1 {
        "Folder"
    } else if info.2 {
        "Symlink"
    } else {
        "File"
    };
    set_status(&format!(
        "{}  •  {}  •  {}",
        lossy(info.0.as_bytes()),
        kind,
        info.3
    ));
}

#[no_mangle]
pub extern "C" fn zig_activate_selected() {
    let info = {
        let st = state();
        selected_idx_in(st).map(|ei| {
            let e = &st.entries[ei];
            (e.path.clone(), e.name.clone(), e.is_dir)
        })
    };
    if let Some((path, name, is_dir)) = info {
        open_entry(&path, name.as_bytes(), is_dir);
    }
}

#[no_mangle]
pub extern "C" fn zig_show_properties() {
    let data = {
        let st = state();
        selected_idx_in(st).and_then(|ei| {
            let e = st.entries.get(ei)?;
            let mut info: FsInfo = unsafe { std::mem::zeroed() };
            if unsafe { fs_stat_info(e.path.as_ptr(), &mut info) } != 0 {
                return None;
            }
            Some((
                e.name.clone(),
                e.path.clone(),
                e.is_dir,
                e.is_symlink,
                info,
            ))
        })
    };
    let Some((name, path, is_dir, is_symlink, info)) = data else {
        set_status("Pilih item dulu");
        return;
    };

    let size_value = if info.size < 0 { 0 } else { info.size as u64 };
    let initial_size = if is_dir {
        "Menghitung...".to_string()
    } else {
        prop_size_text(size_value)
    };
    let type_text = entry_type_text(name.as_bytes(), is_dir, is_symlink);
    let perm_text = format_mode(info.mode);
    let owner_text = format!(
        "{} ({})  •  {} ({})",
        id_name(info.uid, false),
        info.uid,
        id_name(info.gid, true),
        info.gid
    );
    let mut time_buf = [0 as c_char; 24];
    unsafe { fs_format_time(info.mtime, time_buf.as_mut_ptr(), time_buf.len()) };
    let mtime_text = unsafe { CStr::from_ptr(time_buf.as_ptr()) }
        .to_string_lossy()
        .into_owned();

    let icon = icon_for(name.as_bytes(), is_dir);
    let c_size = to_cstring(initial_size.as_bytes());
    let c_type = to_cstring(type_text.as_bytes());
    let c_perm = to_cstring(perm_text.as_bytes());
    let c_owner = to_cstring(owner_text.as_bytes());
    let c_mtime = to_cstring(mtime_text.as_bytes());
    let gen = PROP_NEXT.fetch_add(1, Ordering::SeqCst);

    unsafe {
        ui_show_properties(
            icon.as_ptr(),
            name.as_ptr(),
            c_size.as_ptr(),
            c_type.as_ptr(),
            c_perm.as_ptr(),
            c_owner.as_ptr(),
            path.as_ptr(),
            c_mtime.as_ptr(),
            gen,
        )
    };

    if is_dir {
        PROP_LATEST.store(gen, Ordering::SeqCst);
        let spawned = std::thread::Builder::new()
            .spawn(move || prop_size_worker(path, gen))
            .is_ok();
        if !spawned && PROP_LATEST.load(Ordering::SeqCst) == gen {
            unsafe { ui_set_prop_size_async(gen, c"Gagal menghitung ukuran".as_ptr()) };
        }
    } else {
        PROP_LATEST.store(0, Ordering::SeqCst);
    }
}

#[no_mangle]
pub extern "C" fn zig_properties_closed() {
    PROP_LATEST.store(0, Ordering::SeqCst);
}

#[no_mangle]
pub extern "C" fn zig_new_folder() {
    {
        let st = state();
        st.prompt_kind = PromptKind::NewFolder;
        st.prompt_target = None;
    }
    unsafe {
        ui_show_prompt(
            c"Folder baru".as_ptr(),
            c"folder-baru".as_ptr(),
            c"Buat".as_ptr(),
        )
    };
}

#[no_mangle]
pub extern "C" fn zig_new_file() {
    {
        let st = state();
        st.prompt_kind = PromptKind::NewFile;
        st.prompt_target = None;
    }
    unsafe {
        ui_show_prompt(
            c"File baru".as_ptr(),
            c"file-baru".as_ptr(),
            c"Buat".as_ptr(),
        )
    };
}

#[no_mangle]
pub extern "C" fn zig_rename() {
    let info = {
        let st = state();
        selected_idx_in(st).map(|ei| {
            let e = &st.entries[ei];
            (e.path.clone(), e.name.clone())
        })
    };
    let Some((path, name)) = info else {
        set_status("Pilih item dulu");
        return;
    };
    {
        let st = state();
        st.prompt_target = Some(path);
        st.prompt_kind = PromptKind::Rename;
    }
    unsafe { ui_show_prompt(c"Ganti nama".as_ptr(), name.as_ptr(), c"Simpan".as_ptr()) };
}

fn copy_or_cut(cut: bool) {
    let info = {
        let st = state();
        selected_idx_in(st).map(|ei| {
            let e = &st.entries[ei];
            (e.path.clone(), e.name.clone())
        })
    };
    let Some((path, name)) = info else {
        set_status("Pilih item dulu");
        return;
    };
    {
        let st = state();
        st.clip_paths.clear();
        st.clip_paths.push(path);
        st.clip_cut = cut;
    }
    set_status(&format!(
        "{}: {}",
        if cut { "Dipotong" } else { "Disalin" },
        lossy(name.as_bytes())
    ));
}

#[no_mangle]
pub extern "C" fn zig_copy() {
    copy_or_cut(false);
}

#[no_mangle]
pub extern "C" fn zig_cut() {
    copy_or_cut(true);
}

#[no_mangle]
pub extern "C" fn zig_has_clip() -> c_int {
    if state().clip_paths.is_empty() {
        0
    } else {
        1
    }
}

#[no_mangle]
pub extern "C" fn zig_row_path(idx: c_int, out: *mut u8, cap: usize) -> c_int {
    if idx < 0 || cap == 0 || out.is_null() {
        return 0;
    }
    let path = {
        let st = state();
        let vi = idx as usize;
        let Some(&ei) = st.visible.get(vi) else {
            return 0;
        };
        let Some(e) = st.entries.get(ei) else {
            return 0;
        };
        e.path.as_bytes().to_vec()
    };
    if path.len() + 1 > cap {
        return 0;
    }
    unsafe {
        ptr::copy_nonoverlapping(path.as_ptr(), out, path.len());
        *out.add(path.len()) = 0;
    }
    1
}

fn drop_one(src: &[u8], dst_dir: &[u8], move_: bool) -> bool {
    let name = base_name(src);
    if name.is_empty() {
        return false;
    }
    if move_ && parent_path(src) == dst_dir {
        set_status(&format!("Sudah di folder ini: {}", lossy(name)));
        return false;
    }
    let dst = match unique_target(dst_dir, name) {
        Ok(d) => d,
        Err(_) => {
            set_status("Nama terlalu panjang");
            return false;
        }
    };
    if src == dst.as_bytes() {
        set_status("Sumber dan tujuan sama");
        return false;
    }
    if move_
        && dst.as_bytes().len() > src.len()
        && dst.as_bytes().starts_with(src)
        && dst.as_bytes()[src.len()] == b'/'
    {
        set_status("Tidak bisa pindah ke dalam folder sendiri");
        return false;
    }
    let Some(src_z) = dup_z(src) else {
        return false;
    };
    let rc: c_int = if move_ {
        let argv: [*const c_char; 5] = [
            c"mv".as_ptr(),
            c"--".as_ptr(),
            src_z.as_ptr(),
            dst.as_ptr(),
            ptr::null(),
        ];
        unsafe { fs_spawn_wait(argv.as_ptr()) }
    } else {
        let argv: [*const c_char; 6] = [
            c"cp".as_ptr(),
            c"-a".as_ptr(),
            c"--".as_ptr(),
            src_z.as_ptr(),
            dst.as_ptr(),
            ptr::null(),
        ];
        unsafe { fs_spawn_wait(argv.as_ptr()) }
    };
    if rc == 0 {
        set_status(&format!(
            "{}: {}",
            if move_ { "Dipindah" } else { "Disalin" },
            lossy(name)
        ));
        true
    } else {
        set_status(&format!(
            "Gagal {}: {}",
            if move_ { "memindah" } else { "menyalin" },
            lossy(name)
        ));
        false
    }
}

fn drop_files(paths: *const *const c_char, count: usize, dst_dir: &[u8], move_: bool) {
    if count == 0 || paths.is_null() {
        return;
    }
    let mut any_ok = false;
    for i in 0..count {
        let p = unsafe { *paths.add(i) };
        if p.is_null() {
            continue;
        }
        let src = unsafe { cbytes(p) };
        if drop_one(src, dst_dir, move_) {
            any_ok = true;
        }
    }
    if any_ok {
        reload_current();
    }
}

#[no_mangle]
pub extern "C" fn zig_drop_files_to_row(
    paths: *const *const c_char,
    count: c_int,
    row_idx: c_int,
    move_c: c_int,
) {
    if count <= 0 {
        return;
    }
    let mut target: Option<Vec<u8>> = None;
    if row_idx >= 0 {
        let st = state();
        if let Some(&ei) = st.visible.get(row_idx as usize) {
            if let Some(e) = st.entries.get(ei) {
                if e.is_dir {
                    target = Some(e.path.as_bytes().to_vec());
                }
            }
        }
    }
    let dir = match target {
        Some(d) => d,
        None => {
            let cur = state().current_dir.as_ref().map(|d| d.as_bytes().to_vec());
            match cur {
                Some(d) => d,
                None => return,
            }
        }
    };
    drop_files(paths, count as usize, &dir, move_c != 0);
}

#[no_mangle]
pub extern "C" fn zig_drop_files_to_place(
    paths: *const *const c_char,
    count: c_int,
    place_idx: c_int,
    move_c: c_int,
) {
    if count <= 0 || place_idx < 0 {
        return;
    }
    let Some(dst) = state()
        .places
        .get(place_idx as usize)
        .map(|p| p.as_bytes().to_vec())
    else {
        return;
    };
    drop_files(paths, count as usize, &dst, move_c != 0);
}

#[no_mangle]
pub extern "C" fn zig_selected_can_play() -> c_int {
    let st = state();
    let Some(ei) = selected_idx_in(st) else {
        return 0;
    };
    let e = &st.entries[ei];
    if is_media_file(e.name.as_bytes(), e.is_dir) {
        1
    } else {
        0
    }
}

#[no_mangle]
pub extern "C" fn zig_play_selected() {
    let path = selected_idx_in(state()).and_then(|ei| {
        let st = state();
        let e = st.entries.get(ei)?;
        if is_media_file(e.name.as_bytes(), e.is_dir) {
            Some(e.path.clone())
        } else {
            None
        }
    });
    if let Some(path) = path {
        play_with_mpv(&path);
    }
}

#[no_mangle]
pub extern "C" fn zig_selected_can_extract() -> c_int {
    let st = state();
    let Some(ei) = selected_idx_in(st) else {
        return 0;
    };
    let e = &st.entries[ei];
    if is_archive_lower(&e.name_lower, e.is_dir) {
        1
    } else {
        0
    }
}

fn extract_selected(here: bool) {
    let info = {
        let st = state();
        let Some(ei) = selected_idx_in(st) else {
            set_status("Pilih file dulu");
            return;
        };
        let e = &st.entries[ei];
        (
            e.path.clone(),
            e.name.clone(),
            e.name_lower.clone(),
            e.is_dir,
        )
    };
    let (path, name, name_lower, is_dir) = info;
    if !is_archive_lower(&name_lower, is_dir) {
        set_status(&format!("Bukan file kompres: {}", lossy(name.as_bytes())));
        return;
    }
    let Some(dir) = state().current_dir.clone() else {
        return;
    };
    if here {
        let argv: [*const c_char; 6] = [
            c"bsdtar".as_ptr(),
            c"-xf".as_ptr(),
            path.as_ptr(),
            c"-C".as_ptr(),
            dir.as_ptr(),
            ptr::null(),
        ];
        if unsafe { fs_spawn_wait(argv.as_ptr()) } == 0 {
            set_status("Diekstrak di sini");
            reload_current();
        } else {
            set_status(&format!("Gagal ekstrak: {}", lossy(name.as_bytes())));
        }
        return;
    }
    let stem = archive_stem(name.as_bytes(), &name_lower);
    let dst_name = if stem.is_empty() { b"extracted".as_slice() } else { stem };
    let dst = match unique_dir_path(dir.as_bytes(), dst_name) {
        Ok(d) => d,
        Err(_) => {
            set_status("Gagal menentukan folder tujuan");
            return;
        }
    };
    if unsafe { fs_mkdir(dst.as_ptr()) } != 0 {
        set_status(&format!(
            "Gagal membuat folder: {}",
            lossy(base_name(dst.as_bytes()))
        ));
        return;
    }
    let argv: [*const c_char; 6] = [
        c"bsdtar".as_ptr(),
        c"-xf".as_ptr(),
        path.as_ptr(),
        c"-C".as_ptr(),
        dst.as_ptr(),
        ptr::null(),
    ];
    if unsafe { fs_spawn_wait(argv.as_ptr()) } == 0 {
        set_status(&format!(
            "Diekstrak ke: {}",
            lossy(base_name(dst.as_bytes()))
        ));
        reload_current();
    } else {
        let rmdir_argv: [*const c_char; 4] = [
            c"rmdir".as_ptr(),
            c"--".as_ptr(),
            dst.as_ptr(),
            ptr::null(),
        ];
        unsafe { fs_spawn_wait(rmdir_argv.as_ptr()) };
        set_status(&format!("Gagal ekstrak: {}", lossy(name.as_bytes())));
    }
}

#[no_mangle]
pub extern "C" fn zig_extract_selected() {
    extract_selected(false);
}

#[no_mangle]
pub extern "C" fn zig_extract_here() {
    extract_selected(true);
}

#[no_mangle]
pub extern "C" fn zig_paste() {
    let (clips, cut) = {
        let st = state();
        (st.clip_paths.clone(), st.clip_cut)
    };
    if clips.is_empty() {
        set_status("Clipboard kosong");
        return;
    }
    if state().current_dir.is_none() {
        return;
    }
    let mut any_ok = false;
    let mut all_ok = true;
    for src in &clips {
        if paste_one(src, cut) {
            any_ok = true;
        } else {
            all_ok = false;
        }
    }
    if any_ok {
        reload_current();
    }
    if cut && all_ok {
        clear_clip();
        state().clip_cut = false;
    }
}

#[no_mangle]
pub extern "C" fn zig_trash() {
    let info = {
        let st = state();
        selected_idx_in(st).map(|ei| {
            let e = &st.entries[ei];
            (e.path.clone(), e.name.clone())
        })
    };
    let Some((path, name)) = info else {
        set_status("Pilih item dulu");
        return;
    };
    if unsafe { fs_trash(path.as_ptr()) } == 0 {
        set_status(&format!("Dibuang ke trash: {}", lossy(name.as_bytes())));
        reload_current();
    } else {
        set_status(&format!("Gagal membuang: {}", lossy(name.as_bytes())));
    }
}

#[no_mangle]
pub extern "C" fn zig_terminal() {
    let Some(dir) = state().current_dir.clone() else {
        return;
    };
    let opt = to_cstring(format!("--working-directory={}", lossy(dir.as_bytes())).as_bytes());
    let argv: [*const c_char; 3] = [c"foot".as_ptr(), opt.as_ptr(), ptr::null()];
    unsafe { fs_spawn_detached(argv.as_ptr()) };
}

#[no_mangle]
pub extern "C" fn zig_prompt_ok(text_c: *const c_char) -> c_int {
    let kind = state().prompt_kind;
    if kind == PromptKind::None {
        return 1;
    }
    let raw = trim_ascii(unsafe { cbytes(text_c) }).to_vec();
    if raw.is_empty() {
        set_status("Nama tidak boleh kosong");
        return 0;
    }
    if raw.contains(&b'/') {
        set_status("Nama tidak boleh mengandung '/'");
        return 0;
    }
    let Some(dir) = state().current_dir.clone() else {
        return 1;
    };
    let Ok(target) = join_path(dir.as_bytes(), &raw) else {
        return 0;
    };

    let ok: bool = match kind {
        PromptKind::NewFolder => unsafe { fs_mkdir(target.as_ptr()) == 0 },
        PromptKind::NewFile => unsafe { fs_create_file(target.as_ptr()) == 0 },
        PromptKind::Rename => {
            let old = state().prompt_target.clone();
            let Some(old) = old else {
                return 1;
            };
            if old.as_bytes() == target.as_bytes() {
                let st = state();
                st.prompt_target = None;
                st.prompt_kind = PromptKind::None;
                return 1;
            }
            unsafe { fs_rename_path(old.as_ptr(), target.as_ptr()) == 0 }
        }
        PromptKind::None => true,
    };

    if !ok {
        let op = match kind {
            PromptKind::NewFolder => "Buat folder",
            PromptKind::NewFile => "Buat file",
            PromptKind::Rename => "Ganti nama",
            PromptKind::None => "",
        };
        set_status(&format!("{op} gagal: {}", lossy(&raw)));
        return 0;
    }

    let done = match kind {
        PromptKind::NewFolder => "Folder dibuat",
        PromptKind::NewFile => "File dibuat",
        PromptKind::Rename => "Nama diganti",
        PromptKind::None => "",
    };
    set_status(&format!("{done}: {}", lossy(&raw)));
    {
        let st = state();
        st.prompt_target = None;
        st.prompt_kind = PromptKind::None;
    }
    reload_current();
    1
}

#[no_mangle]
pub extern "C" fn zig_prompt_cancel() {
    let st = state();
    st.prompt_target = None;
    st.prompt_kind = PromptKind::None;
}

fn main() {
    let mut args = std::env::args_os();
    let _ = args.next();
    if let Some(arg) = args.next() {
        let bytes = arg.as_os_str().as_bytes();
        if let Some(c) = dup_z(bytes) {
            state().initial_path = Some(c);
        }
    }
    unsafe {
        ui_run();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_match_zig_behavior() {
        assert_eq!(parent_path(b"/"), b"/");
        assert_eq!(parent_path(b"/home/topi"), b"/home");
        assert_eq!(parent_path(b"/home"), b"/");
        assert_eq!(parent_path(b"relative"), b"/");
        assert_eq!(base_name(b"/home/topi/"), b"topi");
        assert_eq!(base_name(b"file.txt"), b"file.txt");
        assert_eq!(base_name(b"/"), b"");
        assert_eq!(join_path(b"/", b"tmp").unwrap().as_bytes(), b"/tmp");
        assert_eq!(join_path(b"/home", b"x").unwrap().as_bytes(), b"/home/x");
        assert_eq!(file_ext(b"archive.tar.gz"), b".gz");
        assert_eq!(file_ext(b".hidden"), b"");
        assert_eq!(file_ext(b"noext"), b"");
    }

    #[test]
    fn sizes_match_zig_format() {
        assert_eq!(format_size(0, false), "0 B");
        assert_eq!(format_size(1023, false), "1023 B");
        assert_eq!(format_size(1024, false), "1.0 KiB");
        assert_eq!(format_size(1536, false), "1.5 KiB");
        assert_eq!(format_size(1024 * 1024, false), "1.0 MiB");
        assert_eq!(format_size(42, true), "-");
    }

    #[test]
    fn mode_and_properties_helpers_work() {
        assert_eq!(format_mode(0o040755), "drwxr-xr-x (0755)");
        assert_eq!(format_mode(0o100644), "-rw-r--r-- (0644)");
        assert_eq!(format_mode(0o104755), "-rwsr-xr-x (4755)");
        assert_eq!(format_mode(0o041777), "drwxrwxrwt (1777)");
        assert_eq!(entry_type_text(b"dir", true, false), "Folder");
        assert_eq!(entry_type_text(b"a.png", false, false), "File PNG");
        assert_eq!(entry_type_text(b"link", false, true), "Symlink (file)");
        assert_eq!(prop_size_text(1536), "1.5 KiB (1536 byte)");
    }

    #[test]
    fn archive_helpers_work() {
        assert!(is_archive_lower(b"foo.tar.gz", false));
        assert!(!is_archive_lower(b"foo.tar.gz", true));
        assert!(!is_archive_lower(b"foo.txt", false));
        assert_eq!(archive_stem(b"Foo.Tar.Gz", b"foo.tar.gz"), b"Foo");
        assert_eq!(archive_stem(b"foo.zip", b"foo.zip"), b"foo");
        assert_eq!(archive_stem(b"a.txt", b"a.txt"), b"a.txt");
    }

    #[test]
    fn trimming_icons_and_search() {
        assert_eq!(trim_ascii(b"  /tmp/x \t\r\n"), b"/tmp/x");
        assert_eq!(trim_ascii(b"   "), b"");
        assert_eq!(icon_for(b"dir", true).to_bytes(), b"folder-symbolic");
        assert_eq!(
            icon_for(b"a.PNG", false).to_bytes(),
            b"image-x-generic-symbolic"
        );
        assert_eq!(
            icon_for(b"run.sh", false).to_bytes(),
            b"application-x-executable-symbolic"
        );
        assert_eq!(
            icon_for(b"notes.md", false).to_bytes(),
            b"text-x-generic-symbolic"
        );
        assert!(contains_bytes(b"hello world", b"lo w"));
        assert!(!contains_bytes(b"hello", b"world"));
        assert!(contains_bytes(b"hello", b""));
    }
}
