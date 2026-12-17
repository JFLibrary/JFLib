// The style an app gets as jflib::style: the environment variable JFLIB_STYLE, without it winui.
// All styles are always there under their own names, for the run-time style switch.
// The guide for the docs (jflib::guide): docs/GUIDE.md of the package, or of the repository.
use std::path::Path;

const STYLES: [&str; 5] = ["winui", "classic", "kde", "macos", "netlab"];
const REPO: &str = "https://github.com/JFLibrary/JFLib/blob/main/";

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-env-changed=JFLIB_STYLE");
    let style = std::env::var("JFLIB_STYLE").unwrap_or_else(|_| STYLES[0].to_string());
    if !STYLES.contains(&style.as_str()) {
        println!("cargo::error=JFLIB_STYLE={style}: the styles are {}", STYLES.join(", "));
    }
    println!("cargo::rustc-cfg=jflib_style=\"{style}\"");
    // the app's build script (jflib-build) reads it as DEP_JFLIB_STD
    if std::env::var_os("CARGO_FEATURE_STD").is_some() {
        println!("cargo::metadata=std=1");
    }
    guide();
}

/// OUT_DIR/GUIDE.md for jflib::guide: docs/GUIDE.md with its links into the repository made
/// absolute (docs.rs has only this page, not the files next to it).  Watches only the file it
/// found: a missing path in rerun-if-changed would run this script on every build.
fn guide() {
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    // the package's copy (its links rebased for lib/jflib/docs by tools/crates_accept.py), else the repository's guide
    let found = [("docs/GUIDE.md", "lib/jflib/docs"), ("../../docs/GUIDE.md", "docs")]
        .into_iter()
        .map(|(p, base)| (Path::new(&dir).join(p), base))
        .find(|(p, _)| p.is_file());
    let text = match &found {
        Some((path, base)) => {
            println!("cargo::rerun-if-changed={}", path.display());
            absolute_links(&std::fs::read_to_string(path).unwrap_or_default(), base)
        }
        None => format!("The guide is `docs/GUIDE.md` of the repository: <{REPO}docs/GUIDE.md>
"),
    };
    let out = Path::new(&std::env::var("OUT_DIR").unwrap_or_default()).join("GUIDE.md");
    if std::fs::read_to_string(&out).ok().as_deref() != Some(text.as_str()) {
        let _ = std::fs::write(&out, text);
    }
}

// tools/tests/test_devkit.py (FacadeDocsTest) compiles everything from here to the end on its own.

/// The guide's links made absolute, into the repository on GitHub (`base` is the guide's folder in it).
/// Reads Markdown as tools/crates_accept.py's rebase_links does (the comment above its FENCE): links
/// `](path)`, `](<path>)`, `](path "title")` and definitions `[name]: path`, not in code (fenced
/// blocks, `spans`).  Anchors, URLs, absolute paths and links above the repository's root stay.
fn absolute_links(text: &str, base: &str) -> String {
    let mut out = String::with_capacity(text.len() + 4096);
    let mut fence: Option<(u8, usize)> = None;
    let mut may_define = true;
    let parts: Vec<&str> = text.split('\n').collect();
    for (i, part) in parts.iter().enumerate() {
        let body = part.trim_end_matches('\r');
        let rest = body.trim_start_matches([' ', '\t']).as_bytes();
        if let Some((c, n)) = fence {
            let m = run(rest, 0, c);
            if m >= n && rest[m..].iter().all(|&b| b == b' ' || b == b'\t') {
                fence = None;
                may_define = true;
            }
            out.push_str(body);
        } else if let Some(open) = fence_open(rest) {
            fence = Some(open);
            out.push_str(body);
        } else if let Some(def) = if may_define { definition(body, base) } else { None } {
            out.push_str(&def);
        } else {
            inline_links(body, base, &mut out);
            may_define = body.bytes().all(|b| b == b' ' || b == b'\t') || heading(body.as_bytes());
        }
        out.push_str(&part[body.len()..]);
        if i + 1 < parts.len() {
            out.push('\n');
        }
    }
    out
}

/// the length of the run of `c` at `at`
fn run(b: &[u8], at: usize, c: u8) -> usize {
    b.get(at..).map_or(0, |s| s.iter().take_while(|&&x| x == c).count())
}

/// a line (without its indent) that opens a fenced block -> the fence's character and length
fn fence_open(rest: &[u8]) -> Option<(u8, usize)> {
    let ticks = run(rest, 0, b'`');
    if ticks >= 3 && !rest[ticks..].contains(&b'`') {
        return Some((b'`', ticks));
    }
    let tildes = run(rest, 0, b'~');
    (tildes >= 3).then_some((b'~', tildes))
}

/// `# title` .. `###### title`, up to three blanks before it
fn heading(b: &[u8]) -> bool {
    let blanks = run(b, 0, b' ');
    let hashes = run(b, blanks, b'#');
    blanks <= 3 && (1..=6).contains(&hashes) && matches!(b.get(blanks + hashes), None | Some(b' ' | b'\t'))
}

/// the length of an optional title with the blanks around it: ` "title"`, ` 'title'`, ` (title)`; a
/// title needs a blank before it (TITLE in tools/crates_accept.py)
fn title(b: &[u8]) -> usize {
    let blanks = b.iter().take_while(|&&c| c == b' ' || c == b'\t').count();
    if blanks == 0 {
        return 0;
    }
    let close = match b.get(blanks) {
        Some(b'"') => b'"',
        Some(b'\'') => b'\'',
        Some(b'(') => b')',
        _ => return blanks,
    };
    let open = b[blanks];
    match b[blanks + 1..].iter().position(|&c| c == close || (open == b'(' && c == b'(')) {
        Some(k) if b[blanks + 1 + k] == close => {
            let end = blanks + k + 2;
            end + b[end..].iter().take_while(|&&c| c == b' ' || c == b'\t').count()
        }
        _ => blanks,
    }
}

/// a link's destination at `at`: `<path>` or a path of bytes not in `stop` (not starting with `<`)
/// -> (path start, path end, end)
fn destination(b: &[u8], at: usize, stop: &[u8]) -> Option<(usize, usize, usize)> {
    if b.get(at) == Some(&b'<') {
        let k = b[at + 1..].iter().position(|&c| c == b'<' || c == b'>')?;
        return (b[at + 1 + k] == b'>').then_some((at + 1, at + 1 + k, at + 2 + k));
    }
    let len = b.get(at..)?.iter().take_while(|&&c| !stop.contains(&c)).count();
    (len > 0).then_some((at, at + len, at + len))
}

/// `[name]: path "title"` (the whole line) -> the line with its path made absolute
fn definition(body: &str, base: &str) -> Option<String> {
    let b = body.as_bytes();
    let blanks = run(b, 0, b' ');
    if blanks > 3 || b.get(blanks) != Some(&b'[') {
        return None;
    }
    let close = blanks + 1 + b[blanks + 1..].iter().position(|&c| c == b']')?;
    if close == blanks + 1 || b.get(close + 1) != Some(&b':') {
        return None;
    }
    let at = close + 2 + b[close + 2..].iter().take_while(|&&c| c == b' ' || c == b'\t').count();
    let (from, to, end) = destination(b, at, b" \t\r")?;
    if end + title(&b[end..]) != b.len() {
        return None;
    }
    let path = &body[from..to];
    Some(format!("{}{}{}", &body[..from], absolute(path, base).as_deref().unwrap_or(path), &body[to..]))
}

/// the line's links `](path)` made absolute into `out`; code spans and escapes (`\``, `\]`) stay as
/// they are
fn inline_links(body: &str, base: &str, out: &mut String) {
    let b = body.as_bytes();
    let (mut i, mut copied) = (0, 0);
    while i < b.len() {
        if b[i] == b'\\' && b.get(i + 1).is_some_and(u8::is_ascii_punctuation) {
            i += 2;
        } else if b[i] == b'`' {
            let n = run(b, i, b'`');
            let mut k = i + n;
            i += n;
            while let Some(j) = b[k..].iter().position(|&c| c == b'`').map(|j| k + j) {
                let m = run(b, j, b'`');
                if m == n {
                    i = j + m;
                    break;
                }
                k = j + m;
            }
        } else if b[i] == b']' && b.get(i + 1) == Some(&b'(') {
            let at = i + 2 + b[i + 2..].iter().take_while(|&&c| c == b' ' || c == b'\t').count();
            let link = destination(b, at, b"()<> \t\r").and_then(|(from, to, end)| {
                let end = end + title(&b[end..]);
                (b.get(end) == Some(&b')')).then_some((from, to, end))
            });
            match link {
                Some((from, to, end)) => {
                    out.push_str(&body[copied..from]);
                    let path = &body[from..to];
                    out.push_str(absolute(path, base).as_deref().unwrap_or(path));
                    copied = to;
                    i = end + 1;
                }
                None => i += 1,
            }
        } else {
            i += 1;
        }
    }
    out.push_str(&body[copied..]);
}

/// a link's path -> its address on GitHub; None for one that stays (an anchor, a URL, an absolute
/// path, a path above the repository's root)
fn absolute(link: &str, base: &str) -> Option<String> {
    let (path, fragment) = link.split_at(link.find('#').unwrap_or(link.len()));
    let b = path.as_bytes();
    let scheme = b.first().is_some_and(u8::is_ascii_alphabetic)
        && b[1..].iter().position(|c| !(c.is_ascii_alphanumeric() || b"+.-".contains(c))).is_some_and(|k| b[k + 1] == b':');
    if path.is_empty() || path.starts_with('/') || scheme {
        return None;
    }
    Some(format!("{REPO}{}{fragment}", repo_path(base, path)?))
}

/// a relative path of a file in the repository's folder `base` -> its path from the repository's root
/// (None above the root); the facade's copies in lib/jflib/docs lead to their originals in docs/
fn repo_path(base: &str, link: &str) -> Option<String> {
    let mut parts: Vec<&str> = base.split('/').collect();
    for part in link.split('/') {
        match part {
            ".." => {
                parts.pop()?;
            }
            "." | "" => {}
            part => parts.push(part),
        }
    }
    let mut path = parts.join("/");
    if link.ends_with('/') && !path.is_empty() {
        path.push('/');
    }
    Some(match path.strip_prefix("lib/jflib/docs/") {
        Some(name) => format!("docs/{name}"),
        None => path,
    })
}
