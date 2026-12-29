// dap -- other programs (Rust, C, C++) through a debug adapter: a client of the Debug Adapter Protocol
//
// The first of ADAPTERS that is installed, or the one JFCODE_ADAPTER names.  The order of the start: initialize -> its
// answer -> launch; the event `initialized` -> setBreakpoints per file, setExceptionBreakpoints, configurationDone.
// gdb differs: it says `initialized` at once and runs the program at `launch` without waiting for configurationDone
// (15.1), so there `launch` follows the breakpoints; lldb-dap says `initialized` only after `launch`.
// After a stop: stackTrace -> scopes -> variables of the scopes that are not expensive (registers wait for a click).

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use formats::json::Value;
use ui::i18n::{t, tf};

use super::{Bp, Bps, Config, Frame, News, Scope, St, Step, Var, View};
use crate::proc::Proc;
use crate::rpc::{self, arr, b, n, obj, s, Frames};
use crate::util;

const ADAPTERS: &[(&str, &[&str])] = &[
    ("lldb-dap", &[]),
    ("lldb-dap-22", &[]),
    ("lldb-dap-21", &[]),
    ("lldb-dap-20", &[]),
    ("lldb-dap-19", &[]),
    ("lldb-dap-18", &[]),
    ("codelldb", &[]),
    ("lldb-vscode", &[]),
    ("gdb", &["-q", "-i", "dap"]),
    ("rust-gdb", &["-q", "-i", "dap"]),
];

/// whom an evaluation is for
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum For {
    Console,
    Watch,
}

enum Ask {
    Init,
    Launch,
    Stack,
    Scopes,
    Vars(u64),
    /// a line of the console
    Eval,
    /// the watches with this expression (their places may change until the answer comes)
    Watch(String),
    Bps(String),
    Pause,
    /// continue and the steps
    Resume,
    Other,
}

pub struct Dap {
    proc: Proc,
    frames: Frames,
    seq: usize,
    asked: BTreeMap<usize, (Ask, u32)>,
    /// the number of the stop: answers about an earlier one are for nobody
    stop: u32,
    launch: Value,
    /// launch after the breakpoints (gdb)
    late: bool,
    bps: Bps,
    configured: bool,
    thread: i64,
    err: Vec<u8>,
    ended: bool,
    code: Option<i64>,
}

/// the adapter F5 takes: that of JFCODE_ADAPTER, else the first installed one
pub fn adapter() -> Option<(String, &'static [&'static str])> {
    if let Some(p) = plat::env("JFCODE_ADAPTER").filter(|p| !p.is_empty()) {
        let args = ADAPTERS.iter().find(|a| util::file_name(&p.replace('\\', "/")).starts_with(a.0)).map_or(&[] as &[&str], |a| a.1);
        return Some((p, args));
    }
    if let Some(a) = ADAPTERS.iter().find(|a| plat::process::find(a.0).is_some()) {
        return Some((String::from(a.0), a.1));
    }
    // (Apple's command line tools and Xcode bring lldb-dap, but not in the PATH)
    if cfg!(target_os = "macos") {
        let dirs = ["/Library/Developer/CommandLineTools/usr/bin", "/Applications/Xcode.app/Contents/Developer/usr/bin"];
        return dirs.iter().map(|d| format!("{d}/lldb-dap")).find(|p| plat::file_exists(p) == 1).map(|p| (p, &[] as &[&str]));
    }
    None
}

impl Dap {
    pub fn start(c: &Config, bps: &Bps, plain: bool) -> Result<Dap, String> {
        if plat::file_exists(&c.program) != 1 {
            return Err(tf("Das Programm {} gibt es nicht", &[&c.program]));
        }
        let Some((p, args)) = adapter() else {
            return Err(String::from(t("Kein Debug-Adapter gefunden: installiere lldb (lldb-dap) oder gdb ab Version 14")));
        };
        let proc = Proc::start(&p, args, &c.cwd, &[])?;
        let mut launch = obj([
            ("program", s(&c.program)),
            ("args", arr(c.args.iter().map(|a| s(a)).collect())),
            ("cwd", s(&c.cwd)),
            ("stopOnEntry", b(c.stop_on_entry)),
            ("noDebug", b(plain)),
        ]);
        let late = util::file_name(&p).contains("gdb");
        if late {
            launch.insert("stopAtBeginningOfMainSubprogram", b(c.stop_on_entry));
        }
        let mut d = Dap {
            proc,
            frames: Frames::default(),
            seq: 0,
            asked: BTreeMap::new(),
            stop: 0,
            launch,
            late,
            bps: bps.clone(),
            configured: false,
            thread: 0,
            err: Vec::new(),
            ended: false,
            code: None,
        };
        d.request(
            Ask::Init,
            "initialize",
            obj([
                ("clientID", s("jfcode")),
                ("clientName", s("JFCode")),
                ("adapterID", s("jfcode")),
                ("pathFormat", s("path")),
                ("linesStartAt1", b(true)),
                ("columnsStartAt1", b(true)),
                ("supportsVariableType", b(true)),
                ("supportsRunInTerminalRequest", b(false)),
            ]),
        );
        Ok(d)
    }

    fn request(&mut self, a: Ask, cmd: &str, args: Value) {
        self.seq += 1;
        self.asked.insert(self.seq, (a, self.stop));
        let f = rpc::frame(&obj([("seq", n(self.seq)), ("type", s("request")), ("command", s(cmd)), ("arguments", args)]));
        self.proc.send(&f);
    }

    pub fn kill(&mut self) {
        self.request(Ask::Other, "disconnect", obj([("terminateDebuggee", b(true))]));
        // a moment for the adapter to end the program, then its whole process group
        let end = plat::time_us() + 300_000;
        while plat::time_us() < end && self.proc.done().is_none() {
            self.proc.poll(&mut Vec::new(), &mut Vec::new());
            plat::sleep_ms(5);
        }
        self.proc.kill();
    }

    fn thread_args(&self) -> Value {
        obj([("threadId", Value::i64(self.thread))])
    }

    pub fn cont(&mut self) {
        let a = self.thread_args();
        self.stop += 1;
        self.request(Ask::Resume, "continue", a);
    }

    pub fn pause(&mut self) {
        let mut a = self.thread_args();
        if self.thread == 0 {
            a = obj([("threadId", n(1))]);
        }
        self.request(Ask::Pause, "pause", a);
    }

    pub fn step(&mut self, st: Step) {
        let a = self.thread_args();
        self.stop += 1;
        self.request(
            Ask::Resume,
            match st {
                Step::Into => "stepIn",
                Step::Over => "next",
                Step::Out => "stepOut",
            },
            a,
        );
    }

    pub fn set_bps(&mut self, path: &str, l: &[Bp]) {
        self.bps.insert(String::from(path), l.to_vec());
        if self.configured {
            self.send_bps(path);
        }
    }

    fn send_bps(&mut self, path: &str) {
        let l = self.bps.get(path).cloned().unwrap_or_default();
        let v = l
            .iter()
            .map(|x| {
                let mut o = obj([("line", n(x.line + 1))]);
                if !x.cond.is_empty() {
                    o.insert("condition", s(&x.cond));
                }
                o
            })
            .collect();
        let a = obj([("source", obj([("name", s(util::file_name(path))), ("path", s(path))])), ("breakpoints", arr(v)), ("sourceModified", b(false))]);
        self.request(Ask::Bps(String::from(path)), "setBreakpoints", a);
    }

    fn stack(&mut self) {
        self.request(Ask::Stack, "stackTrace", obj([("threadId", Value::i64(self.thread)), ("startFrame", n(0)), ("levels", n(64))]));
    }

    pub fn scopes(&mut self, v: &View) {
        if let Some(f) = v.frames.get(v.frame) {
            let id = f.id;
            self.request(Ask::Scopes, "scopes", obj([("frameId", Value::i64(id))]));
        }
    }

    pub fn expand(&mut self, id: u64) {
        self.request(Ask::Vars(id), "variables", obj([("variablesReference", Value::u64(id))]));
    }

    pub fn eval(&mut self, e: &str, v: &View, f: For) {
        let mut a = obj([("expression", s(e)), ("context", s(if f == For::Console { "repl" } else { "watch" }))]);
        if let Some(fr) = v.frames.get(v.frame) {
            a.insert("frameId", Value::i64(fr.id));
        }
        self.request(if f == For::Console { Ask::Eval } else { Ask::Watch(String::from(e)) }, "evaluate", a);
    }

    pub fn poll(&mut self, v: &mut View) -> bool {
        let mut out = Vec::new();
        let any = self.proc.poll(&mut out, &mut self.err);
        for m in self.frames.feed(&out) {
            match rpc::text(&m, "type") {
                "event" => self.event(&m, v),
                "response" => self.response(&m, v),
                "request" => {
                    // runInTerminal and others: not offered
                    self.seq += 1;
                    let r = obj([
                        ("seq", n(self.seq)),
                        ("type", s("response")),
                        ("request_seq", m.get("seq").cloned().unwrap_or(Value::Null)),
                        ("command", s(rpc::text(&m, "command"))),
                        ("success", b(false)),
                    ]);
                    let f = rpc::frame(&r);
                    self.proc.send(&f);
                }
                _ => {}
            }
        }
        if let Some(c) = self.proc.done()
            && !self.ended
        {
            self.ended = true;
            let e = String::from_utf8_lossy(&self.err).into_owned();
            for l in e.lines().rev().take(6).collect::<Vec<&str>>().into_iter().rev() {
                v.say(90, l);
            }
            v.say(31, &tf("Der Debug-Adapter hat sich beendet (Code {})", &[&format!("{c}")]));
            // STATUS_DLL_NOT_FOUND
            if c as u32 == 0xC000_0135 {
                v.say(33, t("Ihm fehlt eine DLL (dem lldb-dap von LLVM meist die von Python)"));
            }
        }
        if self.ended {
            v.st = St::Off;
        }
        any
    }

    fn event(&mut self, m: &Value, v: &mut View) {
        match rpc::text(m, "event") {
            "initialized" => {
                let files: Vec<String> = self.bps.keys().cloned().collect();
                for f in files {
                    self.send_bps(&f);
                }
                self.request(Ask::Other, "setExceptionBreakpoints", obj([("filters", arr(Vec::new()))]));
                if self.late {
                    let l = self.launch.clone();
                    self.request(Ask::Launch, "launch", l);
                }
                self.request(Ask::Other, "configurationDone", obj([]));
                self.configured = true;
            }
            "stopped" => {
                self.thread = rpc::num(m, "body.threadId").unwrap_or(self.thread.max(1));
                // (variablesReference counts anew at every stop)
                self.stop += 1;
                v.clear();
                v.st = St::Paused;
                v.reason = match rpc::text(m, "body.reason") {
                    "breakpoint" => String::from(t("Haltepunkt")),
                    "step" => String::from(t("Schritt")),
                    "pause" => String::from(t("Angehalten")),
                    "entry" => String::from(t("Programmstart")),
                    r => {
                        let d = [rpc::text(m, "body.description"), rpc::text(m, "body.text"), r].into_iter().find(|x| !x.is_empty()).unwrap_or(r);
                        String::from(d)
                    }
                };
                self.stack();
            }
            "continued" => {
                self.stop += 1;
                v.clear();
                v.st = St::Running;
            }
            "exited" => self.code = rpc::num(m, "body.exitCode"),
            "terminated" => {
                match self.code {
                    Some(0) => v.say(32, t("Das Programm ist fertig")),
                    Some(c) => v.say(31, &tf("Das Programm hat sich mit Code {} beendet", &[&format!("{c}")])),
                    None => v.say(33, t("Beendet")),
                }
                self.ended = true;
                self.request(Ask::Other, "disconnect", obj([]));
            }
            "output" => {
                let text = rpc::text(m, "body.output");
                match rpc::text(m, "body.category") {
                    "telemetry" => {}
                    "stderr" => v.console.write_str(&format!("\u{1b}[31m{text}\u{1b}[0m")),
                    "stdout" => v.console.write_str(text),
                    _ => v.console.write_str(&format!("\u{1b}[90m{text}\u{1b}[0m")),
                }
            }
            _ => {}
        }
    }

    fn response(&mut self, m: &Value, v: &mut View) {
        let Some((a, stop)) = rpc::num(m, "request_seq").and_then(|i| self.asked.remove(&(i as usize))) else { return };
        if stop != self.stop && matches!(a, Ask::Stack | Ask::Scopes | Ask::Vars(_) | Ask::Watch(_)) {
            return; // the program went on meanwhile
        }
        let ok = rpc::flag(m, "success");
        let why = || {
            let e = rpc::text(m, "body.error.format");
            String::from(if e.is_empty() { rpc::text(m, "message") } else { e })
        };
        match a {
            Ask::Init => {
                if !self.late {
                    let l = self.launch.clone();
                    self.request(Ask::Launch, "launch", l);
                }
            }
            Ask::Launch if !ok => {
                v.say(31, &tf("Der Start ging nicht: {}", &[&why()]));
                self.ended = true;
            }
            Ask::Launch => {
                if v.st == St::Starting {
                    v.st = St::Running;
                }
            }
            Ask::Stack if ok => {
                v.frames = rpc::list(m, "body.stackFrames")
                    .iter()
                    .map(|f| Frame {
                        id: rpc::num(f, "id").unwrap_or(0),
                        name: String::from(rpc::text(f, "name")),
                        path: if rpc::text(f, "source.path").is_empty() { String::new() } else { util::norm(rpc::text(f, "source.path")) },
                        line: rpc::num(f, "line").unwrap_or(0).max(0) as usize,
                    })
                    .collect();
                // the first call with a source: a stop in the C library shows the program's line
                v.frame = v.frames.iter().position(|f| !f.path.is_empty() && plat::file_exists(&f.path) == 1).unwrap_or(0);
                if let Some(f) = v.frames.get(v.frame) {
                    if !f.path.is_empty() && f.line > 0 {
                        v.news.push(News::At(f.path.clone(), f.line - 1));
                    }
                    self.scopes(v);
                }
                for i in 0..v.watches.len() {
                    let e = v.watches[i].0.clone();
                    self.eval(&e, v, For::Watch);
                }
            }
            Ask::Scopes if ok => {
                v.scopes.clear();
                for x in rpc::list(m, "body.scopes") {
                    let id = rpc::num(x, "variablesReference").unwrap_or(0) as u64;
                    if id == 0 {
                        continue;
                    }
                    let name = rpc::text(x, "name");
                    v.scopes.push(Scope { name: String::from(match name { "Locals" | "Local" => t("Lokal"), "Globals" => t("Global"), "Arguments" => t("Argumente"), "Registers" => t("Register"), n => n }), kids: id });
                    if !rpc::flag(x, "expensive") && name != "Registers" && name != "Globals" {
                        v.vars.insert(id, Vec::new());
                        self.expand(id);
                    }
                }
            }
            Ask::Vars(id) if ok => {
                let l = rpc::list(m, "body.variables")
                    .iter()
                    .map(|x| Var {
                        name: String::from(rpc::text(x, "name")),
                        // (gdb gives a struct no text of its own: its type then)
                        value: String::from(if rpc::text(x, "value").is_empty() { rpc::text(x, "type") } else { rpc::text(x, "value") }),
                        ty: String::from(rpc::text(x, "type")),
                        kids: rpc::num(x, "variablesReference").unwrap_or(0).max(0) as u64,
                    })
                    .collect();
                v.vars.insert(id, l);
            }
            // (why it has none, in the place of the "…" expand put there)
            Ask::Vars(id) => {
                v.vars.insert(id, alloc::vec![Var { name: String::from("…"), value: why(), ty: String::from("!"), kids: 0 }]);
            }
            Ask::Eval => {
                let r = rpc::text(m, "body.result");
                if ok { v.console.write_str(&format!("{}\n", r.trim_end())) } else { v.say(31, &why()) }
            }
            Ask::Watch(e) => {
                for w in v.watches.iter_mut().filter(|w| w.0 == e) {
                    w.1 = if ok {
                        Var {
                            name: w.0.clone(),
                            value: String::from(rpc::text(m, "body.result")),
                            ty: String::from(rpc::text(m, "body.type")),
                            kids: rpc::num(m, "body.variablesReference").unwrap_or(0).max(0) as u64,
                        }
                    } else {
                        Var { name: w.0.clone(), value: why(), ty: String::from("!"), kids: 0 }
                    };
                }
            }
            Ask::Bps(p) if !ok => v.say(31, &format!("{}: {}", util::file_name(&p), why())),
            Ask::Pause if !ok => v.say(33, &why()),
            // it stands where it stood (a step out of the outermost call): the same view again
            Ask::Resume if !ok && stop == self.stop && v.st == St::Running => {
                v.say(31, &why());
                v.st = St::Paused;
                v.reason = String::from(t("Angehalten"));
                self.stack();
            }
            _ => {}
        }
    }
}

/// the self-checks of a session without an adapter (t_core.rs): a program that ends at once stands in for it
pub fn check(is: &mut dyn FnMut(bool, &str)) {
    let exe = plat::current_exe().unwrap_or_default();
    let Ok(proc) = Proc::start(&exe, &["--version"], "", &[]) else { return is(false, "ein Adapter") };
    let mut d = Dap { proc, frames: Frames::default(), seq: 0, asked: BTreeMap::new(), stop: 0, launch: Value::Null, late: false, bps: Bps::new(), configured: true, thread: 1, err: Vec::new(), ended: false, code: None };
    let mut dbg = super::Debug::default();
    let v = &mut dbg.v;
    let answer = |d: &mut Dap, v: &mut View, seq: usize, ok: bool, body: Value| d.response(&obj([("request_seq", n(seq)), ("success", b(ok)), ("message", s("geht nicht")), ("body", body)]), v);
    let vars = |x: &str| obj([("variables", arr(alloc::vec![obj([("name", s(x)), ("value", s("1"))])]))]);
    let stopped = obj([("event", s("stopped")), ("body", obj([("threadId", n(1)), ("reason", s("step"))]))]);
    d.event(&stopped, v);
    is(v.st == St::Paused, "angehalten");
    d.expand(7);
    let old = d.seq;
    d.expand(8);
    let never = d.seq;
    answer(&mut d, v, old, true, vars("alt"));
    is(v.vars.get(&7).is_some_and(|l| l[0].name == "alt"), "die Kinder eines Werts");
    // the program goes on: what is answered about the stop before is for nobody
    v.clear();
    v.st = St::Running;
    d.step(Step::Over);
    answer(&mut d, v, never, true, vars("alt"));
    is(v.vars.is_empty(), "eine späte Antwort nach einem Schritt");
    v.vars.insert(7, Vec::new());
    d.event(&stopped, v);
    is(v.vars.is_empty(), "der nächste Halt beginnt ohne alte Werte");
    // a step the adapter refuses: it still stands there, and says why
    v.clear();
    v.st = St::Running;
    d.step(Step::Out);
    let (seq, stack) = (d.seq, d.seq + 1);
    answer(&mut d, v, seq, false, Value::Null);
    is(v.st == St::Paused && v.console.text().contains("geht nicht"), "ein abgelehnter Schritt");
    is(d.asked.get(&stack).is_some_and(|a| matches!(a.0, Ask::Stack)), "danach die Aufrufe noch einmal");
    // children that do not come: why, not three dots for ever
    d.expand(9);
    let seq = d.seq;
    answer(&mut d, v, seq, false, Value::Null);
    is(v.vars.get(&9).is_some_and(|l| l[0].value == "geht nicht"), "warum ein Wert keine Kinder zeigt");
    // a watch goes away while its value is on the way: the next one does not get it
    v.watches = ["a", "b"].iter().map(|e| (String::from(*e), Var::default())).collect();
    d.eval("a", v, For::Watch);
    let seq = d.seq;
    v.watches.remove(0);
    answer(&mut d, v, seq, true, obj([("result", s("1"))]));
    is(v.watches[0].1.value.is_empty(), "die Antwort einer entfernten Überwachung");
}
