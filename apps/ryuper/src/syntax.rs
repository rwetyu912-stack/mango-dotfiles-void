pub const SYN_NORMAL: u8 = 0;
pub const SYN_KEYWORD: u8 = 1;
pub const SYN_TYPE: u8 = 2;
pub const SYN_STRING: u8 = 3;
pub const SYN_COMMENT: u8 = 4;
pub const SYN_NUMBER: u8 = 5;
pub const SYN_PREPROC: u8 = 6;
pub const SYN_HEADING: u8 = 7;
pub const SYN_LINK: u8 = 8;

const SF_SLASH_COMMENT: u32 = 1 << 0;
const SF_HASH_COMMENT: u32 = 1 << 1;
const SF_BLOCK_COMMENT: u32 = 1 << 2;
const SF_PREPROC: u32 = 1 << 3;
const SF_SQ_STRING: u32 = 1 << 4;
const SF_DQ_STRING: u32 = 1 << 5;
const SF_BT_STRING: u32 = 1 << 6;
const SF_TRIPLE: u32 = 1 << 7;
const SF_RUST_LIFETIME: u32 = 1 << 8;
const SF_SHELL_VAR: u32 = 1 << 9;
const SF_DECORATOR: u32 = 1 << 10;
const SF_MARKDOWN: u32 = 1 << 11;

const ST_NORMAL: u8 = 0;
const ST_BLOCK_COMMENT: u8 = 1;
const ST_TRIPLE_DQ: u8 = 2;
const ST_TRIPLE_SQ: u8 = 3;
const ST_BACKTICK: u8 = 4;
const ST_MD_FENCE: u8 = 5;

#[derive(Debug)]
pub struct SyntaxDef {
    pub name: &'static str,
    pub exts: &'static [&'static str],
    flags: u32,
    keywords: &'static [&'static str],
    types: &'static [&'static str],
}

const C_EXT: &[&str] = &["c", "h"];
const CPP_EXT: &[&str] = &["cpp", "cc", "cxx", "hpp", "hh", "hxx", "c++", "h++"];
const RUST_EXT: &[&str] = &["rs"];
const PY_EXT: &[&str] = &["py", "pyw", "pyi"];
const GO_EXT: &[&str] = &["go"];
const JS_EXT: &[&str] = &["js", "mjs", "cjs", "jsx"];
const TS_EXT: &[&str] = &["ts", "tsx", "mts", "cts"];
const JSON_EXT: &[&str] = &["json"];
const SH_EXT: &[&str] = &["sh", "bash", "zsh", "fish", "ksh"];
const MD_EXT: &[&str] = &["md", "markdown", "mdx"];
const MAKE_EXT: &[&str] = &["mk", "mak"];

const C_KW: &[&str] = &[
    "auto",
    "break",
    "case",
    "const",
    "continue",
    "default",
    "do",
    "else",
    "enum",
    "extern",
    "for",
    "goto",
    "if",
    "inline",
    "register",
    "restrict",
    "return",
    "sizeof",
    "static",
    "struct",
    "switch",
    "typedef",
    "union",
    "volatile",
    "while",
    "_Alignas",
    "_Alignof",
    "_Atomic",
    "_Bool",
    "_Complex",
    "_Generic",
    "_Imaginary",
    "_Noreturn",
    "_Static_assert",
    "_Thread_local",
    "NULL",
    "true",
    "false",
];
const C_TYPES: &[&str] = &[
    "char",
    "double",
    "float",
    "int",
    "long",
    "short",
    "signed",
    "unsigned",
    "void",
    "size_t",
    "ssize_t",
    "ptrdiff_t",
    "intptr_t",
    "uintptr_t",
    "int8_t",
    "int16_t",
    "int32_t",
    "int64_t",
    "uint8_t",
    "uint16_t",
    "uint32_t",
    "uint64_t",
    "bool",
    "FILE",
];

const CPP_KW: &[&str] = &[
    "alignas",
    "alignof",
    "and",
    "and_eq",
    "asm",
    "auto",
    "bitand",
    "bitor",
    "break",
    "case",
    "catch",
    "class",
    "compl",
    "concept",
    "const",
    "consteval",
    "constexpr",
    "constinit",
    "const_cast",
    "continue",
    "co_await",
    "co_return",
    "co_yield",
    "decltype",
    "default",
    "delete",
    "do",
    "dynamic_cast",
    "else",
    "enum",
    "explicit",
    "export",
    "extern",
    "final",
    "for",
    "friend",
    "goto",
    "if",
    "inline",
    "mutable",
    "namespace",
    "new",
    "noexcept",
    "not",
    "not_eq",
    "operator",
    "or",
    "or_eq",
    "override",
    "private",
    "protected",
    "public",
    "register",
    "reinterpret_cast",
    "requires",
    "return",
    "sizeof",
    "static",
    "static_assert",
    "static_cast",
    "struct",
    "switch",
    "template",
    "this",
    "thread_local",
    "throw",
    "try",
    "typedef",
    "typeid",
    "typename",
    "union",
    "using",
    "virtual",
    "volatile",
    "while",
    "xor",
    "xor_eq",
    "NULL",
    "true",
    "false",
    "nullptr",
];
const CPP_TYPES: &[&str] = &[
    "char",
    "char8_t",
    "char16_t",
    "char32_t",
    "double",
    "float",
    "int",
    "long",
    "short",
    "signed",
    "unsigned",
    "void",
    "wchar_t",
    "bool",
    "size_t",
    "ssize_t",
    "std",
    "string",
    "vector",
    "map",
    "set",
    "unordered_map",
    "unordered_set",
    "shared_ptr",
    "unique_ptr",
    "int8_t",
    "int16_t",
    "int32_t",
    "int64_t",
    "uint8_t",
    "uint16_t",
    "uint32_t",
    "uint64_t",
];

const RUST_KW: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "unsafe", "use", "where", "while",
];
const RUST_TYPES: &[&str] = &[
    "bool", "char", "str", "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64",
    "u128", "usize", "f32", "f64", "String", "Vec", "Option", "Result", "Box", "Rc", "Arc",
    "HashMap", "HashSet",
];

const PY_KW: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield",
];
const PY_TYPES: &[&str] = &[
    "int",
    "float",
    "str",
    "bool",
    "list",
    "dict",
    "set",
    "tuple",
    "bytes",
    "bytearray",
    "object",
    "type",
    "complex",
    "range",
    "print",
    "len",
    "self",
    "cls",
    "Exception",
    "ValueError",
    "TypeError",
    "KeyError",
];

const GO_KW: &[&str] = &[
    "break",
    "case",
    "chan",
    "const",
    "continue",
    "default",
    "defer",
    "else",
    "fallthrough",
    "for",
    "func",
    "go",
    "goto",
    "if",
    "import",
    "interface",
    "map",
    "package",
    "range",
    "return",
    "select",
    "struct",
    "switch",
    "type",
    "var",
];
const GO_TYPES: &[&str] = &[
    "bool",
    "byte",
    "complex64",
    "complex128",
    "error",
    "float32",
    "float64",
    "int",
    "int8",
    "int16",
    "int32",
    "int64",
    "rune",
    "string",
    "uint",
    "uint8",
    "uint16",
    "uint32",
    "uint64",
    "uintptr",
    "any",
    "true",
    "false",
    "nil",
    "iota",
];

const JS_KW: &[&str] = &[
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "export",
    "extends",
    "finally",
    "for",
    "function",
    "if",
    "import",
    "in",
    "instanceof",
    "let",
    "new",
    "return",
    "super",
    "switch",
    "this",
    "throw",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "yield",
    "async",
    "await",
    "of",
    "static",
    "get",
    "set",
];
const JS_TYPES: &[&str] = &[
    "true",
    "false",
    "null",
    "undefined",
    "NaN",
    "Infinity",
    "Array",
    "Object",
    "String",
    "Number",
    "Boolean",
    "Promise",
    "Map",
    "Set",
    "Date",
    "RegExp",
    "JSON",
    "Math",
    "console",
    "document",
    "window",
];

const TS_KW: &[&str] = &[
    "abstract",
    "as",
    "asserts",
    "bigint",
    "declare",
    "enum",
    "implements",
    "infer",
    "interface",
    "is",
    "keyof",
    "module",
    "namespace",
    "never",
    "override",
    "readonly",
    "require",
    "satisfies",
    "type",
    "unique",
    "unknown",
    "from",
    "global",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "default",
    "delete",
    "do",
    "else",
    "export",
    "extends",
    "finally",
    "for",
    "function",
    "if",
    "import",
    "in",
    "instanceof",
    "let",
    "new",
    "return",
    "super",
    "switch",
    "this",
    "throw",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "yield",
    "async",
    "await",
    "of",
    "static",
    "get",
    "set",
];
const TS_TYPES: &[&str] = &[
    "any",
    "boolean",
    "never",
    "number",
    "object",
    "string",
    "symbol",
    "unknown",
    "void",
    "bigint",
    "true",
    "false",
    "null",
    "undefined",
    "Array",
    "Object",
    "String",
    "Number",
    "Boolean",
    "Promise",
    "Map",
    "Set",
    "Date",
    "RegExp",
    "JSON",
    "Math",
    "console",
];

const JSON_KW: &[&str] = &["true", "false", "null"];
const JSON_TYPES: &[&str] = &[];

const SH_KW: &[&str] = &[
    "if", "then", "else", "elif", "fi", "for", "while", "until", "do", "done", "case", "esac",
    "function", "in", "select", "time", "coproc", "break", "continue", "return", "exit", "export",
    "local", "readonly", "unset", "shift", "eval", "exec", "source", "alias", "declare", "typeset",
];
const SH_TYPES: &[&str] = &[
    "echo", "printf", "cd", "pwd", "test", "true", "false", "set", "trap", "read", "wait",
    "command", "builtin", "type", "umask", "ulimit", "bash", "sh", "zsh", "fish",
];

const MAKE_KW: &[&str] = &[
    "ifeq", "ifneq", "ifdef", "ifndef", "else", "endif", "include", "-include", "sinclude",
    "define", "endef", "override", "export", "unexport", "vpath", "private", "undefine",
];
const MAKE_TYPES: &[&str] = &["PHONY", "DEFAULT", "PRECIOUS", "SUFFIXES"];

static SYNTAX_TABLE: &[SyntaxDef] = &[
    SyntaxDef {
        name: "c",
        exts: C_EXT,
        flags: SF_SLASH_COMMENT | SF_BLOCK_COMMENT | SF_PREPROC | SF_SQ_STRING | SF_DQ_STRING,
        keywords: C_KW,
        types: C_TYPES,
    },
    SyntaxDef {
        name: "cpp",
        exts: CPP_EXT,
        flags: SF_SLASH_COMMENT | SF_BLOCK_COMMENT | SF_PREPROC | SF_SQ_STRING | SF_DQ_STRING,
        keywords: CPP_KW,
        types: CPP_TYPES,
    },
    SyntaxDef {
        name: "rust",
        exts: RUST_EXT,
        flags: SF_SLASH_COMMENT | SF_BLOCK_COMMENT | SF_SQ_STRING | SF_DQ_STRING | SF_RUST_LIFETIME,
        keywords: RUST_KW,
        types: RUST_TYPES,
    },
    SyntaxDef {
        name: "python",
        exts: PY_EXT,
        flags: SF_HASH_COMMENT | SF_TRIPLE | SF_SQ_STRING | SF_DQ_STRING | SF_DECORATOR,
        keywords: PY_KW,
        types: PY_TYPES,
    },
    SyntaxDef {
        name: "go",
        exts: GO_EXT,
        flags: SF_SLASH_COMMENT | SF_BLOCK_COMMENT | SF_SQ_STRING | SF_DQ_STRING | SF_BT_STRING,
        keywords: GO_KW,
        types: GO_TYPES,
    },
    SyntaxDef {
        name: "javascript",
        exts: JS_EXT,
        flags: SF_SLASH_COMMENT | SF_BLOCK_COMMENT | SF_SQ_STRING | SF_DQ_STRING | SF_BT_STRING,
        keywords: JS_KW,
        types: JS_TYPES,
    },
    SyntaxDef {
        name: "typescript",
        exts: TS_EXT,
        flags: SF_SLASH_COMMENT | SF_BLOCK_COMMENT | SF_SQ_STRING | SF_DQ_STRING | SF_BT_STRING,
        keywords: TS_KW,
        types: TS_TYPES,
    },
    SyntaxDef {
        name: "json",
        exts: JSON_EXT,
        flags: SF_DQ_STRING,
        keywords: JSON_KW,
        types: JSON_TYPES,
    },
    SyntaxDef {
        name: "shell",
        exts: SH_EXT,
        flags: SF_HASH_COMMENT | SF_SQ_STRING | SF_DQ_STRING | SF_BT_STRING | SF_SHELL_VAR,
        keywords: SH_KW,
        types: SH_TYPES,
    },
    SyntaxDef {
        name: "markdown",
        exts: MD_EXT,
        flags: SF_MARKDOWN,
        keywords: &[],
        types: &[],
    },
    SyntaxDef {
        name: "make",
        exts: MAKE_EXT,
        flags: SF_HASH_COMMENT | SF_SQ_STRING | SF_DQ_STRING | SF_SHELL_VAR,
        keywords: MAKE_KW,
        types: MAKE_TYPES,
    },
];

fn str_contains_ci(hay: &[u8], needle: &str) -> bool {
    let n = needle.as_bytes();
    if n.is_empty() || n.len() > hay.len() {
        return false;
    }
    for i in 0..=hay.len() - n.len() {
        let mut ok = true;
        for j in 0..n.len() {
            if hay[i + j].to_ascii_lowercase() != n[j] {
                ok = false;
                break;
            }
        }
        if ok {
            return true;
        }
    }
    false
}

pub fn syntax_find(name: &str) -> Option<&'static SyntaxDef> {
    let key = name.trim().to_ascii_lowercase();
    if key.is_empty() || key.len() >= 64 {
        return None;
    }
    let canon = match key.as_str() {
        "py" => "python",
        "rs" => "rust",
        "js" | "node" => "javascript",
        "ts" => "typescript",
        "c++" | "cc" | "cxx" => "cpp",
        "sh" | "bash" | "zsh" | "fish" | "ksh" => "shell",
        "md" => "markdown",
        "golang" => "go",
        "makefile" | "mk" => "make",
        _ => key.as_str(),
    };
    SYNTAX_TABLE.iter().find(|s| s.name == canon)
}

pub fn syntax_detect(path: Option<&str>, first_line: &[u8]) -> Option<&'static SyntaxDef> {
    let path = path.unwrap_or("");
    let base = path.rsplit('/').next().unwrap_or(path);
    if matches!(base, "Makefile" | "makefile" | "GNUmakefile") {
        return syntax_find("make");
    }
    if let Some(dot) = base.rfind('.') {
        let ext = &base[dot + 1..];
        if !ext.is_empty() {
            for syn in SYNTAX_TABLE {
                if syn.exts.iter().any(|e| e.eq_ignore_ascii_case(ext)) {
                    return Some(syn);
                }
            }
        }
    }
    if first_line.len() >= 2 && first_line[0] == b'#' && first_line[1] == b'!' {
        if str_contains_ci(first_line, "python") {
            return syntax_find("python");
        }
        if str_contains_ci(first_line, "node") {
            return syntax_find("javascript");
        }
        if str_contains_ci(first_line, "bash")
            || str_contains_ci(first_line, "zsh")
            || str_contains_ci(first_line, "fish")
            || str_contains_ci(first_line, "/sh")
        {
            return syntax_find("shell");
        }
    }
    None
}

pub fn syntax_name(syn: Option<&SyntaxDef>) -> &'static str {
    syn.map(|s| s.name).unwrap_or("text")
}

pub fn syntax_is(syn: Option<&SyntaxDef>, name: &str) -> bool {
    matches!(syn, Some(s) if s.name == name)
}

fn mark_kinds(kinds: &mut [u8], start: usize, end: usize, kind: u8) {
    if kind == SYN_NORMAL || end <= start || start >= kinds.len() {
        return;
    }
    let end = end.min(kinds.len());
    for b in &mut kinds[start..end] {
        *b = kind;
    }
}

fn is_ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c >= 0x80
}

fn is_ident_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80
}

fn in_word_list(s: &[u8], list: &[&str]) -> bool {
    list.iter().any(|w| w.as_bytes() == s)
}

fn find_seq(s: &[u8], from: usize, seq: &[u8]) -> Option<usize> {
    if seq.is_empty() || s.len() < seq.len() || from > s.len() - seq.len() {
        return None;
    }
    (from..=s.len() - seq.len()).find(|&i| &s[i..i + seq.len()] == seq)
}

fn find_quote_close(s: &[u8], from: usize, delim: &[u8]) -> Option<usize> {
    let dlen = delim.len();
    let mut i = from;
    while i + dlen <= s.len() {
        if s[i] == b'\\' {
            i += if i + 1 < s.len() { 2 } else { 1 };
            continue;
        }
        if &s[i..i + dlen] == delim {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn lex_markdown(s: &[u8], start_state: u8, kinds: &mut [u8]) -> u8 {
    let len = s.len();
    let mut st = start_state;
    let mut fns = 0;
    while fns < len && (s[fns] == b' ' || s[fns] == b'\t') {
        fns += 1;
    }
    let fence = len.saturating_sub(fns) >= 3
        && ((s[fns] == b'`' && s[fns + 1] == b'`' && s[fns + 2] == b'`')
            || (s[fns] == b'~' && s[fns + 1] == b'~' && s[fns + 2] == b'~'));
    if st == ST_MD_FENCE {
        if fence {
            mark_kinds(kinds, 0, len, SYN_PREPROC);
            st = ST_NORMAL;
        } else {
            mark_kinds(kinds, 0, len, SYN_STRING);
        }
    } else if fence {
        mark_kinds(kinds, 0, len, SYN_PREPROC);
        st = ST_MD_FENCE;
    } else if fns < len && s[fns] == b'#' {
        mark_kinds(kinds, 0, len, SYN_HEADING);
    } else {
        if fns < len && s[fns] == b'>' {
            mark_kinds(kinds, fns, fns + 1, SYN_COMMENT);
        }
        if fns + 1 < len
            && matches!(s[fns], b'-' | b'*' | b'+')
            && (s[fns + 1] == b' ' || s[fns + 1] == b'\t')
        {
            mark_kinds(kinds, fns, fns + 1, SYN_KEYWORD);
        } else if fns < len && s[fns].is_ascii_digit() {
            let mut j = fns;
            while j < len && s[j].is_ascii_digit() {
                j += 1;
            }
            if j + 1 < len
                && (s[j] == b'.' || s[j] == b')')
                && (s[j + 1] == b' ' || s[j + 1] == b'\t')
            {
                mark_kinds(kinds, fns, j + 1, SYN_KEYWORD);
            }
        }
        let mut i = 0;
        while i < len {
            if s[i] == b'`' {
                let mut j = i + 1;
                while j < len && s[j] != b'`' {
                    j += 1;
                }
                if j < len {
                    mark_kinds(kinds, i, j + 1, SYN_STRING);
                    i = j + 1;
                } else {
                    mark_kinds(kinds, i, len, SYN_STRING);
                    break;
                }
            } else if s[i] == b'[' {
                let mut j = i + 1;
                while j < len && s[j] != b']' {
                    j += 1;
                }
                if j + 1 < len && s[j + 1] == b'(' {
                    let mut k = j + 2;
                    while k < len && s[k] != b')' {
                        k += 1;
                    }
                    if k < len {
                        mark_kinds(kinds, i, k + 1, SYN_LINK);
                        i = k + 1;
                        continue;
                    }
                }
                i += 1;
            } else if s[i] == b'*' && i + 1 < len && s[i + 1] == b'*' {
                let mut j = i + 2;
                while j + 1 < len && !(s[j] == b'*' && s[j + 1] == b'*') {
                    j += 1;
                }
                if j + 1 < len {
                    mark_kinds(kinds, i, j + 2, SYN_TYPE);
                    i = j + 2;
                } else {
                    i += 1;
                }
            } else {
                i += 1;
            }
        }
    }
    st
}

pub fn syntax_lex_line(syn: &SyntaxDef, data: &[u8], start_state: u8, kinds: &mut [u8]) -> u8 {
    for k in kinds.iter_mut() {
        *k = SYN_NORMAL;
    }
    if syn.flags & SF_MARKDOWN != 0 {
        return lex_markdown(data, start_state, kinds);
    }

    let s = data;
    let len = s.len();
    let mut st = start_state;
    let mut fns = 0;
    while fns < len && (s[fns] == b' ' || s[fns] == b'\t') {
        fns += 1;
    }
    let mut i = 0;
    while i < len {
        if st == ST_BLOCK_COMMENT {
            if let Some(close) = find_seq(s, i, b"*/") {
                mark_kinds(kinds, i, close + 2, SYN_COMMENT);
                i = close + 2;
                st = ST_NORMAL;
            } else {
                mark_kinds(kinds, i, len, SYN_COMMENT);
                i = len;
            }
            continue;
        }
        if st == ST_TRIPLE_DQ || st == ST_TRIPLE_SQ {
            let delim: &[u8] = if st == ST_TRIPLE_DQ {
                b"\"\"\""
            } else {
                b"'''"
            };
            if let Some(close) = find_quote_close(s, i, delim) {
                mark_kinds(kinds, i, close + 3, SYN_STRING);
                i = close + 3;
                st = ST_NORMAL;
            } else {
                mark_kinds(kinds, i, len, SYN_STRING);
                i = len;
            }
            continue;
        }
        if st == ST_BACKTICK {
            if let Some(close) = find_quote_close(s, i, b"`") {
                mark_kinds(kinds, i, close + 1, SYN_STRING);
                i = close + 1;
                st = ST_NORMAL;
            } else {
                mark_kinds(kinds, i, len, SYN_STRING);
                i = len;
            }
            continue;
        }

        let c = s[i];
        if syn.flags & SF_PREPROC != 0 && i == fns && c == b'#' {
            mark_kinds(kinds, i, len, SYN_PREPROC);
            break;
        }
        if syn.flags & SF_SLASH_COMMENT != 0 && c == b'/' && i + 1 < len && s[i + 1] == b'/' {
            mark_kinds(kinds, i, len, SYN_COMMENT);
            break;
        }
        if syn.flags & SF_HASH_COMMENT != 0 && c == b'#' {
            mark_kinds(kinds, i, len, SYN_COMMENT);
            break;
        }
        if syn.flags & SF_BLOCK_COMMENT != 0 && c == b'/' && i + 1 < len && s[i + 1] == b'*' {
            mark_kinds(kinds, i, i + 2, SYN_COMMENT);
            i += 2;
            st = ST_BLOCK_COMMENT;
            continue;
        }
        if syn.flags & SF_TRIPLE != 0
            && i + 2 < len
            && ((c == b'"' && s[i + 1] == b'"' && s[i + 2] == b'"')
                || (c == b'\'' && s[i + 1] == b'\'' && s[i + 2] == b'\''))
        {
            mark_kinds(kinds, i, i + 3, SYN_STRING);
            st = if c == b'"' {
                ST_TRIPLE_DQ
            } else {
                ST_TRIPLE_SQ
            };
            i += 3;
            continue;
        }
        if syn.flags & SF_DQ_STRING != 0 && c == b'"' {
            if let Some(close) = find_quote_close(s, i + 1, b"\"") {
                mark_kinds(kinds, i, close + 1, SYN_STRING);
                i = close + 1;
            } else {
                mark_kinds(kinds, i, len, SYN_STRING);
                i = len;
            }
            continue;
        }
        if syn.flags & SF_SQ_STRING != 0 && c == b'\'' {
            let close = find_quote_close(s, i + 1, b"'");
            if syn.flags & SF_RUST_LIFETIME != 0 {
                if let Some(close) = close {
                    if close - i <= 6 && (close == i + 2 || s[i + 1] == b'\\' || s[i + 1] >= 0x80) {
                        mark_kinds(kinds, i, close + 1, SYN_STRING);
                        i = close + 1;
                        continue;
                    }
                }
                if i + 1 < len && is_ident_start(s[i + 1]) {
                    let mut j = i + 1;
                    while j < len && is_ident_char(s[j]) {
                        j += 1;
                    }
                    mark_kinds(kinds, i, j, SYN_TYPE);
                    i = j;
                    continue;
                }
                if let Some(close) = close {
                    if close - i <= 6 {
                        mark_kinds(kinds, i, close + 1, SYN_STRING);
                        i = close + 1;
                        continue;
                    }
                }
                i += 1;
                continue;
            }
            if let Some(close) = close {
                mark_kinds(kinds, i, close + 1, SYN_STRING);
                i = close + 1;
            } else {
                mark_kinds(kinds, i, len, SYN_STRING);
                i = len;
            }
            continue;
        }
        if syn.flags & SF_BT_STRING != 0 && c == b'`' {
            if let Some(close) = find_quote_close(s, i + 1, b"`") {
                mark_kinds(kinds, i, close + 1, SYN_STRING);
                i = close + 1;
            } else {
                mark_kinds(kinds, i, len, SYN_STRING);
                i = len;
                st = ST_BACKTICK;
            }
            continue;
        }
        if syn.flags & SF_DECORATOR != 0 && c == b'@' {
            let mut j = i + 1;
            while j < len && (is_ident_char(s[j]) || s[j] == b'.') {
                j += 1;
            }
            if j > i + 1 {
                mark_kinds(kinds, i, j, SYN_PREPROC);
                i = j;
            } else {
                i += 1;
            }
            continue;
        }
        if syn.flags & SF_SHELL_VAR != 0 && c == b'$' {
            let mut j = i + 1;
            if j < len && s[j] == b'{' {
                j += 1;
                while j < len && s[j] != b'}' {
                    j += 1;
                }
                if j < len {
                    j += 1;
                }
            } else if j < len && is_ident_start(s[j]) {
                while j < len && is_ident_char(s[j]) {
                    j += 1;
                }
            } else if j < len && b"?#@*$!-0123456789".contains(&s[j]) {
                j += 1;
            }
            if j > i + 1 {
                mark_kinds(kinds, i, j, SYN_TYPE);
                i = j;
            } else {
                i += 1;
            }
            continue;
        }
        if c.is_ascii_digit() || (c == b'.' && i + 1 < len && s[i + 1].is_ascii_digit()) {
            let mut j = i;
            if s[j] == b'0'
                && j + 1 < len
                && matches!(s[j + 1], b'x' | b'X' | b'b' | b'B' | b'o' | b'O')
            {
                j += 2;
                while j < len && (s[j].is_ascii_alphanumeric() || s[j] == b'_') {
                    j += 1;
                }
            } else {
                while j < len && (s[j].is_ascii_digit() || s[j] == b'_') {
                    j += 1;
                }
                if j < len && s[j] == b'.' {
                    j += 1;
                    while j < len && (s[j].is_ascii_digit() || s[j] == b'_') {
                        j += 1;
                    }
                }
                if j < len && (s[j] == b'e' || s[j] == b'E') {
                    let mut k = j + 1;
                    if k < len && (s[k] == b'+' || s[k] == b'-') {
                        k += 1;
                    }
                    if k < len && s[k].is_ascii_digit() {
                        j = k + 1;
                        while j < len && s[j].is_ascii_digit() {
                            j += 1;
                        }
                    }
                }
                while j < len && (s[j].is_ascii_alphanumeric() || s[j] == b'_') {
                    j += 1;
                }
            }
            mark_kinds(kinds, i, j, SYN_NUMBER);
            i = j;
            continue;
        }
        if is_ident_start(c) {
            let mut j = i + 1;
            while j < len && is_ident_char(s[j]) {
                j += 1;
            }
            let word = &s[i..j];
            if in_word_list(word, syn.keywords) {
                mark_kinds(kinds, i, j, SYN_KEYWORD);
            } else if in_word_list(word, syn.types) {
                mark_kinds(kinds, i, j, SYN_TYPE);
            }
            i = j;
            continue;
        }
        i += 1;
    }
    st
}
