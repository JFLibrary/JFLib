// t_caps -- what plat::capabilities() reports against what the system's backend does
//
//   plattest --test caps      (in "all") every service called: one that is reported must work, one that is not must
//                             refuse.  Files, durable storage, the system's fonts, plugins (a library of the system,
//                             a file that is not there: a loader says why not), local IPC, threads, starting at login
//                             (switched off: there is nothing to switch off).  What needs a window or changes what the
//                             user copied is compared with the list below; it is called for real by --test window
//                             (macOS: the print dialogs), --test ios, --test clip and --test share-ui.
//
// The list says what a system has.  A new backend changes it together with lib/plat/capabilities.rs (Android and the
// browser: web.rs).

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use core::sync::atomic::{AtomicU32, Ordering::SeqCst};

use plat::*;

use crate::T;

/// what a call of the service says
enum Answer {
    Works,
    Refuses,
    /// not to find out without a window or the user's clipboard: what the system has (the list)
    Listed(bool),
}
use Answer::*;

fn works(ok: bool) -> Answer {
    if ok { Works } else { Refuses }
}

fn storage(path: &str) -> Answer {
    let bytes = b"plattest caps";
    let ok = write_file(path, bytes) && read_file(path).as_deref() == Some(&bytes[..]);
    let _ = delete(path);
    works(ok)
}

/// a font file in one of the system's font folders, at most four folders deep
fn font_in(dir: &str, depth: u32) -> bool {
    let (mut found, mut below) = (false, alloc::vec::Vec::new());
    dir_list(dir, &mut |name, is_dir, _| {
        if is_dir {
            below.push(format!("{dir}/{name}"));
        } else {
            let n = name.to_ascii_lowercase();
            found |= [".ttf", ".ttc", ".otf", ".otc"].iter().any(|e| n.ends_with(e));
        }
    });
    found || depth > 0 && below.iter().any(|d| font_in(d, depth - 1))
}

/// a loader opens a file and says what is wrong with it; without one every file is refused as no library (LIBE_FORMAT)
fn plugins(missing: &str) -> Answer {
    if cfg!(windows) {
        // (a missing file is LIBE_FORMAT here, too: t_lib.rs; a DLL of the system has imports: LIBE_DEPS)
        let dll = format!("{}\\System32\\version.dll", env("SystemRoot").unwrap_or_else(|| String::from("C:\\Windows")));
        return works(!matches!(lib_open(&dll), Err(LIBE_FORMAT | LIBE_IO)));
    }
    works(!matches!(lib_open(missing), Err(LIBE_FORMAT)))
}

fn threads() -> Answer {
    let n = Arc::new(AtomicU32::new(0));
    let m = n.clone();
    match thread_spawn(0, Box::new(move || m.store(7, SeqCst))) {
        Some(t) => {
            t.join();
            works(n.load(SeqCst) == 7)
        }
        None => Refuses,
    }
}

#[cfg(not(target_os = "android"))]
fn local_ipc() -> Answer {
    let Ok(mut l) = control_ipc::Listener::bind("plattest-caps") else { return Refuses };
    if l.endpoint().is_empty() || !matches!(l.accept(), Ok(None)) {
        return Refuses;
    }
    // (Windows: a named pipe, which net's Unix sockets do not reach)
    #[cfg(not(windows))]
    {
        let Ok(_client) = net::connect_unix(l.endpoint(), 2000) else { return Refuses };
        for _ in 0..200 {
            if let Ok(Some(_)) = l.accept() {
                return Works;
            }
            sleep_ms(5);
        }
        Refuses
    }
    #[cfg(windows)]
    Works
}

#[cfg(target_os = "android")]
fn local_ipc() -> Answer {
    Refuses // (no such module: docs/ANDROID.md)
}

fn shell() -> Answer {
    // Linux: the file, not the portal of the user's desktop (autostart.rs), in a folder of its own
    let old = (env("XDG_CONFIG_HOME"), env("jfgui_AUTOSTART"));
    if cfg!(target_os = "linux") {
        let dir = format!("{}/plattest_caps_{}", temp_dir().unwrap_or_else(|| String::from("/tmp")).trim_end_matches('/'), time_us());
        setenv("XDG_CONFIG_HOME", Some(&dir));
        setenv("jfgui_AUTOSTART", Some("file"));
    }
    let r = autostart_set(false, &[]);
    if cfg!(target_os = "linux") {
        setenv("XDG_CONFIG_HOME", old.0.as_deref());
        setenv("jfgui_AUTOSTART", old.1.as_deref());
    }
    works(!matches!(r, Err(AutostartError::Unavailable)))
}

/// the program runs under UIKit's host (tools/apple.py simapp), not from a console: only there iOS has a share sheet
fn ios_host() -> bool {
    #[cfg(target_os = "ios")]
    return ios_pad_view().is_some();
    #[cfg(not(target_os = "ios"))]
    false
}

pub fn t_caps(t: &mut T) {
    let caps = capabilities();
    let (apple, ios, android) = (cfg!(target_vendor = "apple"), cfg!(target_os = "ios"), cfg!(target_os = "android"));
    let temp = format!("{}/plattest_caps_{}.txt", temp_dir().unwrap_or_else(|| String::from(".")).trim_end_matches('/'), time_us());
    let missing = format!("{temp}.so");
    let fonts = policy::font_dirs();
    let rows: [(u64, &str, Answer); 14] = [
        (CAP_FILE_READ | CAP_FILE_WRITE, "files", storage(&temp)),
        (CAP_PERSISTENT_STORAGE, "durable storage", storage("data://plattest-caps.txt")),
        (CAP_CLIPBOARD_TEXT, "clipboard: text", Listed(true)),
        (CAP_CLIPBOARD_RICH, "clipboard: rich text", Listed(true)),
        (CAP_CLIPBOARD_IMAGE, "clipboard: images", Listed(true)),
        (CAP_PRINT, "printing a page", Listed(!ios)),
        (CAP_PRINT_PAGES, "printing several pages", Listed(!apple)),
        // (a machine without a single font file says nothing about the backend)
        (CAP_SYSTEM_FONTS, "the system's fonts", if fonts.iter().any(|d| font_in(d, 4)) { Works } else { Listed(true) }),
        (CAP_NATIVE_PLUGINS, "native plugins", plugins(&missing)),
        (CAP_LOCAL_IPC, "local IPC", local_ipc()),
        (CAP_WINDOWING, "windows", Listed(true)),
        (CAP_THREADS, "threads", threads()),
        (CAP_SHELL_INTEGRATION, "starting at login", shell()),
        (CAP_SHARE, "the share sheet", Listed(cfg!(any(windows, target_os = "macos")) || android || ios_host())),
    ];
    let mut seen = 0;
    for (cap, name, answer) in rows {
        seen |= cap;
        let on = caps.supports(cap);
        let (ok, how) = match answer {
            Works => (on, "works"),
            Refuses => (!on, "refuses"),
            Listed(want) => (on == want, if want { "there, by the list" } else { "not there, by the list" }),
        };
        t.check(ok, &format!("caps: {name}: {how}, {}", if on { "reported" } else { "not reported" }));
        let reason = caps.unavailable_reason(cap);
        t.check(reason.is_some() != on && reason != caps.unavailable_reason(1 << 63), &format!("caps: {name}: a reason only where it is missing"));
    }
    t.check(caps.available & !seen == 0, &format!("caps: every service reported is called here ({:#x})", caps.available & !seen));
    // the shared rules of both ways to print hold without a window: never a dialog, a job without pixels is refused
    let mut job = PrintJob::new(None, "plattest");
    t.check(print(&mut job) != 0, "caps: a job without pixels does not print");
}
