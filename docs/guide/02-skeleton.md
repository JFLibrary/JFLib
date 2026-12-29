# 2. Skeleton

This chapter shows how a JFLib app is put together. You create a project, look at the smallest complete app,
build it and learn which file goes where. The later sections cover apps that use Rust's standard library
(`std`) and apps inside the JFLib repository.

| You want to | Read |
|---|---|
| start a new app | [Create your app](#create-your-app) |
| understand the code of an app | [The smallest complete app](#the-smallest-complete-app) |
| build, start and package it | [Build and run](#build-and-run) |
| use crates that need `std` | [An app with std](#an-app-with-std) |
| add winit, egui or tokio | [Leave the window loop to JFLib](#leave-the-window-loop-to-jflib) |
| write an app in the JFLib repository | [Create an app in this repository](#create-an-app-in-this-repository) |
| know what a file is for | [Where the files of an app live](#where-the-files-of-an-app-live) |

## Create your app

Install the tool `cargo jflib` once. Then create a project, start it and test it:

```sh
cargo install cargo-jflib
cargo jflib new notes        # makes the folder notes/
cd notes
cargo run                    # opens the window
cargo jflib test             # builds it, runs tests/*.uis
cargo jflib watch            # hot reload while you edit
```

[Chapter 30](30-inspector.md) explains hot reload. The project is a small working app:

| File | Content |
|---|---|
| `Cargo.toml` | the one dependency `jflib`, and the profiles JFLib needs (`panic = "abort"`) |
| `build.rs` | the build script, it calls `jflib_build::app()` |
| `src/` | the app. Its code says `use jflib::{style, ui};`. |
| `tests/smoke.uis` | a first test script |
| `.cargo/config.toml` | the linker for Windows. Linux needs no settings here. |

The README of the crate `jflib` names every file.

## The smallest complete app

This is the template `apps/template/main.rs`, here without its translations. It shows a text that counts
clicks, a button that counts and a button that resets:

```rust
#![no_std]
#![no_main]
#![deny(unsafe_code)]

extern crate alloc;

use ui::*;

const ID_HELLO: u32 = 100;
const ID_RESET: u32 = 101;
const CMD_RESET: u32 = 1;

const DESC: AppDesc = AppDesc {
    title: "JFLib Template",
    flags: AF_RESIZABLE,
    w: 480,
    h: 320,
    min_w: 320,
    min_h: 240,
    ..AppDesc::NONE
};

#[derive(Default)]
struct Template {
    count: i32,
}

impl App for Template {
    // one vertical stack: title, text, two buttons
    fn frame(&mut self, ui: &mut Ui) {
        ui.box_begin(0, BOX_V | pad(24), 12);
        ui.text(TS_TITLE, "Hallo, JFLib!");
        ui.text(TS_BODY | TX_SECONDARY, &alloc::format!("Klicks: {}", self.count));
        ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
        if ui.accent_button(ID_HELLO, "Klick mich") & EV_ACT != 0 {
            self.count += 1;
        }
        if ui.button(ID_RESET, "Zurücksetzen") & EV_ACT != 0 {
            ui.cmd_run(CMD_RESET, 0); // commands run after the frame
        }
        ui.box_end();
        ui.box_end();
    }

    fn command(&mut self, _ui: &mut Ui, id: u32, _arg: u32) -> bool {
        if id != CMD_RESET {
            return false;
        }
        self.count = 0;
        true
    }
}

ui::main!(ui::launch(&DESC, Template::default(), &style::STYLE));
```

Every app has these four parts:

1. `DESC` describes the window: title, size, flags.
2. `Template` holds your data.
3. `impl App` holds the behaviour. `frame` describes the user interface, `command` carries out commands.
   [Chapter 3](03-model.md) explains both.
4. `ui::main!` starts the app.

### Describe the window: `AppDesc`

Always end with `..AppDesc::NONE`. New fields then keep their defaults. All sizes are in DIP, pixels at a
display scale of 100 %.

| Field | Meaning |
|---|---|
| `title` | the title of the window |
| `flags` | the `AF_*` flags, see below |
| `w`, `h` | the size at the start, without the frame |
| `min_w`, `min_h` | the smallest size, without the frame |
| `accent` | an accent colour `0xRRGGBB`. 0 takes the style's. |
| `cmds` | the command table, see [chapter 6](06-commands-and-menus.md) |
| `menubar` | the menu bar, see [chapter 6](06-commands-and-menus.md) |

| Flag | Meaning |
|---|---|
| `AF_RESIZABLE` | the user can resize the window |
| `AF_CUSTOM_TITLEBAR` | the app draws its own title bar, see [chapter 7](07-dialogs-and-windows.md) |
| `AF_DARK` | always dark |
| `AF_LIGHT` | always light |
| `AF_SINGLE_INSTANCE` | one window per user: later starts hand their command line over to it |
| `AF_SAVE_STATE` | remembers where the main and tool windows were |
| `AF_LOG_FILE` | also writes the log to a file, `logs://APP.log` |
| `AF_GPU_3D` | the app shows 3D views (`ui.gpu_view`) |

### Start the app: `ui::launch` and `ui::main!`

`ui::launch(desc, app, style)` takes ownership of the app.

| Where it runs | What it does |
|---|---|
| Native | It reads the command line. Then it opens a window, or runs without one (`--shot`, `--script`). |
| Browser | It keeps the app in the shared worker runtime. |

`style::STYLE` is the style crate that the build linked as `style`, see
[chapter 11](11-styles-and-fonts.md). The older `ui::run` remains for native apps that lend their app object
instead of handing it over.

`ui::main!` defines the symbol `jfgui_main`, which the platform's entry point calls. Its unsafe parts are this
symbol and, with std, the `fn main`. They come from the macro, and the `unsafe_code` lint does not look
into macros of other crates. So your crate may even say `#![forbid(unsafe_code)]`, and the macro needs no `allow`.

## Build and run

An app of your own builds with Cargo:

```sh
cargo run                                        # build and start (Windows, Linux, macOS)
cargo build --release                            # opt-level 2 + LTO, the profile of Cargo.toml
JFLIB_STYLE=kde cargo run                        # another style built in
cargo jflib watch                                # hot reload
cargo jflib web --serve                          # the browser: scalar, SIMD, threads
cargo jflib android --install                    # an APK on a phone or the emulator
cargo jflib package --formats all                # setup, MSIX, .deb, AppImage, RPM, Flatpak
```

[PACKAGING.md](../PACKAGING.md) describes the packages.

### In this repository

```sh
python build_rs.py app NAME                    # build/win/NAME.exe and build/linux/NAME
python build_rs.py app NAME --target win       # one target
python build_rs.py run NAME -- --shot out.png  # build and start (Linux: --target linux, via WSL)
python build_rs.py watch NAME                  # hot reload: build on save, restart in the session
python build_rs.py app NAME --style kde --out build/kde
python build_rs.py app NAME --release          # opt-level 2 + LTO
python build_rs.py app NAME --profile size     # smaller release variant (packages)
```

Development builds are incremental. Use `--out build/<name>` when several agents build at the same time.

### What the manifest and the build script do

| File | Task |
|---|---|
| `Cargo.toml` | names the library crates the sources use (`ui`, `gfx`, `text`, `plat` and others) and the app's style as `style` |
| `build.rs` | `jflib_build::app()` hands `PERMISSIONS`, `PACKAGE`, `assets/` and `res/app.ico` to the program |

`build_rs.py new` writes the `Cargo.toml`. `build_rs.py check` says when a crate is missing in it.

## An app with std

JFLib itself is `no_std` and brings what an app needs from one hand: windows and controls, files, the network,
threads and async tasks, images, documents, sound. Write your app `no_std` as well where you can. Look in
[API.md](../API.md) before you add a crate.

If you do need a crate that uses `std`, turn on the feature `std` of `jflib`. Then every `std` crate links:

```sh
cargo jflib new --std notes  # the same template with std
```

```toml
[dependencies]
jflib = { features = ["std"], version = "0.2" }
```

The program then has std's entry point, panic handler and allocator instead of JFLib's own. A panic still ends
with JFLib's crash report (`rt::panic_hook`).

### What changes in the project

| File | With std |
|---|---|
| `src/lib.rs` | no `#![no_std]` and no `extern crate alloc`. `ui::main!` stays. |
| `src/main.rs` | `extern crate notes; fn main() { jflib::plat::std_start() }` |
| `.cargo/config.toml` | only `+crt-static` for Windows, so the program needs no `VCRUNTIME140.dll`. std links with the system's linker. |
| `PERMISSIONS` | none. In a program with std it covers JFLib's own calls only, and the build warns about that. |

An app in one file needs no `fn main` of its own: `ui::main!` writes it. Leave out `#![no_main]` there.

### How to build it for each system

| Target | With std |
|---|---|
| Windows | `cargo build`. It needs the Visual Studio Build Tools, as Rust's msvc toolchain always does. |
| Linux | `cargo build` on Linux, through cc against glibc. Not from Windows, and not with musl. |
| macOS | `cargo build` on a Mac. `cargo jflib mac` makes `NAME.app`. |
| iOS | `cargo build --target aarch64-apple-ios` on a Mac, for the simulator `aarch64-apple-ios-sim`. `cargo jflib` makes no iOS app yet. |
| Browser | `cargo jflib web`, the modes scalar and SIMD. There is no threads mode, because rustup ships no std with atomics. |
| Android | `cargo jflib android` |

Two targets restrict what std can do:

* **Browser:** std has no clock, files, threads or network there. They panic or fail. JFLib's own functions
  work: `plat::time_us`, `ui.spawn`, `plat::read_file`.
* **Android:** `std::fs` needs real paths, that is the app's folder. JFLib's paths `/tmp` and `/documents` are
  names that only `plat` resolves.

`cargo jflib package` makes the packages of a std app only on the system they are for:

| System | Formats |
|---|---|
| Windows | `setup`, `msix` |
| Linux | `deb`, `appimage`, `rpm`, `flatpak` |
| Mac | `dmg`. `cargo jflib mac` builds `NAME.app` there, see [APPLE.md](../APPLE.md). |

### Survive a panic: the feature `unwind`

Normally a panic ends the program: JFLib's runtime needs `panic = "abort"`, also with std. Some apps must
survive a panic of their own code. An example is a web browser that runs each page on a thread of its own and
catches a page's panic. For this turn on the feature `unwind`, which implies `std`. Both profiles then say
`panic = "unwind"`:

```toml
[dependencies]
jflib = { features = ["unwind"], version = "0.2" }

[profile.dev]
panic = "unwind"      # the other lines as in the template

[profile.release]
panic = "unwind"
```

Now `std::panic::catch_unwind` catches a panic and the program goes on. JFLib writes nothing about it.
`rt::panic_take()` gives you its text with file and line, as the crash report would show it. The payload of the
panic holds the message alone.

```rust
if std::panic::catch_unwind(|| draw_page(url)).is_err() {
    let text = rt::panic_take(); // "panicked at src/page.rs:12:5:\nindex out of bounds: ..."
}
```

> **Note:** On Windows the file has backslashes (`"panicked at src\\page.rs:12:5:\n..."`), because Cargo hands the
> path to rustc that way. Compare the file with both separators, or by its name alone.

> **Warning:** Catch panics around your own code, not around calls into `ui`. What a panic leaves halfway done
> in the UI's state is not repaired.

### What happens after a panic

| Panic | Result with `unwind` |
|---|---|
| caught by the app, on any thread | The program goes on. That holds for a `std::thread`, a thread of `plat::thread_spawn` and the UI thread inside `App::frame`. |
| leaves the program's start | The program ends. This covers `App::frame`, `command` and the tasks of `ui.spawn`. |
| leaves a thread of JFLib | The program ends. This covers `plat::thread_spawn`, the jobs of `plat::task::spawn_blocking` and sound. |
| reaches a callback of the system | The program ends. A window procedure is such a callback. |
| leaves a thread of `std::thread::spawn` | The thread ends quietly. `join()` returns the payload as in std, but std's line on stderr is missing. |
| anywhere in the browser | The program ends. rustup's std for `wasm32` is built with `panic = "abort"`. |

"The program ends" means: JFLib's crash report on stderr, the crash hook, exit code 3. JFLib's code is not
written to go on after a panic. `rt::abort_on_unwind(f)` does the same for an entry point of your own. The locks of
`plat::sync` are released by a caught panic, not poisoned.

### Unit tests in an app with std

A test binary has the `main` of Rust's test harness. JFLib's start of a std program still asks for the symbol
`jfgui_main`. What you do depends on the crate:

| Crate | How to test it |
|---|---|
| the app's own crate, with `ui::main!` in `src/lib.rs` | `cargo test --lib`. `ui::main!` already defines the symbol. |
| a crate without `main!`, such as a style crate of your own | Add the line below to its `lib.rs`, then `cargo test`. Without it the link fails with an unresolved `jfgui_main`. |

```rust
#[cfg(test)] ui::test_main!();
```

The macro defines a stub that is never called. A crate without `ui` writes `rt::test_main!()`. Do not put it next
to a `main!`: `jfgui_main` would be defined twice. Both kinds of crates may keep `#![forbid(unsafe_code)]`, as the
library's styles do: the unsafe attributes come from the macros.

**Why only `--lib`?** Cargo builds tests with unwind, whatever the profiles say. The panic check of `main!` leaves
the test build out, and the stub has no such check. But a plain `cargo test` also builds the library itself, with
unwind and without `cfg(test)`, for the doc tests and the program's tests. The check refuses that, unless the
feature `unwind` is on.

## Leave the window loop to JFLib

`ui::launch` is the whole stack. It owns the main thread and its event loop. You do not put a window crate, an
event loop and a UI crate together, as egui apps do with eframe and the crates around it. Out of habit it is
easy to add another one. Please don't:

| Do not add | Why | Instead |
|---|---|---|
| window and UI crates: winit, tao, SDL, eframe, egui, iced | A second event loop competes with JFLib's on the main thread. Its windows do not get JFLib's input, styles or tests. | the windows of JFLib |
| an async runtime on the UI thread: tokio, async-std, smol | `block_on` freezes the window. | `ui.spawn` runs `async` blocks |

Some crates need tokio or start threads of their own:

* A crate that needs tokio gets a runtime on a thread of its own.
* A crate with its own threads calls you back on them. Never touch `Ui` there.
* In both cases the result goes to the UI thread through a channel and `plat::wake()`.

[Chapter 9](09-threads.md) explains threads and async tasks.

## Create an app in this repository

`build_rs.py new` writes a complete app folder. It builds and passes its test as it is:

```sh
python build_rs.py new notes --title "Notizen"           # a window app (the default kind)
python build_rs.py new mytool --kind tool --style kde    # window + command line program + shared crate
python build_rs.py new report --kind console             # a console program (rt::main!)
python build_rs.py new syncd --kind service              # a background service (plat::service)
python build_rs.py test notes                            # build it, run tests/*.uis (Windows and Linux)
python build_rs.py run notes
```

The name is a letter followed by letters, digits, `_` or `-`. Refused are the names of existing apps in any
case, of library crates and of Rust keywords.

| Option | Meaning |
|---|---|
| `--kind KIND` | what to write, see the next table |
| `--title TEXT` | the title of the window and the package's display name |
| `--style NAME` | the style, for `window` and `tool` |

### The four kinds

| Kind | Entry point | What you get |
|---|---|---|
| `window` | `ui::main!` | A command table with menu bar and shortcuts, a counter, an info dialog, and a status bar with the app's and the library's version. `TARGETS` is win linux web. |
| `console` | `rt::main!` | Arguments, `--help`, `--version`, and `--check`, the self-check its test runs. |
| `tool` | both | A window that counts lines, words and characters, and a command-line program that does the same for files. |
| `service` | `rt::main!` | A work loop that a stop request ends, the commands of `plat::service`, and `--once` for the test. |

The main source is always `src/main.rs`. Two kinds have more:

* A `tool` has its command-line program in `cli/main.rs`, entered in `BINS` as `NAME-cli`. The shared code lies in
  `crates/<name>_core/lib.rs`, see [chapter 16](16-several-programs.md).
* A `service` understands `service install / uninstall / start / stop / status`.

### What every kind also gets

| File | Content |
|---|---|
| `PERMISSIONS` | the rules the skeleton needs. Commented lines list the others. |
| `PACKAGE` | `version=0.1.0`, an `app_id` and the `homepage` from the git remote |
| `STYLE` | the style, only for window and tool |
| `TARGETS` | the systems it builds for |
| `tests/smoke.uis`, `README.md` | a first test and a description |

### Create a library crate

```sh
python build_rs.py new --lib NAME --deps rt,plat
```

This creates `lib/NAME/src/lib.rs`. It also enters the crate in the root `Cargo.toml`, in the facade `lib/jflib` and
in `tools/gendoc.py`, and regenerates [API.md](../API.md).

`apps/scaffoldtest` is the generator's output for `tool`. The suite builds and tests it, so the skeletons keep building.

## Where the files of an app live

In this repository an app is the folder `apps/NAME`:

| Path | Content |
|---|---|
| `src/main.rs` | the root of a new app. Keep app, UI and workflows in separate modules. Older apps have a flat `main.rs`, which stays supported. |
| `tests/*.uis` | test scripts, see [chapter 12](12-testing.md) |
| `res/app.ico` | the icon of the exe |
| `res/app_{48,128,256}.png` | the icons for Linux (`tools/mkicon.py`) |
| `PACKAGE` | packaging metadata ([PACKAGING.md](../PACKAGING.md)) and the app's version |
| `PERMISSIONS` | what the app may do ([PERMISSIONS.md](../PERMISSIONS.md)) |
| `assets/` | files built in as `app://` ([VFS.md](../VFS.md)) |
| `STYLE` | one word: the app's style. Default `winui`. |
| `TARGETS` | the supported systems, for example `win linux web` |
| `BINS` | further programs, see [chapter 16](16-several-programs.md) |
| `GLIBC` | on Linux this program links against glibc even without `ui` |
| `STATIC` | on Linux this program stays static although it names `ui` |
| `parity.txt` | parity settings, only for apps that also exist in `legacy/` |

* **Without `TARGETS`** an app that uses `ui::launch` builds for Windows, Linux and the web. A command-line program
  builds for Windows and Linux.
* **`GLIBC`** is for a program that uses the GPU without `ui`, such as `gputest`. Every Linux GPU driver is a glibc
  library ([GPU.md](../GPU.md), "Linux"). A program that names `ui` links that way anyway.
* **`STATIC`** means no GPU, shared memory only. `plattest` and `linuxtest` use it. The option `--static` does the
  same for one run, for systems without glibc such as Alpine.

### In an app of your own

`PERMISSIONS`, `PACKAGE`, `assets/`, `res/` and `tests/` lie next to `Cargo.toml`. The other files belong to this
repository only. This is what you use instead:

| Instead of | Use |
|---|---|
| `STYLE` | the environment variable `JFLIB_STYLE`, without it `winui` |
| `BINS` | `[[bin]]` in `Cargo.toml` |
| `GLIBC`, `STATIC` | `.cargo/config.toml` says whether a Linux program links against glibc or is one static file |

### Rules for the source folder

* Build, dependency discovery, hashes, lint and the IDE and API tools all use the same entry file.
* Two competing roots are an error: `main.rs` plus `src/main.rs`, or the same with `lib.rs`.
* Reference material under `context` or `books` is never taken for app source.
* New reusable crates use `src/lib.rs`. Existing apps, libraries and styles need no migration.

## Read the version

```rust
let app = rt::app_version!();  // the app's own version
let lib = ui::VERSION;         // the library's version
```

The app's version is the line `version=` in `PACKAGE`. [VERSIONING.md](../VERSIONING.md) says more about both.

## Differences between the platforms

You need no platform code. The same source builds a Windows exe and a Linux ELF. Call only `ui`, `gfx`,
`img_core`, `text`, `fx` and the neutral helpers of `plat` for files, clock and threads.

### Linux

* A command-line program is static.
* A program with a UI links against glibc and nothing else, because the GPU drivers are glibc libraries. Without
  a GPU it still draws. `--static` makes it static, for systems without glibc.
* The library picks the display backend at the start: Wayland when `WAYLAND_DISPLAY` is set, else X11 through
  `DISPLAY`. `jfgui_BACKEND=x11` or `jfgui_BACKEND=wayland` forces one.

### The title bar

The only choice that depends on the platform is `AF_CUSTOM_TITLEBAR`. Without it a window has the system's frame.
Some Wayland compositors draw no frames for apps, such as GNOME's mutter and WSLg. There the library draws a title
bar itself. It follows GNOME's settings like GTK, see [chapter 7](07-dialogs-and-windows.md), "Title bar".

`jfgui_CSD=1` forces this title bar. On Linux the library then asks for no system frame: under X11 the window
manager's frame is gone, under Wayland xdg-decoration runs in its client-side mode.

### Browser and agents

`--target web` builds the same GUI into `build/web/NAME/`. Some services depend on the host. Ask
`plat::capabilities()` for them: it reports what this system can do, for example no native plugins on macOS and iOS
and no printing on iOS and in the browser. Use asynchronous web requests.

> **Warning:** Never report a write to the VFS (the virtual file system) as durable before its completion arrives.

The [agent and browser guide](../AGENT_WEB.md) explains how agents control an app: the opt-in `--agent`, JSON and
MCP without a window, `App::actions` and the capability checks.
