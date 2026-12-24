// PERMISSIONS, PACKAGE, assets/ and res/app.ico of the app, and the linker arguments (lib/jflib_build); then, (GAME2 before
// wave 5, S33) the marks of the stages of a bake: what their results depend on in this program, so that the bake's cache
// (README, "Der Vorrat") knows whether a program built anew can give other ones.
//
// A stage's mark is a hash over every source file its code can reach: from its own file (ROOTS) over the modules it names
// (crate::NAME) to theirs, and over the crates those files name to the crates these depend on (Cargo.toml), each crate with all
// its files, or the few named in PARTS where a crate holds much besides; a crate from elsewhere (JFScript, harfrust) by its entry in
// Cargo.lock (commit or checksum); the compiler's version.  It does not matter what changed there, a comment changes the mark too: a mark may only be new too often, never too
// seldom.  Left out, with the reason: OHNE (crates that carry bytes or draw, and compute nothing of a result).
//
// src/kennung.rs hands the marks out (modeltool --stufen-kennung), `modeltool --test vorrat` looks at the lists.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// a stage and the file its code starts in
const ROOTS: [(&str, &[&str]); 7] = [
    // a script's run: geometry from a description (geo.rs)
    ("SKRIPT", &["geo.rs"]),
    // a generated texture as a file (geotex.rs)
    ("TEXTUR", &["geotex.rs"]),
    // geometry into a cell (zellstufe.rs)
    ("ZELLE", &["zellstufe.rs"]),
    // geometry into a block's far stand-in (fern.rs), into its collision (kollision.rs)
    ("FERN", &["fern.rs"]),
    ("KOLL", &["kollision.rs"]),
    // a model's pictures as textures (glbbilder.rs)
    ("BILDER", &["glbbilder.rs"]),
    // a script's model as a .glb with its textures (main.rs build: run.rs, then export_rich.rs or export.rs)
    ("GLB", &["run.rs", "export_rich.rs", "export.rs", "json.rs"]),
];

/// (stage, crate, files): a crate of which a stage uses a few files only, and these name nothing else of their crate that computes
/// (looked at by hand: no other file of the crate adds to their types)
const CELLS: &[&str] = &["src/cellfile.rs", "src/cellfile/compact.rs", "src/cellfile/levels.rs", "src/cellgrid.rs"];
const PARTS: [(&str, &str, &[&str]); 18] = [
    // the cells' files and their numbers; the rest of lib/game is the running game
    ("ZELLE", "game", CELLS),
    // a document's types and its instances; nothing is read or written
    ("ZELLE", "gltf", &["lib.rs", "rig.rs"]),
    // the levels of a texture, its file; the rest of render3d draws
    ("ZELLE", "render3d", &["texture.rs", "ktx2.rs", "math.rs"]),
    ("FERN", "game", CELLS),
    ("FERN", "gltf", &["lib.rs", "rig.rs"]),
    ("FERN", "render3d", &["texture.rs", "ktx2.rs", "math.rs"]),
    ("KOLL", "game", CELLS),
    // the parts of a model made elsewhere, in the same files (vorlage.rs: geom.parts and the pictures beside them)
    ("SKRIPT", "game", CELLS),
    ("TEXTUR", "game", CELLS),
    ("BILDER", "game", CELLS),
    ("GLB", "game", CELLS),
    // (the bodies of a cell's collision are left out there; the root of a colour's mean is math.rs)
    ("SKRIPT", "physics", &["src/math.rs"]),
    ("TEXTUR", "physics", &["src/math.rs"]),
    ("BILDER", "physics", &["src/math.rs"]),
    ("GLB", "physics", &["src/math.rs"]),
    ("KOLL", "gltf", &["lib.rs", "rig.rs"]),
    ("TEXTUR", "render3d", &["texture.rs", "ktx2.rs", "math.rs"]),
    ("BILDER", "render3d", &["texture.rs", "ktx2.rs", "math.rs"]),
];

/// (stage, crate): crates left out.  plat (files, the clock, threads) and crypto (hashes of results) compute nothing of a result;
/// anim turns the bones of a figure, and a .geo file has no figure (geo.rs leaves its parts out), a texture's one box none either;
/// gpu and shader take a texture onto a device, which nothing here has
const OHNE: [(&str, &str); 13] = [("", "plat"), ("", "crypto"), ("SKRIPT", "anim"), ("TEXTUR", "anim"), ("TEXTUR", "gpu"), ("TEXTUR", "shader"), ("ZELLE", "gpu"), ("ZELLE", "shader"), ("FERN", "gpu"), ("FERN", "shader"), ("BILDER", "gpu"), ("BILDER", "shader"), ("BILDER", "anim")];

/// names of main.rs the modules may use (the console, the version): nothing of a result either
const MAIN: [&str; 3] = ["out", "err", "APP_VERSION"];

/// two FNV-1a hashes of 64 bits
struct Hash(u64, u64);

impl Hash {
    fn eat(&mut self, b: &[u8]) {
        for &x in b.iter().chain(&[0xff]) {
            self.0 = (self.0 ^ x as u64).wrapping_mul(0x0000_0100_0000_01b3);
            self.1 = (self.1 ^ x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
        }
    }
}

fn text(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_default().replace("\r\n", "\n")
}

/// a source without its comment lines
fn code(t: &str) -> String {
    t.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n")
}

fn ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// the names that follow `crate::` in a source, those of `crate::{a, b::c}` too
fn crate_names(t: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = t;
    while let Some(i) = rest.find("crate::") {
        rest = &rest[i + 7..];
        if let Some(group) = rest.strip_prefix('{') {
            let mut depth = 0;
            let mut name = String::new();
            let mut path = false;
            for c in group.chars() {
                match c {
                    '{' => depth += 1,
                    '}' if depth > 0 => depth -= 1,
                    ',' | '}' if depth == 0 => {
                        out.insert(core::mem::take(&mut name));
                        path = false;
                        if c == '}' {
                            break;
                        }
                    }
                    ':' if depth == 0 => path = true,
                    c if ident(c) && depth == 0 && !path => name.push(c),
                    _ => {}
                }
            }
        } else {
            out.insert(rest.chars().take_while(|c| ident(*c)).collect());
        }
    }
    out.remove("");
    out
}

/// whether a source names a crate: NAME:: or `use NAME`
fn names_crate(t: &str, name: &str) -> bool {
    let mut rest = t;
    let mut before = ' ';
    while let Some(i) = rest.find(name) {
        let b = rest[..i].chars().next_back().unwrap_or(before);
        let after = &rest[i + name.len()..];
        if !ident(b) && b != ':' && b != '.' && (after.starts_with("::") || after.starts_with(';') && rest[..i].ends_with("use ")) {
            return true;
        }
        before = name.chars().next_back().unwrap_or(' ');
        rest = after;
    }
    false
}

/// the names under [dependencies] and [target.*.dependencies] of a Cargo.toml
fn dependencies(toml: &str) -> Vec<String> {
    let mut on = false;
    let mut out = Vec::new();
    for l in toml.lines() {
        let l = l.trim();
        if l.starts_with('[') {
            on = l == "[dependencies]" || (l.starts_with("[target.") && l.ends_with(".dependencies]"));
        } else if on && !l.starts_with('#') {
            if let Some((n, _)) = l.split_once(['.', '=', ' ']) {
                out.push(n.to_string());
            }
        }
    }
    out
}

/// every file of a crate that goes into it (no tests, no texts about it), sorted
fn crate_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut open = vec![dir.to_path_buf()];
    while let Some(d) = open.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let (p, n) = (e.path(), e.file_name().to_string_lossy().to_string());
            if p.is_dir() {
                if !matches!(n.as_str(), "tests" | "examples" | "benches" | "target") {
                    open.push(p);
                }
            } else if !(n.ends_with(".md") || n.starts_with("LICENSE") || n == "tests.rs") {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

/// a package's entry in Cargo.lock, and the names of the packages it depends on
fn lock_entry(lock: &str, name: &str) -> Option<(String, Vec<String>)> {
    let e = lock.split("\n\n").find(|e| e.contains(&format!("\nname = \"{name}\"\n")))?;
    let deps = e.split("dependencies = [").nth(1).unwrap_or("").lines().filter_map(|l| l.trim().strip_prefix('"')).map(|l| l.split(['"', ' ']).next().unwrap_or("").to_string()).collect();
    Some((e.to_string(), deps))
}

fn main() {
    jflib_build::app();
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = here.parent().unwrap().parent().unwrap().to_path_buf();
    let src = here.join("src");
    let workspace = text(&root.join("Cargo.toml"));
    let lock = text(&root.join("Cargo.lock"));
    // the crates of the workspace: their name in the sources -> their folder
    let mut dirs: BTreeMap<String, PathBuf> = BTreeMap::new();
    // (and by their package's name, as Cargo.lock has them)
    let mut packages: BTreeMap<String, String> = BTreeMap::new();
    for l in workspace.split("[workspace.dependencies]").nth(1).and_then(|t| t.split("\n[").next()).unwrap_or("").lines() {
        if let (Some((n, rest)), true) = (l.split_once(" = {"), l.contains("path = \"")) {
            if let Some(p) = rest.split("path = \"").nth(1).and_then(|x| x.split('"').next()) {
                dirs.insert(n.trim().to_string(), root.join(p));
                let package = rest.split("package = \"").nth(1).and_then(|x| x.split('"').next()).unwrap_or(n.trim());
                packages.insert(package.to_string(), n.trim().to_string());
            }
        }
    }
    let modules: BTreeSet<String> = std::fs::read_dir(&src).unwrap().flatten().filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".rs").map(String::from)).collect();
    let own = dependencies(&text(&here.join("Cargo.toml")));
    let rustc = std::process::Command::new(std::env::var("RUSTC").unwrap()).arg("-V").output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let mut watch: BTreeSet<PathBuf> = BTreeSet::from([root.join("Cargo.toml"), root.join("Cargo.lock"), here.join("Cargo.toml"), src.clone()]);
    for (stage, roots) in ROOTS {
        // ---- the modules of this program
        let mut files: BTreeSet<PathBuf> = BTreeSet::new();
        let mut open: Vec<PathBuf> = roots.iter().map(|r| src.join(r)).collect();
        let mut crates: Vec<String> = Vec::new();
        while let Some(f) = open.pop() {
            if !files.insert(f.clone()) {
                continue;
            }
            let t = code(&text(&f));
            assert!(!t.is_empty(), "{stage}: {} is missing", f.display());
            for n in crate_names(&t) {
                if modules.contains(&n) && n != "main" {
                    open.push(src.join(format!("{n}.rs")));
                    // (a module's own folder: host/)
                    open.extend(crate_files(&src.join(&n)));
                } else {
                    assert!(MAIN.contains(&n.as_str()), "{stage}: {} names crate::{n}, a thing of main.rs: say in build.rs (MAIN) that no result depends on it, or move it to a module", f.display());
                }
            }
            for c in own.iter().filter(|c| names_crate(&t, c)) {
                if !crates.contains(c) {
                    crates.push(c.clone());
                }
            }
        }
        let modules_used: Vec<String> = files.iter().map(|f| f.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/")).collect();
        // ---- the crates, and the crates they depend on
        let mut k = 0;
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut foreign: BTreeSet<String> = BTreeSet::new();
        while k < crates.len() {
            let c = crates[k].clone();
            k += 1;
            if OHNE.iter().any(|(s, n)| (s.is_empty() || *s == stage) && *n == c) || !seen.insert(c.clone()) {
                continue;
            }
            let Some(dir) = dirs.get(&c) else {
                // (from elsewhere: its commit or checksum is in Cargo.lock; what it uses in turn, of this workspace or not)
                let name = if c == "script" { "jfscript" } else { c.as_str() };
                let (e, deps) = lock_entry(&lock, name).or_else(|| lock_entry(&lock, &name.replace('_', "-"))).unwrap_or_else(|| panic!("{stage}: the crate {c} is neither in the workspace's Cargo.toml nor in Cargo.lock"));
                foreign.insert(e);
                crates.extend(deps.into_iter().map(|d| packages.get(&d).cloned().unwrap_or(d)));
                continue;
            };
            let deps = dependencies(&text(&dir.join("Cargo.toml")));
            match PARTS.iter().find(|p| p.0 == stage && p.1 == c) {
                Some((_, _, part)) => {
                    for f in *part {
                        let p = dir.join(f);
                        let t = code(&text(&p));
                        assert!(!t.is_empty(), "{stage}: {} is missing", p.display());
                        crates.extend(deps.iter().filter(|d| names_crate(&t, d)).cloned());
                        files.insert(p);
                    }
                }
                None => {
                    files.extend(crate_files(dir));
                    watch.insert(dir.clone());
                    crates.extend(deps);
                }
            }
        }
        // ---- the mark
        let mut h = Hash(0xcbf2_9ce4_8422_2325, 0x6c62_272e_07bb_0142);
        h.eat(b"stufen 1");
        h.eat(rustc.as_bytes());
        for e in &foreign {
            h.eat(e.as_bytes());
        }
        for f in &files {
            h.eat(f.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/").as_bytes());
            let b = std::fs::read(f).unwrap();
            // (line ends as LF: a checkout with CRLF gives the same mark)
            h.eat(&b.iter().copied().filter(|&x| x != b'\r').collect::<Vec<u8>>());
        }
        println!("cargo::rustc-env=MODELTOOL_STUFE_{stage}={:016x}{:016x}", h.0, h.1);
        println!("cargo::rustc-env=MODELTOOL_MODULE_{stage}={}", modules_used.join(" "));
        // (a crate of which only some files count: NAME:teil)
        let named = |c: &String| if PARTS.iter().any(|p| p.0 == stage && p.1 == c) { format!("{c}:teil") } else { c.clone() };
        println!("cargo::rustc-env=MODELTOOL_CRATES_{stage}={}", seen.iter().map(named).collect::<Vec<_>>().join(" "));
        watch.extend(files);
    }
    for f in watch {
        println!("cargo::rerun-if-changed={}", f.display());
    }
}
