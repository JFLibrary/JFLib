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

/// `](FILE.md)` and `](../apps/...)` -> links into the repository (`base` is the guide's folder in it);
/// `](#anchor)` and `](https://...)` stay
fn absolute_links(text: &str, base: &str) -> String {
    let mut out = String::with_capacity(text.len() + 4096);
    let mut rest = text;
    while let Some(at) = rest.find("](") {
        out.push_str(&rest[..at + 2]);
        rest = &rest[at + 2..];
        let relative = !(rest.starts_with('#') || rest.starts_with("http://") || rest.starts_with("https://") || rest.starts_with("mailto:"));
        if let Some(end) = rest.find(')').filter(|&end| relative && end > 0 && !rest[..end].contains(char::is_whitespace)) {
            out.push_str(REPO);
            out.push_str(&repo_path(base, &rest[..end]));
            rest = &rest[end..];
        }
    }
    out.push_str(rest);
    out
}

/// a relative link of a file in the repository's folder `base` -> its path from the repository's root;
/// the facade's copies in lib/jflib/docs lead to their originals in docs/
fn repo_path(base: &str, link: &str) -> String {
    let mut parts: Vec<&str> = base.split('/').collect();
    for part in link.split('/') {
        match part {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            part => parts.push(part),
        }
    }
    let mut path = parts.join("/");
    if link.ends_with('/') {
        path.push('/');
    }
    match path.strip_prefix("lib/jflib/docs/") {
        Some(name) => format!("docs/{name}"),
        None => path,
    }
}
