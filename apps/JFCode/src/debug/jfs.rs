// jfs -- a JFScript program inside the app: the VM with script::debug and a host like that of the runner jfs
// (https://github.com/JFLibrary/JFScript, jfs/src/host.rs): print, log, now, rand, config, timer.*, disk.* in memory,
// import from the script's folder; net, dns, http, db and metrics throw a catchable error
//
// It runs in slices on the UI thread: poll() gives it a few ms, so an endless loop leaves the window usable and Pause
// and Stop always work.  The clock is the window's (ui.now), so a test script's `wait` drives the timers.

use alloc::collections::{BTreeMap, BTreeSet, VecDeque};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::ops::Bound;

use base::rng::Pcg32;
use script::{num, Cx, Error, Fail, Host, Limits, PauseReason, Pin, Status, Value, Vm};
use ui::i18n::{t, tf};

use super::{Bp, Bps, Config, Frame, News, Scope, St, Step, Var, View};
use crate::{lang, util};

/// nanoseconds
type Ns = u64;
const MS: Ns = 1_000_000;
/// fuel between two looks at the clock
const SLICE: u64 = 50_000;
/// µs of a poll
const BUDGET: u64 = 8_000;
/// children of a list or map shown at most
const KIDS: usize = 1000;

enum Fire {
    Call(Pin),
    Resolve(u64, Pin),
}

struct Tmr {
    fire: Fire,
    period: Option<Ns>,
    at: Ns,
}

enum DiskOut {
    Nothing,
    Value(Option<String>),
    Had(bool),
    Items(Vec<(String, String)>),
}

struct Console {
    clock: Ns,
    rng: Pcg32,
    next: u64,
    timers: BTreeMap<u64, Tmr>,
    due: BTreeSet<(Ns, u64)>,
    ready: VecDeque<(Pin, DiskOut)>,
    store: BTreeMap<String, String>,
    /// (SGR colour, line)
    logs: Vec<(u32, String)>,
}

fn ms_of(v: Value) -> Option<Ns> {
    match v {
        Value::Int(i) if i >= 0 => Some((i as u64).saturating_mul(MS)),
        Value::Float(f) if !num::is_nan(f) && num::le(0.0, f) => {
            Some(num::to_i64(num::floor(num::add(num::mul(f, 1_000_000.0), 0.5))).map_or(u64::MAX, |n| n as u64))
        }
        _ => None,
    }
}

fn is_fn(v: Value) -> bool {
    matches!(v, Value::Func(_) | Value::Native(_))
}

const FUNCS: &[&str] = &[
    "log", "log.debug", "log.info", "log.warn", "log.error", "now", "rand", "timer.after", "timer.every", "timer.cancel", "timer.sleep", "disk.get", "disk.put",
    "disk.delete", "disk.scan",
];

impl Console {
    fn log(&mut self, cx: &mut Cx, level: &str, color: u32, args: &[Value]) -> Result<Value, Fail> {
        let parts: Vec<String> = args.iter().map(|v| cx.display(*v)).collect();
        let text = parts.join(" ");
        cx.charge(text.len() as u64 / 64);
        self.logs.push((color, format!("{level}{text}")));
        // what print wrote before goes out first
        cx.yield_now();
        Ok(Value::Nil)
    }

    fn rand(&mut self, cx: &mut Cx, a: Value, b: Value) -> Result<Value, Fail> {
        match (a, b) {
            (Value::Nil, Value::Nil) => Ok(Value::Float(num::mul(num::from_i64((self.rng.next_u64() >> 11) as i64), 1.0 / 9_007_199_254_740_992.0))),
            (Value::Int(n), Value::Nil) if n >= 1 => Ok(Value::Int(self.rng.range(0, n - 1))),
            (Value::Int(lo), Value::Int(hi)) if lo <= hi => Ok(Value::Int(self.rng.range(lo, hi))),
            _ => Err(cx.error(t("rand() gibt eine Zahl in [0, 1), rand(n) eine ganze Zahl von 0 bis n - 1, rand(a, b) eine von a bis b"))),
        }
    }

    fn arm(&mut self, fire: Fire, period: Option<Ns>, at: Ns) -> u64 {
        self.next += 1;
        self.timers.insert(self.next, Tmr { fire, period, at });
        self.due.insert((at, self.next));
        self.next
    }

    fn timer(&mut self, cx: &mut Cx, name: &str, ms: Value, f: Value) -> Result<Value, Fail> {
        let Some(d) = ms_of(ms) else {
            return Err(cx.error(&tf("{}: die Zeit muss eine Zahl ab 0 sein (Millisekunden)", &[name])));
        };
        if !is_fn(f) {
            return Err(cx.error(&tf("{}: das zweite Argument muss eine Funktion sein", &[name])));
        }
        let period = (name == "timer.every").then_some(d.max(MS));
        let pin = cx.pin(f);
        Ok(Value::Int(self.arm(Fire::Call(pin), period, self.clock.saturating_add(period.unwrap_or(d))) as i64))
    }

    fn sleep(&mut self, cx: &mut Cx, ms: Value, v: Value) -> Result<Value, Fail> {
        let Some(d) = ms_of(ms) else {
            return Err(cx.error(&tf("{}: die Zeit muss eine Zahl ab 0 sein (Millisekunden)", &["timer.sleep"])));
        };
        let p = cx.promise()?;
        let pin = cx.pin(v);
        self.arm(Fire::Resolve(p.id, pin), None, self.clock.saturating_add(d));
        Ok(p.value)
    }

    fn cancel(&mut self, cx: &mut Cx, v: Value) -> Value {
        let Value::Int(id) = v else { return Value::Bool(false) };
        let id = id as u64;
        if !matches!(self.timers.get(&id), Some(Tmr { fire: Fire::Call(_), .. })) {
            return Value::Bool(false);
        }
        if let Some(Tmr { fire: Fire::Call(pin), at, .. }) = self.timers.remove(&id) {
            self.due.remove(&(at, id));
            cx.unpin(pin);
        }
        Value::Bool(true)
    }

    fn disk(&mut self, cx: &mut Cx, name: &str, args: &[Value]) -> Result<Value, Fail> {
        let a = |i: usize| args.get(i).copied().unwrap_or(Value::Nil);
        let Some(key) = cx.str(a(0)).map(String::from) else {
            return Err(cx.error(&tf("{}: der Schlüssel muss ein Text sein", &[name])));
        };
        let (cb, needs) = match name {
            "disk.put" => (a(2), false),
            "disk.delete" => (a(1), false),
            _ => (a(1), true),
        };
        if !is_fn(cb) && (needs || cb != Value::Nil) {
            return Err(cx.error(&tf("{}: der Rückruf muss eine Funktion sein: fn(err, ..)", &[name])));
        }
        let r = match name {
            "disk.get" => DiskOut::Value(self.store.get(&key).cloned()),
            "disk.put" => {
                let v = cx.json_encode(a(1), 0)?;
                self.store.insert(key, v);
                DiskOut::Nothing
            }
            "disk.delete" => DiskOut::Had(self.store.remove(&key).is_some()),
            _ => DiskOut::Items(
                self.store.range::<str, _>((Bound::Included(key.as_str()), Bound::Unbounded)).take_while(|(k, _)| k.starts_with(key.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect(),
            ),
        };
        if is_fn(cb) {
            let pin = cx.pin(cb);
            self.ready.push_back((pin, r));
        }
        Ok(Value::Nil)
    }
}

impl Host for Console {
    fn call(&mut self, cx: &mut Cx, name: &str, args: &[Value]) -> Result<Value, Fail> {
        let a = |i: usize| args.get(i).copied().unwrap_or(Value::Nil);
        match name {
            "log" | "log.info" => self.log(cx, "", 36, args),
            "log.debug" => self.log(cx, "debug: ", 90, args),
            "log.warn" => self.log(cx, "warn: ", 33, args),
            "log.error" => self.log(cx, "error: ", 31, args),
            "now" => Ok(Value::Float(num::div(num::from_i64(self.clock.min(i64::MAX as u64) as i64), 1_000_000.0))),
            "rand" => self.rand(cx, a(0), a(1)),
            "timer.after" | "timer.every" => self.timer(cx, name, a(0), a(1)),
            "timer.cancel" => Ok(self.cancel(cx, a(0))),
            "timer.sleep" => self.sleep(cx, a(0), a(1)),
            "disk.get" | "disk.put" | "disk.delete" | "disk.scan" => self.disk(cx, name, args),
            _ if ["net", "dns", "http", "db", "metrics"].contains(&name.split('.').next().unwrap_or(name)) => Err(cx.error(&tf("{} gibt es nur in JFNetworker, nicht in JFCode", &[name]))),
            _ => Err(Fail::Unknown),
        }
    }

    fn knows(&self, name: &str) -> bool {
        FUNCS.contains(&name)
    }

    fn load(&mut self, _: &mut Cx, path: &str) -> Result<String, String> {
        lang::module_text("", path).ok_or_else(|| String::from(t("die Datei gibt es nicht, oder sie ist keine .jfs-Datei")))
    }
}

pub struct Jfs {
    vm: Vm,
    host: Console,
    /// the script's name in the VM (its path)
    main: String,
    /// an invocation is to be run on
    active: bool,
    /// ui.now() of the last poll
    seen: u32,
    /// it stood since the last poll: the time until now is not the program's
    still: bool,
    /// values shown since the stop, held against the collection: id - 1 is the index
    vals: Vec<Pin>,
    entry: bool,
}

fn disk_args(vm: &mut Vm, r: DiskOut) -> Result<Vec<Value>, Error> {
    Ok(match r {
        DiskOut::Nothing => vec![Value::Nil],
        DiskOut::Value(v) => vec![Value::Nil, v.and_then(|t| vm.json_decode(&t).ok()).unwrap_or(Value::Nil)],
        DiskOut::Had(b) => vec![Value::Nil, Value::Bool(b)],
        DiskOut::Items(l) => {
            let m = vm.new_map()?;
            for (k, t) in l {
                let k = vm.new_str(&k)?;
                let v = vm.json_decode(&t).unwrap_or(Value::Nil);
                vm.map_set(m, k, v)?;
            }
            vec![Value::Nil, m]
        }
    })
}

fn config(vm: &mut Vm, c: &Config) -> Result<Value, Error> {
    let m = vm.new_map()?;
    let mut l = Vec::new();
    for a in &c.args {
        l.push(vm.new_str(a)?);
    }
    let (k, v) = (vm.new_str("args")?, vm.new_list(l)?);
    vm.map_set(m, k, v)?;
    let (k, v) = (vm.new_str("script")?, vm.new_str(util::file_name(&c.program))?);
    vm.map_set(m, k, v)?;
    Ok(m)
}

impl Jfs {
    pub fn start(c: &Config, bps: &Bps, text: Option<String>, now: u32, v: &mut View) -> Result<Jfs, String> {
        let src = match text {
            Some(s) => s,
            None => lang::module_text("", &c.program).ok_or_else(|| tf("{} lässt sich nicht lesen", &[&c.program]))?,
        };
        let prog = match script::compile_with(&c.program, &src, script::GLOBALS) {
            Ok(p) => p,
            Err(d) => {
                for x in d.iter().filter(|x| x.error) {
                    v.news.push(News::Error(c.program.clone(), x.line as usize, x.col as usize, x.msg.clone()));
                }
                let l: Vec<String> = d.iter().filter(|x| x.error).map(|x| format!("{}:{}", util::file_name(&c.program), x)).collect();
                return Err(l.join("\n"));
            }
        };
        // (an endless loop is no error here: Pause and Stop end it)
        let mut vm = Vm::new(&prog, Limits { fuel: u64::MAX, heap: 256 << 20, ..Limits::default() });
        let m = config(&mut vm, c).map_err(|e| e.msg)?;
        vm.set_global("config", m);
        let host = Console {
            clock: 0,
            rng: Pcg32::new(if plat::arg_value("--script").is_some() { 1 } else { plat::random_u64() }, 0),
            next: 0,
            timers: BTreeMap::new(),
            due: BTreeSet::new(),
            ready: VecDeque::new(),
            store: BTreeMap::new(),
            logs: Vec::new(),
        };
        let main = vm.modules().first().cloned().unwrap_or_else(|| c.program.clone());
        let mut j = Jfs { vm, host, main, active: true, seen: now, still: false, vals: Vec::new(), entry: c.stop_on_entry };
        for (p, l) in bps {
            j.set_bps(p, l, v);
        }
        if j.entry {
            j.vm.request_pause();
        }
        v.st = St::Running;
        Ok(j)
    }

    pub fn set_bps(&mut self, path: &str, bps: &[Bp], v: &mut View) {
        // (the VM knows the script by the name it was compiled with)
        let old: Vec<u32> = self.vm.breakpoints().iter().filter(|b| self.same(&b.file, path)).map(|b| b.id).collect();
        for id in old {
            self.vm.remove_breakpoint(id);
        }
        for b in bps {
            if let Err(m) = self.vm.set_breakpoint(path, b.line as u32 + 1, (!b.cond.is_empty()).then_some(b.cond.as_str())) {
                v.say(31, &format!("{}:{}: {}", util::file_name(path), b.line + 1, m));
            }
        }
    }

    fn same(&self, file: &str, path: &str) -> bool {
        self.path(file) == path
    }

    /// the path of a file of the VM; the VM makes "mem://a" to "mem:/a"
    fn path(&self, file: &str) -> String {
        let f = if file.is_empty() { &self.main } else { file };
        match f.split_once(":/") {
            Some((s, r)) if s.len() > 1 && !r.starts_with('/') && s.bytes().all(|c| c.is_ascii_lowercase()) => format!("{s}://{r}"),
            _ => String::from(f),
        }
    }

    fn flush(&mut self, v: &mut View) {
        let o = self.vm.take_output();
        if !o.is_empty() {
            v.console.write_str(&o);
        }
        for (c, l) in core::mem::take(&mut self.host.logs) {
            v.say(c, &l);
        }
        for w in self.vm.take_warnings() {
            v.say(33, &format!("{}:{}", util::file_name(&w.file), w));
        }
    }

    pub fn pace(&self, v: &View) -> u32 {
        if v.st == St::Paused {
            return u32::MAX;
        }
        if self.active || !self.host.ready.is_empty() {
            return 1;
        }
        self.host.due.first().map_or(1, |d| (d.0.saturating_sub(self.host.clock) / MS).clamp(1, 250) as u32)
    }

    pub fn poll(&mut self, v: &mut View, now: u32) -> bool {
        if v.st == St::Paused {
            return false;
        }
        // the program's clock stands while it is stopped
        let d = if core::mem::take(&mut self.still) {
            self.release();
            0
        } else {
            now.wrapping_sub(self.seen)
        };
        self.seen = now;
        self.host.clock += d as u64 * MS;
        let end = plat::time_us() + BUDGET;
        loop {
            if self.active {
                let st = self.vm.run(&mut self.host, SLICE);
                self.flush(v);
                match st {
                    Status::Done(_) => self.active = false,
                    Status::Yielded => {}
                    Status::Paused(p) => {
                        self.paused(&p, v);
                        return true;
                    }
                    Status::Error(e) => {
                        self.failed(&e, v);
                        return true;
                    }
                }
            } else {
                match self.next(v) {
                    Ok(true) => {}
                    Ok(false) => return v.st == St::Off,
                    Err(e) => {
                        self.failed(&e, v);
                        return true;
                    }
                }
            }
            if plat::time_us() > end {
                return true;
            }
        }
    }

    /// the next invocation: a promise that was settled, a disk callback, a due timer; false: wait (or the end)
    fn next(&mut self, v: &mut View) -> Result<bool, Error> {
        if self.vm.wake().is_some() {
            self.active = true;
            return Ok(true);
        }
        let (f, args) = if let Some((pin, r)) = self.host.ready.pop_front() {
            let f = self.vm.pinned(pin);
            let a = disk_args(&mut self.vm, r);
            self.vm.unpin(pin);
            (f, a?)
        } else if let Some(&(at, id)) = self.host.due.first() {
            if at > self.host.clock {
                return Ok(false);
            }
            self.host.due.remove(&(at, id));
            let now = self.host.clock;
            let Some(tm) = self.host.timers.get_mut(&id) else { return Ok(true) };
            let f = match tm.fire {
                Fire::Call(pin) => self.vm.pinned(pin),
                Fire::Resolve(p, pin) => {
                    let x = self.vm.pinned(pin);
                    self.vm.resolve(p, x);
                    self.vm.unpin(pin);
                    self.host.timers.remove(&id);
                    return Ok(true);
                }
            };
            match tm.period {
                Some(p) => {
                    // a clock that fell behind skips the missed rounds
                    tm.at = tm.at.saturating_add(p);
                    if tm.at <= now {
                        tm.at = tm.at.saturating_add((now - tm.at) / p * p + p);
                    }
                    self.host.due.insert((tm.at, id));
                }
                None => {
                    if let Some(Tmr { fire: Fire::Call(pin), .. }) = self.host.timers.remove(&id) {
                        self.vm.unpin(pin);
                    }
                }
            }
            (f, Vec::new())
        } else {
            v.say(32, t("Das Programm ist fertig"));
            v.st = St::Off;
            return Ok(false);
        };
        self.vm.call_value(f, &args)?;
        self.active = true;
        Ok(true)
    }

    fn paused(&mut self, p: &script::Pause, v: &mut View) {
        v.st = St::Paused;
        self.still = true;
        v.reason = String::from(match p.reason {
            PauseReason::Breakpoint => t("Haltepunkt"),
            PauseReason::Step => t("Schritt"),
            PauseReason::Pause => t("Angehalten"),
        });
        if let Some(e) = &p.error {
            v.say(31, &tf("Die Bedingung des Haltepunkts ging nicht: {}", &[e]));
        }
        let fr = self.vm.frames();
        let n = fr.len();
        v.frames = fr
            .iter()
            .enumerate()
            .map(|(i, f)| Frame {
                id: i as i64,
                name: match f.func.as_str() {
                    "" if i + 1 == n => String::from(t("Hauptprogramm")),
                    "" => String::from(t("Modul")),
                    n => String::from(n),
                },
                path: self.path(&f.file),
                line: f.line as usize,
            })
            .collect();
        v.frame = 0;
        self.scopes(v);
        for i in 0..v.watches.len() {
            let e = v.watches[i].0.clone();
            v.watches[i].1 = self.eval(&e, 0);
        }
        v.news.push(News::At(self.path(&p.file), (p.line as usize).saturating_sub(1)));
    }

    fn failed(&mut self, e: &Error, v: &mut View) {
        let file = self.path(&e.file);
        v.say(31, &format!("{}:{}:{}: {}: {}", util::file_name(&file), e.line, e.col, t("Fehler"), e.msg));
        for x in e.trace.iter().take(20) {
            let f = if x.func.is_empty() { t("Hauptprogramm") } else { x.func.as_str() };
            v.say(90, &format!("  {} ({}:{})", f, util::file_name(&self.path(&x.file)), x.line));
        }
        v.news.push(News::Error(file, e.line as usize, e.col as usize, e.msg.clone()));
        v.st = St::Off;
    }

    pub fn pause(&mut self) {
        self.vm.request_pause();
    }

    pub fn step(&mut self, s: Step) {
        self.vm.step(match s {
            Step::Into => script::Step::Into,
            Step::Over => script::Step::Over,
            Step::Out => script::Step::Out,
        });
    }

    // what the window showed of the stop, or of another call, is no longer held
    fn release(&mut self) {
        for p in core::mem::take(&mut self.vals) {
            self.vm.unpin(p);
        }
    }

    fn var(&mut self, name: &str, x: Value) -> Var {
        let many = self.vm.list(x).map_or_else(|| matches!(x, Value::Map(_)) && !self.vm.children(x).is_empty(), |l| !l.is_empty());
        let kids = if many {
            let p = self.vm.pin(x);
            self.vals.push(p);
            self.vals.len() as u64
        } else {
            0
        };
        Var { name: String::from(name), value: self.vm.preview(x, 200), ty: String::from(self.vm.type_of(x)), kids }
    }

    // the scopes of the chosen call; their ids lie above every value's
    pub fn scopes(&mut self, v: &mut View) {
        self.release();
        let f = v.frame;
        let parts = [(t("Lokal"), self.vm.locals(f)), (t("Erfasst"), self.vm.upvalues(f)), (t("Global"), self.vm.frame_globals(f))];
        for (i, (name, l)) in parts.into_iter().enumerate() {
            if l.is_empty() {
                continue;
            }
            let id = (1 << 40) + i as u64;
            let vars: Vec<Var> = l.into_iter().filter(|(_, x)| i != 2 || !matches!(x, Value::Native(_))).map(|(n, x)| self.var(&n, x)).collect();
            v.vars.insert(id, vars);
            v.scopes.push(Scope { name: String::from(name), kids: id });
        }
    }

    pub fn expand(&mut self, id: u64, v: &mut View) {
        let Some(&p) = self.vals.get(id as usize - 1) else { return };
        let x = self.vm.pinned(p);
        let mut l = self.vm.children(x);
        let n = l.len();
        l.truncate(KIDS);
        let mut vars: Vec<Var> = l.into_iter().map(|(k, x)| self.var(&k, x)).collect();
        if n > KIDS {
            vars.push(Var { name: String::from("…"), value: tf("{} weitere", &[&format!("{}", n - KIDS)]), ..Var::default() });
        }
        v.vars.insert(id, vars);
    }

    /// its text alone (the console, a tooltip): the value is not held
    pub fn text(&mut self, e: &str, frame: usize) -> Var {
        match self.vm.eval(frame, e) {
            Ok(x) => Var { name: String::from(e), value: self.vm.preview(x, 200), ty: String::from(self.vm.type_of(x)), kids: 0 },
            Err(m) => Var { name: String::from(e), value: m, ty: String::from("!"), kids: 0 },
        }
    }

    /// a watch, its children can be opened; ty "!": why it has no value
    pub fn eval(&mut self, e: &str, frame: usize) -> Var {
        match self.vm.eval(frame, e) {
            Ok(x) => self.var(e, x),
            Err(m) => Var { name: String::from(e), value: m, ty: String::from("!"), kids: 0 },
        }
    }
}
