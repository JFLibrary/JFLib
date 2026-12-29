// t_pty -- plattest --test pty: plat::process::Command::spawn_pty, a program in a terminal of its
// own: it sees a terminal of the size asked for, gets typed keys and Ctrl+C, hears of a new size;
// Pty::foreground, exit codes, wake-ups, more output than anybody reads, hanging up.  The programs
// are the system's shells: sh, or cmd.exe on Windows.  Wine (9) gives a program in a pseudo console
// no standard handles and has no ResizePseudoConsole: there the shells open CON themselves and the
// new size is not checked.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use plat::process::{Command, Pty};
use plat::{process_alive, sleep_ms, time_us};

use crate::T;

fn start(args: &[&str]) -> Option<Pty> {
    let program = if cfg!(windows) { "cmd.exe" } else { "sh" };
    Command { program, args, cwd: None, env: &[] }.spawn_pty(100, 30).ok()
}

// read until done says so, the program ended or ms passed -> the output, whether done said so
fn until(p: &mut Pty, out: &mut Vec<u8>, ms: u64, mut done: impl FnMut(&str, &mut Pty) -> bool) -> bool {
    let end = time_us() + ms * 1000;
    loop {
        p.read(out);
        if done(&String::from_utf8_lossy(out), p) {
            return true;
        }
        if time_us() > end {
            return false;
        }
        sleep_ms(2);
    }
}

fn ended(p: &mut Pty, out: &mut Vec<u8>) -> Option<i32> {
    let mut code = None;
    until(p, out, 10_000, |_, p| {
        code = p.ended();
        code.is_some()
    });
    code
}

// a process that runs: not one that ended and that init has not reaped yet (in a container that may
// take long)
fn runs(pid: u32) -> bool {
    let stat = plat::read_file(&format!("/proc/{pid}/stat")).map(|b| String::from_utf8_lossy(&b).into_owned());
    process_alive(pid) && !stat.is_some_and(|s| s.rsplit(") ").next().is_some_and(|x| x.starts_with('Z')))
}

pub fn t_pty(t: &mut T) {
    let missing = Command { program: "plattest-no-such-program-xyz", args: &[], cwd: None, env: &[] }.spawn_pty(80, 24);
    t.check(missing.err() == Some(2), "pty: a missing program -> 2 (not found)");
    if cfg!(windows) { windows(t) } else { unix(t) }
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn std_handles(new: Option<[isize; 3]>) -> [isize; 3] {
    #[link(name = "kernel32", kind = "raw-dylib")]
    unsafe extern "system" {
        fn GetStdHandle(which: u32) -> isize;
        fn SetStdHandle(which: u32, h: isize) -> i32;
    }
    // SAFETY: the three slots of this process (STD_INPUT_HANDLE = -10 and the next two); only this
    // thread runs, and what was in them is put back.
    unsafe {
        let old = [10u32, 11, 12].map(|n| GetStdHandle(n.wrapping_neg()));
        if let Some(new) = new {
            for (n, h) in [10u32, 11, 12].into_iter().zip(new) {
                SetStdHandle(n.wrapping_neg(), h);
            }
        }
        old
    }
}
#[cfg(not(windows))]
fn std_handles(_: Option<[isize; 3]>) -> [isize; 3] {
    [0; 3]
}

// this process ignores Ctrl+C, as one started with & in a script does: a program inherits that
#[cfg(windows)]
#[allow(unsafe_code)]
fn ignore_ctrl_c(on: bool) {
    #[link(name = "kernel32", kind = "raw-dylib")]
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(handler: usize, add: i32) -> i32;
    }
    // SAFETY: no handler of our own, only the flag of this process.
    unsafe { SetConsoleCtrlHandler(0, on as i32) };
}
#[cfg(not(windows))]
fn ignore_ctrl_c(_: bool) {}

// ... and whether it does (ConsoleFlags in the parameters the PEB names)
#[cfg(windows)]
#[allow(unsafe_code)]
fn ignores_ctrl_c() -> bool {
    #[link(name = "ntdll", kind = "raw-dylib")]
    unsafe extern "system" {
        fn RtlGetCurrentPeb() -> *const u8;
    }
    // SAFETY: two reads in structures that live as long as the process.
    unsafe { *(*(RtlGetCurrentPeb().add(0x20) as *const *const u8)).add(0x18) & 1 != 0 }
}
#[cfg(not(windows))]
fn ignores_ctrl_c() -> bool {
    true
}

fn windows(t: &mut T) {
    // with this process's own handles (redirected here), then without any, as an app started from
    // the desktop: the output is the console's both times
    let old = std_handles(None);
    let wine = plat::process::find("winecfg").is_some();
    let mut out = Vec::new();
    if let Some(mut p) = start(&["/d", "/c", if wine { "echo umgeleitet>CON" } else { "echo umgeleitet" }]) {
        ended(&mut p, &mut out);
    }
    std_handles(Some([0; 3]));
    let r = windows_shells(wine);
    std_handles(Some(old));
    t.check(String::from_utf8_lossy(&out).contains("umgeleitet"), "pty: the output arrives, also when this process's own is redirected");
    for (ok, what) in r {
        t.check(ok, &what);
    }
}

// (the results are printed once this process has its handles back)
fn windows_shells(wine: bool) -> Vec<(bool, String)> {
    let mut r: Vec<(bool, String)> = Vec::new();
    let mut check = |ok: bool, what: &str| r.push((ok, String::from(what)));
    let mut out = Vec::new();
    let Some(mut p) = start(&["/d", "/c", if wine { "echo hallo>CON&exit 7" } else { "echo hallo&exit 7" }]) else {
        check(false, "pty: cmd.exe starts in a pseudo console");
        return r;
    };
    check(p.size() == (100, 30) && p.id() != 0, "pty: its size and process id");
    let code = ended(&mut p, &mut out);
    check(String::from_utf8_lossy(&out).contains("hallo"), "pty: the output arrives");
    check(code == Some(7), &format!("pty: the exit code ({code:?})"));
    drop(p);

    ignore_ctrl_c(true);
    let shell = start(&["/d", "/q", if wine { "/c" } else { "/k" }, if wine { "cmd /d /q /k prompt $G <CON >CON 2>&1" } else { "prompt $G" }]);
    let still = ignores_ctrl_c();
    ignore_ctrl_c(false);
    check(still && (!cfg!(windows) || !ignores_ctrl_c()), "pty: this process goes on ignoring Ctrl+C when it did");
    let (mut out, Some(mut p)) = (Vec::new(), shell) else {
        check(false, "pty: an interactive cmd.exe starts");
        return r;
    };
    until(&mut p, &mut out, 10_000, |s, _| s.contains('>'));
    check(p.foreground().is_some() == wine, "pty: nothing in the foreground at the prompt");
    let _ = p.write(b"set /a 1200+34\r");
    check(until(&mut p, &mut out, 10_000, |s, _| s.contains("1234")), "pty: typed keys reach the shell");
    check(wine || p.resize(90, 20).is_ok() && p.size() == (90, 20), "pty: a new size");
    if !wine {
        let _ = p.write(b"ping -n 60 127.0.0.1\r");
        let runs = until(&mut p, &mut out, 10_000, |s, p| p.foreground().is_some() && s.contains("127.0.0.1: "));
        let _ = p.write(&[3]);
        check(runs && until(&mut p, &mut out, 10_000, |_, p| p.foreground().is_none()), "pty: Ctrl+C ends that program, also when this process ignores it");
    }
    let _ = p.write(b"cmd /d /q /k prompt $L\r");
    check(until(&mut p, &mut out, 10_000, |_, p| p.foreground().is_some()), "pty: the program a shell started is in the foreground");
    let (pid, t0) = (p.id(), time_us());
    drop(p);
    let ms = (time_us() - t0) / 1000;
    check(ms < 3000 && !process_alive(pid), &format!("pty: hanging up ends the shell (under 3 s: {})", ms < 3000));
    r
}

/// the process of the check above: it ignores the signals itself
pub fn t_pty_ignoring(t: &mut T) {
    let (mut out, Some(mut p)) = (Vec::new(), start(&["-c", "echo bereit; exec cat"])) else {
        t.check(false, "pty: starts");
        return;
    };
    until(&mut p, &mut out, 5000, |s, _| s.contains("bereit"));
    let _ = p.write(&[3]);
    let ok = until(&mut p, &mut out, 1500, |_, p| p.ended() == Some(130));
    t.check(ok, "pty: Ctrl+C");
    drop(p);
    // (hanging up kills after a while what ignores the signal: here it has to end by itself)
    let (mut out, Some(mut p)) = (Vec::new(), start(&["-c", "echo bereit; exec sleep 60"])) else {
        t.check(false, "pty: sh starts for SIGHUP");
        return;
    };
    until(&mut p, &mut out, 5000, |s, _| s.contains("bereit"));
    let t0 = time_us();
    drop(p);
    t.check(time_us() - t0 < 100_000, "pty: SIGHUP");
}

fn unix(t: &mut T) {
    // a terminal of the size asked for
    let mut out = Vec::new();
    let Some(mut p) = start(&["-c", "test -t 0 && test -t 1 && test -t 2 && echo ja; stty size; echo \"$TERM $COLORTERM\"; exit 7"]) else {
        t.check(false, "pty: sh starts in a pseudo terminal");
        return;
    };
    let code = ended(&mut p, &mut out);
    let s = String::from_utf8_lossy(&out).into_owned();
    t.check(s.contains("ja\r\n") && s.contains("30 100\r\n"), "pty: stdin, stdout and stderr are a terminal of 100 x 30");
    t.check(s.contains("xterm-256color truecolor"), "pty: TERM and COLORTERM");
    t.check(code == Some(7) && p.ended() == Some(7), "pty: the exit code, asked twice");
    drop(p);

    // keys, their echo, Ctrl+C
    let (mut out, Some(mut p)) = (Vec::new(), start(&["-c", "echo bereit; exec cat"])) else {
        t.check(false, "pty: sh starts for the keys");
        return;
    };
    until(&mut p, &mut out, 5000, |s, _| s.contains("bereit"));
    let n = p.write("grüß\n".as_bytes());
    t.check(n == Ok(7), "pty: write takes the bytes");
    t.check(until(&mut p, &mut out, 5000, |s, _| s.matches("grüß\r\n").count() == 2), "pty: the terminal's echo, then the program's answer");
    // (IUTF8: Backspace takes the whole ü)
    let _ = p.write("aü\u{7f}b\n".as_bytes());
    t.check(until(&mut p, &mut out, 5000, |s, _| s.contains("\r\nab\r\n")), "pty: Backspace takes a whole UTF-8 character");
    t.check(p.ended().is_none(), "pty: it still runs");
    let _ = p.write(&[3]);
    let code = ended(&mut p, &mut out);
    t.check(code == Some(130), &format!("pty: Ctrl+C is SIGINT (128 + 2: {code:?})"));
    drop(p);

    // a new size
    let (mut out, Some(mut p)) = (Vec::new(), start(&["-c", "trap 'stty size; exit 3' WINCH; echo bereit; while :; do sleep 0.02; done"])) else {
        t.check(false, "pty: sh starts for a new size");
        return;
    };
    until(&mut p, &mut out, 5000, |s, _| s.contains("bereit"));
    t.check(p.resize(90, 20).is_ok() && p.size() == (90, 20), "pty: resize");
    t.check(ended(&mut p, &mut out) == Some(3) && String::from_utf8_lossy(&out).contains("20 90"), "pty: the program hears of it (SIGWINCH) and asks the new size");
    drop(p);

    // an interactive shell: job control, the foreground, hanging up
    let env = [("PS1", Some("> ")), ("ENV", None), ("HISTFILE", None)];
    let shell = Command { program: "sh", args: &["-i"], cwd: Some("/"), env: &env }.spawn_pty(80, 24);
    let (mut out, Ok(mut p)) = (Vec::new(), shell) else {
        t.check(false, "pty: an interactive sh starts");
        return;
    };
    until(&mut p, &mut out, 5000, |s, _| s.ends_with("> "));
    t.check(p.foreground().is_none(), "pty: nothing in the foreground at the prompt");
    let _ = p.write(b"pwd; sleep 60\n");
    t.check(until(&mut p, &mut out, 5000, |s, p| p.foreground().is_some() && s.contains("\r\n/\r\n")), "pty: the shell gives the terminal to the program it runs; the working folder");
    let _ = p.write(&[3]);
    t.check(until(&mut p, &mut out, 5000, |_, p| p.foreground().is_none()), "pty: Ctrl+C ends that program, the shell stays");
    // one job in the background that writes, one in the foreground
    let _ = p.write(b"yes x & sleep 60\n");
    until(&mut p, &mut out, 5000, |s, p| p.foreground().is_some() && s.contains("x\r\nx\r\n"));
    let (pid, job, t0) = (p.id(), p.foreground().unwrap_or(0), time_us());
    drop(p);
    let ms = (time_us() - t0) / 1000;
    t.check(ms < 1000, "pty: hanging up takes less than a second");
    let gone = (0..100).any(|_| { sleep_ms(10); !runs(pid) && !runs(job) });
    t.check(job != 0 && gone, "pty: ... and ends the shell and what ran in the foreground");

    // ... also while it writes and nobody reads (macOS: a shell that ends waits for the reader of its output)
    let mut slow = 0;
    for _ in 0..5 {
        let Some(p) = start(&["-c", "exec yes x"]) else {
            t.check(false, "pty: sh starts for a program that writes on");
            return;
        };
        sleep_ms(100);
        let t0 = time_us();
        drop(p);
        slow = slow.max((time_us() - t0) / 1000);
    }
    t.check(slow < 1000, "pty: ... also while a program writes what nobody reads");

    // more output than anybody reads: the program waits, nothing is lost
    let Some(mut p) = start(&["-c", "head -c 3000000 /dev/zero | tr '\\0' x; echo ENDE"]) else {
        t.check(false, "pty: sh starts for much output");
        return;
    };
    sleep_ms(200);
    let mut out = Vec::new();
    p.read(&mut out);
    t.check(!out.is_empty() && out.len() <= 300 << 10, "pty: unread output is bounded");
    let code = ended(&mut p, &mut out);
    let xs = out.iter().filter(|&&b| b == b'x').count();
    t.check(code == Some(0) && xs == 3_000_000 && out.ends_with(b"ENDE\r\n"), "pty: 3 MB arrive in full, the end last");
    drop(p);

    // signals this process ignores (an app started with & in a script, or by nohup) are not ignored
    // in the terminal: a second plattest, started so, does the check
    let exe = plat::current_exe().unwrap_or_default();
    let ignoring = Command { program: "sh", args: &["-c", "trap '' HUP INT QUIT TERM; exec \"$0\" --test pty-ignoring", &exe], cwd: None, env: &[] };
    let code = ignoring.spawn().ok().and_then(|mut c| {
        (0..2500).find_map(|_| {
            sleep_ms(4);
            c.try_wait().ok().flatten()
        })
    });
    t.check(code == Some(0), &format!("pty: Ctrl+C and hanging up work also when this process ignores the signals ({code:?})"));

    // what a shell leaves in the background does not keep the terminal open
    let (mut out, Some(mut p)) = (Vec::new(), start(&["-c", "trap '' HUP; sleep 3 & echo da; exit 4"])) else {
        t.check(false, "pty: sh starts for a background job");
        return;
    };
    let t0 = time_us();
    let code = ended(&mut p, &mut out);
    t.check(code == Some(4) && time_us() - t0 < 2_000_000 && out.starts_with(b"da"), "pty: the end comes with the program, not with its background job");
    drop(p);

    // the window loop is woken for output and for the end
    let mut n = 0;
    plat::wait_events(time_us() + 1000, &mut |_| {}); // (what waited from before)
    let Some(mut p) = start(&["-c", "sleep 0.1; echo x; sleep 0.1"]) else {
        t.check(false, "pty: sh starts for the wake-ups");
        return;
    };
    let end = time_us() + 5_000_000;
    let mut out = Vec::new();
    while p.ended().is_none() && time_us() < end {
        plat::wait_events(end, &mut |e| n += (e.typ == plat::E_WAKE) as u32);
        p.read(&mut out);
    }
    t.check(p.ended() == Some(0) && (2..=6).contains(&n), &format!("pty: plat::wake for the output and the end, no polling ({})", (2..=6).contains(&n)));
}
