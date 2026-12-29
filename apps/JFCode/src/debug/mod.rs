// debug -- a debug session: what the window shows of it (state, calls, variables, watches, the console) and the two
// ways to run a program
//
//   jfs.rs   JFScript inside the app: its VM with script::debug (breakpoints, steps, frames, values)
//   dap.rs   other programs through a debug adapter: lldb-dap, codelldb or gdb (-i dap), whichever is installed
//
//   Debug::start(config, bps, text)   the session; poll(now) goes on with it
//   cont / pause / step / stop        the tool bar
//   select(i)                         another call: its variables
//   expand(id)                        the children of a value (they may come later)
//   eval(expr)                        the console's line; watches are asked again after every stop
//   news                              what the app has to do: show a place, say that it ended

pub mod dap;
pub mod jfs;

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use ui::i18n::{t, tf};
use ui::*;

use crate::tasks::{self, Group, Task};
use crate::{rpc, util};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum St {
    Off,
    Starting,
    Running,
    Paused,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Into,
    Over,
    Out,
}

/// a call on the stack; line from 1, 0: unknown
#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub line: usize,
}

/// a value: kids names its children (0: none)
#[derive(Clone, Debug, Default)]
pub struct Var {
    pub name: String,
    pub value: String,
    pub ty: String,
    pub kids: u64,
}

/// a breakpoint of a file; line from 0
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bp {
    pub line: usize,
    pub cond: String,
}

pub type Bps = BTreeMap<String, Vec<Bp>>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Jfs,
    Native,
}

/// what F5 starts
#[derive(Clone, Debug)]
pub struct Config {
    pub name: String,
    pub kind: Kind,
    /// "" for a build that tells its program (cargo)
    pub program: String,
    pub args: Vec<String>,
    pub cwd: String,
    /// runs first; its last executable is the program when none is named
    pub build: Option<Task>,
    pub stop_on_entry: bool,
}

pub enum News {
    /// the program stopped here: (path, line from 0)
    At(String, usize),
    Ended,
    /// an error at a place of a script: (path, line and column from 1, text)
    Error(String, usize, usize, String),
}

enum Run {
    Jfs(alloc::boxed::Box<jfs::Jfs>),
    Dap(alloc::boxed::Box<dap::Dap>),
}

/// a scope of the chosen call: its name and the id of its variables
#[derive(Clone, Debug)]
pub struct Scope {
    pub name: String,
    pub kids: u64,
}

/// what a backend fills for the window
pub struct View {
    pub st: St,
    pub frames: Vec<Frame>,
    pub frame: usize,
    pub scopes: Vec<Scope>,
    pub vars: BTreeMap<u64, Vec<Var>>,
    /// (expression, value or why not, its children)
    pub watches: Vec<(String, Var)>,
    pub console: TermState,
    pub reason: String,
    pub tree: TreeState,
    pub news: Vec<News>,
}

impl View {
    fn clear(&mut self) {
        self.frames.clear();
        self.scopes.clear();
        self.vars.clear();
        self.frame = 0;
        self.reason.clear();
    }

    pub fn say(&mut self, color: u32, s: &str) {
        self.console.write_str(&format!("\u{1b}[{color}m{s}\u{1b}[0m\n"));
    }
}

pub struct Debug {
    pub v: View,
    run: Option<Run>,
    pub config: Option<Config>,
    /// without breakpoints (Ctrl+F5)
    pub plain: bool,
}

impl Default for Debug {
    fn default() -> Debug {
        let mut console = TermState::new(20_000);
        console.set_prompt("\u{1b}[34m>\u{1b}[0m ");
        let v = View {
            st: St::Off,
            frames: Vec::new(),
            frame: 0,
            scopes: Vec::new(),
            vars: BTreeMap::new(),
            watches: Vec::new(),
            console,
            reason: String::new(),
            tree: TreeState::default(),
            news: Vec::new(),
        };
        Debug { v, run: None, config: None, plain: false }
    }
}

impl Debug {
    pub fn on(&self) -> bool {
        self.v.st != St::Off
    }

    /// text: the script as it stands in the editor
    pub fn start(&mut self, c: Config, bps: &Bps, text: Option<String>, now: u32, plain: bool) {
        self.stop();
        self.plain = plain;
        self.v.clear();
        self.v.console.clear();
        self.v.st = St::Starting;
        self.v.say(1, &tf("Startet: {}", &[&c.name]));
        let none = Bps::new();
        let bps = if plain { &none } else { bps };
        let r = match c.kind {
            Kind::Jfs => jfs::Jfs::start(&c, bps, text, now, &mut self.v).map(|r| Run::Jfs(alloc::boxed::Box::new(r))),
            Kind::Native => dap::Dap::start(&c, bps, plain).map(|r| Run::Dap(alloc::boxed::Box::new(r))),
        };
        self.config = Some(c);
        match r {
            Ok(r) => self.run = Some(r),
            Err(e) => {
                self.v.say(31, &e);
                self.v.st = St::Off;
                self.v.news.push(News::Ended);
            }
        }
    }

    /// a slice of the session -> whether the window changes
    pub fn poll(&mut self, now: u32) -> bool {
        let Some(r) = &mut self.run else { return false };
        let any = match r {
            Run::Jfs(j) => j.poll(&mut self.v, now),
            Run::Dap(d) => d.poll(&mut self.v),
        };
        if self.v.st == St::Off {
            self.run = None;
            self.v.clear();
            self.v.news.push(News::Ended);
            return true;
        }
        any
    }

    /// ms until the session wants the next poll
    pub fn pace(&self) -> u32 {
        match &self.run {
            None => u32::MAX,
            Some(Run::Jfs(j)) => j.pace(&self.v),
            Some(Run::Dap(_)) => {
                if self.v.st == St::Paused { 60 } else { 20 }
            }
        }
    }

    pub fn stop(&mut self) {
        if let Some(Run::Dap(mut d)) = self.run.take() {
            d.kill();
        }
        if self.v.st != St::Off {
            self.v.say(33, t("Beendet"));
            self.v.st = St::Off;
            self.v.clear();
            self.v.news.push(News::Ended);
        }
    }

    pub fn cont(&mut self) {
        if self.v.st != St::Paused {
            return;
        }
        self.v.clear();
        self.v.st = St::Running;
        match &mut self.run {
            Some(Run::Jfs(_)) | None => {}
            Some(Run::Dap(d)) => d.cont(),
        }
    }

    pub fn pause(&mut self) {
        match &mut self.run {
            Some(Run::Jfs(j)) => j.pause(),
            Some(Run::Dap(d)) => d.pause(),
            None => {}
        }
    }

    pub fn step(&mut self, s: Step) {
        if self.v.st != St::Paused {
            return;
        }
        self.v.clear();
        self.v.st = St::Running;
        match &mut self.run {
            Some(Run::Jfs(j)) => j.step(s),
            Some(Run::Dap(d)) => d.step(s),
            None => {}
        }
    }

    /// the breakpoints of a file changed while the program runs
    pub fn set_bps(&mut self, path: &str, bps: &[Bp]) {
        if self.plain {
            return;
        }
        match &mut self.run {
            Some(Run::Jfs(j)) => j.set_bps(path, bps, &mut self.v),
            Some(Run::Dap(d)) => d.set_bps(path, bps),
            None => {}
        }
    }

    pub fn select(&mut self, i: usize) {
        if i >= self.v.frames.len() || self.v.st != St::Paused {
            return;
        }
        self.v.frame = i;
        self.v.scopes.clear();
        self.v.vars.clear();
        match &mut self.run {
            Some(Run::Jfs(j)) => j.scopes(&mut self.v),
            Some(Run::Dap(d)) => d.scopes(&self.v),
            None => {}
        }
        let f = &self.v.frames[i];
        if !f.path.is_empty() && f.line > 0 {
            let n = News::At(f.path.clone(), f.line - 1);
            self.v.news.push(n);
        }
        self.watch();
    }

    pub fn expand(&mut self, id: u64) {
        if id == 0 || self.v.vars.contains_key(&id) {
            return;
        }
        match &mut self.run {
            Some(Run::Jfs(j)) => j.expand(id, &mut self.v),
            Some(Run::Dap(d)) => {
                // asked once; the answer takes the place of this
                self.v.vars.insert(id, alloc::vec![Var { name: String::from("…"), ..Var::default() }]);
                d.expand(id);
            }
            None => {}
        }
    }

    /// the watches again
    pub fn watch(&mut self) {
        for i in 0..self.v.watches.len() {
            if self.v.st != St::Paused {
                let w = &mut self.v.watches[i].1;
                (w.value, w.kids) = (String::from(t("nicht verfügbar")), 0);
                continue;
            }
            let e = self.v.watches[i].0.clone();
            match &mut self.run {
                Some(Run::Jfs(j)) => self.v.watches[i].1 = j.eval(&e, self.v.frame),
                Some(Run::Dap(d)) => d.eval(&e, &self.v, dap::For::Watch(i)),
                None => {}
            }
        }
    }

    /// a line of the console
    pub fn eval(&mut self, e: &str) {
        if e.trim().is_empty() {
            return;
        }
        match (&mut self.run, self.v.st) {
            (Some(Run::Jfs(j)), St::Paused) => {
                let r = j.eval(e, self.v.frame);
                let c = if r.ty == "!" { 31 } else { 0 };
                self.v.say(c, &r.value);
            }
            (Some(Run::Dap(d)), _) => d.eval(e, &self.v, dap::For::Console),
            _ => self.v.say(33, t("Auswerten geht, wenn das Programm angehalten hat")),
        }
    }

    /// what the pointer's word is worth now
    pub fn value_of(&mut self, w: &str) -> Option<String> {
        if self.v.st != St::Paused || w.is_empty() || w.starts_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        if let Some(Run::Jfs(j)) = &mut self.run {
            let r = j.eval(w, self.v.frame);
            return (r.ty != "!").then(|| format!("{} = {}", w, util::cut(&r.value, 300)));
        }
        let v = self.v.scopes.iter().filter_map(|s| self.v.vars.get(&s.kids)).flatten().find(|v| v.name == w)?;
        Some(format!("{}{} = {}", v.name, if v.ty.is_empty() { String::new() } else { format!(": {}", v.ty) }, util::cut(&v.value, 300)))
    }
}

// ---------------------------------------------------------------- what F5 can start

/// the configurations of the folder: .jfcode/launch.json (or .vscode's), then what the active file tells
pub fn configs(root: &str, file: &str, all: &[Task]) -> Vec<Config> {
    let mut v = Vec::new();
    for f in [".jfcode/launch.json", ".vscode/launch.json"] {
        let Some(j) = plat::read_file(&util::join(root, f)).and_then(|b| tasks::jsonc(&String::from_utf8_lossy(&b))) else { continue };
        for e in rpc::list(&j, "configurations").iter().chain(j.as_array().unwrap_or(&[])) {
            let name = rpc::text(e, "name");
            let program = tasks::expand(rpc::text(e, "program"), root, file);
            if name.is_empty() || program.is_empty() {
                continue;
            }
            let program = if program.starts_with('/') || program.contains(':') { program } else { util::join(root, &program) };
            let cwd = tasks::expand(rpc::text(e, "cwd"), root, file);
            let pre = if rpc::text(e, "build").is_empty() { rpc::text(e, "preLaunchTask") } else { rpc::text(e, "build") };
            v.push(Config {
                name: String::from(name),
                kind: if util::ext(&program) == "jfs" { Kind::Jfs } else { Kind::Native },
                program,
                args: tasks::strings(e, "args", root, file),
                cwd: if cwd.is_empty() { String::from(root) } else { cwd },
                build: all.iter().find(|t| t.name == pre).cloned(),
                stop_on_entry: rpc::flag(e, "stopOnEntry"),
            });
        }
        break;
    }
    if util::ext(file) == "jfs" {
        v.push(Config {
            name: tf("{} (JFScript)", &[util::file_name(file)]),
            kind: Kind::Jfs,
            program: String::from(file),
            args: Vec::new(),
            cwd: String::from(util::parent(file)),
            build: None,
            stop_on_entry: false,
        });
    }
    let here = if file.is_empty() { root } else { util::parent(file) };
    if let Some(d) = tasks::above(root, here, "Cargo.toml") {
        let toml = plat::read_file(&util::join(&d, "Cargo.toml")).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        if let Some(p) = tasks::package_name(&toml) {
            let ws = top(root, &d);
            let mut args: Vec<String> = ["build", "-p", &p, "--message-format=json-render-diagnostics"].iter().map(|a| String::from(*a)).collect();
            if no_debug_info(&util::join(&ws, "Cargo.toml")) {
                // a profile without debug info: built with it into a folder of its own
                for a in ["--config", "profile.dev.debug=\"full\"", "--target-dir"] {
                    args.push(String::from(a));
                }
                args.push(util::join(&ws, "target/jfcode-debug"));
            }
            v.push(Config {
                name: tf("{} (Cargo)", &[&p]),
                kind: Kind::Native,
                program: String::new(),
                args: Vec::new(),
                cwd: d.clone(),
                build: Some(Task { name: format!("cargo build: {p}"), program: String::from("cargo"), args, cwd: d, group: Group::Build }),
                stop_on_entry: false,
            });
        }
    }
    v
}

/// the topmost Cargo.toml with a [workspace] from d up to the root, else d
fn top(root: &str, d: &str) -> String {
    let mut best = String::from(d);
    let mut at = String::from(d);
    loop {
        if let Some(b) = plat::read_file(&util::join(&at, "Cargo.toml"))
            && String::from_utf8_lossy(&b).lines().any(|l| l.trim() == "[workspace]")
        {
            best = at.clone();
        }
        if at == root || at.len() <= root.len() || at == "/" || at.is_empty() {
            return best;
        }
        at = String::from(util::parent(&at));
    }
}

/// [profile.dev] says debug = 0, false or "none"
fn no_debug_info(manifest: &str) -> bool {
    let Some(b) = plat::read_file(manifest) else { return false };
    let mut on = false;
    for l in String::from_utf8_lossy(&b).lines() {
        let l = l.trim();
        if l.starts_with('[') {
            on = l == "[profile.dev]";
        } else if on
            && let Some((k, v)) = l.split_once('=')
            && k.trim() == "debug"
        {
            let v = v.split('#').next().unwrap_or("").trim();
            return matches!(v, "0" | "false" | "\"none\"");
        }
    }
    false
}

/// the last program a cargo build with --message-format=json names
pub fn executable(line: &str) -> Option<String> {
    if !line.starts_with("{\"reason\":\"compiler-artifact\"") {
        return None;
    }
    let v = rpc::parse(line.as_bytes())?;
    let e = rpc::text(&v, "executable");
    (!e.is_empty()).then(|| util::norm(e))
}
