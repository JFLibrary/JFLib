// grammars -- the languages lib/ui/highlight.rs does not bring: Rattle and AnTT (Anthropic's language and the proof
// assistant its contracts are written in, https://github.com/anthropics/rattle), UIS (JFLib's test scripts), Python,
// C / C++, shell scripts, YAML, WGSL and unified diffs
//
// Rattle is Rust's syntax plus contracts: `requires { P }`, `ensures { Q }`, `ghost { .. }`, `prove! { .. }` hold AnTT,
// so the text between their braces gets AnTT's rules.  The keywords are those of its lexer
// (rattle/compiler/syntax/src/keyword.rs), AnTT's those of antt/editors/antt.tmLanguage.json.

use ui::*;

use super::uis;

// ---------------------------------------------------------------- shared rules

/// Rust's attributes, characters and lifetimes: '#[..]', '#![..]' (one line), 'x', '\n', 'a
fn rust_marks(t: &str, i: usize, _: bool) -> Option<(usize, u8)> {
    let r = &t[i..];
    if r.starts_with("#[") || r.starts_with("#![") {
        let mut depth = 0;
        for (k, c) in r.char_indices() {
            match c {
                '[' => depth += 1,
                ']' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some((k + 1, SY_META));
                    }
                }
                _ => {}
            }
        }
        return Some((r.len(), SY_META));
    }
    let q = r.strip_prefix("b'").map(|x| (2, x)).or_else(|| r.strip_prefix('\'').map(|x| (1, x)));
    if let Some((n, s)) = q {
        let mut it = s.char_indices();
        let (_, c) = it.next()?;
        if c == '\\' {
            let e = s.char_indices().skip(2).find(|(_, c)| *c == '\'')?.0;
            return Some((n + e + 1, SY_STRING));
        }
        if let Some((k, '\'')) = it.next() {
            return Some((n + k + 1, SY_STRING));
        }
        if n == 1 && (c.is_alphabetic() || c == '_') {
            let e = s.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(s.len());
            return Some((1 + e, SY_META));
        }
    }
    None
}

// ---------------------------------------------------------------- AnTT

const ANTT_WORDS: &[&str] = &[
    "data", "record", "where", "module", "mutual", "deriving", "use", "mod", "pub", "package", "unfoldable", "abbrev", "axiom", "unfold", "open",
    "unfolding", "ruleset", "let", "in", "do", "elim", "as", "infix", "infixl", "infixr", "coe", "fcoe", "tcoe", "hcom", "com", "λ", "from",
    "instance", "instances", "pattern",
];

/// a hole: ?, ?name
fn antt_hole(t: &str, i: usize, _: bool) -> Option<(usize, u8)> {
    let r = &t[i..];
    if !r.starts_with('?') || t[..i].chars().next_back().is_some_and(|c| !c.is_whitespace() && c != '(' && c != '{') {
        return None;
    }
    let e = r[1..].find(|c: char| c.is_whitespace() || "(){}\",.;".contains(c)).map_or(r.len(), |k| k + 1);
    Some((e, SY_LINK))
}

/// a declaration at the start of a line: name : type
fn antt_decl(t: &str, i: usize, bol: bool) -> Option<(usize, u8)> {
    if !bol {
        return None;
    }
    let r = &t[i..];
    let e = r.find(char::is_whitespace)?;
    let name = &r[..e];
    if ANTT_WORDS.contains(&name) || !name.starts_with(|c: char| c.is_alphabetic() || c == '_') || name.starts_with("--") {
        return None;
    }
    let after = r[e..].trim_start();
    let after = if after.starts_with('{') { after.find('}').map_or(after, |k| after[k + 1..].trim_start()) } else { after };
    (after.starts_with(": ") || after == ":").then_some((e, SY_FUNC))
}

static ANTT_RULES: [Rule; 11] = [
    Rule::LineComment("--"),
    Rule::Block { open: "{-", close: "-}", kind: SY_COMMENT, nested: true, bol: false },
    Rule::Str { open: "b'", close: "'", escape: true, multi: false, kind: SY_STRING },
    Rule::Str { open: "\"", close: "\"", escape: true, multi: false, kind: SY_STRING },
    Rule::Custom(antt_decl),
    Rule::Custom(antt_hole),
    Rule::Words(ANTT_WORDS, SY_KEYWORD),
    Rule::Words(&["Type", "𝕀", "𝔽", "ℕ", "ℤ", "ℚ", "ℝ"], SY_TYPE),
    Rule::Words(&["result", "specs", "types", "self"], SY_CONST),
    Rule::Number,
    Rule::Punct("()[]{}⦃⦄«».,;:=|→×⊎≡↦¬∧∨∀∃≤≥<>+*-/%∷◌&!"),
];

/// AnTT, the proof assistant of Rattle's contracts (.antt)
pub static ANTT: Grammar = Grammar {
    name: "AnTT",
    exts: &["antt"],
    rules: &ANTT_RULES,
    ident: "-'",
    calls: false,
    macros: false,
    caps_types: true,
    comment: "--",
    openers: "{[(",
    closers: "}])",
    pairs: "()[]{}⦃⦄",
};

// ---------------------------------------------------------------- Rattle

/// the words Rattle's lexer knows (TokenKind::Reserved ones too)
pub const RATTLE_WORDS: &[&str] = &[
    "as", "break", "continue", "else", "ensures", "fn", "if", "let", "loop", "mut", "pub", "requires", "return", "use", "while", "Self", "abstract",
    "async", "await", "become", "box", "const", "crate", "do", "dyn", "enum", "extern", "final", "for", "gen", "ghost", "impl", "in", "macro", "match",
    "mod", "move", "override", "priv", "ref", "self", "static", "struct", "super", "trait", "try", "type", "typeof", "unsafe", "unsized", "virtual",
    "where", "yield",
];

const RUST_TYPES: &[&str] = &[
    "bool", "char", "str", "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize", "f16", "f32", "f64", "f128",
];

static RATTLE_RULES: [Rule; 19] = [
    Rule::LineComment("//"),
    Rule::Block { open: "/*", close: "*/", kind: SY_COMMENT, nested: true, bol: false },
    // the contracts: AnTT between the braces
    Rule::Nest { open: "requires {", close: "}", kind: SY_KEYWORD, inner: &ANTT },
    Rule::Nest { open: "ensures {", close: "}", kind: SY_KEYWORD, inner: &ANTT },
    Rule::Nest { open: "invariant {", close: "}", kind: SY_KEYWORD, inner: &ANTT },
    Rule::Nest { open: "decreases {", close: "}", kind: SY_KEYWORD, inner: &ANTT },
    Rule::Nest { open: "ghost {", close: "}", kind: SY_KEYWORD, inner: &ANTT },
    Rule::Nest { open: "prove! {", close: "}", kind: SY_KEYWORD, inner: &ANTT },
    Rule::RawStr,
    Rule::Str { open: "b\"", close: "\"", escape: true, multi: true, kind: SY_STRING },
    Rule::Str { open: "c\"", close: "\"", escape: true, multi: true, kind: SY_STRING },
    Rule::Str { open: "\"", close: "\"", escape: true, multi: true, kind: SY_STRING },
    Rule::Custom(rust_marks),
    Rule::Words(&["true", "false"], SY_CONST),
    Rule::Words(RATTLE_WORDS, SY_KEYWORD),
    Rule::Words(RUST_TYPES, SY_TYPE),
    Rule::Number,
    Rule::Words(&["_"], SY_KEYWORD),
    Rule::Punct("(){}[]<>=+-*/%&|^!~?:;,.@#$"),
];

/// Rattle (.rt)
pub static RATTLE: Grammar = Grammar {
    name: "Rattle",
    exts: &["rt"],
    rules: &RATTLE_RULES,
    ident: "",
    calls: true,
    macros: true,
    caps_types: true,
    comment: "//",
    openers: "{[(",
    closers: "}])",
    pairs: "()[]{}",
};

// ---------------------------------------------------------------- UIS

/// the start of a script line: '#!' settings, '#' a comment (a line of its own), a command
fn uis_start(t: &str, i: usize, bol: bool) -> Option<(usize, u8)> {
    let r = &t[i..];
    if !bol {
        return None;
    }
    if r.starts_with("#!") {
        return Some((r.len(), SY_META));
    }
    if r.starts_with('#') {
        return Some((r.len(), SY_COMMENT));
    }
    let e = r.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(r.len());
    (e > 0).then(|| (e, if uis::command(&r[..e]).is_some() { SY_KEYWORD } else { SY_TEXT }))
}

/// `only windows: click ..`: the command after the systems; `#120` an id; `button:"OK"` a kind
fn uis_target(t: &str, i: usize, _: bool) -> Option<(usize, u8)> {
    let r = &t[i..];
    if r.starts_with('#') {
        let e = r[1..].find(|c: char| !c.is_ascii_hexdigit()).map_or(r.len(), |k| k + 1);
        return (e > 1).then_some((e, SY_CONST));
    }
    if t[..i].ends_with(": ") && t.trim_start().starts_with("only") {
        let e = r.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(r.len());
        return (e > 0 && uis::command(&r[..e]).is_some()).then_some((e, SY_KEYWORD));
    }
    if t[..i].chars().next_back().is_none_or(char::is_whitespace) {
        let e = r.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(r.len());
        if e > 0 && r[e..].starts_with(":\"") {
            return Some((e, SY_TYPE));
        }
    }
    None
}

static UIS_RULES: [Rule; 7] = [
    Rule::Custom(uis_start),
    Rule::Str { open: "\"", close: "\"", escape: true, multi: false, kind: SY_STRING },
    Rule::Custom(uis_target),
    Rule::Words(uis::STATES, SY_META),
    Rule::Words(&["shift", "ctrl", "alt", "left", "right", "middle", "hold", "pen", "eraser", "fine", "pixels", "real", "soft"], SY_CONST),
    Rule::Number,
    Rule::Punct(",:*+-./"),
];

/// UIS, the UI scripts of JFLib (.uis)
pub static UIS: Grammar = Grammar {
    name: "UIS",
    exts: &["uis"],
    rules: &UIS_RULES,
    ident: "",
    calls: false,
    macros: false,
    caps_types: false,
    comment: "#",
    openers: "",
    closers: "",
    pairs: "()[]{}",
};

// ---------------------------------------------------------------- Python

fn at_mark(t: &str, i: usize, bol: bool) -> Option<(usize, u8)> {
    let r = &t[i..];
    if !bol || !r.starts_with('@') {
        return None;
    }
    let e = r[1..].find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.')).map_or(r.len(), |k| k + 1);
    Some((e, SY_META))
}

static PYTHON_RULES: [Rule; 15] = [
    Rule::LineComment("#"),
    Rule::Str { open: "r\"\"\"", close: "\"\"\"", escape: false, multi: true, kind: SY_STRING },
    Rule::Str { open: "f\"\"\"", close: "\"\"\"", escape: true, multi: true, kind: SY_STRING },
    Rule::Str { open: "\"\"\"", close: "\"\"\"", escape: true, multi: true, kind: SY_STRING },
    Rule::Str { open: "'''", close: "'''", escape: true, multi: true, kind: SY_STRING },
    Rule::Str { open: "r\"", close: "\"", escape: false, multi: false, kind: SY_STRING },
    Rule::Str { open: "r'", close: "'", escape: false, multi: false, kind: SY_STRING },
    Rule::Str { open: "\"", close: "\"", escape: true, multi: false, kind: SY_STRING },
    Rule::Str { open: "'", close: "'", escape: true, multi: false, kind: SY_STRING },
    Rule::Custom(at_mark),
    Rule::Words(&["True", "False", "None", "self", "cls", "__name__"], SY_CONST),
    Rule::Words(
        &[
            "and", "as", "assert", "async", "await", "break", "case", "class", "continue", "def", "del", "elif", "else", "except", "finally", "for", "from",
            "global", "if", "import", "in", "is", "lambda", "match", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with", "yield",
        ],
        SY_KEYWORD,
    ),
    Rule::Words(&["int", "str", "float", "bool", "bytes", "list", "dict", "set", "tuple", "object"], SY_TYPE),
    Rule::Number,
    Rule::Punct("(){}[]<>=+-*/%&|^!~:;,.@"),
];

pub static PYTHON: Grammar = Grammar {
    name: "Python",
    exts: &["py", "pyw", "pyi"],
    rules: &PYTHON_RULES,
    ident: "",
    calls: true,
    macros: false,
    caps_types: true,
    comment: "#",
    openers: ":{[(",
    closers: "}])",
    pairs: "()[]{}",
};

// ---------------------------------------------------------------- C, C++

fn preprocessor(t: &str, i: usize, bol: bool) -> Option<(usize, u8)> {
    let r = &t[i..];
    if !bol || !r.starts_with('#') {
        return None;
    }
    let s = r[1..].trim_start();
    let skip = r.len() - s.len();
    let e = s.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(s.len());
    Some((skip + e, SY_META))
}

static C_RULES: [Rule; 9] = [
    Rule::LineComment("//"),
    Rule::Block { open: "/*", close: "*/", kind: SY_COMMENT, nested: false, bol: false },
    Rule::Custom(preprocessor),
    Rule::Str { open: "\"", close: "\"", escape: true, multi: false, kind: SY_STRING },
    Rule::Str { open: "'", close: "'", escape: true, multi: false, kind: SY_STRING },
    Rule::Words(&["true", "false", "NULL", "nullptr", "this"], SY_CONST),
    Rule::Words(
        &[
            "auto", "break", "case", "catch", "class", "const", "constexpr", "continue", "default", "delete", "do", "else", "enum", "explicit", "extern",
            "for", "friend", "goto", "if", "inline", "namespace", "new", "noexcept", "operator", "override", "private", "protected", "public", "register",
            "return", "sizeof", "static", "struct", "switch", "template", "throw", "try", "typedef", "typename", "union", "using", "virtual", "volatile",
            "while", "int", "char", "long", "short", "unsigned", "signed", "float", "double", "void", "bool", "size_t", "uint8_t", "uint16_t", "uint32_t",
            "uint64_t", "int8_t", "int16_t", "int32_t", "int64_t",
        ],
        SY_KEYWORD,
    ),
    Rule::Number,
    Rule::Punct("(){}[]<>=+-*/%&|^!~?:;,."),
];

pub static C: Grammar = Grammar {
    name: "C/C++",
    exts: &["c", "h", "cc", "cpp", "cxx", "hpp", "hh"],
    rules: &C_RULES,
    ident: "",
    calls: true,
    macros: false,
    caps_types: true,
    comment: "//",
    openers: "{[(",
    closers: "}])",
    pairs: "()[]{}",
};

// ---------------------------------------------------------------- shell, YAML, WGSL, diff

fn sh_var(t: &str, i: usize, _: bool) -> Option<(usize, u8)> {
    let r = &t[i..];
    if !r.starts_with('$') {
        return None;
    }
    if r.starts_with("${") {
        return Some((r.find('}').map_or(r.len(), |k| k + 1), SY_CONST));
    }
    let e = r[1..].find(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(r.len(), |k| k + 1);
    Some((e.max(1), SY_CONST))
}

static SHELL_RULES: [Rule; 7] = [
    Rule::Str { open: "'", close: "'", escape: false, multi: true, kind: SY_STRING },
    Rule::Custom(sh_var),
    Rule::Str { open: "\"", close: "\"", escape: true, multi: true, kind: SY_STRING },
    Rule::LineComment("#"),
    Rule::Words(
        &[
            "if", "then", "else", "elif", "fi", "for", "while", "until", "do", "done", "case", "esac", "in", "function", "return", "local", "export", "set",
            "exit", "source", "readonly", "shift", "trap",
        ],
        SY_KEYWORD,
    ),
    Rule::Number,
    Rule::Punct("(){}[]<>=&|!;"),
];

pub static SHELL: Grammar = Grammar {
    name: "Shell",
    exts: &["sh", "bash", "zsh", "bat", "cmd", "ps1"],
    rules: &SHELL_RULES,
    ident: "-",
    calls: false,
    macros: false,
    caps_types: false,
    comment: "#",
    openers: "{[(",
    closers: "}])",
    pairs: "()[]{}",
};

fn yaml_key(t: &str, i: usize, _: bool) -> Option<(usize, u8)> {
    let before = t[..i].trim_start();
    if !(before.is_empty() || before.chars().all(|c| c == '-' || c == ' ')) {
        return None;
    }
    let r = &t[i..];
    if r.starts_with(['-', '#', '"', '\'', ' ']) {
        return None;
    }
    let e = r.find(':')?;
    let ends = r[e + 1..].is_empty() || r[e + 1..].starts_with(' ');
    (e > 0 && ends).then_some((e, SY_KEY))
}

static YAML_RULES: [Rule; 7] = [
    Rule::Custom(yaml_key),
    Rule::LineComment("#"),
    Rule::Str { open: "\"", close: "\"", escape: true, multi: false, kind: SY_STRING },
    Rule::Str { open: "'", close: "'", escape: false, multi: false, kind: SY_STRING },
    Rule::Words(&["true", "false", "null", "yes", "no", "on", "off"], SY_CONST),
    Rule::Number,
    Rule::Punct("[]{}:,-|>&*!"),
];

pub static YAML: Grammar = Grammar {
    name: "YAML",
    exts: &["yml", "yaml"],
    rules: &YAML_RULES,
    ident: "-/.",
    calls: false,
    macros: false,
    caps_types: false,
    comment: "#",
    openers: ":[{",
    closers: "}]",
    pairs: "[]{}",
};

fn wgsl_attr(t: &str, i: usize, _: bool) -> Option<(usize, u8)> {
    let r = &t[i..];
    if !r.starts_with('@') {
        return None;
    }
    let e = r[1..].find(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(r.len(), |k| k + 1);
    Some((e, SY_META))
}

static WGSL_RULES: [Rule; 8] = [
    Rule::LineComment("//"),
    Rule::Block { open: "/*", close: "*/", kind: SY_COMMENT, nested: true, bol: false },
    Rule::Custom(wgsl_attr),
    Rule::Words(&["true", "false"], SY_CONST),
    Rule::Words(
        &[
            "alias", "break", "case", "const", "const_assert", "continue", "continuing", "default", "diagnostic", "discard", "else", "enable", "fn", "for",
            "if", "let", "loop", "override", "requires", "return", "struct", "switch", "var", "while",
        ],
        SY_KEYWORD,
    ),
    Rule::Words(
        &[
            "f32", "f16", "i32", "u32", "bool", "vec2", "vec3", "vec4", "vec2f", "vec3f", "vec4f", "vec2u", "vec3u", "vec4u", "vec2i", "vec3i", "vec4i",
            "mat2x2f", "mat3x3f", "mat4x4f", "mat4x4", "array", "atomic", "ptr", "sampler", "texture_2d", "storage", "uniform", "workgroup", "function",
            "private", "read", "write", "read_write",
        ],
        SY_TYPE,
    ),
    Rule::Number,
    Rule::Punct("(){}[]<>=+-*/%&|^!~:;,."),
];

pub static WGSL: Grammar = Grammar {
    name: "WGSL",
    exts: &["wgsl"],
    rules: &WGSL_RULES,
    ident: "",
    calls: true,
    macros: false,
    caps_types: true,
    comment: "//",
    openers: "{[(",
    closers: "}])",
    pairs: "()[]{}",
};

fn diff_line(t: &str, i: usize, _: bool) -> Option<(usize, u8)> {
    if i != 0 {
        return None;
    }
    let k = match t.as_bytes().first()? {
        _ if t.starts_with("+++") || t.starts_with("---") || t.starts_with("diff ") || t.starts_with("index ") => SY_COMMENT,
        b'+' => SY_META,
        b'-' => SY_KEYWORD,
        b'@' => SY_HEADING,
        _ => return Some((t.len(), SY_TEXT)),
    };
    Some((t.len(), k))
}

static DIFF_RULES: [Rule; 1] = [Rule::Custom(diff_line)];

/// a unified diff: green lines came, red ones went
pub static DIFF: Grammar = Grammar {
    name: "Diff",
    exts: &["diff", "patch"],
    rules: &DIFF_RULES,
    ident: "",
    calls: false,
    macros: false,
    caps_types: false,
    comment: "",
    openers: "",
    closers: "",
    pairs: "",
};
