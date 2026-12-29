// util -- paths with '/' (also on Windows), the fuzzy match of the quick pick, small text helpers

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// c:/a -> C:/a: a drive has one spelling here (rust-analyzer writes it small), so paths compare as texts
fn drive(p: String) -> String {
    match p.as_bytes() {
        [d, b':', b'/', ..] if d.is_ascii_lowercase() => format!("{}{}", d.to_ascii_uppercase() as char, &p[1..]),
        _ => p,
    }
}

/// '\' -> '/', no '/' at the end (a root keeps it)
pub fn norm(p: &str) -> String {
    let s = p.replace('\\', "/");
    let t = s.trim_end_matches('/');
    drive(if t.is_empty() || t.ends_with(':') { format!("{t}/") } else { String::from(t) })
}

/// p says where it lies: "/a", "\\server", "C:/a", "mem://a" (not "bin/tool:debug")
pub fn rooted(p: &str) -> bool {
    let b = p.as_bytes();
    let scheme = p.split_once("://").is_some_and(|(s, _)| !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric()));
    p.starts_with(['/', '\\']) || scheme || b.len() > 1 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b.get(2), None | Some(b'/' | b'\\'))
}

/// an absolute path of a name of the command line
pub fn absolute(p: &str) -> String {
    let p = drive(p.replace('\\', "/"));
    if rooted(&p) {
        return clean(&p);
    }
    clean(&join(&norm(&plat::cwd()), &p))
}

/// "a/./b/../c" -> "a/c"
pub fn clean(p: &str) -> String {
    clean_on(cfg!(windows), p)
}

/// on Windows "//server/share" is a root of its own
pub fn clean_on(win: bool, p: &str) -> String {
    if p.contains("://") {
        return String::from(p);
    }
    if win && p.starts_with("//") && !p.starts_with("///") {
        let k = p[2..].match_indices('/').nth(1).map_or(p.len(), |m| m.0 + 2);
        let rest = clean_on(false, &format!("/{}", &p[k..]));
        return if rest == "/" { String::from(p[..k].trim_end_matches('/')) } else { format!("{}{rest}", &p[..k]) };
    }
    let rooted = p.starts_with('/');
    let mut out: Vec<&str> = Vec::new();
    for s in p.split('/') {
        match s {
            "" | "." => {}
            ".." => {
                if out.last().is_some_and(|x| *x != "..") {
                    out.pop();
                } else if !rooted {
                    out.push("..");
                }
            }
            s => out.push(s),
        }
    }
    let t = out.join("/");
    if rooted { format!("/{t}") } else { t }
}

pub fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() { String::from(name) } else { format!("{}/{}", dir.trim_end_matches('/'), name) }
}

/// the folder of a path ("" without one)
pub fn parent(p: &str) -> &str {
    match p.rfind('/') {
        Some(0) => "/",
        Some(i) => &p[..i],
        None => "",
    }
}

pub fn file_name(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}

/// the extension in lower case ("" without one, also for ".gitignore")
pub fn ext(p: &str) -> String {
    match file_name(p).rsplit_once('.') {
        Some((a, b)) if !a.is_empty() => b.to_ascii_lowercase(),
        _ => String::new(),
    }
}

/// p below root as a relative path, else p itself
pub fn rel<'a>(root: &str, p: &'a str) -> &'a str {
    if root.is_empty() {
        return p;
    }
    let r = root.trim_end_matches('/');
    match p.strip_prefix(r) {
        Some(t) if t.starts_with('/') => &t[1..],
        _ => p,
    }
}

/// whether p is root or lies below it
pub fn below(root: &str, p: &str) -> bool {
    p == root || rel(root, p).len() < p.len()
}

pub fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// the word around byte b of a line: (start, end); an empty range when there is none
pub fn word_at(t: &str, b: usize) -> (usize, usize) {
    let mut b = b.min(t.len());
    while !t.is_char_boundary(b) {
        b -= 1;
    }
    let a = t[..b].char_indices().rev().take_while(|(_, c)| is_word(*c)).last().map_or(b, |(i, _)| i);
    let e = t[b..].char_indices().find(|(_, c)| !is_word(*c)).map_or(t.len(), |(i, _)| b + i);
    (a, e)
}

/// how well q fits s when its characters come in this order (None: they do not); a run, the start of a
/// word, the file name and a short s count more
pub fn fuzzy(q: &str, s: &str) -> Option<i32> {
    if q.is_empty() {
        return Some(0);
    }
    let ql: Vec<char> = q.chars().filter(|c| !c.is_whitespace()).flat_map(|c| c.to_lowercase()).collect();
    let sc: Vec<char> = s.chars().collect();
    let name = sc.iter().rposition(|c| *c == '/').map_or(0, |i| i + 1);
    // the whole query in the file name first
    let low: Vec<char> = sc.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
    if ql.len() <= low.len() - name {
        for i in name..=low.len() - ql.len() {
            if low[i..i + ql.len()] == ql[..] {
                let start = i == name || !is_word(sc[i - 1]);
                return Some(1000 + if start { 200 } else { 0 } - (low.len() - name) as i32);
            }
        }
    }
    // the characters in their order from `from` on
    let run = |from: usize| -> Option<i32> {
        let (mut score, mut k, mut last) = (0i32, 0usize, usize::MAX);
        for i in from..low.len() {
            if k < ql.len() && low[i] == ql[k] {
                score += 1;
                if last != usize::MAX && last + 1 == i {
                    score += 5;
                }
                if i == 0 || !is_word(sc[i - 1]) || sc[i - 1] == '_' || (sc[i].is_uppercase() && !sc[i - 1].is_uppercase()) {
                    score += 8;
                }
                last = i;
                k += 1;
            }
        }
        (k == ql.len()).then_some(score * 4 - low.len() as i32 / 4)
    };
    // all of them in the file name, else anywhere in the path
    run(name).map(|s| s + 300).or_else(|| run(0))
}

/// the byte of UTF-16 column u of a line (language servers and debug adapters count so)
pub fn byte_of_utf16(t: &str, u: usize) -> usize {
    let mut n = 0;
    for (i, c) in t.char_indices() {
        if n >= u {
            return i;
        }
        n += c.len_utf16();
    }
    t.len()
}

pub fn utf16_of_byte(t: &str, b: usize) -> usize {
    t.char_indices().take_while(|(i, _)| *i < b).map(|(_, c)| c.len_utf16()).sum()
}

/// file:// + the path with %XX (language servers); of //server/share the server is the host
pub fn uri(p: &str) -> String {
    let mut s = String::from("file://");
    // (file://localhost/a is /a: the share of a server of that name keeps its two slashes)
    let p = p.strip_prefix("//").filter(|r| !r.starts_with("localhost/")).unwrap_or(p);
    if !p.starts_with('/') && p.as_bytes().get(1) == Some(&b':') {
        s.push('/');
    }
    for b in p.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~') {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

pub fn path_of_uri(u: &str) -> String {
    let t = u.strip_prefix("file://").unwrap_or(u);
    let t = t.strip_prefix("localhost").filter(|r| r.starts_with('/')).unwrap_or(t);
    let host = t.len() < u.len() && !t.starts_with('/');
    let b = t.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%' && i + 2 < b.len() && let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
            out.push((h * 16 + l) as u8);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    let s = String::from_utf8_lossy(&out).into_owned();
    match s.as_bytes() {
        // "/C:/x" -> "C:/x"
        [b'/', d, b':'] | [b'/', d, b':', b'/', ..] if d.is_ascii_alphabetic() => norm(&s[1..]),
        _ if host => norm(&format!("//{s}")),
        _ => norm(&s),
    }
}

/// ESC [ .. sequences out of a program's line
pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        if it.peek() == Some(&'[') {
            it.next();
            for d in it.by_ref() {
                if ('\u{40}'..='\u{7e}').contains(&d) {
                    break;
                }
            }
        }
    }
    out
}

/// at most n characters, "…" at the cut
pub fn cut(s: &str, n: usize) -> String {
    if s.chars().count() <= n { String::from(s) } else { s.chars().take(n.saturating_sub(1)).chain(core::iter::once('…')).collect() }
}

/// the words of a command line: blanks separate them, quotes keep them together
pub fn words(s: &str) -> Vec<String> {
    let mut v = Vec::new();
    let (mut w, mut quote, mut any) = (String::new(), None, false);
    for c in s.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            None if c == '"' || c == '\'' => (quote, any) = (Some(c), true),
            None if c.is_whitespace() => {
                if any || !w.is_empty() {
                    v.push(core::mem::take(&mut w));
                }
                any = false;
            }
            _ => w.push(c),
        }
    }
    if any || !w.is_empty() {
        v.push(w);
    }
    v
}
