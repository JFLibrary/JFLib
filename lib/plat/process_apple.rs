// macOS and iOS child processes through posix_spawn (docs/APPLE.md): no fork in a process with threads.
// A child gets its pipes on 0, 1 and 2, a process group of its own (killed as one, as on Linux),
// SIGPIPE back at its default and no blocked signals, and none of this process's other descriptors
// (POSIX_SPAWN_CLOEXEC_DEFAULT).  posix_spawn reports a failed exec itself.  iOS allows no child
// processes: there every start fails with the system's error.
use alloc::{format, string::String, vec::Vec};
use core::ffi::{c_char, c_int, c_void};
use super::Command;

type SpawnObj = *mut c_void; // posix_spawn_file_actions_t / posix_spawnattr_t: pointers on Darwin

#[link(name = "System")]
unsafe extern "C" {
    fn posix_spawn(pid: *mut c_int, path: *const c_char, actions: *const SpawnObj, attr: *const SpawnObj,
                   argv: *const *const c_char, envp: *const *const c_char) -> c_int;
    fn posix_spawn_file_actions_init(a: *mut SpawnObj) -> c_int;
    fn posix_spawn_file_actions_destroy(a: *mut SpawnObj) -> c_int;
    fn posix_spawn_file_actions_adddup2(a: *mut SpawnObj, fd: c_int, new: c_int) -> c_int;
    fn posix_spawn_file_actions_addopen(a: *mut SpawnObj, fd: c_int, path: *const c_char, flags: c_int, mode: u16) -> c_int;
    fn posix_spawn_file_actions_addchdir_np(a: *mut SpawnObj, path: *const c_char) -> c_int;
    fn posix_spawnattr_init(a: *mut SpawnObj) -> c_int;
    fn posix_spawnattr_destroy(a: *mut SpawnObj) -> c_int;
    fn posix_spawnattr_setflags(a: *mut SpawnObj, flags: i16) -> c_int;
    fn posix_spawnattr_setsigdefault(a: *mut SpawnObj, set: *const u32) -> c_int;
    fn posix_spawnattr_setsigmask(a: *mut SpawnObj, set: *const u32) -> c_int;
    fn execve(path: *const c_char, argv: *const *const c_char, envp: *const *const c_char) -> c_int;
    fn waitid(idtype: c_int, id: u32, info: *mut u8, options: c_int) -> c_int;
    fn waitpid(pid: c_int, status: *mut c_int, options: c_int) -> c_int;
    fn kill(pid: c_int, sig: c_int) -> c_int;
    fn geteuid() -> u32;
    fn access(path: *const c_char, mode: c_int) -> c_int;
    fn signal(sig: c_int, handler: usize) -> usize;
    fn posix_openpt(flags: c_int) -> c_int;
    fn grantpt(fd: c_int) -> c_int;
    fn unlockpt(fd: c_int) -> c_int;
    fn ptsname_r(fd: c_int, buf: *mut c_char, n: usize) -> c_int;
    fn ioctl(fd: c_int, req: core::ffi::c_ulong, ...) -> c_int;
    fn tcgetattr(fd: c_int, t: *mut [u64; 9]) -> c_int;
    fn tcsetattr(fd: c_int, how: c_int, t: *const [u64; 9]) -> c_int;
    #[cfg_attr(target_arch = "x86_64", link_name = "select$1050")]
    fn select(n: c_int, r: *mut u32, w: *mut u32, e: *mut u32, timeout: *mut c_void) -> c_int;
}

const POSIX_SPAWN_SETPGROUP: i16 = 0x0002;
const POSIX_SPAWN_SETSIGDEF: i16 = 0x0004;
const POSIX_SPAWN_SETSIGMASK: i16 = 0x0008;
const POSIX_SPAWN_SETSID: i16 = 0x0400;
const POSIX_SPAWN_CLOEXEC_DEFAULT: i16 = 0x4000;
const SIGPIPE: c_int = 13;
const SIGKILL: c_int = 9;
const SIG_DFL: usize = 0;
const SIG_IGN: usize = 1;
const F_SETFD: c_int = 2;
const F_SETFL: c_int = 4;
const F_DUPFD_CLOEXEC: c_int = 67;
const FD_CLOEXEC: c_int = 1;
const O_NONBLOCK: c_int = 4;
const O_RDWR: c_int = 2;
const P_PID: c_int = 1;
const WEXITED: c_int = 0x04;
const WNOHANG: c_int = 0x01;
const WNOWAIT: c_int = 0x20;
const EINTR: i32 = 4;
const EAGAIN: i32 = 35;
const X_OK: c_int = 1;

use crate::apple::ffi;

struct Fd(i32);
impl Drop for Fd {
    fn drop(&mut self) {
        // SAFETY: exclusively owned descriptor.
        if self.0 >= 0 { unsafe { ffi::close(self.0); } }
    }
}
fn pipe() -> Result<(Fd, Fd), u32> {
    let mut pair = [-1i32; 2];
    // SAFETY: pipe writes two descriptors; both are made close-on-exec at once.
    if unsafe { ffi::pipe(pair.as_mut_ptr()) } < 0 { return Err(ffi::errno() as u32); }
    let mut ends = (Fd(pair[0]), Fd(pair[1]));
    for end in [&mut ends.0, &mut ends.1] {
        // SAFETY: fcntl on an owned pipe end; a pipe on 0..2 moves away from stdio (F_DUPFD_CLOEXEC from 3).
        unsafe {
            ffi::fcntl(end.0, F_SETFD, FD_CLOEXEC);
            if end.0 < 3 {
                let replacement = ffi::fcntl(end.0, F_DUPFD_CLOEXEC, 3);
                if replacement < 0 { return Err(ffi::errno() as u32); }
                *end = Fd(replacement);
            }
        }
    }
    Ok(ends)
}
fn z(s: &str) -> Vec<u8> { let mut v = s.as_bytes().to_vec(); v.push(0); v }
fn nonblock(fd: &Fd) {
    // SAFETY: fcntl operates on an owned pipe endpoint.
    unsafe { ffi::fcntl(fd.0, F_SETFL, O_NONBLOCK); }
}
/// Native child with independent output pipes; drop terminates its process group.
pub struct Child {
    pid: i32, input: Option<Fd>, output: Fd, error: Fd, status: Option<i32>, reaped: bool,
}
// the file of a program: a path as it is, a name looked up in PATH -- the first executable file
// (ENOENT when missing)
fn resolve(program: &str) -> Result<String, u32> {
    if program.contains('/') { return Ok(String::from(program)); }
    let executable = |p: &String| {
        let c = z(p);
        // SAFETY: access(path, X_OK) on a NUL-terminated path.
        crate::file_exists_raw(p) == 1 && unsafe { access(c.as_ptr().cast(), X_OK) } == 0
    };
    crate::env("PATH").unwrap_or_else(|| String::from("/usr/bin:/bin")).split(':')
        .filter(|p| !p.is_empty())
        .map(|p| format!("{}/{}", p, program))
        .find(executable).ok_or(2u32)
}
// this process's environment with the overrides, NUL-terminated entries
fn environment(env: &[(&str, Option<&str>)]) -> Vec<Vec<u8>> {
    let mut envs = crate::apple::process_environment();
    for (key, value) in env {
        let prefix = format!("{key}="); envs.retain(|v| !v.starts_with(prefix.as_bytes()));
        if let Some(v) = value { envs.push(format!("{prefix}{v}").into_bytes()); }
    }
    for s in &mut envs { s.push(0); }
    envs
}

/// what a posix_spawn needs, freed on drop
struct Spawn { actions: SpawnObj, attr: SpawnObj }
impl Spawn {
    fn new(flags: i16) -> Result<Spawn, u32> {
        let mut s = Spawn { actions: core::ptr::null_mut(), attr: core::ptr::null_mut() };
        let pipe_bit: u32 = 1 << (SIGPIPE - 1);
        let none: u32 = 0;
        // SAFETY: init writes the two objects; the signal sets live during the calls.
        unsafe {
            let e = posix_spawn_file_actions_init(&mut s.actions);
            if e != 0 { return Err(e as u32); }
            let e = posix_spawnattr_init(&mut s.attr);
            if e != 0 { return Err(e as u32); }
            posix_spawnattr_setflags(&mut s.attr, flags | POSIX_SPAWN_SETSIGDEF | POSIX_SPAWN_SETSIGMASK | POSIX_SPAWN_CLOEXEC_DEFAULT);
            posix_spawnattr_setsigdefault(&mut s.attr, &pipe_bit);
            posix_spawnattr_setsigmask(&mut s.attr, &none);
        }
        Ok(s)
    }
    fn run(&mut self, exe: &[u8], argv: &[usize], envp: &[usize]) -> Result<i32, u32> {
        let mut pid = 0;
        // SAFETY: NUL-terminated path, 0-terminated pointer arrays of NUL-terminated strings, both
        // objects initialized.
        let e = unsafe { posix_spawn(&mut pid, exe.as_ptr().cast(), &self.actions, &self.attr, argv.as_ptr().cast(), envp.as_ptr().cast()) };
        if e != 0 { Err(e as u32) } else { Ok(pid) }
    }
}
impl Drop for Spawn {
    fn drop(&mut self) {
        // SAFETY: both objects were initialized by new (a null one is skipped).
        unsafe {
            if !self.actions.is_null() { posix_spawn_file_actions_destroy(&mut self.actions); }
            if !self.attr.is_null() { posix_spawnattr_destroy(&mut self.attr); }
        }
    }
}

fn argv_of(program: &str, args: &[&str]) -> (Vec<Vec<u8>>, Vec<usize>) {
    let strs: Vec<Vec<u8>> = core::iter::once(program).chain(args.iter().copied()).map(z).collect();
    let mut argv: Vec<usize> = strs.iter().map(|s| s.as_ptr() as usize).collect(); argv.push(0);
    (strs, argv)
}

pub(super) fn spawn(c: &Command<'_>) -> Result<Child, u32> {
    let program = resolve(c.program)?;
    let exe = z(&program); let dir = c.cwd.map(z);
    let (_strs, argv) = argv_of(c.program, c.args);
    let envs = environment(c.env);
    let mut envp: Vec<usize> = envs.iter().map(|s| s.as_ptr() as usize).collect(); envp.push(0);
    let (ir, iw) = pipe()?; let (or, ow) = pipe()?; let (er, ew) = pipe()?;
    let mut sp = Spawn::new(POSIX_SPAWN_SETPGROUP)?; // process group 0: the child's own
    // SAFETY: file actions on the initialized object; the descriptors and the path live until run.
    unsafe {
        for (fd, dst) in [(ir.0, 0), (ow.0, 1), (ew.0, 2)] {
            posix_spawn_file_actions_adddup2(&mut sp.actions, fd, dst);
        }
        if let Some(d) = &dir { posix_spawn_file_actions_addchdir_np(&mut sp.actions, d.as_ptr().cast()); }
    }
    let pid = sp.run(&exe, &argv, &envp)?;
    drop(ir); drop(ow); drop(ew);
    nonblock(&iw); nonblock(&or); nonblock(&er);
    Ok(Child { pid, input: Some(iw), output: or, error: er, status: None, reaped: false })
}
fn read(fd: &Fd, bytes: &mut [u8]) -> Result<Option<usize>, u32> {
    if bytes.is_empty() { return Ok(None); } // no room: neither data nor EOF
    loop {
        // SAFETY: writable slice lives for the call, descriptor is owned.
        let r = unsafe { ffi::read(fd.0, bytes.as_mut_ptr().cast(), bytes.len()) };
        if r >= 0 { return Ok(Some(r as usize)); }
        match ffi::errno() { EINTR => continue, EAGAIN => return Ok(None), e => return Err(e as u32) }
    }
}
// the exit status of a child of ours (signals: 128 + signal), None while it runs; the zombie
// stays, which reserves its PID and group until reap
fn status_of(pid: i32) -> Result<Option<i32>, u32> {
    let mut info = [0u8; 104]; // Darwin's siginfo_t: code at 8, pid at 12, status at 20
    // SAFETY: waitid(P_PID, ..., WEXITED | WNOHANG | WNOWAIT) with a buffer of siginfo_t's size.
    let r = unsafe { waitid(P_PID, pid as u32, info.as_mut_ptr(), WEXITED | WNOHANG | WNOWAIT) };
    if r < 0 { return Err(ffi::errno() as u32); }
    let word = |o: usize| i32::from_ne_bytes([info[o], info[o + 1], info[o + 2], info[o + 3]]);
    if word(12) == 0 { return Ok(None); }
    let status = word(20);
    Ok(Some(if word(8) == 1 { status } else { 128 + status })) // CLD_EXITED, else the signal
}
fn reap(pid: i32) {
    let mut status = 0;
    // SAFETY: reap only this child, retry EINTR; its PID cannot have been reused (the zombie stayed).
    while unsafe { waitpid(pid, &mut status, 0) } < 0 && ffi::errno() == EINTR {}
}
impl Child {
    /// Read stdout without waiting; None means no data, Some(0) means EOF.
    pub fn read_stdout(&mut self, bytes: &mut [u8]) -> Result<Option<usize>, u32> { read(&self.output, bytes) }
    /// Read stderr without waiting; None means no data, Some(0) means EOF.
    pub fn read_stderr(&mut self, bytes: &mut [u8]) -> Result<Option<usize>, u32> { read(&self.error, bytes) }
    /// Write available bytes; retry None or the unwritten suffix.
    pub fn write_stdin(&mut self, bytes: &[u8]) -> Result<Option<usize>, u32> {
        let fd = self.input.as_ref().ok_or(32u32)?;
        // SAFETY: borrowed buffer and owned fd; plat's start ignores SIGPIPE (apple.rs).
        let r = unsafe { ffi::write(fd.0, bytes.as_ptr().cast(), bytes.len()) };
        if r >= 0 { return Ok(Some(r as usize)); }
        match ffi::errno() { EAGAIN | EINTR => Ok(None), e => Err(e as u32) }
    }
    /// The child's process id (as plat::process_alive takes it).
    pub fn id(&self) -> u32 { self.pid as u32 }
    /// Close stdin to request orderly helper shutdown.
    pub fn close_stdin(&mut self) { self.input = None; }
    /// Poll exit status; signals map to 128 + signal.
    pub fn try_wait(&mut self) -> Result<Option<i32>, u32> {
        if self.status.is_none() { self.status = status_of(self.pid)?; }
        Ok(self.status)
    }
    /// Terminate the owned process group and reap its leader.
    pub fn terminate(&mut self) {
        if self.reaped { return; }
        // SAFETY: a negative pid addresses the child's own group (POSIX_SPAWN_SETPGROUP), never ours.
        unsafe { kill(-self.pid, SIGKILL); }
        reap(self.pid);
        if self.status.is_none() { self.status = Some(137); }
        self.reaped = true;
    }
}
impl Drop for Child { fn drop(&mut self) { self.terminate(); } }
pub(super) fn elevated() -> bool {
    // SAFETY: no arguments.
    unsafe { geteuid() == 0 }
}
/// execve in place of this process; SIGPIPE back to SIG_DFL first (an ignored signal would stay
/// ignored in the new program) -> the error number when it failed
pub(super) fn exec(program: &str, args: &[&str], env: &[(&str, Option<&str>)]) -> u32 {
    let path = match resolve(program) { Ok(p) => p, Err(e) => return e };
    let exe = z(&path);
    let (_strs, argv) = argv_of(program, args);
    let envs = environment(env);
    let mut envp: Vec<usize> = envs.iter().map(|s| s.as_ptr() as usize).collect(); envp.push(0);
    // SAFETY: signal with a constant handler; execve with the NUL-terminated strings and 0-terminated
    // pointer arrays above, alive during the call.
    unsafe {
        signal(SIGPIPE, SIG_DFL);
        execve(exe.as_ptr().cast(), argv.as_ptr().cast(), envp.as_ptr().cast());
        let e = ffi::errno();
        signal(SIGPIPE, SIG_IGN); // the failed exec left this process running: ignored again as at start-up
        e as u32
    }
}
/// The file of a program name as resolve finds it.
pub(super) fn find(name: &str) -> Option<String> { resolve(name).ok() }
/// A program on its own (process::launch): a session of its own (POSIX_SPAWN_SETSID), standard
/// handles on /dev/null; a thread of this process reaps it when it ends (after this process ended,
/// launchd does).
pub(super) fn launch(program: &str, args: &[&str]) -> Result<(), u32> {
    let path = resolve(program)?;
    let exe = z(&path); let null = z("/dev/null");
    let (_strs, argv) = argv_of(program, args);
    let envs = environment(&[]);
    let mut envp: Vec<usize> = envs.iter().map(|s| s.as_ptr() as usize).collect(); envp.push(0);
    let mut sp = Spawn::new(POSIX_SPAWN_SETSID)?;
    // SAFETY: file actions on the initialized object; the path lives until run.
    unsafe {
        for fd in 0..3 { posix_spawn_file_actions_addopen(&mut sp.actions, fd, null.as_ptr().cast(), O_RDWR, 0); }
    }
    let pid = sp.run(&exe, &argv, &envp)?;
    let reaper = crate::thread_spawn(16 * 1024, alloc::boxed::Box::new(move || {
        let mut status = 0;
        // SAFETY: reap this one child, retry EINTR.
        while unsafe { waitpid(pid, &mut status, 0) } < 0 && ffi::errno() == EINTR {}
    }));
    if let Some(t) = reaper { t.detach(); } // nobody joins it
    Ok(())
}
/// as root: the program itself; otherwise not yet (macOS has no pkexec: an authorization dialog
/// comes later, docs/APPLE.md AP7)
pub(super) fn run_elevated(program: &str, args: &[&str]) -> Result<i32, String> {
    if !elevated() {
        return Err(format!("Administratorrechte nötig: sudo {} {}", program, args.join(" ")));
    }
    let c = Command { program, args, cwd: None, env: &[] };
    let mut child = spawn(&c).map_err(|e| format!("{} startet nicht (Fehler {})", program, e))?;
    let mut b = [0u8; 4096];
    loop {
        while let Ok(Some(n)) = child.read_stdout(&mut b) { if n == 0 { break; } }
        while let Ok(Some(n)) = child.read_stderr(&mut b) { if n == 0 { break; } }
        match child.try_wait() {
            Ok(Some(code)) => return Ok(code),
            Ok(None) => crate::sleep_ms(100),
            Err(e) => return Err(format!("Fehler {}", e)),
        }
    }
}

// ------------------------------------------------------------------ the pseudo terminal (process_pty.rs)

const O_NOCTTY: c_int = 0x2_0000;
const TIOCSWINSZ: core::ffi::c_ulong = 0x8008_7467;
const TIOCGPGRP: core::ffi::c_ulong = 0x4004_7477;
const SIGHUP: c_int = 1;
const SIGCONT: c_int = 19;

/// the terminal's side of a program (process_pty.rs)
pub(super) struct Tty { pid: i32, master: Fd, status: Option<i32> }
/// its output, read on a thread of its own
pub(super) struct Reader { master: Fd, pid: i32, hold: Option<Fd>, rest: usize }

// posix_spawn starts a session but cannot give it its terminal, and a fork in a process with
// threads is not safe here: /bin/sh, the first process of the session, opens the terminal (which
// makes it the session's: no O_NOCTTY) and becomes the program.
const ATTACH: &str = "exec <>\"$0\" >&0 2>&1; exec \"$@\"";

pub(super) fn spawn_tty(c: &Command<'_>, cols: u16, rows: u16) -> Result<(Tty, Reader), u32> {
    let program = resolve(c.program)?;
    // SAFETY: a new descriptor or -1.
    let fd = unsafe { posix_openpt(O_RDWR | O_NOCTTY) };
    if fd < 0 { return Err(ffi::errno() as u32); }
    let mut master = Fd(fd);
    let mut name = [0u8; 128];
    // SAFETY: calls on the owned master, the name into a buffer of its size, a struct winsize.
    unsafe {
        if fd < 3 {
            let r = ffi::fcntl(fd, F_DUPFD_CLOEXEC, 3);
            if r < 0 { return Err(ffi::errno() as u32); }
            master = Fd(r);
        }
        ffi::fcntl(master.0, F_SETFD, FD_CLOEXEC);
        if grantpt(master.0) != 0 || unlockpt(master.0) != 0 || ptsname_r(master.0, name.as_mut_ptr().cast(), name.len()) != 0 { return Err(ffi::errno() as u32); }
    }
    let name = core::str::from_utf8(name.split(|&b| b == 0).next().unwrap_or(&[])).map_err(|_| 5u32)?;
    // our own hold on the program's side until the program has it (the size needs it open, and the
    // reader must not see the end of a terminal nobody has opened yet)
    let (slave, null) = (z(name), z("/dev/null"));
    // SAFETY: open with a NUL-terminated path.
    let hold = Fd(unsafe { ffi::open(slave.as_ptr().cast(), O_RDWR | O_NOCTTY | ffi::O_CLOEXEC) });
    if hold.0 < 0 { return Err(ffi::errno() as u32); }
    set_size(&master, cols, rows)?;
    let mut tio = [0u64; 9]; // struct termios: 72 bytes, c_iflag (unsigned long) first
    // SAFETY: tcgetattr / tcsetattr(TCSANOW) on the open terminal with a buffer of termios' size.
    unsafe {
        if tcgetattr(hold.0, &mut tio) == 0 {
            tio[0] |= 0x4000; // IUTF8: Backspace takes a whole character
            tcsetattr(hold.0, 0, &tio);
        }
    }
    let sh = z("/bin/sh"); let dir = c.cwd.map(z);
    // (a path relative to this folder stays one: the program is looked up after the chdir, as spawn does)
    let mut words: Vec<&str> = alloc::vec!["-c", ATTACH, name, &program];
    words.extend_from_slice(c.args);
    let (_strs, argv) = argv_of("sh", &words);
    let envs = environment(c.env);
    let mut envp: Vec<usize> = envs.iter().map(|s| s.as_ptr() as usize).collect(); envp.push(0);
    let mut sp = Spawn::new(POSIX_SPAWN_SETSID)?;
    // every signal back to its default (but SIGKILL and SIGSTOP): this process may have been started
    // with SIGINT, SIGQUIT or SIGHUP ignored (& in a script, nohup), and the shell would pass that on
    let all: u32 = !(1 << (SIGKILL - 1) | 1 << (17 - 1));
    // SAFETY: file actions and attributes on the initialized objects; the paths and the set live until run.
    unsafe {
        posix_spawnattr_setsigdefault(&mut sp.attr, &all);
        for dst in 0..3 { posix_spawn_file_actions_addopen(&mut sp.actions, dst, null.as_ptr().cast(), O_RDWR, 0); }
        if let Some(d) = &dir { posix_spawn_file_actions_addchdir_np(&mut sp.actions, d.as_ptr().cast()); }
    }
    let pid = sp.run(&sh, &argv, &envp)?;
    // SAFETY: a second descriptor of the master for the reading thread.
    let out = unsafe { ffi::fcntl(master.0, F_DUPFD_CLOEXEC, 3) };
    if out < 0 {
        let e = ffi::errno() as u32;
        // SAFETY: the session just started.
        unsafe { kill(-pid, SIGKILL); }
        reap(pid);
        return Err(e);
    }
    nonblock(&master);
    Ok((Tty { pid, master, status: None }, Reader { master: Fd(out), pid, hold: Some(hold), rest: 65536 }))
}
// the process group the terminal is given to
fn group_of(master: &Fd) -> Option<i32> {
    let mut group = 0i32;
    // SAFETY: tcgetpgrp on the owned master.
    (unsafe { ioctl(master.0, TIOCGPGRP, &mut group as *mut i32) } == 0 && group > 0).then_some(group)
}
fn set_size(fd: &Fd, cols: u16, rows: u16) -> Result<(), u32> {
    let size = [rows, cols, 0, 0];
    // SAFETY: struct winsize is four u16.
    if unsafe { ioctl(fd.0, TIOCSWINSZ, size.as_ptr()) } < 0 { Err(ffi::errno() as u32) } else { Ok(()) }
}
impl Reader {
    /// wait for output -> its bytes; 0: the program ended and everything it wrote was read.  The
    /// end is asked for now and then: a program left in the background may keep the terminal open.
    pub(super) fn read(&mut self, bytes: &mut [u8]) -> usize {
        let mut last = false; // the program ended: what is still on its way gets a moment
        loop {
            let gone = !matches!(status_of(self.pid), Ok(None));
            let open = match read(&self.master, bytes) {
                Ok(Some(n)) if n > 0 => {
                    // (what a terminal holds at most is read after the end, not a job's output for ever)
                    if gone { if self.rest < n { return 0; } self.rest -= n; }
                    return n;
                }
                Ok(None) => true,
                _ => false, // nobody has it open now; while the program runs it may open it again
            };
            // the program has its side, or never will; nothing waits to be read now, for which the
            // last close would wait
            if self.hold.is_some() && (gone || group_of(&self.master) == Some(self.pid)) { self.hold = None; }
            if gone && (last || !open) { return 0; }
            last = gone;
            let ms: i64 = if gone || !open { 20 } else if self.hold.is_some() { 5 } else { 100 };
            if open && self.master.0 < 1024 {
                // (select: poll does not know terminals on every macOS)
                let mut set = [0u32; 32];
                set[self.master.0 as usize / 32] |= 1 << (self.master.0 % 32);
                let mut time = [0i64, ms * 1000]; // struct timeval: seconds, microseconds (32 bits, padding)
                // SAFETY: an fd_set of 1024 bits and a timeval, both live during the call.
                unsafe { select(self.master.0 + 1, set.as_mut_ptr(), core::ptr::null_mut(), core::ptr::null_mut(), time.as_mut_ptr().cast()); }
            } else {
                crate::sleep_ms(ms.min(20) as u32);
            }
        }
    }
}
impl Tty {
    pub(super) fn write(&mut self, bytes: &[u8]) -> Result<usize, u32> {
        // SAFETY: borrowed buffer, owned non-blocking descriptor.
        let r = unsafe { ffi::write(self.master.0, bytes.as_ptr().cast(), bytes.len()) };
        if r >= 0 { return Ok(r as usize); }
        match ffi::errno() { EAGAIN | EINTR => Ok(0), e => Err(e as u32) }
    }
    pub(super) fn resize(&mut self, cols: u16, rows: u16) -> Result<(), u32> { set_size(&self.master, cols, rows) }
    pub(super) fn id(&self) -> u32 { self.pid as u32 }
    pub(super) fn try_wait(&mut self) -> Result<Option<i32>, u32> {
        if self.status.is_none() { self.status = status_of(self.pid)?; }
        Ok(self.status)
    }
    pub(super) fn foreground(&self) -> Option<u32> {
        group_of(&self.master).filter(|g| *g != self.pid).map(|g| g as u32)
    }
    /// as a terminal that closes: SIGHUP to the foreground and the shell (which passes it to its
    /// jobs), SIGKILL for those that stay; what runs in the background on purpose (nohup) lives on
    pub(super) fn hangup(&mut self) {
        let fg = self.foreground();
        let signal = |sig: c_int| {
            // SAFETY: a negative pid names a process group: the session's first one (its zombie
            // still reserves the number) and the one its terminal is given to.
            unsafe {
                if let Some(g) = fg { kill(-(g as i32), sig); }
                kill(-self.pid, sig);
            }
        };
        signal(SIGHUP); signal(SIGCONT);
        for _ in 0..60 {
            if !matches!(status_of(self.pid), Ok(None)) { break; }
            crate::sleep_ms(2);
        }
        signal(SIGKILL);
    }
}
impl Drop for Tty {
    fn drop(&mut self) {
        // (hangup ran, or the reading thread did not start)
        // SAFETY: the group of the program, which is not reaped yet.
        unsafe { kill(-self.pid, SIGKILL); }
        // the terminal goes first: a shell that ends waits until its output was read, and nobody reads now
        self.master = Fd(-1);
        reap(self.pid);
    }
}
