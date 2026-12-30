// A program in a terminal of its own (Command::spawn_pty): a pseudo terminal on Linux and macOS, a
// pseudo console on Windows (ConPTY, from Windows 10 1809).  The program sees a real terminal: it
// asks its size, draws the whole screen, reads single keys, gets Ctrl+C as a signal.  What it
// writes are the bytes for a terminal screen (ui.vt shows them), what the user types goes the
// other way.
//
// One small thread per terminal waits for output and for the end, keeps up to ROOM bytes and wakes
// the window loop (plat::wake -> UIC_WAKE), so an app needs no timer for a terminal nobody uses; a
// program that writes faster than the app reads waits, as at any terminal.
use alloc::{sync::Arc, vec, vec::Vec};
use core::sync::atomic::{AtomicBool, Ordering};
use super::{native, Command};
use crate::sync::{Condvar, Mutex};

/// output kept until the app reads it
const ROOM: usize = 256 << 10;

#[derive(Default)]
struct Shared {
    data: Mutex<Vec<u8>>,
    room: Condvar,
    /// the program ended and all of its output is in data
    end: AtomicBool,
    /// the Pty goes: output is read and dropped
    closed: AtomicBool,
}

/// A program running in a terminal of its own (Command::spawn_pty).  Dropping it hangs up: the
/// program and what runs in the foreground get the signal of a closed terminal and are ended when
/// they stay (Windows: all of its processes are ended).
pub struct Pty {
    tty: native::Tty,
    shared: Arc<Shared>,
    reader: Option<crate::Thread>,
    size: (u16, u16),
}

fn pump(mut r: native::Reader, s: &Shared) {
    let mut b = vec![0u8; 16384];
    loop {
        let n = r.read(&mut b);
        if n == 0 { break; }
        if s.closed.load(Ordering::Acquire) {
            // (Windows: the console ends only while somebody reads)
            if cfg!(windows) { continue; }
            break;
        }
        let mut g = s.data.lock();
        let first = g.is_empty();
        g.extend_from_slice(&b[..n]);
        if first { crate::wake(); }
        while g.len() >= ROOM && !s.closed.load(Ordering::Acquire) { g = s.room.wait(g); }
    }
    s.end.store(true, Ordering::Release);
    crate::wake();
}

pub(super) fn start(c: &Command<'_>, cols: u16, rows: u16) -> Result<Pty, u32> {
    let size = (cols.clamp(1, 9999), rows.clamp(1, 9999));
    // what this process inherited from a terminal of its own does not describe the new one
    let mut env: Vec<(&str, Option<&str>)> = ["TMUX", "TMUX_PANE", "STY", "WINDOWID", "VTE_VERSION", "TERM_PROGRAM", "TERM_PROGRAM_VERSION", "KITTY_WINDOW_ID", "WT_SESSION", "LINES", "COLUMNS"]
        .iter().map(|k| (*k, None)).collect();
    if !cfg!(windows) { env.extend([("TERM", Some("xterm-256color")), ("COLORTERM", Some("truecolor"))]); }
    env.retain(|e| !c.env.iter().any(|x| x.0 == e.0));
    env.extend_from_slice(c.env);
    let c = Command { program: c.program, args: c.args, cwd: c.cwd, env: &env };
    let (tty, r) = native::spawn_tty(&c, size.0, size.1)?;
    let shared: Arc<Shared> = Arc::default();
    let s = shared.clone();
    // (without its thread the program would wait for a reader for ever: dropping tty ends it)
    let reader = crate::thread_spawn(128 << 10, alloc::boxed::Box::new(move || pump(r, &s))).ok_or(if cfg!(windows) { 8u32 } else { 11 })?;
    Ok(Pty { tty, shared, reader: Some(reader), size })
}

impl Pty {
    /// Append the output that came since the last call to out, without waiting -> whether there
    /// was any.  plat::wake is called when output begins to wait and when the program ended.
    pub fn read(&mut self, out: &mut Vec<u8>) -> bool {
        let mut g = self.shared.data.lock();
        if g.is_empty() { return false; }
        if out.is_empty() { core::mem::swap(out, &mut *g); } else { out.extend_from_slice(&g); g.clear(); }
        drop(g);
        self.shared.room.notify_all();
        true
    }
    /// Type bytes into the terminal, as many as it takes now -> how many (0: the program does not
    /// read, try the rest later); Err once the terminal is gone.
    pub fn write(&mut self, bytes: &[u8]) -> Result<usize, u32> {
        if bytes.is_empty() { return Ok(0); }
        self.tty.write(bytes)
    }
    /// Tell the program the size of its screen in characters (SIGWINCH); nothing when it is the
    /// size already.
    pub fn resize(&mut self, cols: u16, rows: u16) -> Result<(), u32> {
        let size = (cols.clamp(1, 9999), rows.clamp(1, 9999));
        if size == self.size { return Ok(()); }
        self.tty.resize(size.0, size.1)?;
        self.size = size;
        Ok(())
    }
    /// The size of the screen: columns, rows.
    pub fn size(&self) -> (u16, u16) { self.size }
    /// The program's exit code once it ended and read gave all of its output; signals map to
    /// 128 + signal.  Programs it left in the background do not count.
    pub fn ended(&mut self) -> Option<i32> {
        // (first the flag, then the data: what came before the flag is in data)
        if !self.shared.end.load(Ordering::Acquire) || !self.shared.data.lock().is_empty() { return None; }
        self.tty.try_wait().unwrap_or(Some(-1))
    }
    /// The program's process id (as plat::process_alive takes it).
    pub fn id(&self) -> u32 { self.tty.id() }
    /// What runs in the foreground instead of the program itself: the process group a shell gave
    /// the terminal to (Windows: another process of this terminal); None while the shell waits
    /// for a command.
    pub fn foreground(&self) -> Option<u32> { self.tty.foreground() }
}

impl Drop for Pty {
    fn drop(&mut self) {
        self.shared.closed.store(true, Ordering::Release);
        drop(self.shared.data.lock()); // (the thread is in its wait or sees the flag)
        self.shared.room.notify_all();
        self.tty.hangup();
        if let Some(t) = self.reader.take() { t.join(); }
    }
}
