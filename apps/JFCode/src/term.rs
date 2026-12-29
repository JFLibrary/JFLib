// term -- the terminals of the panel: a shell of the system in a pseudo terminal (plat::process::Command::spawn_pty) on
// a screen of its own (ui.vt), so programs like vim, less and top work as in any terminal
//
//   Term::new(folder, n, shell)      n: its number; shell: the setting, "" the system's
//   t.laid(cols, rows)               the screen has its size: the first time the shell starts, later it hears of it
//   t.poll() -> bool                 output onto the screen, keys to the shell; true when something came.  A thread of
//                                    the pseudo terminal wakes the window (UIC_WAKE), so nobody asks on a timer
//   t.flush()                        what was typed goes to the shell (after ui.vt)
//   t.run(text)                      as if pasted and Enter pressed (once the shell showed its prompt)
//   app_key                          the shortcuts that stay JFCode's while a terminal has the focus
//   place_at(text, byte)             the file and place, or the address, somebody clicked on

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use plat::process::{Command, Pty, find};
use ui::i18n::{t, tf};
use ui::*;

use crate::util;

pub struct Term {
    pub st: VtState,
    pty: Option<Pty>,
    /// typed, but not taken by the shell yet
    queue: Vec<u8>,
    /// for the first prompt
    later: String,
    buf: Vec<u8>,
    dir: String,
    shell: (String, Vec<String>),
    n: usize,
    /// the shell ended with this code (or could not start)
    pub end: Option<i32>,
    started: bool,
}

/// the lines above the screen that are kept
const SCROLLBACK: usize = 10_000;

// the program and its arguments: the setting, $JFCODE_SHELL (tests), else the user's shell
fn shell(set: &str) -> (String, Vec<String>) {
    let own = if set.trim().is_empty() { plat::env("JFCODE_SHELL").unwrap_or_default() } else { String::from(set) };
    let mut words = util::words(&own).into_iter();
    if let Some(p) = words.next() {
        return (p, words.collect());
    }
    if cfg!(windows) {
        let p = ["pwsh", "powershell"].into_iter().find(|p| find(p).is_some());
        return p.map_or((String::from("cmd.exe"), Vec::new()), |p| (String::from(p), alloc::vec![String::from("-NoLogo")]));
    }
    let user = plat::env("SHELL").filter(|s| plat::file_exists(s) == 1);
    let p = user.or_else(|| find("bash")).unwrap_or_else(|| String::from("sh"));
    // (macOS opens terminals with login shells: the PATH comes from the profile)
    (p, if cfg!(target_os = "macos") { alloc::vec![String::from("-l")] } else { Vec::new() })
}

impl Term {
    pub fn new(dir: &str, n: usize, set: &str) -> Term {
        let mut st = VtState::new(SCROLLBACK);
        st.app_key = Some(app_key);
        Term { st, pty: None, queue: Vec::new(), later: String::new(), buf: Vec::new(), dir: String::from(dir), shell: shell(set), n, end: None, started: false }
    }

    pub fn laid(&mut self, cols: u16, rows: u16) {
        if let Some(p) = &mut self.pty {
            let _ = p.resize(cols, rows);
        }
        if self.started {
            return;
        }
        self.started = true;
        let args: Vec<&str> = self.shell.1.iter().map(|a| a.as_str()).collect();
        // (a folder of plat's virtual files is none for a program)
        let cwd = (!self.dir.is_empty() && !self.dir.contains("://")).then_some(self.dir.as_str());
        let env = [("TERM_PROGRAM", Some("JFCode")), ("TERM_PROGRAM_VERSION", Some(env!("CARGO_PKG_VERSION")))];
        match (Command { program: &self.shell.0, args: &args, cwd, env: &env }).spawn_pty(cols, rows) {
            Ok(p) => self.pty = Some(p),
            Err(e) => {
                let s = match e {
                    2 => tf("{} ist nicht installiert oder nicht im PATH", &[&self.shell.0]),
                    50 if cfg!(windows) => String::from(t("Das Terminal braucht Windows 10 ab Version 1809")),
                    e => tf("{} lässt sich nicht starten (Fehler {})", &[&self.shell.0, &format!("{e}")]),
                };
                self.st.write(format!("\u{1b}[31m{s}\u{1b}[0m\r\n").as_bytes());
                self.end = Some(-1);
            }
        }
    }

    /// a program runs in it (not the shell alone)
    pub fn busy(&self) -> bool {
        self.pty.as_ref().is_some_and(|p| p.foreground().is_some())
    }

    /// something typed waits for the shell to take it
    pub fn waits(&self) -> bool {
        !self.queue.is_empty()
    }

    pub fn flush(&mut self) {
        let mut b = self.st.take_input();
        self.queue.append(&mut b);
        let Some(p) = &mut self.pty else {
            self.queue.clear();
            return;
        };
        while !self.queue.is_empty() {
            match p.write(&self.queue) {
                Ok(0) => return,
                Ok(n) => drop(self.queue.drain(..n)),
                Err(_) => self.queue.clear(),
            }
        }
    }

    pub fn run(&mut self, text: &str) {
        self.later.push_str(text);
        self.later.push('\n');
        if self.pty.is_some() && !self.st.text().is_empty() {
            self.type_later();
        }
    }

    fn type_later(&mut self) {
        for l in core::mem::take(&mut self.later).lines() {
            self.st.paste(l);
            self.queue.append(&mut self.st.take_input());
            self.queue.push(b'\r');
        }
        self.flush();
    }

    pub fn poll(&mut self) -> bool {
        let Some(p) = &mut self.pty else { return false };
        self.buf.clear();
        let any = p.read(&mut self.buf);
        if any {
            self.st.write(&self.buf);
        }
        let end = p.ended();
        if any && !self.later.is_empty() {
            self.type_later();
        } else {
            self.flush();
        }
        if let Some(c) = end {
            self.pty = None;
            self.end = Some(c);
            if c != 0 {
                self.st.write(format!("\r\n\u{1b}[0;31m{}\u{1b}[0m\r\n", tf("[Die Shell hat sich beendet, Code {}]", &[&format!("{c}")])).as_bytes());
            }
        }
        any || end.is_some()
    }

    /// the folder the shell is in now (where the system tells), else the one it began in
    pub fn cwd(&self) -> String {
        let now = self.pty.as_ref().filter(|_| cfg!(target_os = "linux")).and_then(|p| plat::fs::read_link(&format!("/proc/{}/cwd", p.id())));
        now.map_or_else(|| self.dir.clone(), |d| util::norm(&d))
    }

    /// what runs in it, and its number
    pub fn name(&self) -> String {
        let comm = |id: u32| plat::read_file(&format!("/proc/{id}/comm")).map(|b| String::from(String::from_utf8_lossy(&b).trim()));
        let fg = self.pty.as_ref().filter(|_| cfg!(target_os = "linux")).and_then(|p| p.foreground()).and_then(comm).filter(|s| !s.is_empty());
        let shell = util::file_name(&self.shell.0);
        format!("{}: {}", self.n, fg.as_deref().unwrap_or(shell.strip_suffix(".exe").unwrap_or(shell)))
    }
}

/// The keys that stay JFCode's: Ctrl+Shift+.. (but copying, pasting and scrolling), Ctrl+`, the zoom and the settings
/// always; the function keys and Ctrl+PgUp / PgDn while no program draws the whole screen.  Everything else is the shell's.
fn app_key(key: u32, full: bool) -> bool {
    const CS: u32 = MOD_CTRL | MOD_SHIFT;
    let (vk, m) = (key & 0xFFFF, key >> 16);
    match (m, vk) {
        (CS, VK_C | 0x56 | VK_UP | VK_DOWN) => false,
        (CS, _) => true,
        (MOD_CTRL, VK_OEM_3 | VK_OEM_PLUS | VK_OEM_MINUS | VK_OEM_COMMA) => true,
        (MOD_CTRL, VK_NEXT | VK_PRIOR) => !full,
        _ => !full && (VK_F1..VK_F1 + 12).contains(&vk) && m & MOD_ALT == 0,
    }
}

/// what a click in a line of text points at
#[derive(Debug, PartialEq)]
pub enum Place<'a> {
    Url(&'a str),
    /// line and column from 1, 0: not named
    File(&'a str, usize, usize),
}

/// the address, or the file with its line and column, around byte `at`: "src/a.rs:3:5", "a.py:7:", "File "a.py", line 3"
pub fn place_at(text: &str, at: usize) -> Option<Place<'_>> {
    let ends = |c: char| c.is_whitespace() || "\"'`<>()[]{}|,;│".contains(c);
    let at = at.min(text.len());
    let a = text[..at].char_indices().rev().find(|c| ends(c.1)).map_or(0, |(i, c)| i + c.len_utf8());
    let b = text[at..].find(ends).map_or(text.len(), |i| at + i);
    let w = text[a..b].trim_end_matches([':', '.']);
    if w.is_empty() {
        return None;
    }
    if w.starts_with("http://") || w.starts_with("https://") {
        return Some(Place::Url(w));
    }
    let num = |s: &str| s.parse::<usize>().ok().filter(|_| s.len() < 9);
    if let Some((p, l, c)) = crate::tasks::place(w) {
        return Some(Place::File(p, l, c));
    }
    if let Some((p, l)) = w.rsplit_once(':')
        && let Some(l) = num(l)
    {
        return Some(Place::File(p, l, 0));
    }
    // Python: File "a.py", line 3
    let l = text[b..].strip_prefix("\", line ").and_then(|r| num(r.split(|c: char| !c.is_ascii_digit()).next().unwrap_or("")));
    Some(Place::File(w, l.unwrap_or(0), 0))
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
