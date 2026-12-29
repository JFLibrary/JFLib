// tasks -- Aufgaben: what can be built, tested and run in the open folder, the running one, what it says
//
//   detect(ws, active) -> Vec<Task>    the folder's .jfcode/tasks.json, then what the files around the active one tell:
//                                      Cargo.toml (check, build, run, test, clippy), build_rs.py (JFLib's own repository:
//                                      build and test the app of the file), BUILD.bazel (Rattle: build with proofs, check
//                                      only what changed), a UI script (.uis) with the app it tests, Python, jfs --test
//   Runner::start / poll / stop        one task at a time; its output, the errors in it
//   Matcher                            "error[E0308]: .." and " --> file:line:col" of rustc and Rattle, "file:line:col:
//                                      error: .." of gcc, clang and jfs, "FAIL line 4: .." of a UI script

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use formats::json::Value;
use ui::i18n::{t, tf};
use ui::*;

use crate::proc::{Lines, Proc};
use crate::rpc;
use crate::util;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Check,
    Build,
    Run,
    Test,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub name: String,
    pub program: String,
    pub args: Vec<String>,
    pub cwd: String,
    pub group: Group,
}

impl Task {
    fn new(name: &str, program: &str, args: &[&str], cwd: &str, group: Group) -> Task {
        Task { name: String::from(name), program: String::from(program), args: args.iter().map(|a| String::from(*a)).collect(), cwd: String::from(cwd), group }
    }

    pub fn line(&self) -> String {
        core::iter::once(&self.program).chain(&self.args).map(|a| crate::term::quote(a)).collect::<Vec<String>>().join(" ")
    }
}

/// the nearest folder from `from` up to the root that holds the file `name`
pub fn above(root: &str, from: &str, name: &str) -> Option<String> {
    let mut d = String::from(from);
    loop {
        if plat::file_exists(&util::join(&d, name)) == 1 {
            return Some(d);
        }
        if d.is_empty() || d == "/" || d == root || !util::below(root, &d) {
            return None;
        }
        d = String::from(util::parent(&d));
    }
}

/// name = "x" of [package]
pub fn package_name(toml: &str) -> Option<String> {
    let mut on = false;
    for l in toml.lines() {
        let l = l.trim();
        if l.starts_with('[') {
            on = l == "[package]";
        } else if on
            && let Some((k, v)) = l.split_once('=')
            && k.trim() == "name"
        {
            // a string of TOML: "x" or 'x', a comment may follow
            let q = v.trim_start().chars().next().filter(|c| matches!(c, '"' | '\''))?;
            return Some(String::from(v.trim_start()[1..].split(q).next()?));
        }
    }
    None
}

/// the folder of the workspace a package in d belongs to: the nearest Cargo.toml with a [workspace] from d up to the
/// root, as cargo looks for it; d without one
pub fn workspace(root: &str, d: &str) -> String {
    let mut at = d;
    loop {
        if read(&util::join(at, "Cargo.toml")).is_some_and(|t| t.lines().any(|l| l.split('#').next().unwrap_or("").trim() == "[workspace]")) {
            return String::from(at);
        }
        if at.len() <= root.len() || at == "/" || at.is_empty() {
            return String::from(d);
        }
        at = util::parent(at);
    }
}

fn read(p: &str) -> Option<String> {
    String::from_utf8(plat::read_file(p)?).ok()
}

pub fn python() -> &'static str {
    if cfg!(windows) { "python" } else { "python3" }
}

/// ${file} .. in the entries of tasks.json and launch.json
pub fn expand(s: &str, root: &str, file: &str) -> String {
    let name = util::file_name(file);
    let base = name.rsplit_once('.').map_or(name, |x| x.0);
    s.replace("${workspaceFolder}", root).replace("${fileDirname}", util::parent(file)).replace("${fileBasenameNoExtension}", base).replace("${fileBasename}", name).replace("${file}", file)
}

pub fn strings(v: &Value, k: &str, root: &str, file: &str) -> Vec<String> {
    rpc::list(v, k).iter().filter_map(Value::as_str).map(|a| expand(a, root, file)).collect()
}

/// a folder or file an entry names: below the root unless it says where
pub fn under(root: &str, p: &str) -> String {
    if p.is_empty() {
        String::from(root)
    } else if p.starts_with(['/', '\\']) || p.contains(':') {
        String::from(p)
    } else {
        util::join(root, p)
    }
}

/// JSON with comments and commas before a bracket (as editors write their settings)
pub fn jsonc(t: &str) -> Option<Value> {
    let b = t.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let (mut i, mut quote) = (0, false);
    while i < b.len() {
        let c = b[i];
        if quote {
            out.push(c);
            if c == b'\\' && i + 1 < b.len() {
                i += 1;
                out.push(b[i]);
            }
            quote = c != b'"';
        } else if b[i..].starts_with(b"//") {
            i += b[i..].iter().position(|c| *c == b'\n').unwrap_or(b.len() - i);
            continue;
        } else if b[i..].starts_with(b"/*") {
            i += b[i..].windows(2).skip(2).position(|w| w == b"*/").map_or(b.len() - i, |p| p + 4);
            continue;
        } else {
            quote = c == b'"';
            if matches!(c, b']' | b'}') {
                let end = out.iter().rposition(|c| !c.is_ascii_whitespace());
                if let Some(e) = end.filter(|e| out[*e] == b',') {
                    out.remove(e);
                }
            }
            out.push(c);
        }
        i += 1;
    }
    rpc::parse(&out)
}

pub fn detect(root: &str, file: &str) -> Vec<Task> {
    let mut v = Vec::new();
    let here = if file.is_empty() { root } else { util::parent(file) };
    // the folder's own tasks
    if let Some(j) = read(&util::join(root, ".jfcode/tasks.json")).and_then(|t| jsonc(&t)) {
        let l = if j.as_array().is_some() { j.as_array().unwrap_or(&[]) } else { rpc::list(&j, "tasks") };
        for e in l {
            let name = if rpc::text(e, "name").is_empty() { rpc::text(e, "label") } else { rpc::text(e, "name") };
            let program = if rpc::text(e, "program").is_empty() { rpc::text(e, "command") } else { rpc::text(e, "program") };
            if name.is_empty() || program.is_empty() {
                continue;
            }
            v.push(Task {
                name: String::from(name),
                program: expand(program, root, file),
                args: strings(e, "args", root, file),
                cwd: under(root, &expand(rpc::text(e, "cwd"), root, file)),
                group: match rpc::text(e, "group") {
                    "check" => Group::Check,
                    "run" => Group::Run,
                    "test" => Group::Test,
                    _ => Group::Build,
                },
            });
        }
    }
    let ext = util::ext(file);
    // JFLib's repository: its own build tool knows the apps
    let jflib = plat::file_exists(&util::join(root, "build_rs.py")) == 1;
    let app = util::rel(root, file).strip_prefix("apps/").and_then(|r| r.split('/').next()).filter(|a| util::rel(root, file) != format!("apps/{a}")).map(String::from);
    if jflib && let Some(a) = &app {
        v.push(Task::new(&tf("JFLib: {} bauen", &[a]), python(), &["build_rs.py", "app", a, "--target", host()], root, Group::Build));
        v.push(Task::new(&tf("JFLib: {} testen", &[a]), python(), &["build_rs.py", "test", a, "--target", host()], root, Group::Test));
        v.push(Task::new(&tf("JFLib: {} starten", &[a]), python(), &["build_rs.py", "run", a, "--target", host()], root, Group::Run));
    }
    if ext == "uis" {
        for exe in uis_apps(root, file, app.as_deref()) {
            v.insert(0, Task::new(&tf("UI-Skript mit {} ausführen", &[util::file_name(&exe)]), &exe, &["--script", file], uis_cwd(root, file, jflib), Group::Test));
        }
    }
    if let Some(d) = above(root, here, "Cargo.toml") {
        let toml = read(&util::join(&d, "Cargo.toml")).unwrap_or_default();
        let pkg = package_name(&toml);
        let what = pkg.clone().unwrap_or_else(|| String::from(t("Arbeitsbereich")));
        let sel: Vec<&str> = match &pkg {
            Some(p) => alloc::vec!["-p", p],
            None => alloc::vec!["--workspace"],
        };
        let mut add = |name: &str, cmd: &str, g: Group, sel: &[&str]| {
            let mut a = alloc::vec![cmd];
            a.extend_from_slice(sel);
            v.push(Task::new(&format!("cargo {name}: {what}"), "cargo", &a, &d, g));
        };
        add("check", "check", Group::Check, &sel);
        add("build", "build", Group::Build, &sel);
        if pkg.is_some() {
            add("run", "run", Group::Run, &sel);
        }
        add("test", "test", Group::Test, &sel);
        add("clippy", "clippy", Group::Check, &sel);
    }
    if let Some(d) = above(root, here, "BUILD.bazel").or_else(|| above(root, here, "BUILD")) {
        let build = read(&util::join(&d, "BUILD.bazel")).or_else(|| read(&util::join(&d, "BUILD"))).unwrap_or_default();
        let module = above(root, &d, "MODULE.bazel").unwrap_or_else(|| String::from(root));
        for (rule, name) in bazel_targets(&build) {
            let l = format!("//{}:{}", if d == module { "" } else { util::rel(&module, &d) }, name);
            if rule.starts_with("rattle_") {
                v.push(Task::new(&tf("Rattle: {} mit Beweisen bauen", &[&name]), "bazel", &["build", &l], &module, Group::Build));
                v.push(Task::new(&tf("Rattle: {} – nur Geändertes prüfen", &[&name]), "bazel", &["run", &format!("{l}.dev")], &module, Group::Check));
                if rule == "rattle_binary" {
                    v.push(Task::new(&tf("Rattle: {} ausführen", &[&name]), "bazel", &["run", &l], &module, Group::Run));
                }
            } else {
                v.push(Task::new(&format!("bazel build {l}"), "bazel", &["build", &l], &module, Group::Build));
            }
        }
    }
    if ext == "py" {
        v.push(Task::new(&tf("{} ausführen", &[util::file_name(file)]), python(), &[file], here, Group::Run));
    }
    if ext == "jfs" && plat::process::find("jfs").is_some() {
        v.push(Task::new(&tf("jfs --test {}", &[util::file_name(file)]), "jfs", &["--test", file], here, Group::Test));
    }
    v
}

pub fn host() -> &'static str {
    if cfg!(windows) { "win" } else if cfg!(target_os = "macos") { "mac" } else { "linux" }
}

/// the programs a UI script may belong to: the app of its folder, as build_rs.py or Cargo built it
fn uis_apps(root: &str, file: &str, app: Option<&str>) -> Vec<String> {
    let exe = if cfg!(windows) { ".exe" } else { "" };
    let mut names: Vec<(String, String)> = Vec::new();
    if let Some(a) = app {
        names.push((String::from(root), format!("build/{}/{a}{exe}", host())));
        names.push((String::from(root), format!("target/debug/{a}{exe}")));
    }
    if let Some(d) = above(root, util::parent(file), "Cargo.toml")
        && let Some(p) = read(&util::join(&d, "Cargo.toml")).and_then(|t| package_name(&t))
    {
        // (the packages of a workspace share its target)
        names.push((workspace(root, &d), format!("target/debug/{p}{exe}")));
        names.push((d, format!("target/debug/{p}{exe}")));
    }
    names.into_iter().map(|(d, n)| util::join(&d, &n)).find(|p| plat::file_exists(p) == 1).into_iter().collect()
}

fn uis_cwd<'a>(root: &'a str, file: &'a str, jflib: bool) -> &'a str {
    if jflib { root } else { util::parent(util::parent(file)) }
}

/// (rule, name) of a Bazel file's targets
pub fn bazel_targets(t: &str) -> Vec<(String, String)> {
    let mut v = Vec::new();
    let mut rule = String::new();
    for l in t.lines() {
        if let Some(r) = l.strip_suffix('(').filter(|r| !r.is_empty() && r.chars().all(util::is_word)) {
            rule = String::from(r);
        } else if let Some((a, b)) = l.split_once('(')
            && !a.is_empty()
            && a.chars().all(util::is_word)
            && a != "load"
            && let Some(n) = b.split("name = \"").nth(1)
        {
            v.push((String::from(a), String::from(n.split('"').next().unwrap_or(""))));
            rule.clear();
        }
        if let Some(n) = l.trim_start().strip_prefix("name = \"")
            && !rule.is_empty()
            && rule != "load"
        {
            v.push((core::mem::take(&mut rule), String::from(n.split('"').next().unwrap_or(""))));
        }
    }
    v
}

// ---------------------------------------------------------------- the errors in an output

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub path: String,
    pub diag: Diag,
}

#[derive(Default)]
pub struct Matcher {
    cwd: String,
    /// (a UI script's failures name only its lines)
    script: String,
    head: Option<(u8, String)>,
}

impl Matcher {
    pub fn new(task: &Task) -> Matcher {
        let script = task.args.iter().position(|a| a == "--script").and_then(|i| task.args.get(i + 1)).cloned().unwrap_or_default();
        Matcher { cwd: task.cwd.clone(), script, head: None }
    }

    fn file(&self, p: &str) -> String {
        file_from(&self.cwd, p)
    }

    pub fn line(&mut self, l: &str) -> Option<Problem> {
        let tl = l.trim_start();
        if let Some(at) = tl.strip_prefix("--> ") {
            let (sev, msg) = self.head.take()?;
            let (p, line, col) = place(at)?;
            return Some(Problem { path: self.file(p), diag: Diag::new(line, col, col + 1, sev, &msg) });
        }
        if tl.len() == l.len() {
            for (w, sev) in [("error", DIAG_ERROR), ("warning", DIAG_WARNING)] {
                if let Some(r) = l.strip_prefix(w)
                    && (r.starts_with(':') || r.starts_with('['))
                    && let Some((code, m)) = r.split_once(": ")
                {
                    self.head = Some((sev, format!("{}{}", m, if code.len() > 2 { format!(" {code}") } else { String::new() })));
                    return None;
                }
            }
        }
        if !self.script.is_empty()
            && let Some(r) = l.strip_prefix("FAIL line ")
        {
            let (n, m) = r.split_once(": ")?;
            return Some(Problem { path: self.script.clone(), diag: Diag::new(n.parse().ok()?, 1, 200, DIAG_ERROR, m) });
        }
        // file:line:col: error: text
        for (w, sev) in [(": error: ", DIAG_ERROR), (": fatal error: ", DIAG_ERROR), (": warning: ", DIAG_WARNING), (": Fehler: ", DIAG_ERROR), (": Warnung: ", DIAG_WARNING)] {
            if let Some((at, m)) = l.split_once(w)
                && let Some((p, line, col)) = place(at)
            {
                return Some(Problem { path: self.file(p), diag: Diag::new(line, col, col + 1, sev, m) });
            }
        }
        None
    }
}

/// the file a compiler names: from the folder it ran in, or from one above (a workspace's root)
pub fn file_from(cwd: &str, p: &str) -> String {
    let p = p.replace('\\', "/");
    if p.starts_with('/') || p.contains(":/") {
        return util::clean(&p);
    }
    let mut d = cwd;
    for _ in 0..6 {
        let f = util::clean(&util::join(d, &p));
        if plat::file_exists(&f) == 1 {
            return f;
        }
        if d.is_empty() || d == "/" {
            break;
        }
        d = util::parent(d);
    }
    util::clean(&util::join(cwd, &p))
}

/// "a/b.rs:3:5" -> (a/b.rs, 3, 5)
pub fn place(s: &str) -> Option<(&str, usize, usize)> {
    let mut it = s.trim_end().rsplitn(3, ':');
    let c = it.next()?;
    let l = it.next()?;
    let p = it.next()?;
    Some((p, l.trim().parse().ok()?, c.trim().parse().ok()?))
}

// ---------------------------------------------------------------- the running task

#[derive(Default)]
pub struct Runner {
    pub task: Option<Task>,
    proc: Option<Proc>,
    /// standard output and errors: a line of one may stand open while the other writes
    lines: [Lines; 2],
    matcher: Matcher,
    pub problems: Vec<Problem>,
    start: u64,
    /// cargo writes JSON lines on its standard output; what came of the next one
    json: bool,
    raw: Vec<u8>,
    /// the exit code of the last one
    pub code: Option<i32>,
}

impl Runner {
    pub fn running(&self) -> bool {
        self.proc.is_some()
    }

    pub fn start(&mut self, task: Task, out: &mut TermState) -> bool {
        self.stop(out);
        out.clear();
        out.write_str(&format!("\u{1b}[1m❯ {}\u{1b}[0m\n", task.line()));
        self.problems.clear();
        self.matcher = Matcher::new(&task);
        self.lines = Default::default();
        self.code = None;
        self.start = plat::time_us();
        self.json = task.args.iter().any(|a| a.starts_with("--message-format=json"));
        self.raw.clear();
        let args: Vec<&str> = task.args.iter().map(|a| a.as_str()).collect();
        let r = Proc::start(&task.program, &args, &task.cwd, &[("CARGO_TERM_COLOR", Some("always")), ("CARGO_TERM_PROGRESS_WHEN", Some("never")), ("PYTHONUNBUFFERED", Some("1"))]);
        self.task = Some(task);
        match r {
            Ok(mut p) => {
                // nobody types into the output: a task that reads gets the end, not a wait
                p.close();
                self.proc = Some(p);
                true
            }
            Err(e) => {
                out.write_str(&format!("\u{1b}[31m{e}\u{1b}[0m\n"));
                self.code = Some(-1);
                false
            }
        }
    }

    pub fn stop(&mut self, out: &mut TermState) {
        if let Some(mut p) = self.proc.take() {
            p.kill();
            out.write_str(&format!("\n\u{1b}[33m{}\u{1b}[0m\n", t("Abgebrochen")));
            self.code = Some(130);
        }
    }

    /// Some(exit code) when it has just ended
    pub fn poll(&mut self, out: &mut TermState) -> (bool, Option<i32>) {
        self.poll_with(out, |_| false)
    }

    /// take: lines of the standard output that are for the app alone (cargo's JSON)
    pub fn poll_with(&mut self, out: &mut TermState, mut take: impl FnMut(&str) -> bool) -> (bool, Option<i32>) {
        let Some(p) = &mut self.proc else { return (false, None) };
        let (mut o, mut e) = (Vec::new(), Vec::new());
        let any = p.poll(&mut o, &mut e);
        let done = p.done();
        if self.json {
            self.raw.extend_from_slice(&o);
            o.clear();
            loop {
                let end = self.raw.iter().position(|c| *c == b'\n').map(|i| i + 1);
                // (the last line may have no end)
                let Some(i) = end.or((done.is_some() && !self.raw.is_empty()).then_some(self.raw.len())) else { break };
                let l: Vec<u8> = self.raw.drain(..i).collect();
                if !take(String::from_utf8_lossy(&l).trim_end()) {
                    o.extend_from_slice(&l);
                }
            }
        }
        for (b, lines) in [&o, &e].into_iter().zip(&mut self.lines) {
            if !b.is_empty() {
                out.write(b);
                let (m, pr) = (&mut self.matcher, &mut self.problems);
                lines.feed(b, |l| {
                    if let Some(x) = m.line(l)
                        && !pr.contains(&x)
                    {
                        pr.push(x);
                    }
                });
            }
        }
        if let Some(c) = done {
            let (m, pr) = (&mut self.matcher, &mut self.problems);
            for l in &mut self.lines {
                l.end(|l| pr.extend(m.line(l)));
            }
            self.proc = None;
            self.code = Some(c);
            let s = (plat::time_us() - self.start) / 100_000;
            let time = format!("{},{} s", s / 10, s % 10);
            let (col, m) = if c == 0 { (32, tf("Fertig in {}", &[&time])) } else { (31, tf("Beendet mit Code {} nach {}", &[&format!("{c}"), &time])) };
            out.write_str(&format!("\n\u{1b}[{col}m{m}\u{1b}[0m\n"));
        }
        (any || done.is_some(), done)
    }
}
