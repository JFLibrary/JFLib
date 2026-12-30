// The list of what an app is built from (SBOM), as CycloneDX 1.6 JSON: sbom.cdx.json beside the licences of
// every package (notices.rs), so whoever gets the app can look its crates up when a hole becomes known
// (osv-scanner, grype, Dependency-Track and others read the format).  Per crate its name, version, licence,
// where it comes from and crates.io's checksum of it, and which crate uses which.
//
// The same input gives the same bytes: no time and no random serial number in it (both are optional).

use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use crate::json::Value;
use crate::notices::normal_deps;

pub(crate) const FILE: &str = "sbom.cdx.json";
const CRATES_IO: [&str; 2] = ["registry+https://github.com/rust-lang/crates.io-index", "sparse+https://index.crates.io/"];

/// the SPDX ids taken from crates that did not pass crates.io, which lets only such expressions in
const COMMON: [&str; 26] = ["0BSD", "AGPL-3.0-only", "AGPL-3.0-or-later", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "BSL-1.0", "CC-BY-4.0", "CC0-1.0",
    "CDLA-Permissive-2.0", "EUPL-1.2", "GPL-2.0-only", "GPL-2.0-or-later", "GPL-3.0-only", "GPL-3.0-or-later", "ISC", "LGPL-2.1-only", "LGPL-2.1-or-later",
    "LGPL-3.0-only", "LGPL-3.0-or-later", "MIT", "MIT-0", "MPL-2.0", "Unicode-3.0", "Unlicense", "Zlib"];

fn common(id: &str, exception: bool) -> bool {
    if exception { id == "LLVM-exception" } else { COMMON.contains(&id) }
}

/// (name, version, source) -> the SHA-256 of the crate's archive
pub(crate) type Sums = HashMap<(String, String, String), String>;

/// one name for each registry: crates.io has two
fn registry(source: &str) -> &str {
    if CRATES_IO.contains(&source) { CRATES_IO[0] } else { source }
}

/// the checksums of a Cargo.lock
pub(crate) fn checksums(lock: &str) -> Sums {
    let mut out = HashMap::new();
    for block in lock.split("[[package]]").skip(1) {
        let field = |key: &str| block.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(" = \"")?.strip_suffix('"')).map(str::to_string);
        if let (Some(n), Some(v), Some(s), Some(c)) = (field("name"), field("version"), field("source"), field("checksum")) {
            out.insert((n, v, registry(&s).to_string()), c);
        }
    }
    out
}

fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// a part of a package URL: everything but unreserved characters as %XX
fn escaped(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

/// the package URL of a crate (https://github.com/package-url/purl-spec), None for one from a path: nobody can
/// look that one up
fn purl(p: &Value) -> Option<String> {
    let source = p.get("source").and_then(Value::str)?;
    let mut url = format!("pkg:cargo/{}@{}", escaped(p.s("name")), escaped(p.s("version")));
    if let Some(git) = source.strip_prefix("git+") {
        // (URL?rev=..#COMMIT)
        let (at, commit) = git.split_once('#').unwrap_or((git, ""));
        let at = at.split('?').next().unwrap_or(at);
        let _ = write!(url, "?vcs_url={}", escaped(&if commit.is_empty() { format!("git+{at}") } else { format!("git+{at}@{commit}") }));
    } else if !CRATES_IO.contains(&source) {
        let _ = write!(url, "?repository_url={}", escaped(source.split_once('+').map_or(source, |s| s.1)));
    }
    Some(url)
}

/// what an SPDX id is made of
fn plain(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c))
}

/// is this an SPDX expression: licences with AND or OR between them, in brackets or not, WITH and an exception
/// behind a single one; `known` tells the ids (true: of an exception)
fn is_expression(s: &str, known: impl Fn(&str, bool) -> bool) -> bool {
    #[derive(PartialEq)]
    enum At {
        Start,     // a licence or a bracket comes
        Licence,   // behind a single licence
        Exception, // behind WITH
        End,       // behind a bracket or an exception
    }
    let (mut depth, mut at) = (0u32, At::Start);
    for t in s.replace('(', " ( ").replace(')', " ) ").split_whitespace() {
        at = match (t, at) {
            ("(", At::Start) => {
                depth += 1;
                At::Start
            }
            (")", At::Licence | At::End) if depth > 0 => {
                depth -= 1;
                At::End
            }
            ("AND" | "OR", At::Licence | At::End) => At::Start,
            ("WITH", At::Licence) => At::Exception,
            ("(" | ")" | "AND" | "OR" | "WITH", _) => return false,
            (id, At::Start) if id.strip_prefix("LicenseRef-").map_or_else(|| known(id.strip_suffix('+').unwrap_or(id), false), plain) => At::Licence,
            (id, At::Exception) if known(id, true) => At::End,
            _ => return false,
        };
    }
    depth == 0 && matches!(at, At::Licence | At::End)
}

/// a component's "licenses": an SPDX expression ("/" between two is Cargo's old way to write OR), else the name of
/// what the crate has instead
fn licenses(p: &Value) -> String {
    let (id, file) = (p.s("license"), p.s("license_file"));
    let spdx = id.replace('/', " OR ").split_whitespace().collect::<Vec<_>>().join(" ");
    let checked = p.get("source").and_then(Value::str).is_some_and(|s| CRATES_IO.contains(&s));
    if is_expression(&spdx, |id, exception| if checked { plain(id) } else { common(id, exception) }) {
        return format!(",\"licenses\":[{{\"expression\":{}}}]", quoted(&spdx));
    }
    let name = if id.is_empty() { file } else { id };
    if name.is_empty() { String::new() } else { format!(",\"licenses\":[{{\"license\":{{\"name\":{}}}}}]", quoted(name)) }
}

/// the list for the app `app` (its package id) built for `target`: `used` are the packages it is built from,
/// `packages` and `nodes` those of cargo metadata by their ids
pub(crate) fn cyclonedx(app: &str, target: &str, used: &HashSet<&str>, packages: &HashMap<&str, &Value>, nodes: &HashMap<&str, &Value>,
                        checksums: &Sums) -> String {
    let mut ids: Vec<&str> = used.iter().copied().filter(|id| packages.contains_key(id)).collect();
    ids.sort_by_key(|id| (packages[id].s("name"), packages[id].s("version"), *id));
    // a reference within the file: the package URL, for a crate from a path its name and version (its id names a
    // folder of this computer)
    let name = |id: &str| packages.get(id).map(|p| purl(p).unwrap_or_else(|| format!("{}@{}", p.s("name"), p.s("version")))).unwrap_or_default();
    let component = |id: &str, kind: &str| {
        let p = packages[id];
        let mut c = format!("{{\"type\":\"{kind}\",\"bom-ref\":{},\"name\":{},\"version\":{}", quoted(&name(id)), quoted(p.s("name")), quoted(p.s("version")));
        if !p.s("description").is_empty() {
            let _ = write!(c, ",\"description\":{}", quoted(p.s("description")));
        }
        if let Some(sum) = checksums.get(&(p.s("name").to_string(), p.s("version").to_string(), registry(p.s("source")).to_string())) {
            let _ = write!(c, ",\"hashes\":[{{\"alg\":\"SHA-256\",\"content\":{}}}]", quoted(sum));
        }
        c.push_str(&licenses(p));
        if let Some(url) = purl(p) {
            let _ = write!(c, ",\"purl\":{}", quoted(&url));
        }
        if p.s("repository").starts_with("https://") {
            let _ = write!(c, ",\"externalReferences\":[{{\"type\":\"vcs\",\"url\":{}}}]", quoted(p.s("repository")));
        }
        c.push('}');
        c
    };
    let parts: Vec<String> = ids.iter().filter(|id| **id != app).map(|id| component(id, "library")).collect();
    let uses: Vec<String> = ids.iter().map(|id| {
        let mut on: Vec<String> = nodes.get(id).map(|n| normal_deps(n)).unwrap_or_default().iter().filter(|d| used.contains(*d)).map(|d| quoted(&name(d))).collect();
        on.sort();
        on.dedup();
        format!("{{\"ref\":{},\"dependsOn\":[{}]}}", quoted(&name(id)), on.join(","))
    }).collect();
    let root = if packages.contains_key(app) { format!(",\"component\":{}", component(app, "application")) } else { String::new() };
    format!("{{\"$schema\":\"http://cyclonedx.org/schema/bom-1.6.schema.json\",\"bomFormat\":\"CycloneDX\",\"specVersion\":\"1.6\",\"version\":1,\n\
             \"metadata\":{{\"tools\":{{\"components\":[{{\"type\":\"application\",\"name\":\"cargo-jflib\",\"version\":{}}}]}}{root},\n\
             \"properties\":[{{\"name\":\"cargo:target\",\"value\":{}}}]}},\n\
             \"components\":[\n{}\n],\n\"dependencies\":[\n{}\n]}}\n",
            quoted(env!("CARGO_PKG_VERSION")), quoted(target), parts.join(",\n"), uses.join(",\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json;

    const META: &str = r#"{"packages":[
        {"id":"path+file:///home/me/app#app@1.2.3","name":"app","version":"1.2.3","source":null,"license":null,"license_file":"LICENSE \"own\"","description":"My \"app\"\n\\","repository":null},
        {"id":"registry+x#a@0.1.0","name":"a","version":"0.1.0","source":"registry+https://github.com/rust-lang/crates.io-index","license":"MIT/Apache-2.0","description":null,"repository":"https://example.org/a"},
        {"id":"git+x#b@2.0.0+x","name":"b","version":"2.0.0+x","source":"git+https://example.org/b?rev=main#0123abc","license":"MIT","description":null,"repository":null},
        {"id":"registry+y#c@3.0.0","name":"c","version":"3.0.0","source":"registry+https://crates.example.org/index","license":null,"license_file":null,"description":null,"repository":null},
        {"id":"registry+x#t@9.0.0","name":"t","version":"9.0.0","source":"registry+https://github.com/rust-lang/crates.io-index","license":"MIT"}],
      "nodes":[
        {"id":"path+file:///home/me/app#app@1.2.3","deps":[{"pkg":"git+x#b@2.0.0+x","dep_kinds":[{"kind":null}]},{"pkg":"registry+x#a@0.1.0","dep_kinds":[{"kind":null}]},{"pkg":"registry+x#t@9.0.0","dep_kinds":[{"kind":"dev"}]}]},
        {"id":"registry+x#a@0.1.0","deps":[{"pkg":"registry+y#c@3.0.0","dep_kinds":[{"kind":null}]},{"pkg":"registry+x#t@9.0.0","dep_kinds":[{"kind":"build"}]}]}]}"#;
    const LOCK: &str = "version = 4\n\n[[package]]\nname = \"a\"\nversion = \"0.1.0\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n\
                        checksum = \"aa11\"\ndependencies = [\n \"c\",\n]\n\n[[package]]\nname = \"app\"\nversion = \"1.2.3\"\n";

    fn list() -> Value {
        let meta = json::parse(META).unwrap();
        let by_id = |key: &str| meta.get(key).unwrap().arr().iter().map(|v| (v.s("id"), v)).collect::<HashMap<_, _>>();
        let (packages, nodes) = (by_id("packages"), by_id("nodes"));
        let used: HashSet<&str> = packages.keys().copied().filter(|id| !id.ends_with("t@9.0.0")).collect();
        let text = cyclonedx("path+file:///home/me/app#app@1.2.3", "x86_64-pc-windows-msvc", &used, &packages, &nodes, &checksums(LOCK));
        assert_eq!(text, cyclonedx("path+file:///home/me/app#app@1.2.3", "x86_64-pc-windows-msvc", &used, &packages, &nodes, &checksums(LOCK)));
        assert!(!text.contains("/home/me"), "a folder of this computer in {text}");
        json::parse(&text).unwrap_or_else(|e| panic!("{e}: {text}"))
    }

    #[test]
    fn the_list_names_what_the_app_is_built_from() {
        let l = list();
        assert_eq!((l.s("bomFormat"), l.s("specVersion")), ("CycloneDX", "1.6"));
        let app = l.get("metadata").and_then(|m| m.get("component")).unwrap();
        assert_eq!((app.s("name"), app.s("version"), app.s("bom-ref"), app.s("description")), ("app", "1.2.3", "app@1.2.3", "My \"app\"\n\\"));
        assert!(app.get("purl").is_none(), "nobody can look a crate from a folder up");
        let parts = l.get("components").unwrap().arr();
        assert_eq!(parts.iter().map(|c| c.s("name")).collect::<Vec<_>>(), ["a", "b", "c"], "sorted, without the app and what only tests and builds use");
        assert_eq!(parts.iter().map(|c| c.s("purl")).collect::<Vec<_>>(), [
            "pkg:cargo/a@0.1.0",
            "pkg:cargo/b@2.0.0%2Bx?vcs_url=git%2Bhttps%3A%2F%2Fexample.org%2Fb%400123abc",
            "pkg:cargo/c@3.0.0?repository_url=https%3A%2F%2Fcrates.example.org%2Findex"]);
        let sum = parts[0].get("hashes").unwrap().arr();
        assert_eq!((sum[0].s("alg"), sum[0].s("content")), ("SHA-256", "aa11"));
        assert!(parts[1].get("hashes").is_none());
    }

    #[test]
    fn licences_as_expressions_or_names() {
        let l = list();
        let of = |c: &Value| c.get("licenses").map(|x| (x.arr()[0].s("expression").to_string(), x.arr()[0].get("license").map(|n| n.s("name").to_string())));
        assert_eq!(of(l.get("metadata").and_then(|m| m.get("component")).unwrap()), Some((String::new(), Some("LICENSE \"own\"".into()))));
        let parts = l.get("components").unwrap().arr();
        assert_eq!(of(&parts[0]), Some(("MIT OR Apache-2.0".into(), None)));
        assert_eq!(of(&parts[2]), None);
    }

    #[test]
    fn only_spdx_is_an_expression() {
        let is = |s: &str| is_expression(s, common);
        for yes in ["MIT", "MIT OR Apache-2.0", "(MIT OR Apache-2.0) AND Unicode-3.0", "Apache-2.0 WITH LLVM-exception", "LicenseRef-Own", "GPL-2.0-only+"] {
            assert!(is(yes), "{yes}");
        }
        for no in ["", "BSD", "GPL v2", "Public Domain", "MIT OR", "OR MIT", "MIT Apache-2.0", "(MIT", "MIT)", "()", "MIT (OR ISC)", "MIT WITH Apache-2.0", "LLVM-exception",
                   "(MIT OR ISC) WITH LLVM-exception", "MIT WITH LLVM-exception WITH LLVM-exception", "LicenseRef-", "LicenseRef-Own!"] {
            assert!(!is(no), "{no}");
        }
        assert!(COMMON.is_sorted());
    }

    #[test]
    fn a_checksum_belongs_to_its_source() {
        // a 1.0.0 from crates.io (which cargo metadata may name by its sparse index), from another registry and from git
        let block = |source: &str, sum: &str| format!("[[package]]\nname = \"a\"\nversion = \"1.0.0\"\nsource = \"{source}\"\n{sum}\n");
        let (own, git) = ("registry+https://crates.example.org/index", "git+https://example.org/a#0123abc");
        let sums = checksums(&[block(CRATES_IO[0], "checksum = \"aa\""), block(own, "checksum = \"bb\""), block(git, "")].concat());
        let meta = json::parse(&format!("[{}]", [CRATES_IO[1], own, git].map(|s| format!("{{\"id\":\"{s}\",\"name\":\"a\",\"version\":\"1.0.0\",\"source\":\"{s}\"}}")).join(","))).unwrap();
        let packages: HashMap<&str, &Value> = meta.arr().iter().map(|p| (p.s("id"), p)).collect();
        let l = json::parse(&cyclonedx("", "t", &packages.keys().copied().collect(), &packages, &HashMap::new(), &sums)).unwrap();
        let mut got: Vec<(String, String)> = l.get("components").unwrap().arr().iter()
            .map(|c| (c.s("purl").to_string(), c.get("hashes").map(|h| h.arr()[0].s("content").to_string()).unwrap_or_default())).collect();
        got.sort();
        assert_eq!(got.iter().map(|g| (g.0.contains("repository_url"), g.0.contains("vcs_url"), g.1.as_str())).collect::<Vec<_>>(),
                   [(false, false, "aa"), (true, false, "bb"), (false, true, "")]);
    }

    #[test]
    fn who_uses_whom() {
        let l = list();
        let on = |r: &str| l.get("dependencies").unwrap().arr().iter().find(|d| d.s("ref") == r)
            .map(|d| d.get("dependsOn").unwrap().arr().iter().filter_map(Value::str).map(str::to_string).collect::<Vec<_>>());
        assert_eq!(on("app@1.2.3").unwrap(), ["pkg:cargo/a@0.1.0", "pkg:cargo/b@2.0.0%2Bx?vcs_url=git%2Bhttps%3A%2F%2Fexample.org%2Fb%400123abc"]);
        assert_eq!(on("pkg:cargo/a@0.1.0").unwrap().len(), 1);
        assert_eq!(on("pkg:cargo/c@3.0.0?repository_url=https%3A%2F%2Fcrates.example.org%2Findex").unwrap().len(), 0);
        assert_eq!(l.get("dependencies").unwrap().arr().len(), 4);
    }
}
