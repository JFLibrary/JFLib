// JFCode -- a code editor in the arrangement of VSCode, built on JFLib alone, in the NetLab look
//
//   JFCode [FOLDER] [FILE ..]     the window: the folder in the explorer, the files in tabs
//   JFCode --check                the self-checks without a window (t_core.rs); exit code 1 on a failure
//   JFCode --version
//   JFCode --script tests/x.uis [FOLDER]     a test script (docs/guide/12-testing.md)
//   JFCode --copy FOLDER [FILE ..]           a copy of the folder in memory: nothing on disk changes (for test scripts)
//   JFCODE_ADAPTER=PROGRAM        the debug adapter instead of the first installed one
//   JFCODE_SERVERS=1              language servers in a test script too
//
// Languages: JFScript (services and debugger inside the app), Rust, Rattle and AnTT, Markdown and HTML with a preview,
// UIS (JFLib's test scripts), CSS, JavaScript, JSON, TOML, INI, WAT, WGSL, Python, C/C++, shell, YAML, Bazel, plain text.
//
// The parts:
//   app.rs         the state, every command, the timer that polls everything that takes time
//   commands.rs    the command table, the menus            shell.rs    the window, status bar, dialogs
//   editor.rs      groups, tabs, the text, previews        side.rs     explorer, search, git, debugger, outline
//   panel.rs       problems, output, console, terminal     palette.rs  the quick pick
//   docs.rs        an open file                            ws.rs       the open folder
//   lang/          the languages: table, grammars, UIS     assist.rs   completion, hover, signature help
//   lsp.rs         language servers                        debug/      the debugger: JFScript, debug adapters
//   tasks.rs       build, run, test; errors in the output  term.rs     the shells
//   tree.rs git.rs search.rs proc.rs rpc.rs settings.rs icons.rs paint.rs util.rs
//   t_core.rs      the self-checks
#![no_std]
#![no_main]
#![deny(unsafe_code)]

extern crate alloc;

mod app;
mod assist;
mod commands;
mod debug;
mod docs;
mod editor;
mod git;
mod icons;
mod lang;
mod lsp;
mod paint;
mod palette;
mod panel;
mod proc;
mod rpc;
mod search;
mod settings;
mod shell;
mod side;
mod t_core;
mod tasks;
mod term;
mod tree;
mod util;
mod ws;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use ui::i18n::Catalog;
use ui::*;

/// the app's own version: version= of apps/JFCode/PACKAGE (the library's is plat::VERSION)
pub const APP_VERSION: &str = rt::app_version!();

const DESC: AppDesc = AppDesc {
    title: "JFCode",
    flags: AF_RESIZABLE | AF_CUSTOM_TITLEBAR | AF_SAVE_STATE,
    w: 1360,
    h: 860,
    min_w: 640,
    min_h: 420,
    cmds: &commands::CMDS,
    menubar: &commands::MENUBAR,
    ..AppDesc::NONE
};

/// the options of the library and of the app that take a value
const VALUES: &[&str] = &[
    "--script", "--shot", "--size", "--scale", "--theme", "--theme-file", "--accent", "--contrast", "--text-scale", "--anim", "--threads", "--simd", "--auto-close",
    "--lang", "--locale", "--style",
];

/// the files and folders of the command line
fn files() -> Vec<String> {
    let mut v = Vec::new();
    let mut it = plat::args().into_iter().skip(1);
    while let Some(a) = it.next() {
        if VALUES.contains(&a.as_str()) {
            it.next();
        } else if !a.starts_with("--") {
            v.push(a);
        }
    }
    if plat::args().iter().any(|a| a == "--copy")
        && let Some(root) = v.iter().find(|p| plat::file_exists(p) == 2).map(|p| util::absolute(p))
    {
        let to = format!("mem://{}", util::file_name(&root));
        if !copy(&root, &to, 0) {
            plat::write_stderr(format!("--copy: {root} hat zu viele Ebenen\n").as_bytes());
            plat::exit(2);
        }
        for p in &mut v {
            let a = util::absolute(p);
            if let Some(q) = in_copy(&root, &to, &a) {
                *p = q;
            } else {
                // (such a file would open on the disk, where saving is not a test any more)
                plat::write_stderr(format!("--copy: {p} liegt nicht in {root}\n").as_bytes());
                plat::exit(2);
            }
        }
    }
    v
}

/// where the copy `to` of the folder root has the file a; a name nobody has yet stays as it is
pub fn in_copy(root: &str, to: &str, a: &str) -> Option<String> {
    let rel = util::below(root, a).then(|| &a[root.len()..])?;
    let q = format!("{to}{rel}");
    if plat::file_exists(&q) != 0 || plat::file_exists(a) == 0 {
        return Some(q);
    }
    // a disk that ignores case finds it under another spelling than the copy has.  The disk says which: the copy lacks a
    // file that could not be read, and one that differs only in case is not meant then
    let q = format!("{to}{}", &spelled(root, rel)?[root.len()..]);
    (plat::file_exists(&q) != 0).then_some(q)
}

/// the path below dir that is `rel` but for upper and lower case, as the folders list it
pub fn spelled(dir: &str, rel: &str) -> Option<String> {
    let mut at = String::from(dir);
    for s in rel.split('/').filter(|s| !s.is_empty()) {
        let mut hit: Option<String> = None;
        plat::dir_list(&at, &mut |n, _, _| {
            if n == s || hit.is_none() && n.to_lowercase() == s.to_lowercase() {
                hit = Some(String::from(n));
            }
        });
        at = util::join(&at, &hit?);
    }
    Some(at)
}

// false: folders lie deeper than this goes (a link may lead back up)
fn copy(from: &str, to: &str, depth: u32) -> bool {
    plat::mkdir(to);
    let mut l = Vec::new();
    plat::dir_list(from, &mut |n, d, _| {
        if n != "." && n != ".." {
            l.push((String::from(n), d));
        }
    });
    for (n, d) in l {
        let (a, b) = (util::join(from, &n), util::join(to, &n));
        if d {
            if depth == 20 || !copy(&a, &b, depth + 1) {
                return false;
            }
        } else if let Some(x) = plat::read_file(&a) {
            plat::write_file(&b, &x);
        }
    }
    true
}

fn run() -> i32 {
    let args = plat::args();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        plat::write_stdout(format!("JFCode {} (JFLib {})\n", APP_VERSION, plat::VERSION).as_bytes());
        return 0;
    }
    if args.iter().any(|a| a == "--check") {
        return t_core::run();
    }
    i18n::set_catalog(Catalog::from_tsv(include_str!("../locales/ui.tsv")).with_library_languages());
    ui::launch(&DESC.translated(), app::Code::new(files()), &style::STYLE)
}

ui::main!(run());
