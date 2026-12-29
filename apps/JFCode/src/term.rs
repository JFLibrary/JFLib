// term -- the terminals of the panel: a shell of the system that lives as long as its tab, line by line
//
// The shell runs on pipes (lib/plat has no pseudo terminal), so it shows no prompt of its own and programs that draw
// the whole screen (vim, top) do not work in it.  After every line the app asks the shell for the exit code and the
// folder with a marked line of its own; that line ends the busy state and makes the prompt.  Variables, functions and
// the folder of the shell stay from line to line.  Ctrl+C ends the running command with its shell and starts a new
// shell in the same folder.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use ui::i18n::t;
use ui::*;

use crate::proc::Proc;
use crate::util;

/// the start of the marked line
const MARK: &str = "\u{1}JFC:";

pub struct Term {
    pub st: TermState,
    proc: Option<Proc>,
    pub cwd: String,
    pub name: String,
    busy: bool,
    /// output held back: it may be the start of the marked line
    rest: Vec<u8>,
    last: i32,
}

#[cfg(windows)]
const SHELL: (&str, &[&str]) = ("cmd.exe", &["/Q", "/K", "prompt $S"]);
#[cfg(not(windows))]
const SHELL: (&str, &[&str]) = ("bash", &["--noediting"]);

impl Term {
    pub fn new(cwd: &str, n: usize) -> Term {
        let mut t = Term { st: TermState::new(10_000), proc: None, cwd: String::from(cwd), name: format!("{} {}", shell_name(), n), busy: false, rest: Vec::new(), last: 0 };
        t.prompt();
        t
    }

    fn prompt(&mut self) {
        let dir = util::file_name(&self.cwd);
        let c = if self.last == 0 { 32 } else { 31 };
        self.st.set_prompt(&format!("\u{1b}[34m{}\u{1b}[0m \u{1b}[{}m❯\u{1b}[0m ", if dir.is_empty() { "/" } else { dir }, c));
        self.st.set_mode(TM_LINE);
        self.busy = false;
    }

    pub fn busy(&self) -> bool {
        self.busy
    }

    fn start(&mut self) -> bool {
        if self.proc.is_some() {
            return true;
        }
        let env = [("TERM", Some("dumb")), ("CLICOLOR_FORCE", Some("1")), ("CARGO_TERM_COLOR", Some("always")), ("GIT_PAGER", Some("cat")), ("PAGER", Some("cat"))];
        let r = Proc::start(SHELL.0, SHELL.1, &self.cwd, &env).or_else(|_| Proc::start("sh", &[], &self.cwd, &env));
        match r {
            Ok(p) => {
                self.proc = Some(p);
                true
            }
            Err(e) => {
                self.st.write_str(&format!("{e}\n"));
                false
            }
        }
    }

    /// a line for the shell
    pub fn submit(&mut self, line: &str) {
        if line.trim() == "clear" || line.trim() == "cls" {
            self.st.clear();
            return;
        }
        if line.trim().is_empty() || !self.start() {
            return;
        }
        self.busy = true;
        self.st.set_mode(TM_BUSY);
        let ask = if cfg!(windows) { String::from("echo \u{1}JFC:%errorlevel%:%cd%\r\n") } else { String::from("printf '\\001JFC:%s:%s\\n' \"$?\" \"$PWD\"\n") };
        if let Some(p) = &mut self.proc {
            // (stderr goes with stdout, so both keep their order)
            let nl = if cfg!(windows) { "\r\n" } else { "\n" };
            let l = if cfg!(windows) { format!("{line}{nl}") } else { format!("eval {} 2>&1 </dev/null\n", squote(line)) };
            p.send(l.as_bytes());
            p.send(ask.as_bytes());
        }
    }

    /// run a command as if it had been typed
    pub fn run(&mut self, line: &str) {
        self.st.write_str(&format!("\u{1b}[1m❯ {line}\u{1b}[0m\n"));
        self.submit(line);
    }

    /// Ctrl+C: the shell with everything it started ends, the next line starts a new one
    pub fn interrupt(&mut self) {
        if let Some(mut p) = self.proc.take() {
            p.kill();
        }
        self.rest.clear();
        self.last = 130;
        self.prompt();
    }

    pub fn poll(&mut self) -> bool {
        let Some(p) = &mut self.proc else { return false };
        let (mut out, mut err) = (core::mem::take(&mut self.rest), Vec::new());
        let any = p.poll(&mut out, &mut err);
        let ended = p.done();
        let had = !out.is_empty();
        let m = MARK.as_bytes();
        while let Some(i) = out.windows(m.len()).position(|w| w == m) {
            let Some(e) = out[i..].iter().position(|c| *c == b'\n') else { break };
            self.st.write(&out[..i]);
            let l = String::from_utf8_lossy(&out[i + m.len()..i + e]).into_owned();
            let l = l.trim_end_matches('\r');
            out.drain(..=i + e);
            if let Some((c, d)) = l.split_once(':') {
                self.last = c.trim().parse().unwrap_or(0);
                self.cwd = util::norm(d);
            }
            self.prompt();
        }
        // a marked line that is not complete waits for its rest
        let keep = out.iter().rposition(|c| *c == 1).unwrap_or(out.len());
        self.st.write(&out[..keep]);
        self.rest = out.split_off(keep);
        if !err.is_empty() {
            self.st.write(&err);
        }
        if ended.is_some() {
            self.proc = None;
            self.st.write_str(&format!("{}\n", t("[Die Shell hat sich beendet]")));
            self.last = 0;
            self.prompt();
        }
        any || had || ended.is_some()
    }

    /// Tab: names of the folder of the shell
    pub fn complete(&mut self, line: &str, caret: usize) {
        let a = line[..caret].rfind([' ', '"', '\'']).map_or(0, |i| i + 1);
        let w = &line[a..caret];
        let (dir, part) = w.rsplit_once('/').map_or(("", w), |(d, p)| (d, p));
        let base = if w.starts_with('/') { format!("{dir}/") } else { util::join(&self.cwd, dir) };
        let mut names: Vec<String> = Vec::new();
        plat::dir_list(&base, &mut |n, d, _| {
            if n.starts_with(part) && n != "." && n != ".." && (!n.starts_with('.') || part.starts_with('.')) {
                names.push(if d { format!("{n}/") } else { String::from(n) });
            }
        });
        names.sort_unstable();
        // the part all of them share
        let common = names.first().map_or(String::new(), |f| {
            let n = names.iter().fold(f.chars().count(), |n, x| f.chars().zip(x.chars()).take(n).take_while(|(a, b)| a == b).count());
            f.chars().take(n).collect()
        });
        if common.len() > part.len() || names.len() == 1 {
            let pre = &w[..w.len() - part.len()];
            self.st.complete_reply(&format!("{}{}{}{}", &line[..a], pre, common, &line[caret..]), &[] as &[&str]);
        } else if names.len() > 1 {
            self.st.complete_reply(line, &names);
        }
    }
}

pub fn shell_name() -> &'static str {
    if cfg!(windows) { "cmd" } else { "bash" }
}

fn squote(a: &str) -> String {
    format!("'{}'", a.replace('\'', "'\\''"))
}

/// the shell's words quoted
pub fn quote(a: &str) -> String {
    if !a.is_empty() && a.chars().all(|c| c.is_alphanumeric() || "-_./:=+,@%".contains(c)) {
        return String::from(a);
    }
    if cfg!(windows) { format!("\"{a}\"") } else { squote(a) }
}
