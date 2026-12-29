// proc -- child processes without threads: the app's timer polls their pipes (plat::process reads never wait)
//
//   Proc::start(program, args, cwd, env) -> Result<Proc, String>
//   p.poll(&mut out, &mut err) -> bool     what came since the last poll; true when there was something
//   p.send(bytes)                          to its standard input, as much as it takes now, the rest at the next poll
//   p.done() -> Option<i32>                ended and everything read
//   Lines::feed(bytes, |line| ..)          whole lines out of a stream, without ANSI colours

use alloc::string::String;
use alloc::vec::Vec;

use plat::process::{Child, Command};
use ui::i18n::tf;

use crate::util;

pub struct Proc {
    child: Child,
    queue: Vec<u8>,
    out_open: bool,
    err_open: bool,
    code: Option<i32>,
    /// polls without data since it ended (a grandchild may keep the pipes open)
    idle: u32,
}

/// read per poll at most: a chatty program must not hold the window
const CHUNK: usize = 1 << 20;

impl Proc {
    pub fn start(program: &str, args: &[&str], cwd: &str, env: &[(&str, Option<&str>)]) -> Result<Proc, String> {
        let c = Command { program, args, cwd: (!cwd.is_empty()).then_some(cwd), env };
        match c.spawn() {
            Ok(child) => Ok(Proc { child, queue: Vec::new(), out_open: true, err_open: true, code: None, idle: 0 }),
            Err(2) => Err(tf("{} ist nicht installiert oder nicht im PATH", &[program])),
            Err(13) => Err(tf("{} darf nicht gestartet werden (keine Rechte)", &[program])),
            Err(e) => Err(tf("{} lässt sich nicht starten (Fehler {})", &[program, &alloc::format!("{e}")])),
        }
    }

    pub fn poll(&mut self, out: &mut Vec<u8>, err: &mut Vec<u8>) -> bool {
        self.flush();
        let mut any = false;
        let mut b = [0u8; 16384];
        let mut total = 0;
        while self.out_open && total < CHUNK {
            match self.child.read_stdout(&mut b) {
                Ok(Some(0)) | Err(_) => self.out_open = false,
                Ok(Some(n)) => {
                    out.extend_from_slice(&b[..n]);
                    total += n;
                    any = true;
                }
                Ok(None) => break,
            }
        }
        while self.err_open && total < 2 * CHUNK {
            match self.child.read_stderr(&mut b) {
                Ok(Some(0)) | Err(_) => self.err_open = false,
                Ok(Some(n)) => {
                    err.extend_from_slice(&b[..n]);
                    total += n;
                    any = true;
                }
                Ok(None) => break,
            }
        }
        if self.code.is_none() {
            self.code = self.child.try_wait().unwrap_or(Some(-1));
        }
        self.idle = if any || self.code.is_none() { 0 } else { self.idle + 1 };
        any
    }

    fn flush(&mut self) {
        while !self.queue.is_empty() {
            match self.child.write_stdin(&self.queue) {
                Ok(Some(n)) if n > 0 => {
                    self.queue.drain(..n);
                }
                Ok(_) => return,
                Err(_) => {
                    self.queue.clear();
                    return;
                }
            }
        }
    }

    pub fn send(&mut self, b: &[u8]) {
        self.queue.extend_from_slice(b);
        self.flush();
    }

    /// everything of send() is with the program
    pub fn sent(&self) -> bool {
        self.queue.is_empty()
    }

    /// the end of its standard input
    pub fn close(&mut self) {
        self.child.close_stdin();
    }

    /// ended and its output read
    pub fn done(&self) -> Option<i32> {
        if (!self.out_open && !self.err_open) || self.idle > 20 { self.code } else { None }
    }

    pub fn kill(&mut self) {
        self.child.terminate();
    }
}

/// whole lines out of a stream
#[derive(Default)]
pub struct Lines {
    buf: Vec<u8>,
    /// so much of buf has no line end
    seen: usize,
}

/// a line without an end (a progress bar) comes in pieces of this size
const LINE_MAX: usize = 64 << 10;

/// the length of the first piece of b (longer than LINE_MAX): it ends neither in a colour nor in a character
fn whole(b: &[u8]) -> usize {
    let mut n = LINE_MAX;
    if let Some(i) = b[LINE_MAX - 64..LINE_MAX].iter().rposition(|c| *c == 0x1b) {
        let i = LINE_MAX - 64 + i;
        let open = match &b[i + 1..LINE_MAX] {
            [] => true,
            [b'[', r @ ..] => !r.iter().any(|c| (0x40..0x7f).contains(c)),
            _ => false,
        };
        if open {
            n = i;
        }
    }
    (0..3).fold(n, |n, _| if b[n] & 0xC0 == 0x80 { n - 1 } else { n })
}

impl Lines {
    pub fn feed(&mut self, b: &[u8], mut f: impl FnMut(&str)) {
        self.buf.extend_from_slice(b);
        let (mut a, mut from) = (0, self.seen);
        while let Some(i) = self.buf[from..].iter().position(|c| *c == b'\n') {
            let l = String::from_utf8_lossy(&self.buf[a..from + i]);
            f(&util::strip_ansi(l.trim_end_matches('\r')));
            a = from + i + 1;
            from = a;
        }
        while self.buf.len() - a > LINE_MAX {
            let n = whole(&self.buf[a..]);
            f(&util::strip_ansi(&String::from_utf8_lossy(&self.buf[a..a + n])));
            a += n;
        }
        self.buf.drain(..a);
        self.seen = self.buf.len();
    }

    /// the rest without a line end
    pub fn end(&mut self, mut f: impl FnMut(&str)) {
        if !self.buf.is_empty() {
            let b = core::mem::take(&mut self.buf);
            self.seen = 0;
            f(&util::strip_ansi(&String::from_utf8_lossy(&b)));
        }
    }
}

/// a program to its end, without its output shown (git)
pub struct Quiet {
    pub p: Proc,
    pub out: Vec<u8>,
    pub err: Vec<u8>,
}

impl Quiet {
    pub fn start(program: &str, args: &[&str], cwd: &str) -> Result<Quiet, String> {
        // (git: no pager, no question for a password)
        let env = [("GIT_TERMINAL_PROMPT", Some("0")), ("GIT_PAGER", Some("cat")), ("LC_ALL", Some("C.UTF-8"))];
        Ok(Quiet { p: Proc::start(program, args, cwd, &env)?, out: Vec::new(), err: Vec::new() })
    }

    /// Some(exit code) once it ended
    pub fn poll(&mut self) -> Option<i32> {
        self.p.poll(&mut self.out, &mut self.err);
        self.p.done()
    }
}
