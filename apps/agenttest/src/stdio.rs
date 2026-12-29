// stdout of the sessions over stdin and stdout: every line is the protocol's, whatever the app
// asks of the system.  This program starts itself as an app that is headless and noisy
// (agenttest --noisy ARGS...): it notifies in App::init, sounds, notifies, sets its symbol, its
// progress and opens links from its buttons, and takes its symbol away at UIC_EXIT.  With
// --agent-json and --agent-mcp the dry runs' lines go to stderr; with --script and --shot they
// stay on stdout.

use alloc::{format, string::String, vec::Vec};

use agent_core::{json, Protocol, Value};
use plat::process::{Child, Command};
use ui::{pad, App, AppDesc, TaskbarProgress, Ui, BOX_V, EV_ACT, UIC_EXIT};

use crate::{modern, Checks};

const DESC: AppDesc = AppDesc { title: "Noisy", w: 320, h: 400, ..AppDesc::NONE };

/// a button's label, what it asks for, the lines the dry runs print
type Noise = (&'static str, fn(&mut Ui), &'static [&'static str]);
const NOISE: &[Noise] = &[
    ("Sound", |ui| _ = ui.beep(plat::audio::SOUND_INFO), &["sound: information"]),
    ("Notification", |ui| _ = ui.notify("Clicked", "", None), &["tray: notify 2 title=Clicked"]),
    ("Symbol", |ui| _ = ui.tray_set(None, "Noisy", &[]), &["tray: set "]),
    ("Progress", |ui| _ = ui.taskbar_progress(TaskbarProgress::Normal(0.5)), &["taskbar: progress "]),
    ("Links", links, &["ui_open_url: ", "ui_open_folder: ", "ui_default_browser_request"]),
    // (its dry run, jfgui_OPEN_DRYRUN, exists on these two; elsewhere a browser would open)
    #[cfg(any(windows, target_os = "linux"))]
    ("Link without the UI", |_| _ = plat::open_url("https://example.org/"), &["plat_open_url: "]),
    ("The app's own line", |_| plat::write_stdout(b"own line\n"), &["own line"]),
];
const AT_START: &str = "tray: notify 1 title=Started";
const AT_EXIT: &str = "tray: remove";

fn links(ui: &mut Ui) {
    ui.open_url("https://example.org/");
    ui.open_folder("folder");
    _ = ui.default_browser_request();
}

struct Noisy;
impl App for Noisy {
    fn init(&mut self, ui: &mut Ui) -> bool {
        ui.notify("Started", "", None);
        true
    }
    fn frame(&mut self, ui: &mut Ui) {
        ui.box_begin(0, BOX_V | pad(8), 4);
        for (k, (label, ask, _)) in NOISE.iter().enumerate() {
            if ui.button(1 + k as u32, label) & EV_ACT != 0 {
                ask(ui);
            }
        }
        ui.box_end();
    }
    fn command(&mut self, ui: &mut Ui, id: u32, _arg: u32) -> bool {
        if id == UIC_EXIT {
            ui.tray_remove();
        }
        id == UIC_EXIT
    }
}

/// agenttest --noisy ARGS...
pub fn noisy() -> i32 {
    ui::run(&DESC, &mut Noisy, &style::STYLE)
}

/// how long one run may take
const LIMIT_US: u64 = 30_000_000;

struct Run {
    child: Child,
    out: Vec<u8>,
    err: Vec<u8>,
    /// how much of `out` is read as answers
    seen: usize,
    until: u64,
}

impl Run {
    fn start(args: &[&str]) -> Option<Run> {
        let exe = plat::current_exe()?;
        let args: Vec<&str> = ["--noisy"].iter().chain(args).copied().collect();
        let env = [("jfgui_OPEN_DRYRUN", Some("1")), ("jfgui_SOUNDS", None)];
        let child = Command { program: &exe, args: &args, cwd: None, env: &env }.spawn().ok()?;
        Some(Run { child, out: Vec::new(), err: Vec::new(), seen: 0, until: plat::time_us() + LIMIT_US })
    }

    // what the program wrote so far
    fn read(&mut self) {
        let mut buf = [0u8; 4096];
        while let Ok(Some(n @ 1..)) = self.child.read_stdout(&mut buf) {
            self.out.extend_from_slice(&buf[..n]);
        }
        while let Ok(Some(n @ 1..)) = self.child.read_stderr(&mut buf) {
            self.err.extend_from_slice(&buf[..n]);
        }
    }

    // a request -> its answer: the next line that is JSON (`end` returns the others too)
    fn ask(&mut self, request: &Value) -> Option<Value> {
        let line = json::stringify(request).ok()? + "\n";
        let mut rest = line.as_bytes();
        while !rest.is_empty() && plat::time_us() < self.until {
            match self.child.write_stdin(rest).ok()? {
                Some(n) => rest = &rest[n..],
                None => plat::sleep_ms(1),
            }
        }
        while plat::time_us() < self.until {
            self.read();
            while let Some(n) = self.out[self.seen..].iter().position(|b| *b == b'\n') {
                let line = self.seen..self.seen + n;
                self.seen += n + 1;
                if let Ok(answer) = json::parse(&self.out[line]) {
                    return Some(answer);
                }
            }
            plat::sleep_ms(1);
        }
        None
    }

    // no more input -> the exit code (None: it did not end in time), stdout, stderr
    fn end(mut self) -> (Option<i32>, String, String) {
        self.child.close_stdin();
        let code = loop {
            self.read();
            if let Ok(Some(code)) = self.child.try_wait() {
                break Some(code);
            }
            if plat::time_us() >= self.until {
                break None;
            }
            plat::sleep_ms(1);
        };
        self.read();
        (code, String::from_utf8_lossy(&self.out).into_owned(), String::from_utf8_lossy(&self.err).into_owned())
    }
}

// actions/execute, or the MCP tool for it -> the result's revision
fn execute(run: &mut Run, protocol: Protocol, action: &str, input: Value, revision: Option<u64>) -> Option<u64> {
    let mut params = Value::object([("action", Value::string(action)), ("input", input)]);
    if let Some(revision) = revision {
        params.insert("expectedRevision", Value::u64(revision));
    }
    let request = match protocol {
        Protocol::Json => crate::request("actions/execute", params),
        Protocol::Mcp => {
            let call = Value::object([("name", Value::string("jfgui.actions.execute")), ("arguments", params)]);
            crate::request("tools/call", modern(call, "2026-07-28"))
        }
    };
    let answer = run.ask(&request)?;
    let result = answer.get("result")?;
    let result = match protocol {
        Protocol::Json => result,
        Protocol::Mcp => result.get("structuredContent")?.get("data")?,
    };
    result.get("revision")?.as_u64()
}

// every line the dry runs print for the buttons stands at the start of a line of text
fn has_all(text: &str) -> bool {
    NOISE.iter().flat_map(|n| n.2).chain([&AT_START]).all(|want| {
        let found = text.lines().any(|line| line.starts_with(want));
        if !found {
            plat::write_stderr(format!("  missing: {want}\n").as_bytes());
        }
        found
    })
}

fn session(checks: &mut Checks, protocol: Protocol) {
    let (name, flag) = match protocol {
        Protocol::Json => ("json", "--agent-json"),
        Protocol::Mcp => ("mcp", "--agent-mcp"),
    };
    let Some(mut run) = Run::start(&[flag]) else {
        return checks.check(&format!("stdio_{name}_starts"), false);
    };
    let mut revision = execute(&mut run, protocol, "ui.state", Value::object([]), None);
    for id in 1..=NOISE.len() as u64 {
        if revision.is_some() {
            revision = execute(&mut run, protocol, "ui.click", Value::object([("id", Value::u64(id))]), revision);
        }
        checks.check(&format!("stdio_{name}_click_{id}"), revision.is_some());
    }
    let (code, out, err) = run.end();
    checks.check(&format!("stdio_{name}_ends"), code == Some(0));
    let stray: Vec<&str> = out.lines().filter(|line| json::parse(line.as_bytes()).is_err()).collect();
    for line in &stray {
        plat::write_stderr(format!("  on stdout: {line}\n").as_bytes());
    }
    checks.check(&format!("stdio_{name}_stdout_is_protocol_only"), stray.is_empty());
    checks.check(&format!("stdio_{name}_one_line_per_request"), out.lines().count() == 1 + NOISE.len());
    checks.check(&format!("stdio_{name}_dry_run_on_stderr"), has_all(&err) && err.lines().any(|line| line == AT_EXIT));
}

pub fn stdio_checks(checks: &mut Checks) {
    session(checks, Protocol::Json);
    session(checks, Protocol::Mcp);
    // scripts and pictures: on stdout, as people and tests read them
    let file = |ext: &str| format!("{}/jfgui-agenttest-{}.{ext}", plat::temp_dir().unwrap_or_default(), plat::process_id());
    let (script, picture) = (file("uis"), file("png"));
    let clicks: String = (1..=NOISE.len()).map(|id| format!("click #{id}\n")).collect();
    checks.check("stdio_script_written", plat::write_file(&script, clicks.as_bytes()));
    let run = Run::start(&["--script", &script]).map(Run::end);
    checks.check("stdio_script_prints_on_stdout", run.is_some_and(|(code, out, err)| code == Some(0) && has_all(&out) && err.is_empty()));
    let run = Run::start(&["--shot", &picture]).map(Run::end);
    checks.check(
        "stdio_shot_prints_on_stdout",
        run.is_some_and(|(code, out, err)| code == Some(0) && out.starts_with(AT_START) && out.contains("\nwrote ") && err.is_empty()),
    );
    plat::delete(&script);
    plat::delete(&picture);
}
