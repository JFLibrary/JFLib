// lang -- the languages of JFCode: a table (name, extensions, highlighter, icon colour, language servers) and the
// services every language gets without a server: outline, folding, checks, words of the document, keyword texts
//
//   Lang::of_path(path) / by_id(id) / LANGS
//   outline(lang, doc) -> Vec<Sym>         the symbols of a file (JFS: script::ls; else by lines)
//   folds(lang, doc) -> Vec<(first, last)> JFS: script::ls; by brackets, indentation or headings
//   check(lang, doc, path) -> Vec<Diag>    JFS, UIS, JSON; other languages: none here (a server or the build)
//   words(lang, doc, at) -> CompList       the document's words, the keywords, the snippets

pub mod grammars;
pub mod uis;

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use ui::i18n::t;
use ui::*;

use crate::util;

/// a program that speaks the Language Server Protocol on its standard handles
pub struct Server {
    pub program: &'static str,
    pub args: &'static [&'static str],
    /// the languageId of the protocol
    pub id: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fold {
    None,
    Brackets,
    Indent,
    Headings,
}

pub struct Lang {
    pub id: &'static str,
    pub name: &'static str,
    pub exts: &'static [&'static str],
    /// whole file names ("Makefile")
    pub files: &'static [&'static str],
    pub hl: fn() -> Highlighter,
    /// the letters and the colour of its file icon (light theme; icons.rs mixes the dark one)
    pub mark: &'static str,
    pub color: u32,
    pub fold: Fold,
    pub servers: &'static [Server],
    /// a debugger can stop in it
    pub debug: bool,
    pub words: &'static [&'static str],
    /// (what is typed, what it becomes, a description)
    pub snippets: &'static [(&'static str, &'static str, &'static str)],
}

const NO_SNIPPETS: &[(&str, &str, &str)] = &[];

const RUST_WORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop",
    "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where",
    "while", "bool", "char", "str", "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize", "f32", "f64", "String", "Vec",
    "Option", "Some", "None", "Result", "Ok", "Err", "Box",
];

const RUST_SNIPPETS: &[(&str, &str, &str)] = &[
    ("fn", "fn name() {\n    \n}", "fn name() { }"),
    ("match", "match x {\n    _ => {}\n}", "match x { .. }"),
    ("impl", "impl Name {\n    \n}", "impl Name { }"),
    ("test", "#[test]\nfn name() {\n    assert_eq!(1, 1);\n}", "#[test] fn"),
];

const RATTLE_SNIPPETS: &[(&str, &str, &str)] = &[
    ("fn", "fn name(x: u8) -> u8\n    ensures { result ≡ x }\n{\n    x\n}", "fn name(..) ensures { .. }"),
    ("total", "#[total]\npub fn name(x: u8) -> u8\n    ensures { result ≡ x }\n{\n    x\n}", "#[total] pub fn"),
    ("requires", "requires { index < length self.now }", "requires { P }"),
    ("ensures", "ensures { result ≡ specs.name }", "ensures { Q }"),
    ("prove", "prove! { x < 256 };", "prove! { P };"),
    ("ghost", "ghost { from native.List use length };", "ghost { from .. use .. };"),
];

const JFS_SNIPPETS: &[(&str, &str, &str)] = &[
    ("fn", "fn name(x) {\n    return x\n}", "fn name(x) { }"),
    ("for", "for i in 0..10 {\n    \n}", "for i in 0..10 { }"),
    ("try", "try {\n    \n} catch e {\n    log(e)\n}", "try { } catch e { }"),
];

const UIS_SNIPPETS: &[(&str, &str, &str)] = &[
    ("smoke", "# tests/smoke.uis\nclick \"OK\"\nexpect text:\"Fertig\" exists\nexpect_nowarn\n", "click, expect, expect_nowarn"),
];

const HTML_WORDS: &[&str] = &[
    "html", "head", "body", "title", "meta", "link", "script", "style", "div", "span", "p", "a", "img", "ul", "ol", "li", "table", "tr", "td", "th", "form",
    "input", "button", "select", "option", "textarea", "label", "h1", "h2", "h3", "h4", "header", "footer", "main", "nav", "section", "article", "aside",
    "canvas", "svg", "video", "audio", "class", "id", "href", "src", "alt", "type", "name", "value", "width", "height", "charset", "content",
];

const HTML_SNIPPETS: &[(&str, &str, &str)] = &[(
    "html5",
    "<!DOCTYPE html>\n<html lang=\"de\">\n<head>\n    <meta charset=\"utf-8\">\n    <title>Titel</title>\n</head>\n<body>\n    \n</body>\n</html>\n",
    "<!DOCTYPE html> ..",
)];

const CSS_WORDS: &[&str] = &[
    "color", "background", "background-color", "border", "border-radius", "margin", "padding", "display", "flex", "grid", "gap", "width", "height",
    "max-width", "min-width", "font", "font-size", "font-family", "font-weight", "line-height", "text-align", "position", "absolute", "relative", "fixed",
    "top", "left", "right", "bottom", "overflow", "opacity", "transition", "transform", "z-index", "cursor", "box-shadow", "align-items",
    "justify-content",
];

const JS_WORDS: &[&str] = &[
    "async", "await", "break", "case", "catch", "class", "const", "continue", "default", "delete", "do", "else", "export", "extends", "false", "finally",
    "for", "from", "function", "if", "import", "in", "instanceof", "let", "new", "null", "of", "return", "static", "super", "switch", "this", "throw",
    "true", "try", "typeof", "undefined", "var", "void", "while", "yield", "console", "document", "window", "JSON", "Math", "Promise",
];

const MD_SNIPPETS: &[(&str, &str, &str)] = &[
    ("table", "| Spalte | Spalte |\n|---|---|\n| | |\n", "| .. | .. |"),
    ("code", "```rust\n\n```\n", "``` .. ```"),
];

macro_rules! lang {
    ($id:expr, $name:expr, $exts:expr, $hl:expr, $mark:expr, $color:expr, $fold:expr) => {
        Lang { id: $id, name: $name, exts: $exts, files: &[], hl: $hl, mark: $mark, color: $color, fold: $fold, servers: &[], debug: false, words: &[], snippets: NO_SNIPPETS }
    };
}

pub static LANGS: [Lang; 22] = [
    Lang { files: &["LICENSE", "NOTICE", "TARGETS", "STYLE"], ..lang!("text", "Text", &["txt", "log", "text"], Highlighter::plain, "", 0x6E7681, Fold::None) },
    Lang { debug: true, snippets: JFS_SNIPPETS, ..lang!("jfs", "JFScript", &["jfs"], Highlighter::jfs, "JF", 0x1F5FA8, Fold::Brackets) },
    Lang {
        debug: true,
        words: RUST_WORDS,
        snippets: RUST_SNIPPETS,
        servers: &[Server { program: "rust-analyzer", args: &[], id: "rust" }],
        ..lang!("rust", "Rust", &["rs"], Highlighter::rust, "RS", 0xB7410E, Fold::Brackets)
    },
    Lang { words: grammars::RATTLE_WORDS, snippets: RATTLE_SNIPPETS, ..lang!("rattle", "Rattle", &["rt"], rattle, "RT", 0xC4553B, Fold::Brackets) },
    lang!("antt", "AnTT", &["antt"], antt, "λ", 0x7B4FB0, Fold::Indent),
    Lang { snippets: MD_SNIPPETS, ..lang!("markdown", "Markdown", &["md", "markdown", "mdown"], Highlighter::markdown, "M", 0x2E7D32, Fold::Headings) },
    Lang { snippets: UIS_SNIPPETS, ..lang!("uis", "UIS", &["uis"], uis_hl, "UI", 0x00838F, Fold::None) },
    Lang {
        words: HTML_WORDS,
        snippets: HTML_SNIPPETS,
        servers: &[Server { program: "vscode-html-language-server", args: &["--stdio"], id: "html" }],
        ..lang!("html", "HTML", &["html", "htm", "xhtml"], Highlighter::html, "<>", 0xD9480F, Fold::Indent)
    },
    lang!("xml", "XML", &["xml", "svg", "xaml", "plist"], Highlighter::html, "<>", 0xA86400, Fold::Indent),
    Lang {
        words: CSS_WORDS,
        servers: &[Server { program: "vscode-css-language-server", args: &["--stdio"], id: "css" }],
        ..lang!("css", "CSS", &["css"], Highlighter::css, "#", 0x1F6FB5, Fold::Brackets)
    },
    Lang {
        words: JS_WORDS,
        servers: &[Server { program: "typescript-language-server", args: &["--stdio"], id: "javascript" }],
        ..lang!("javascript", "JavaScript", &["js", "mjs", "cjs", "ts", "tsx", "jsx"], Highlighter::javascript, "JS", 0xB58900, Fold::Brackets)
    },
    lang!("json", "JSON", &["json", "jsonc", "geojson"], Highlighter::json, "{}", 0xB58900, Fold::Brackets),
    lang!("toml", "TOML", &["toml", "lock"], Highlighter::toml, "T", 0x8D6E63, Fold::None),
    Lang { files: &["PACKAGE", "PERMISSIONS", ".editorconfig", ".gitconfig"], ..lang!("ini", "INI", &["ini", "cfg", "conf", "desktop"], Highlighter::ini, "I", 0x6E7681, Fold::None) },
    lang!("wat", "WAT", &["wat", "wast"], Highlighter::wat, "WA", 0x5E35B1, Fold::Brackets),
    Lang {
        servers: &[Server { program: "pylsp", args: &[], id: "python" }, Server { program: "pyright-langserver", args: &["--stdio"], id: "python" }],
        ..lang!("python", "Python", &["py", "pyw", "pyi"], python, "PY", 0x2B6CB0, Fold::Indent)
    },
    Lang { servers: &[Server { program: "clangd", args: &[], id: "cpp" }], debug: true, ..lang!("c", "C/C++", &["c", "h", "cc", "cpp", "cxx", "hpp", "hh"], c, "C", 0x1F5FA8, Fold::Brackets) },
    Lang { files: &["Makefile", ".gitignore", ".gitattributes"], ..lang!("shell", "Shell", &["sh", "bash", "zsh", "bat", "cmd", "ps1"], shell, ">_", 0x2E7D32, Fold::None) },
    lang!("yaml", "YAML", &["yml", "yaml"], yaml, "Y", 0xC62828, Fold::Indent),
    lang!("wgsl", "WGSL", &["wgsl"], wgsl, "GL", 0x00838F, Fold::Brackets),
    lang!("diff", "Diff", &["diff", "patch"], diff, "±", 0x6E7681, Fold::None),
    // Bazel's build files (Rattle's crates): Python's words
    Lang { files: &["BUILD.bazel", "BUILD", "MODULE.bazel", "WORKSPACE"], ..lang!("bazel", "Bazel", &["bzl", "bazel"], python, "B", 0x2E7D32, Fold::Indent) },
];

fn rattle() -> Highlighter {
    Highlighter::new(&grammars::RATTLE)
}
fn antt() -> Highlighter {
    Highlighter::new(&grammars::ANTT)
}
fn uis_hl() -> Highlighter {
    Highlighter::new(&grammars::UIS)
}
fn python() -> Highlighter {
    Highlighter::new(&grammars::PYTHON)
}
fn c() -> Highlighter {
    Highlighter::new(&grammars::C)
}
fn shell() -> Highlighter {
    Highlighter::new(&grammars::SHELL)
}
fn yaml() -> Highlighter {
    Highlighter::new(&grammars::YAML)
}
fn wgsl() -> Highlighter {
    Highlighter::new(&grammars::WGSL)
}
fn diff() -> Highlighter {
    Highlighter::new(&grammars::DIFF)
}

impl Lang {
    pub fn by_id(id: &str) -> &'static Lang {
        LANGS.iter().find(|l| l.id == id).unwrap_or(&LANGS[0])
    }

    /// by the file's name, then by its extension; plain text for others
    pub fn of_path(p: &str) -> &'static Lang {
        let n = util::file_name(p);
        let e = util::ext(p);
        LANGS.iter().find(|l| l.files.contains(&n)).or_else(|| LANGS.iter().find(|l| !e.is_empty() && l.exts.contains(&e.as_str()))).unwrap_or(&LANGS[0])
    }

    /// the place in LANGS (the icons' code points)
    pub fn index(&self) -> usize {
        LANGS.iter().position(|l| l.id == self.id).unwrap_or(0)
    }

    /// Ctrl+/ works in it
    pub fn comment(&self) -> &'static str {
        (self.hl)().grammar().comment
    }
}

// ---------------------------------------------------------------- outline

/// a symbol of a file: its name, what it is, its line (from 0), how deep it lies
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sym {
    pub name: String,
    pub kind: &'static str,
    pub line: usize,
    pub depth: u16,
}

/// lines a file may have for the services that read all of it after a change
pub const SMALL: usize = 60_000;

pub fn outline(lang: &Lang, doc: &CodeDoc) -> Vec<Sym> {
    if doc.line_count() > SMALL {
        return Vec::new();
    }
    match lang.id {
        "jfs" => script::outline(&doc.text())
            .into_iter()
            .map(|(n, l)| {
                let (kind, name) = if let Some(r) = n.strip_prefix("fn ") { ("fn", r) } else { ("let", n.strip_prefix("let ").unwrap_or(&n)) };
                Sym { name: String::from(name), kind, line: l.saturating_sub(1) as usize, depth: 0 }
            })
            .collect(),
        _ => {
            let mut v = Vec::new();
            let mut fence = false;
            for (i, line) in doc.lines().iter().enumerate() {
                let t = line.trim_start();
                let ind = line.len() - t.len();
                if lang.id == "markdown" && t.starts_with("```") {
                    fence = !fence;
                }
                if !fence && let Some((kind, name, depth)) = line_symbol(lang.id, t, ind) {
                    v.push(Sym { name, kind, line: i, depth });
                }
            }
            v
        }
    }
}

fn ident(t: &str) -> String {
    t.chars().take_while(|c| util::is_word(*c)).collect()
}

/// the symbol a line declares: (kind, name, depth)
fn line_symbol(id: &str, t: &str, ind: usize) -> Option<(&'static str, String, u16)> {
    let deep = (ind / 4).min(6) as u16;
    match id {
        "rust" | "rattle" | "wgsl" => {
            let mut r = t;
            // the words before the kind
            loop {
                let Some(w) = ["pub ", "async ", "unsafe ", "const fn", "extern \"C\" ", "default "].iter().find(|w| r.starts_with(**w)) else {
                    if r.starts_with("pub(") {
                        r = r[r.find(')')? + 1..].trim_start();
                        continue;
                    }
                    break;
                };
                r = if *w == "const fn" { &r[6..] } else { r[w.len()..].trim_start() };
            }
            for kind in ["fn", "struct", "enum", "trait", "mod", "const", "static", "type", "union"] {
                if let Some(n) = r.strip_prefix(kind).filter(|n| n.starts_with(' ')) {
                    let n = ident(n.trim_start().trim_start_matches("mut "));
                    return (!n.is_empty() && n != "_").then_some((kind, n, deep));
                }
            }
            if let Some(n) = r.strip_prefix("macro_rules! ") {
                return Some(("macro", ident(n), deep));
            }
            if r.starts_with("impl") && !util::is_word(r[4..].chars().next().unwrap_or(' ')) {
                let n = r[4..].split(['{', '\n']).next().unwrap_or("").trim();
                return Some(("impl", util::cut(n, 60), deep));
            }
            None
        }
        "antt" => {
            if ind > 0 {
                return None;
            }
            let r = ["pub ", "unfoldable ", "abbrev ", "axiom ", "instance ", "pub "].iter().fold(t, |r, w| r.strip_prefix(w).unwrap_or(r));
            for kind in ["data", "record", "module", "mod"] {
                if let Some(n) = r.strip_prefix(kind).filter(|n| n.starts_with(' ')) {
                    return Some((kind, n.split_whitespace().next().map(String::from)?, 0));
                }
            }
            let (n, rest) = r.split_once(' ')?;
            let rest = rest.trim_start();
            let rest = if rest.starts_with('{') { rest.split_once('}').map_or(rest, |x| x.1.trim_start()) } else { rest };
            (rest.starts_with(": ") && !n.starts_with("--")).then(|| ("fn", String::from(n), 0))
        }
        "markdown" => {
            let n = t.bytes().take_while(|b| *b == b'#').count();
            (ind < 4 && (1..=6).contains(&n) && t[n..].starts_with(' ')).then(|| ("h", String::from(t[n..].trim().trim_end_matches('#').trim_end()), n as u16 - 1))
        }
        "python" | "bazel" => {
            let r = t.strip_prefix("async ").unwrap_or(t);
            for kind in ["def", "class"] {
                if let Some(n) = r.strip_prefix(kind).filter(|n| n.starts_with(' ')) {
                    return Some((if kind == "def" { "fn" } else { "struct" }, ident(n.trim_start()), deep));
                }
            }
            None
        }
        "toml" | "ini" => (t.starts_with('[') && ind == 0).then(|| ("h", String::from(t.trim_end().trim_matches(['[', ']'])), 0)),
        "uis" => {
            // the comments that head a part of the script
            let n = t.strip_prefix("# ")?;
            Some(("h", util::cut(n.trim(), 60), 0))
        }
        "css" => (ind == 0 && t.trim_end().ends_with('{')).then(|| ("h", String::from(t.trim_end().trim_end_matches('{').trim()), 0)),
        "html" | "xml" => {
            let i = t.find(" id=\"")?;
            let tag = ident(t.strip_prefix('<')?);
            let v = t[i + 5..].split('"').next()?;
            Some(("h", format!("{tag}#{v}"), 0))
        }
        "javascript" | "c" => {
            let r = t.strip_prefix("export ").unwrap_or(t);
            let r = r.strip_prefix("default ").unwrap_or(r);
            let r = r.strip_prefix("async ").unwrap_or(r);
            for (w, kind) in [("function ", "fn"), ("class ", "struct"), ("struct ", "struct"), ("enum ", "enum"), ("namespace ", "mod")] {
                if let Some(n) = r.strip_prefix(w) {
                    let n = ident(n.trim_start_matches('*').trim_start());
                    return (!n.is_empty()).then_some((kind, n, deep));
                }
            }
            // C: a line at column 0 with "name(" that is no declaration
            if id == "c" && ind == 0 && !t.ends_with(';') && !t.starts_with(['#', '/', '*', '}']) {
                let p = t.find('(')?;
                let n: String = t[..p].chars().rev().take_while(|c| util::is_word(*c) || *c == ':').collect::<Vec<char>>().into_iter().rev().collect();
                return (!n.is_empty() && t[..p].contains(' ')).then_some(("fn", n, 0));
            }
            None
        }
        _ => None,
    }
}

// ---------------------------------------------------------------- folding

pub fn folds(lang: &Lang, doc: &CodeDoc) -> Vec<(usize, usize)> {
    if doc.line_count() > SMALL {
        return Vec::new();
    }
    if lang.id == "jfs" {
        return script::ls::folding(&doc.text()).iter().map(|x| (x.line as usize - 1, x.end as usize - 1)).collect();
    }
    match lang.fold {
        Fold::None => Vec::new(),
        Fold::Brackets => bracket_folds(lang, doc),
        Fold::Indent => indent_folds(doc),
        Fold::Headings => {
            let h: Vec<Sym> = outline(lang, doc);
            let last = doc.line_count() - 1;
            h.iter().enumerate().map(|(i, s)| (s.line, h[i + 1..].iter().find(|n| n.depth <= s.depth).map_or(last, |n| n.line - 1))).filter(|(a, b)| b > a).collect()
        }
    }
}

fn bracket_folds(lang: &Lang, doc: &CodeDoc) -> Vec<(usize, usize)> {
    let h = (lang.hl)();
    let (mut state, mut toks) = (0, Vec::new());
    let mut open: Vec<usize> = Vec::new();
    let mut v = Vec::new();
    for (l, t) in doc.lines().iter().enumerate() {
        state = h.line(t, state, &mut toks);
        for k in toks.iter().filter(|k| matches!(k.kind, SY_PUNCT | SY_KEYWORD | SY_META)) {
            for c in t[k.start..k.end].bytes() {
                match c {
                    b'{' | b'[' | b'(' => open.push(l),
                    b'}' | b']' | b')' => {
                        if let Some(a) = open.pop()
                            && l > a + 1
                            && v.last().is_none_or(|x: &(usize, usize)| x.0 != a)
                        {
                            v.push((a, l - 1));
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    v.sort_unstable();
    v.dedup_by_key(|x| x.0);
    v
}

fn indent_folds(doc: &CodeDoc) -> Vec<(usize, usize)> {
    let ind: Vec<Option<usize>> = doc.lines().iter().map(|t| (!t.trim().is_empty()).then(|| t.len() - t.trim_start().len())).collect();
    let mut v = Vec::new();
    // the open blocks: (line, indentation); the last line with text so far
    let mut open: Vec<(usize, usize)> = Vec::new();
    let mut last = 0;
    for (l, i) in ind.iter().enumerate() {
        let Some(i) = i else { continue };
        while open.last().is_some_and(|o| o.1 >= *i) {
            if let Some((a, _)) = open.pop()
                && last > a
            {
                v.push((a, last));
            }
        }
        open.push((l, *i));
        last = l;
    }
    while let Some((a, _)) = open.pop() {
        if last > a {
            v.push((a, last));
        }
    }
    v.sort_unstable();
    v
}

// ---------------------------------------------------------------- checks

/// what the app itself finds wrong in a file while it is typed
pub fn check(lang: &Lang, doc: &CodeDoc, path: &str) -> Vec<Diag> {
    if doc.line_count() > SMALL {
        return Vec::new();
    }
    match lang.id {
        "jfs" => {
            let dir = String::from(util::parent(path));
            let load = |p: &str| module_text(&dir, p);
            script::ls::check(&doc.text(), script::ls::Context { api: None, host: &[], load: Some(&load) })
                .iter()
                .map(|x| Diag::new(x.line as usize, x.col as usize, x.end_col as usize, if x.error { DIAG_ERROR } else { DIAG_WARNING }, &x.msg))
                .collect()
        }
        "uis" => uis::check(doc),
        // (comments: .jsonc and the files of editors have them)
        "json" if util::ext(path) != "jsonc" && !doc.lines().iter().any(|l| l.trim_start().starts_with("//")) => json(doc),
        _ => Vec::new(),
    }
}

fn json(doc: &CodeDoc) -> Vec<Diag> {
    let text = doc.text();
    if text.trim().is_empty() {
        return Vec::new();
    }
    let lim = formats::json::Limits { bytes: 64 << 20, depth: 200, values: 4_000_000, string_bytes: 16 << 20, members: 4_000_000 };
    match formats::json::parse_with_limits(text.as_bytes(), lim) {
        Ok(_) => Vec::new(),
        Err(e) => {
            let p = doc.unflat(e.offset.min(text.len()));
            let c = doc.line(p.line)[..p.byte.min(doc.line(p.line).len())].chars().count() + 1;
            alloc::vec![Diag::new(p.line + 1, c, c + 1, DIAG_ERROR, &i18n::tf("Kein gültiges JSON: {}", &[e.kind]))]
        }
    }
}

/// the text of a module that a script imports: a .jfs file below or beside the script
pub fn module_text(dir: &str, path: &str) -> Option<String> {
    if !path.to_ascii_lowercase().ends_with(".jfs") {
        return None;
    }
    let p = if path.starts_with('/') || path.contains(':') { String::from(path) } else { util::clean(&util::join(dir, path)) };
    let t = String::from_utf8(plat::read_file(&p)?).ok()?;
    Some(t.strip_prefix('\u{feff}').map(String::from).unwrap_or(t))
}

// ---------------------------------------------------------------- the words of a document

const WORDS_MAX: usize = 4000;

/// completion without a server: snippets, keywords, the words of the document (the near ones first)
pub fn words(lang: &Lang, doc: &CodeDoc, at: TextPos) -> Option<CompList> {
    let line = doc.line(at.line);
    let (a, _) = util::word_at(line, at.byte);
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut items: Vec<CompItem> = Vec::new();
    for (k, ins, d) in lang.snippets {
        // the lines of a snippet get the indentation of this one
        let ind = doc.indentation(at.line);
        let text = ins.replace('\n', &format!("\n{ind}"));
        items.push(CompItem { label: String::from(*k), detail: String::from(*d), doc: String::from(t("Baustein")), kind: CI_TEXT, insert: text, ..CompItem::default() });
    }
    for w in lang.words {
        if seen.insert(w) {
            items.push(CompItem::new(w, CI_KEYWORD, ""));
        }
    }
    let n = doc.line_count();
    // outwards from the caret
    let near = (0..n.min(4000)).flat_map(|d| [at.line.checked_sub(d), (d > 0 && at.line + d < n).then_some(at.line + d)]).flatten();
    for l in near {
        let text = doc.line(l);
        if text.len() > 4096 {
            continue;
        }
        for w in text.split(|c: char| !util::is_word(c)) {
            if w.len() < 3 || w.starts_with(|c: char| c.is_ascii_digit()) || (l == at.line && w.as_ptr() == line[a..].as_ptr()) {
                continue;
            }
            if seen.insert(w) {
                items.push(CompItem::new(w, CI_TEXT, ""));
                if items.len() >= WORDS_MAX {
                    break;
                }
            }
        }
    }
    (!items.is_empty()).then_some(CompList { start: TextPos { line: at.line, byte: a }, items })
}

/// what a keyword of Rattle means (its guide, docs/GUIDE.md there); the hover text
pub fn keyword_text(lang: &Lang, w: &str) -> Option<String> {
    if lang.id != "rattle" && lang.id != "antt" {
        return None;
    }
    let (syntax, text) = match w {
        "requires" => ("requires { P }", t("Eine Vorbedingung in AnTT: Jeder geprüfte Aufrufer muss P beweisen. Zur Laufzeit prüft sie nichts.")),
        "ensures" => ("ensures { Q }", t("Eine Nachbedingung in AnTT: Q gilt, wenn die Funktion zurückkehrt. Der Rückgabewert heißt result.")),
        "ghost" => ("ghost", t("Nur für Beweise: ein Import (ghost { from .. use .. };), eine Invariante eines Typs oder das Modell eines Werts.")),
        "prove" => ("prove! { P };", t("Ein Zwischenziel: P wird hier bewiesen und steht danach als known.prove zur Verfügung.")),
        "total" => ("#[total]", t("Die Funktion gerät nicht in Panik und endet, wenn kein Thread verhungert; sie macht keine Ein- und Ausgabe.")),
        "never_panics" => ("#[never_panics]", t("Die Funktion gerät nicht in Panik.")),
        "partial" => ("#[partial]", t("Nimmt eine Funktion von #![total] aus.")),
        "unconfined" => ("#[unconfined]", t("Die Funktion darf enden und jede Ein- und Ausgabe machen, zum Beispiel println!.")),
        "result" => ("result", t("Der Rückgabewert der Funktion in ensures.")),
        "specs" => ("specs", t("Die AnTT-Bibliothek der Crate aus dem Ordner specs/.")),
        "now" => ("x.now", t("Der Wert, auf den eine Referenz & zeigt.")),
        "old" => ("x.old", t("Der Wert hinter &mut vor dem Aufruf.")),
        "dialect" => ("#![dialect(Rust)]", t("Der Rust-Dialekt: Überläufe und Indizes außerhalb geraten in Panik statt einen Beweis zu verlangen.")),
        "elim" => ("elim", t("Fallunterscheidung in einem Beweis, wie match.")),
        "abbrev" => ("abbrev", t("Eine Definition, durch deren Namen Beweise hindurchsehen.")),
        _ => return None,
    };
    Some(format!("{syntax}\n{text}"))
}
