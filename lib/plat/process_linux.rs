// Linux child pipes, exec and owned process groups. All allocations precede fork.
use alloc::{format, string::String, vec::Vec};
use rt::os::{syscall3, syscall6, AT_FDCWD, O_CLOEXEC, O_NONBLOCK, O_RDWR, SYS_CHDIR, SYS_CLOSE, SYS_CLOSE_RANGE, SYS_EXECVE, SYS_EXIT_GROUP, SYS_FACCESSAT, SYS_FCNTL, SYS_GETEUID, SYS_IOCTL, SYS_KILL, SYS_OPENAT, SYS_PIDFD_OPEN, SYS_PIPE2, SYS_PPOLL, SYS_READ, SYS_RT_SIGACTION, SYS_RT_SIGPROCMASK, SYS_SETSID, SYS_WAIT4, SYS_WAITID, SYS_WRITE};
use super::Command;

struct Fd(i32);
impl Drop for Fd {
    fn drop(&mut self) {
        // SAFETY: exclusively owned descriptor.
        if self.0 >= 0 { unsafe { syscall3(SYS_CLOSE, self.0 as usize, 0, 0); } }
    }
}
fn pipe() -> Result<(Fd, Fd), u32> {
    let mut pair = [-1i32; 2];
    // SAFETY: pipe2 writes two descriptors, closed on exec unless dup2'd.
    let r = unsafe { syscall3(SYS_PIPE2, pair.as_mut_ptr() as usize, O_CLOEXEC, 0) };
    if r < 0 { return Err((-r) as u32); }
    let ends = (Fd(pair[0]), Fd(pair[1]));
    Ok((away(ends.0)?, away(ends.1)?))
}
// a copy of a descriptor, above stdio and closed on exec
fn copy(fd: &Fd) -> Result<Fd, u32> {
    // SAFETY: fcntl(F_DUPFD_CLOEXEC, 3) on an owned descriptor.
    let r = unsafe { syscall3(SYS_FCNTL, fd.0 as usize, 1030, 3) };
    if r < 0 { Err((-r) as u32) } else { Ok(Fd(r as i32)) }
}
// a descriptor of ours above stdio (dup2 onto 0..2 in a child would close it)
fn away(fd: Fd) -> Result<Fd, u32> { if fd.0 < 3 { copy(&fd) } else { Ok(fd) } }
fn z(s: &str) -> Vec<u8> { let mut v = s.as_bytes().to_vec(); v.push(0); v }
fn nonblock(fd: &Fd) {
    // SAFETY: fcntl operates on an owned pipe endpoint.
    unsafe { syscall3(SYS_FCNTL, fd.0 as usize, 4, O_NONBLOCK); }
}
/// Native child with independent output pipes; drop terminates its process group.
pub struct Child {
    pid: i32, input: Option<Fd>, output: Fd, error: Fd, status: Option<i32>, reaped: bool,
}
// the file of a program: a path as it is, a name looked up in PATH -- the first executable
// file, as execvp takes it (ENOENT when missing)
fn resolve(program: &str) -> Result<String, u32> {
    if program.contains('/') { return Ok(String::from(program)); }
    let executable = |p: &String| {
        let c = z(p);
        // SAFETY: faccessat(path, X_OK) on a NUL-terminated path.
        crate::file_exists_raw(p) == 1 && unsafe { syscall3(SYS_FACCESSAT, AT_FDCWD, c.as_ptr() as usize, 1) } == 0
    };
    crate::env("PATH").unwrap_or_else(|| String::from("/usr/bin:/bin")).split(':')
        .filter(|p| !p.is_empty())
        .map(|p| format!("{}/{}", p, program))
        .find(executable).ok_or(2u32)
}
// this process's environment with the overrides, NUL-terminated entries
fn environment(env: &[(&str, Option<&str>)]) -> Vec<Vec<u8>> {
    let mut envs = crate::linux::process_environment();
    for (key, value) in env {
        let prefix = format!("{key}="); envs.retain(|v| !v.starts_with(prefix.as_bytes()));
        if let Some(v) = value { envs.push(format!("{prefix}{v}").into_bytes()); }
    }
    for s in &mut envs { s.push(0); }
    envs
}
pub(super) fn spawn(c: &Command<'_>) -> Result<Child, u32> {
    let program = resolve(c.program)?;
    let exe = z(&program); let dir = c.cwd.map(z);
    let strs: Vec<Vec<u8>> = core::iter::once(c.program).chain(c.args.iter().copied()).map(z).collect();
    let mut argv: Vec<usize> = strs.iter().map(|s| s.as_ptr() as usize).collect(); argv.push(0);
    let envs = environment(c.env);
    let mut envp: Vec<usize> = envs.iter().map(|s| s.as_ptr() as usize).collect(); envp.push(0);
    let (ir, iw) = pipe()?; let (or, ow) = pipe()?; let (er, ew) = pipe()?;
    let (failr, failw) = pipe()?;
    let (dfl, nomask) = ([0usize; 4], [0u64; 1]); // SIG_DFL, the empty signal set (made before the fork)
    // SAFETY: fork child uses only syscalls and preallocated buffers until exec/exit.
    let pid = unsafe {
        let pid = rt::os::fork();
        if pid == 0 {
            let mut failure = syscall3(SYS_SETSID, 0, 0, 0);
            if failure >= 0 {
                for (fd, dst) in [(ir.0, 0), (ow.0, 1), (ew.0, 2)] {
                    let r = rt::os::dup2(fd as usize, dst); if r < 0 { failure = r; break; }
                }
            }
            if failure >= 0 { if let Some(d) = &dir { failure = syscall3(SYS_CHDIR, d.as_ptr() as usize, 0, 0); } }
            // close_range(3, ~0, CLOSE_RANGE_CLOEXEC): no other descriptor reaches the program (old kernels: ignored)
            if failure >= 0 { syscall3(SYS_CLOSE_RANGE, 3, 0xFFFF_FFFF, 4); }
            // SIGPIPE back to SIG_DFL and no blocked signals: an ignored or blocked signal
            // would stay so in the program (a producer in `a | head` would not end)
            if failure >= 0 {
                syscall6(SYS_RT_SIGACTION, 13, dfl.as_ptr() as usize, 0, 8, 0, 0); // rt_sigaction(SIGPIPE, SIG_DFL)
                syscall6(SYS_RT_SIGPROCMASK, 2, nomask.as_ptr() as usize, 0, 8, 0, 0); // rt_sigprocmask(SIG_SETMASK, {})
            }
            if failure >= 0 { failure = syscall3(SYS_EXECVE, exe.as_ptr() as usize, argv.as_ptr() as usize, envp.as_ptr() as usize); }
            let code = (-failure) as u32;
            syscall3(SYS_WRITE, failw.0 as usize, &code as *const u32 as usize, 4);
            syscall3(SYS_EXIT_GROUP, 127, 0, 0);
            loop { core::hint::spin_loop(); }
        }
        pid
    };
    if pid < 0 { return Err((-pid) as u32); }
    drop(ir); drop(ow); drop(ew); drop(failw);
    let mut error = 0u32;
    // SAFETY: successful exec closes the error pipe; errors write exactly one u32.
    let n = loop { let r = unsafe { syscall3(SYS_READ, failr.0 as usize, &mut error as *mut u32 as usize, 4) }; if r != -4 { break r; } };
    nonblock(&iw); nonblock(&or); nonblock(&er);
    let mut child = Child { pid: pid as i32, input: Some(iw), output: or, error: er, status: None, reaped: false };
    if n != 0 { child.terminate(); return Err(if error == 0 { 5 } else { error }); }
    Ok(child)
}
fn read(fd: &Fd, bytes: &mut [u8]) -> Result<Option<usize>, u32> {
    if bytes.is_empty() { return Ok(None); } // no room: neither data nor EOF
    loop {
        // SAFETY: writable slice lives for the syscall, descriptor is owned.
        let r = unsafe { syscall3(SYS_READ, fd.0 as usize, bytes.as_mut_ptr() as usize, bytes.len()) };
        if r == -4 { continue; }
        return if r == -11 { Ok(None) } else if r < 0 { Err((-r) as u32) } else { Ok(Some(r as usize)) };
    }
}
// the exit status of a child of ours (signals: 128 + signal), None while it runs; the zombie stays,
// which reserves its PID and group until reap
fn status_of(pid: i32) -> Result<Option<i32>, u32> {
    let mut info = [0u64; 16];
    // SAFETY: siginfo_t is 128 bytes; waitid(P_PID, ..., WEXITED | WNOHANG | WNOWAIT).
    let r = unsafe { syscall6(SYS_WAITID, 1, pid as usize, info.as_mut_ptr() as usize, 0x1000005, 0, 0) };
    if r < 0 { return Err((-r) as u32); }
    if info[2] as u32 == 0 { return Ok(None); }
    let (code, status) = (info[1] as u32, info[3] as u32 as i32);
    Ok(Some(if code == 1 { status } else { 128 + status }))
}
fn reap(pid: i32) {
    let mut status = 0i32;
    // SAFETY: reap only this child, retry EINTR. Its PID cannot have been reused.
    while unsafe { syscall6(SYS_WAIT4, pid as usize, &mut status as *mut i32 as usize, 0, 0, 0, 0) } == -4 {}
}
impl Child {
    /// Read stdout without waiting; None means no data, Some(0) means EOF.
    pub fn read_stdout(&mut self, bytes: &mut [u8]) -> Result<Option<usize>, u32> { read(&self.output, bytes) }
    /// Read stderr without waiting; None means no data, Some(0) means EOF.
    pub fn read_stderr(&mut self, bytes: &mut [u8]) -> Result<Option<usize>, u32> { read(&self.error, bytes) }
    /// Write available bytes; retry None or the unwritten suffix.
    pub fn write_stdin(&mut self, bytes: &[u8]) -> Result<Option<usize>, u32> {
        let fd = self.input.as_ref().ok_or(32u32)?;
        // SAFETY: borrowed buffer and owned fd; platform startup ignores SIGPIPE.
        let r = unsafe { syscall3(SYS_WRITE, fd.0 as usize, bytes.as_ptr() as usize, bytes.len()) };
        if r == -11 || r == -4 { Ok(None) } else if r < 0 { Err((-r) as u32) } else { Ok(Some(r as usize)) }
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
        // SAFETY: negative pid addresses the group created by setsid, never our group.
        unsafe { syscall3(SYS_KILL, (-self.pid) as isize as usize, 9, 0); }
        reap(self.pid);
        if self.status.is_none() { self.status = Some(137); }
        self.reaped = true;
    }
}
impl Drop for Child { fn drop(&mut self) { self.terminate(); } }
pub(super) fn elevated() -> bool {
    // SAFETY: geteuid takes no arguments.
    unsafe { syscall3(SYS_GETEUID, 0, 0, 0) == 0 }
}
/// execve in place of this process; SIGPIPE back to SIG_DFL first (an ignored signal would
/// stay ignored in the new program) -> the error number when it failed
pub(super) fn exec(program: &str, args: &[&str], env: &[(&str, Option<&str>)]) -> u32 {
    let path = match resolve(program) { Ok(p) => p, Err(e) => return e };
    let exe = z(&path);
    let strs: Vec<Vec<u8>> = core::iter::once(program).chain(args.iter().copied()).map(z).collect();
    let mut argv: Vec<usize> = strs.iter().map(|s| s.as_ptr() as usize).collect(); argv.push(0);
    let envs = environment(env);
    let mut envp: Vec<usize> = envs.iter().map(|s| s.as_ptr() as usize).collect(); envp.push(0);
    let dfl = [0usize; 4];
    // SAFETY: rt_sigaction(SIGPIPE, SIG_DFL) with a kernel sigaction of 4 words; execve with
    // the NUL-terminated strings and 0-terminated pointer arrays above, alive during the call.
    let r = unsafe {
        syscall6(SYS_RT_SIGACTION, 13, dfl.as_ptr() as usize, 0, 8, 0, 0);
        syscall3(SYS_EXECVE, exe.as_ptr() as usize, argv.as_ptr() as usize, envp.as_ptr() as usize)
    };
    let ign = [1usize, 0, 0, 0];
    // SAFETY: the failed exec left this process running: SIGPIPE ignored again as at start-up
    // (SIG_IGN needs no restorer).
    unsafe { syscall6(SYS_RT_SIGACTION, 13, ign.as_ptr() as usize, 0, 8, 0, 0); }
    (-r) as u32
}
/// The file of a program name as resolve finds it.
pub(super) fn find(name: &str) -> Option<String> { resolve(name).ok() }
/// A program on its own (process::launch): forked twice -- the middle process starts a session
/// and ends at once, so init adopts the program and no signal to this process group reaches
/// it; standard handles on /dev/null, signals as spawn leaves them.  The exec's error number
/// comes back through a pipe that a successful exec closes.
pub(super) fn launch(program: &str, args: &[&str]) -> Result<(), u32> {
    let path = resolve(program)?;
    let exe = z(&path); let null = z("/dev/null");
    let strs: Vec<Vec<u8>> = core::iter::once(program).chain(args.iter().copied()).map(z).collect();
    let mut argv: Vec<usize> = strs.iter().map(|s| s.as_ptr() as usize).collect(); argv.push(0);
    let envs = environment(&[]);
    let mut envp: Vec<usize> = envs.iter().map(|s| s.as_ptr() as usize).collect(); envp.push(0);
    let (failr, failw) = pipe()?;
    let (dfl, nomask) = ([0usize; 4], [0u64; 1]); // SIG_DFL, the empty signal set (made before the fork)
    // SAFETY: both forked processes use only syscalls and the buffers made before the fork until
    // exec / exit.
    let pid = unsafe {
        let pid = rt::os::fork();
        if pid == 0 {
            let mut failure = syscall3(SYS_SETSID, 0, 0, 0); // setsid: no terminal, no group of ours
            if failure >= 0 {
                let grand = rt::os::fork();
                if grand == 0 {
                    let fd = syscall6(SYS_OPENAT, AT_FDCWD, null.as_ptr() as usize, O_RDWR, 0, 0, 0); // openat("/dev/null", O_RDWR)
                    if fd >= 0 {
                        for dst in 0..3 { rt::os::dup2(fd as usize, dst); }
                        if fd > 2 { syscall3(SYS_CLOSE, fd as usize, 0, 0); }
                    }
                    syscall3(SYS_CLOSE_RANGE, 3, 0xFFFF_FFFF, 4); // close_range(3, ~0, CLOSE_RANGE_CLOEXEC)
                    syscall6(SYS_RT_SIGACTION, 13, dfl.as_ptr() as usize, 0, 8, 0, 0); // rt_sigaction(SIGPIPE, SIG_DFL)
                    syscall6(SYS_RT_SIGPROCMASK, 2, nomask.as_ptr() as usize, 0, 8, 0, 0); // rt_sigprocmask(SIG_SETMASK, {})
                    failure = syscall3(SYS_EXECVE, exe.as_ptr() as usize, argv.as_ptr() as usize, envp.as_ptr() as usize);
                    let code = (-failure) as u32;
                    syscall3(SYS_WRITE, failw.0 as usize, &code as *const u32 as usize, 4);
                    syscall3(SYS_EXIT_GROUP, 127, 0, 0);
                    loop { core::hint::spin_loop(); }
                }
                failure = grand.min(0);
            }
            if failure < 0 {
                let code = (-failure) as u32;
                syscall3(SYS_WRITE, failw.0 as usize, &code as *const u32 as usize, 4);
            }
            syscall3(SYS_EXIT_GROUP, 0, 0, 0);
            loop { core::hint::spin_loop(); }
        }
        pid
    };
    if pid < 0 { return Err((-pid) as u32); }
    drop(failw);
    let mut status = 0i32;
    // SAFETY: reap the middle process (it ends at once), retry EINTR.
    while unsafe { syscall6(SYS_WAIT4, pid as usize, &mut status as *mut i32 as usize, 0, 0, 0, 0) } == -4 {}
    let mut error = 0u32;
    // SAFETY: a successful exec closes the error pipe; a failure writes exactly one u32.
    let n = loop { let r = unsafe { syscall3(SYS_READ, failr.0 as usize, &mut error as *mut u32 as usize, 4) }; if r != -4 { break r; } };
    if n != 0 { return Err(if error == 0 { 5 } else { error }); }
    Ok(())
}
/// as root: the program itself; otherwise pkexec (polkit asks for the password)
pub(super) fn run_elevated(program: &str, args: &[&str]) -> Result<i32, String> {
    // a bare name only from the system's folders, never through the caller's PATH (pkexec would
    // search it): what runs as root must not be a program the user's PATH puts first
    let found_at;
    let program = if program.contains('/') {
        program
    } else {
        let dirs = ["/usr/local/sbin", "/usr/local/bin", "/usr/sbin", "/usr/bin", "/sbin", "/bin"];
        match dirs.iter().map(|d| alloc::format!("{d}/{program}")).find(|p| crate::file_exists_raw(p) == 1) {
            Some(p) => {
                found_at = p;
                found_at.as_str()
            }
            None => return Err(alloc::format!("{program} liegt in keinem Systemordner (/usr/bin, /usr/sbin, ...)")),
        }
    };
    let mut all: Vec<&str> = Vec::new();
    // pkexec only from the system directories, never through the caller's PATH
    let mut pkexec = false;
    let tool = if elevated() {
        program
    } else {
        let Some(found) = ["/usr/bin/pkexec", "/bin/pkexec"].into_iter().find(|p| crate::file_exists_raw(p) == 1) else {
            return Err(format!("Root-Rechte nötig: sudo {} {}", program, args.join(" ")));
        };
        all.push(program);
        pkexec = true;
        found
    };
    all.extend_from_slice(args);
    let c = Command { program: tool, args: &all, cwd: None, env: &[] };
    let mut child = spawn(&c).map_err(|e| format!("{} startet nicht (Fehler {})", tool, e))?;
    let mut b = [0u8; 4096];
    loop {
        while let Ok(Some(n)) = child.read_stdout(&mut b) { if n == 0 { break; } }
        while let Ok(Some(n)) = child.read_stderr(&mut b) { if n == 0 { break; } }
        match child.try_wait() {
            // pkexec's own codes (a program that returns them itself looks the same)
            Ok(Some(126)) if pkexec => return Err(String::from("Die Rechteabfrage wurde abgelehnt")),
            Ok(Some(127)) if pkexec => return Err(format!("pkexec konnte {} nicht ausführen", program)),
            Ok(Some(code)) => return Ok(code),
            Ok(None) => crate::sleep_ms(100),
            Err(e) => return Err(format!("Fehler {}", e)),
        }
    }
}

// ------------------------------------------------------------------ the pseudo terminal (process_pty.rs)

const TCGETS: usize = 0x5401;
const TCSETS: usize = 0x5402;
const TIOCSCTTY: usize = 0x540E;
const TIOCGPGRP: usize = 0x540F;
const TIOCSWINSZ: usize = 0x5414;
const TIOCGPTPEER: usize = 0x5441;
const TIOCSPTLCK: usize = 0x4004_5431;
const TIOCGPTN: usize = 0x8004_5430;
const O_NOCTTY: usize = 0x100;
const SIGHUP: usize = 1;
const SIGKILL: usize = 9;
const SIGCONT: usize = 18;

fn ioctl(fd: &Fd, req: usize, arg: usize) -> isize {
    // SAFETY: the callers pass an argument of the size the request names, alive during the call.
    unsafe { syscall3(SYS_IOCTL, fd.0 as usize, req, arg) }
}
/// the terminal's side of a program (process_pty.rs)
pub(super) struct Tty { pid: i32, master: Fd, status: Option<i32> }
/// its output, read on a thread of its own
pub(super) struct Reader { master: Fd, pid: i32, pidfd: Option<Fd>, hup: bool, rest: usize }

pub(super) fn spawn_tty(c: &Command<'_>, cols: u16, rows: u16) -> Result<(Tty, Reader), u32> {
    let program = resolve(c.program)?;
    let exe = z(&program); let dir = c.cwd.map(z);
    let strs: Vec<Vec<u8>> = core::iter::once(c.program).chain(c.args.iter().copied()).map(z).collect();
    let mut argv: Vec<usize> = strs.iter().map(|s| s.as_ptr() as usize).collect(); argv.push(0);
    let envs = environment(c.env);
    let mut envp: Vec<usize> = envs.iter().map(|s| s.as_ptr() as usize).collect(); envp.push(0);
    let open = |path: &str, flags: usize| {
        let p = z(path);
        // SAFETY: openat with a NUL-terminated path.
        let r = unsafe { syscall6(SYS_OPENAT, AT_FDCWD, p.as_ptr() as usize, flags | O_CLOEXEC, 0, 0, 0) };
        if r < 0 { Err((-r) as u32) } else { away(Fd(r as i32)) }
    };
    let master = open("/dev/ptmx", O_RDWR | O_NOCTTY | O_NONBLOCK)?;
    let unlock = 0i32;
    if ioctl(&master, TIOCSPTLCK, &unlock as *const i32 as usize) < 0 { return Err(5); }
    // the program's side: from the master itself (Linux 4.13), so it is the right one in every
    // mount namespace; else by its number
    let r = ioctl(&master, TIOCGPTPEER, O_RDWR | O_NOCTTY | O_CLOEXEC);
    let slave = if r >= 0 { away(Fd(r as i32))? } else {
        let mut n = 0u32;
        if ioctl(&master, TIOCGPTN, &mut n as *mut u32 as usize) < 0 { return Err(5); }
        open(&format!("/dev/pts/{n}"), O_RDWR | O_NOCTTY)?
    };
    let size = [rows, cols, 0, 0];
    ioctl(&master, TIOCSWINSZ, size.as_ptr() as usize);
    let mut tio = [0u32; 16]; // the kernel's termios: 36 bytes, c_iflag first
    if ioctl(&slave, TCGETS, tio.as_mut_ptr() as usize) >= 0 {
        tio[0] |= 0x4000; // IUTF8: Backspace takes a whole character
        ioctl(&slave, TCSETS, tio.as_ptr() as usize);
    }
    let (failr, failw) = pipe()?;
    let out = copy(&master)?;
    let (dfl, nomask) = ([0usize; 4], [0u64; 1]); // SIG_DFL, the empty signal set (made before the fork)
    // SAFETY: the forked child uses only syscalls and preallocated buffers until exec/exit.
    let pid = unsafe {
        let pid = rt::os::fork();
        if pid == 0 {
            let mut failure = syscall3(SYS_SETSID, 0, 0, 0);
            if failure >= 0 { failure = syscall3(SYS_IOCTL, slave.0 as usize, TIOCSCTTY, 0); } // the session's terminal: Ctrl+C, job control
            for dst in 0..3 { if failure >= 0 { failure = rt::os::dup2(slave.0 as usize, dst); } }
            if failure >= 0 { if let Some(d) = &dir { failure = syscall3(SYS_CHDIR, d.as_ptr() as usize, 0, 0); } }
            if failure >= 0 {
                syscall3(SYS_CLOSE_RANGE, 3, 0xFFFF_FFFF, 4); // close_range(3, ~0, CLOSE_RANGE_CLOEXEC)
                // every signal back to SIG_DFL: this process may have been started with SIGINT, SIGQUIT or
                // SIGHUP ignored (& in a script, nohup), and the shell would pass that on to its programs
                for sig in 1..32 { syscall6(SYS_RT_SIGACTION, sig, dfl.as_ptr() as usize, 0, 8, 0, 0); }
                syscall6(SYS_RT_SIGPROCMASK, 2, nomask.as_ptr() as usize, 0, 8, 0, 0); // rt_sigprocmask(SIG_SETMASK, {})
                failure = syscall3(SYS_EXECVE, exe.as_ptr() as usize, argv.as_ptr() as usize, envp.as_ptr() as usize);
            }
            let code = (-failure) as u32;
            syscall3(SYS_WRITE, failw.0 as usize, &code as *const u32 as usize, 4);
            syscall3(SYS_EXIT_GROUP, 127, 0, 0);
            loop { core::hint::spin_loop(); }
        }
        pid
    };
    if pid < 0 { return Err((-pid) as u32); }
    let pid = pid as i32;
    drop(slave); drop(failw);
    let mut error = 0u32;
    // SAFETY: successful exec closes the error pipe; errors write exactly one u32.
    let n = loop { let r = unsafe { syscall3(SYS_READ, failr.0 as usize, &mut error as *mut u32 as usize, 4) }; if r != -4 { break r; } };
    if n != 0 { reap(pid); return Err(if error == 0 { 5 } else { error }); }
    // SAFETY: pidfd_open(pid, 0) of a child that is not reaped yet (Linux 5.3; else the reader asks now and then).
    let r = unsafe { syscall3(SYS_PIDFD_OPEN, pid as usize, 0, 0) };
    let pidfd = (r >= 0).then_some(Fd(r as i32));
    Ok((Tty { pid, master, status: None }, Reader { master: out, pid, pidfd, hup: false, rest: 65536 }))
}
impl Reader {
    /// wait for output -> its bytes; 0: the program ended (or closed its terminal and ended) and
    /// everything it wrote was read
    pub(super) fn read(&mut self, bytes: &mut [u8]) -> usize {
        let mut last = false; // the program ended: what is still on its way gets a moment
        loop {
            let gone = !matches!(status_of(self.pid), Ok(None));
            if !self.hup {
                match read(&self.master, bytes) {
                    Ok(None) => {}
                    Ok(Some(n)) if n > 0 => {
                        // (a program left in the background may write for ever: what a terminal
                        // holds at most is read after the end)
                        if gone { if self.rest < n { return 0; } self.rest -= n; }
                        return n;
                    }
                    _ => self.hup = true, // EIO: nobody has the terminal open any more
                }
            }
            if gone && (self.hup || last) { return 0; }
            last = gone;
            // struct pollfd { fd, events, revents }: POLLIN; a negative descriptor is skipped
            let mut fds = [[if self.hup { -1 } else { self.master.0 }, 1i32], [match &self.pidfd { Some(p) if !gone => p.0, _ => -1 }, 1]];
            let ms: i64 = if gone { 20 } else if self.pidfd.is_some() { -1 } else { 250 };
            let ts = [ms / 1000, ms % 1000 * 1_000_000];
            // SAFETY: ppoll on two live pollfd entries, a timespec or none, no signal mask.
            unsafe { syscall6(SYS_PPOLL, fds.as_mut_ptr() as usize, 2, if ms < 0 { 0 } else { ts.as_ptr() as usize }, 0, 8, 0); }
        }
    }
}
impl Tty {
    pub(super) fn write(&mut self, bytes: &[u8]) -> Result<usize, u32> {
        // SAFETY: borrowed buffer, owned non-blocking descriptor.
        let r = unsafe { syscall3(SYS_WRITE, self.master.0 as usize, bytes.as_ptr() as usize, bytes.len()) };
        if r == -11 || r == -4 { Ok(0) } else if r < 0 { Err((-r) as u32) } else { Ok(r as usize) }
    }
    pub(super) fn resize(&mut self, cols: u16, rows: u16) -> Result<(), u32> {
        let size = [rows, cols, 0, 0];
        let r = ioctl(&self.master, TIOCSWINSZ, size.as_ptr() as usize);
        if r < 0 { Err((-r) as u32) } else { Ok(()) }
    }
    pub(super) fn id(&self) -> u32 { self.pid as u32 }
    pub(super) fn try_wait(&mut self) -> Result<Option<i32>, u32> {
        if self.status.is_none() { self.status = status_of(self.pid)?; }
        Ok(self.status)
    }
    pub(super) fn foreground(&self) -> Option<u32> {
        let mut group = 0i32;
        (ioctl(&self.master, TIOCGPGRP, &mut group as *mut i32 as usize) >= 0 && group > 0 && group != self.pid).then_some(group as u32)
    }
    /// as a terminal that closes: SIGHUP to the foreground and the shell (which passes it to its
    /// jobs), SIGKILL for those that stay; what runs in the background on purpose (nohup) lives on
    pub(super) fn hangup(&mut self) {
        let fg = self.foreground();
        let signal = |sig: usize| {
            // SAFETY: a negative pid names a process group: the one setsid made for the program
            // (its zombie still reserves the number) and the one its terminal is given to.
            unsafe {
                if let Some(g) = fg { syscall3(SYS_KILL, -(g as isize) as usize, sig, 0); }
                syscall3(SYS_KILL, -(self.pid as isize) as usize, sig, 0);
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
        unsafe { syscall3(SYS_KILL, -(self.pid as isize) as usize, SIGKILL, 0); }
        reap(self.pid);
    }
}
