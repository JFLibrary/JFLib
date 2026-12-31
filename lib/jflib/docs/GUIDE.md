# Writing an app with JFLib (Rust)

This guide shows how to write apps with JFLib, from the first window to the finished package. It is written
for developers and for AI models. Read the first four chapters once; after that every chapter stands on its
own, and you can look up what you need.

## Two ways to write an app

The code is the same in both. Where the two differ, this guide shows the first one first.

* **An app of your own** uses the crate `jflib`. It is the only dependency, and Cargo builds everything. The
  tool `cargo jflib` creates the project, runs its tests, reloads the app while you edit, builds it for the
  browser, Android and macOS, and packages it.
* **An app inside the JFLib repository** lies in `apps/NAME`. `build_rs.py` builds it together with the
  library.

Start an app of your own like this:

```sh
cargo install cargo-jflib
cargo jflib new NAME
```

[Chapter 2](#2-skeleton) explains what you get.

## Contents

### Start here

| Chapter | What you find there |
|---|---|
| [1. Rules of the code base](#1-rules-of-the-code-base) | what every app and crate in the repository keeps to |
| [2. Skeleton](#2-skeleton) | create a project, its files, an app with the standard library |
| [3. The model: immediate mode](#3-the-model-immediate-mode) | how a frame works, the events of a widget, ids, state |
| [4. Layout](#4-layout) | rows, columns, cards, sizes |

### Build the interface

| Chapter | What you find there |
|---|---|
| [5. Widgets](#5-widgets) | buttons, text boxes, sliders, containers, images and the canvas |
| [6. Commands, menus, accelerators, popups](#6-commands-menus-accelerators-popups) | one table for menus and shortcuts, context menus, popups |
| [7. Dialogs, windows, title bar, files](#7-dialogs-windows-title-bar-files) | message boxes, further windows, file dialogs, drag and drop |
| [10. Effects](#10-effects) | image effects such as blur, and adjustments |
| [11. Styles, theme, fonts](#11-styles-theme-fonts) | light and dark, the accent colour, fonts |
| [34. App themes and the style at run time](#34-app-themes-and-the-style-at-run-time) | your own colours and sizes, change the style while the app runs |
| [27. Keyboard operation](#27-keyboard-operation) | focus, tab stops, checking that every widget is reachable |
| [19. Accessibility (screen readers)](#19-accessibility-screen-readers) | what a screen reader learns from your app |

### Bigger building blocks

| Chapter | What you find there |
|---|---|
| [15. Data views and app shells](#15-data-views-and-app-shells) | sortable tables, trees, docking panels, charts, other languages |
| [22. Diagrams: nodes, ports and edges](#22-diagrams-nodes-ports-and-edges) | an editor for boxes and connections |
| [23. Consoles: `ui.terminal`](#23-consoles-uiterminal) | a terminal inside your window |
| [24. Multi-colour vector symbols](#24-multi-colour-vector-symbols) | pictures with several colours that follow the theme |
| [25. Event timeline and hex view](#25-event-timeline-and-hex-view) | recorded events over time, bytes side by side with their text |
| [26. Command trees: `base::cmdtree`](#26-command-trees-basecmdtree) | command lines with abbreviations, help and completion |
| [28. Rich text and code editors: `ui.richtext`, `ui.code_editor`](#28-rich-text-and-code-editors-uirichtext-uicode_editor) | formatted text, source code with colours |
| [31. SVG images and the image viewer](#31-svg-images-and-the-image-viewer) | show pictures, zoom and scroll |
| [32. Markdown / HTML viewer and lists with rows of different heights](#32-markdown--html-viewer-and-lists-with-rows-of-different-heights) | help pages, release notes, chats and feeds |
| [35. Windows inside an area, a taskbar and full screen](#35-windows-inside-an-area-a-taskbar-and-full-screen) | a desktop inside your app |

### Files, network and background work

| Chapter | What you find there |
|---|---|
| [8. Files, settings, images](#8-files-settings-images) | read and write files, keep settings, load pictures |
| [9. Threads](#9-threads) | work in the background, `async` tasks |
| [17. Network programs](#17-network-programs) | TLS, DNS, HTTP, SSH, mail and your own servers |
| [20. Secrets (passwords, tokens, keys)](#20-secrets-passwords-tokens-keys) | keep passwords in the system's store |
| [40. PDF, tables, drawings and other files](#40-pdf-tables-drawings-and-other-files) | the crates for PDF, Excel, DXF, Visio, JSON and XML |

### Desktop, phone, sound and games

| Chapter | What you find there |
|---|---|
| [21. Desktop integration](#21-desktop-integration-keeping-awake-autostart-taskbar-file-types-recent-files-monitors-global-shortcuts-the-screen) | autostart, taskbar, file types, global shortcuts, screenshots |
| [33. Sound](#33-sound-streams-short-sounds-the-systems-sounds-the-microphone) | play sounds, record from the microphone |
| [36. Sensors and location: `plat::sensors`](#36-sensors-and-location-platsensors) | motion sensors and the position of the device |
| [37. The finger](#37-the-finger) | touch, gestures, the on-screen keyboard |
| [38. Phones and tablets](#38-phones-and-tablets) | what changes by itself on small screens |
| [39. Games](#39-games-pointer-lock-raw-mouse-motion-key-positions-game-pads) | pointer lock, key positions, game pads |

### Test, debug and grow

| Chapter | What you find there |
|---|---|
| [12. Testing: always verify](#12-testing-always-verify) | test scripts, their commands, pictures, frame times |
| [30. Live inspector](#30-live-inspector) | look into the running app, hot reload |
| [13. Pitfalls](#13-pitfalls) | mistakes that are easy to make |
| [16. Several programs per app, app-local crates](#16-several-programs-per-app-app-local-crates) | share code between a window and a command line program |
| [14. Plugins](#14-plugins) | load plugins safely into your app |
| [29. Scripts: `script` (compiler and VM)](#29-scripts-script-compiler-and-vm) | JFScript, a scripting language for your app |
| [18. Updates](#18-updates) | signed updates that roll back when they fail |

## Where else to look

| Question | Document |
|---|---|
| Which function do I need, and what are its arguments? | [API.md](API.md), generated from the sources |
| How is a control used in a real app? | `apps/gallery` shows every one of them |
| How do widgets get their look? | [STYLES.md](../../../docs/STYLES.md) |
| How do I ship my app? | [PACKAGING.md](../../../docs/PACKAGING.md) |
| What do the crates promise between versions? | [VERSIONING.md](../../../docs/VERSIONING.md) |
| What is JFLib as a whole? | the `README.md` of the repository |

The examples in this guide were compiled and run against the library. Names such as `ID_*`, `CMD_*` and the
fields of `self` belong to the example app.

## 1. Rules of the code base

This chapter lists the rules that all code in the JFLib repository follows. You need them when you change
the library or write an app inside the repository. An app of your own may follow them as it likes.
`build_rs.py` checks the rules before every build. To run this check alone:

```sh
python build_rs.py check --quick
```

### Write an app of your own

`#![no_std]` means that a crate does without Rust's standard library. It is the best choice for your own
app too: JFLib's runtime brings the entry point, the panic handler and the allocator. Other `no_std`
crates are allowed there.

Does your app need a crate that uses `std`? Turn on the feature `std` of `jflib`. Then `std` brings those
three parts, and every `std` crate links. [Chapter 2](#2-skeleton) shows how, under "An app with std".

> **Warning:** Code that makes system calls of its own passes by `plat`, so `PERMISSIONS` does not see it.
> Examples are `std::fs`, `windows-sys` and `rustix`. Only the line `sandbox` in the manifest confines such
> code, as far as the operating system enforces the manifest. See [PERMISSIONS.md](../../../docs/PERMISSIONS.md), "OS sandbox".

### Follow the rules of the repository

#### Crates and dependencies

| Rule | Details |
|---|---|
| `#![no_std]` everywhere | Only `core` and `alloc` may be `extern crate`d. |
| No foreign crates | `build_rs.py` refuses `std` and every foreign dependency. |
| Everything is a Cargo package | Every crate and app belongs to the workspace in the root `Cargo.toml`. `build_rs.py` builds through Cargo. |
| Edition 2024 | `gen` is a keyword, so you cannot use it as a name. |
| No warnings | A warning fails the build (`-D warnings`). |

#### System libraries

JFLib brings its own fonts, icons and codecs. From the system it uses very little:

| System | Allowed |
|---|---|
| Windows | kernel32, user32 and gdi32. Other DLLs only through `GetProcAddress`, inside `plat`. |
| Linux | nothing but syscalls |

#### Unsafe code

`unsafe` is allowed only in `rt`, `simd`, `plat` and `gpu`. An app needs no more than the safe interfaces of
these four crates.

| Code | Attribute |
|---|---|
| every other library crate and style crate | `#![forbid(unsafe_code)]` |
| apps | `#![deny(unsafe_code)]`. The only exception is the entry point `ui::main!`. |

#### Texts and colours

* Strings are UTF-8 everywhere. The apps' UI texts are German.
* Colours in the API are `0xAARRGGBB` with straight alpha: the colour values are not multiplied by the alpha.
* Images and layers are premultiplied (`gfx::FMT_PARGB`).
* Effects work on straight `FMT_ARGB`.

### Keep float results reproducible

Some library code must stay bit-identical to the assembly reference. There, float code keeps a fixed order of
operations. App code needs this only when it promises reproducible output.

| Instead of | Use |
|---|---|
| FMA (multiply and add in one step) | separate operations |
| your own SSE conversions | `rt::fx`: `cvtt`, `cvtd`, `minsd` and others |
| your own x87 steps | `rt::x87` |

## 2. Skeleton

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

### Create your app

Install the tool `cargo jflib` once. Then create a project, start it and test it:

```sh
cargo install cargo-jflib
cargo jflib new notes        # makes the folder notes/
cd notes
cargo run                    # opens the window
cargo jflib test             # builds it, runs tests/*.uis
cargo jflib watch            # hot reload while you edit
```

[Chapter 30](#30-live-inspector) explains hot reload. The project is a small working app:

| File | Content |
|---|---|
| `Cargo.toml` | the one dependency `jflib`, and the profiles JFLib needs (`panic = "abort"`) |
| `build.rs` | the build script, it calls `jflib_build::app()` |
| `src/` | the app. Its code says `use jflib::{style, ui};`. |
| `tests/smoke.uis` | a first test script |
| `.cargo/config.toml` | the linker for Windows. Linux needs no settings here. |

The README of the crate `jflib` names every file.

### The smallest complete app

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
   [Chapter 3](#3-the-model-immediate-mode) explains both.
4. `ui::main!` starts the app.

#### Describe the window: `AppDesc`

Always end with `..AppDesc::NONE`. New fields then keep their defaults. All sizes are in DIP, pixels at a
display scale of 100 %.

| Field | Meaning |
|---|---|
| `title` | the title of the window |
| `flags` | the `AF_*` flags, see below |
| `w`, `h` | the size at the start, without the frame |
| `min_w`, `min_h` | the smallest size, without the frame |
| `accent` | an accent colour `0xRRGGBB`. 0 takes the style's. |
| `cmds` | the command table, see [chapter 6](#6-commands-menus-accelerators-popups) |
| `menubar` | the menu bar, see [chapter 6](#6-commands-menus-accelerators-popups) |

| Flag | Meaning |
|---|---|
| `AF_RESIZABLE` | the user can resize the window |
| `AF_CUSTOM_TITLEBAR` | the app draws its own title bar, see [chapter 7](#7-dialogs-windows-title-bar-files) |
| `AF_DARK` | always dark |
| `AF_LIGHT` | always light |
| `AF_SINGLE_INSTANCE` | one window per user: later starts hand their command line over to it |
| `AF_SAVE_STATE` | remembers where the main and tool windows were |
| `AF_LOG_FILE` | also writes the log to a file, `logs://APP.log` |
| `AF_GPU_3D` | the app shows 3D views (`ui.gpu_view`) |

#### Start the app: `ui::launch` and `ui::main!`

`ui::launch(desc, app, style)` takes ownership of the app.

| Where it runs | What it does |
|---|---|
| Native | It reads the command line. Then it opens a window, or runs without one (`--shot`, `--script`). |
| Browser | It keeps the app in the shared worker runtime. |

`style::STYLE` is the style crate that the build linked as `style`, see
[chapter 11](#11-styles-theme-fonts). The older `ui::run` remains for native apps that lend their app object
instead of handing it over.

`ui::main!` defines the symbol `jfgui_main`, which the platform's entry point calls. Its unsafe parts are this
symbol and, with std, the `fn main`. They come from the macro, and the `unsafe_code` lint does not look
into macros of other crates. So your crate may even say `#![forbid(unsafe_code)]`, and the macro needs no `allow`.

### Build and run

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

[PACKAGING.md](../../../docs/PACKAGING.md) describes the packages.

#### In this repository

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

#### What the manifest and the build script do

| File | Task |
|---|---|
| `Cargo.toml` | names the library crates the sources use (`ui`, `gfx`, `text`, `plat` and others) and the app's style as `style` |
| `build.rs` | `jflib_build::app()` hands `PERMISSIONS`, `PACKAGE`, `assets/` and `res/app.ico` to the program |

`build_rs.py new` writes the `Cargo.toml`. `build_rs.py check` says when a crate is missing in it.

### An app with std

JFLib itself is `no_std` and brings what an app needs from one hand: windows and controls, files, the network,
threads and async tasks, images, documents, sound. Write your app `no_std` as well where you can. Look in
[API.md](API.md) before you add a crate.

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

#### What changes in the project

| File | With std |
|---|---|
| `src/lib.rs` | no `#![no_std]` and no `extern crate alloc`. `ui::main!` stays. |
| `src/main.rs` | `extern crate notes; fn main() { jflib::plat::std_start() }` |
| `.cargo/config.toml` | only `+crt-static` for Windows, so the program needs no `VCRUNTIME140.dll`. std links with the system's linker. |
| `PERMISSIONS` | none. In a program with std it covers JFLib's own calls only, and the build warns about that. |

An app in one file needs no `fn main` of its own: `ui::main!` writes it. Leave out `#![no_main]` there.

#### How to build it for each system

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
| Mac | `dmg`. `cargo jflib mac` builds `NAME.app` there, see [APPLE.md](../../../docs/APPLE.md). |

#### Survive a panic: the feature `unwind`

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

#### What happens after a panic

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

#### Unit tests in an app with std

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

### Leave the window loop to JFLib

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

[Chapter 9](#9-threads) explains threads and async tasks.

### Create an app in this repository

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

#### The four kinds

| Kind | Entry point | What you get |
|---|---|---|
| `window` | `ui::main!` | A command table with menu bar and shortcuts, a counter, an info dialog, and a status bar with the app's and the library's version. `TARGETS` is win linux web. |
| `console` | `rt::main!` | Arguments, `--help`, `--version`, and `--check`, the self-check its test runs. |
| `tool` | both | A window that counts lines, words and characters, and a command-line program that does the same for files. |
| `service` | `rt::main!` | A work loop that a stop request ends, the commands of `plat::service`, and `--once` for the test. |

The main source is always `src/main.rs`. Two kinds have more:

* A `tool` has its command-line program in `cli/main.rs`, entered in `BINS` as `NAME-cli`. The shared code lies in
  `crates/<name>_core/lib.rs`, see [chapter 16](#16-several-programs-per-app-app-local-crates).
* A `service` understands `service install / uninstall / start / stop / status`.

#### What every kind also gets

| File | Content |
|---|---|
| `PERMISSIONS` | the rules the skeleton needs. Commented lines list the others. |
| `PACKAGE` | `version=0.1.0`, an `app_id` and the `homepage` from the git remote |
| `STYLE` | the style, only for window and tool |
| `TARGETS` | the systems it builds for |
| `tests/smoke.uis`, `README.md` | a first test and a description |

#### Create a library crate

```sh
python build_rs.py new --lib NAME --deps rt,plat
```

This creates `lib/NAME/src/lib.rs`. It also enters the crate in the root `Cargo.toml`, in the facade `lib/jflib` and
in `tools/gendoc.py`, and regenerates [API.md](API.md).

`apps/scaffoldtest` is the generator's output for `tool`. The suite builds and tests it, so the skeletons keep building.

### Where the files of an app live

In this repository an app is the folder `apps/NAME`:

| Path | Content |
|---|---|
| `src/main.rs` | the root of a new app. Keep app, UI and workflows in separate modules. Older apps have a flat `main.rs`, which stays supported. |
| `tests/*.uis` | test scripts, see [chapter 12](#12-testing-always-verify) |
| `res/app.ico` | the icon of the exe |
| `res/app_{48,128,256}.png` | the icons for Linux (`tools/mkicon.py`) |
| `PACKAGE` | packaging metadata ([PACKAGING.md](../../../docs/PACKAGING.md)) and the app's version |
| `PERMISSIONS` | what the app may do ([PERMISSIONS.md](../../../docs/PERMISSIONS.md)) |
| `assets/` | files built in as `app://` ([VFS.md](../../../docs/VFS.md)) |
| `STYLE` | one word: the app's style. Default `winui`. |
| `TARGETS` | the supported systems, for example `win linux web` |
| `BINS` | further programs, see [chapter 16](#16-several-programs-per-app-app-local-crates) |
| `GLIBC` | on Linux this program links against glibc even without `ui` |
| `STATIC` | on Linux this program stays static although it names `ui` |
| `parity.txt` | parity settings, only for apps that also exist in `legacy/` |

* **Without `TARGETS`** an app that uses `ui::launch` builds for Windows, Linux and the web. A command-line program
  builds for Windows and Linux.
* **`GLIBC`** is for a program that uses the GPU without `ui`, such as `gputest`. Every Linux GPU driver is a glibc
  library ([GPU.md](../../../docs/GPU.md), "Linux"). A program that names `ui` links that way anyway.
* **`STATIC`** means no GPU, shared memory only. `plattest` and `linuxtest` use it. The option `--static` does the
  same for one run, for systems without glibc such as Alpine.

#### In an app of your own

`PERMISSIONS`, `PACKAGE`, `assets/`, `res/` and `tests/` lie next to `Cargo.toml`. The other files belong to this
repository only. This is what you use instead:

| Instead of | Use |
|---|---|
| `STYLE` | the environment variable `JFLIB_STYLE`, without it `winui` |
| `BINS` | `[[bin]]` in `Cargo.toml` |
| `GLIBC`, `STATIC` | `.cargo/config.toml` says whether a Linux program links against glibc or is one static file |

#### Rules for the source folder

* Build, dependency discovery, hashes, lint and the IDE and API tools all use the same entry file.
* Two competing roots are an error: `main.rs` plus `src/main.rs`, or the same with `lib.rs`.
* Reference material under `context` or `books` is never taken for app source.
* New reusable crates use `src/lib.rs`. Existing apps, libraries and styles need no migration.

### Read the version

```rust
let app = rt::app_version!();  // the app's own version
let lib = ui::VERSION;         // the library's version
```

The app's version is the line `version=` in `PACKAGE`. [VERSIONING.md](../../../docs/VERSIONING.md) says more about both.

### Differences between the platforms

You need no platform code. The same source builds a Windows exe and a Linux ELF. Call only `ui`, `gfx`,
`img_core`, `text`, `fx` and the neutral helpers of `plat` for files, clock and threads.

#### Linux

* A command-line program is static.
* A program with a UI links against glibc and nothing else, because the GPU drivers are glibc libraries. Without
  a GPU it still draws. `--static` makes it static, for systems without glibc.
* The library picks the display backend at the start: Wayland when `WAYLAND_DISPLAY` is set, else X11 through
  `DISPLAY`. `jfgui_BACKEND=x11` or `jfgui_BACKEND=wayland` forces one.

#### The title bar

The only choice that depends on the platform is `AF_CUSTOM_TITLEBAR`. Without it a window has the system's frame.
Some Wayland compositors draw no frames for apps, such as GNOME's mutter and WSLg. There the library draws a title
bar itself. It follows GNOME's settings like GTK, see [chapter 7](#7-dialogs-windows-title-bar-files), "Title bar".

`jfgui_CSD=1` forces this title bar. On Linux the library then asks for no system frame: under X11 the window
manager's frame is gone, under Wayland xdg-decoration runs in its client-side mode.

#### Browser and agents

`--target web` builds the same GUI into `build/web/NAME/`. Some services depend on the host. Ask
`plat::capabilities()` for them: it reports what this system can do, for example no native plugins on macOS and iOS
and no printing on iOS and in the browser. Use asynchronous web requests.

> **Warning:** Never report a write to the VFS (the virtual file system) as durable before its completion arrives.

The [agent and browser guide](../../../docs/AGENT_WEB.md) explains how agents control an app: the opt-in `--agent`, JSON and
MCP without a window, `App::actions` and the capability checks.

## 3. The model: immediate mode

In JFLib you do not create widgets and keep them. Your app describes its whole user interface anew for every
frame, and each widget call returns at once what the user did with it. This is called immediate mode. This chapter
explains how `frame` and `command` work together, which messages the library sends and how widgets get their ids.

| You want to | Read |
|---|---|
| react to a click or a changed value | [Build the interface in `frame`](#build-the-interface-in-frame) |
| load a file or open a dialog after a click | [Do the work in `command`](#do-the-work-in-command) |
| save before the app ends, react to a timer | [React to messages of the library](#react-to-messages-of-the-library) |
| give the rows of a list their ids | [Give widgets their ids](#give-widgets-their-ids) |

### Build the interface in `frame`

```rust
fn frame(&mut self, ui: &mut Ui) {
    ui.checkbox(ID_FLAG, "Label", &mut self.flag);
    if ui.button(ID_OK, "OK") & EV_ACT != 0 {
        ui.cmd_run(CMD_SAVE, 0);
    }
}
```

1. The library calls `App::frame` for every pass. A pass is one run through your description of the interface.
2. `checkbox` draws the check box and changes `self.flag` itself, through the `&mut`.
3. `button` returns what happened to it. `EV_ACT` means: it was clicked.

Between frames only two things are kept. One is your own data. The other is a small state per id inside the library:
animations, scroll positions, measurements.

After an action the library builds the frame once more, so everything shows the new state. Keep `frame` free of side
effects, apart from reacting to `EV_*` flags.

> **Note:** Booleans of the API are `i32`, as in the assembly version: 0 or 1. Check boxes also know 2 for
> "indeterminate".

#### What a widget returns

Every widget returns `EV_*` flags. Test them with `&`:

| Flag | Meaning |
|---|---|
| `EV_ACT` | clicked, changed or selected |
| `EV_COMMIT` | a value is final: the drag was released, Enter was pressed or the focus was lost |
| `EV_HOVER` | the pointer is over the widget |
| `EV_HELD` | pressed and still held |
| `EV_FOCUS` | has the keyboard focus |
| `EV_DOUBLE` | double click |
| `EV_RCLICK` | right click |
| `EV_OPEN` | a popup or a drop-down list opened |
| `EV_DRAG` | is being dragged |

### Do the work in `command`

File access, opening a dialog or a big edit does not belong into `frame`. Queue a command there with
`ui.cmd_run(cmd, arg)`. It reaches `App::command` between two frames:

```rust
fn command(&mut self, ui: &mut Ui, id: u32, arg: u32) -> bool {
    match id {
        CMD_SAVE => {
            self.save();
            true
        }
        _ => false,
    }
}
```

Return `true` when you handled the command. Commands arrive in the order you queued them. After them the frame is
built again.

#### Limits

| Limit | What happens there |
|---|---|
| three rounds of frame and commands in one go | If the third round's commands changed something, the next frame follows at once. |
| 8 frames in a row that ask for another one, without an event | The frames wait for the next event, with a `UIWARN`. |
| 65536 waiting commands | New ones are dropped, with a `UIWARN`. Up to there the queue grows as needed. |

The second limit stops endless frames. They arise when every `App::frame` queues a command or calls `ui.invalidate()`.

### Prepare the start: `init`

`App::init(ui)` runs before the first frame. Register codecs there, read arguments and load settings. If it returns
`false`, the program ends with exit code 2.

### React to messages of the library

The library sends its own messages to `App::command`, too. Their ids start with `UIC_`. Handle the ones you need and
return `false` for all others. Some features send further messages, such as game pads, sensors and the tray symbol. They are
in the chapters about them and in [API.md](API.md).

#### Close, save and end

| Id | When it arrives |
|---|---|
| `UIC_CLOSE` | The user closes the main window. Return `true` to keep it, for example to ask "save changes?" first. |
| `UIC_WINCLOSE` | The user closes a secondary window, `arg` is its id. `true` keeps it. |
| `UIC_SESSION_END` | Logout, shutdown or SIGTERM. Save now: `UIC_EXIT` and the end follow. |
| `UIC_EXIT` | The window loop ends. Save settings here. It arrives only after a real window ran. |
| `UIC_SUSPEND` | The system goes to sleep or the app goes to the background, see [below](#sleep-and-background). |

On Windows `UIC_SESSION_END` comes only when the end is confirmed (`WM_ENDSESSION`). A logout that another app cancels
sends nothing.

> **Warning:** Windows may end the process right after this message. Finish saving while you handle it.

#### Timer, keyboard and other threads

| Id | When it arrives |
|---|---|
| `UIC_TIMER` | A timer of `ui.timer(id, ms)` ran out, `arg` is its id. It fires once. Timers of the library arrive too: ignore ids you do not know. |
| `UIC_ESCAPE` | Esc was pressed and no widget used it. |
| `UIC_ACTIVE` | `arg` 1: one of the app's windows got the keyboard. 0: none has it. Pause animations then and poll less. |
| `UIC_WAKE` | Another thread called `plat::wake()`, for example because a background job finished. |
| `UIC_HOTKEY` | A global shortcut was pressed anywhere, `arg` is its id. |
| `UIC_HOTKEY_LOST` | The desktop dropped a global shortcut, `arg` is its id. `ui.hotkey_error(id)` tells why. |

More about global shortcuts is in [chapter 21](#21-desktop-integration-keeping-awake-autostart-taskbar-file-types-recent-files-monitors-global-shortcuts-the-screen).

#### Files, drag and drop, the screen

| Id | When it arrives |
|---|---|
| `UIC_DROP` | Files were dropped outside every drop target, `arg` is the window's id. With `drop_accept` also text. Read them with `ui.drop_list()`, `ui.drop_data()` and `ui.drop_pos()`. |
| `UIC_DRAG_END` | A drag that your app started has ended. `arg` is its `DE_*` effect, 0 means cancelled or refused. See [chapter 7](#7-dialogs-windows-title-bar-files). |
| `UIC_RECENT` | The browser answered for `ui.recent_open(..)`. `arg` 1: the file is readable now, `ui.recent_reopened()` names it. 0: refused or gone. |
| `UIC_PICK` | `arg` 1: the user picked a colour on the screen, read it with `ui.picked_color()`. 0: cancelled or failed, see `ui.screen_error()`. |
| `UIC_SCREENSHOT` | `arg` 1: the picture of `ui.screenshot(..)` is there, take it with `ui.screenshot_take()`. 0: failed. |

More about recent files and the screen is in [chapter 21](#21-desktop-integration-keeping-awake-autostart-taskbar-file-types-recent-files-monitors-global-shortcuts-the-screen).

#### Changed settings

| Id | When it arrives |
|---|---|
| `UIC_DPI` | the display scale changed |
| `UIC_THEME` | the theme changed |
| `UIC_SETTINGS` | settings of the system changed. `arg` holds one or more of the bits below. |

| Bit in `arg` | What changed |
|---|---|
| `plat::SET_THEME` | light or dark, or the accent colour. A system theme is already updated. |
| `plat::SET_LOCALE` | the language or the regional format. `i18n::locale()` is already updated. |
| `plat::SET_CONTRAST` | high contrast |
| `plat::SET_FONTS` | the fonts or the text size |
| `plat::SET_MONITORS` | A monitor came, went or moved, or its scale or work area changed. See `ui.monitors()`. |

#### Sleep and background

`UIC_SUSPEND` has one of three values in `arg`:

| `arg` | Meaning | What to do |
|---|---|---|
| `1` | The system goes to sleep. | Save and close connections. |
| `2` | The app went to the background. The browser hid the tab (`visibilitychange`), or Android stopped the activity (`onStop`). | Save here too. The app may be ended without another message. |
| `0` | The system woke up, or the app is visible again. | Go on. |

To keep the system awake, use `plat::inhibit`, see [chapter 21](#21-desktop-integration-keeping-awake-autostart-taskbar-file-types-recent-files-monitors-global-shortcuts-the-screen).

### Give widgets their ids

The library recognises a widget by its id, a `u32`. An id must be unique within a frame. Two widgets with the same id
break the tracking of hover and press. There are two ways to get ids, and you can mix them.

#### Numbers as constants

```rust
const ID_SAVE: u32 = 100;
const ID_ROW: u32 = 200;    // the rows are ID_ROW + i
```

| Rule | Details |
|---|---|
| Stay below `ID_HASH_BASE` (0x0800_0000) | Ids made from names start there. |
| Bits 28..31 are reserved | The library uses them for parts of widgets (`part_id`), such as the arrow of a split button. |
| A box may have the id 0 | It then gets one automatically. |
| Some widgets take the ids after their own | Leave that room before the next widget's id. |

| Widget | Further ids it takes |
|---|---|
| segmented control, tabs, wizard steps, breadcrumbs | `id + 1 + i`, one per item |
| rows of lists and grids | `id + 1 + i` |
| infobar | `id + 1`, its close button |

#### Names instead of numbers

`ui.id("save")` turns a name into an id, so you need no list of constants. In a loop, `ui.id_scope` gives every row a
scope of its own. The same names can then repeat:

```rust
for (i, item) in self.items.iter().enumerate() {
    let del = ui.id_scope(i as u32, |ui| {
        ui.text(TS_BODY, &item.name);
        ui.button(ui.id("del"), "Löschen") & EV_ACT != 0
    });
    if del {
        // remember i and remove the item after the loop
    }
}
```

| Function | Meaning |
|---|---|
| `ui.id("save")` | the id of a name in the current scope |
| `ui.id_n(i)` | the id of a number in the current scope |
| `ui.id_scope(i, \|ui\| ...)` | runs the closure in a scope of its own |
| `id_push(i)`, `id_push_str(name)` | open a scope by hand, with a number or a name |
| `id_pop()` | closes it again |
| `ui::wid("save")` | the same value as a `const`, for window ids and for `#id` in test scripts |
| `ui::wid_path(&["layers", "add"])` | the same for a name inside named scopes |

#### Find mistakes with ids

Test scripts and `jfgui_DEBUG=1` warn you in three cases:

* Two names give the same id.
* One id is used twice. The warning names it.
* A scope is still open at the end of the frame.

## 4. Layout

You do not give widgets coordinates. You put them into boxes, and a box places its children in a row, in a column or
in a grid. This chapter shows how to build such boxes, how to set sizes and how to animate a value.

### Put widgets into boxes

```rust
ui.text(TS_TITLE, "Hallo");

// a row, children centred vertically, 8 DIP between them
ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
ui.text(TS_BODY, "Name:");
ui.next_size(-1, 0); // the text box takes the remaining width
ui.textbox(ID_NAME, Some("Name eingeben"), &mut self.name, 64);
ui.next_size(120, 0); // 120 DIP wide, natural height
ui.button(ID_OK, "OK");
ui.box_end();

// a card with a 16 DIP padding
ui.box_begin(0, BOX_V | BOX_CARD | PAD_16, 4);
ui.text(TS_BODY_STRONG, "Karte");
ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, "Karten gruppieren Inhalte.");
ui.box_end();
```

A box starts with `box_begin(id, flags, gap)` and ends with `box_end()`. Boxes can contain boxes.

| Argument | Meaning |
|---|---|
| `id` | the id of the box, 0 for an automatic one |
| `flags` | direction, alignment, padding and look, joined with `\|` |
| `gap` | the space between two children, in DIP |

DIP is a pixel at a display scale of 100 % (96 dpi).

#### Direction and alignment

The main axis is the direction in which the children follow each other. The cross axis is the other one.

| Flag | Meaning |
|---|---|
| `BOX_H` | children from left to right |
| `BOX_V` | children from top to bottom |
| `BOX_CENTER` | main axis: children in the middle |
| `BOX_END` | main axis: children at the end |
| `BOX_XCENTER` | cross axis: natural size, in the middle |
| `BOX_XSTART` | cross axis: natural size, at the start |
| `BOX_XEND` | cross axis: natural size, at the end |

Without one of the last three flags children are stretched across the cross axis.

#### Space inside and between

* The padding is the space between the edge of the box and its children. Add `PAD_8`, or `pad(24)` for any number of DIP.
* `spacer(dip)` leaves space between two children. `spacer(-1)` is flexible and takes the rest.

#### Look and behaviour

| Flag | Meaning |
|---|---|
| `BOX_CARD` | draws the box as a card |
| `BOX_LAYER` | the background of command bars |
| `BOX_BG` | the background of the window |
| `BOX_CLIP` | cuts off what sticks out |
| `BOX_BLOCK` | swallows clicks |
| `BOX_DISABLED` | disables everything inside |
| `BOX_FIXED` | for a fill box whose size never depends on its content. Saves layout passes when boxes are deeply nested. |

### Set the size

`next_size(w, h)` sets the size of the next widget or box. Both values are in DIP:

| Value | Meaning |
|---|---|
| greater than 0 | a fixed size |
| `0` | the natural size |
| less than 0 | a share of the space that is left. `-1` takes all of it when it is the only one. |

### Wrap a row into several lines

`BOX_WRAP` is for horizontal boxes such as rows of buttons, legends or tile palettes. A child that does not fit
after the others starts a new row:

```rust
ui.box_begin(0, BOX_H | BOX_XCENTER | BOX_WRAP, 8);
for (i, tag) in self.tags.iter_mut().enumerate() {
    ui.toggle_button(ID_TAG + i as u32, &tag.name, &mut tag.on); // on: i32
}
ui.box_end();
```

* Each row is as tall as its tallest child. Stretched children take this height.
* The alignment flags apply to each row by itself: `BOX_XCENTER` and its relatives, `BOX_CENTER`, `BOX_END`.
* The gap separates the children and also the rows.
* The first child of a row stays there, however wide it is.
* Children that fill the rest share it only while everything fits on one row. Else they keep their natural size.

The natural width of the box is one row with every child, the natural height is the rows plus their gaps. The box wraps
where its parent gives it less width: a column that stretches it, a share of the rest, a fixed width, or the
room left in a row.

### Build a form with a grid

A grid box lines up labels, fields and buttons in columns:

```rust
ui.gridbox_begin(ID_FORM, &[0, -1, 120], BOX_CARD | pad(16), 8);
ui.text(TS_BODY, "Name");
ui.textbox(ID_NAME, None, &mut self.name, 64);
ui.button(ID_PICK, "Wählen …");
ui.text(TS_BODY, "Beschreibung");
ui.next_span(2, 1); // the field takes the last two columns
ui.textbox(ID_DESC, None, &mut self.desc, 256);
ui.gridbox_end();
```

The children fill the cells row by row. `gridbox_begin` takes these arguments:

| Argument | Meaning |
|---|---|
| `id` | the id of the grid |
| `cols` | one number per column, see the next table |
| `flags` | padding and look as for a box, and the alignment of all children |
| `gap` | the space between the cells, in DIP |

| Number for a column | Width |
|---|---|
| greater than 0 | fixed, in DIP |
| `0` | as wide as its widest child |
| less than 0 | a share of the width that is left |

A row is as tall as its tallest child. `gridbox_rows(&[..])` sets the heights of rows with the same kinds of numbers.

#### Place a single child

Call these functions before the child:

| Function | Meaning |
|---|---|
| `next_span(cols, rows)` | the child covers that many cells |
| `next_cell(col, row)` | the child starts in this cell |
| `next_align(h, v)` | its alignment: `AL_START`, `AL_CENTER`, `AL_END` or `AL_STRETCH` |

For all children, flags of the grid set the alignment: `GRID_H_*` across and `GRID_V_*` down. By default children
are stretched across and centred vertically.

#### Labels and long values

A text with `TX_WRAP` wraps at the width of its cell, and its row grows with the lines. That suits a list of labels and
values:

```rust
ui.gridbox_begin(id, &[92, -1], 0, 6);
ui.text(TS_BODY, "Pfad");
ui.text(TS_BODY | TX_WRAP, &self.path);
ui.gridbox_end();
```

### Place something at a fixed position

Overlays and panels that float over a canvas need a position of their own. Call one of these before the widget:

| Function | Units and origin |
|---|---|
| `next_rect(x, y, w, h)` | DIP, relative to the current box |
| `next_rect_px(x, y, w, h)` | pixels of the window |

### Animate a value

```rust
let v = ui.anim(ID_PANEL, if self.open { 256 } else { 0 }, 200);
```

`ui.anim(id, target, ms)` moves a value between 0 and 256 towards `target`. It starts fast and ends softly.

| Function | Meaning |
|---|---|
| `ui.anim_ex(id, target, ms, EASE_*)` | the same with another curve |
| `ui.anim_color(id, argb, ms, curve)` | fades a colour, for hover fills or the colour of a state |
| `ease(curve, t)` | the bare curve, to calculate with it yourself |

| Curve | Movement |
|---|---|
| `EASE_LINEAR` | the same speed all the way |
| `EASE_IN` | a soft start |
| `EASE_IN_OUT` | a soft start and a soft end |
| `EASE_OUT_CUBIC` | an even softer end than `ui.anim` |
| `EASE_OUT_BACK` | overshoots the target a little |

The user can turn animations off with "reduce motion". Then `ui.anim_off()` is true, and every value jumps to its target.

### Details: units and measuring

What you pass to layout and widgets is DIP. Drawing calls and the rectangles the library returns are physical pixels.

| Function | Returns |
|---|---|
| `ui.dp(dip)` | DIP converted to pixels |
| `ui.hair()` | the width of a thin line at the current dpi |
| `last_rect()` | the rectangle `[x, y, w, h]` of the last widget, in pixels |
| `box_rect()` | the content rectangle of the current box, in pixels |

> **Tip:** Test your app with `--scale 150`. Mixed-up units show there at once.

The library measures sizes over several passes. A new layout settles within 2-3 internal passes, and you never see
the states in between. The grid box is in [ui/grid.rs](../../../lib/ui/grid.rs).

## 5. Widgets

Widgets are the parts of a window that people see and use: buttons, text boxes, lists, sliders. In JFLib each
one is a method of `Ui` that you call in every frame. This chapter sorts them by task. At the end comes the
canvas, an area that you draw and control yourself.

| You want to | Read |
|---|---|
| show text, buttons and icons | [Text and buttons](#text-and-buttons) |
| let the user choose something or set a number | [Choices and numbers](#choices-and-numbers) |
| let the user type | [Text input](#text-input) |
| copy and paste | [Clipboard](#clipboard) |
| mark misspelled words | [Spell checking](#spell-checking) |
| pick a colour or an angle | [Colours and special sliders](#colours-and-special-sliders) |
| build tabs, lists and areas that scroll | [Tabs, lists and scroll views](#tabs-lists-and-scroll-views) |
| show a picture or draw something | [Images and drawing](#images-and-drawing) |
| build a widget of your own | [Canvas](#canvas), [Keyboard input for a canvas](#keyboard-input-for-a-canvas) |

This is the smallest useful example, a button that does something:

```rust
if ui.button(ID_APPLY, "Übernehmen") & EV_ACT != 0 {
    // the user pressed it
}
```

A widget needs an id, and it returns `EV_*` flags that say what happened ([chapter 3](#3-the-model-immediate-mode)).
Labels are copied, so they may come from a temporary `String`. The exact signatures are in [API.md](API.md),
sections Widgets, Text boxes, Lists and Values.

### Text and buttons

A row with several kinds of buttons:

```rust
ui.box_begin(0, BOX_H | BOX_XCENTER, 12);
if ui.accent_button(ID_APPLY, "Übernehmen") & EV_ACT != 0 {
    ui.cmd_run(CMD_RESET, 0); // the work runs in App::command after the frame
}
ui.next_flags(ST_DISABLED);
ui.button(ID_APPLY + 1, "Deaktiviert");
ui.next_icon(IC_ADD);
ui.button(ID_APPLY + 2, "Mit Icon");
ui.icon_button(ID_APPLY + 3, IC_SAVE, "Speichern"); // the label becomes the tooltip
ui.cmd_button(CMD_SAVE, ST_ICON_ONLY | ST_SUBTLE);   // a button for a command (chapter 6)
ui.tooltip("Speichert das Bild");                     // tooltip of the last widget
ui.box_end();
```

#### Show text

```rust
ui.heading(1, TS_TITLE, "Einstellungen");
ui.text(TS_BODY | TX_SECONDARY | TX_WRAP, "Ein längerer Text, der umbricht.");
```

The first flag is the text style. The sizes are font size and line height in DIP, the pixels of a display at 100 %.

| Text style | Size | Text style | Size |
|---|---|---|---|
| `TS_CAPTION` | 12 / 16 | `TS_TITLE` | 28 / 36 |
| `TS_BODY` | 14 / 20 | `TS_TITLE_LARGE` | 40 / 52 |
| `TS_BODY_STRONG` | 14 / 20 | `TS_DISPLAY` | 68 / 92 |
| `TS_SUBTITLE` | 20 / 28 | | |

Add flags for the colour, the alignment and long texts:

| Flag | Effect |
|---|---|
| `TX_SECONDARY`, `TX_TERTIARY` | weaker text colours |
| `TX_ACCENT` | the accent colour |
| `TX_CENTER`, `TX_RIGHT` | centred or at the right |
| `TX_WRAP` | wraps at the width of the box |
| `TX_HYPHENATE` | with `TX_WRAP`: hyphenates words that do not fit, see [chapter 11](#11-styles-theme-fonts) |
| `TX_ELLIPSIS` | cuts with "…". With `TX_WRAP` it cuts at the height of `next_size`. |

`heading(level, style, text)` draws the same text as a section title. Level 1 is the top. Screen readers know it as
a heading, and their heading navigation finds it ([chapter 19](#19-accessibility-screen-readers)).

#### Choose a button

| Button | Use |
|---|---|
| `button(id, label)` | the normal button |
| `accent_button(id, label)` | the main action, in the accent colour |
| `icon_button(id, IC_*, label)` | only an icon, the label becomes the tooltip |
| `toggle_button(id, label, &mut v)` | stays pressed while `v` is not 0 |
| `tool_button(id, IC_*, label, &mut sel, mine)` | one tool of a palette, checked when `sel` equals `mine` |
| `cmd_button(cmd, ST_*)` | a button for a command, see [chapter 6](#6-commands-menus-accelerators-popups) |

#### Change the look of the next widget

Call `next_flags` or `next_icon` before the widget. `next_icon(IC_*)` adds an icon.

| Flag for `next_flags` | Effect |
|---|---|
| `ST_DISABLED` | cannot be used |
| `ST_SUBTLE` | transparent, as in a tool bar |
| `ST_ACCENT` | the accent colour |
| `ST_CHECKED` | looks checked |
| `ST_LARGE` | icon button with a big icon above the label |
| `ST_COMPACT` | less high |
| `ST_NOFOCUS` | not reachable with Tab |
| `ST_ICON_ONLY` | hides the label |

#### Add a tooltip or a context menu

These calls come after the widget and belong to the last one.

| Call | Effect |
|---|---|
| `tooltip(s)` | shows a tooltip |
| `tooltip_part(s, part)` | a tooltip for one part, such as an item on a canvas. The delay starts again when `part` changes. |
| `context_menu(menu)` | opens a menu with a right click |

#### Icons, lines and progress

| Call | Shows |
|---|---|
| `icon(IC_*, size_dip)` | an icon |
| `separator()` | a dividing line |
| `progress(id, v, max)` | a progress bar |

### Choices and numbers

```rust
const RG_SIZE: Range = Range::new(1, 100, 1, 0);     // min, max, step, flags

ui.checkbox(ID_SHOW, "Anzeigen", &mut self.show);
for (k, label) in ["Rot", "Grün", "Blau"].iter().enumerate() {
    ui.radio(ID_MODE + k as u32, label, &mut self.mode, k as i32);
}
ui.switch(ID_SHOW + 1, "WLAN", &mut self.wlan);
ui.next_size(200, 0);
if ui.slider(ID_SIZE, &mut self.size, &RG_SIZE) & EV_COMMIT != 0 {
    // released: a good moment for expensive work
}
ui.number_box(ID_SIZE + 1, &mut self.size, &RG_SIZE);
```

Each widget changes your variable itself. A `Range` can have these flags:

| Flag | Effect |
|---|---|
| `RG_VERT` | a vertical slider. It needs a height: `next_size(60, 100)`. |
| `RG_TICKS` | tick marks |
| `RG_TIP` | shows the value while dragging |

#### Numbers with decimals

`slider_f` and `number_box_f` work with an `f64` and a `RangeF`:

```rust
const RF_ZOOM: RangeF = RangeF::new(10.0, 800.0, 0.0, 1, 0);  // min, max, step, decimals, flags

ui.next_size(200, 0);
ui.slider_f(ID_ZOOM, &mut self.zoom, &RF_ZOOM);
ui.number_box_f(ID_ZOOM + 1, &mut self.zoom, &RF_ZOOM);
```

What happens to a number that the user types:

| Widget | Typed number |
|---|---|
| `number_box` | is only limited to the range |
| `number_box_f` | also snaps to the step, as `slider_f` does |
| `number_box_f` with `RG_FREE` | keeps its value, so 82 stays 82. The step is only for the keys and for dragging a slider. |

The steps are the multiples of the step and the minimum. A range of 1 to 600 by 10 gives 1, 10, 20 and so on. With
step 0 nothing snaps.

`ui.fmt_f64(v, decimals)` and `ui.parse_f64(s)` turn numbers into text and back. They use the decimal separator of
the UI, by default `,`. `set_decimal_sep` changes it.

### Text input

```rust
let ev = ui.textbox(ID_NAME, Some("Name"), &mut self.name, 256);
if ev & EV_COMMIT != 0 {
    // Enter was pressed, or the box lost the focus
}
```

| Argument | Meaning |
|---|---|
| `id` | the id of the box |
| `placeholder` | the text an empty box shows, or `None` |
| `buf` | your `String` |
| `cap_flags` | the capacity in bytes, combined with `TB_*` flags. It takes the bits 0..22, so 8 MB is the limit. |

`EV_ACT` means that the text changed. `EV_COMMIT` means that the user is done: with Enter, with Esc, or by going
somewhere else.

| Flag | Effect |
|---|---|
| `TB_PASSWORD` | hides the text |
| `TB_READONLY` | can be selected and copied, not changed |
| `TB_DIGITS` | only digits |
| `TB_SIGNED`, `TB_DECIMAL` | with `TB_DIGITS`: also a minus sign, also a decimal separator |
| `TB_MULTI` | several lines. Give the box a height with `next_size`. |
| `TB_WRAP` | with `TB_MULTI`: wraps long lines |
| `TB_HYPHENATE` | with `TB_WRAP`: hyphenation, see [chapter 11](#11-styles-theme-fonts) |
| `TB_SPELL` | [spell checking](#spell-checking) |

For formatted text with bold, lists and links, or for source code with highlighting, use the editors `ui.richtext`
and `ui.code_editor` ([chapter 28](#28-rich-text-and-code-editors-uirichtext-uicode_editor)).

#### How the cursor moves and lines break

Text boxes follow the rules of Unicode 15.0 (UAX #29 and #14), so they treat text the way people see it:

| Action | What happens |
|---|---|
| arrow keys, Delete | work on whole visible characters: an accented letter made of two code points, an emoji family, a flag |
| Backspace | removes an emoji sequence whole. Of other characters it removes the last code point. |
| Ctrl+arrow, double click | work on words. `can't` and `3.14` are one word each, a run of punctuation is one unit. |

Lines break after spaces and hyphens, and between ideographs. They never break inside a number or before a closing
bracket. A soft hyphen (U+00AD) is invisible inside a line, and a line that breaks there gets a hyphen. This holds
for wrapped boxes and for `TX_WRAP`.

Code of your own finds the same functions in `text::segment`:

| Function | Purpose |
|---|---|
| `graphemes` | the visible characters |
| `word_bounds`, `word_at` | words |
| `line_breaks`, `wrap_end` | where a line may break, where it ends |
| `wrap_end_hyph` | the same with soft hyphens and a hook for hyphenation, such as `spell::Hyphenator::hyphenate` |

#### Password boxes and input methods

An input method is the system's helper for typing Japanese or Chinese, for example. A `TB_PASSWORD` box switches it
to the purpose `IP_PASSWORD` while it has the keyboard. Afterwards, or when its window closes, the old purpose comes
back. Your app does not have to call `plat::ime_purpose`. The test is `tests/password.uis` in `viewtest`.

| System | What `IP_PASSWORD` does |
|---|---|
| Windows | takes the input method away |
| X11 | keeps the keys from IBus, as GTK does |
| Wayland | tells the compositor |

### Clipboard

| Call | Purpose |
|---|---|
| `clip_set`, `clip_get` | write and read text and other formats |
| `clip_set_image`, `clip_get_image` | write and read a picture |

Runs without a window use a private clipboard, so tests never touch yours.

On Android the calls use the system's `ClipboardManager`, with some limits:

* Text and HTML reach other apps.
* A picture travels as a PNG through the app's `GalleryFiles` provider, which the manifest declares. Without it,
  pictures stay in the app.
* The library's RTF and DOCX forms stay in the app. They count as long as the system's clip is the one the app set.
* Only the app with the focus may read the clipboard. A paste right after the system's picker may find it empty.

### Spell checking

A text box with `TB_SPELL` underlines misspelled words with a red wavy line. It works with one line and with
`TB_MULTI`:

```rust
ui.textbox(ID_BODY, None, &mut self.body, 4096 | TB_MULTI | TB_WRAP | TB_SPELL);
ui.spell_enable(self.settings.spelling);      // the switch for the whole UI (default on)
ui.spell_language("en-GB");                   // default "": the user's languages
let bad = ui.spell_errors(ID_BODY);           // misspelled byte ranges, as last checked
if let Some(sp) = ui.speller() { sp.add("JFLib"); } // spell::Speller: check, suggest, add, ignore
```

A right click on a marked word opens a menu. So does the menu key or Shift+F10 with the text cursor in the word.

| Menu item | Effect |
|---|---|
| up to five suggestions | replace the word |
| "Zum Wörterbuch hinzufügen" | writes the word to `config://spell/<language>.dic`, one word per line |
| "Ignorieren" | accepts the word for this session |

On words without a mark the app's own `context_menu()` still opens. The word being typed is marked only once the
text cursor leaves it. Password, read-only and digit boxes are never checked.

#### Several languages and rich text

A rich-text editor with `RT_SPELL` checks the same way. Each run, a piece of text with one format, is checked in
its own language. `Fmt::lang` holds it as a BCP 47 tag such as `de-DE`, and "" means the language of the UI.

| Call | Purpose |
|---|---|
| `ui.spell_for(tag)` | the checker of a language. There is one per language, loaded like the UI's own. |
| `ui.spell_set_for("de", speller)` | uses the app's own checker for a language |
| `ui.spell_options(spell::Opts::office())` | skips words in UPPER CASE, words with digits and addresses, and marks repeated words |
| `spell::AutoCorrect` | corrects while the user types |

#### Where the dictionaries come from

The crate `spell` first asks the system's checker. When that does not know the language, the library reads Hunspell
dictionaries itself.

| System | The system's checker | Its folders with Hunspell dictionaries |
|---|---|---|
| Windows | `ISpellChecker` | `DICPATH` |
| macOS | `NSSpellChecker` | `DICPATH`, `~/Library/Spelling` |
| iOS | `UITextChecker` | `DICPATH` |
| Linux | none | `DICPATH`, `~/.local/share/hunspell`, `/usr/share/hunspell` and `myspell` beside it |
| Web, Android | none | none |

`DICPATH` is an environment variable with a list of folders. On every system the library then looks into
`config://hunspell` and into the app's own folder `apps/NAME/assets/hunspell`. A language needs two files, such as
`de_DE.aff` and `de_DE.dic`.

`spell_sources(SRC_APP)` limits the search to the app's dictionaries. `spell_set(Speller::with_dictionary(..))` sets
one checker of your own.

#### Speed

* Results are kept per text and per word, so typing checks only new words.
* A long text is checked in slices of at most 6 ms per frame.
* `spell_state()` is `SPELL_LOADING` while a dictionary is read in the background.
* Suggestions from Hunspell are made on a worker thread, because a long German compound takes up to a few tenths of
  a second. The menu opens at once with "Vorschläge werden gesucht …" and fills when they are there. Windows'
  checker answers at once.

#### Test it

Runs without a window read only `app://hunspell` and keep the word list and the ignored words in memory. So a script
gives the same result everywhere. They also make suggestions at once. With `ui.spell_suggest_async(true)` a script
sees the waiting menu, and `sync` waits for the worker (`apps/spelltest/tests/async.uis`).

The reader follows Hunspell 1.7: affixes, compounds, `COMPOUNDRULE` and case rules. It was compared with the real
de_DE, en_US and en_GB dictionaries and twelve more ([ROADMAP_2026.md](../../../docs/ROADMAP_2026.md), 4).

| Test | Checks |
|---|---|
| scripts of `apps/spelltest` | marks, menu, word list, typing, language |
| `apps/spelltest` with `--test engine` | the Hunspell rules |
| `apps/spelltest` with `--compare AFF DIC WORDS [--sug N]` | a word list with any dictionary, for example to compare it with Hunspell |
| `plattest --test spell` | the real `ISpellChecker` |

### Colours and special sliders

```rust
ui.angle(ID_ANGLE, &mut self.angle, 0);
ui.swatch(ID_COLOR, self.color, false);
ui.color_picker(ID_COLOR + 1, &mut self.color);
```

| Widget | Purpose |
|---|---|
| `angle(id, &mut deg, flags)` | a dial for an angle |
| `swatch(id, argb, selected)` | a small field that shows a colour |
| `color_picker(id, &mut argb)` | a colour picker |
| `color_picker_ex(id, &mut argb, CP_*)` | the picker with more parts, see below |
| `color_wheel(id, &mut hsv_or_argb, CW_HSV)` | a colour wheel. With `CW_HSV` the slice holds hue, saturation and value, else one ARGB value. |
| `prop_slider(id, label, &mut v, &range, default)` | a row as in paint.net, with label, slider and a reset button |
| `prop_slider_f` | the same for an `f64` |
| `track_slider(id, &mut v, &range, Some(&track))` | a slider over a gradient: `Track::new(TK_*, &stops)` |
| `pan(id, &mut x, &mut y, thumb, ver, flags)` | picks a point on a small picture |

`hsv_to_rgb` and `rgb_to_hsv` convert colours. Hue is in tenths of a degree, saturation and value go from 0 to 1000.

| Flag for `color_picker_ex` | Adds |
|---|---|
| `CP_ALPHA` | a slider for transparency |
| `CP_FIELDS` | number boxes and a box for the hex value |
| `CP_PIPETTE` | a pipette button beside the preview, to pick a colour anywhere on the screen |

The pipette works on Windows, on X11, through the screenshot portal of Wayland and Flatpak, and through the
EyeDropper of Chromium. Elsewhere the button is not shown. The picked colour keeps the alpha value. It arrives in
the picker's next pass as `EV_ACT | EV_COMMIT`. To pick without the picker, call `ui.pick_color()`
([chapter 21](#21-desktop-integration-keeping-awake-autostart-taskbar-file-types-recent-files-monitors-global-shortcuts-the-screen)).

### Tabs, lists and scroll views

Two tabs, the first with a list, the second with a part that opens and closes:

```rust
ui.tabs(ID_TABS, &mut self.tab, &["Allgemein", "Erweitert"]);
if self.tab == 0 {
    ui.next_size(0, 200);
    let (first, end) = ui.list_begin(ID_LIST, &mut self.sel, 1000, 0); // 1000 rows, default height
    for i in first..end {                                              // only the visible rows
        if ui.list_item(i, &format!("Eintrag {}", i + 1)) & EV_DOUBLE != 0 {
            ui.cmd_run(CMD_OPEN, i as u32);
        }
    }
    let (_ev, _v) = ui.list_end(&mut self.sel);
} else {
    if ui.expander_begin(ID_EXP, "Erweiterte Einstellungen", &mut self.exp) != 0 {
        ui.checkbox(ID_AUTO, "Automatisch speichern", &mut self.auto);
    }
    ui.expander_end();
}
```

`expander_begin(id, header, &mut open)` returns a value other than 0 when you have to emit the content.
`expander_end()` always follows.

#### Fill a list

`list_begin(id, &mut sel, count, row_h)` returns the rows that are visible. You emit only those, so a list may have
any number of rows.

| Row | How to emit it |
|---|---|
| a text | `list_item(i, label)` |
| other widgets | `list_item_begin(i)`, then the widgets, then `list_item_end()` |

End the list with `list_end_full(&mut sel)`. It returns a `ListEnd { ev, sel, drop }`:

| Event | Meaning |
|---|---|
| `EV_ACT` | another row is selected |
| `EV_DOUBLE` | a double click |
| `EV_DRAG` | a row was dragged to a new place, `drop` is `Some((from, to))` |

Rows can be dragged when you write `row_h | LF_REORDER`. Your app then moves the item itself, as the section
"Listen" of the gallery shows.

`list_end(&mut sel)` is the older form. It returns `(EV_*, value)` with `from | to << 16` as the value. So it does not
report a move from or to a row past 65 535.

#### Make an area scroll

Put the content between `scroll_begin(id, flags)` and `scroll_end()`, and give the view a size, such as
`next_size(0, -1)`. The flags can be combined with the `BOX_*` flags.

| Flag or call | Purpose |
|---|---|
| `SC_V`, `SC_H` | scrolls vertically, horizontally |
| `SC_NOBAR` | no scroll bars |
| `scroll_to`, `scroll_pos` | set and read the position |
| `scroll_extent` | the size of the content |
| `scrollbar(id, &mut pos, content, view, vertical)` | a scroll bar alone, for a canvas of your own |

#### Fast scrolling in a widget of your own

JFLib draws only what changed. It divides the window into cells of 32 × 32 px, computes a hash of the commands in
each cell and compares it with the last frame. The changed cells are the dirty regions.

When only the content of a scroll view moved, the pixels that stay visible are **copied**. Only the band that came
into view and what really changed is drawn. The result is byte for byte that of a full redraw. Scroll views, lists,
data views, `vlist`, document and code views and multi-line text boxes do this.

A widget that draws its content at `origin - offset` can join in:

1. Call `ui.scroll_copy_begin(id, ox, oy)` right after its `clip_push`. `ox` and `oy` are the origin of the content in
   window px, that is its place minus the scroll offset. They are `i64`, for long contents.
2. Draw the content.
3. Call `ui.scroll_copy_end()` before the `clip_pop`.

| Content | What happens |
|---|---|
| text, icons, images | are copied |
| rounded corners, circles, lines, `Draw` objects | are drawn again, because the rasterizer works in absolute coordinates |
| what does not move with the origin, such as a sticky header | is drawn again |
| flat areas, such as cards and backgrounds | are cheaper to fill again than to copy |

Copying costs memory bandwidth. So JFLib measures for each view whether a frame copies.

### Images and drawing

`image(id, &Rc<Surface>, ver)` shows a picture in its natural size, or in the size of `next_size`. A `Surface` is
a rectangle of pixels in memory. Raise `ver` when its pixels change, because the renderer compares only this number.

#### Draw between the widgets

You can draw at any place of a frame. This line under the last widget is one pixel high:

```rust
let r = ui.last_rect();
let c = ui.color(T_ACCENT);
ui.draw_color(c);
ui.draw_rect(r[0], r[1] + r[3] - ui.hair(), r[2], ui.hair());
```

All positions are physical pixels, on the current layer. The colours of the theme come from `ui.color(T_*)`.

| Call | Draws |
|---|---|
| `draw_color(argb)` | sets the colour for the next calls |
| `draw_rect`, `draw_rrect`, `draw_frame` | a rectangle, a rounded one, only its border |
| `draw_text(x, y, s, FONT_* \| size_fx << 8)` | text |
| `draw_icon(IC_*, x, y, size_fx)` | an icon |
| `draw_circle`, `draw_line` | a circle, a line. They take 24.8 fixed point numbers, that is px × 256. |
| `draw_image(&rc, ver, x, y, w, h)` | a picture |
| `draw_clip`, `draw_unclip` | limits the drawing to a rectangle, ends the limit |

#### Work with the pixels yourself

A paint program changes pixels directly. Start with `gfx::Surface::new(w, h, FMT_PARGB)`.

| Tool | Purpose |
|---|---|
| `gfx::Dc` | `fill`, `blit` and `blit_scaled`, with clip and origin |
| `gfx::path`, `raster`, `stroke` | anti-aliased vector paths |
| `gfx::blendmode` | blend modes |
| `gfx::tmask` | selection masks |
| `gfx::flood`, `gfx::gradient` | flood fill, gradients |
| `ui.text` | the text engine (`text::Text`). It draws text into any surface with `set_font`, `draw` and `measure`. |
| `img_core::ops` | rotates, flips, scales and crops |
| `img_core::resample` | resizes with filters |
| `img_core::xform` | affine transforms |

### Canvas

A canvas is an area that you draw yourself, and that gets all input of the mouse, the pen and the finger. Use it for a
drawing board, a map, a game board or a web page.

`canvas(id, Some(draw), user, version)` takes an object that implements `ui::Draw`. The renderer calls it when the
area has to be drawn:

```rust
struct Board {
    img: RefCell<gfx::Surface>,
}

impl Draw for Board {
    fn draw(&self, g: &mut Gfx, r: [i32; 4]) {
        g.dc.set_color(0xFFFF_FFFF);
        g.dc.fill(g.sf, r[0], r[1], r[2], r[3]);
        g.dc.blit(g.sf, &self.img.borrow(), r[0], r[1]);
        g.dc.set_color(0xFF00_78D4);
        g.shapes().stroke_rrect(r[0] + 4, r[1] + 4, r[2] - 8, r[3] - 8, 6, 2);
    }
}
```

In `frame` you place the canvas and react to its input. Here the user paints with the left button:

```rust
// in frame (board: Rc<Board>, board_ver: u32):
ui.next_size(320, 200);
let d: DrawRef = self.board.clone();
let inp = ui.canvas(ID_CANVAS, Some(d), 0, self.board_ver).clone();
let news = inp.pressed != 0 || inp.pts.len() > 1; // a press, or points beside the last known one
if news && inp.ev & EV_HELD != 0 && inp.btn & (1 << BTN_LEFT) != 0 {
    let mut img = self.board.img.borrow_mut();
    let mut dc = gfx::Dc::new(img.w, img.h);
    dc.set_color(self.color);
    for p in &inp.pts {                       // every move point since the last frame
        dc.fill(&mut img, p[0] - 2, p[1] - 2, 5, 5);
    }
    self.board_ver += 1; // the content changed: the canvas must be redrawn
    ui.repass();         // ... in this frame (its command carries the old version)
}
```

1. `ui.canvas` returns a borrow of `ui`. Clone the input before you call more methods of `ui`.
2. The version tells the renderer that the content changed. Raise it after every change.
3. `ui.repass()` runs the frame function again, so the new version counts at once.
4. In that second pass the button is still held, but there is nothing new. `news` is false then, so the passes end.

`canvas_damage(id, x, y, w, h)` redraws a part without a new version.

#### Rules for the draw object

`draw` gets a `Gfx` and the rectangle of the widget. The clip, the area that can be painted, is already set.

| Part of `Gfx` | Purpose |
|---|---|
| `g.dc` | the draw context |
| `g.sf` | the surface to draw on |
| `g.shapes()` | anti-aliased rounded rectangles, circles and lines |

The text engine is there too, as `g.text`.

* Draw the same pixels whatever the clip is. It may be only a part of the widget: a dirty rectangle or a band of rows.
* `draw` always runs on the UI thread. Large redraws draw the other commands on several threads
  ([chapter 9](#9-threads)).
* Share the data with your app through `Rc`, `RefCell` or `Cell`.

#### Read the mouse and the pen

`UiInput` holds the input of the canvas. All positions are relative to it.

| Field | Meaning |
|---|---|
| `x`, `y` | the pointer |
| `press_x`, `press_y` | where the button went down |
| `btn`, `pressed`, `released` | buttons held, newly pressed, newly released. Each is the bit `1 << BTN_*`. |
| `pts` | all move points since the last frame |
| `wheel_x`, `wheel_y` | [the wheel](#scroll-with-the-wheel-and-the-touchpad) |
| `mods` | Shift, Ctrl, Alt and so on |
| `key` | the first key that nobody consumed |
| `pressure`, `ppress` | pressure of the pen, now and for each move point |
| `ptype` | mouse, pen, eraser or finger |
| `tilt_x`, `tilt_y` | tilt of the pen |

#### Scroll with the wheel and the touchpad

A mouse wheel turns in notches. A touchpad, a trackpad or a high-resolution wheel scrolls by pixels, and then
`wheel_precise` is set. Handle both:

```rust
let inp = ui.canvas(ID_PAGE, Some(d), 0, self.ver).clone();
if inp.wheel_precise {
    self.page.scroll_px(inp.wheel_px_x, -inp.wheel_px_y);        // a touchpad: at once
} else if inp.wheel_x != 0 || inp.wheel_y != 0 {
    let (line, page) = (self.page.line_px(), self.page.height_px());
    let dy = -inp.wheel_y * ui.wheel_notch_px(line, page, false) / 120; // a page: WHEEL_PAGE
    let dx = inp.wheel_x * ui.wheel_notch_px(line, page, true) / 120;
    self.page.scroll_smooth(dx, dy);
}
```

| Field or call | Meaning |
|---|---|
| `wheel_x`, `wheel_y` | notches, 120 each. Up and right are positive. |
| `wheel_px_x`, `wheel_px_y` | the turn in physical pixels, for a precise device. Up and right are positive. Scroll by them at once, without smooth scrolling. |
| `ui.wheel_lines()` | how many lines a notch scrolls. `plat::WHEEL_PAGE` stands for a page. |
| `ui.wheel_chars()` | how many characters a notch scrolls sideways |
| `ui.wheel_notch_px(line_px, page_px, horizontal)` | the same in pixels, for the lines of your view |

A precise turn also sets `wheel_x` and `wheel_y`. What is left of a fraction counts for the next turn.

The number of lines is the user's setting in the system. Its change reaches the app as `UIC_SETTINGS`.

| System | Where the number of lines comes from |
|---|---|
| Windows | the mouse settings (`SPI_GETWHEELSCROLLLINES`) |
| KDE | `WheelScrollLines` |
| elsewhere, and without a window | 3 |

The library's own views follow it too. In scroll views, lists and documents a line is `WHEEL_LINE_DIP`, 16 DIP, so a
notch of three lines scrolls 48 DIP. Text boxes, editors and the terminal use the height of their own lines.

#### What each system reports for a touchpad

| System | Report |
|---|---|
| macOS and iPad (trackpad), Wayland (fingers), Android 14 and later (touchpad) | pixels, `plat::WHEEL_PIXELS` |
| Windows (precision touchpad, high-resolution wheel) | fine steps of the 120, `plat::WHEEL_FINE` |
| Wayland, Android (high-resolution wheel) | the same fine steps |
| X11 | only notches. Its smooth scrolling through XInput 2 is not read yet. |
| Browser | 120 per notch |

A turn on Windows counts as fine when it comes from a touchpad or is no multiple of 120. JFLib turns it into pixels:
120 are `wheel_lines()` lines of 16 DIP. Chromium takes 100/3 DIP a line. A browser that wants its distances scales
Windows' pixels by 25/12.

A test script plays all this ([chapter 12](#12-testing-always-verify)). `viewtest` and `gallery` each have an example,
`tests/wheel.uis`.

```uis
# a touchpad on Windows
wheel #101 -30 fine

# a trackpad: down 24, right 10
wheel #101 -24 10 pixels

# the user's setting: 5 lines per notch, or: page
system env jfgui_WHEEL_LINES 5

# tells the app about it
system settings other
```

#### Set the mouse pointer

Without anything from you a canvas shows the crosshair. Pick another shape before you call it:

```rust
let shape = match css { Css::NotAllowed => CUR_NOT_ALLOWED, Css::Grab => CUR_GRAB, Css::Url(k) => {
    ui.cursor_custom(self.page_cursors[k]); CUR_CUSTOM }, .. };
ui.cursor_next(shape);
let inp = ui.canvas(ID_PAGE, Some(d), 0, self.ver).clone();
```

| Way | Shapes |
|---|---|
| `ui.cursor_next(shape)` | every shape. It counts for the next hit box, that is a canvas, a button or a `hit_rect`, and wins over the flags. |
| `next_flags(CUR_* << HB_CURSOR_SHIFT)` | only the first shapes, `CUR_ARROW` to `CUR_NONE`, and `CUR_CUSTOM`, because there are only 4 bits |

The arrow `CUR_ARROW` is 0. So add `HB_CURSOR_SET` to the flags when you mean the arrow and not the crosshair. The
pointer of a web page changes with what lies under it, so set it every frame.

Besides the usual shapes there are those of the CSS property `cursor` (`CUR_X0` to `CUR_X_END`):

| Group | Shapes |
|---|---|
| Not possible, help, busy | `CUR_NOT_ALLOWED`, `CUR_NO_DROP`, `CUR_HELP`, `CUR_PROGRESS` |
| Hand | `CUR_GRAB`, `CUR_GRABBING` |
| Zoom | `CUR_ZOOM_IN`, `CUR_ZOOM_OUT` |
| Tables and text | `CUR_CELL`, `CUR_VTEXT` |
| Link, copy, menu | `CUR_ALIAS`, `CUR_COPY`, `CUR_CONTEXT_MENU` |
| Scroll and columns | `CUR_ALL_SCROLL`, `CUR_COL_RESIZE`, `CUR_ROW_RESIZE` |
| Edges | `CUR_SIZE_N`, `CUR_SIZE_S`, `CUR_SIZE_E`, `CUR_SIZE_W` |
| Corners | `CUR_SIZE_NE`, `CUR_SIZE_NW`, `CUR_SIZE_SE`, `CUR_SIZE_SW` |

You can also draw a pointer yourself, such as the picture of a page's `cursor: url(..)`:

| Call | Purpose |
|---|---|
| `ui.cursor_new(draw, w, h, hot)` | makes a pointer and returns its handle. `hot` is the point that clicks. 32 are possible at most. |
| `ui.cursor_custom(handle)` | the pointer that `CUR_CUSTOM` shows from now on |
| `ui.cursor_replace(handle, draw, w, h, hot)` | draws it anew under the same handle |
| `ui.cursor_free(handle)` | gives the slot back |
| `ui.cursor_at(x, y)` | the shape at a point (px) in the last pass |

The example is `tests/cursors.uis` in `apps/viewtest`. Not every system has every shape, see
[Mouse pointers of the systems](#mouse-pointers-of-the-systems).

#### Zoom and pan without drawing anew

A large map or picture is expensive to draw for every step of a zoom. With `ui.canvas_gpu` you tell the library what
the canvas shows. While the view moves and the content stays, the graphics card then moves and scales tiles that were
drawn once.

Call `ui.canvas_gpu(CanvasDesc { .. })` right after the canvas:

| Field of `CanvasDesc` | Meaning |
|---|---|
| `id`, `name` | the id and a name |
| `rect` | the rectangle in the window that the content fills |
| `view` | the `CanvasView { scale, ox, oy }`. The window px are o + content × scale. |
| `ver` | the version of everything the content shows |
| `content` | an `Rc<dyn CanvasContent>` |
| `gpu` | what the GPU may do, see below |
| `exact_pan` | the picture does not depend on the place, so moved pixels must match exactly |

`CanvasContent` has one function, `draw_view(g, view, rect)`. It draws the content through any view, opaque, and
paints what your `Draw` paints at that view.

| `gpu` | Effect |
|---|---|
| `CanvasGpu::Pan` | only moves, by whole pixels at the same scale. Exact when the raster does not depend on the place. |
| `CanvasGpu::Zoom` | also scales the tiles during a zoom, which looks soft for a moment |
| `CanvasGpu::Cpu` | never uses the GPU |

* The tiles are textures of 256 x 256 px, kept under a memory budget.
* A moment after the last move the CPU draws the picture. At rest it is byte for byte the one without a GPU.
* `ui.canvas_gpu_damage(id, r)` reports a rectangle of the content that changed.
* Selections, handles and all else you record after the canvas stay normal commands above it.
* Without a GPU, on other targets and in runs without a window the call does nothing. The code is the same, and your
  `Draw` paints every frame.
* While a canvas is shown this way, `ui.fb()` lacks its view. Call `ui.gpu_settle()` first, outside a pass.

`image_view` (`ImageViewState::gpu`) and `diagram` (`DiagramState::gpu`) do all this themselves. Details and numbers
are in [GPU.md](../../../docs/GPU.md), "Leinwände".

### Keyboard input for a canvas

A web page, a terminal or an emulator needs the keyboard for itself. With the flag `HB_KEYS` every key belongs to the
canvas while it has the focus. A click gives it the focus, and so does `ui.focus(id)`.

```rust
ui.next_flags(HB_KEYS | HB_CURSOR_SET | self.cursor << HB_CURSOR_SHIFT);
let inp = ui.canvas(ID_PAGE, Some(d), 0, self.ver).clone();
if inp.ev & EV_FOCUS != 0 {
    loop {
        let k = ui.key_take();
        if k == 0 {
            break;
        }
        if reserved(k) {
            ui.accel_run(k);         // the app's own shortcut
        } else {
            self.page.key_down(k);   // the engine; one it did not use comes back as accel_run(k)
        }
    }
}
```

| Call | Purpose |
|---|---|
| `ui.key_take()` | takes the first unconsumed key as `VK \| mods << 16`, or 0 when none is left |
| `ui.text_take` | takes the typed text |
| `ui.accel_run(key)` | gives a key back to the command table. Returns `true` when a command ran. |

Take the keys that your app needs itself first, such as Ctrl+T and Ctrl+Tab in a browser. In the example `reserved`
decides that.

What `HB_KEYS` switches off while the canvas has the focus:

* the shortcuts of the command table and `ui.undo_keys`
* Tab, the arrows and F6 of the keyboard navigation ([chapter 27](#27-keyboard-operation))
* the action of Enter and Space

An open popup of the window, such as a menu, keeps its keys, and `key_take` returns none then. Unlike `HB_TEXT`, the
flag brings no rules of a text box: no reserved keys, no input method, no on-screen keyboard. `apps/viewtest` is such
a page (`tests/keys.uis`).

#### Pass every key on, down and up

A web page wants to know each `keydown` and `keyup`. Use `ui.key_event_take()` instead of `key_take`. It returns one
`KeyEvent` after the other, then `None`:

```rust
while let Some(k) = ui.key_event_take() {
    if k.down && reserved(k.vk | k.mods << 16) {
        ui.accel_run(k.vk | k.mods << 16);
    } else {
        let key = char::from_u32(k.ch).filter(|_| k.ch != 0);   // None: a named key ("Enter")
        self.page.key(k.down, k.vk, key, k.dead, k.mods, k.repeat, k.scancode, k.location);
    }
}
```

| Field | Meaning |
|---|---|
| `vk`, `mods` | the key and Shift, Ctrl, Alt and so on |
| `down`, `repeat` | pressed or released, and whether the system repeats a held key |
| `code` | the place on the keyboard as a USB HID usage (`plat::KC_*`), the same on every platform and layout. See [chapter 39](#39-games-pointer-lock-raw-mouse-motion-key-positions-game-pads). |
| `scancode` | the platform's own code for the place, see below |
| `location` | `KL_LEFT` or `KL_RIGHT` for the two Shift, Ctrl, Alt and Windows keys, `KL_NUMPAD`, else `KL_STANDARD` |
| `ch` | the character of the key in the user's keyboard layout, or 0 |
| `dead` | a dead key, such as ´ ^ ~. `ch` is then its spacing character. |

`plat::key_code_name(code)` returns the name a web page uses for `code`. A key that you take here is taken for
`key_take` too. The text still comes through `text_take`. A released key gives a pass of its own while such a canvas
has the focus.

#### The character of a key

`ch` respects Shift, Caps Lock and AltGr, but not Ctrl, Alt and the Windows or Super key. A browser names a key the
same way, also when Ctrl is held and nothing is typed. On a German keyboard, whose Z sits at the US layout's Y:

| Keys | `vk` | `ch` |
|---|---|---|
| Ctrl+Z | `VK_Z` | `'z'` |
| Ctrl+Shift+Z | `VK_Z` | `'Z'` |
| Ctrl++ | `VK_OEM_PLUS`, the "=" of the US layout | `'+'` |
| AltGr+Q | `VK_Q` | `'@'` |
| Enter, Tab, Esc, Backspace, arrows, F1 | their own | 0, because they type no character |

| System | Source of `ch` | `scancode` |
|---|---|---|
| Windows | `ToUnicodeEx`, from Windows 10 1607 on. A pending dead key stays for the text. | the scan code, 0xE0.. for extended keys |
| Linux | the keymap of X11 and Wayland | the evdev code |
| macOS | `charactersIgnoringModifiers` | the USB HID usage |
| iOS, browser | 0 | the USB HID usage |
| Android | the layout of the hardware keyboard (`KeyCharacterMap`) | the evdev code. For a key of the on-screen keyboard 0, and `code` is 0 too. |

#### Use an input method in a field of your own

A page may draw an input field itself, and the user wants to type Japanese or Chinese into it. Then you tell the
library where the field is, and you draw the text that is still being composed:

```rust
let want = self.page.focus_editable() && inp.ev & EV_FOCUS != 0;
if want != self.ime_on { self.ime_on = want; ui.ime_enable(want, IP_TEXT); }
if want {
    let c = self.page.caret_rect();                     // px of the window
    ui.ime_pos(c[0], c[1], c[3]);
    self.page.set_composition(&ui.ime_preedit());       // drawn by the page at its caret
    let typed = ui.text_take(256);                      // commits and typed text
    self.page.insert_text(&typed);
}
```

1. `ui.ime_enable(true, IP_TEXT)` when the field gets the focus, `ui.ime_enable(false, 0)` when it loses it.
2. `ui.ime_pos(x, y, h)` in every frame, at the text cursor of the field in window px. The list of candidates follows it.
3. `ui.ime_preedit()` returns the composed text and its cursor as a byte offset. It is empty when nothing is being
   composed. Draw it underlined at the text cursor. A change gives a pass.
4. The finished text comes through `text_take`, like typed text.

Other purposes are `IP_URL`, `IP_EMAIL`, `IP_NUMBER`, `IP_PHONE` and `IP_SEARCH`. `IP_PASSWORD` does here what it does
in a [password box](#password-boxes-and-input-methods), also when the purpose changes from one field to the next.

| System | Composition |
|---|---|
| Windows | hides the input method's own composition window, its list of candidates stays |
| IBus, Wayland | have no such window |
| Android | the on-screen keyboard reaches the field the same way. Its composition is the preedit, its commits are typed text. Deleting past the composition and Enter come as keys. |

The library's code and rich-text editors draw the composition in the text too. Its text boxes leave it to the window of
the input method. On Android, text boxes and `textbox_surface` get the keyboard's edits of their mirrored text instead.

#### Play keys in a test script

| Command | Plays |
|---|---|
| `keydown CHORD`, `keyup CHORD` | holds a key and lets it go |
| `preedit "text" [CURSOR]` | a composition |
| `commit "text"` | its finished text |

`keydown` takes these options:

| Option | Meaning |
|---|---|
| `scan N` | the platform's scan code |
| `code N` | the key at the USB HID usage N, with this platform's scan code for it |
| `left`, `right`, `numpad` | the location |
| `char "c"`, `char none` | the character of another layout. Without it the keys have the characters of the US layout. |
| `dead` | a dead key |

The tests `keyraw.uis`, `keychar.uis` and `ime.uis` in `apps/viewtest/tests` show them.

The platform's own events carry the character and the location in `Event::y`. Read them with `plat::key_y`,
`key_location`, `key_char` and `key_dead`.

### Mouse pointers of the systems

| System | Shapes it has |
|---|---|
| Wayland with cursor-shape, browser | all |
| macOS | most |
| Windows | not-allowed, help, progress and the shapes for resizing |
| X11 | those of its cursor font, a few more than Windows |

JFLib draws some of the missing ones itself on Windows, X11 and Wayland without cursor-shape. These are grab,
grabbing, zoom-in, zoom-out, cell, vertical text, alias, copy and context menu.

* They are small bitmaps from `lib/plat/cursor_art.rs`, made once per size. They have the size of the system's
  pointers for the window's dpi.
* They are white with a black outline, as Windows' own. On X11 they are black with a white outline, as in the themes
  Adwaita and Breeze.
* Without the RENDER extension X11 keeps the shapes of its cursor font.

Where a shape is still missing, the system shows the one of `plat::cursor_fallback(shape)`. On macOS zoom and cell
become the crosshair, and an edge becomes its double arrow.

## 6. Commands, menus, accelerators, popups

Most apps offer the same action in several places: in a menu, on a button and as a keyboard shortcut. In JFLib
you describe such an action once, as a command. The library then draws the menu rows, runs the shortcuts, greys
out what is not available and writes the tooltips. This chapter also covers everything that opens on top of the
window, from a small flyout to a ribbon.

| You want to | Read |
|---|---|
| build a menu bar with shortcuts | [Build a menu bar from commands](#build-a-menu-bar-from-commands) |
| open a context menu or a flyout of your own | [Open flyouts and context menus](#open-flyouts-and-context-menus) |
| show a calendar without a popup | [Show a calendar in place](#show-a-calendar-in-place) |
| run something later | [Run something later with a timer](#run-something-later-with-a-timer) |
| build a ribbon like in Office | [Build a ribbon](#build-a-ribbon) |
| write an editor for formatted documents | [Write a document editor](#write-a-document-editor) |
| copy text together with its formatting | [Copy in several formats](#copy-in-several-formats) |
| know how popups and system menu bars behave | [Details](#details) |

### Build a menu bar from commands

This takes a table of commands, menus that refer to them, one call in `frame` and one function that does the
work.

#### 1. Describe the commands

Every command gets a number and a row in a table:

```rust
const CMD_OPEN: u32 = 1;
const CMD_SAVE: u32 = 2;
const CMD_UNDO: u32 = 3;
const CMD_GRID: u32 = 4;
const CMD_RESET: u32 = 5;
const CMD_RECENT0: u32 = 20; // .. 27

static CMDS: [Command; 4] = [
    //           id         label           icon          mods      key            CF_* state
    Command::new(CMD_OPEN, "Ö&ffnen…", IC_OPEN_FILE, MOD_CTRL, b'O' as u32, 0),
    Command::new(CMD_SAVE, "&Speichern", IC_SAVE, MOD_CTRL, b'S' as u32, 0),
    Command::new(CMD_UNDO, "&Rückgängig", IC_UNDO, MOD_CTRL, b'Z' as u32, CF_DISABLED),
    Command::new(CMD_GRID, "&Raster", IC_GRID, MOD_CTRL, b'G' as u32, 0),
];
```

| Argument of `Command::new` | Meaning |
|---|---|
| id | the command's number, not 0 |
| label | the text. `&` stands before the mnemonic, the letter that chooses the row in an open menu. `&&` is a literal `&`. |
| icon | an `IC_*` symbol, or 0 |
| mods | the modifier keys: `MOD_CTRL`, `MOD_SHIFT`, `MOD_ALT`, combined with `\|` |
| key | the key as `VK_*` from `ui::keys`. The numbers are those of Win32 on every system. |
| state | how the command starts, see [Disable, check or hide a command](#disable-check-or-hide-a-command) |

#### 2. Build menus from them

A menu is a list of `Mi` rows. Menus can contain other menus:

```rust
static MENUBAR: [Mi; 2] = [Mi::Menu("&Datei", &M_FILE), Mi::Menu("&Ansicht", &M_VIEW)];
static M_FILE: [Mi; 5] = [
    Mi::Cmd(CMD_OPEN),
    Mi::Cmd(CMD_SAVE),
    Mi::Sep,
    Mi::Sub("&Zuletzt geöffnet", &M_RECENT),
    Mi::Item(CMD_RESET, "&Zurücksetzen", 0),
];
static M_RECENT: [Mi; 1] = [Mi::List(CMD_RECENT0, 8, "Keine Dateien")];
static M_VIEW: [Mi; 1] = [Mi::Cmd(CMD_GRID)];
```

| Row | Meaning |
|---|---|
| `Mi::Menu(label, rows)` | a menu of the menu bar |
| `Mi::Cmd(id)` | a command of the table, with its icon, shortcut and state |
| `Mi::Item(id, label, icon)` | a plain row without an entry in the table |
| `Mi::Sub(label, rows)` | a submenu |
| `Mi::List(first, max, placeholder)` | rows that you set at run time. Row k has the id `first + k`. Without rows the placeholder is shown. |
| `Mi::Sep` | a separator line |

#### 3. Show the menu bar

Name both tables in the `AppDesc`, and draw the bar at the top of `frame`, before the widgets:

```rust
const DESC: AppDesc = AppDesc { title: "Mein Werkzeug", flags: AF_RESIZABLE, w: 900, h: 640,
    cmds: &CMDS, menubar: &MENUBAR, ..AppDesc::NONE };

// in frame, before the widgets:
ui.cmd_state(CMD_GRID, CF_CHECKABLE | if self.grid { CF_CHECKED } else { 0 });
ui.menu_list(CMD_RECENT0, &self.recent); // the rows of Mi::List (Vec<String>)
ui.menubar(None);                        // the menu bar of the AppDesc
```

#### 4. Do the work

A chosen menu row, a click on a `cmd_button` and a shortcut all end in the same place. They queue a call of
`App::command(cmd, 0)`:

```rust
fn command(&mut self, _ui: &mut Ui, id: u32, _arg: u32) -> bool {
    match id {
        CMD_SAVE => self.save(),
        CMD_GRID => self.grid = !self.grid,
        _ => return false, // not one of mine
    }
    true
}
```

#### Disable, check or hide a command

`cmd_state(cmd, flags)` sets the state of a command for every menu and button. It stays until you change it. Set
it in every frame from your data, as in step 3.

| Flag | Meaning |
|---|---|
| `CF_DISABLED` | grey, cannot be chosen |
| `CF_CHECKED` | with a check mark |
| `CF_CHECKABLE` | can have a check mark, so the menu keeps a column for it |
| `CF_HIDDEN` | not shown |

Give `CF_CHECKABLE` to every toggle, and to choices of which none may be set. A `menu_item` takes `ST_CHECKABLE` for
the same purpose. Without it the WinUI style leaves the column out of a menu that shows no icon and no mark, and the
labels move when the first mark appears.

#### Shortcuts

A shortcut runs only when no widget has used the key first with `ui.key(VK_*)`. Two functions write a shortcut
the way the menus do, with the key names of the user interface's language:

| Function | Result |
|---|---|
| `accel_text(cmd)` | the shortcut of a command, for example "Strg+S" |
| `key_text(vk, mods)` | any key, for example "Strg+F5" |

A row can also show a key that is not in the command table, because your app handles it itself. An example is a
pane that takes its keys with `capture_shortcut`:

```rust
ui.menu_item_keys(id, label, &ui.key_text(VK_F5, MOD_CTRL));
```

The IDE of JFNetworker builds its menus this way.

#### Take a shortcut before the text box gets it

A focused text box handles keys such as Ctrl+Z itself. An editor that owns the history of the whole document
wants them first. Call `capture_shortcut(vk, mods)` before your widgets. It reserves exactly this key
combination, even one that normally belongs to a text box.

> **Note:** Do not capture keys while a modal dialog for a draft or a file is open. The text boxes in the dialog
> need them.

jfWord uses this for undo and redo of the document and for inserting a paragraph.

### Open flyouts and context menus

A flyout is a small panel that opens next to a widget and closes on a click elsewhere. It can hold menu rows or
any other widgets.

#### Show a flyout under a button

A drop-down button opens its flyout itself. You only draw the content while it is open:

```rust
ui.combobox(ID_SHAPE, &mut self.shape, &["Kreis", "Quadrat", "Dreieck"]);
ui.dropdown_button(ID_MORE, "Mehr");
if ui.flyout_begin(ID_MORE, FL_BELOW) {
    if self.more != 0 {
        ui.next_flags(ST_CHECKED);
    }
    if ui.menu_item(ID_MORE_A, "Option A") & EV_ACT != 0 {
        self.more ^= 1;
    }
    ui.menu_sep();
    ui.menu_cmd(CMD_SAVE);
}
ui.flyout_end(); // always, also when flyout_begin returned false
```

`flyout_begin(id, FL_*)` returns `true` while the flyout is open. For any other button, call `popup_open(id)`
when the button returns `EV_ACT`.

These widgets open something:

| Widget | What it does |
|---|---|
| `dropdown_button(id, label)` | opens popup `id` |
| `split_button(id, label)` | two parts: the main part returns `EV_ACT`, the arrow opens popup `id` |
| `combobox(id, &mut sel, list)` | a list to choose one entry from |

These rows go into a flyout, next to any other widget:

| Row | What it does |
|---|---|
| `menu_item(id, label)` | a plain row, `EV_ACT` when chosen |
| `menu_cmd(cmd)` | a command of the table |
| `menu_sep()` | a separator line |

> **Tip:** A popup that opens inside a flyout is drawn where its `flyout_begin` stands. Put a drop-down such as
> a `date_picker` or a `combobox` last in the flyout. Otherwise its list lies under the widgets that follow.

#### Add a context menu to a widget

Call `context_menu` directly after the widget. The menu opens on a right click, with the menu key and with
Shift+F10:

```rust
ui.button(ID_RCLICK, "Rechtsklick hier");
ui.context_menu(&M_CTX); // the last widget's menu
```

You can also open a menu yourself. `menu_popup(menu)` opens one at the mouse pointer.

A widget without `context_menu` reports the menu key as a right click, `EV_RCLICK`. When you answer it with
`menu_popup`, the menu opens at the widget. [Chapter 27](#27-keyboard-operation) lists the keys.

#### Open a menu at a point you learn later

A web engine answers a right click only a moment later, with the rows and the place of the menu. Open the menu
in the frame in which the answer comes:

```rust
if inp.ev & EV_RCLICK != 0 {
    self.page.context_menu(inp.x, inp.y);          // the engine answers later
}
if let Some(info) = self.page.take_context_menu() { // a later frame
    ui.menu_popup_at(&M_PAGE, inp.rect[0] + info.x, inp.rect[1] + info.y);
}
```

| Function | What it opens |
|---|---|
| `menu_popup_at(menu, x, y)` | a menu |
| `popup_open_at(id, x, y)` | a flyout of your own, drawn with `flyout_begin(id, ..)` as usual |

The point is in pixels of the window, like `last_rect`. In a canvas it is `UiInput::rect` plus the input's `x`
and `y`. `apps/viewtest` (`tests/menus.uis`) shows both functions.

#### Close popups

| Function | What it closes |
|---|---|
| `popup_close()` | every popup |
| `popup_close_id(id)` | popup `id` and the popups opened inside it. The flyout around it stays open. |

A `date_picker` inside your flyout uses `popup_close_id`: when the user picks a day, only the calendar closes.

### Show a calendar in place

`date_picker` opens its calendar as a popup. `calendar` draws the same month directly into your layout, for a
panel or the date input of a web page. It returns `EV_ACT` when the user picked something:

```rust
let range = DateRange::new(CAL_WEEK, (2026, 11, 5), (2027, 2, 10));
if ui.calendar(ID_WEEK, &mut self.y, &mut self.m, &mut self.d, &range) & EV_ACT != 0 {
    let (year, week) = datetime::iso_week(self.y, self.m as u8, self.d as u8); // "2026-W48"
    self.page.set_value(&format!("{year}-W{week:02}"));
}
```

| Argument | Meaning |
|---|---|
| `id` | the widget's id |
| `&mut y`, `&mut m`, `&mut d` | the date: year, month, day |
| `&DateRange::new(mode, min, max)` | what the user picks, and the first and last date allowed |

The mode decides what one click picks:

| Mode | The user picks | The date becomes |
|---|---|---|
| `CAL_DAY` | a day | this day |
| `CAL_WEEK` | an ISO week. Rows start on Monday and show the week's number. | the Monday of the week |
| `CAL_MONTH` | one of the twelve months of a year | the 1st of the month |

`DateRange::DAYS` allows any day of the years 1 to 9999. Everything before `min` or after `max` is disabled, and
so are the arrows that lead there. In week mode the limits mean the weeks that hold these dates, in month mode
their months. When your app changes the date, the calendar shows its month again.

`jflib::datetime` has the matching helpers:

| Function | Result |
|---|---|
| `days_in_month` | the number of days |
| `weekday` | the day of the week, 0 is Monday |
| `iso_week(y, m, d) -> (year, week)` | the ISO week of a date |
| `iso_weeks_in_year` | how many ISO weeks a year has |
| `iso_week_monday(year, week)` | the Monday of a week |

`apps/viewtest` (`tests/calendar.uis`) shows both calendars in a flyout at a point of its page.

### Run something later with a timer

`ui.timer(id, ms)` calls `App::command(UIC_TIMER, id)` once, after `ms` milliseconds. Start it again in the
command to get a periodic timer:

```rust
UIC_TIMER if arg == TIMER_POLL => ui.timer(TIMER_POLL, 1000), // once more in a second
```

* Starting a timer whose id is already waiting replaces it.
* The library's own timers, for the caret and tooltips, arrive here too. Ignore ids you did not start.
* Up to 4096 timers with different ids can wait at the same time.
* Timers fire in the order of their deadlines. Equal deadlines fire in the order in which they were set.

### Build a ribbon

A ribbon is the band of command groups below the title bar that Office made popular. JFLib has the ribbon
itself, the row of registers above it and the page behind the File register. Your app still decides which
commands exist, when they are available and what they do.

For real examples see `apps/jfWord/src/ui/ribbon_ui.rs`, and `apps/JFDiagrammer/src/shell.rs`, `ribbon.rs` and
`backstage.rs`. The code of the library is in `ribbon.rs` and `ribbon_shell.rs` of `lib/ui`.

#### Draw the groups

Describe each group first, then draw its controls only when the library asks for them:

```rust
let groups = [
    RibbonGroup::new(1300, "Schriftart", 314, 314),
    RibbonGroup::new(1310, "Absatz", 220, 120),
];
let layout = ui.ribbon_begin(ID_RIBBON, &groups);
for (index, group) in groups.iter().enumerate() {
    if let Some(mode) = ui.ribbon_group_begin(&layout, index, group) {
        self.group_controls(ui, index);          // ribbon_button, ribbon_tile, ...
        ui.ribbon_group_end(mode, group.label);
    }
}
ui.ribbon_end();
```

| Argument of `RibbonGroup::new` | Meaning |
|---|---|
| `id` | the group's id. Keep `id..=id+3` free for it. |
| `caption` | the text below the group |
| `preferred_width` | the width in DIP when there is room |
| `compact_width` | the smallest width in DIP that still shows all controls |

DIP are pixels that do not depend on the display scale. When the window gets narrow, the groups first shrink.
Then they collapse into flyouts with a label, starting from the right. `ribbon_group_begin` returns `None` for a
group that is collapsed and closed, so you draw nothing.

Two controls are made for ribbons:

| Control | Use |
|---|---|
| `ribbon_button` | a compact action with an icon |
| `ribbon_tile` | a tile that previews a text style |

#### Add the register row

`ribbon_tabs(id, &mut sel, &tabs)` draws the registers above the ribbon, as wide as the box around them. It
returns `EV_ACT` when `sel` changed.

| Register | Meaning |
|---|---|
| `RibbonTab::file(label)` | the File register. Activating it returns `EV_OPEN`, and `sel` stays. |
| `RibbonTab::new(label)` | a normal register |
| `RibbonTab::context(label, set, argb)` | a register that belongs to a selection, such as a table. List it only while that selection exists. |

A context register has a coloured edge and shows the name of its set in the tooltip. In test scripts a register
is a `K_TAB` record, for example `click tab:"Start"`. Its id is `id + 1 + i`.

The selected register opens towards the ribbon. A style draws this with these functions:

| Function of `Style` | Draws |
|---|---|
| `Style::ribbon_tab` | one register |
| `ribbon_tabs_strip` | the strip behind the registers |
| `ribbon_box_flags`, `ribbon_band` | a style that paints the band itself returns 0 from the first and draws in the second |

#### Access keys

The register row also runs the access keys, also called key tips. They let the user reach every command by
typing letters:

1. A tap on Alt or F10 shows a small badge with a key on every register.
2. The keys of a register show a badge on every command of its ribbon.
3. The keys of a command activate it in the next pass, like a click.

Esc goes back one step, a click ends the mode. The keys come from the labels in the current language. The first
free letter wins, without its accent. After that come "0A" to "0Z". The ribbon's own buttons take part by
themselves. For other controls there are functions:

| Function | Use |
|---|---|
| `keytip(2, label)` | gives another control of the ribbon a key |
| `keytip_keys(1, "1")` | gives a quick access button a fixed key |
| `keytips_level()` | tells which step is active, 0 is off |
| `keytips_off()` | ends the mode |

#### Show the File page

`backstage_begin(id, back, &items, &mut sel, nav_w)` replaces the content of the window with the page of the
File register. On the left is a navigation pane with a back item, on the right a scrolling area. You fill that
area until `backstage_end()`.

| Result | Meaning |
|---|---|
| `Some(-1)` | the user went back, also with Esc |
| `Some(i)` | item `i` was activated |

The entries of the pane are `BackstageItem`s. Flags change them:

| Flag | Meaning |
|---|---|
| `BS_FOOTER` | at the bottom of the pane |
| `BS_ACTION` | an action, not a page |
| `BS_SEP` | with a separator line before it |

For a page of options, `settings_section(id, &mut settings, section)` shows one section of a settings schema.

### Write a document editor

An ordinary `textbox` is enough for most apps. The functions here are for editors that lay out their own text,
such as a word processor. They change nothing about ordinary text boxes.

#### Read and set the selection

| Function | Meaning |
|---|---|
| `textbox_selection(id)` | the selection of the focused text box as `(anchor, caret)`. Read it after you drew the text box. |
| `textbox_select(id, text, anchor, caret)` | selects a part of a text box that already has the focus. `text` must be its exact current text. |

Both positions are byte offsets in the UTF-8 text. `textbox_select` returns `false` when an offset lies inside a
character or when the text box does not have the focus. Use the two functions to format a selection or to
highlight a search result.

#### Edit text in a font and colour of your own

`textbox_presented(id, placeholder, &mut text, cap_flags, presentation)` draws a text field without a border.
Editing, selection, clipboard and IME, the input method for Chinese or Japanese, work as in every text box. Your
app owns the geometry of the page and the history of the document.

| Field of `TextboxPresentation` | Meaning |
|---|---|
| font, size | the font, and its size in physical pixels as a 24.8 fixed-point number |
| line height, baseline | the distance of the lines and the place of the text in them |
| foreground, background | the two colours |
| underline | whether the text is underlined |

#### Add input to text you draw yourself

`textbox_surface(id, &mut text, cap_flags, &lines)` goes one step further. You draw the formatted text and own
the scrolling. The widget draws the selection and the caret on top, and handles keyboard, clipboard and IME.

You describe each visible line with a `TextSurfaceLine`:

| Part | Meaning |
|---|---|
| start, end | the byte offsets of the line in the UTF-8 text |
| rectangle | its place in absolute pixels |
| caret stops | one place for the caret at every character boundary |

Lines may span several pages and may differ in alignment and font. The text buffer can hold an entire story,
which is one continuous text of a document. `doc_core::StoryText` gives the offsets of its paragraphs.

After `EV_ACT`, `textbox_surface_change()` tells what the user changed. It returns the replaced range of the
original text and the inserted text. The position is the real one, even when the neighbouring characters are the
same. Then:

1. Apply the change to your document in one step.
2. Reject it there when it touches a protected field.
3. Build the layout again.

`apps/jfWord/src/ui/rich_ui.rs` shows this together with the source ranges of `doc_layout`.

#### Rules for lines, spaces and pasted text

| Case | What to do |
|---|---|
| spaces at the end of a line | give them caret stops of their own (`Line::trailing` in `doc_layout`). The caret then moves along them, and a click behind the text lands behind them. |
| a line that wraps (`Line::wrapped`) | the next line starts at this line's `end`. Give `end` the place of the stop before it. The caret then stands on the next line, and a click behind the text stays on this one. |
| a click on your canvas below the surface | `TextSurfaceLine::hit(x, wrapped)` gives the position |
| pasted line breaks | CRLF and a single CR become LF. Your model decides which breaks start a new paragraph. |
| a paste that is too long | it is rejected before anything is deleted, never cut off |

Choose the capacity for the text as it is displayed. Count the expanded fields and the terminator.

### Copy in several formats

`clip_set_many` puts up to four versions of the same selection on the clipboard:

```rust
if ui.clip_set_many(&[(CLIP_TEXT, text.as_bytes()), (CLIP_HTML, &html), (CLIP_RTF, &rtf)]) == 0 {
    self.delete_selection(); // Cut: remove the text only after success
}
```

It returns `0` on success and `-1` on failure.

| Format | Content |
|---|---|
| `CLIP_TEXT` | plain text, UTF-8 without a NUL |
| `CLIP_HTML` | an HTML fragment, UTF-8 without a NUL. Pass the fragment as it is. |
| `CLIP_RTF` | RTF, binary |
| `CLIP_DOCX` | a versioned document fragment of `doc_io`, binary. It is private to JFLib and not a DOCX file. |

All formats together may have up to 64 MiB. `clip_has` tells whether a format is there, `clip_get` reads it.

* The library adds the CF_HTML frame on Windows and offers the MIME types on Linux.
* Ordinary text boxes still paste plain text only.
* Writing plain text or an image removes older formatted versions.
* Test scripts use a clipboard inside the process. They never change the clipboard of the user.

For whole documents there are more helpers:

| Function | Use |
|---|---|
| `doc_core::Document::copy_story_range` | copies a part with formatting, sources and the text of notes |
| `Editor::replace_story_fragment` | inserts it as one step of the document's history |
| `doc_io` | reads and writes RTF with fixed limits, and writes HTML |

`apps/jfWord/src/ui/rich_ui.rs` shows how to take the shortcuts and which format to prefer.

### Details

#### Where popups appear

Popups are flyouts, menus, combo lists, the calendar of `date_picker`, context menus and tooltips. They close on
a press elsewhere in the app, with Esc, and when the app loses the keyboard.

A popup may be larger than its window. What lies outside becomes a borderless popup window of the system. The
app window owns it, and it never becomes the active window. Its input arrives as events of your window, so
nothing changes for your app.

| System | Where a popup may go |
|---|---|
| Windows, X11 | the work area of the monitor. Popups open below or to the right when there is room. Otherwise they open above, and submenus and context menus to the left. |
| Wayland | Wayland does not tell where a window is. A popup that fits stays inside the window. A larger one becomes an `xdg_popup`, which the compositor keeps on the screen. |
| Test runs without a window | inside the main window, unless the script sets a virtual screen with `screen X Y W H`, see [chapter 12](#12-testing-always-verify) |

#### The menu bar on Mac and iPad

Here the menus of the `AppDesc` go into the menu bar of the system. A row chosen there runs like a row in the
window.

| System | Behaviour |
|---|---|
| macOS | the menus stand between the app menu and the Window menu, as in every Mac app. `ui.menubar(None)` of the main window draws no row. `MOD_CTRL` is the Command key. |
| iPadOS | the menus stand between the application menu and Window. Rows with a key also show while Command is held. The window keeps its own row. |

The iPad shows its menu bar only after a swipe down from the top or with the pointer at the top edge. That is
why the row in the window stays, for the finger.

A pass that does not call `menubar(None)` takes the menus out of the system's bar again, for a page without a
menu bar. Test runs keep the row in the window, and so does `jfgui_SYSMENU=0`. The code is in `plat::sysmenu`.

#### Limits

The queues and stacks of a pass grow as needed. This holds for keys, commands, timers, pointer positions, hit
boxes, widget records, clips, tabs and canvases. Their upper limits exist only to stop runaway memory.

Windows, popups and menus can be nested only to a fixed depth. When such a limit holds something back, a
`UIWARN` names it once. Test scripts check this with `expect_warn`.

The event ring of the platform holds 256 events. A larger burst, for example from synthetic keys or a flooding
client, waits behind it in order, up to 65536 events. `plat::evq_dropped()` counts what is lost beyond that.

## 7. Dialogs, windows, title bar, files

This chapter is about everything around the main content of your app. Your app asks a question, opens a second
window or the system's file dialog, sends a notification, or takes files that the user drops on it. All of it
works from the same `frame` function as the rest of the interface.

| You want to | Read |
|---|---|
| ask something, or warn before closing | [Ask the user with a dialog](#ask-the-user-with-a-dialog) |
| show a message or a status bar | [Show messages and a status bar](#show-messages-and-a-status-bar) |
| let the user undo changes | [Undo and redo](#undo-and-redo) |
| open a tool window or a second app window | [Open more windows](#open-more-windows) |
| allow only one running copy of the app | [Run the app only once](#run-the-app-only-once) |
| send notifications | [Notifications and the notification area](#notifications-and-the-notification-area) |
| draw your own title bar | [Title bar](#title-bar) |
| let the user choose a file | [Open a file dialog](#open-a-file-dialog) |
| drag things inside the app or to other programs | [Drag and drop](#drag-and-drop) |

### Ask the user with a dialog

A content dialog lies on top of your window and dims it. The user must answer before going on. This one asks
whether to save:

```rust
// state: dlg_open: Shared<i32> (Shared::new(0)); open it with self.dlg_open.set(1)
let dlg = self.dlg_open.clone();
if ui.dialog_begin(ID_DLG, "Änderungen speichern?", &dlg) {
    ui.text(TS_BODY | TX_WRAP, "Möchten Sie die Änderungen speichern?");
    match ui.dialog_buttons(Some("Speichern"), Some("Nicht speichern"), Some("Abbrechen")) {
        DLG_PRIMARY => ui.cmd_run(CMD_SAVE, 0), // do the work in App::command
        DLG_SECONDARY => ui.quit(),
        _ => {}                                 // DLG_NONE, DLG_CLOSE
    }
}
ui.dialog_end(); // always
```

The dialog is open while `dlg_open` is not 0. The type is `Shared<i32>`, because the library writes to it too:
Esc and every button set it back to 0.

When the question came up because the user closes the window, `CMD_SAVE` also has to end the app: call `ui.quit()` once
saving has worked. If it fails, the window stays open.

`dialog_buttons` takes up to three labels, `None` leaves a button out:

| Button | Result |
|---|---|
| first, the main action | `DLG_PRIMARY` |
| second | `DLG_SECONDARY` |
| third, closes the dialog | `DLG_CLOSE` |
| none pressed yet | `DLG_NONE` |

> **Note:** Emit dialogs and windows at the end of `frame`, so that they lie on top of everything else.

`ui.modal_active()` tells whether a dialog is open. Ask it before you handle shortcuts of your own.

#### Ask before closing with unsaved changes

When the user closes the window, your app gets the command `UIC_CLOSE`. Return `true` to keep the window open,
and show your dialog:

```rust
UIC_CLOSE => {
    if !self.modified {
        return false; // not handled: the window closes
    }
    self.dlg_open.set(1); // ask first; true keeps the window open
}
```

Call `ui.quit()` when the user has decided.

### Show messages and a status bar

An info bar is a coloured strip with a message. It does not interrupt the user:

```rust
if self.saved && ui.infobar(ID_INFO, IB_SUCCESS, "Gespeichert", "Die Datei wurde gespeichert.") & EV_ACT != 0 {
    self.saved = false; // its close button was clicked
}
```

The second argument sets the kind: `IB_INFO`, `IB_SUCCESS`, `IB_WARNING` or `IB_ERROR`.

A status bar stands at the end of the main box. Put texts and separators between its two calls:

```rust
ui.statusbar_begin();
ui.text(TS_CAPTION, "Zeile 12");
ui.separator();
ui.text(TS_CAPTION, "UTF-8");
ui.statusbar_end();
```

### Undo and redo

`ui::History<S>` records the changes to your app's own state `S`. For a small state that can be cloned, a
`Snapshot` of the value before and after is enough:

```rust
let edit = Snapshot::new("Farbe", before, after).merging(KEY_COLOR); // one step for a whole drag
self.history.apply(&mut self.state, Box::new(edit));

match ui.undo_keys() {
    Some(true) => { self.history.undo(&mut self.state); }
    Some(false) => { self.history.redo(&mut self.state); }
    None => {}
}
```

`ui.undo_keys()` gives `Some(true)` for Ctrl+Z and `Some(false)` for Ctrl+Y or Ctrl+Shift+Z. While a text field
has the keyboard it gives `None`, because a text field has its own undo.

| Function | Meaning |
|---|---|
| `h.apply(&mut state, edit)` | makes a change and records it |
| `h.undo(&mut state)`, `h.redo(..)` | one step back or forward |
| `undo_label()` | the name of the step, for a menu entry such as "Rückgängig: …" |
| `undo_value()`, `redo_value()` | the step as data (`Edit::value`), so that you see what kind of change it is before it runs |
| `group_begin`, `group_end` | makes several changes one step |
| `mark_saved()`, `dirty()` | remembers the saved state, and tells whether the current one differs from it |
| `mark_unsaved()` | counts the state as unsaved, for a recovered copy |

For a large state, write an `Edit` of your own. It has `apply`, `revert` and `label`. An optional `merge` makes
several changes one step. With snapshots `.merging(key)` does this: steps with the same key become one.

### Open more windows

A second window is a real window of the system. The same `frame` builds it, and it has its own interface state.
This is a small tool window with a slider:

```rust
// state: win_open: Shared<i32>, win_rect: Shared<WinRect> (WinRect::new(0, 0, 260, 0, 0))
let (wo, wr) = (self.win_open.clone(), self.win_rect.clone());
if ui.window_begin(ID_WIN, "Werkzeuge", Some(&wo), WF_TOOL | WF_AUTOHEIGHT, Some(&wr)) {
    ui.box_begin(0, BOX_V | PAD_12, 8);
    ui.slider(ID_WIN_SIZE, &mut self.size, &RG_SIZE);
    ui.box_end();
}
ui.window_end(); // always
```

| Argument | Meaning |
|---|---|
| id | the window's id |
| title | the text in its title bar |
| open | not 0 while the window is open. Closing the window sets it to 0. |
| flags | the kind of window, see below |
| rect | place and size in DIP, pixels that do not depend on the display scale. The library writes back what the user changes. |

| Flag | Meaning |
|---|---|
| `WF_TOOL` | a tool window |
| `WF_DIALOG` | a dialog window. `dialog_buttons` then makes its footer. |
| `WF_MODAL` | with `WF_DIALOG`: the user must answer it first |
| `WF_RESIZABLE` | the user can change the size |
| `WF_NOCLOSE` | no close button |
| `WF_AUTOHEIGHT` | as high as its content |
| `WF_APP` | an independent window, see [Open an independent app window](#open-an-independent-app-window) |

There are a few more flags, [API.md](API.md) lists every `WF_*`. These functions control an open window:

| Function | Use |
|---|---|
| `window_place` | moves it and changes its size |
| `window_state` | tells whether it is open, visible, active or minimized |
| `window_activate` | gives it the keyboard |
| `window_destroy` | frees its state and its buffers |

#### Open an independent app window

`WF_APP` is for a second main window, such as the private window of a browser. It has its own taskbar button.
Unlike other windows it is not minimized, hidden or kept above the main window together with it. The library
draws no title bar for it, so your app draws one, as in the main window:

```rust
let (open, rect) = (self.private_open.clone(), self.private_rect.clone());
if ui.window_begin(ID_PRIVATE, "Privates Fenster", Some(&open), WF_APP | WF_RESIZABLE, Some(&rect)) {
    ui.titlebar_begin("Privates Fenster", IC_PRIVATE);
    self.tabs(ui);                  // the title bar's own widgets
    ui.titlebar_end();              // minimize, maximize, close of this window
    self.page(ui);
}
ui.window_end();
```

Give it a `WinRect` with its size. Closing the main window still ends the app.

To test it, `apps/viewtest` has the script `tests/appwin.uis`, and `viewtest --app-window` opens the window at
the start. Real windows on X11 and Wayland are checked by this command, with `x11` or `wayland` at the end:

```sh
python tools/x11check.py appwin --backend x11
```

#### Differences between the platforms

| System | Tool and dialog windows | `WF_APP` |
|---|---|---|
| Windows | windows that belong to the main window | a top-level window with its own taskbar button |
| X11 | windows that belong to the main window | a top-level window of type normal, without `WM_TRANSIENT_FOR`. The window manager places it. |
| Wayland | tool windows are child windows, see below. Dialogs are centred by the compositor. | an `xdg_toplevel` without a parent. Wayland does not tell its position. |
| macOS | windows that belong to the main window | for now a window that belongs to the main one, without its own taskbar button. The same code works. |

On Wayland a program cannot place its own top-level windows. GNOME, KDE and WSLg centre a window on its owner.
That is why a tool window (`WF_TOOL` without `WF_DIALOG`) is a child window there, a subsurface of its owner
(`plat::WST_CHILD`):

* It stands where the `WinRect` says and stays inside the owner.
* It is moved, minimized and stacked together with the owner. The library moves and resizes it itself.
* It gets the keyboard only after a click on a text box or through `window_activate`, as on Windows.

`jfgui_WL_TOOLWIN=toplevel` keeps separate top-level windows instead.

### Run the app only once

With the flag `AF_SINGLE_INSTANCE` in the `AppDesc`, a second start does not open a second copy. It hands its
working folder and its command line to the running app and ends. The window of the running app comes to the
front, and `App::command(UIC_OPEN, count)` arrives:

```rust
UIC_OPEN => {
    for r in ui.open_take() {          // plat::instance::Request { cwd, args }
        for path in r.paths() {        // the arguments that are no options, absolute
            self.open(ui, &path);
        }
    }
}
```

The first start still reads its own `plat::args()`. The files count as chosen by the user (`fs.user` in
[PERMISSIONS.md](../../../docs/PERMISSIONS.md)). File types and URL schemes that open your app are listed in `PACKAGE`, see
[PACKAGING.md](../../../docs/PACKAGING.md).

There is one running copy per user and app. The two talk through a pipe on Windows and an abstract socket on
Linux (`plat::instance`). This holds only for real windows, not for `--shot` and `--script`.

### Notifications and the notification area

`apps/traydemo` shows everything of this section.

#### Send a notification

```rust
let id = ui.notify("Sicherung", "Alle Dateien sind gesichert.", None); // title, text, icon
```

`notify` returns the id of the notification. What happens to it arrives as a command:

| Command | Meaning |
|---|---|
| `UIC_NOTE` | the user clicked it. The argument is the id. |
| `UIC_NOTE_GONE` | it went away without a click |

`ui.bring_to_front()` restores the window, for example after a click.

#### Show a symbol in the notification area

`ui.tray_set(icon, tooltip, &MENU)` shows a symbol there. `None` as the icon takes the program's own. The menu
consists of `Mi` rows of the command table, see [chapter 6](#6-commands-menus-accelerators-popups).

| Command | Meaning |
|---|---|
| `App::command(cmd, 0)` | the user chose a row of the menu |
| `UIC_TRAY` | the user clicked the symbol. The argument is `TRAY_ACTIVATE` or `TRAY_SECONDARY`. |

Call `tray_set` again after you changed a state with `cmd_state`.

#### Notifications on each platform

| System | How it is done |
|---|---|
| Windows | `Shell_NotifyIconW`. The notification is the balloon of the symbol, Windows 10 and 11 show it as a toast. |
| Linux | StatusNotifierItem with dbusmenu for the symbol, `org.freedesktop.Notifications` for notifications |
| Browser | notifications through the Notification API (`web/notify.js`), no symbol. A click brings the tab to the front. |
| Android | the NotificationManager with the channel "jfgui" (`android/GalleryNotify.java`), no symbol. A tap opens the activity. |

Where there is no symbol, `tray_set` returns `false`. Test runs without a window only print what they would
show.

The system asks the user for permission at the first notification:

| System | Permission |
|---|---|
| Browser | the page asks when the first notification comes, so send that one in answer to a click. If the user refuses, it goes away at once with `UIC_NOTE_GONE`, and later calls return 0. |
| Android | from API 33 on the app asks for `POST_NOTIFICATIONS`. The manifest must list it. |

The `PERMISSIONS` file of your app has no rule for notifications on any platform. Only the system's permission
counts.

An installed app on Windows runs under its own AppUserModelID, see [chapter
21](#21-desktop-integration-keeping-awake-autostart-taskbar-file-types-recent-files-monitors-global-shortcuts-the-screen).
Windows files its notifications under this id. For that it wants a start menu shortcut with the same id, which
the setup creates.

### Title bar

With the flag `AF_CUSTOM_TITLEBAR` in the `AppDesc` your app draws the title bar and can put its own widgets
into it. Make it the first row of the main box:

```rust
let t = String::from(ui.title()); // title() borrows ui
ui.titlebar_begin(&t, IC_BRUSH);
// optional widgets in the title bar (search box, buttons)
ui.titlebar_end();
```

You get the buttons for minimize, maximize and close, and the user can drag the window by the empty part. The
snap layouts of Windows work, and on Linux the edges resize the window. `ui.set_title(s)` changes the title.

#### Follow the desktop's settings on Linux

On Linux the title bars of the library follow the settings of the desktop, as GTK does. This holds for your own
title bar and for the one the library draws on Wayland when the system draws none. A change applies at once and
arrives as `UIC_SETTINGS` with `SET_OTHER`.

The settings come from GNOME (`org.gnome.desktop.wm.preferences`) through the settings portal. Without the
portal the library reads GTK's `gtk-decoration-layout` in `settings.ini`. Without any of these, on Windows and
on other desktops, the style decides.

`button-layout` says which buttons stand at the left and the right end:

| Example | Meaning |
|---|---|
| `"close,minimize,maximize:"` | all three at the left |
| `"appmenu:close"` | GNOME's default: only the close button, at the right |

Names other than close, minimize and maximize are skipped. A right-to-left layout mirrors the whole bar.
Secondary windows with the library's frame put their close button on the side where the layout has it.

Three more settings say what a click on the empty part does. A press of the left button always moves the window.

| Setting | Default |
|---|---|
| `action-double-click-titlebar` | `toggle-maximize` |
| `action-middle-click-titlebar` | `none` |
| `action-right-click-titlebar` | `menu`, the window menu of the window manager |

Two more values are `minimize` and `lower`. `lower` puts the window behind the others. It works on X11 only,
because Wayland has no such request.

These variables override the settings, with the names GNOME uses:

| Variable | Overrides |
|---|---|
| `jfgui_BUTTON_LAYOUT=close,minimize,maximize:` | the buttons |
| `jfgui_TITLEBAR_DOUBLE_CLICK` | the double click |
| `jfgui_TITLEBAR_MIDDLE_CLICK` | the middle click |
| `jfgui_TITLEBAR_RIGHT_CLICK` | the right click |

#### Edges that resize the window

A window without a frame of the system has a narrow band along its edges that resizes it. The band is about 5
DIP wide (`SM_GRIP`), its corners have the size `SM_GRIP_CORNER`. It lies inside the window, below the caption
buttons. Where both meet, the buttons win: their top row and the corner of the close button click the button.

The band is off while the window is maximized or in full screen, and on the edges where a tiled window touches
others. GTK puts its band outside the visible frame, into the shadow. The windows of the library have no such
margin.

A test script switches the title bar on with `system env jfgui_CSD 1`. It then presses at the edges and checks
the result:

```uis
expect wm resize ne
expect wm close
```

A run without a window only records what it would ask the window manager for.

### Open a file dialog

`filedlg` lets the user choose a file or a folder. Call it in every frame, like any dialog:

```rust
static EXTS: [&str; 2] = ["png=PNG-Bild", "jpg;jpeg=JPEG-Bild"];
const ID_FILEDLG: u32 = 0x0010_0000; // .. + 0x3FFF

// in frame:
let open = self.fd_open.clone();
if ui.filedlg(ID_FILEDLG, self.fd_mode, &open, &mut self.path, 1040, &EXTS) & EV_ACT != 0 {
    ui.cmd_run(CMD_FILE_DONE, self.fd_mode); // load / save in App::command
}
// CMD_OPEN in App::command: self.fd_mode = FD_OPEN; self.fd_open.set(1);
```

It returns `EV_ACT` when the user has chosen. `path` then holds an absolute path with `/` between the folders,
which Windows accepts too.

| Argument | Meaning |
|---|---|
| `id` | the first id. The ids `id .. id + 0x3FFF` belong to the dialog. |
| `flags` | what to choose, see the next table |
| `&open` | 1 opens the dialog |
| `&mut path` | the file or folder to start with, then the chosen path |
| `cap` | the space for the path: at most `cap - 1` bytes |
| `exts` | the file types, each with its extensions and a name |

| Flag | Meaning |
|---|---|
| `FD_OPEN` | open a file |
| `FD_SAVE` | choose a name to save under |
| `FD_FOLDER` | choose a folder |
| `FD_MULTI` | with `FD_OPEN`: several files at once |
| `FD_BUILTIN` | always the library's own dialog |
| `i << FD_EXT_SHIFT` | selects file type `i` of `exts` at the start |

> **Tip:** Hand chosen files to `ui.recent_add`. Then they stay reachable after a restart, also in a Flatpak, on
> Android and in the browser, where access depends on the user's choice.

#### Choose several files

With `FD_MULTI` the user can choose several files, for an upload field, say. `path` gets the first one,
`ui.filedlg_paths()` returns all of them in the order of the dialog:

```rust
if ui.filedlg(ID_FILEDLG, FD_OPEN | FD_MULTI, &open, &mut self.path, 4096, &EXTS) & EV_ACT != 0 {
    for p in ui.filedlg_paths() { self.upload.push(p); }
}
```

After a dialog without `FD_MULTI` the list holds the one file, after `FD_FOLDER` the folder. Every chosen file
counts as the user's (`fs.user`).

| Dialog | How several files are chosen |
|---|---|
| Windows | with Ctrl and Shift, as in Explorer |
| Linux, portal | the portal's option `multiple` |
| the library's own | Ctrl+click, Shift+click or Shift+arrows. Marked rows show a check mark. |
| macOS, iOS, Android, browser | one file for now. `filedlg_paths()` holds that one. |

In the library's own dialog the name box shows the choice as `"a.txt" "c.txt"`. The user can also type such
quoted names. Each must be an existing file of the shown folder or an absolute path. `plat::file_dialog_paths()`
is the same list on the side of the platform.

#### Use the library's own dialog

By default the user sees the dialog of the system. With `FD_BUILTIN` your app always shows JFLib's own dialog.
It looks and behaves the same on every system and in every style. This suits the "Save as" of a browser, or a
dialog that your tests operate in real windows:

```rust
let flags = FD_SAVE | FD_BUILTIN | 1 << FD_EXT_SHIFT; // the own dialog, the second type selected
if ui.filedlg(ID_FILEDLG, flags, &open, &mut self.path, 1040, &EXTS) & EV_ACT != 0 {
    // save to self.path
}
```

The other flags keep their meaning. The dialog lists what the file functions of `plat` see:

| System | What it lists |
|---|---|
| Windows, Linux, macOS | the file system |
| Browser, Android | the app's own folders, not the user's documents outside them |

The library's own dialog also appears when the system has none, in test runs without a window, and with
`jfgui_FILEDLG=builtin`. That variable switches every dialog of a run. An example is
`apps/viewtest/tests/builtin.uis`.

#### File dialogs on each platform

| System | What `filedlg` shows |
|---|---|
| Windows | the Explorer dialog. `FD_FOLDER` uses the library's own dialog, with folders only. The selected folder is the answer, else the one shown. |
| Linux | the file chooser of the desktop, through xdg-desktop-portal |
| Android | the picker of the system (Storage Access Framework) |
| Chromium browsers | the system's pickers for `FD_OPEN` and `FD_SAVE`, through the File System Access API |
| Firefox, Safari | the library's own dialog over the browser's virtual files |

On Android and in Chromium the answer comes a few frames later, and nothing is drawn in the meantime. Keep
calling `filedlg` in every frame as usual. The paths look different there:

| System | `path` after the choice |
|---|---|
| Android | a `content://` name. The usual file functions read and write it, also after a restart. Show the user `plat::display_name(&path)` instead of the name. |
| Chromium | `/handles/ID/NAME`, the user's own file. An opened file is already read in. `write_file` writes it back. |

In Chromium `plat::web::persist` confirms that the file was written, and `plat::web::reopen` reads it again
after the page was reloaded. [VFS.md](../../../docs/VFS.md) explains both systems in the sections "Android" and "The browser".

### Drag and drop

The user can drag a widget of your app onto another one, drag content to other programs, and drop files or text
from them on your window. You need two calls: `drag_source` makes a widget draggable, `drop_target` lets a
widget take a drop.

The code is in [`ui/dnd.rs`](../../../lib/ui/dnd.rs) and [`plat/dnd.rs`](../../../lib/plat/dnd.rs). `apps/dndtest` is an app
that uses all of it.

#### Make a widget draggable

Call `drag_source` after the widget, with the events the widget returned. When the drag starts, say what it
carries:

```rust
const DT_ROW: u32 = DT_USER0; // the app's own kind
// a source: after the widget, with the widget's EV_*
let ev = ui.button(ID_ITEM + i, &name);
match ui.drag_source(ID_ITEM + i, ev) {
    DS_START => {
        let mut d = DragData::of_app(DT_ROW, &i.to_le_bytes());
        d.text = Some(name.clone()); // other programs (and text targets) take the text
        d.effects = DE_MOVE | DE_COPY;
        ui.drag_set(d);              // in the same pass, else nothing is dragged
    }
    DS_END if ui.drag_effect() == DE_MOVE => {
        // it was moved: remove it here
    }
    _ => {}
}
```

| Result of `drag_source` | Meaning |
|---|---|
| `DS_START` | the drag starts now. Call `ui.drag_set(d)` in the same pass. |
| `DS_ACTIVE` | the drag is under way |
| `DS_END` | it ended, reported once. `ui.drag_effect()` tells how, 0 means it was cancelled or refused. |

#### Accept a drop

Call `drop_target` directly after the widget or after `box_begin`. It uses the place of the last widget,
`last_rect`:

```rust
ui.box_begin(ID_BASKET, BOX_V | BOX_CARD | PAD_8, 6);
if ui.drop_target(ID_BASKET, DT_ROW | DT_TEXT) == DS_DROP {
    let d = ui.drop_data();   // and ui.drop_effect(), ui.drop_pos()
    self.pending = Some(d.clone()); // apply after the widgets were drawn, then ui.repass()
}
ui.box_end();
```

The second argument names the kinds of content this target takes.

| Result of `drop_target` | Meaning |
|---|---|
| `DS_HOVER` | a matching drag is over the widget |
| `DS_DROP` | something was dropped, reported once, in the first pass after the drop |

> **Note:** A drop changes what this pass has already drawn. Remember it, apply it at the end of `frame`, and
> call `ui.repass()`.

#### What a drag carries

A `DragData` can hold the same content in several forms, and each target takes the form it understands:

| Field | Content | Kind |
|---|---|---|
| `files` | paths of files and folders | `DT_FILES` |
| `text` | plain text | `DT_TEXT` |
| `urls` | URLs that are not local files | `DT_URL` |
| `html` | HTML | `DT_HTML` |
| `image` | a PNG file | `DT_IMAGE` |
| `bmp` | the same image as BMP | |
| `app`, `bytes` | content only your app knows, and its bytes | your own bit, `DT_USER0 << k` |
| `label` | the text next to the mouse pointer | |
| `effects` | what the source allows | |

Paths should be absolute. For a file that you write only for the drag, use `plat::temp_dir()`.

An effect says what happens to the content:

| Effect | Meaning |
|---|---|
| `DE_COPY` | the target gets a copy |
| `DE_MOVE` | the content moves to the target, the source removes it |
| `DE_LINK` | the target only refers to it |

#### What the user sees inside the app

A label follows the mouse pointer. It looks like a tooltip of the style. The target under it is highlighted, by
default with a frame in the accent colour (`StyleBasic::drop_highlight`). When targets lie inside each other,
the innermost matching one on the topmost layer gets the drop.

| Key | Effect |
|---|---|
| none | moves, when the source allows it |
| Ctrl | copies |
| Shift | moves |
| Ctrl+Shift | links |
| Esc | cancels |

In a mirrored window (right to left) targets and positions stay logical, as in every pointer event.

#### Drag to other programs

When the pointer leaves the window with content that other programs know, the system takes the drag over by
itself. `ui.drag_out(data)` starts such a drag at once, while the left button is held.

| System | How it is done |
|---|---|
| Windows | `DoDragDrop` with an `IDataObject` in the formats CF_UNICODETEXT, CF_HDROP, HTML Format, UniformResourceLocator, PNG and CF_DIBV5 |
| X11 | an XDND source |
| Wayland | `wl_data_device.start_drag` |

When the user brings such a drag back to your app, it arrives with your own kind and its bytes again.

#### Take drops from other programs

Every window takes drops, through `IDropTarget` on Windows, XDND 5 on X11 and `wl_data_device` on Wayland. The
system asks the targets of the last pass directly and gives their answer to the source.

* While such a drag is over the window, the matching targets report `DS_HOVER`. `ui.drag_over()` returns its
  kinds and its position.
* A drop goes to the target at that point.
* Outside every target `ui.drop_accept(types)` decides what the window takes. The default is `DT_FILES`. Such a
  drop arrives as the command `UIC_DROP`, with `drop_list()` and `drop_data()`.

Files are never moved, because their source would delete them. Shift gives a copy too. Your app may read and
write dropped files (`fs.user`).

#### Choose the effect for each target

A target takes every effect by default. `ui.drop_effect_set(effects)` right after `drop_target` limits it for
this pass, with any of `DE_COPY | DE_MOVE | DE_LINK`. With `0` the target refuses the drag. There is no drop and
no highlight then, and the pointer shows "no".

A canvas that takes drops only in some places decides for the point under the pointer. The drop zones of a web
page with their `dropEffect` are such a case. Set the effect in every pass while `DS_HOVER` holds:

```rust
if ui.drop_target(ID_PAGE, DT_FILES | DT_URL | DT_TEXT) == DS_HOVER {
    let (kinds, x, y) = ui.drag_over_px();
    ui.drop_effect_set(self.page_effect_at(kinds, x, y)); // e.g. DE_COPY, or 0: not here
}
```

The system tells the source one of these effects, so the pointer shows it. The modifier keys choose. Without
them the order is copy, move, link. The answer follows the passes, so it is one pass late while the drag moves.
Drags of your own app inside the window choose from the same effects.

| System | How the source learns the effect |
|---|---|
| Windows | the effect of `IDropTarget::DragOver` |
| X11 | the action of XdndStatus |
| Wayland | `wl_data_offer.set_actions` |
| macOS | the drag operation |

A drop keeps the effect that the system chose, when the target takes it. This can fail for a drop from a test
script, or one that was faster than the pass. It then gets the first of the target's effects that the source
allows, in the order copy, move, link. With none in common the drop is refused. There is no `DS_DROP` and no
`UIC_DROP`, and the source hears "not taken".

`ui.drop_effect()` is always an effect that the source allows.

#### Find out what the source allows

`ui.drag_allowed()` returns the `DE_*` effects that the source of a drag offers. A web page needs them, for
example, to map its `effectAllowed` and `dropEffect`. It chooses one of them for `drop_effect_set` and passes it
on with the drop.

| When | `drag_allowed()` returns |
|---|---|
| while a drag is over the window | the effects of this drag |
| in the passes that a drop starts | the effects of the drop, from its `E_DROP` to the end of these passes (`DS_DROP`, `UIC_DROP`) |
| after `ui.drop_defer()`, until the answer went | the effects of the drop, in every window over which no drag is. The answer goes with `drop_finish`, at the time limit or with a newer drop. |
| otherwise | 0 |

The values are forgotten when the drag leaves the window or ends. A drop carries its own, in code
`plat::drop_allowed()`:

| Source | While it hovers | With the drop |
|---|---|---|
| Windows | the effects of its `DoDragDrop` | those of `IDropTarget::Drop` |
| X11 | its `XdndActionList` and the action it asks for. Without a list: all. | the list with the action of the last `XdndPosition` |
| Wayland | its `source_actions`: copy and move, there is no link | the `source_actions` of the offer |
| macOS | the operation mask of the drag. AppKit narrows it by the modifier keys. | the mask of `performDragOperation:` |
| Browser, Android | not said: `DE_ALL` | those of the hover before it, else `DE_ALL` |
| your own app | `DragData::allowed()` | the same |

> **Note:** 0 as the effects of a source means "not said", and every effect is allowed then (`DE_ALL`).

This holds for `DragData::effects` in `drag_set` and `drag_out`, for the hover and the drop of other programs,
and for `allowed` in `plat::drag_query` and `plat::drag_decide`. Without a limit:

* a plain drag inside the app moves, and Ctrl+Shift links
* a target that only links takes the drag
* a drag to another program offers linking too

A source that names effects limits its drag to them, such as `d.effects = DE_MOVE | DE_COPY` above. Files are
never moved, whatever the source says. Up to version 0.2.2 a 0 meant copy and move, except in `drag_allowed()` and
in the effects of a drop.

#### Answer a drop later

Normally the source learns the effect right after the passes of the drop. Some targets know only later whether
they took it. The drop handler of a web page in another process is an example. Then call `ui.drop_defer()` in
the pass of the drop, and `ui.drop_finish(effect)` when you know:

```rust
match ui.drop_target(ID_PAGE, DT_FILES | DT_URL | DT_TEXT) {
    DS_DROP => {
        let deferred = ui.drop_defer();          // the page decides later
        self.engine.drop(ui.drop_data().clone(), deferred);
    }
    _ => {}
}
// later, when the engine says DropDone { taken, effect }:
ui.drop_finish(if taken { effect } else { 0 });
```

`drop_defer()` also works in the command `UIC_DROP`. It returns `false` where the answer went out at the drop
already. `drop_finish` does nothing then.

| Case | What the source hears |
|---|---|
| `drop_finish` with an effect | the drop was taken with this effect. If the source does not allow it, it becomes the first one it allows. |
| `drop_finish(0)` | the drop was not taken |
| no answer within `DROP_DEFER_MS`, 3 s | the effect the drop was delivered with, and your app gets a `UIWARN` |
| the next drop comes first, or the app ends | the same |

Not every system can wait. This is what the source sees:

| Platform | `drop_defer` waits | Taken | Not taken |
|---|---|---|---|
| X11 | always | `XdndFinished` accepted, with the action of the effect | `XdndFinished` not accepted, no action. Sources older than XDND 5 see only that it ended. |
| Wayland | always | `wl_data_offer.finish`, so `dnd_finished` with the action agreed before the drop. It cannot change afterwards. | the offer is destroyed without `finish`. The protocol has no other answer after a drop. Weston then sends the source `cancelled`. |
| Windows, source in async mode | when its data object offers `IDataObjectAsyncCapability` | `EndOperation(S_OK, effect)` | `EndOperation(E_ABORT, DROPEFFECT_NONE)` |
| Windows, other sources | never, `IDropTarget::Drop` answers at once | the effect at the drop | the same, the source learns nothing more |
| macOS | never, `performDragOperation:` answers at once | the effect at the drop | the same |
| Browser, files | never, the page's `drop` event answers at once | the effect at the drop | the same |
| your own app, on every platform and without a window | always | `DS_ACTIVE` until the answer. Then `DS_END`, `drag_effect()` with the effect, and `UIC_DRAG_END`. | `DS_END`, `drag_effect()` is 0 |

A drag inside your own app ends the same way. Its source gets `DS_END` and `UIC_DRAG_END` with the effect the
drop was delivered with. They come in passes right after the pass with `DS_DROP`, still before the frame is
drawn. With `drop_defer` they come after `drop_finish`, with its effect.

While the answer waits, `dragging()` is false. A new drag of your app or a newer drop overtakes the waiting one,
which is then answered as it was delivered. `apps/dndtest/tests/own_later.uis` tests this.

#### Get exact positions

| Function | Unit |
|---|---|
| `drop_pos()`, `drag_over()` | DIP of the window, rounded |
| `drop_pos_px()`, `drag_over_px()` | pixels of the window, like `last_rect` |

At a display scale of 150 % three pixels share two DIP. A canvas that draws in the resolution of the display
needs the exact pixels. `(x - inp.rect[0], y - inp.rect[1])` is then the pixel inside the canvas. The `x` and
`y` of `UiInput` are pixels too.

#### Test drag and drop

Test scripts play all roles. [Chapter 12](#12-testing-always-verify) explains how to write them.

| Command | What it does |
|---|---|
| `drag S1 S2` | drags one widget onto another |
| `down`, `move`, `key esc`, `up` | the same in single steps |
| `dragover`, `dragleave` | a drag of another program comes and goes |
| `dragover X Y text copy link` | also names the effects the source allows |
| `drop X Y text "s" html "s" url U image F files F...` | another program drops something |
| `drop ... allows copy link` | the effects given with the drop itself, as `Drop` does on Windows. Without it those of the `dragover` before count, else all. |
| `drop ... sync` | a platform that answers at the drop |

These commands check the result:

| Command | What it checks |
|---|---|
| `dragover expect copy\|move\|link\|none [ctrl] [shift]` | what the system would answer to the drag that hovers, from `drop_effect_set` |
| `drop expect copy\|move\|link\|none\|pending` | the answer the source of the last drop got |
| `dragout expect ...` | the content of a drag that left the window. Without a window the system takes no part. |
| `dragout end move` | ends that drag |

`apps/dndtest` has examples, `tests/later.uis` tests the answer after the drop. Two tools check the parts of the
system:

| Tool | What it checks |
|---|---|
| `plattest --test dnd` | the shared part and the OLE objects of Windows without a user, also the later answer with a data object in async mode |
| `tools/platshared/dnd_x11.py` | XDND in both directions under WSLg, also `XdndActionList` and `XdndFinished` after `drop_finish`. With `--app` it uses the real window of dndtest. |

Some things can only be tested by hand. These are drags with a real mouse to and from Explorer, a browser or a
file manager, and everything on Wayland. A compositor gives a drag only to the program in which a real button
was pressed.

## 8. Files, settings, images

This chapter is about everything your app keeps or passes on: files, settings, pictures, PDF documents,
printed pages and its log. All of it works with the same calls on every system. The functions for files are in
the crate `plat`.

| You want to | Read |
|---|---|
| read, write, list or delete files | [Read and write files](#read-and-write-files) |
| ship files inside the program, find the app's own folders | [Use virtual paths](#use-virtual-paths) |
| limit what the app may touch | [Limit what the app may do](#limit-what-the-app-may-do) |
| keep settings and show a settings page | [Keep settings](#keep-settings) |
| open windows where they were last time | [Remember where the windows were](#remember-where-the-windows-were) |
| load and save pictures | [Load and save images](#load-and-save-images) |
| read, show or write PDF | [Work with PDF files](#work-with-pdf-files) |
| print | [Print](#print) |
| write a log | [Write a log](#write-a-log) |
| manage sources and notes of a text document | [Sources and notes in documents](#sources-and-notes-in-documents) |

### Read and write files

Reading and writing a whole file takes one call each:

```rust
if let Some(data) = plat::read_file(path) {      // the whole file as Vec<u8>
    plat::write_file(&copy, &data);              // true: written
}
```

For a file on disk `write_file` is atomic. It writes a temporary file and renames it, so a crash never leaves half a file
behind.

> **Note:** A document of another app on Android (`content://`) cannot be replaced by a rename, so it is written in place.
> Until the write ends, other apps may read a part of it. If the app crashes meanwhile, JFLib tries to
> complete the document when the app uses `content://` after its next start. For a mount of your own, its provider decides.

#### The file functions

| Function | What it does |
|---|---|
| `read_file(path)` | returns the content, or `None` |
| `write_file(path, data)` | replaces the file, returns `true` when it worked |
| `file_exists(path)` | 0 missing, 1 file, 2 folder |
| `file_exists_checked(path)` | tells a missing path (`Some(0)`) from an access error (`None`). Linux also rejects special files. A mount that is no folder on disk answers `Some(0)` for both. |
| `mkdir(path)` | creates a folder and its missing parents |
| `delete(path)` | deletes a file or an empty folder for good |
| `rename(old, new)` | renames or moves |
| `dir_list(path, &mut \|name, is_dir, size\| ...)` | calls your closure for every entry of a folder |
| `trash(path)` | moves a file or folder into the trash |
| `display_name(path)` | the name to show the user. A `content://` document has a display name of its own. |
| `plat::File` | reads and writes at any position of a file |

#### Delete with a way back

`plat::trash` moves the item into the recycle bin (Windows) or the freedesktop trash (Linux). When it returns
`false`, the item is still in its place. Offer `delete` then only after asking the user.

#### Find folders

`plat::user_dir(plat::DIR_DOCUMENTS)` finds the user's documents where they really are. The other constants are
`DIR_DESKTOP`, `DIR_DOWNLOADS`, `DIR_PICTURES`, `DIR_MUSIC` and `DIR_VIDEOS`. On Windows these are the Known
Folders, also when they were moved to OneDrive. On Linux they are the XDG user dirs, so `~/Dokumente` on a German
system.

| Function | Folder |
|---|---|
| `config_dir()` | base folder of settings |
| `temp_dir()` | temporary files |
| `log_dir()` | base folder of logs |
| `cwd()` | the current folder |

On Android the app's folders are real files of its internal storage and survive restarts. See
[VFS.md](../../../docs/VFS.md), "Android".

#### Command line, environment and time

| Function | Returns |
|---|---|
| `args()` | all arguments of the command line |
| `arg_value("--open")` | the argument after `--open` |
| `env(name)` | an environment variable |
| `time_us()` | a clock in microseconds |
| `date()` | date and time |

#### Lock a file against other processes

When several processes change the same file, take a lock first. `FileLock::acquire` does not wait:

```rust
let Some(lock) = plat::FileLock::acquire(&lock_path) else {
    return;                     // another process holds it, or an error
};
// read, compare and write the real file here
drop(lock);
```

The lock is a file of its own beside the real one. Keep the guard until the whole transaction is done.

> **Warning:** Leave the lock file on disk. If you delete it, another process can lock a different file under the
> same name.

### Use virtual paths

Every file function also takes a path of the form `scheme://path`. That way you need no code to find folders:

```rust
let logo = plat::read_file("app://images/logo.png");
let ini = base::Ini::load("config://settings.ini");
plat::write_file("documents://MeinWerkzeug/Bericht.txt", text.as_bytes());
if !plat::trash("documents://MeinWerkzeug/alt.txt") { /* still there: ask before delete */ }
```

| Scheme | What it holds |
|---|---|
| `app://` | the files of `apps/NAME/assets`, built into the program |
| `config://`, `data://`, `cache://`, `logs://` | the app's own folders |
| `mem://` | files in memory |
| `desktop://`, `documents://`, `downloads://` | folders of the user |
| `pictures://`, `music://`, `videos://` | more folders of the user |

With a permission manifest, the user's folders open only as far as its rules allow. You can also mount folders,
overlays, sub-folders and ZIP archives under a scheme of your own. [VFS.md](../../../docs/VFS.md) has the details.

### Limit what the app may do

A file `apps/NAME/PERMISSIONS` lists what the app may touch. Without this file everything is allowed. With it,
everything that is not listed is refused. Only the app's own folders always stay open.

```text
fs.write $CONFIG/MeinWerkzeug/**
fs.write $DOCUMENTS/MeinWerkzeug/**
fs.user
url https
net.connect api.example.com:443
ask fs.read $PICTURES/** "Bilder einfügen"   # asked at the first access
agent.confirm document.save                  # an agent needs the user's OK
```

The rules cover files below patterns, the user's own files, programs, URL schemes, plugins, printing, the secret
store, network hosts and ports. The build checks the file, `ui::main!` installs it, and `plat` enforces it.
A refused path behaves like a missing one, and stderr shows `PERMDENY ...`. [PERMISSIONS.md](../../../docs/PERMISSIONS.md)
has the syntax and the limits.

#### Ask the user at the first access

Put `ask` in front of a rule. The library then shows a dialog at the first access, with the answers "Einmal
erlauben", "Immer erlauben", "Ablehnen" and "Nie erlauben". One answer covers the whole line.

On the UI thread the access is refused while the question is open. When the user has answered, the app gets the
command `UIC_PERMISSION`. Argument 1 means allowed, so try again:

```rust
fn command(&mut self, ui: &mut Ui, id: u32, arg: u32) -> bool {
    if id == UIC_PERMISSION && arg == 1 && self.pending_import {
        self.import(ui); // the user allowed it: the same access again
        return true;
    }
    false // not handled: a close request (UIC_CLOSE) closes the window
}
```

A worker thread waits for the answer instead. After 60 s without one the access is refused. Runs without a window
never ask; a test script answers with `perm answer ...`.

> **Tip:** Put `ui.permissions_page(ui.id("perms"))` into your settings. It lists the answers, each with a
> reset.

#### Plugins and agents

Native plugins bring their own `<name>.permissions`. What `plat` does for a plugin needs the plugin's rights and
the app's (`plat::policy::on_behalf`).

An agent that controls the app can be limited too:

| In the manifest | In the code | The agent gets back |
|---|---|---|
| `agent.confirm` | `ActionSpec::confirm()` | `confirmation_required`, while the user has not answered |
| `agent.deny` | `local_only()` | `forbidden` |

#### Let the operating system enforce it

A line `sandbox` in the manifest makes the operating system enforce the rules too. This protects against a bug or
native code that bypasses `plat`. It starts before the app's own code. With `sandbox strict` the app does not even
start when the system cannot enforce the rules. Apps without the line are unchanged.

| System | How |
|---|---|
| Linux | Landlock and seccomp |
| Windows | process mitigation policies |

Two limits to know:

* An app with `sandbox` but without a `process` rule cannot `spawn_self`.
* Files the user picks at run time need a Flatpak's documents portal, or an `fs.*` rule on the folder.

[PERMISSIONS.md](../../../docs/PERMISSIONS.md), "OS sandbox", lists what each platform enforces.

### Keep settings

There are two ways. `base::Ini` reads and writes single values. `base::settings` adds types, limits, a format
version and a finished settings page.

> **Warning:** Passwords, tokens and keys never go into settings files. `plat::secret` keeps them in the system's
> store, see [chapter 20](#20-secrets-passwords-tokens-keys).

#### Read and write single values

`base::Ini` handles files with `[section]` and `key=value` lines. Comments and unknown lines stay in the file.

```rust
let path = format!("{}/MeinWerkzeug/settings.ini", plat::config_dir().unwrap_or_default());
let mut ini = base::Ini::load(&path);       // a missing file is empty
let size = ini.get_int("view", "size", 10);
ini.set_int("view", "size", size + 1);
ini.save(&path);                            // atomic, creates the folder
```

Save settings in `App::command(UIC_EXIT)`, which is sent only after a real window ran. Never save them in test
runs.

#### Declare typed settings

Declare each key once with its type, default, limits and label. A `Schema` lists the keys and has a format
version:

```rust
use base::{Key, Schema, Settings};
const DARK: Key<bool> = Key::bool("view.dark", false).label("Dunkles Design");
const ZOOM: Key<i64> = Key::int("view.zoom", 100, 10, 800).label("Zoom (%)").step(10);
const UNIT: Key<usize> = Key::choice("view.unit", 0, &[("px", "Pixel"), ("cm", "Zentimeter")]).label("Einheit");
const NAME: Key<String> = Key::text("user.name", "", 64).label("Name").help("Steht in neuen Dokumenten.");
const LAST: Key<String> = Key::text("state.last", "", 260).hidden();   // not on the page
static SCHEMA: Schema = Schema::new(2, &[DARK.d, ZOOM.d, UNIT.d, NAME.d, LAST.d])
    .sections(&[("view", "Ansicht"), ("user", "Benutzer")])
    .migrate(migrate);
```

Then open the file, use the values and show the page:

```rust
let mut s = Settings::open("config://settings.ini", &SCHEMA);   // in App::init
let zoom: i64 = s.get(&ZOOM);                                    // typed
s.set(&ZOOM, 120);                                               // clamped; true = changed
ui.settings_page(ui::wid("settings"), &mut s);                   // the whole page
s.save();                                                        // in UIC_EXIT
```

`settings_page` shows a card per section. Every key gets a control that fits its type and a reset button. Labels
go through `i18n::t`.

| Type | Made with | On the page | In the file |
|---|---|---|---|
| `Key<bool>` | `Key::bool` | switch | the value |
| `Key<i64>` | `Key::int` | number box | the value |
| `Key<f64>` | `Key::num`, with decimals | number box | the value |
| `Key<String>` | `Key::text`, at most N bytes | text box | the text |
| `Key<usize>` | `Key::choice` | combo box | the word of the choice |
| `Key<u32>` | `Key::color`, 0xRRGGBB | colour button | `#RRGGBB` |

`.restart()` marks a key that takes effect after a restart. `s.revision()` counts the changes. `s.ini_mut()` holds
free-form data, a list of recent files for example.

#### Change the format later

Raise the version in `Schema::new` when you rename a key or change its meaning. An older file then runs your
`migrate` once:

```rust
fn migrate(from: u32, ini: &mut base::Ini) {
    if from < 2 {
        base::settings::rename(ini, "view.size", "view.zoom");   // version 1 called it so
    }
}
```

#### What ends up in the file

* The file keeps only what differs from the default. Comments and unknown lines survive.
* A reset, or setting the default, removes every line of the key.
* A value that does not fit its type reads as the default, with a WARN in the log. Numbers are clamped, texts are
  cut.
* A restart reads back what was set. That is why line breaks in a text become blanks, and blanks around it go.
* A value too long for a line of the file (64 KiB) is not set.

### Remember where the windows were

Put `AF_SAVE_STATE` into the app flags. The next start then opens the windows where they were.

| Window | What is kept in `config://windows.ini` |
|---|---|
| main window | position, normal size, maximized or not |
| tool windows (palettes, `WF_TOOL`) | open or closed, placement |

Give tool windows stable ids, for example `ui::wid("palette.layers")`. For several layouts, or in tests, do the
same with any `Ini`: `ui.state_save(&mut ini)` and `ui.state_load(&ini)`.

Some cases have rules of their own:

* A position off every monitor is centred.
* The option `--size` wins over the saved size.
* Wayland places windows itself.
* `jfgui_STATE=FILE` uses another file, `jfgui_STATE=0` none. Test runs never touch it.

### Load and save images

Pictures are in `img_core::io`. `load_ex` reads any registered format and returns a surface in `FMT_PARGB`, that
is with premultiplied alpha:

```rust
match img_core::io::load_ex(path, None, None) {   // any registered format -> FMT_PARGB
    Ok(sf) => {
        self.photo = Some(Rc::new(sf));
        self.photo_ver += 1;
    }
    Err(e) => self.error = Some(format!("Die Datei konnte nicht geöffnet werden ({}).", e)),
}
```

`save_opt` chooses the format by the file name. `opt_init` fills in the defaults of paint.net:

```rust
let mut opt = img_core::io::opt_init(img_core::io::format_from_path(path)); // paint.net's defaults
opt.quality = 90;
if img_core::io::save_opt(path, sf, Some(&opt)) != 0 { /* ERR_* */ }
```

Errors are the `ERR_*` codes of `img_core`.

#### Which formats are available

The runtime connects the file functions and registers the common formats at start-up. For all others call
`img_all::use_all_codecs()` once in `App::init`.

| Available | Formats |
|---|---|
| always | PNG, JPEG, BMP, GIF, SVG |
| after `use_all_codecs()` | TIFF, TGA, WebP, AVIF, HEIC, JPEG XL, JPEG XR, JPEG 2000, JBIG2, DDS, PDN, PSD |

SVG means `.svg` and `.svgz`. They are drawn at their intrinsic size, see
[chapter 31](#31-svg-images-and-the-image-viewer).

#### The image functions

| Function | What it does |
|---|---|
| `load(path)`, `decode(data)` | read a picture from a file or from memory |
| `save(path, &sf)` | saves, format by the extension |
| `save_ex(path, &sf, quality)` | the same with a quality: PNG, JPEG, BMP, GIF |
| `load_ex`, `decode_ex(data, Some(&dec), Some(&mut meta))` | read with options and metadata |
| `encode(&sf, Some(&opt))`, `save_opt` | write with options, to memory or to a file |
| `detect(data, hint)` | recognizes the format |
| `probe(data, Some(&mut meta))` | reads only the header |
| `format_info(fmt)`, `format_from_path(path)` | describe a format, find it by the file name |
| `register_dyn(...)` | adds a format at run time, for plugins |

#### Options and metadata

| Type | What it carries |
|---|---|
| `ImgDec` | how to read: straight alpha (`IMGD_STRAIGHT`), the frame or page, a pixel budget, which metadata blobs to keep |
| `ImgMeta` | what the file says: size, format details, frames, ICC, EXIF, XMP |
| `ImgOpt` | how to write: quality, effort, flags (`IOF_*`), bit depth, chroma, DDS and TIFF choices, metadata to embed |

Each codec's options are in its section of API.md. `img_jxl`, for example, has effort, progressive and photon
noise.

| Module | Purpose |
|---|---|
| `img_core::meta` | `convert` and `surf_convert` between `FMT_PARGB` and `FMT_ARGB`, `all_opaque` |
| `img_core::exif` | EXIF data |
| `img_core::icc`, `icc_xform` | colour management, see `legacy/ASMLIB/docs/modules/COLOR_MANAGEMENT.md` |

### Work with PDF files

The crate `pdf` writes, reads and draws PDF files.

#### Write a PDF

`pdf::Document` writes a file. You draw its pages on a canvas. It embeds subsets of the fonts, images, links and
bookmarks.

#### Read a PDF

`pdf::read::Document::open(bytes)` reads any PDF. For an encrypted one use
`open_with(bytes, &Options { password, .. })`. A damaged file is rebuilt from its objects. A hostile one gives an
error, never a panic.

| Function | What you get |
|---|---|
| `page_count` | the number of pages |
| `page(i).size()` | the size of a page |
| `text(i)` | the text of a page in reading order |
| `page_text(i)` | every glyph with its position, for search and selection |
| `info`, `outlines`, `links` | document data, bookmarks, links |
| `fields` | the values of the form |
| `attachments` | embedded files, such as the XML of a ZUGFeRD invoice |

#### Show a page

`render(i, &RenderOptions { .. })` draws a page into a `gfx::Surface`. `page_pixels(i, dpi)` tells its size in
pixels.

| Field of `RenderOptions` | Meaning |
|---|---|
| `dpi` | the resolution |
| `region` | only a part of the page. A viewer asks for the tiles it shows. |
| `background` | the colour under the page |
| `annotations` | also draw form fields, stamps and comments |
| `fonts` | a `FontSource` for fonts the document does not embed. The default is `SystemFonts`: the installed fonts through `text::fontdb`. |

It draws every colour space, embedded and system fonts, images, shadings, patterns and transparency, in the way
Poppler's `pdftoppm` does.

### Print

`plat::print(&mut job)` prints one image on one page and shows the system's print dialog. The `PrintJob` holds the
pixels and the layout:

| Field | Values |
|---|---|
| `title` | the name of the document |
| `paper` | `PAPER_*` |
| `flags` | `PJF_LANDSCAPE`, `PJF_CENTER` |
| `scale` | `PJS_FIT`, `PJS_DPI`, `PJS_PERCENT` |
| `margin` | in 1/100 mm |

#### Print several pages

A web page or a report is a `plat::PrintDoc`. `begin` opens the dialog. It returns an error when nothing is to be
printed:

```rust
let mut job = plat::PrintJob::new(None, "Seite");  // title, paper, PJF_*, margin, scale
job.margin = 1000;                                 // 10 mm (1/100 mm)
let mut d = match plat::PrintDoc::begin(&job, n) { // the dialog: printer, paper, copies, pages 1..=n
    Ok(d) => d,
    Err(_) => return,                              // ERR_CANCEL, ERR_UNSUPPORTED, ERR_IO
};
let page = d.page();                               // the chosen paper in pt (72 per inch), edges
```

Then add the pages the user chose, and end the job:

```rust
if d.pdf_native() && have_pdf {
    d.add_pdf(&pdf_bytes);                         // Linux: the app's own PDF as it is
} else {
    for k in 1..=n {
        if d.wants(k) {                            // the range the dialog chose
            d.add_image(&render_page(k, &page));   // a PrintSrc, laid out as layout() places it
        }
    }
}
let r = d.end();                                   // 0: on its way to the printer
```

* Draw each page for the size in `page()`, at the printer's resolution or a fixed one.
* For 300 dpi set `job.dpi_x = 300.0` with `PJS_DPI` and make the image `page.w / 72 * 300` pixels wide.
* `PJS_FIT` scales each image into the printable area.
* `d.abort()` drops the job. `end()` without a page returns `ERR_DIMS`.

#### Differences between the platforms

| System | How several pages are printed |
|---|---|
| Windows | `PrintDlgExW` and GDI, one page after the other into the spooler. The dialog offers a page range of `1..=n` when `n > 0`. |
| Linux | the portal's dialog, then its `Print` gets one PDF: all pages, or the app's own PDF (`pdf_native()`) |
| Android | the pages, or the app's own PDF, go to the system's `PrintManager` as a PDF at `end()` |
| macOS, iOS, browser | not yet: `begin` returns `ERR_UNSUPPORTED`, outside the test variant |

Ask before you offer it: `plat::capabilities().supports(plat::CAP_PRINT_PAGES)`. `CAP_PRINT` stands for
`plat::print`, one page. macOS has that, iOS and the browser do not.

On Android there is no dialog before the pages. It comes after `end` returned, so 0 means that the dialog has the
job. There the user chooses a printer or "Save as PDF", paper, copies and pages, and sees a preview.
`plat::print` does the same with one page.

#### Print in tests

Tests never see a dialog or paper. Without the variable `jfgui_PRINT_TO`, a run without a window answers
`ERR_UNSUPPORTED`. See `apps/plattest/tests/printdoc.uis`.

| Variable | Meaning |
|---|---|
| `jfgui_PRINT_TO=FILE` | prints into this file: on Windows through a printer, elsewhere as the PDF of the pages |
| `jfgui_PRINT_PRINTER` | Windows: the printer for it. The default is "Microsoft Print to PDF". |

### Write a log

```rust
plat::log!(plat::LOG_INFO, "net", "{} bytes from {}", n, host);
plat::log_warn("net", "no answer");
```

The macro `plat::log!` formats its text only when a sink wants the level. The short forms `log_error`, `log_warn`,
`log_info` and `log_debug` take a target and a finished message.

#### Where the lines go

| Sink | Level | Details |
|---|---|---|
| ring in memory | up to DEBUG | the newest 64 KiB |
| stderr | WARN and above | |
| file `logs://APP.log` | INFO and above | only with `AF_LOG_FILE` in the app flags. At 1 MiB it moves to `.1`. Three older files are kept. |

`logs://` is the app's log folder:

| System | Folder |
|---|---|
| Windows | `%LOCALAPPDATA%/APP/Logs` |
| Linux | `$XDG_STATE_HOME/APP`, usually `~/.local/state/APP` |

#### Change level and file from outside

| Variable | Values |
|---|---|
| `jfgui_LOG` | `error`, `warn`, `info`, `debug` or `trace`: the level |
| `jfgui_LOG_FILE` | a path, `1` for the default file or `0` for none |

#### What else is in the log

`ui.warn` lines are in it too. The runtime logs start, exit, sleep, the end of the session and changed settings.
For a report of your own, `plat::log_recent(max)` returns the newest lines.

`log_file` refuses a file of a mount without streams or OS files, because its lines would arrive only when the log
stops.

#### After a crash

A crash or panic prints the last lines of the ring and marks the log file, before the app's own crash hook runs.
This happens without allocating or waiting:

* A non-blocking stderr that takes nothing for half a second is given up.
* The crash line goes to an OS file only, not to a mount's stream, and it does not rotate the file.

### Sources and notes in documents

These parts are for apps that edit text documents.

#### Keep a bibliography

| Type | Task |
|---|---|
| `doc_core::SourceLibrary` | holds a bibliography of its own and its ID watermark, so that no ID is given out twice |
| `SourceLibraryEditor` | adds atomic edits and a bounded undo and redo |
| `doc_io::LibraryStore` | reads and writes the file: a strict native XML codec, bounded reads, checks for locks and conflicts, an atomic sequence of backup and write |

`prepare_recovery` captures the main file and its backup, so that the user can look at them first. The returned
token restores only if both files are still unchanged. Paths of profiles, confirmation dialogs and the choice of a
library for a document belong in your app.

#### Footnotes and endnotes

`doc_core::Note` holds the paragraphs of a note. An `Inline::NoteReference` anchors it exactly once in the main
body. Change notes through these edits, so that each is one atomic step in the history:

| Edit | Effect |
|---|---|
| `Edit::InsertNote` | adds a note |
| `SetNoteKind` | changes the kind: footnote or endnote |
| `RemoveNote` | removes the note |

Paragraph edits, search, citations and sources also accept the IDs of paragraphs inside a note.

`note_number` works out the decimal number from the order of the anchors, separately for each kind. Never store
that number as the note's identity.

* `doc_io` handles the bounded note parts of a DOCX file and their package relationships.
* `doc_layout` reserves room for footnotes at the bottom of the page, continues long notes and appends endnotes.
* Draw each item of `Page.separators` together with the page's lines.
* Note bodies have normal paragraph IDs in hit tests. So the app can jump from the preview to their editor.

## 9. Threads

The interface of your app is drawn on one thread, the UI thread. Work that takes long must not block it, or the
window freezes. This chapter shows how to move such work away and how to get its result back.

| You want to | Read |
|---|---|
| wait for files, the network or a timer | [Wait without blocking the window](#wait-without-blocking-the-window) |
| compute something on all cores | [Compute on all cores](#compute-on-all-cores) |
| run a computation in the background | [Run a job in the background](#run-a-job-in-the-background) |
| know what a worker thread may not do | [What belongs to the UI thread](#what-belongs-to-the-ui-thread) |
| test all this | [Threads in test scripts](#threads-in-test-scripts) |

### Wait without blocking the window

Hand an `async` block to `ui.spawn`. It runs on the UI thread between two passes. While it waits at an `.await`, the
window goes on. In `App::frame` you look whether it is done. You need no `UIC_WAKE` handler and no
shared place for the result.

> **Warning:** A blocking call inside the block blocks the window. Use the functions of `plat::aio`, or hand the call to
> `spawn_blocking` and `.await` it. Both work in a pool of threads of their own.
> Only in the browser without shared memory there are no threads, so a long call blocks the window there as well.

#### Example: copy a file with progress

The app keeps the task and a `Ctl`. The `Ctl` reports the progress and carries the cancel token:

```rust
use plat::aio::{self, Ctl, IoError};
use plat::task::Task;

struct Copier {
    task: Option<Task<Result<u64, IoError>>>,
    ctl: Ctl, // progress (bytes) and cancel token, shared with the copy
    status: String,
}
```

Each frame first fetches the result, then shows the progress and the buttons:

```rust
impl App for Copier {
    fn frame(&mut self, ui: &mut Ui) {
        if let Some(t) = self.task.as_ref().filter(|t| t.is_done()) {
            self.status = match t.take() {
                Some(Ok(n)) => format!("{n} Bytes kopiert"),
                Some(Err(IoError::Cancelled)) | None => String::from("abgebrochen"),
                Some(Err(e)) => format!("Fehler: {e}"),
            };
            self.task = None;
        }
        ui.progress(1, self.ctl.progress.permille() as i32, 1000);
        ui.text(TS_BODY, &self.status);
        if ui.button(2, "Kopieren") & EV_ACT != 0 && self.task.is_none() {
            self.ctl = Ctl::new();
            self.task = Some(ui.spawn(aio::copy_file("documents://a.bin", "documents://b.bin", &self.ctl)));
        }
        if ui.button(3, "Abbrechen") & EV_ACT != 0 {
            self.ctl.cancel.cancel(); // stops between two chunks; b.bin stays as it was
        }
    }
}
```

[`apps/asynctest`](../../../apps/asynctest/main.rs) is a complete app of this kind, with the scripts that step through
it.

#### The handle of a task

`ui.spawn(fut)` returns a `Task<T>`:

| Function | What it does |
|---|---|
| `is_done()`, `is_cancelled()` | tell the state |
| `take()` | gives the result, once |
| `cancel()` | drops the future at the next run, with everything it holds |
| `detach()` | lets the task run on without the handle |

> **Note:** Dropping the handle cancels the task. Keep it in your app, or call `detach()`.

The future need not be `Send`, so an `Rc<Cell<_>>` shared with the app works. Inside a task you can await another
`Task`, which gives `Result<T, Cancelled>`. `ui.spawner()` starts tasks from inside tasks.

After a task ran, the app gets another pass, so the frame sees what it changed. A `plat::task::Progress` report
wakes the event loop at most every 30 ms, and always at the end. That is why a progress bar moves while a job runs
on another thread.

#### Building blocks in `plat::task`

| Function | What it does |
|---|---|
| `spawn_blocking(f)` | runs any blocking call: files, sockets, `parallel_for`. The pool has up to 8 threads, apart from the compute workers. |
| `spawn_cancellable(\|token\| ..)` | the same. The token says when nobody waits any more. A job not started yet is skipped. |
| `sleep(ms)` | waits |
| `join`, `join3`, `join_all` | wait for several futures |
| `select` | waits for the first of two |
| `yield_now` | lets the others run |
| `block_on(fut)` | runs the same code in console programs and tests |

A `CancelToken` stops work from outside. It has `cancel`, `is_cancelled`, `check()?`, `cancelled().await` and
`run(fut)`.

#### Files with `plat::aio`

| Function | What it does |
|---|---|
| `read_file`, `write_file`, `copy_file` | work on a whole file. The `Ctl` holds the progress in bytes, the cancel token and the chunk size. |
| `Reader::open`, `read(max)` | read chunk by chunk |
| `Writer::create`, `write`, `commit` | write chunk by chunk |

Names, mounts and permissions are those of the blocking calls. Writes are atomic like `plat::write_file`, see
`plat::AtomicFile` in [VFS.md](../../../docs/VFS.md). If a write is cancelled, fails or is dropped, the temporary file is removed
and the old file stays. An Android document (`content://`) is written in place at `commit`: until then it stays as it was,
but a `commit` that fails can leave a part. JFLib tries to complete it when the app uses
`content://` after its next start.

> **Warning:** Do not drop the future of a `Writer::write` before it ends. Its job may still be writing, so all
> later writes and the commit fail.

For HTTP, `netio::Client::request_async` and `download(url, headers, name, &ctl)` do the same, see
[chapter 17](#17-network-programs).

### Compute on all cores

`plat` has a pool of worker threads. `plat::parallel_for(count, &f)` calls `f(index, job)` for every item, on the
workers and on the calling thread. It returns when all items are done.

```rust
/// brighten every pixel of a straight-ARGB surface on all cores
fn brighten(sf: &mut gfx::Surface, add: u8) {
    let stride = sf.stride as usize;
    let w = sf.w as usize;
    // one item per band of 64 rows; each item locks only its own band
    let bands: Vec<SpinLock<&mut [u8]>> = sf.px.chunks_mut(stride * 64).map(SpinLock::new).collect();
    let item = |i: usize, job: &plat::JobCtl| {
        let mut band = bands[i].lock();
        for row in band.chunks_mut(stride) {
            if job.cancelled() {
                return;
            }
            for px in row[..w * 4].chunks_exact_mut(4) {
                for c in &mut px[..3] {
                    *c = c.saturating_add(add);
                }
            }
        }
    };
    let _ = plat::parallel_for(bands.len(), &item); // returns when every item is done
}
```

`SpinLock` is `rt::sync::SpinLock`. Loops inside loops are fine. `job.cancel()` skips the remaining items, and
`parallel_for` then returns `Err(Cancelled)`.

> **Note:** The result must not depend on the number of threads. Give every item a fixed piece of work, such as 64
> rows.

| To control the pool | Meaning |
|---|---|
| `thr_count()` | the number of workers |
| `thr_self()` | a slot index of the current thread |
| `--threads N` | the size of the pool, on the command line |

### Run a job in the background

`plat::Job` runs a computation while the window stays usable. Its closure must be `'static + Send + Sync`, so share
data through `alloc::sync::Arc`. When the job is done, the pool calls `plat::wake()`. It arrives as
`App::command(UIC_WAKE, 0)`.

```rust
struct Loader {
    job: plat::Job,
    result: Arc<SpinLock<Option<Result<gfx::Surface, i32>>>>,
}

impl Loader {
    fn start(&mut self, path: String) {
        let slot = self.result.clone();
        self.job.set(1, move |_, _| {
            let r = img_core::io::load_ex(&path, None, None);
            *slot.lock() = Some(r);
        });
        self.job.start(); // UIC_WAKE when it is done
    }
    // in App::command(UIC_WAKE)
    fn poll(&mut self) -> Option<Result<gfx::Surface, i32>> {
        if !self.job.done() {
            return None;
        }
        self.result.lock().take()
    }
}
```

| Function | What it does |
|---|---|
| `set(count, f)` | sets the number of items and the closure |
| `start()` | starts and returns at once |
| `done()`, `items_done()` | tell how far it is |
| `wait()` | waits for the end |
| `cancel()` | skips the remaining items |

### What belongs to the UI thread

The windows, the clipboard, the dialogs and the portals of `plat` belong to the UI thread. That is the first thread
that uses them, the one `ui::launch` runs on.

> **Warning:** On any other thread such a call panics before it touches anything. This holds on Windows, on Linux
> with X11 and the portals, on macOS and iOS.

Hand the work to the UI thread instead: put a message into a channel and call `plat::wake()`.

### Threads in test scripts

Scripts stay deterministic, also with threads. These commands matter, see
[chapter 12](#12-testing-always-verify):

| Command | Effect on background work |
|---|---|
| `sync` | waits until no task work is in flight: pool jobs and the wake-ups they send |
| `wait MS` | moves the task clock. `sleep` follows this virtual clock in runs without a window. |
| `wait real MS` | real time passes, for an app's own threads |

Wake-ups from other threads reach the tasks of such a run only at `sync` and in `wait real MS`.

For a `plat::Job`, tell `sync` what to wait for. Install `ui.sync_hook_set(Some(f))`. Your function returns `true`
while work is pending.

### Details

#### Panics and the browser

A panic in a task or a blocking job ends the process like any panic, with exit code 3.

In the browser without shared memory there are no threads. Blocking jobs then run between frames on the UI thread,
one per run. Android has real threads, see docs/ANDROID.md.

#### How the renderer uses the pool

Large redraws are cut into bands of rows that the workers draw into buffers of their own. The bytes are the same as
those one thread draws. The code is in `ui/render_par.rs`.

| Framebuffer | Parallel from this size of the redraw |
|---|---|
| up to 16 MB | about 3 million pixels, 1.5 times 1920 x 1080 |
| more than 16 MB (4K, 8K) | 750 000 pixels |

The UI thread and the workers share the work like this:

1. The UI thread places texts and font icons first (`Text::record_n`). The glyph masks go into the cache.
2. The workers draw their bands. They blend the glyphs read-only (`text::GlyphView`).
3. Some things only the UI thread draws: canvases (`Draw`), icons an icon hook or the style paints, and glyphs too
   large for the cache. A worker stops at the first of them, and the UI thread draws the rest.

Without workers everything stays on one thread, for example in the browser without shared memory.
`jfgui_RENDER_PAR=0` turns the bands off, see [chapter 12](#12-testing-always-verify).

The design of the pool is described in `legacy/ASMLIB/docs/modules/THREADS.md`. The Rust pool is the same.

## 10. Effects

The crate `fx` holds the effects and adjustments of paint.net, such as blur or colour correction. You need it when
your app edits images. All effects work the same way: find one by its name, set its parameters, render.

### Apply an effect to an image

```rust
fx::use_all(); // once (App::init): register every built-in effect

let Ok(src) = img_core::meta::surf_convert(sf, gfx::FMT_ARGB) else { return }; // straight ARGB
let Some(desc) = fx::find("gaussian_blur") else { return };
let mut params = fx::Params::default();
fx::defaults(desc, &mut params);
params.set_i(0, 8); // "radius": property 0 lives in slot 0
let roi = [0, 0, src.w, src.h];
let args = fx::FxArgs::new(&src, roi, &params);
let aux = match desc.prepare {
    Some(prepare) => match prepare(&args) {
        Ok(a) => a,
        Err(_) => return,
    },
    None => None,
};
let args = fx::FxArgs { aux: aux.as_deref(), ..args };
let mut out = gfx::Surface::new(src.w, src.h, gfx::FMT_ARGB);
let mut dst = fx::Dst::of_surface(&mut out, roi);
if (desc.render)(&args, &mut dst) == 0 {
    img_core::meta::convert(&mut out, gfx::FMT_PARGB);
    // show / store `out`
}
```

Step by step:

1. `surf_convert` makes a copy in straight ARGB, where the colours are not multiplied by the alpha. Effects need that.
2. `fx::find` looks the effect up by its name.
3. `fx::defaults` fills in the defaults. `set_i` then changes one value.
4. `prepare` runs once, if the effect has it. Its result `aux` goes into the arguments.
5. `render` writes the result for the rectangle `roi`. It returns 0 when all went well.
6. `convert` turns the result into premultiplied `FMT_PARGB`, the form images are shown in.

### What describes an effect

`FxDesc` holds everything about an effect:

| Field | Meaning |
|---|---|
| `name` | its key in ASCII, for `fx::find` |
| `flags` | the `FXF_*` flags |
| `props` | its parameters as a list of `FxProp`. Each has a type (`FP_*`), a slot, a range, a default and choices. |
| `prepare` | calculates statistics and lookup tables once, before rendering |
| `render` | calculates the pixels |

The header of the crate in [API.md](API.md) explains the whole contract. The files
`legacy/ASMLIB/docs/modules/EFFECTS_*.md` of the assembly version describe the algorithms.

### Render on several threads

`render` may run on several threads at once, each with a rectangle of its own. The rectangles must not overlap. The
output never depends on how you split the image. The two flags in the table are the exceptions: such an effect gets bands
over the full width, or the whole image in one call.

| Name | What it is for |
|---|---|
| `fx::tiles` | splits one surface into several `Dst` |
| `FXF_BANDS` | flag of an effect that wants bands over the full width |
| `FXF_WHOLE` | flag of an effect that wants the whole image in one call |
| `FxArgs::job` | lets you cancel. It takes a `fx::Cancel`, and `plat::JobCtl` is one. |

### Limit an effect to a selection

Pass the selection mask as `FxArgs::sel`. Then blend the result back through the mask with
`gfx::straight::lerp_mask_row`.

### Add effects of your own

`fx::register(&GROUP)` adds a group of your own effects. JFPainter also takes effects from plugins, through its plugin
ABI, see [chapter 14](#14-plugins).

## 11. Styles, theme, fonts

A style decides how all widgets look. You choose it when you build the app. On top of it lie the theme, that is
light or dark and the accent colour, and the fonts. This chapter shows how to choose them, how to draw in matching
colours, and how your app follows the user's system.

| You want to | Read |
|---|---|
| give the app another look | [Choose a style](#choose-a-style) |
| draw something of your own in matching colours | [Use the colours of the theme](#use-the-colours-of-the-theme) |
| select a font or an icon | [Use the fonts of the style](#use-the-fonts-of-the-style) |
| follow the user's settings | [Follow the system's settings](#follow-the-systems-settings) |
| support high contrast, large text and less motion | [Respect contrast, text size and motion](#respect-contrast-text-size-and-motion) |
| let the user pick a font | [Use the system's fonts](#use-the-systems-fonts) |
| use weight, width and other axes of a font | [Use variable fonts](#use-variable-fonts) |
| hyphenate long words | [Hyphenate text](#hyphenate-text) |

### Choose a style

The look comes from one style crate, linked at build time. Only the linked style is in the executable.

| Style | Look |
|---|---|
| `winui` | Windows 11, the default |
| `classic` | Windows 2000 |
| `macos` | macOS |
| `kde` | KDE Plasma Breeze |
| `netlab` | flat, compact, sober |

| Where | How to choose |
|---|---|
| an app of your own | the environment variable `JFLIB_STYLE` at build time. `jflib::style` is then this style, `winui` without the variable. See [chapter 2](#2-skeleton). |
| packages in several styles | `cargo jflib package --styles` |
| an app in the JFLib repository | the file `apps/NAME/STYLE`. `build_rs.py ... --style S` overrides it. |

[STYLES.md](../../../docs/STYLES.md) has the model and shows how to write a style.

> **Tip:** You only want other colours, corners, spacing, control heights or type? You need no style crate for that,
> but an app theme. Several styles in one app, switched at run time, are possible too. Both are in
> [chapter 34](#34-app-themes-and-the-style-at-run-time).

### Use the colours of the theme

When you draw something yourself, take its colours from the theme. A named theme colour is called a token.
`ui.color` returns the colour of a token:

```rust
let text = ui.color(T_TEXT);
let accent = ui.color(T_ACCENT);
```

The tokens are in `ui::consts`, for example `T_TEXT`, `T_ACCENT`, `T_CTRL` and `T_BG`. With them your drawing fits
every style, light and dark.

#### Switch between light and dark

| Function | What it does |
|---|---|
| `ui.theme_set(0)` | light |
| `ui.theme_set(1)` | dark |
| `ui.theme_set(2)` | as the system says |
| `ui.theme_dark()` | tells whether the dark theme is active |
| `ui.accent_set(rgb)` | sets the accent colour |

On the command line `--theme light`, `--theme dark` and `--accent RRGGBB` do the same.

#### The window frame on Windows

The windows ask DWM, which draws the desktop of Windows, for a frame as dark as the theme (`plat::set_frame_dark`).
That covers a system caption and the border of Windows 11. The colour of the border stays the system's. If the user
chose an accent colour for title bars and borders, that one wins. Before Windows 10 1809 DWM has no dark frames, so
they stay as they are.

### Use the fonts of the style

| Font | Use |
|---|---|
| `FONT_REG`, `FONT_SEMI`, `FONT_BOLD` | regular, semibold and bold text |
| `FONT_ICON` | icons |

Icons are `IC_*` code points from `ui::keys`. The icon font of every style maps them.

`ui.ts_font(TS_*)` selects a text style in the text engine `ui.text`. Use it to measure text:

```rust
ui.ts_font(TS_BODY);
let w = ui.text.width("Beispieltext");
```

### Follow the system's settings

In a real window the UI follows the user's system. It does so at the start and again when something changes. The app
then gets the command `UIC_SETTINGS`. `plat::sys_settings()` returns the settings.

| Setting | Note |
|---|---|
| light or dark | with `theme_set(2)` |
| accent colour | unless the `AppDesc` or `--accent` sets one |
| high contrast | see [Respect contrast, text size and motion](#respect-contrast-text-size-and-motion) |
| "reduce motion" | `ui.anim_off()` |
| text scale | |
| double-click time, caret blink time | |
| lines and characters of a wheel notch | `ui.wheel_lines()`, `ui.wheel_chars()` |
| font smoothing | `ui.font_prefs()` gives smoothing, hinting and subpixel order |

#### Override settings with variables

The `jfgui_*` variables win everywhere. A run without a window looks at nothing else, so pictures stay the same on
every machine.

| Variable | Sets |
|---|---|
| `jfgui_THEME`, `jfgui_ACCENT` | light or dark, accent colour |
| `jfgui_CONTRAST`, `jfgui_REDUCE_MOTION`, `jfgui_TEXT_SCALE` | contrast, motion, text scale |
| `jfgui_DOUBLE_CLICK_MS`, `jfgui_CARET_BLINK_MS` | times in milliseconds |
| `jfgui_WHEEL_LINES` | a number or `page` |
| `jfgui_WHEEL_CHARS` | a number |
| `jfgui_FONT_AA`, `jfgui_FONT_HINTING`, `jfgui_FONT_RGBA` | smoothing, hinting, subpixel order |
| `jfgui_BUTTON_LAYOUT`, `jfgui_TITLEBAR_*_CLICK` | buttons of the title bar, what clicks on it do |

#### Where the settings come from

| System | Source |
|---|---|
| Windows | registry and system calls |
| Linux | the settings portal, then files (see below) |
| Browser | its media queries, `web/system.js` |
| Android | the configuration of the device, `android/GallerySystem.java` |

A wheel notch scrolls 3 lines, unless Windows (`SPI_GETWHEELSCROLLLINES`, `SPI_GETWHEELSCROLLCHARS`) or KDE
(`[KDE] WheelScrollLines` in `kdeglobals`) says otherwise.

**Linux.** Without the portal, or for what it does not say, these files come next. Changes are followed live, with
inotify on `$XDG_CONFIG_HOME` and the GTK folders. `jfgui_CONFIG_SETTINGS=0` skips the files.

| Order | File | What is read |
|---|---|---|
| 1 | `~/.config/gtk-4.0/settings.ini` | `gtk-application-prefer-dark-theme`, or a `gtk-theme-name` that ends in `-dark` or `:dark` |
| 2 | `gtk-3.0/settings.ini` | the same |
| 3 | `~/.config/kdeglobals` | dark: the luminance of `[Colors:Window] BackgroundNormal`, else a `[General] ColorScheme` that names "Dark" |
| 3 | `~/.config/kdeglobals` | accent: `[General] AccentColor`, on KDE or without any portal |

**Browser.** The default font size is the text scale. The other settings are media queries:

| Media query | Setting |
|---|---|
| `prefers-color-scheme` | light or dark |
| `prefers-contrast`, `forced-colors` | high contrast, with the system colours of the forced scheme |
| `prefers-reduced-motion` | reduce motion |

**Android.** The app's manifest must name `uiMode|fontScale` in `configChanges`.

| Source | Setting |
|---|---|
| night mode, font scale | light or dark, text scale |
| `ANIMATOR_DURATION_SCALE` 0 | reduce motion |
| high-contrast text, contrast level | high contrast |
| dynamic colours, API 31 and later | accent colour |

### Respect contrast, text size and motion

| Task | Call | Command line |
|---|---|---|
| high contrast on, off or as the system | `ui.set_contrast(Some(true))`, `Some(false)`, `None` | `--contrast high` |
| ask for high contrast | `ui.high_contrast()` | |
| scale text and line heights | `ui.set_text_scale(percent)` | `--text-scale` |
| less motion on, off or as the system | `ui.set_reduced_motion(Some(true))`, `Some(false)`, `None` | `--anim` |

Controls keep their sizes when the text is scaled.

#### Draw for high contrast

In high contrast every token comes from the scheme's colours. On Windows these are the system's, elsewhere white on
black or black on white. Fills are opaque, borders have the text colour, accents the highlight colour. Your own
widgets follow when you draw them with tokens such as `T_TEXT`, `T_CTRL_STROKE` and `T_ACCENT` instead of fixed
colours.

#### Check your own colours

For charts and canvases with colours of their own, `ui::contrast_ratio(a, b)` gives the WCAG 2 contrast of two
colours. `luminance` is the relative luminance.

| What | Contrast needed |
|---|---|
| text | 4.5 |
| graphical objects | 3 |

A self-test can check a palette against `style::STYLE.tokens(dark)`. JFNetworker's `uitest.rs` does that.

### Use the system's fonts

A `FontSel` describes a font: family, weight, italic, size in points, and the axes of a variable font. The user
picks one with `ui.font_picker`, and `ui.font_load` turns it into a font id:

```rust
if ui.font_picker(ui::wid("font"), &mut self.font) & EV_ACT != 0 { self.redraw = true; }
if let Some(f) = ui.font_load(&self.font) {
    ui.text_in_font(f, self.font.size, "Beispieltext");
}
```

| Function | What it does |
|---|---|
| `FontSel::new` | a font without axis values |
| `ui.font_picker(id, &mut sel)` | a compact drop-down of families with a search, and a box for the size |
| `ui.font_dialog(id, &open, &mut sel)` | the full dialog: search, families, styles, sizes, axes, preview. OK writes `sel`. |
| `ui.font_load(&sel)` | finds the font and returns its id |
| `ui.font_resolved(&sel)` | names the family that was found |
| `ui.text_in_font(id, pt, s)` | draws a line in it |

#### How a family is found

`font_load` resolves names like fontconfig. Besides installed families it knows:

| Kind | Names |
|---|---|
| generic families | `sans-serif`, `serif`, `monospace`, `cursive`, `system-ui`, `emoji`, `math` |
| substitutes | Arial ↔ Liberation Sans, Helvetica → Arial |
| the language's fonts | those of the UI language |

The rules come from `/etc/fonts` on Linux, elsewhere from built-in tables (`text::fontconf::FontConf`). For tests,
`jfgui_FONTDIRS` and `jfgui_FONTCONF` replace the system's folders and rules.

#### Missing characters

When a font lacks a character, such as an emoji or a Chinese character, it is drawn with another font. This is the
order:

1. The app's own chain, set with `ui.text.set_fallback_fonts(&[id, ...])`.
2. The families in `jfgui_FALLBACK_FONTS="Family;Family"`.
3. The fonts of the UI language. So Han characters take the forms of ja, zh-Hans or zh-Hant.
4. The system's list.

| System | Fonts in the list |
|---|---|
| Windows | Segoe UI Symbol, Segoe UI Emoji, YaHei, ... |
| Linux | DejaVu, Noto, WenQuanYi, ... |
| Android | the families of `/system/etc/fonts.xml` in its order: Roboto, the Noto fonts of the scripts, Noto Sans CJK, Noto Color Emoji |

The font folders are scanned once, and the result is kept in `cache://fontdb.fdb`. On Android these are
`/system/fonts` and `/product/fonts`.

`ui.text.set_system_fallback(on)` switches the system fonts on or off. In a window they are on. In runs without a
window they are off, so that pictures match on every machine. Text the app's fonts lack then shows the font's `?`
for each character, CJK in a style with Latin fonts for example. To turn them on or off from outside:

| Where | How |
|---|---|
| environment | `jfgui_FONT_FALLBACK=1` on, `jfgui_FONT_FALLBACK=0` off |
| test script | `system env jfgui_FONT_FALLBACK 1`, on from this line |

### Use variable fonts

A variable font is one file with adjustable axes. A `FontSel` with such a family works like any other. Weight,
italic and size set their axes by themselves. Name others with `set_axis`:

```rust
let mut sel = FontSel::new("Bahnschrift", 12.0);
sel.weight = 600;                      // wght 600, no synthetic bold
sel.set_axis(*b"wdth", 80.0);          // condensed
if let Some(f) = ui.font_load(&sel) {
    ui.text_in_font(f, sel.size, "Variabel");
}
```

| Axis | Meaning | Set by |
|---|---|---|
| `wght` | weight | the weight |
| `ital` | italic | italic. Without this axis it takes the most slanted `slnt`. |
| `slnt` | slant | italic, or `set_axis` |
| `opsz` | optical size | the size in points |
| `wdth` | width | `set_axis`, for example `sel.set_axis(*b"wdth", 75.0)` |

A font can have axes of its own as well. Values you name are in `sel.axes`, and they win. `sel.axis(tag)` reads one.

In the font dialog the named instances of a variable family are its styles. Every axis that is not hidden gets a
slider and a number box, with the range and name from the font. `opsz` has "Automatisch", which follows the size. The
drop-down picker shows only family and size.

> **Note:** Call `font_load` in every frame instead of keeping its id. It keeps the instances of the 64 most recent
> variable choices and unloads older ones.

#### Variable fonts in the text engine

For a font that your app brings along, use the text engine directly:

```rust
// a font of the app's own
let id = ui.text.load_mem(include_bytes!("../assets/MyFont-VF.ttf"), 0) as u32;
let heavy = ui.text.vary(id, &[(*b"wght", 800.0), (*b"opsz", 24.0)]);
```

| Function of `ui.text` | What it does |
|---|---|
| `var_axes(id)` | the axes: tag, min, default, max, hidden, name |
| `var_instances(id)` | the named instances |
| `vary(id, &[(tag, value)])` | makes an instance with a font id of its own |
| `vary_named(id, i)` | the same for a named instance |
| `var_values(id)` | the values in user units |
| `var_coords(id)` | the values normalized to F2Dot14, as HarfBuzz reports them |

An instance has its own entries in the glyph cache, its own metrics (MVAR) and is shaped at its coordinates. The same
values give the same id, the default values the font itself. Synthetic styles carry over. Unloading the font unloads
its instances. For an installed font, `FontDb::variations(face)` gives the axes and instances.

#### What is supported

| Varies | From |
|---|---|
| TrueType outlines | gvar |
| CFF2 outlines | `blend` in the charstrings, for example Noto Sans CJK VF and Noto Serif CJK VF, which Fedora installs |
| advances | HVAR, else the phantom points of TrueType fonts |
| kerning | GPOS variation deltas |
| mapping of the axes | avar |
| metrics | MVAR |

Coordinates, outlines and advances match HarfBuzz. Not supported are VVAR and avar 2 beyond its segment maps.

CFF2 fonts load like other fonts, as `.otf` and as collections (`.ttc`, `.otc`) whose faces share one CFF2 table.
`FontDb` (flag `FDFF_CFF2`) and the fallback find them. Their outlines are not hinted, like those of CFF fonts.

### Hyphenate text

A long word that does not fit can break at a hyphenation point. Add `TX_HYPHENATE` to a wrapped text or
`TB_HYPHENATE` to a text box with several lines:

```rust
ui.next_size(240, 0);
ui.text(TS_BODY | TX_WRAP | TX_HYPHENATE, "Donaudampfschifffahrtsgesellschaft");
ui.textbox(ID_NOTE, None, &mut self.note, 4096 | TB_MULTI | TB_WRAP | TB_HYPHENATE);
```

The word breaks at the last point that fits, and a hyphen is drawn there. In a text box this happens only on screen;
the text stays as typed.

| Flag | Needs |
|---|---|
| `TX_HYPHENATE` | `TX_WRAP` |
| `TB_HYPHENATE` | `TB_MULTI \| TB_WRAP` |

Soft hyphens (U+00AD) work in every wrapped text, also without these flags. They are invisible inside a line and show
a hyphen where the line breaks. A word with soft hyphens is not hyphenated in any other way.

#### Choose the language

| Function | Language |
|---|---|
| (none) | the language of the UI, `font_language()` |
| `ui.hyph_language(tag)` | another one for all text |
| `ui.next_hyph_language(tag)` | another one for the next wrapped text or box only |

#### Where the patterns come from

Dictionaries are found like Hunspell files (`spell::find_hyphen`). The places are:

* the dictionary extensions of LibreOffice
* `/usr/share/hyphen` and the other data folders
* DICPATH
* `config://hyphen` and `app://hyphen`

> **Note:** Runs without a window look only in `app://`.

You can also bring patterns of your own:

```rust
// patterns of your own (else the dictionary of the language is looked for in the sources)
if let Some(h) = spell::Hyphenator::from_tex(include_str!("../assets/hyph-la.tex")) {
    ui.hyph_set("la", h); // h.hyphenated(word, "-") shows its breaks
}
```

A `spell::Hyphenator` works with Liang's algorithm on two formats:

| Format | What it understands |
|---|---|
| libhyphen's `hyph_xx_YY.dic` | every character set of the first line, `NOHYPHEN`, two levels with `NEXTLEVEL`, and the minimum lengths below. Results are those of libhyphen. |
| TeX | `\patterns{}` and `\hyphenation{}` |

The minimum lengths in a dictionary are `LEFTHYPHENMIN`, `RIGHTHYPHENMIN`, `COMPOUNDLEFTHYPHENMIN` and
`COMPOUNDRIGHTHYPHENMIN`.

### Details

#### Subpixel smoothing

Subpixel smoothing makes text sharper by using the red, green and blue parts of each pixel, like ClearType. In a
window the UI applies the order the system names: ClearType's orientation, or `rgba` of the portal or fontconfig. If
the user switched font smoothing off, glyphs are black and white.

Runs without a window stay greyscale. `jfgui_FONT_RGBA=rgb` (or `bgr`, `vrgb`, `vbgr`) forces it there.

`ui.text.set_subpixel` sets the order yourself:

| Constant | Order of the subpixels |
|---|---|
| `text::SUBPIXEL_RGB`, `SUBPIXEL_BGR` | side by side |
| `SUBPIXEL_VRGB`, `SUBPIXEL_VBGR` | one above the other |
| `SUBPIXEL_NONE` | off, greyscale |

> **Warning:** Do you draw text into an XRGB surface that is scaled or saved later? Switch subpixel smoothing off
> around that: `set_subpixel(SUBPIXEL_NONE)`, then back to the value `subpixel()` had.

It is used only where it is safe, on the opaque framebuffer of the window (`FMT_XRGB`). These stay greyscale:

* layers and images (`FMT_PARGB`, `FMT_A8`)
* colour glyphs (COLR, CBDT) and the icon font
* glyphs too large for the glyph cache
* black-and-white text

How it works: glyphs are rasterized at three times the resolution across the subpixels. FreeType's 5-tap LCD filter
keeps colour fringes small. Each colour channel is blended with its own coverage in linear light, with gamma 1.6. The
coverage is adjusted by the luminance of the text colour, so black and white text keep the weight of greyscale
text. The alpha of the text colour scales the coverage.

Mirrored windows for right-to-left languages keep the physical order, because their commands are mirrored and not
their pixels.

#### Input methods

With an input method the user composes characters of CJK and other scripts. The text box gets the text being composed
as `E_PREEDIT` and the finished text as `E_IME_COMMIT`. It reports its caret, so the window with the candidates
follows it.

| System | Input method |
|---|---|
| Windows | IMM |
| Wayland | text-input-v3 |
| X11 | IBus and the IBus frontend of fcitx5, through the session bus portal `org.freedesktop.portal.IBus` |

`jfgui_IME=0` turns IBus off. Without an input method keys are not delayed.

## 12. Testing: always verify

Every JFLib app can test itself. Give it a script, and it runs without opening a window, clicks through
its own interface, checks the result and reports success or failure as its exit code. The same script
gives the same result on every machine, because it runs on a virtual clock.

New here? Read the first two sections, then look up commands as you need them.

| You want to | Read |
|---|---|
| write and run a first test | [Your first test script](#your-first-test-script) |
| run all tests of a project | [Running the tests](#running-the-tests) |
| know every option an app understands | [Command line options](#command-line-options), [Environment variables](#environment-variables) |
| address a widget in a script | [Script basics](#script-basics) |
| look up one command | [Script command index](#script-command-index) |
| test real windows, Linux or Android | [Real windows and other systems](#real-windows-and-other-systems) |
| find drawing errors or slow frames | [Drawing errors and speed](#drawing-errors-and-speed) |

> **Warning:** Never start an app from a test or a tool without `--shot`, `--script` or `--auto-close`.
> A plain start opens a real window on the user's desktop.

### Your first test script

A test script is a text file with one command per line. Its name ends in `.uis`, and it lies in the
folder `tests/` of your project. This one comes with the app template. The app shows a button that
counts clicks and a button that resets the counter:

```uis
# tests/smoke.uis
click "Klick mich"
click "Klick mich"
expect text:"Klicks: 2" exists

click "Zurücksetzen"
expect text:"Klicks: 0" exists

shot build/template.png
```

Line by line:

1. `click "Klick mich"` finds the button with this label and clicks it, just as a user would.
2. `expect text:"Klicks: 2" exists` checks that a text "Klicks: 2" is now on the screen.
3. `shot build/template.png` saves a picture of the window, so that you can look at the result.

Run it with your project's test command, or start the program yourself:

```sh
cargo jflib test                               # every tests/*.uis of the project
target/debug/notes --script tests/smoke.uis    # one script
```

`shot` creates no folders. `cargo jflib test` makes them for you. Before you start a script yourself, create the folder
`build`.

A check that does not hold prints one line and the script goes on, so one run shows every problem:

```text
FAIL line 4: expect text:"Klicks: 2" exists -> no such widget
```

The exit code tells the result:

| Exit code | Meaning |
|---|---|
| `0` | every `expect` was met |
| `1` | at least one command or check failed |
| `2` | the script could not be read, or a line is not a valid command |

### Running the tests

**In an app of your own**, `cargo jflib test` builds the app and runs every script in `tests/`:

```sh
cargo jflib test                                             # build it, run every tests/*.uis
cargo jflib test --release                                   # the release build
cargo jflib test --features engine --dir tests/engine        # with a feature, scripts of another folder
cargo jflib test --no-default-features                       # without the default features (a mock build, say)
```

`--features` takes the same forms as Cargo: `a,b`, `"a b"`, or the option several times. `--dir` is
relative to the package's folder. The scripts always run in the package's folder, so a path such as
`shot build/x.png` means the same file every time.

**In the JFLib repository**, `build_rs.py` does it for all apps and both targets:

```sh
python build_rs.py test NAME        # one app: build it, run its tests/*.uis
python build_rs.py test --quick     # lint, build every app (both targets), run every script
python build_rs.py test             # the same, plus parity with the assembly reference
```

#### Settings at the top of a script

A script can say how it wants to be run. These lines start with `#!` and belong into the first five
lines of the file:

| Line | Meaning |
|---|---|
| `#!args --open file.png` | gives the app more arguments. Must be the first line. When you start the script by hand, pass them yourself. |
| `#!timeout 1800` | the script may take this many seconds. The default is 600. A script that takes longer counts as failed; the others still run. |
| `#!only windows linux` | runs the script on these systems only. Elsewhere it is skipped and counted as skipped. |
| `#!lock desktop` | the script opens real windows (`gpu on`, a swapchain). Only one such script runs at a time per target. |
| `#!lock audio` | the script uses the real sound output. Only one runs at a time on both targets together, because WSLg plays into Windows' mix. |
| `#!independent` | this one script shares nothing with the app's others and may run beside them |
| `#!serial WHY` | runs the script alone after all others. For tests that fail when the machine is busy, such as a time limit in milliseconds. |

`build_rs.py test` reads all of them, `cargo jflib test` reads `#!args` and `#!only`.

#### Scripts that run side by side

`build_rs.py test` runs several scripts at once, for Windows and Linux together. By default it uses half
of the logical CPUs.

| Option | Meaning |
|---|---|
| `--test-jobs N` | N scripts at a time. `jfgui_TEST_JOBS=N` does the same. |
| `--test-jobs 1` | one after the other, in the old order |

The scripts of *one* app keep their order and never overlap, not even across the two targets, because
they share the folder `build/`. A file `apps/NAME/tests/jobs.txt` changes this for all scripts of an app:

| Line in `jobs.txt` | Meaning |
|---|---|
| `lock desktop`, `serial WHY` | the same as the `#!` line, for every script of the app |
| `independent` | the scripts share nothing and may run beside each other. The same script still runs on one target after the other, because of its pictures. |
| `independent targets` | the scripts write no files at all, so the two targets may overlap as well |

> **Note:** A new script that opens a real window or plays sound needs its lock.

The checks after the scripts (`gendoc`, `test_devkit`, `pkg_check`, `i18n_check`, `site`) run beside them.
Each job starts its Linux programs through one WSL process of its own (`linux_task.py serve`).

At the end you get the times of the build, the scripts and the checks, and the slowest scripts and apps.
Two files keep the details:

* `build/test-report.json` holds every result with its start and end, so you see which scripts ran
  together, and the end of a failed script's output.
* `build/test-times.json` holds how long each script took. The next run starts the longest ones first.

### Command line options

Every JFLib app understands these options without any code of yours.

**Run without a window**

| Option | Meaning |
|---|---|
| `--shot FILE.png` | draws the app once, saves the picture and ends. Needs no window system. |
| `--script FILE.uis` | runs a test script and ends with its exit code |
| `--dump` | with `--shot`: also prints the widget tree as JSON lines, see [The widget tree](#the-widget-tree) |

**Set the scene**

| Option | Meaning |
|---|---|
| `--size WxH` | size of the window in DIP, for example `--size 800x600` |
| `--scale PERCENT` | display scale, for example `--scale 150` |
| `--theme light`, `--theme dark` | light or dark, whatever the system says |
| `--theme-file PATH` | an app theme from a file, see [chapter 34](#34-app-themes-and-the-style-at-run-time) |
| `--accent RRGGBB` | the accent colour |
| `--contrast high`, `--contrast normal` | high contrast on or off |
| `--text-scale PERCENT` | the user's text size, 50 to 300 |
| `--rtl`, `--ltr` | right-to-left or left-to-right layout |
| `--anim off` | no animations |

**Find problems**

| Option | Meaning |
|---|---|
| `--verify-dirty` | compares every partial redraw with a full one and reports pixels that were missed |
| `--log-events` | prints every input event |
| `--inspect` | opens the live inspector, see [chapter 30](#30-live-inspector) |
| `--auto-close MS` | closes a real window after MS milliseconds |
| `--threads N` | the number of worker threads |
| `--simd sse2` | does not use the AVX2 code paths |

An example that shows an app in dark at 150 %:

```sh
target/debug/notes --shot build/dark.png --theme dark --scale 150 --size 900x600
```

### Environment variables

These variables change how an app runs. A run with `--shot` or `--script` ignores the settings of your
system and looks only at the variables, so pictures come out the same everywhere.

#### Appearance and platform

| Variable | Meaning |
|---|---|
| `jfgui_THEME` | `dark` or `light` instead of the system's setting |
| `jfgui_SCALE=N` | Linux: pretends a display scale of N, a whole number from 1 to 4 |
| `jfgui_BACKEND` | Linux: `x11` or `wayland` |
| `jfgui_CSD=1` | the library draws the title bar itself |
| `jfgui_FILEDLG=builtin` | JFLib's own file dialog instead of the system's |

#### Debugging

| Variable | Meaning |
|---|---|
| `jfgui_DEBUG=1` | prints a trace of layout and drawing |
| `jfgui_INSPECT=1` | the inspector's hot keys Ctrl+Shift+I and F12 work |
| `jfgui_EDITOR`, `jfgui_SRC` | the inspector's editor command and source folder. Development builds only, see [chapter 30](#30-live-inspector). |
| `jfgui_HOTRELOAD=DIR` | the session folder of hot reload. `build_rs.py watch` sets it, development builds only. |

`jfgui_RENDER_PAR` controls whether drawing is spread over several threads:

| Value | Meaning |
|---|---|
| `0` | every render on one thread |
| `1` | every render in bands of rows on several threads, whatever its size |
| `2` | every render both ways. Prints a `UIWARN` when a byte differs. Run your scripts with it after a change to the renderer or to a `Draw`. |

#### Output through the graphics card

On Windows, Linux and Android a window shows its frames through the GPU by default. These variables
change that. [GPU.md](../../../docs/GPU.md), "Ausgabe der UI", explains the background.

| Variable | Meaning |
|---|---|
| `jfgui_GPU=0` | uses nothing of the GPU anywhere |
| `jfgui_GPU_VERIFY=1` | reads every presented image back and compares it |
| `jfgui_GPU_TRACE=1` | prints the stages |
| `jfgui_GPU_LAYERS=0` | keeps one texture per window |
| `jfgui_GPU_IMAGES=0` | keeps images on the CPU |
| `jfgui_GPU_IMAGE_MB=n` | how much memory image textures may take |

#### Real windows in tests

| Variable | Meaning |
|---|---|
| `jfgui_TEST_NOACTIVATE=1` | a test's window appears without taking the keyboard and without the fade-in of the Windows desktop (DWM). `build_rs.py test` sets it. |
| `jfgui_TEST_MONITOR=N` | a test's real windows open on another monitor. On Windows N means `\\.\DISPLAYN`, elsewhere it is the monitor's name. In code: `plat::screen::test_monitor` and `test_place`. |
| `jfgui_SUITE_MONITOR=N` | the same for the programs of `build_rs.py test` only, like its option `--test-monitor N` |

### Script basics

A script has one command per line. Empty lines and lines that start with `#` are ignored. A comment needs a line of its
own: after a command, `#` is read as part of the command. A line can be up
to 16 KiB long. All positions and sizes are in DIP, so a script works at every display scale.

#### How to read the syntax

Each command in the following sections has a line with its syntax, for example:

```syntax
click TARGET [BUTTON] [MODIFIER...]
```

| Notation | Meaning |
|---|---|
| `click` | small letters: write it exactly like this |
| `TARGET` | capital letters: put your own value here |
| `[...]` | square brackets: may be left out |
| `A\|B` | one of the two |
| `MODIFIER...` | may appear several times |

The modifiers are always `shift`, `ctrl` and `alt`. They are held down while the command runs.

#### Targets: which widget is meant

Most commands need a widget to work on. There are four ways to name one:

| Target | Example | When to use it |
|---|---|---|
| label | `"Save"` | the normal case: the text on the widget |
| kind and label | `button:"OK"` | when a button and another widget have the same text |
| id | `#123` | for widgets without a label |
| position | `120,80` | the last resort: a point in the window |

The kinds you need most:

| Group | Kinds |
|---|---|
| Controls | `button`, `checkbox`, `radio`, `switch`, `slider`, `textbox`, `combo`, `link` |
| Lists and menus | `list`, `listitem`, `menu`, `menuitem`, `tab`, `table`, `row`, `tree`, `treeitem` |
| Content | `text`, `heading`, `image`, `canvas`, `dialog` |

[The widget tree](#the-widget-tree) shows the kind of every widget.

A label has to match completely, and it has to lead to exactly one widget. When there are several matches,
these rules decide:

1. The topmost window wins over windows behind it.
2. A control wins over plain text with the same label.
3. The topmost layer wins, so an ambiguous label means the dialog or popup, not what it covers.

If the target is still not clear, the command fails with `ambiguous selector`.

A label is the *whole* text of a widget. A paragraph that wraps over several lines, for example on a web
page, is one widget, and its target is the entire paragraph (see `apps/viewtest/tests/longtext.uis`).

#### The widget tree

You do not have to guess labels and ids. Let the app print its widget tree with `--dump`, or with the
command `dump` in the middle of a script. Every widget is one line of JSON:

```text
{"l":0,"d":1,"id":120,"k":"button","t":"Save","r":[16,48,96,32],"s":["focused"],"v":0,"max":0}
```

| Field | Meaning |
|---|---|
| `k`, `t` | kind and label, exactly as a target needs them: `button:"Save"` |
| `id` | the id for `#120` |
| `r` | position and size in DIP: x, y, width, height |
| `s` | states: `hover`, `pressed`, `focused`, `checked`, `disabled`, `selected`, `open` |
| `v`, `max` | value and largest value, of a slider for example |
| `l`, `d` | layer (popups and dialogs lie above) and depth in the tree |
| `w` | id of the window, when it is not the main window |

A label is printed up to 64 KiB. The rectangle of a popup can be negative or lie outside the window, because
popups may leave their window ([chapter 6](#6-commands-menus-accelerators-popups)).

> **Tip:** Prefer labels and ids over positions. A script with positions breaks with the next change of the
> layout.

#### Lines for some systems only

`only` runs a command on the named systems, and `!` in front of a name excludes that system:

```uis
only windows: key ctrl+q
only linux macos: expect "Preferences" exists
only !macos: expect "Beenden" exists
```

The names are `windows`, `linux`, `macos`, `ios`, `android` and `wasm32`, separated by blanks or commas. The
app itself decides where it runs, so this works in every way of starting a script. An unknown name, or
a line without a command, ends the script with exit code 2. Example: `apps/viewtest/tests/onlyos.uis`.

To skip a whole script, use the line [`#!only`](#settings-at-the-top-of-a-script).

### Script command index

Every command of the script language, by task. The code behind it is `lib/ui/auto.rs`.

| Task | Commands | Section |
|---|---|---|
| Use the mouse or a pen | `click`, `rclick`, `dblclick`, `move`, `down`, `up`, `drag`, `wheel`, `pointer`, `motion` | [Mouse and pen](#commands-mouse-and-pen) |
| Use a finger | `tap`, `longpress`, `swipe`, `flick`, `pinch`, `pan2`, `finger` | [Touch](#commands-touch) |
| Press keys, enter text | `key`, `type`, `focus`, `cmd`, `keys`, `keydown`, `keyup`, `commit`, `preedit` | [Keyboard and text](#commands-keyboard-and-text) |
| Let time pass | `wait`, `wait busy`, `wait real`, `sync` | [Waiting](#commands-waiting) |
| Check the result | `expect`, `expect_warn`, `expect_nowarn` | [Checks](#commands-checks) |
| Work with windows, size and theme | `window`, `size`, `scale`, `theme`, `style`, `close`, `movewin`, `resizewin`, `activate`, `screen` | [Windows, size and theme](#commands-windows-size-and-theme) |
| Save or print something | `shot`, `dump`, `print`, `bench`, `quit` | [Output](#commands-output) |
| Drag and drop | `drop`, `dragover`, `dragleave`, `dragout` | [Drag and drop](#commands-drag-and-drop) |
| Clipboard | `clip` | [Clipboard](#commands-clipboard) |
| Play the system, sensors, game pads | `system`, `sensor`, `location`, `pad` | [System and devices](#commands-system-and-devices) |
| Test the output of the graphics card | `gpu` | [GPU output](#commands-gpu-output) |
| Use the inspector | `inspect` | [Inspector](#commands-inspector) |
| Act like a screen reader | `a11y` | [Chapter 19](#19-accessibility-screen-readers) |
| Answer permission questions | `perm` | [PERMISSIONS.md](../../../docs/PERMISSIONS.md) |
| Play an AI agent | `agent` | [AGENT_WEB.md](../../../docs/AGENT_WEB.md) |

### Commands: mouse and pen

#### `click`: press a widget

```syntax
click TARGET [BUTTON] [MODIFIER...]
```

Moves the pointer to the middle of the target, then presses and releases the button.

| Argument | Meaning | Default |
|---|---|---|
| `TARGET` | the widget or position | required |
| `BUTTON` | `l` left, `r` right, `m` middle | `l` |
| `MODIFIER` | `shift`, `ctrl`, `alt`, held during the click | none |

```uis
# the normal case
click "Save"

# right button
click #120 r

# Ctrl + click, adds to the selection
click listitem:"Report" ctrl
```

`BUTTON` can also be the whole word: `left`, `right` or `middle`, in upper or lower case. A modifier is always in lower
case, and two modifiers are two words: `ctrl shift`, not `ctrl+shift`.

Any other word after the target makes the command fail with `unknown click option`, and nothing is clicked. `rclick`,
`dblclick`, `move`, `down`, `up`, `drag` and `wheel` do the same and name themselves in the message, for example
`unknown down option`.

#### `rclick` and `dblclick`: right click and double click

```syntax
rclick TARGET
dblclick TARGET [MODIFIER...]
```

`rclick` is the short form for the right button and opens a context menu, for example. `dblclick` clicks
twice with the left button, 50 ms apart.

```uis
rclick listitem:"Report"
click menuitem:"Delete"
dblclick listitem:"Report"
```

#### `move`, `down` and `up`: single steps of the mouse

```syntax
move TARGET
down [TARGET] [BUTTON]
up [TARGET] [BUTTON]
```

| Command | What it does |
|---|---|
| `move` | moves the pointer without a button, for hover effects and tooltips |
| `down` | presses the button, which stays down, at the target or where the pointer is now |
| `up` | releases the button, at the target or where the pointer is now |

`BUTTON` is `l`, `r` or `m` as for `click`, or the whole word `left`, `right` or `middle`. It can stand alone: `down r`
presses the right button where the pointer is now.

```uis
move "Save"
expect "Save" hover

down slider:"Volume"
move 300,80
up
```

While a button is down, the pointer stays with the window of the press, as on the desktop. `move` and `up` over another
window therefore reach the first one, and nothing in the other window reacts until the button is up.

#### `drag`: drag with the button held

```syntax
drag FROM TO [STEPS] [hold MS] [MODIFIER...] [right|middle] [pen P0 P1|eraser P0 P1]
```

Presses at `FROM`, moves to `TO` in small steps and releases there.

| Argument | Meaning | Default |
|---|---|---|
| `FROM`, `TO` | start and end, each a target | required |
| `STEPS` | the number of moves in between, each one takes 16 ms | `8` |
| `hold MS` | keeps still for MS milliseconds before the first move. A dock tab needs this. | `0` |
| `MODIFIER` | `shift`, `ctrl`, `alt`, held the whole time | none |
| `right`, `middle` | another mouse button | left button |
| `pen P0 P1` | draws with a pen. The pressure goes from P0 to P1 percent. | mouse |
| `eraser P0 P1` | the same with the eraser end of the pen | mouse |

```uis
# reorder a list
drag listitem:"A" listitem:"C"

# 20 steps with Shift held
drag 40,40 300,200 20 shift

# rest 300 ms, then move
drag tab:"Log" 600,400 hold 300

# a pen stroke that gets stronger
drag 50,50 250,50 pen 20 90
```

#### `wheel`: scroll

```syntax
wheel TARGET DY [DX] [fine|pixels] [MODIFIER...]
```

| Argument | Meaning | Default |
|---|---|---|
| `TARGET` | where the pointer is | required |
| `DY` | how far to turn. 120 is one notch, a negative value scrolls down. | required |
| `DX` | sideways, right is positive | `0` |
| `fine` | a device with finer steps than one notch, such as a precision touchpad on Windows (`plat::WHEEL_FINE`) | off |
| `pixels` | `DY` and `DX` are DIP, for a device that scrolls by pixels, such as a trackpad (`plat::WHEEL_PIXELS`) | off |
| `MODIFIER` | held during the wheel event, for example `ctrl` to zoom | none |

```uis
# one notch down
wheel list:"Files" -120

# three notches down
wheel list:"Files" -360

# Ctrl + wheel: zoom in
wheel canvas:"Page" 120 ctrl

# a trackpad, 30 DIP
wheel "Bereiche" -30 pixels
```

#### `pointer`: switch to a pen or a finger

```syntax
pointer mouse
pointer pen [P [TX TY]]
pointer eraser [P [TX TY]]
pointer touch
```

Decides what kind of pointer the following mouse commands are.

| Argument | Meaning |
|---|---|
| `mouse` | an ordinary mouse, as at the start |
| `pen`, `eraser` | a pen or its eraser end |
| `touch` | a finger, see [chapter 37](#37-the-finger) |
| `P` | pressure in percent |
| `TX TY` | tilt of the pen |

```uis
pointer pen 60

# a dot with 60 % pressure
click 100,100
pointer mouse
```

#### `motion`: raw mouse movement

```syntax
motion DX DY
```

Reports a raw movement while the app holds the pointer lock (`ui.pointer_lock`, `ui.pointer_motion`), as a
game does for its camera. A script plays the lock as well. Without the lock nothing happens. See
[chapter 39](#39-games-pointer-lock-raw-mouse-motion-key-positions-game-pads).

### Commands: touch

A finger behaves differently from a mouse: it has no hover, it scrolls by swiping, and it can fling a list.
[Chapter 37](#37-the-finger) describes what the widgets do with it.

#### `tap` and `longpress`

```syntax
tap TARGET
longpress TARGET [MS]
```

`tap` puts a finger down and lifts it at once. `longpress` rests for `MS` milliseconds in between, 600 when
you leave it out.

```uis
tap "Save"

# opens the context menu
longpress listitem:"Report"
```

#### `swipe` and `flick`: scroll and fling

```syntax
swipe FROM TO [MS] [hold]
flick TARGET DX DY [MS]
```

Both move a finger at an even speed, with a sample every 8 ms, and lift it at the end. The list keeps the
speed and rolls on. A `wait` afterwards lets it roll out.

| Argument | Meaning | Default |
|---|---|---|
| `FROM`, `TO` | start and end of `swipe` | required |
| `TARGET`, `DX DY` | start of `flick` and how far it goes, in DIP | required |
| `MS` | duration in milliseconds | `300` for `swipe`, `60` for `flick` |
| `hold` | the finger rests 100 ms before it lifts, so nothing rolls on | off |

```uis
# scroll up by 300 DIP, the list rolls on
swipe 200,400 200,100
wait 1000

# the same, but stop exactly there
swipe 200,400 200,100 hold

# a quick flick upwards
flick list:"Files" 0 -200
```

#### `pinch` and `pan2`: two fingers

```syntax
pinch TARGET D0 D1 [MS]
pan2 TARGET DX DY [MS]
```

| Argument | Meaning | Default |
|---|---|---|
| `D0`, `D1` | distance of the two fingers at the start and at the end, in DIP | required |
| `DX DY` | how far both fingers move. They are 80 DIP apart. | required |
| `MS` | duration in milliseconds | `300` |

```uis
# spread the fingers: zoom in
pinch canvas:"Map" 80 240

# move the map with two fingers
pan2 canvas:"Map" 100 0
```

#### `finger`: single steps of a finger

```syntax
finger [N] down TARGET [age MS]
finger [N] move TARGET [age MS]
finger [N] up [age MS]
finger [N] cancel
```

The finger stays down across other commands. `N` is its number, `0` when you leave it out. Use a second
number for a second finger. `cancel` means that the system took the finger away, for a gesture of its own.
`age` says that the app gets the step late: it happened `MS` milliseconds ago. From 8191 on it means "that long ago or
longer", because a platform can tell no more. See also [`wait busy`](#wait-busy-let-the-app-be-busy).

```uis
finger down slider:"Volume"
finger move 300,80
expect slider:"Volume" pressed
finger up

# a tap that waited for a second is still a tap
finger down button:"Save" age 1000
finger up age 940
```

### Commands: keyboard and text

#### `key`: press keys

```syntax
key CHORD...
```

Presses and releases one key or key combination after the other.

```uis
key ctrl+s

# three keys, one after the other
key tab tab enter
key ctrl+shift+f3
```

The keys you can use:

| Group | Names |
|---|---|
| Letters and digits | `a` to `z`, `0` to `9` |
| Modifiers in front | `ctrl+`, `shift+`, `alt+` |
| Editing | `enter`, `esc`, `tab`, `space`, `backspace`, `delete`, `insert` |
| Moving | `left`, `right`, `up`, `down`, `home`, `end`, `pgup`, `pgdn` |
| Function keys | `f1` to `f12` |
| Punctuation | `[`, `]`, `,`, `.`, `-`, `+`, `/`, also `plus` and `minus` |
| Number block | `num0` to `num9`, `numadd`, `numsub`, `nummul`, `numdiv`, `numdec` |
| Others | `alt`, `apps` (the menu key), `shift`, `ctrl` |

Every key gets a pass of its own, as the platform delivers it, and the character of the US layout
(`KeyEvent::ch`).

#### `type`: enter text

```syntax
type "TEXT"
```

Types the text character by character into the widget with the focus. `\n` presses Enter. The text can be
as long as a script line, 16 KiB.

```uis
click textbox:"Name"
type "Anna Schmidt"
key enter
```

#### `focus` and `cmd`: shortcuts

```syntax
focus TARGET
cmd ID [ARG]
```

| Command | What it does |
|---|---|
| `focus` | gives a widget the keyboard focus and shows the focus ring |
| `cmd` | runs the command with this number, as if the user had chosen its menu item. `ARG` is passed along. |

#### `keys`: faster than the frames

```syntax
keys [N] CHORD...
```

Sends the keys `N` times over, all within one single pass of the window. This is how it looks when someone
types faster than the app draws, or when a tool window hands on its keys.

#### `keydown` and `keyup`: hold a key

```syntax
keydown CHORD [OPTION...]
keyup CHORD [OPTION...]
```

The key stays down until `keyup`. `shift`, `ctrl` and `alt` also stay held for all commands in between.
A second `keydown` of the same key is an auto-repeat.

| Option | Meaning |
|---|---|
| `left`, `right`, `numpad` | where the key is: the left or right one of two, or on the number block |
| `char "c"` | the character of another keyboard layout. Without it, the US layout decides. |
| `char none` | the key makes no character |
| `dead` | a dead key, such as an accent |
| `code N` | the position of the key as a USB HID usage number (`KeyEvent::code`) |
| `scan N` | the platform's scancode as it is |

```uis
keydown shift
click listitem:"A"

# selects A to D
click listitem:"D"
keyup shift

# Ctrl and + on a German keyboard
keydown ctrl++ char "+"
```

The app sees all of this with `ui.key_event_take`.

#### `commit` and `preedit`: input methods

```syntax
commit "TEXT" [N]
preedit "TEXT" [CURSOR]
```

Input methods for Chinese or Japanese, and on-screen keyboards, do not send single keys.

| Command | What it does |
|---|---|
| `preedit` | shows a text that is still being composed (`ui.ime_preedit`). `CURSOR` is a byte offset, by default the end. An empty text ends it. |
| `commit` | inserts the finished text. With `N` it is repeated N times as one long commit. |

### Commands: waiting

A script runs on a virtual clock. It moves only when a command moves it, however long your computer needs. Besides the
commands below these are gestures that take time, such as `dblclick`, `drag`, `longpress` and `swipe`. That is why a script behaves the same on every run.

| Command | Use it when |
|---|---|
| `wait MS` | an animation, a timer or a delay in the interface has to finish |
| `sync` | your app loads something in the background and you need the result |
| `wait busy MS` | the app shall stall, as with a slow frame |
| `wait real MS` | threads of your own need real time to work |

#### `wait`: move the virtual clock

```syntax
wait MS
```

Moves the clock forward in steps of 16 ms, one frame each. Timers fire and animations run. Nothing else
happens in the meantime, so the result is always the same.

```uis
click "Show details"

# let the animation finish
wait 300
expect "Details" exists
```

#### `sync`: wait for background work

```syntax
sync [MS] [soft]
```

Waits until no background job is left: async tasks, the spell checker, and jobs you announce with
`sync_hook_set`.

| Argument | Meaning | Default |
|---|---|---|
| `MS` | the longest time to wait, in real milliseconds. Reaching it is a failure. | `10000` |
| `soft` | reaching the time is no failure. A note is printed, and the checks after it decide. | off |

The virtual clock stands still meanwhile, so timers of the app do not fire during `sync`.

```uis
click "Load"
sync
expect text:"42 entries" exists
```

#### `wait busy`: let the app be busy

```syntax
wait busy MS
```

The virtual clock jumps by `MS` milliseconds, as when one frame of the app takes that long. There are no frames in
between. Timers and animations that are due by then come with the next command that lets time pass. Input from that
time follows with its `age`:

```uis
finger down button:"Save"
wait busy 1000

# the finger lifted 60 ms after it came down
finger up age 940
```

#### `wait real`: let real time pass

```syntax
wait real MS
```

MS milliseconds of real time pass while threads of the app work, for example an engine with threads of its
own. Their wake-ups (`plat::wake`) reach `App::command` as `UIC_WAKE`. The virtual clock follows the real
one, so timers fire as well.

> **Note:** Such a test does not run the same way every time. Check only what holds however long the threads
> took, or use `sync` with a hook first.

### Commands: checks

`expect` compares the app with what you expect. When it does not match, the line `FAIL` says what was found
instead, and the script goes on.

#### `expect TARGET STATE`: the state of a widget

```syntax
expect TARGET STATE
```

| State | Opposite | Meaning |
|---|---|---|
| `exists` | `missing` | the widget is there |
| `enabled` | `disabled` | it can be used |
| `checked` | `unchecked` | a check box, radio button or switch is on |
| `selected` | `unselected` | a list row or tab is selected |
| `focused` | `unfocused` | it has the keyboard focus |
| `open` | `closed` | a combo box, menu or tree node is open |
| `pressed` | `unpressed` | it is held down |
| `hover` | `nohover` | the pointer is above it |

```uis
expect "Save" disabled
click checkbox:"Accept"
expect checkbox:"Accept" checked
expect "Save" enabled
```

#### `expect TARGET ...`: value, text and position

```syntax
expect TARGET value N
expect TARGET value MIN..MAX
expect TARGET max N
expect TARGET text "TEXT"
expect TARGET rect X Y W H
```

| Check | Meaning |
|---|---|
| `value N` | the value is exactly N, of a slider or a progress bar for example |
| `value MIN..MAX` | the value lies in this range |
| `max N` | the largest possible value is N |
| `text "TEXT"` | the label is exactly this text. Useful with an id. |
| `rect X Y W H` | position and size in DIP. A `*` accepts any value. |

```uis
expect slider:"Volume" value 40..60
expect #210 text "Ready"

# only the height matters
expect "Save" rect * * * 36
```

#### `expect token`, `expect pixel`, `expect same`: colours and pictures

```syntax
expect token NAME #RRGGBB
expect pixel X Y #RRGGBB
expect same FILE.png [X Y W H]
```

| Check | Meaning |
|---|---|
| `token` | a colour of the theme, such as `bg` or `accent_text`. `#AARRGGBB` works too. |
| `pixel` | the colour that is drawn at this point of the main window |
| `same` | the main window looks exactly like an earlier `shot`. With `X Y W H` only this part is compared; the shot must have the same cut-out. |

```uis
shot build/before.png
click "Bold"
click "Bold"

# on and off again: nothing may be left over
expect same build/before.png
```

#### `expect theme` and `expect style`

```syntax
expect theme "NAME"
expect theme none
expect theme error "TEXT"
expect theme error none
expect style NAME
```

The app theme in use, the error of the last `theme file` (it has to contain `TEXT`), and the style in use.

#### `expect window`: secondary windows

```syntax
expect window ID STATE
expect window ID rect X Y W H
```

| State | Meaning |
|---|---|
| `open`, `visible`, `closed` | the window is shown or not |
| `active` | it is the active window |
| `modal` | it blocks the others |
| `keys` | key presses go to it now. A tool window borrows them after F6 or Ctrl+F6, see [chapter 27](#27-keyboard-operation). |
| `fullscreen`, `windowed` | it fills the screen or not |

`ID` is the window's number or `main`.

#### `expect_warn` and `expect_nowarn`: warnings

JFLib prints a line `UIWARN` when an app does something questionable, for example when it uses an id twice.
Two commands without arguments look for it:

| Command | It holds when |
|---|---|
| `expect_warn` | such a warning came since the last check |
| `expect_nowarn` | no warning came since the last check |

> **Tip:** `expect_nowarn` is a good last line for every script.

#### More checks

Each of these looks at what happened since the last check of the same kind.

| Check | Meaning |
|---|---|
| `expect sound KIND` | the last sound of `ui.beep` or `ui.dialog_sound`: `default`, `information`, `warning`, `error`, `question`, `notify`, or `none`. A script does not play them, see [chapter 33](#33-sound-streams-short-sounds-the-systems-sounds-the-microphone). |
| `expect keyboard shown`, `expect keyboard hidden` | whether a finger asked for the on-screen keyboard |
| `expect scrollcopy [N]` | at least N frames (default 1) moved their pixels by a scroll copy instead of drawing them, see [chapter 5](#5-widgets) |
| `expect scrollcopy none` | no frame did |
| `expect wm REQUEST` | what the title bar or the edge of the window asked the window manager for |

A script only records what the window manager is asked for. The requests of `expect wm` are:

| Request | Meaning |
|---|---|
| `none` | nothing was asked for |
| `move` | move the window |
| `menu` | show the window menu |
| `minimize`, `maximize`, `restore`, `close`, `lower` | the buttons and the clicks on the title bar |
| `resize EDGE` | resize at the edge `n`, `s`, `w`, `e` or the corner `nw`, `ne`, `sw`, `se`. These are physical directions, not mirrored in right-to-left layouts. |

### Commands: windows, size and theme

#### `size`, `scale`, `theme` and `style`: change the surroundings

```syntax
size W H
scale PERCENT [window ID]
theme dark|light|contrast
theme file PATH
theme none
style NAME
```

| Command | What it does |
|---|---|
| `size` | gives the main window a new size in DIP |
| `scale` | changes the display scale of the main window, or of one window |
| `theme dark`, `light`, `contrast` | switches to dark, light or high contrast |
| `theme file` | loads an app theme from a file. An error is printed and remembered, and the old theme stays. |
| `theme none` | switches the app theme off |
| `style` | uses another linked style, see [chapter 34](#34-app-themes-and-the-style-at-run-time) |

```uis
theme dark
scale 150
shot build/dark150.png
```

#### `window`: look into one window

```syntax
window ID
window main
window any
```

From here on, targets are only searched in this window. `window any` searches everywhere again.

```uis
window 2
click "Apply"
window any
```

#### Move, resize and close windows

```syntax
movewin ID X Y
resizewin ID W H
activate ID
close window ID
```

The *user* moves, resizes, activates or closes the window here. The app gets the same events as from a
real desktop.

#### `screen`: a virtual monitor

```syntax
screen X Y W H
screen off
```

Popups turn around at the edge of the screen. This command gives all windows a monitor to test that. The
numbers are its work area in DIP, seen from the client area of the main window. Without it, popups of
secondary windows use the main window as their screen. Example: `apps/gallery/tests/popup_edges.uis`.

### Commands: output

#### `shot`: save a picture

```syntax
shot FILE.png [window ID|desktop] [X Y W H]
```

| Argument | Meaning | Default |
|---|---|---|
| `FILE.png` | the file to write | required |
| `window ID` | another window | main window |
| `desktop` | all windows and popups on a virtual desktop, also popups outside their window | off |
| `X Y W H` | only this part, in DIP | everything |

```uis
shot build/all.png
shot build/toolbar.png 0 0 800 48
shot build/menu.png desktop
```

> **Tip:** Look at the pictures. Check light and dark, and 150 % scale as well.

#### `dump`, `print` and `quit`

```syntax
dump [FILE]
print TEXT
quit
```

`dump` prints [the widget tree](#the-widget-tree) or writes it into a file. `print` prints a line. `quit` ends
the script early.

#### `bench`: measure frame times

```syntax
bench N
bench N anim [MAX_US]
bench N drag FROM TO [right|middle] [MODIFIER...] [MAX_US]
bench N wheel TARGET DY [MODIFIER...] [MAX_US]
bench N key CHORD [MAX_US]
bench N type "TEXT" [MAX_US]
```

| Form | What is measured |
|---|---|
| `bench N` | building, drawing completely and drawing an unchanged frame, N times each |
| `anim` | N frames, 16 ms apart, while something moves by itself |
| `drag` | the N moves of a drag. Every other run drags back. |
| `wheel` | N wheel events, by turns `DY` and `-DY` |
| `key`, `type` | N times this key or this text |

The moving forms measure the passes and the drawing of each frame with the real clock. They print mean,
drawing time, median and maximum in microseconds. With the limit `MAX_US` it becomes a test: a run passes
when its median is at most `MAX_US`. There are up to three runs, so a busy machine does not spoil the
result.

```uis
# 30 frames per second must be possible
bench 300 anim 33000
bench 60 wheel list:"Files" -120 16000
```

[Drawing errors and speed](#drawing-errors-and-speed) explains how to choose the limit.

### Commands: drag and drop

These commands play the other side: another program that drags something into your app, or the desktop that
takes something your app drags out. [Chapter 7](#7-dialogs-windows-title-bar-files) describes drag and drop in
code.

#### `drop`: something is dropped on the app

```syntax
drop X Y FILE...
drop X Y [files FILE...] [text "TEXT"] [html "TEXT"] [url URL] [image FILE] [copy|move|link] [sync] [allows EFFECT...]
drop X Y self
```

| Argument | Meaning |
|---|---|
| `X Y` | where it is dropped, in DIP. The window is the one set with `window`. |
| `FILE...` | files. Without a drop target at this place, the app gets `UIC_DROP`. |
| `text`, `html`, `url`, `image` | other content; `image` takes a picture file |
| `copy`, `move`, `link` | the effect the platform delivers |
| `sync` | the platform answers the source right at the drop, as macOS does. `ui.drop_defer()` then says false. |
| `allows EFFECT...` | the effects the source allows, given with the drop, as on Windows. Without it, those of the `dragover` before count, else all. In code: `ui.drag_allowed()`. |
| `self` | the app's own drag, which had left the window, comes back |

```uis
drop 200 150 build/a.png build/b.png
drop 200 150 text "Hello" copy
drop expect copy
```

#### `drop expect`: what was answered

```syntax
drop expect copy|move|link|none|pending
```

The answer the source of the last drop got. `none` means that it was not taken. `pending` means that the
answer still waits, because the app called `ui.drop_defer`. Otherwise it is the effect of the drop, or the
one given to `ui.drop_finish`.

#### `dragover` and `dragleave`: a drag hovers over the app

```syntax
dragover X Y [files] [text] [url] [html] [image] [copy] [move] [link]
dragover expect copy|move|link|none [ctrl] [shift]
dragleave
```

| Command | What it does |
|---|---|
| `dragover X Y` | another program's drag hovers there. Name what it carries (default `files`) and which effects its source allows (default `copy` and `move`). |
| `dragover expect` | checks what the platform would answer now, as the pointer shows it. The target decides with `drop_effect_set`. `ctrl` and `shift` are held keys. |
| `dragleave` | the drag leaves the window again |

#### `dragout`: the app drags something out

```syntax
dragout expect none
dragout expect text "TEXT"
dragout expect html "TEXT"
dragout expect url "URL"
dragout expect files N
dragout expect image
dragout expect kinds N
dragout end copy|move|link|none
```

`dragout expect` checks what the app handed to the platform when its drag left the window.

* `files N` is the number of files, `kinds N` the bit mask of all kinds.
* `dragout end` is the platform's answer.

### Commands: clipboard

A script has a clipboard of its own. It never touches the real one.

| Command | What it does |
|---|---|
| `clip text "TEXT"` | puts a text into the clipboard |
| `clip utf8 FILE` | the exact text of a file, up to 4 MiB, including its line ends |
| `clip file FILE` | a picture |
| `clip dib FILE` | a picture in the format of Windows (DIB) |
| `clip data FORMAT FILE ...` | up to four formats at once: pairs of `text`, `html`, `rtf` or `docx` and a file |
| `clip clear` | empties it |
| `clip save FILE` | writes the picture into a file; `clip save FILE bmp` as BMP |
| `clip save FILE FORMAT` | writes the exact bytes of `text`, `html`, `rtf` or `docx` |
| `clip expect KIND` | checks what is in it |

What `KIND` can be:

| Kind | It holds when |
|---|---|
| `none` | the clipboard is empty |
| `text` | it holds text |
| `text-only` | it holds text and nothing else, no picture and no rich format |
| `image`, `png` | it holds a picture, or one as PNG |
| `html`, `rtf`, `docx` | it holds this format |

```uis
click textbox:"Name"
key ctrl+a ctrl+c
clip expect text
clip text "Replacement"
key ctrl+v
expect textbox:"Name" exists
```

### Commands: system and devices

#### `system`: events of the operating system

| Command | What happens |
|---|---|
| `system focus in`, `system focus out` | the app gets or loses the keyboard (`UIC_ACTIVE`) |
| `system suspend`, `system resume` | the computer goes to sleep or wakes up (`UIC_SUSPEND`) |
| `system background`, `system foreground` | a hidden browser tab, or `onStop` and `onStart` on Android |
| `system session-end` | the user signs out |
| `system settings WHAT` | the user changed a system setting: `theme`, `locale`, `contrast`, `fonts`, `monitors`, `other`, or a number |
| `system fullscreen on`, `system fullscreen off` | the platform switched the full screen mode, optionally followed by a window id |
| `system hotkey ID` | a global shortcut was pressed (`UIC_HOTKEY`) |
| `system pick RRGGBB`, `system pick cancel` | the user's answer while a colour is picked from the screen (`UIC_PICK`, a picker with `CP_PIPETTE`) |
| `system browser STATUS` | what `ui.default_browser()` answers from now on: `default`, `other` or `unknown` |
| `system env NAME VALUE` | sets a variable `jfgui_*` for this run. The value `-` removes it. |

Shortcuts, colour picking and the default browser belong to
[chapter 21](#21-desktop-integration-keeping-awake-autostart-taskbar-file-types-recent-files-monitors-global-shortcuts-the-screen).
Some details:

* A script never asks the real system for the default browser. At first the answer is `other`.
* After `system browser` the app loses the keyboard and gets it back (`UIC_ACTIVE` 0 and 1, or only 1 when it
  was not active). It looks like a visit to the system's settings, so an app that remembers the status reads
  it again.
* After a variable for a system setting, send `system settings` too, so that the app notices.
  `jfgui_CSD` takes effect with the next pass.
* `system env jfgui_FONT_FALLBACK 1` allows system fonts for missing characters from here on, see
  [chapter 11](#11-styles-theme-fonts).

#### `sensor`: movement sensors

```syntax
sensor accel|gravity|gyro|magnet X Y Z [ACCURACY]
sensor rot X Y Z W [abs|rel]
sensor none NAME|all
sensor expect NAME off|waiting|running|paused|denied|unavailable
```

Delivers a reading to `plat::sensors`, as the device would. From then on the sensor exists. A sensor the app
has stopped delivers nothing. `none` removes a sensor, `expect` checks its state. See
[chapter 36](#36-sensors-and-location-platsensors).

#### `location`: the position of the device

```syntax
location LAT LON [ACC ALT SPEED BEARING]
location age MS
location searching|denied|off|none
location expect off|searching|fix|paused|denied|disabled|unavailable
```

| Command | Meaning |
|---|---|
| `location LAT LON ...` | a position, with accuracy, altitude, speed and direction. A `-` means that the device does not say. |
| `location age MS` | how old the position is |
| `location searching`, `denied` | the device is still searching, or the user refused |
| `location off` | the user switched location off in the system |
| `location none` | there is no location service, as at the start of a script |

#### `pad`: game pads

```syntax
pad connect N [xbox|playstation|nintendo|other] [NAME]
pad disconnect N
pad press N BUTTON [VALUE]
pad release N BUTTON
pad axis N lx|ly|rx|ry VALUE
```

| Argument | Meaning |
|---|---|
| `N` | the number of the game pad, from 0 |
| `BUTTON` | `a`, `b`, `x`, `y`, `lb`, `rb`, `lt`, `rt`, `back`, `start`, `ls`, `rs`, `up`, `down`, `left`, `right`, `home` |
| `VALUE` of `press` | how far it is pressed, 0 to 1 (default 1) |
| `lx`, `ly`, `rx`, `ry` | the axes of the left and right stick. The value goes from -1 to 1; right and down are positive. |

The app sees this with `ui.gamepads` and gets `UIC_GAMEPAD`, see
[chapter 39](#39-games-pointer-lock-raw-mouse-motion-key-positions-game-pads).

```uis
pad connect 0 xbox
pad press 0 a
pad release 0 a
pad axis 0 lx 0.5
```

### Commands: GPU output

Only needed when you work on the output through the graphics card itself. These commands open real windows
and work on Windows and on Linux with a GPU. Elsewhere the script prints `SKIP` once and goes on. The words
used here are explained in [GPU.md](../../../docs/GPU.md), "Ausgabe der UI".

| Command | What it does |
|---|---|
| `gpu on` | shows real windows through the swapchain, without activating them. Every presented image is read back and compared with the framebuffer, and each input is drawn at once. |
| `gpu on fast` | the same without reading back, for measurements |
| `gpu off` | back to a run without windows |
| `gpu wait [MS]` | waits until the windows are on the swapchain again |
| `gpu hold MS` | real time passes and the windows stay as they are, so that you can look from outside |
| `gpu lose` | the graphics device behaves as if it were lost |
| `gpu print` | prints the state |
| `gpu budget BYTES` | how much memory image textures may take |
| `gpu tilebudget BYTES` | how much memory canvas tiles may take |
| `gpu settle` | every canvas goes back to the picture of the CPU |
| `gpu shot FILE` | saves the image the window presents now, including the tiles during a gesture. (`shot` saves the framebuffer.) |

A canvas stays on its tiles until `gpu settle` or `gpu expect same`.

**Checks** start with `gpu expect`. Those marked with (*) count since the last check of the same kind.

| Check | It holds when |
|---|---|
| `gpu`, `cpu` | the window is on the swapchain, or on the CPU path |
| `same` | every canvas is settled, every window presents once more, and it is right byte for byte |
| `window` | the content of the window equals the framebuffer (the CPU path) |
| `screen` | the composed screen equals the framebuffer. A covered window is only a note. On X11 it is what the server holds. On Wayland it is always a note, because no program may read a window there. |
| `upload N` | at most N bytes were uploaded (*) |
| `base N` | at most N of them went to the base texture (*) |
| `raster N` | at most N pixels of the base layer were drawn (*) |
| `layers N` | N layers above the base have a texture |
| `images N` | N image textures exist |
| `apart N` | N canvases come from tiles |
| `tiles N` | N tiles exist |
| `fills N` | at most N tiles were drawn (*) |
| `nodiff` | no pixel of a tile differed from the CPU's since the last `same` or `nodiff` |

### Commands: inspector

The live inspector can be tested without a window too. [Chapter 30](#30-live-inspector) describes the inspector
itself and shows a complete script.

**Open and select**

| Command | What it does |
|---|---|
| `inspect on`, `inspect off` | opens or closes it |
| `inspect arm` | switches its hot keys on |
| `inspect pick` | starts picking a widget with the pointer |
| `inspect select TARGET` | selects a widget |

**Edit** (development builds)

| Command | What it does |
|---|---|
| `inspect set KEY VALUE` | changes a theme token, accent, radius, spacing, height, text size, font, mode, style, language or scale |
| `inspect reset [KEY]` | takes back one change or all |
| `inspect undo`, `inspect redo` | undoes and redoes |
| `inspect save PATH` | writes the theme file |
| `inspect list` | copies the list of changes to the clipboard |
| `inspect do click` | clicks the selected widget. Also `drag DX DY`, `value N`, `type "TEXT"` and `cmd ID`. |

**Sources** (development builds)

| Command | What it does |
|---|---|
| `inspect editor "COMMAND"`, `inspect editor none` | sets the editor for this run. A script never starts the user's own editor. |
| `inspect open` | "Im Editor öffnen" (open in the editor) for the selected widget |
| `inspect open dry` | only builds the command line and checks the permission, and starts nothing |

**Checks** start with `inspect expect`:

| Check | It holds when |
|---|---|
| `open` | the inspector is open |
| `idle`, `same` | a closed inspector did no work, and the app's picture is unchanged |
| `selected TARGET`, `selector "TEXT"` | this widget is selected, or this is its target for scripts |
| `changes N`, `value KEY "TEXT"`, `list "TEXT"` | the number of changes, one value, the list |
| `source "PREFIX"`, `source none`, `sources "PREFIX"` | the file and line where the app called the widget |
| `opened "TEXT"`, `opened none` | the command line that was opened |
| `note "TEXT"`, `note none` | the note below the source |

### Real windows and other systems

Scripts run without a window. Some things only show in a real one: focus, the system's title bar, the
graphics card. This section is about those.

#### Pictures of real windows

```sh
python tools/wincap.py build/win/NAME.exe --out cap.png                     # Windows
python tools/wslcap.py --title T --out cap.png -- build/linux/NAME          # Linux through WSL
```

An app that saves its settings when a real window closes needs a settings folder of its own for every such
run, so that a test does not change yours. JFPainter has the option `--config build/<name>/cfg` for this.

#### Linux programs from Windows

Linux programs run through WSL:

```sh
wsl.exe -d Ubuntu-24.04 --cd <repo> -e ./build/linux/NAME --script apps/NAME/tests/x.uis
wsl.exe -d Ubuntu-24.04 --cd <repo> -e env jfgui_BACKEND=x11 ./build/linux/NAME ...   # with X11
```

#### Popups at the edge of the screen

[`screen`](#screen-a-virtual-monitor) tests this in a script. For real windows there are:

| Tool | What it checks |
|---|---|
| `tools/wincheck.py popups\|edges` | Windows |
| `tools/x11check.py popups\|edges --backend x11\|wayland` | Linux |
| `tools/wlproxy/popflip.py` | a Wayland compositor that moves popups |

> **Note:** `UIC_EXIT` is never sent in runs with `--script` or `--shot`.

#### Android

Android tests need an emulator or a device, so they are not part of the normal suite. `--serial S` names the
device.

| Test | What it checks |
|---|---|
| `android_files.py --serial S --apk APK` | files: internal storage across a restart, the system's file picker (answered through UiAutomation), `content://`, the clipboard |
| `android_back.py --serial S` | Back as a key and as a gesture, and the window in tablet sizes. `--no-resize` leaves the size of a real phone alone. |
| `apps/inputtest/tests/android_keys.py --serial S` | the keys of a hardware keyboard, which Android's `uinput` tool plugs in: every key, held keys, AltGr and dead keys of the German layout |
| `apps/inputtest/tests/android_pointer.py --serial S` | mouse, pen and touchpad, plugged in the same way: every button, the wheel, the pointer's shape, pressure and tilt, two-finger scrolling, the captured mouse |
| `apps/inputtest/tests/android_pads.py --serial S` | game pads, plugged in the same way: an Xbox pad, a Switch pad, one Android does not know, a joystick; two at a time, unplugging, going to the background |
| `android_sensors.py --serial S` | sensors and location. Works with a real phone too and tells you what to do. |
| `android_gpu.py --serial S` | output through the GPU: the swapchain, its life cycle, the fallback |
| `apps/gputest/tests/android.py --serial S` | `gputest` as a program for `adb shell` |
| `python tools/android_console.py APP --serial S [-- ARGS]` | a program without a user interface |
| `python tools/android_ci.py` | all of it, on an emulator of its own, as the workflow `android.yml` does on GitHub |

The first three lie in `apps/androidGallery/tests/`, so the first one is started with
`python apps/androidGallery/tests/android_files.py`. With `jfgui_TEST_ANDROID=S` the suite runs the two GPU tests and `android_ci.py`'s runs as well.

**Programs without a user interface** (`coretest`, `plattest`, `asynctest`) are built twice: as a program for
`adb shell` and as a test APK. `android_console.py` runs them both ways. The APK runs in the process of an app,
with the system's seccomp filter ([ANDROID.md](../../../docs/ANDROID.md), AN0). An app that has an APK builds this way with
`jfgui_ANDROID_CONSOLE=1`; `apps/jfWord/tests/android.py` runs its self-test and scripts like that.

**The on-screen keyboard** is tested through a real `GalleryInputConnection`. Never use `adb shell input text`
for this: it sends keys and misses everything the keyboard does differently.

| Instrumentation | What it tests |
|---|---|
| `GalleryInstrumentation` | text boxes |
| `GalleryOwnImeInstrumentation` | a field the app draws itself |
| `JfWordImeInstrumentation` | `textbox_surface` in jfWord |

More in [apps/androidGallery/README.md](../../../apps/androidGallery/README.md).

### Drawing errors and speed

#### Missed pixels: `--verify-dirty`

JFLib redraws only what has changed. If a widget reports the wrong area, old pixels stay on the screen. With
`--verify-dirty` every partial redraw is compared with a full one, and missed pixels are reported with their
bounding box.

```sh
target/debug/notes --script tests/smoke.uis --verify-dirty
```

Run every new script this way once. `build_rs.py test` does not add the option by itself. Three things to
know:

* Checked frames use a scroll copy whenever they can, so a script that scrolls tests those as well.
  `jfgui_DEBUG=1` prints each copy.
* A frame is drawn after each input event. A view copies from the second frame that moves it.
* `bench N anim` draws the frames of smooth scrolling.

#### Frame times: `bench`

The moving forms of [`bench`](#bench-measure-frame-times) measure with the real clock. With `--verify-dirty` the
comparison happens after the measured part, so it does not count.

Choose the time a frame may take as the limit, for example 33000 µs for 30 frames per second. Do not take
today's measured value: the median and the three runs help against a busy machine, but not against a limit
that is too tight. A complete example is `tests/perf.uis` of JFNetworker: 500 devices and 800 cables at
1920 x 1080, with 300 frames of movement, panning, zooming and a drag.

#### Fast input on Linux

`python tools/keyburst.py [--keys N]` tests that no key gets lost. It puts a proxy between
`linuxtest --test burst` and WSLg's X server or compositor. The proxy writes N key presses in one go, once
while the backend waits for a reply and once while it waits for events. All of them must arrive, in order.

### How frames reach the screen

Background knowledge: you need this section only when you work on JFLib's output itself, or when you call
`plat::win_present` yourself.

#### Through the graphics card

This is the default on Windows, Linux and Android. `jfgui_GPU=0` turns it off. The changed rectangles go
into a texture, and a swapchain shows it, without ever waiting for the display.

* On Windows the swapchain sits on a child window. On Linux it is dma-bufs on the window itself, through
  JFLib's own Wayland and X11 code, without libwayland or libxcb.
* Each layer above the base has a texture of its own. A popup that closes or moves costs nothing of what
  lies below it.
* Big opaque `draw_image`s that are redrawn again and again become textures. `Ui::fb()` may lack their
  pixels then; `Ui::gpu_settle()` draws them.
* The first frames, every frame while the window is resized, windows after a failure and popups outside
  the window take the way through the CPU.

The code is `lib/ui/gpu_out.rs`. [GPU.md](../../../docs/GPU.md) has more under "Ausgabe der UI", "Ausgabe unter Linux" and
"Ebenen und Bilder".

#### Through the CPU

`plat::win_present(w, frame, rects)` copies the changed rectangles once, straight from the framebuffer
towards the screen. `bench` does not include it.

| System | Where the pixels go |
|---|---|
| Windows | into a copy that the window keeps (a DIB section), then with BitBlt to the screen, batched with `GdiFlush`. `WM_PAINT` repaints from this copy. |
| X11 | into one of two MIT-SHM segments, then `ShmPutImage`. Each segment holds a whole frame and knows where it is out of date; the segment of the last put is tried first. Expose reads that one. |
| Wayland | into a free `wl_shm` buffer that waits for its commit (the frame callback) |
| Browser, Android | the bytes B, G, R, x become R, G, B, A while they are copied. The host copies the rows into one buffer per frame: the page's ImageData or Android's Bitmap. |

Only when every segment or buffer is busy do the changes wait in an image in between. In the browser and on
Android a window that fills the canvas and has no popups *is* the canvas, so nothing is composed.

On Windows, X11 and Wayland large copies are spread over the worker threads: from 1 MB on in bands of rows,
from 12 MB on also with streaming stores past the caches. A 4K frame has 32 MB. Smaller copies stay on the
UI thread. The thresholds are `gfx::COPY_PAR_MIN` and `COPY_STREAM_MIN`, the code is
`lib/plat/present_copy.rs`.

> **Note:** Pixels outside the rectangles must still be what the last present of that window showed. The
> rectangles of the UI cover every change, and `--verify-dirty` checks it.

#### Measure and check it

| Tool | What it does |
|---|---|
| `plat::present_time()` | the sum of the time spent there |
| `plattest --test present-bench [--size WxH]` | measures a 4K frame in a real window (the whole frame, a caret, a line of text, 20 blocks, a band) and the copy alone |
| `linuxtest --test pbench [--size WxH] [--gap MS]` | the time per frame (the whole frame, two boxes, a quarter, 40 rectangles) on Windows, X11 and Wayland |
| `linuxtest --test pcheck` | reads the presented pixels back and compares them |
| `node tools/tests/web_present.mjs BUILD [--base OLD]` | measures the browser worker and compares canvas and framebuffer in Chromium and Firefox |
| `GalleryPresentInstrumentation` | the same for Android, in `apps/androidGallery` |

`pcheck` reads the window's DC on Windows, `GetImage` on X11 and the committed `wl_shm` buffer on Wayland. It
does so after partial presents, frames back to back, hiding and showing, minimizing, `WM_PAINT` and a new
size. On Linux choose the way with `jfgui_BACKEND=x11|wayland` and `jfgui_X11SHM=fd|sysv|off`.

### Checks for work on JFLib itself

These commands run in the JFLib repository:

```sh
python build_rs.py test --quick --test-jobs 1   # the scripts one after the other
python build_rs.py check                        # the rules lint, then Clippy over the library
python build_rs.py check --quick                # the rules lint alone
python tools/gendoc.py --check                  # docs/API.md matches the doc comments
python build_rs.py api-diff                     # the public API since the last release (VERSIONING.md)
python build_rs.py i18n [APP]                   # the catalogues: missing, untranslated, unused texts
```

#### Clippy

`check` runs `cargo clippy` over the library crates of each target. `--target` chooses one. The default is both
targets on Windows and the machine's own elsewhere, and Linux is checked in both its builds.

* Only the groups `correctness` and `suspicious` are on, as errors.
* Three lints that name an idiom of this code are off everywhere. `CLIPPY_OFF` in `build_rs.py` lists them
  with the reasons.
* A place that is right as it stands gets `#[allow(clippy::NAME)]` and a comment that says why.
* No build and no `test` runs Clippy. The first run takes minutes per target, later ones seconds.

#### Parity with the assembly version

Some apps also exist as an older version in assembly. It is not part of this repository.
`build_rs.py test` looks for it in a folder `legacy/` beside the checkout. Without that folder it skips the comparison. `python tools/parity.py app NAME` runs both versions and compares them:
pixels, dumps, output and exit codes. It takes pictures in light and dark at 100 and 150 %, and runs every
script.

* `apps/NAME/parity.txt` can mark scripts as pending and mask areas of the picture.
* The reference programs lie in `build/rwref`. From a worktree, set `jfgui_REF=<main checkout>/build/rwref`.
* `parity.py ... --style S` compares another style ([STYLES.md](../../../docs/STYLES.md)).

#### Check tools of the library

`tools/*_check.py` test codecs, kernels and effects against the Rust build with `--out build`. Among them are
`codec_check`, `png_check`, `jxl_check`, `blend_check` and `fx_check`.

`python tools/diffcheck.py TOOL` also compares every result byte for byte with the assembly build.

## 13. Pitfalls

This chapter collects mistakes that are easy to make and hard to find. Look here when a click seems to get lost, a picture
does not update or a script cannot write its file.

| What you see | Read |
|---|---|
| clicks get lost, or a click acts on another widget | [Give every widget its own id](#give-every-widget-its-own-id) |
| two windows with the same ids | [Use the same ids in several windows](#use-the-same-ids-in-several-windows) |
| a picture is out of date, the borrow checker complains | [Draw and show pictures](#draw-and-show-pictures) |
| an action happens several times | [Build the frame correctly](#build-the-frame-correctly) |
| the program ends, or a file is not written | [Errors, files and tools](#errors-files-and-tools) |

### Give every widget its own id

Two widgets with the same id in one frame share their hover and press state. Clicks then seem to get lost, or a click on
one acts on the other. This often happens next to widgets that take several ids. An example is a text box below a
segmented control: the segments already use `id + 1 ..`.

* Scripts print a `UIWARN` for an id that two widgets of one pass share, with both positions. So does `jfgui_DEBUG=1`.
* `expect_nowarn` in a script fails on it.

### Use the same ids in several windows

Ids count per window. The same code may build two windows with the same ids, such as the windows of a browser. Each window
keeps a state of its own per id:

| Part | What each window keeps for itself |
|---|---|
| text boxes | caret, selection, undo |
| state slots (`ui.slot(id)`) | the measured size of a box, the scroll position of a view |
| code and rich-text editors | scroll position, find bar, completion list |
| colour and font pickers | the fields, the lists |
| text boxes with `TB_SPELL` | the spell checks and their suggestion menus |
| charts | the drawings, the cursors of line charts |
| dock and window areas | `dock_begin`, `desk_begin` |
| other | the file dialog (`filedlg`), the canvases of `canvas_damage`, the target of the menu key |

So two windows with a dialog box of a fixed id each settle in their own size. The slots go away with the window's state
(`window_destroy`). A panel that floats out into a tool window starts there with fresh slots, scroll positions included.

The scripts `apps/viewtest/tests/perwindow.uis` and `apps/spelltest/tests/windows.uis` test this.

#### What all windows share

* the theme and font size of the code editors
* the spell checker
* the folder a file dialog used last, and `filedlg_paths()`
* the ids of the dock's floating windows: the area's `id + 1 ..`

> **Note:** Two windows whose dock areas float panels need different ids for these areas.

#### Which window a call with an id means

A call that names an id means the window being built, if that window has such a widget. Otherwise it depends on the call.
That is the case outside the passes, in `App::command` or a task, and in a window without the widget:

| Call | Which widget it takes |
|---|---|
| `code_status`, `code_events`, `code_diag` | the one in the first window that has it, the main window first |
| `code_popup_item`, `spell_errors` | the same |
| `code_find`, `code_reveal` | the first editor with this id that is built next |
| `richtext_link` | outside the passes the editor with this id in any window |
| `canvas_damage`, `canvas_gpu_damage` | the canvas with this id in every window |

### Draw and show pictures

#### A canvas shows its change one frame late

`ui.canvas(...)` records the version of the content before you react to the input. When handling the returned `UiInput`
changes the content, bump the version and call `ui.repass()`. Otherwise the renderer, which redraws only changed
regions, shows the change one frame late. `--verify-dirty` reports this.

#### An image does not update

A surface shown with `image`, `draw_image` or a `Draw` object is compared by its version. Bump the version on every
pixel change.

#### The borrow checker complains

`ui.canvas`, `ui.title()` and a few others return borrows of `ui`. Clone or copy the value before the next `ui` call.

#### An overlay spills over its neighbours

Wrap overlays over a canvas in `ui.clip_push(rect)` and `ui.clip_pop()`, so they never cover neighbouring panels. Boxes
placed with `next_rect` are fine next to normal children.

### Build the frame correctly

#### Always close what you open

These calls come in pairs. Call the second one also when the first returned "closed":

| Opens | Closes |
|---|---|
| `flyout_begin` | `flyout_end` |
| `dialog_begin` | `dialog_end` |
| `window_begin` | `window_end` |
| `box_begin` | `box_end` |
| `list_begin` | `list_end` |

#### Keep the work out of `frame`

`frame` may run several times per input event, until the layout has settled. Do structural work in `App::command`, see
[chapter 3](#3-the-model-immediate-mode).

### Errors, files and tools

| Topic | What to know |
|---|---|
| Panics | They end the program with exit code 3 and a crash line on stderr. |
| Decoders | They return `ERR_*` for bad input instead of panicking. |
| Paths on Windows | `/` works everywhere. The file dialog returns `/` too. |
| `shot` and `dump` in a script | They create no folders. `build_rs.py test` creates them for its scripts. For runs by hand create them yourself. |
| Python scripts that patch sources | `Path.write_text` writes CRLF on Windows, so use `write_bytes`. |
| Shell heredocs | They turn `\\n` into newlines. |

## 14. Plugins

JFLib publishes no plugin ABI, the binary interface between an app and its plugins. An app that wants plugins defines its
own. The library helps it to load them safely.

### What the library gives a host

| Part of `plat` | What it does | Source |
|---|---|---|
| the loader | checks a plugin's library before it runs any of its code | `lib/plat/win_lib.rs`, `linux_elfload.rs` |
| the crash guard | wraps the calls into that library and catches a crash there | `lib/plat/plib.rs` |

[PERMISSIONS.md](../../../docs/PERMISSIONS.md), "Plugins", explains how a host limits what its plugins may do.

### An example: JFPainter

JFPainter loads effects, file types and shapes from plugins (DLL or .so). It was called PaintCraft and part of this
repository until November 2026. Now [its own repository](https://github.com/JFLibrary/JFPainter) holds the plugin ABI, the
crate for plugins written in Rust and the plugins themselves. Read there:

* [`plugins/README.md`](https://github.com/JFLibrary/JFPainter/blob/main/plugins/README.md)
* [`docs/PLUGINS.md`](https://github.com/JFLibrary/JFPainter/blob/main/docs/PLUGINS.md)

## 15. Data views and app shells

Business apps are made of a few recurring parts: a navigation pane, a command bar, tables, status badges,
charts, panels the user can move. JFLib brings these parts, so that you only fill them with your data. This
chapter shows them, and also how an app speaks several languages.

| You want to | Read |
|---|---|
| show many rows or a hierarchy | [Tables](#show-rows-in-a-table), [Trees](#show-a-tree) |
| build the frame of an app | [App shell](#build-the-app-shell) |
| let the user arrange panels | [Docking](#let-the-user-dock-panels) |
| draw values | [Small charts](#draw-small-charts), [Line charts](#draw-a-line-chart-over-time) |
| translate an app | [Languages](#languages), [Check the catalogues](#check-the-translation-catalogues) |
| sort, format and phrase texts per language | [Sorting](#sort-and-compare-texts), [Messages](#write-messages-with-placeholders), [Formats](#format-numbers-dates-and-money) |
| support Arabic or Hebrew | [Right to left](#support-right-to-left-languages) |

The parts live in `lib/ui/data.rs`, `shell.rs`, `dock.rs`, `chart.rs`, `notify.rs` and `datepick.rs`. The
console of BackupCraft is the large example in the repository.

Every style draws them. The default painters use the theme tokens, and a style may bring its own through
`StyleData` and `StyleShell`, see [STYLES.md](../../../docs/STYLES.md).

### Show rows in a table

A grid is a table with sorting, columns the user can resize and multiple selection. It is virtualized, which
means that your app emits only the rows the grid asks for.

```rust
let cols = [GridCol::new("Name", 240).flags(GC_FILL), GridCol::new("Größe", 110)];
let keys: Vec<u64> = self.rows.iter().map(|r| r.key).collect();
let (first, end) = ui.grid_begin(ID_GRID, &mut self.grid, &cols, &keys);
for i in first..end {
    let r = &self.rows[i as usize];
    ui.grid_row(&mut self.grid, i);
    ui.grid_text(&self.grid, 0, &r.name);
    ui.grid_text(&self.grid, 1, &r.size);
}
let ev = ui.grid_end(&mut self.grid);
if ev.sort_changed { /* sort self.rows by self.grid.sort */ }
```

Step by step:

1. Your app keeps a `GridState` (`self.grid`) from frame to frame.
2. `grid_begin` gets the columns and one key per row, in display order. The column with `GC_FILL` takes the
   width the others leave.
3. It returns the range of rows to emit.
4. `grid_row` starts a row, `grid_text` writes a text into a column.
5. `grid_end` tells what the user did.

To put something else into a cell, call `grid_cell(st, c)` first. The next widget goes into that cell, for
example a badge, or an icon with a text.

The value of `grid_end` has these fields:

| Field | Meaning |
|---|---|
| `ev.ev` | `EV_ACT`: the selection changed. `EV_DOUBLE`: a row was double-clicked. `EV_RCLICK`: a row was right-clicked. |
| `ev.row` | the row of `EV_DOUBLE` or `EV_RCLICK` |
| `ev.sort_changed` | the user clicked a column header: sort your rows by `self.grid.sort` |

The selection is kept by key, so it survives a reload of the data. You find it in `self.grid.sel`, or in
display order with `selected_in_order`.

### Show a tree

Your app turns its hierarchy into a flat list of visible rows. `TreeState::expanded` says which nodes are open.
Then one call draws the tree:

```rust
let ev = ui.tree(ID_TREE, &mut self.tree, &rows, 0);    // 0: the row height of the grid
```

Each `TreeRow` describes one line:

| Field | Meaning |
|---|---|
| `key` | the stable key of the node |
| `depth` | how deep it lies in the tree |
| `has_children` | whether it can be opened |
| `check` | the state of its check box: 0 off, 1 on, 2 partly. `None` means no check box. |
| `icon`, `label` | what the row shows |
| `detail` | an optional second text after the label, a size for example |

The returned event reports nodes that were opened or closed and check boxes that were toggled. Use the opening
to load children only when they are needed.

### Show a status

| Call | Shows |
|---|---|
| `badge(kind, label)` | a small pill with a text |
| `status_dot(kind)` | a coloured dot |
| `meter(id, value, max, kind)` | a bar that shows how full something is |

The kinds are the `BADGE_*` constants: neutral, info, ok, warn, crit and accent. Their colours are the theme
tokens `T_OK`, `T_WARN`, `T_CRIT` and `T_INFO`, with `_BG` at the end for the background.

### Build the app shell

The shell is what stays around your content: navigation, commands, titles and messages.

#### Add a navigation pane

```rust
ui.nav_begin(ID_NAV, &mut self.nav);                    // state: self.nav: NavState
ui.nav_section("Start");
if ui.nav_item(ID_HOME, IC_HOME, "Overview", self.page == 0, None) & EV_ACT != 0 {
    self.page = 0;
}
if ui.nav_item(ID_JOBS, IC_HISTORY, "Jobs", self.page == 1, Some("2")) & EV_ACT != 0 {
    self.page = 1;
}
ui.nav_footer();                                        // what follows stays at the bottom
if ui.nav_item(ID_SETTINGS, IC_SETTINGS, "Settings", self.page == 2, None) & EV_ACT != 0 {
    self.page = 2;
}
ui.nav_end();
```

`nav_item` returns `EV_ACT` when the entry was clicked. Its arguments, in this order:

| Argument | Meaning |
|---|---|
| `id` | the id of the entry |
| `icon`, `label` | what it shows |
| `selected` | whether it is the current page |
| `badge` | an optional short text at the end, a count for example |

The pane is wide, or compact with icons only. `NavState` remembers which.

#### Offer commands and split the page

| Function | Part |
|---|---|
| `command_bar(id, &[CmdItem])` | a row of primary and secondary commands. Returns `Option<u32>`, the id of the clicked one. What does not fit goes into an overflow menu. |
| `split_begin(id, pos, vertical)` | starts two panes with a splitter the user can drag, for a list and its details, say |
| `split_next` | ends the first pane and starts the second |
| `split_end(&mut pos)` | ends both and stores the new position |

#### Title a page and show its details

| Function | Part |
|---|---|
| `page_header` | a page title with a line below it |
| `breadcrumb` | the path to the current page |
| `key_value` | a row with a label and its value |
| `empty_state` | what an empty page says, with a call to action |
| `link` | a text that acts like a link |

#### Let the user choose

| Function | Part |
|---|---|
| `segmented(id, &mut sel, items)` | a segmented control, for filters or kinds of a schedule |
| `wizard_steps(id, steps, current, states)` | the list of steps beside a wizard that fills the page |
| `date_picker` | a date, chosen in a month calendar that opens |
| `time_box` | a time of day |
| `weekday_toggles` | the days of the week as a bit mask, for schedules |
| `calendar(id, &mut y, &mut m, &mut d, &DateRange)` | the month calendar of `date_picker` in place, for a panel or a flyout of your own |

`DateRange` says what the calendar picks and between which dates. `CAL_DAY` picks a day. `CAL_WEEK` picks an ISO week
and gives its Monday. `CAL_MONTH` picks a month and gives its first day.

#### Show a card that does one thing

`action_card(id, name, &CardDesc)` is a card or a list row that does one thing when it is chosen: a template on
a start page or a recent file, for example.

| What it can show | Notes |
|---|---|
| title | with an icon and a badge beside it |
| text | wrapped or cut |
| caption | at the far end |
| picture area | with a drawing of your app |

Set its look before the call:

| Setting | Effect |
|---|---|
| `next_size` | the width of the card |
| `ST_SUBTLE` | a list row instead of a card |
| `ST_CHECKED` | selected |
| `ST_DISABLED` | cannot be chosen |

Cards in one row all take the row's height. A card is one Tab stop. Screen readers and scripts see a button
called `name`. The code is in [`ui/action_card.rs`](../../../lib/ui/action_card.rs).

#### Show a notification or that the app is busy

| Function | Part |
|---|---|
| `toast(kind, title, msg, ms)` | a notification that disappears after `ms` milliseconds, with 0 after 5 seconds. The kinds are `IB_INFO`, `IB_SUCCESS`, `IB_WARNING` and `IB_ERROR`. |
| `toast_host()` | draws the notifications. Call it once per frame, last. |
| `spinner(id, size)` | a turning ring while something loads |
| `progress_indeterminate(id)` | a progress bar without a known end |

Screen readers and scripts see three things of a notification: the card with its title, its message
(`text:"…"`) and its close button.

### Let the user dock panels

A dock area has your document in the middle and panels around it, at the left, right and bottom. The panels are
tabs in groups, with splitters between them. The user can:

* drag a tab onto a drop marker to move the panel,
* float a panel in a small window of its own and dock it again,
* hide a panel,
* collapse a side to a narrow rail of icons.

Your app keeps the layout in a `DockState` and describes its panels in every frame. The area then hands out the
places, and you fill them one by one:

```rust
// state: dock: DockState (DockState::load(&text) at the start, dock.save() to keep it)
let panels = [
    DockPanel::new(P_FILES, "Dateien", IC_FOLDER).at(DOCK_LEFT, 0),
    DockPanel::new(P_OUTLINE, "Gliederung", IC_BULLETED_LIST).at(DOCK_LEFT, 0), // a tab beside it
    DockPanel::new(P_PROPS, "Eigenschaften", IC_SETTINGS).at(DOCK_RIGHT, 0),
    DockPanel::new(P_OUTPUT, "Ausgabe", IC_DOCUMENT).at(DOCK_BOTTOM, 0).flags(DP_NOCLOSE),
    DockPanel::new(P_HISTORY, "Verlauf", IC_HISTORY).at(DOCK_RIGHT, 1).flags(DP_HIDDEN),
];
ui.dock_begin(ID_DOCK, &mut self.dock, &panels); // fills the rest of the box (or next_size)
while let Some(p) = ui.dock_next(&mut self.dock) {
    match p {
        DOCK_CENTER => self.document(ui), // the middle, always first
        P_FILES => self.files(ui),        // each in a vertical box that clips
        _ => {}
    }
}
if ui.dock_end(&mut self.dock) {
    self.settings_dirty = true; // the user changed the layout: store self.dock.save()
}
```

A command of the app, say a menu item or Ctrl+3, can show a panel and give it the keyboard:

```rust
self.dock.focus(P_PROPS);
```

The code is in [`ui/dock.rs`](../../../lib/ui/dock.rs).

#### Describe a panel

`DockPanel::new` takes an id, a title and an icon. The id must not be 0. It should never change, because the saved
layout refers to it.

`DockPanel::at(side, group)` sets only the *first* place. Panels with the same group number start as tabs of one
group, and the groups follow each other by number. At the left and right the groups lie one above the other, at the
bottom side by side.

| Flag | Effect |
|---|---|
| `DP_HIDDEN` | starts hidden |
| `DP_NOCLOSE` | has no hide button |
| `DP_NOFLOAT` | never floats |
| `DP_GROUP` | takes its whole group along, see [Move a whole group](#move-a-whole-group) |
| `DP_ASK` | is not hidden at once. `DockState::hide_asked` returns its id, so that your app can ask first and then call `hide`. |

A panel that your app no longer describes stays in the layout but is not shown.

#### What the user can do with the mouse

Each group has a strip with its tabs, a menu, a collapse button and a hide button. The menu can float the panel,
dock it to a side, collapse the side or hide the panel.

| Action | Result |
|---|---|
| Drag a tab | moves this panel |
| Drag the empty part of a strip | moves the whole group |
| Release over a marker at an edge of the area | docks at that side |
| Release over a marker on a group | docks as a tab, before or after the group |
| Release over a tab strip | inserts the tab there |
| Release anywhere else, also outside the window | the panel floats in a tool window |
| Drag a splitter | changes the size, which the layout stores |
| Esc | cancels the drag. The release is then not a click. |

A floating window goes back in several ways. Its tabs can be dragged onto the markers. Its pin button, or a
double click, docks it where it came from. Its close button hides its panels.

> **Note:** A drag starts only after the button was held for `DOCK_HOLD_MS` (300 ms). So a slip of the hand
> during a click neither moves nor floats a panel. Clicks, double clicks, the menu and the splitters need no hold.

#### Move a whole group

Some panels belong together, for example the developer tools of an app. Give them `DP_GROUP`. As long as such a
panel is the shown tab, these actions move or float every tab of its group:

* the entries "Links / Rechts / Unten andocken" and "Lösen" (dock left, right or at the bottom, and float) of the
  group's menu,
* a double click on the empty part of the strip.

The tabs keep their order, and the shown one stays shown. Without the flag these actions take the shown panel
alone. A double click on a tab always floats only that panel.

Your own commands do the same with `DockState::dock_group_to(id, side)` and `float_group(id, rect)`.

#### Change the layout from code

These methods of `DockState` change something:

| Method | Effect |
|---|---|
| `show`, `hide`, `toggle` | show or hide a panel |
| `focus` | shows a panel and gives it the keyboard |
| `activate` | makes a panel the shown tab of its group |
| `float`, `dock_to` | floats a panel, docks it to a side |
| `float_group`, `dock_group_to` | the same for its whole group |
| `collapse` | collapses a side or opens it again |
| `set_size` | the size of a side |
| `reset` | the first layout again |

These tell you how things are, for menus and status lines:

| Method | Returns |
|---|---|
| `groups(side)` | the tab groups of a side |
| `floats()` | the panels of every floating window |
| `hidden_panels()` | the hidden panels |
| `side(id)` | where a panel is |
| `visible` | whether it is docked or floating, so not hidden |
| `front` | whether it is the shown tab of its group |
| `shown` | whether its content is on the screen |
| `size` | the size of a side |

`show` brings a panel back between the neighbours it had in its group, whichever of them are back already. So
panels hidden one by one and shown again in any order keep their tab order. `save` and `load` keep this order
too.

#### Save the layout

`save()` returns a few lines of text, and `load(text)` reads them. The first line is `dock 1`. When the text is no
dock layout, `load` returns `None`. Unknown lines and bad values are skipped.

#### Use the keyboard

| Keys | Effect |
|---|---|
| Left, Right, Home, End | switch tabs while the strip has the focus. The strip of a group is one focus stop. |
| Menu key, Shift+F10 | open the group's menu |
| Ctrl+PgDn, Ctrl+PgUp | switch tabs while the focus is anywhere in the group |

A mirrored window for a right-to-left language shows the left side at the right, together with its markers. Menus
and markers name the sides as the user sees them.

#### Test docking in scripts

A plain `drag` lasts 128 ms and never gets past the hold. Tell the script to hold longer:

```uis
# hold, then drag
drag tab:"Eigenschaften" 460,200 hold 320

# the same in single steps
down tab:"Eigenschaften"
wait 320
move 460,200
up
```

A `move` during the hold does not count towards the drag. The first floating window is `window 501` when the id
of the area is 500. After `window any`, a `drag` with `hold 320` pulls its tab onto a marker of the main window.

The app `apps/docktest` tests all of this:

| Topic | Scripts in its folder `tests/` |
|---|---|
| Mouse | `drag.uis`, `hold.uis`, `float.uis`, `group.uis` |
| Layout | `layout.uis`, `save.uis`, `load.uis`, `order.uis` |
| Keyboard, right to left, pictures | `keys.uis`, `rtl.uis`, `shots.uis` |

#### Details

* **What you see during the hold.** Once the time is over, the pointer becomes the move cursor and the tab shows
  that it can be moved. Painters get `DOCK_TAB_HOLD` in the `sp.flags` of `StyleShell::dock_tab`. On the empty
  part of a strip every tab of the group shows it.
* **When the drag starts.** It starts when the pointer moves past the usual threshold, counted from where it is
  when the hold ends. Movement during the hold cancels nothing and never counts.
* **Release without a drag.** It is a click if it is over the tab. Esc also cancels a hold.
* **Floating windows.** They are tool windows (`WF_TOOL`), six at most (`DOCK_FLOAT_MAX`).
* **Their ids.** In the main window they are `ID + 1 .. ID + DOCK_FLOAT_MAX`, in general
  `dock_float_id(ID, window, k)`. An area with the same id in another window floats in windows of its own.
* **Painters.** They are `StyleShell::dock_*`. The stock ones use the theme tokens.
* **JFPainter** uses a different model: its palettes float inside the main window. See its
  [`src/workspace/panels/dock.rs`](https://github.com/JFLibrary/JFPainter/blob/main/src/workspace/panels/dock.rs).

### Draw small charts

These charts need only a list of values:

| Function | Draws |
|---|---|
| `sparkline(id, values, color)` | a small line with a filled area, without axes |
| `bar_chart(id, labels, &[BarSeries], stacked)` | bars side by side, or stacked |
| `donut(id, &[DonutSlice], center, sub)` | a ring of slices, with a text and a smaller line in the middle |
| `legend(items)` | the names and colours of the series |

A colour of 0 takes the next colour of the style's chart palette.

### Draw a line chart over time

`line_chart` shows values that keep coming in, such as metrics or measurements. Your app keeps each series in a
`SeriesBuf`. This is a ring of `(t, value)` points with a fixed capacity, and a full one drops its oldest point.
The chart is described anew in every frame:

```rust
// state: p50, p95: SeriesBuf (SeriesBuf::new(1200)), faults: Vec<(f64, &'static str)>
self.p50.push(t, 0.012); // t in s, never decreasing; the value in s; f64::NAN is a gap
let series = [
    LcSeries::new("p50", &self.p50).unit(LcUnit::Secs),
    LcSeries::new("p95", &self.p95).pal(3).unit(LcUnit::Secs),
];
let crit = ui.color(T_CRIT);
let marks: Vec<LcMarker> = self.faults.iter().map(|f| LcMarker::line(f.0, f.1).color(crit)).collect();
let slo = [LcThreshold::new(0.25, "SLO 250 ms")];
let chart = LineChart::new(&series).name("Latenz").follow(60.0).y_range(0.0, f64::NAN).markers(&marks).thresholds(&slo);
ui.next_size(-1, 240); // the plot with its axes and the legend below it
if let Some((i, t)) = ui.line_chart(ID_LATENCY, &chart) {
    // the pointer is over series i at its point t
}
```

This chart shows the last 60 seconds of two latencies. Every fault is a vertical line, and the limit of 250 ms is
a dashed one.

#### Set the time axis

| Setting | Meaning |
|---|---|
| `follow(span)` | shows the newest `span`. While there are fewer data, the view starts at the first point. |
| `x_range(a, b)` | shows a fixed part. To pause a chart, keep `chart.view()` and pass it here. |
| `x_axis` | how the axis is labelled, one of the constants below |

| Constant | Labels |
|---|---|
| `LX_SECS` | time in seconds, the default: `0:05`, `1:00`, `1:30`, from an hour on `1:00:00`. Below one second with decimals. |
| `LX_NANOS` | the same for a clock in nanoseconds, for example of a simulation |
| `LX_NUM` | plain numbers |

#### Set the value axis

`y_range(from, to)` sets the ends. An end that is NaN is automatic: it covers the visible values and the
thresholds, out to the next tick. The ticks have round steps (1, 2, 2.5 or 5 × 10^k).

The unit of the first series labels the axis:

| Unit | Example |
|---|---|
| `LcUnit::Secs` | ns, µs, ms or s, whatever fits |
| `LcUnit::Si("B")` | kB, MB, GB. Also for `"bit/s"`. |
| `LcUnit::Num("req/s")` | 1,5k req/s. Also for `"%"`, and `""` gives plain numbers. |

`unit.text(v, ui.decimal_sep())` writes a value exactly as the chart does. This is useful for a tile with the
current value beside it.

#### Style series, markers and thresholds

| Part | How it looks |
|---|---|
| Series | a line. `.area()` adds a translucent fill. |
| Colour of a series | colour 0 takes the palette colour `.pal(k)`, without `.pal` the colour of the series' index |
| `LcMarker::line` | a vertical line with a tag at the top |
| `LcMarker::range` | a shaded range with a tag at the top |
| `LcThreshold` | a dashed line with a tag at its right end |

Tags never overlap. A marker's tag takes the first of up to three rows that has room. If there is none, the tag is
left out, but the hover card still lists the markers under the pointer with their time.

#### How the user reads values

Hovering shows a crosshair at the nearest point, a dot on every series and a card with the value of every series
there. `line_chart` returns the series nearest to the pointer and that x. It runs one more pass when they change,
so that a readout above the chart is current.

The plot is also a Tab stop with a cursor of its own. Crosshair and card follow it:

| Key | Effect |
|---|---|
| Left, Right | the previous or next point of the series |
| Up, Down | another series |
| Home, End | the first or last point |
| Esc | ends the cursor |
| Click | puts the cursor on the point under the pointer |

#### Details

* **No points.** The chart shows its `empty` text. The default is "Keine Daten" in the UI language.
* **Many points.** Up to two points per pixel column are drawn as they are. More become one band per column, from
  the smallest to the largest value (`SeriesBuf::columns`). So 100 000 points draw as fast as 500.
* **Caching.** Statistics and drawing are kept per id until the view or a series' `ver()` changes. A change reads
  the visible points once, which takes about a millisecond for 100 000.
* **High contrast.** The chart uses the scheme's colours and a dash pattern per series, also in the legend. There
  are no fills.
* **Mirrored windows.** The plot keeps its order from left to right, the legend is mirrored.
* **Screen readers.** They get a `K_CANVAS` record whose label sums the chart up: "Latenz – p50: aktuell 12 ms,
  min. 9,8 ms, max. 41 ms; ...". Axis labels, tags and the card's rows are `K_TEXT` records.
* **Screen readers with the cursor.** The label then starts with the cursor's point, such as
  "p95, 1:45: 88,1 ms. Latenz – ...". So the values can be read one by one.

To see and test it, open the page "Metriken" of `apps/datagallery`. Its scripts are `tests/linechart.uis` and
`linechart_hc.uis`. `uitest --only chart` checks the ring and the maths of the axes.

### Languages

An app writes its texts in German in the source code. A catalogue, a table with one column per language, brings
the translations. JFLib then picks the column that fits the user.

#### Translate an app

A catalogue is a TSV file: cells separated by tabs. The first line names the languages, every other line is one
text with the German source first:

```text
de	en	fr
Neuer Job	New job	Nouvelle tâche
```

Install it at the start of the app:

```rust
ui::main!({
    i18n::set_catalog(i18n::Catalog::from_tsv(include_str!("locales/ui.tsv")));
    ui::launch(&DESC.translated(), App::new(), &style::STYLE)
});
```

| Call | Translates |
|---|---|
| `i18n::t(s)` | one text |
| `DESC.translated()` | the title, the command labels and the menu bar of a static app description |
| `i18n::menu(table)` | a static menu, for example a context menu |

BackupCraft wraps these calls in a file of its own, `src/tr.rs`.

#### Which language the user sees

The first of these that is there decides:

1. The app chose a language itself, for example on its settings page: `i18n::set_language(LANG_EN)` or
   `set_language_code("fr")`.
2. The option `--lang` or the variable `jfgui_LANG`. Both take a language such as `fr-CA`, or a list such as
   `fr-CA:en`. `ui::main!` reads them.
3. With a window, the system's languages:

| System | Source |
|---|---|
| Windows | the UI languages |
| Linux | `LANGUAGE`, `LC_*`, `LANG` |
| macOS, phones, browser | the languages the user prefers there |

If the catalogue does not have the language, the app shows English, and without English the source text.

> **Note:** A run without a window stays German, so that its pictures are the same on every machine. A script
> picks another language with `#!args --lang ar`.

#### The texts of the library

The library has texts too: in the file dialog, the names of shortcuts, the date picker, the tree, the tabs and
the command bar. They follow the language of your catalogue. `i18n::library_languages()` lists what they know:
German, English, French, Spanish, Italian, Dutch, Polish, Arabic and Hebrew. Every other language gets English.

| Your app | What to do |
|---|---|
| has no catalogue | it stays German, the library's texts too |
| has texts that need no translation | install a catalogue that only names languages: `Catalog::from_tsv("de\ten\tfr\tar\n")`. The library then follows the user. |
| has fewer languages than the library | add `Catalog::with_library_languages()`. In the added languages the library's texts follow the user, and Arabic and Hebrew mirror the window. Your own texts show English. |

The demos and `apps/gallery` use the last way. In the browser Arabic and Hebrew stay out, because the bundle has no
font for them. Those users get English.

### Check the translation catalogues

This command compares the texts in the sources with the catalogues, for every app that has one
(`apps/NAME/**/locales/*.tsv`) and for the library:

```sh
python build_rs.py i18n                  # all apps and the library
python build_rs.py i18n APP              # the gaps of one app, also its unused rows
python build_rs.py i18n lib              # the library's tr("…") against LIB_TEXTS
python build_rs.py i18n APP --update     # add the missing texts to the catalogue
python build_rs.py i18n --check          # what the test suite runs
```

The code is in [`tools/i18n_check.py`](../../../tools/i18n_check.py).

#### Read the report

| Report | Meaning |
|---|---|
| `missing` | a text of the sources has no row. The app shows it in German in every language. |
| `untranslated` | a row has an empty or missing cell for a language |
| `unused` | the text of a row is no string literal of the app's sources any more. These are only counted. `--unused` or `i18n APP` lists them. |
| `error` | a translation is wrong, see below |

These are errors:

* The placeholders differ from the source: `{}`, `{0}`, `{name}`, or the kinds as in `{n, number}`.
* A `plural` has no `other`, or lacks a category of its language. Polish (`pl`) needs `one few many`, and English
  (`en`) never uses `few`.
* The translation of a `tf` text uses more than `"{}"`. `i18n::fill` fills only those.
* A message template has formats or names.
* A text is translated differently in two rows.

#### Add missing texts

`--update` adds each missing text as a row with empty cells. The rows go to the end of the catalogue whose texts
come from the same folder (`src/` or `crates/`), in source order. Existing rows never change. The app shows German
there until you fill the cells.

The test suite runs `i18n --check`. It fails on errors, and on gaps in catalogues that count as complete. These are
in the list `COMPLETE`, today all of them and the library. In other catalogues gaps are only counted.

#### Which texts are found

| Place in the code | Notes |
|---|---|
| `t("…")`, `tc("…")`, `tr("…")` | not the library's own `i18n::tr` |
| `tf("…")` | a text with `{}` placeholders |
| `msg!`, `Msg::new`, `phrase` | their templates |
| `list(&TABLE)` | the texts of the table |
| a table marked `// i18n` | `// i18n: name title` takes only these fields. At the end of a line, `… // i18n` marks this line. |
| `Command::new`, `Mi::*` | their labels, when the app translates its command table and menus |
| `PERMISSIONS` files of the app | the reasons of the `ask` lines. The permission dialog reads them through the catalogue. |

A text that the library translates (`LIB_TEXTS`) needs no row when the app installs its catalogue with
`i18n::set_catalog`, because `t` falls back to the library. A catalogue that the app reads itself, without
`Catalog::from_tsv`, names its languages in a comment: `# languages: de en fr`.

#### Check an app outside the repository

Give the path of the app. A relative path counts from the current folder, and `.` works inside the app:

```sh
python tools/i18n_check.py ../BrowserGUI --update
```

A bare name means `apps/NAME` of the repository first. The tool reads all folders of the app except build output
(`build/`, `target/`), hidden folders and git submodules, such as an engine taken by path. It prints places from
the folder that holds the app, for example `BrowserGUI/src/main.rs:12`.

### Sort and compare texts

Sorting by code points puts "ä" after "z". `i18n::collate(a, b)` sorts as the user expects, by the rules of their
format locale, as Windows' `CompareStringEx` does. Base letters count first, then accents, then case:
"a" < "A" < "ä" < "b".

```rust
let coll = i18n::collator().numeric(true);              // "Datei 2" before "Datei 10"
coll.sort(&mut rows, |r| &r.name);                      // makes one sort key per row
```

The rules of the language apply. In Swedish å ä ö come after z, in Spanish ñ after n, in Czech ch after h, in
Turkish ı before i.

| Making a collator | For |
|---|---|
| `i18n::collator()` | the user's language |
| `Collator::new("de-DE")` | a fixed language |
| `Locale::collate` | one comparison for a fixed region |

| Option or method | Effect |
|---|---|
| `.numeric(true)` | compares numbers by value |
| `.strength(COLL_SECONDARY)` | ignores case |
| `.phonebook(true)` | the order of the German phone book (ä = ae) |
| `.key(s)` | a sort key |
| `.sort(&mut rows, …)` | sorts, and makes the key once per row |

Sort the rows of a grid this way when `sort_changed` comes. `datagallery` does it with
`coll.compare(x.name, y.name)`, and the file dialog does it already.

#### Change the case, ignore the case

| Function | Notes |
|---|---|
| `i18n::to_upper(s)`, `to_lower(s)` | all of Unicode (ß becomes SS, the final sigma) and the Turkish i |
| `fold(s)` | brings a text into a form for comparisons without case |
| `eq_ignore_case(a, b)` | whether two texts are equal without case |
| `_in(lang, s)` at the end of the name | the same for a given language, as in `to_upper_in` |

Rust's `str::to_lowercase` is right except for Turkish and Azeri. `to_ascii_lowercase` is right only for ASCII.

### Write messages with placeholders

Other languages order words differently and have other plural forms. `i18n::msg` fills a message so that a
translation can reorder and inflect. It understands a subset of ICU MessageFormat:

```rust
let s = i18n::msg(i18n::t("{n, plural, =0 {Keine Dateien} one {# Datei} other {# Dateien}} in {dir}"),
                  &[("n", count.into()), ("dir", name.into())]);
```

For the folder "Bilder" this gives "3 Dateien in Bilder", "1 Datei in Bilder" or "Keine Dateien in Bilder".

| Placeholder | Becomes |
|---|---|
| `{name}`, `{0}`, `{}` | an argument by name, by number, or the next one |
| `{n, number}` | a number with separators for thousands |
| `{n, number, percent}` | a percentage |
| `{n, number, integer}` | a whole number |
| `{n, number, size}` | a size in bytes |
| `{n, number, currency/EUR}` | an amount of money |
| `{d, date}`, `{d, date, long}` | a date, short or long |
| `{d, time}`, `{d, datetime}` | a time, or date and time |
| `{n, plural, ...}` | one of several texts, by number |
| `{g, select, ...}` | one of several texts, by a word |
| `'{'` | a brace itself |

Dates are given as `datetime::Civil`. A `plural` uses the CLDR categories of the UI language:
`zero one two few many other`. In it `=N` matches an exact number, `#` stands for the number, and `offset:N`
subtracts N first.

### Format numbers, dates and money

Numbers and dates follow the user's format locale, `i18n::locale()`. It need not be the UI language.

| Where the format locale comes from | When |
|---|---|
| `--lang`, `jfgui_LANG` | always, when one of them is set |
| the regional setting | Windows |
| `LC_TIME`, `LANG` | Linux |
| the first language of the user | otherwise |
| `de-DE` | in a run without a window |

| Function | Example in German |
|---|---|
| `i18n::fmt_int` | 1.234.567 |
| `fmt_num(v, decimals)` | 1.234,56 |
| `fmt_percent` | 25 % for 0.25 |
| `fmt_currency(v, "USD")` | 1.234,56 $ |
| `fmt_money` | the same in the currency of the region |
| `fmt_size(bytes)` | 1,5 MB |
| `fmt_date(&civil, DATE_SHORT)` | 17.10.2026 |
| `fmt_date(&civil, DATE_LONG)` | 17. Oktober 2026 |
| `fmt_time`, `fmt_date_time` | 19:58, or date and time |

`locale()` also answers `.first_weekday()`, `.rtl()` and `.decimal()`. `Locale::get("en-GB")` formats for a fixed
region. Number boxes and the date picker use the user's format.

### Support right-to-left languages

Arabic, Hebrew, Persian and Urdu are written from right to left. When the UI language is one of them
(`i18n::rtl_language()`), every window is mirrored as a whole, as Windows does with `WS_EX_LAYOUTRTL`. You write
the UI as usual.

| Part | In a mirrored window |
|---|---|
| Boxes, menus, controls | flip, with scroll bars, submenus, check boxes and sliders |
| Text, images, canvases | keep their direction |
| Icons with a direction | are swapped: chevrons, back and forward, undo and redo, indent |
| Mouse pointer | is mirrored on input |
| Left and Right without a modifier | swap, so the keys follow what is on the screen |

To see your app mirrored, start it with `--rtl`. In code it is `ui.set_rtl(Some(true))`. `--ltr` or
`Some(false)` turns mirroring off.

#### Protect content that must not flip

Text fields, the canvas, colour pads, pan and angle controls of the library already keep their direction. Do the
same for a region of your own:

```rust
ui.ltr_begin(x, w);             // the columns x .. x + w keep their order
let px = ui.ltr_x(mx);          // the pointer inside this region
// ... draw ...
ui.ltr_end();
```

An app that lays out text itself for `textbox_surface` wraps it this way.

#### Logical and physical coordinates

Layout, `last_rect` and hit tests stay logical: the first child of a box is its start, which is now at the right.
The recorded commands are mirrored before rendering. Rectangles that leave the UI are physical. These are `expect rect` in
scripts, the agent, popup windows and the hit tests of the platform.

#### Lines with right-to-left text

A line with right-to-left characters is drawn in its visual order, in mirrored windows and in others. JFLib uses
the Unicode bidi algorithm (`text::Text::set_bidi`), and the fallback font joins Arabic letters. This works in labels,
buttons, check boxes, headings and lists, and in text fields with their caret and selection.

The rich-text and code editors keep such letters in logical order for now, because their carets are logical.

## 16. Several programs per app, app-local crates

An app folder in this repository builds one program with a window from `src/main.rs`. Sometimes an app needs more than
that: a server, a command-line tool, a background service. This chapter shows how to add such programs, how they
share code and how one of them becomes a system service. In an app of your own, Cargo's `[[bin]]` takes the place of
`BINS`.

### Add another program

Write one line per program into the file `apps/NAME/BINS`. These are the lines of BackupCraft:

```text
bc-server   server/main.rs   cli
bc-agent    agent/main.rs    cli
bcctl       ctl/main.rs      cli
```

| Column | Meaning |
|---|---|
| 1 | the name of the program |
| 2 | its entry file |
| 3 | `cli` for a console program without a style, or `gui` |

The programs are built together with the app, as `build/<target>/bc-server[.exe]`. `tools/package.py` packs them next to
the program with the window. Start one of them with `--bin`:

```sh
python build_rs.py run BackupCraft --bin bc-server -- --data D
```

### Share code between the programs

Shared code goes into a crate that belongs to the app only: `apps/NAME/crates/<crate>/lib.rs`. Such a crate is built, linted
and linked like a library crate. It needs `#![no_std]` and `#![forbid(unsafe_code)]`. Its dependencies are the crates its
sources name.

### What the programs of an app have in common

| Part | Where it comes from |
|---|---|
| the app's name for its folders | `config://` and the others |
| the assets | `app://` |
| the manifest | `apps/NAME/PERMISSIONS`, or `apps/NAME/PERMISSIONS.<bin>` for one program alone |

[PERMISSIONS.md](../../../docs/PERMISSIONS.md), "Every program of the app", says more about the manifest.

### Write a console program

A console program starts with `rt::main!(run())` instead of `ui::main!`. The macro installs the manifest before `run`.

| Function | Use |
|---|---|
| `plat::args()` | all arguments |
| `plat::arg_value` | the value of one argument |
| `plat::write_stdout`, `write_stderr` | output |

### Write a background service

`plat::service::run_service(name, run)` runs your function `run` as a service. On Windows it works under the service control
manager. Elsewhere the program is a plain process.

| Function of `plat::service` | Meaning |
|---|---|
| `install`, `uninstall` | register or remove the Windows service or the systemd unit |
| `start`, `stop` | start or stop it |
| `state` | its current state |
| `stop_requested()` | true when the program should finish. Ask it regularly in your work loop. |

On macOS the service is a launchd daemon. Android has no system services for apps, so `install`, `uninstall`, `start` and
`stop` answer with an error there.

> **Note:** Only the service manager of Windows sets `stop_requested()`, and then gives the program 20 s. On Linux systemd
> ends the program with SIGTERM, without a word to `run`. Keep your data so that it survives that at any time.

## 17. Network programs

JFLib brings what a network program needs: an HTTP server and client, TLS, DNS, mail, SSH, a crash-safe store,
and tools that read and build packets byte for byte. You need this chapter when you write a server, an agent or
a command-line client.

The building blocks are library crates that any program can use. All of them are `no_std` and contain no
`unsafe` code. In an app of your own they come through the crate `jflib`, for example as `jflib::netio`.
[API.md](API.md) lists every function.

| You want to | Read |
|---|---|
| answer or send HTTP requests | [HTTP server](#write-an-http-server), [HTTP client](#send-http-requests) |
| encrypt connections, get certificates | [TLS](#encrypt-connections-with-tls), [Let's Encrypt](#get-certificates-from-lets-encrypt) |
| find addresses, records and services | [DNS](#look-up-names-with-dns), [local network](#find-and-announce-services-in-the-local-network) |
| send mail, run commands elsewhere | [E-mail](#send-e-mail), [SSH](#run-commands-on-another-machine-with-ssh) |
| store data, make backups | [Databases and repositories](#store-data-on-the-disk) |
| encrypt, compress or convert data | [Cryptography](#hash-sign-and-encrypt-data), [compression](#compress-data), [JSON, XML and encodings](#read-and-write-json-xml-and-text-encodings) |
| work with the system | [Folders, processes and local sockets](#watch-folders-start-programs-use-local-sockets) |
| measure, cache, search text | [Helpers](#random-numbers-measurements-caches-and-patterns) |
| read, build or show packets | [Packets](#build-and-read-packets), [inspector](#show-packets-in-an-inspector) |

The crate `netpkt` knows these protocols without any network access of its own:

| Area | Read |
|---|---|
| Basic services | [DHCP, DNS, NTP, syslog](#read-and-write-dhcp-dns-ntp-and-syslog) |
| IPv6 | [Packets and Neighbor Discovery](#read-and-write-ipv6-packets), [choosing an address](#choose-the-best-address) |
| Switches and routers | [Spanning tree](#read-and-write-spanning-tree-frames), [RIP](#read-and-write-rip), [OSPF](#read-and-write-ospf), [BGP](#read-and-write-bgp) |
| Files and mail | [TFTP, FTP](#read-and-write-tftp-and-ftp), [SMTP, POP3, IMAP](#read-and-write-mail-protocols) |
| Management | [SNMP](#read-and-write-snmp) |
| Logging in to a network | [WLAN keys](#read-and-write-wlan-key-frames), [EAP](#log-in-to-a-network-with-eap), [RADIUS](#read-and-write-radius) |
| Remote access, addresses | [Telnet](#read-and-write-telnet), [URIs](#take-web-addresses-apart), [SSH](#run-ssh-without-sockets) |

### Write an HTTP server

`netio::Server::start` opens a port and answers every request with a function of yours, the handler:

```rust
use alloc::sync::Arc;
use jflib::netio::{Request, Response, Server, ServerConfig};
use jflib::plat::net::SocketAddr;

let Some(addr) = SocketAddr::parse("127.0.0.1:8080") else { return };
let handler = Arc::new(|req: &Request| match req.path() {
    "/hello" => Response::text(200, "hello"),
    _ => Response::new(404),
});
let server = Server::start(&addr, ServerConfig::default(), handler);   // NetResult<Server>
```

The server speaks HTTP/1.1 and keeps connections open for further requests (keep-alive). A pool of worker
threads does the work. Each worker serves one connection at a time.

It speaks HTTP/2 too, where TLS agrees on it: put "h2" first in the ALPN list of the TLS configuration.
`netio::h3::H3Server::start` serves HTTP/3 with the same handler.

> **Note:** The handler runs on a worker thread and must not panic. A panic ends the whole process.

#### Set the limits

The fields of `ServerConfig` limit what clients may use:

| Field | Meaning | Default |
|---|---|---|
| `threads` | worker threads, so connections served at once | 8 |
| `max_body` | the largest request body | 64 MiB |
| `idle_ms` | how long an idle connection stays open | 30 s |
| `read_ms` | the longest wait for the next bytes of a request | 30 s |
| `write_ms` | the longest wait while an answer is sent | 60 s |
| `max_requests` | requests per connection | 1000 |

A slow client holds a worker only so long:

* The head of a request must be complete within `read_ms`.
* A body has a first `read_ms` of its own. After that it must bring `server::MIN_BODY_RATE` on average, which is
  1 KiB a second.
* Over TLS a client can send records without data. They do not help it: the read still ends after the stream's
  read timeout.

#### Serve over TLS

`start_with` takes one more argument, a function that wraps every new connection. It puts TLS, or any other
stream, under the server:

```rust
let wrap: netio::server::Wrap = Arc::new(move |tcp: TcpStream| {
    let s = tls::accept(Box::new(tcp), tls_cfg.clone()).ok()?;   // None: drop the connection
    Some((Box::new(s) as Box<dyn Stream>, None))                 // the stream, the client's identity
});
let server = Server::start_with(&addr, ServerConfig::default(), handler, Some(wrap))?;
```

`tls_cfg` is a [TLS server configuration](#encrypt-connections-with-tls). The second value is the identity the
client proved, for example with a client certificate. The handler finds it in `Request::client_id`.

### Send HTTP requests

`netio::Client` sends requests, with timeouts and size limits on everything:

```rust
use jflib::netio::{trust, Client, Headers, Url};

let client = Client::new().with_connector(trust::system_connector(Vec::new()));
let Some(url) = Url::parse("https://example.org/status") else { return };
match client.get(&url, &Headers::new()) {
    Ok(answer) => { /* answer.status, answer.body_bytes() */ }
    Err(e) => report(e),    // HttpError: the address, the network, TLS, a malformed or too large answer
}
```

`Client::new()` alone speaks http. The connector adds https, here with the certificate authorities the operating
system trusts. `trust::system_connector_h2` offers HTTP/2 as well, and `Client::quic` with `trust::system_quic` tries
HTTP/3 first. Both are for `Client` alone: a `Session` (below) speaks HTTP/1.1 only, so give it the connector above.

> **Note:** These calls block. In an app with a window use `request_async` or `download`, which run on the pool
> for blocking work, or a [thread](#9-threads) of your own.

#### Choose what the client does

Compressed answers are decoded by default. Everything else is off until you switch it on:

| Setting | What it does |
|---|---|
| `with_redirects(n)` | follows up to `n` redirects, never from https to http. Credentials stay with their origin. `fetch` tells you the last URL. |
| `with_cookies(jar)` | keeps cookies in a `netpkt::cookie::Jar`. The public suffix list decides which Domain a site may set. |
| `with_pool(Pool::new())` | keeps connections open for the next requests (keep-alive) |
| `with_proxy(proxy)` | goes through an HTTP proxy, with CONNECT tunnels for https. `netio::proxy::Proxy::from_env()` reads the proxy from the environment, NO_PROXY included. |

These fields hold the limits:

| Field | Meaning | Default |
|---|---|---|
| `connect_ms` | the longest wait for a connection | 5 s |
| `timeout_ms` | the longest wait for any read or write | 30 s |
| `deadline_ms` | a limit for the whole request | `0`, none |
| `max_body` | the largest answer, counted after decoding | 64 MiB |
| `decode` | asks for gzip and br and decodes them. zstd and deflate are decoded too. | on |

#### Send many requests to one server

`client::Session` keeps one connection alive for all its requests:

```rust
let mut session = client::Session::new(client, url);
let answer = session.request("GET", "/api/jobs", &Headers::new(), b"", 1 << 20)?;   // at most 1 MiB
```

#### Trust a server with its own CA

The certificate of a company or test server often comes from a CA (certificate authority) of its own.
`with_connector(netio::trust::connector(..))` tells the client what to trust then:

| `ServerTrust` | Meaning |
|---|---|
| `Ca(cert)` | the certificates of this CA only, for example from a CA file |
| `Pin(digest)` | the CA with this fingerprint |
| `Ask` | trust on first use: the connection stops with `trust::UNTRUSTED` and hands you the CA, so that the user can decide |

`connector` takes the trust, a client certificate if the server wants one, and the place where an unknown CA is
put.

### Encrypt connections with TLS

`netio::tls` puts TLS 1.3 over any stream, as a server or as a client:

```rust
use jflib::netio::tls::{self, ClientConfig, Identity, ServerConfig, Trust};

// the server: a certificate chain and its key, as a CA hands them out (PEM)
let identity = Identity::from_pem(&chain_pem, &key_pem)?;
let stream = tls::accept(Box::new(tcp), ServerConfig::new(identity))?;

// the client: the system's certificate authorities, and the name the certificate must carry
let cfg = ClientConfig::new(Trust::System(Vec::new()), "example.org");
let stream = tls::connect(Box::new(tcp), cfg)?;
```

An `Identity` is a certificate chain together with its private key. `Identity::from_pem(chain, key)` takes keys in
the formats PKCS #8, SEC 1 and PKCS #1.

#### Settings of a server

| `ServerConfig` | Meaning |
|---|---|
| `identities` | more certificates. The server picks by the name the client asks for (SNI). |
| `select` | a function of yours that picks the certificate, for one renewed while the server runs |
| `client_auth` | asks clients for a certificate too (mutual authentication) |
| `alpn` | the protocols the server speaks (ALPN), for example `http/1.1` |
| `tickets` | [resumed sessions](#resume-a-session) |
| `early_data` | [data in the first packet](#resume-a-session) (0-RTT) |
| `ocsp` | [OCSP stapling](#prove-that-a-certificate-is-not-revoked) |

#### Settings of a client

| `ClientConfig` | Meaning |
|---|---|
| `trust` | which servers are trusted, see below |
| `identity` | the client's own certificate |
| `alpn` | the protocols to offer, the preferred one first |
| `sessions` | [resumed sessions](#resume-a-session) |
| `revocation` | [what a stapled OCSP response decides](#prove-that-a-certificate-is-not-revoked) |

| `Trust` | Who is trusted |
|---|---|
| `Trust::System(extra)` | the system's certificate authorities, and the ones in `extra` |
| `Trust::Anchors(cas)` | certificates of these CAs only |
| `Trust::Pinned(digests)` | exactly these certificates, by their SHA-256 |
| `Trust::Dane(records)` | what the server's DNS says, see [DANE](#check-answers-with-dnssec) |

#### Connect to public servers

With `Trust::System(extra)` a client speaks TLS 1.3, or TLS 1.2 with ECDHE. First the chain of certificates is
checked up to a CA of the system. Then netio checks the server's own certificate once more (`x509::check_leaf`).

| System | Who checks the chain |
|---|---|
| Windows | CryptoAPI, with the stapled OCSP response |
| macOS, iOS | the Security framework, with the stapled OCSP response |
| Linux | netio, against the distribution's CA bundle, or `SSL_CERT_FILE` / `SSL_CERT_DIR` |

The CAs in `extra`, such as a company's CA, are checked under the system's own policy. On Linux they count where
the bundle gives no path. For `Client`, `netio::trust::system_connector(extra)` does all this.

A refusal names its reason: expired, revoked, another name, or an unknown CA. `netio::roots::verify_system`
gives it as a `roots::Reason`.

#### Resume a session

A client that comes back can skip the certificates. The server hands out session tickets for that:

| Side | Setting | How to share it |
|---|---|---|
| Server | `ServerConfig::tickets` (`Arc<tls::Tickets>`) | one for all connections of the server |
| Client | `ClientConfig::sessions` (`Arc<tls::Sessions>`) | the client's collection of tickets |

With 0-RTT a client sends data together with its first message. It works only where the server allows it with
`ServerConfig::early_data`. The client calls `tls::connect_early`, the server reads with
`TlsStream::read_early`.

> **Warning:** An attacker can record early data and send it again. Accept only requests in it that may run
> twice.

#### Prove that a certificate is not revoked

With OCSP stapling the server sends a signed statement of its CA along with the certificate. Put an
`Arc<tls::Staples>` into `ServerConfig::ocsp` and keep it current:

```rust
let staples = Arc::new(tls::Staples::new());
let next = netio::ocsp::refresh(&staples, &client, &chain, issuer)?;   // when to call it again
```

A client that checks against CAs asks for such a response. `ClientConfig::revocation` says what it does with it:

| `Revocation` | Meaning |
|---|---|
| `Stapled` | the default: refuses a certificate that the response calls revoked |
| `Required` | also refuses a certificate without a good response |
| `Off` | does not ask |

A must-staple certificate (RFC 7633) always needs a response.

#### Run your own CA

`netio::x509` builds and checks the certificates of a private CA:

| Item | Use |
|---|---|
| `CertBuilder::sign_key` | builds and signs a certificate, with any kind of key |
| `sign_ext` | the same, and adds or replaces extensions, such as name constraints or a CA's purposes |
| `x509::PrivateKey` | a private key |
| `x509::CsrBuilder`, `Csr` | write and read certificate requests |
| `x509::ocsp` | checks and builds OCSP responses |

The check of a chain honours name constraints. A wildcard certificate is judged by the names it stands for. It
also honours the extended key usage of every CA on the path, so a CA for client certificates certifies no
server.

#### Supported algorithms

| Purpose | Algorithms |
|---|---|
| Encryption | ChaCha20-Poly1305, AES-GCM |
| Key exchange | X25519MLKEM768, X25519, P-256, P-384 |
| Certificates and keys | Ed25519, ECDSA, RSA |

### Get certificates from Let's Encrypt

`netio::acme` gets certificates from Let's Encrypt or another CA that speaks ACME (RFC 8555). You prove that the
name is yours, and the CA issues the certificate:

```rust
use jflib::netio::{acme::{self, Acme, Http01, Identifier, NewAccount, OrderOptions}, trust, Client};

let client = Client::new().with_connector(trust::system_connector(Vec::new()));
let ca = Acme::new(client, acme::LETS_ENCRYPT)?;
let account = ca.account(account_key, &NewAccount { terms_agreed: true, ..NewAccount::default() })?;
let mut solver = Http01::new();        // its handler must already answer on port 80
let names = [Identifier::parse("example.org")];
let issued = account.issue(&names, &cert_key, &mut solver, &OrderOptions::default())?;
let identity = issued.identity(&cert_key);     // for ServerConfig, or for its `select`
```

The account key and the certificate key are both an `x509::PrivateKey`. Keep the account key
(`PrivateKey::to_pkcs8`), it stands for your account at the CA.

> **Tip:** Test against `acme::LETS_ENCRYPT_STAGING` first. The rate limits of Let's Encrypt are strict.

#### Prove that a name is yours

A solver shows the CA the proof it asks for:

| Solver | Proof | What to do |
|---|---|---|
| `acme::Http01` | http-01, a file on port 80 | start a server on port 80 with its `handler(site)`, which hands all other requests to `site` |
| `acme::TlsAlpn01` | tls-alpn-01, a certificate on port 443 | call `setup(&mut tls_cfg)` on your server's configuration |
| your own `Solver` | dns-01, a TXT record | set the record at your DNS provider, with `dns01_name` and `dns01_value`. Wildcards need this one. |
| `Solvers` | several of them | combines solvers, each for its kind of proof |

#### Renew a certificate

`acme.renewal_info(&cert)` asks the CA when to renew (ARI). Place the new order with `OrderOptions::replaces`
set to `acme::ari_id(&cert)`, so that the CA sees it is a renewal. A running server takes the new certificate
through `select`.

### Look up names with DNS

`netio::dns` turns names into addresses, and reads any other kind of record:

```rust
use jflib::{netio::dns, netpkt};

let addrs = dns::resolve("example.org", 443)?;                       // socket addresses, ready to connect
let mail = dns::lookup("example.org", netpkt::dns::TYPE_MX)?;        // the mail servers
```

On Linux `resolve` reads the hosts file and `resolv.conf` and asks the name servers over UDP and TCP. The other
systems use their own resolver.

`lookup(name, rtype)` takes the type of record as a constant `netpkt::dns::TYPE_*`: MX for mail servers, TXT,
SRV, CAA, TLSA, HTTPS and others. It returns a `Lookup`:

| Field | Meaning |
|---|---|
| `name` | the name the records belong to |
| `aliases` | the names before it, when aliases (CNAME) led there |
| `records` | the records |
| `ttl` | how many seconds the answer may be kept |
| `security` | what [DNSSEC](#check-answers-with-dnssec) says |

For many lookups use a `dns::Resolver`. It keeps answers as long as their TTL says. "No such record" is kept
too, as long as the zone's SOA record says.

#### Ask over an encrypted connection

DNS over TLS and DNS over HTTPS hide your questions from the network. Put the servers into `Config::secure`. The
plain name servers are not asked then:

```rust
let cfg = dns::Config {
    secure: vec![dns::Server::tls(SocketAddr::new(IpAddr::V4([1, 1, 1, 1]), 853), "cloudflare-dns.com")],
    ..dns::Config::default()
};
let r = dns::Resolver::new(cfg);
for rr in r.lookup("gmail.com", netpkt::dns::TYPE_MX)?.records {
    plat::write_stdout(format!("{}\n", rr.data.text()).as_bytes());   // "5 gmail-smtp-in.l.google.com"
}
```

#### Check answers with DNSSEC

DNSSEC proves with signatures that an answer is genuine. The check is off by default.
`Config::dnssec: Some(dns::Dnssec::root())` checks every answer up to the keys of the root zone:

| Result | Meaning |
|---|---|
| `Secure` in `Lookup::security` | the answer is signed and correct |
| `Insecure` in `Lookup::security` | the zone is not signed |
| an error with `code == dns::BOGUS` | the answer is forged or broken |

A host can publish its certificate in signed DNS records of the type TLSA. This is called DANE (RFC 7671).
`netio::dane::trust(&r, host, port)` makes a `Trust::Dane` of them when they are secure. Otherwise it returns
the trust in the system's CAs:

```rust
let r = dns::Resolver::new(dns::Config { dnssec: Some(dns::Dnssec::root()), ..dns::Config::system() });
let trust = netio::dane::trust(&r, "www.example.org", 443)?;
let tcp = plat::net::TcpStream::connect(&r.resolve("www.example.org", 443)?[0], 5000)?;
let tls = netio::tls::connect(Box::new(tcp), netio::tls::ClientConfig::new(trust, "www.example.org"));
```

#### Link-local name servers

An IPv6 link-local address is valid on one network interface only, so it needs a zone. A line
`nameserver fe80::1%eth0` in `resolv.conf` names the interface, `%2` gives its number. JFLib keeps the zone in
`SocketAddr::scope`, which becomes `sin6_scope_id` of the socket address.

| Function | What it does |
|---|---|
| `netio::dns::Config::system()` | reads this computer's name servers. On Windows it takes those of the adapters, with their scope (`plat::net::dns_servers`). |
| `plat::net::ip_scope_parse` | reads an address with its zone |
| `if_index` | the number of an interface by its name. Linux reads `/sys/class/net/NAME/ifindex`. |
| `local_addrs` | the computer's own addresses |
| `SocketAddr::parse`, `Display` | read and write `[fe80::1%2]:53` |

### Find and announce services in the local network

Printers, media players and many other devices announce themselves in the local network, without a server.
`netio::mdns` finds them and announces services of your own, with Multicast DNS and DNS-SD (RFC 6762, 6763).

```rust
use netio::mdns;
for p in mdns::browse("_ipp._tcp", 1500)? {
    plat::write_stdout(format!("{} at {}:{}\n", p.instance, p.host, p.port).as_bytes());
}
```

This asks for printers and waits 1500 ms for answers. Each result has the host, the port, the addresses and the
TXT entries, which hold details as key and value.

| Function | What it does |
|---|---|
| `mdns::browse` | lists the instances of a service type once |
| `mdns::Browser` | watches a service type and reports instances that come and go |
| `mdns::resolve` | finds the addresses of a name under `.local`. On Linux `dns::resolve` answers `.local` this way too. |
| `mdns::Responder` | announces services of your own |

#### Announce a service

```rust
let r = mdns::Responder::new()?;
let reg = r.register(&mdns::Service::new("Lab server", "_http._tcp", 8080).txt("path", Some(b"/")))?;
let name = reg.wait(5000)?;   // "Lab server._http._tcp.local", or "Lab server (2)..." when taken
```

The responder first asks whether the name is free. If another device holds it, the service is renamed to "Name
(2)". Keep the returned `Registration`. When you drop it, the service says goodbye and disappears from the lists
of the others.

> **Note:** The app's manifest needs `net.mdns query` for asking and `net.mdns announce` for a responder.

Port 5353 is shared with the responder of the operating system.

### Send e-mail

`netio::smtp::send` hands a message to a mail server. A `Mail` has a text and, if you like, an HTML version of
it. Subjects may contain any character (RFC 2047).

```rust
use jflib::netio::smtp::{self, Mail, Security, SmtpConfig};

let cfg = SmtpConfig {
    host: "mail.example.org".into(),
    port: 587,
    security: Security::StartTls,
    username: "ada".into(),
    password,
    helo: "tool.example.org".into(),       // our own name
    extra_cas: Vec::new(),                 // CAs trusted besides the system's
    timeout_ms: 30_000,
};
let mail = Mail {
    from: "ada@example.org".into(),
    to: vec!["bob@example.org".into()],
    subject: "Report".into(),
    text,
    ..Mail::default()
};
smtp::send(&cfg, &mail)?;
```

| `Security` | Connection | Usual port |
|---|---|---|
| `Security::StartTls` | starts plain and switches to TLS (STARTTLS) | 587 |
| `Security::Tls` | TLS from the start | 465 |
| `Security::None` | plain, to any server, for example a relay inside a network | 25 |

The login uses AUTH PLAIN or LOGIN, only over TLS. A user name on a plain connection is refused.

### Run commands on another machine with SSH

`netio::ssh::Client` logs in to a machine and runs commands there:

```rust
use jflib::netio::ssh::{Client, HostKeyCheck};

let tcp = plat::net::TcpStream::connect(&addr, 5000)?;
let mut ssh = Client::connect(Box::new(tcp), HostKeyCheck::Pinned("SHA256:...".into()))?;
ssh.auth_key("admin", &key)?;                          // or auth_password
let result = ssh.exec("uname -a", b"", 1 << 20)?;      // status, stdout, stderr
```

`HostKeyCheck` makes sure that you talk to the right machine. `Pinned` takes the fingerprint of its key, as
`ssh-keygen -l` shows it. `KnownHosts` reads a known_hosts file.

| Purpose | Algorithms |
|---|---|
| Key exchange | mlkem768x25519-sha256, curve25519-sha256, both with OpenSSH's strict key exchange |
| Host keys | ssh-ed25519, ECDSA, RSA with SHA-2 |
| Encryption | chacha20-poly1305, AES-GCM, AES-CTR |

For SSH without a socket, in a simulator or a test, see [Run SSH without sockets](#run-ssh-without-sockets).

### Store data on the disk

Two crates keep data safely: `datastore` is a small database, `cas` a store for backups.

#### Keep records in a database

A `datastore::Store` holds collections of JSON records in one folder. It survives a crash or a power cut: a
write-ahead log makes sure that a confirmed change is never lost.

```rust
use jflib::formats::json::Value;
use jflib::datastore::{Store, StoreError};

let store = Store::open("data://db")?;                      // one process at a time
store.put("users", "ada", Value::object([("name", Value::string("Ada"))]))?;
store.write(|view, tx| {                                    // a transaction: all changes or none
    if !view.contains("users", "bob")? {
        tx.put("users", "bob", Value::object([("name", Value::string("Bob"))]));
    }
    Ok::<(), StoreError>(())
})?;
```

The records lie in a page file, which may be larger than memory. Opening the store does not read every record.
For logs that only grow use `Journal`.

An index finds records by a field instead of looking at all of them. It is stored with the records:

```rust
store.add_index("users", "email", Index::field("email").unique())?;
let ada = store.find_one("users", "email", &Key::from("ada@example.org"))?;
```

| Function | What it does |
|---|---|
| `add_index` with `Index::field` | an index over a field |
| `add_index` with `Index::by` | an index over keys that a function of yours computes |
| `unique()` | refuses a change that would give two records the same key, with `StoreError::Conflict` |
| `find`, `find_one`, `range` | read through an index |

`Store::open_encrypted` and `Journal::open_encrypted` encrypt the files with a key of 32 bytes. Take it for
example from `plat::secret::secret_get` ([chapter 20](#20-secrets-passwords-tokens-keys)). `rekey` encrypts a
store, changes the key, or decrypts it.

#### Keep backups in a repository

A `cas::Repo` cuts files into chunks and stores every chunk once, however many backups contain it. All data is
encrypted. A snapshot describes one backup and is signed.

```rust
use jflib::cas::{Repo, Unlock};

let repo = Repo::open("D:/Backups/repo", Unlock::Passphrase(passphrase))?;
let newest = repo.snapshot_ids().pop();
```

Only trusted keys save and load snapshots. You name them with `CreateOptions::signer` or `trust_signer`. Any
other key gets `CasError::UntrustedSigner`.

> **Note:** The repository key protects the list of trusted keys. So the list does not keep out someone who can
> open the repository.

A repository lives in a folder (`cas::Folder`, `Repo::open(path, ..)`) or in any other `cas::Store`, through
`Repo::create_in` and `open_in`. A `Store` keeps objects by kind and name, the way S3, SFTP or WebDAV do. A
store of your own must meet three demands:

* A write is atomic and durable.
* Chunks can be read in ranges.
* `Store::lock` lets one holder in at a time.

### Hash, sign and encrypt data

The crate `crypto` has the usual building blocks. This example encrypts a text so that nobody can read or change
it:

```rust
use jflib::{crypto, plat};

let key: [u8; 32] = plat::random_bytes();
let nonce: [u8; 24] = plat::random_bytes();      // 24 bytes: random nonces are safe here
let sealed = crypto::aead::x_seal(&key, &nonce, b"header", b"the secret");
let opened = crypto::aead::x_open(&key, &nonce, b"header", &sealed);   // None if anything changed
```

| Purpose | What there is |
|---|---|
| Hashes | SHA-2 including SHA-384, SHA-3, BLAKE2b, BLAKE3 |
| Message codes (MAC), key derivation (KDF) | HMAC, HKDF, Argon2id for passwords |
| Encryption (AEAD) | ChaCha20-Poly1305, XChaCha, AES-GCM |
| Key exchange | X25519, P-256, P-384, ML-KEM |
| Signatures | Ed25519, RSA (PKCS#1 v1.5, PSS) and ECDSA P-256 / P-384, signing and verification |

#### Where the random bytes come from

`crypto` never makes randomness itself, you pass it in. `plat::random_bytes` gives it on Windows, Linux, macOS,
iOS and Android. The browser has no system generator in `plat`. A web page takes `crypto.getRandomValues`.

#### Old algorithms for old protocols

Some protocols are defined with algorithms that are too weak today. SHA-1 and MD5 are broken for collisions, so
new designs take SHA-256.

| Function | What it is | For |
|---|---|---|
| `sha1`, `Sha1`, `hmac_sha1` | SHA-1 | WPA2 and WPA3 |
| `pbkdf2::<H>`, `pbkdf2_sha1` | PBKDF2 over any hash, or SHA-1 | WPA2 and WPA3 |
| `aes_wrap`, `aes_unwrap` | the AES key wrap (RFC 3394). `aes_unwrap` checks the integrity value. | WPA2 and WPA3 |
| `cmac_aes` | AES-CMAC (RFC 4493) | WPA2 and WPA3 |
| `md5`, `Md5`, `md5_parts`, `hmac_md5` | MD5 and HMAC-MD5 (RFC 1321, 2104) | RADIUS |

### Compress data

The crate `compress` packs and unpacks the usual formats. Each has a pair of functions:

```rust
let packed = compress::zstd::compress(&data, 3);
let back = compress::zstd::decompress(&packed, 64 << 20);     // at most 64 MiB, None when damaged
```

`decompress` always takes the largest result you accept (`max_out`), so a small file cannot fill the memory.

| Format | Functions | Levels |
|---|---|---|
| gzip, zlib, DEFLATE | `compress::gzip::compress(data, level)`, `decompress(data, max_out)` | 0 to 9 |
| Brotli, the `br` of HTTP | `compress::brotli::compress(data, level)` | 0 to 11. `LEVEL_DEFAULT` is 5 and suits a web server's answers, 11 files that are compressed once. |
| LZ4 | `lz4::compress`, `lz4::compress_hc` for smaller blocks | only `compress_hc` |
| zstd | `compress::zstd::compress(data, level)` | 1 to 19, single-segment frames with checksums |

The crate also computes CRC-32, Adler-32 and xxHash. `Codec` picks LZ4 or zstd by name.

#### Many small records

Small records compress badly one by one. A dictionary holds what they have in common, in the format of
`zstd --train`:

```rust
let dict = zstd::Dictionary::train(&samples, 16 << 10);       // at most 16 KiB
```

`compress_with_dict` uses it.

#### Data in pieces

`compress::stream` handles files larger than memory and live data. `gzip::Decoder::new().decode(input, out)`
takes input as it comes and writes at most `out`. Its only memory is a window of the format's size.

| Item | Use |
|---|---|
| `gzip::Decoder` | unpacks in pieces, the other formats have one too |
| `gzip::Encoder`, `zstd::Encoder` | pack in pieces. `Flush::Sync` sends out all data so far, for live data. |
| `stream::decode_all(dec, read, write, limit)` | pumps a whole file through a decoder |

### Read and write JSON, XML and text encodings

The crate `formats` handles data formats as text and depends on nothing else. With `record!` you describe your
data as a struct and get the JSON for it:

```rust
use jflib::formats::{json, record, wire_enum};
use jflib::formats::jmap::Json;

wire_enum! { pub enum Kind { File = "file", Folder = "folder" } }
record! { pub struct Entry { pub name: String, pub kind: Kind, pub size: u64 } }

let v = json::parse(br#"{"name": "notes.txt", "kind": "file", "size": 1234}"#)?;
let e = Entry::from_json(&v).unwrap_or_default();
let text = json::stringify(&e.to_json())?;           // {"name":"notes.txt","kind":"file","size":1234}
```

`record!` gives the struct `to_json` and `from_json`, `wire_enum!` makes an enum that travels as a string. Both
belong to `formats::jmap`. A missing or mistyped member reads as its default, an unknown one is ignored. So old
and new programs read each other's data.

| Module | What it does |
|---|---|
| `formats::json` | strict JSON with limits. A number is kept exactly as it was written. |
| `formats::jmap` | typed records, as above |
| `formats::xml` | XML, see below |
| `formats::encoding` | text encodings, see below |

`json::parse_with_limits` sets limits of your own. `json::stringify_pretty(&v, limits, 2)` writes indented JSON,
for files that people read and compare (JFNetworker's `.jfnet`).

#### XML

| Reader | For |
|---|---|
| `Reader` | strict XML piece by piece, with namespaces and byte offsets |
| `Lenient` | files from editors: forgives errors |
| `parse` | a small tree with limits. Refuses a DTD, comments and mixed content. |

#### Text encodings

`formats::encoding` reads and writes strict UTF-8 and UTF-16, told apart by their byte-order mark. It also knows
every encoding of the WHATWG Encoding Standard, and treats them as browsers do.

| Item | What it covers |
|---|---|
| `Charset` | the single-byte sets of the web and of DOS files |
| `MultiByte` | Shift_JIS, EUC-JP, ISO-2022-JP, GBK, gb18030, Big5 and EUC-KR, with `encode` and `encode_html` |
| `label("iso-8859-2")` | finds an encoding by its label, as the standard reads labels |
| `from_code_page(932)` | finds an encoding by the number of its Windows code page |
| `decode_label` | decodes bytes by a label |
| `Decoder` | decodes input in pieces |

The old paths `agent_core::json`, `agent_core::jmap`, `base::xml` and `base::encoding` lead to the same modules.

### Watch folders, start programs, use local sockets

Servers and agents often work closely with the system. The crate `plat` has what they need.

#### Watch folders for changes

`plat::watch::Watcher` reports what changes below some folders, with all their subfolders:

```rust
let w = plat::watch::Watcher::new(&roots)?;
loop {
    let changes = w.take(1000);                  // waits up to 1000 ms
    if changes.overflow { rescan(); }            // events were lost: look at the whole folder again
    for path in &changes.paths { sync(path); }   // this path changed
}
```

Every change after `new` returned is seen. A folder that is deleted or moved away is tried again every second.
Until it is back, `watching()` is false and every `take` reports `overflow` after its wait. A program that
rescans on `overflow` therefore goes on by polling. On Linux this also holds for a folder that could not be
watched or listed yet.

| System | How it is done |
|---|---|
| Windows | ReadDirectoryChangesW |
| Linux | inotify |
| Android | inotify, on the app's folders (`/data`, `/documents` ...) |
| macOS | FSEvents |
| iOS | not available |

#### Start another program

```rust
let mut child = plat::process::Command { program: "git", args: &["status"], cwd: None, env: &[] }.spawn()?;
```

| Field | Meaning |
|---|---|
| `program` | a path, or a name to find in PATH. No shell is involved. |
| `args` | the arguments |
| `cwd` | the working folder, `None` for the current one |
| `env` | changes to the environment. `None` as a value removes a variable. |

The `Child` has pipes for input and output. `Child::id()` gives its process id.

> **Warning:** Dropping the `Child` ends the process and everything it started.

#### Check whether a process runs

`plat::process_alive(pid)` tells whether a process with this id runs, for example the owner of a lock file or a
helper started earlier. A process of another user counts too. It works on every target, in the browser it is
always false. `plat::process_id()` is the id of your own process.

Ids are used again once a process has ended. Where that matters, a lock file should hold more than the id.

#### Talk to a program on the same machine

A Unix domain socket is a connection through a file instead of a port. `plat::net::UnixListener::bind(path)`
listens, `connect_unix(path, ms)` connects, and the stream has the same calls as `TcpStream`. It works on Linux,
macOS and Windows 10 from version 1803.

`bind` removes an old socket file only when nobody listens on it any more. A file, a folder or a socket in use
stays, and `bind` fails. A dropped listener removes its socket file, but not a new one that another program has
put there meanwhile.

### Random numbers, measurements, caches and patterns

The crate `base` has small tools that servers and simulators need. They compute the same result on every target.

#### Random numbers that repeat

`Pcg32` gives the same numbers for the same seed, which makes a test or a simulation repeatable:

```rust
let mut rng = base::rng::Pcg32::new(seed, 0);        // a seed and a stream
let mut one = base::rng::Pcg32::derive(seed, id);    // a generator for one of many objects
```

It is the reference PCG32. For keys and nonces use `plat::random_bytes`, see
[Hash, sign and encrypt data](#hash-sign-and-encrypt-data).

#### Measure response times

`base::metrics` measures without keeping the single values:

| Type | What it measures |
|---|---|
| `Counter` | a number that only grows |
| `Gauge` | a value that goes up and down, and its maximum |
| `Hist` | a distribution: `quantile(per_mille)`, `p50`, `p95`, `p99`, `merge` |
| `Window` | the same over the last stretch of time |

```rust
let mut w = Window::new(300, 1_000_000_000);         // five minutes: 300 slots of 1 s, in nanoseconds
w.record(now, took);
let slow = w.p99(now);                               // over what is still in the window
```

`per_slot` gives the values for a chart. `Window::hist_between(from, to)` merges the slots of a time span into
one `Hist`. A time series takes a point per interval from it, as JFNetworker's `jfn_sim::series` does.

How exact is it? `Hist` is exact below 32. Above that it has 32 steps per power of two, so a quantile is at most
1.6 % off. All arithmetic is with integers. A window makes its slots with the first value, so an unused one
holds no memory. `Window::bytes()` tells what it holds, which JFNetworker counts into the memory budget of its
keyframes.

#### Spread keys over several servers

`base::hashring` decides which server keeps which key (consistent hashing). When a server comes or goes, only
the keys of its own part move:

| Function | What it does |
|---|---|
| `Ring::add(member, key, vnodes)` | puts a member on the ring, with `vnodes` tokens made from its key. All devices that know the members build the same ring. |
| `owner(hash64(key))` | the member for a key: the one of the first token at or after the hash |
| `preference(h, n)` | the next `n` different members, for copies of the key |
| `preference_by` | the same, but skips members that are down or draining |
| `shares()` | how much of the ring each member has |

#### Keep the entries used last

`base::lru::Lru` is a map with a limit on its number of entries and on their weight in bytes. It forgets the
least recently used ones. `insert` returns what had to go. `get` counts as a use, `peek` does not. It uses
ordered maps only, so its behaviour repeats.

#### Match file names and text

`base::pattern` has the patterns of shells and of grep:

| Function | What it does |
|---|---|
| `glob(pat, name)` | matches a file name, with `*`, `?`, `[a-z]`, `[!x]`, `[[:digit:]]` and `\x`. The rules are those of fnmatch without flags. |
| `has_glob(word)` | tells whether a word contains a wildcard |
| `Regex::new(pat, syntax, icase)` | compiles a regular expression in POSIX's `Syntax::Basic` or `Syntax::Extended` |
| `find`, `find_at` | the leftmost and longest match, as byte offsets |

`glob` does not know folders. Match a path part by part, and hide dot files yourself.

A `Regex` knows classes, anchors, `* + ? {m,n}`, groups, alternatives and GNU's `\w \s \< \> \b`. It has no
back-references. It runs a Pike VM, so even `(a|a)*b` against a long text takes linear time, not exponential. A
refused pattern says why in the words of GNU grep (`ReErr::text()`). JFNetworker's shell uses this module, and
the group `pattern` of `apps/coretest` tests it.

### Build and read packets

The crate `netpkt` turns bytes into packets and packets into bytes. It opens no sockets and reads no clock, so
it always gives the same result. It was written for JFNetworker's simulator and suits packet tools and tests as
well.

A packet is built from the inside out. `Pkt` holds the payload with free room in front of it, and every header
goes into that room:

```rust
let mut p = Pkt::new(netpkt::pkt::HEADROOM, b"payload");
UdpHdr::new(40000, 53).push_v4(&mut p, src, dst);
Ipv4Hdr::new(src, dst, ipv4::PROTO_UDP, 64).push_onto(&mut p);
EthHdr { dst: gw_mac, src: my_mac, ethertype: eth::ET_IPV4 }.push_onto(&mut p);
let frame = p.into_vec();
```

Most protocols come with two kinds of types:

| Kind | Examples | What it does |
|---|---|---|
| View | `EthView`, `Ipv4View`, `TcpView` | checks the lengths once and then reads fields without copying |
| Record | `Ipv4Hdr::push_onto`, `TcpHdr::push_v4` | writes a header in front of a payload, with `Pkt::push` |

#### Addresses, checksums and basic protocols

| Item | What it is |
|---|---|
| `Mac`, `Ipv4`, `Ipv6` | addresses, IPv6 in the text form of RFC 5952 |
| `Prefix4`, `Prefix6` | networks |
| `checksum::sum`, `finish`, `verify` | the Internet checksum, also with the pseudo headers of UDP and TCP |
| `update16` | adapts a checksum after one field of 16 bits changed |
| `checksum::update(ck, old, new)` | the same after any run of bytes changed (RFC 1624) |
| `crc32` | the checksum of an Ethernet frame |
| `Reassembly` | puts IPv4 fragments together again |

The crate also has 802.1Q tags, ARP, IPv4 fragmentation, and ICMP errors with the packet they quote.

#### Translate addresses (NAT)

A router with NAT replaces addresses and ports in passing packets. `nat::rewrite` does it in place and adapts
every checksum it touches:

```rust
nat::rewrite(pkt, Side::Src, addr, Some(port));      // Side::Dst for the way back
```

| Function | What it does |
|---|---|
| `nat::rewrite` | changes the source or destination address, and the port if you give one |
| `nat::rewrite_quoted` | does the same to the packet that an ICMP error quotes, and to the error's own checksum (RFC 5508) |
| `nat::Flow::of` | reads what translation and filters look at: addresses, ports or the ICMP identifier, type and code, TCP flags, fragment position |
| `Flow::quoted` | reads the same from a quoted packet |

What changes depends on the packet:

* The checksums of the IPv4 header, TCP and UDP follow, with the pseudo header. A UDP checksum of 0 stays 0.
* An ICMP query has no port. Its identifier changes instead.
* In a later fragment only the address changes, because the ports are in the first one.

#### Read HTTP from pieces

`http::Parser` reads HTTP/1.1 from pieces of any size. The rules are those of `netio::http`.

| Function | What it does |
|---|---|
| `push` | adds bytes and gives the next event |
| `poll` | gives the events after it, pipelined messages one after the other |
| `finish` | tells the parser that the stream has ended |
| `http::encode_request`, `encode_response`, `encode_chunked` | write messages |

The event `More` asks for more bytes. A message then arrives as one `Head`, any number of `Data` and an `End`.

### Show packets in an inspector

`decode` takes a frame apart the way capture tools do. You need it for a packet list, a detail view or a filter:

```rust
let (proto, line) = decode::info(&frame);        // the topmost protocol and a one-line summary
for layer in decode::layers(&frame) { /* layer.title, layer.fields, layer.problems */ }
```

| Function | What it gives |
|---|---|
| `decode::info` | one line about a frame |
| `decode::layers(frame)` | every layer with its fields, their position in the bytes and the problems found |
| `decode::proto_mask` | bits for a filter, such as `decode::P_BGP` |
| `decode::ip_mask`, `decode::stack_ip` | the same for packets without a link header, as on serial lines |
| `pcapng::Writer`, `pcapng::read` | write and read capture files for Wireshark |

#### How protocols are recognised

| Protocol | Recognised by | Filter bit | Example of a summary |
|---|---|---|---|
| DHCP | ports 67 and 68 | `P_DHCP` | "DHCP Discover - Transaction ID 0x3d1d" |
| DNS | port 53 | `P_DNS` | "Standard query response 0x1234 A www.lab CNAME web.lab A 10.0.2.20" |
| STP, RSTP | LLC header | `P_STP` | "RST. Root = 4096/0/02:4a:00:00:01:00  Cost = 0  Port = 0x8001" |
| RIP | port 520 | `P_RIP` | "RIPv2 Response, 3 routes", "RIPv1 Request for the whole table" |
| ICMPv6 | IPv6 header | `P_ICMPV6` | "Neighbor Advertisement 2001:db8::5 (sol, ovr) is at 02:4a:00:00:01:01" |
| OSPF | IP protocol 89 | `P_OSPF` | "Hello Packet, DR 10.0.0.2, BDR 10.0.0.1, 3 neighbors", "LS Update, 2 LSAs" |
| EAPOL | ethertype 0x888E | `P_EAPOL` | "Key (Message 2 of 4)" |
| BGP | port 179 | `P_BGP` | "OPEN Message, AS 65001, hold time 180, ID 1.1.1.1, KEEPALIVE Message" |
| TFTP | port 69, or its shape between two ports above 1023 | `P_TFTP` | "Data Packet, Block: 3 (last)" |
| FTP | port 21, data on port 20 | `P_FTP` | "Request: USER anna" |
| SMTP | ports 25 and 587 | `P_MAIL` | "C: EHLO pc1", "C: DATA fragment, 345 bytes" |
| POP3 | port 110 | `P_MAIL` | "S: +OK 2 messages" |
| IMAP | port 143 | `P_MAIL` | |
| SNMP | ports 161 and 162 | `P_SNMP` | "GetRequest 4660: SNMPv2-MIB::sysName.0" |
| Telnet | port 23 | `P_TELNET` | |
| RADIUS | ports 1812, 1813, 1645, 1646 | `P_RADIUS` | |

NTP and syslog are taken apart as well. The protocol itself comes back as a `Proto`, for example `Proto::Ftp`,
`Proto::FtpData`, `Proto::Smtp` or `Proto::Pop3`.

#### What the detail view shows

Every protocol shows all its fields. These also show problems, or have something special:

| Protocol | What you see |
|---|---|
| RIP | One field per entry. Problems: a field of version 1 that must be zero, metrics outside 1 to 16, masks with gaps, bytes after the last entry. |
| OSPF | Every LSA with its bytes. Problems: a wrong checksum of the packet or an LSA, another version, lengths that do not add up. |
| EAPOL | The title "802.1X Authentication, EAPOL-Key (Message 3 of 4)", the bits of Key Information by name, the RSN element and the KDEs of plain key data. |
| BGP | Each capability, attribute, withdrawn route and prefix. A problem is what a receiver would answer with a NOTIFICATION. The rest of a message from an earlier segment is shown as such. |
| FTP, POP3 | Each line with its command, code or status. |
| SMTP | Each line with its command, code and enhanced code, and the lines of a message after DATA. |
| IMAP | Each line with its tag, command or status and response code. |
| SNMP | The names of the objects. A BER error is a problem at its place. |
| SNMPv3 | msgFlags, the user and the scoped PDU, or "verschlüsselt" (German for encrypted). |
| RADIUS | Every attribute. A hidden password stays hidden, and EAP is one line. |
| EAP | A layer of its own under EAPOL. |
| SSH | The identification line and packets in the clear, after that "verschlüsselt". |

### Read and write DHCP, DNS, NTP and syslog

#### DHCP

`dhcp` reads and writes the messages with which a device gets its address (RFC 2131, 2132):

```rust
let mut m = Dhcp::new(dhcp::OP_REQUEST, xid, mac);
m.set(Opt::MsgType(MsgType::Discover));
m.set(Opt::Params(vec![1, 3, 6, 15]));
let payload = m.to_bytes(dhcp::BOOTP_MIN);
```

| Item | What it does |
|---|---|
| `Dhcp` | a message with typed options, which keep their order |
| `DhcpView` | reads a message from bytes |
| `Opt::RelayInfo` | the option a relay adds (RFC 3046) |
| `to_bytes(dhcp::BOOTP_MIN)` | writes the message and pads it to the usual 300 bytes |

An option that is too long for one field is split when written and joined when read (RFC 3396).

#### DNS

```rust
let q = dns::Message::query(id, "www.lab", dns::TYPE_A, true).to_bytes();
let answer = dns::Message::parse(&reply)?;          // answers, authority, additional
```

A `Message` (RFC 1035) has a header, questions and records: A, AAAA, NS, CNAME, PTR, MX, SOA, TXT and more.
Names are compressed when written and expanded when read. A loop in them is refused.

| Function | What it does |
|---|---|
| `to_bytes_max(512)` | writes at most 512 bytes. It leaves out whole records and then sets the flag TC (truncated). |
| `reverse_v4` | the name for a reverse lookup |
| `is_subdomain` | whether a name lies in a zone |

To ask a real name server, use [`netio::dns`](#look-up-names-with-dns).

#### NTP and syslog

| Module | What it has |
|---|---|
| `ntp` | the header of 48 bytes, timestamps (`Ts`) that keep whole nanoseconds, and `offset_delay` for the clock's error |
| `syslog` | `pri` for the priority, the message forms of BSD and IOS, and `parse` |

### Read and write IPv6 packets

`ipv6` handles packets, `icmpv6` the messages that keep an IPv6 network running. This asks for the MAC address
of a neighbour and splits a large packet:

```rust
let group = target.solicited_node();
let msg = Nd::ns(target, Some(my_mac)).encode(src, group);      // with the checksum
let pkt = Ipv6Hdr::new(src, group, ipv6::NH_ICMPV6, 255).packet(&msg);
let nd = Nd::parse(&Icmp6View::parse(body)?).ok()?;            // then nd.check_ip(src, dst, hops)
let parts = ipv6::fragment(&big, 1280, id)?;                    // 1280 bytes, then the rest
```

#### Packets, extension headers and fragments

| Item | What it does |
|---|---|
| `Ipv6View` | reads a packet |
| `ext_headers` | lists its extension headers |
| `upper_layer` | finds the header that carries the payload |
| `Ipv6Hdr::packet`, `push_onto` | write the fixed header |
| `fragment(packet, mtu, id)` | splits a packet as a sender does, in multiples of 8 bytes (RFC 8200 4.5) |
| `frag` | reads a fragment header |
| `Reassembly6::add` | joins fragments, checks offsets and lengths, and refuses overlaps (RFC 5722) |

#### ICMPv6 and Neighbor Discovery

With Neighbor Discovery (RFC 4861) devices find each other and their router.

| Item | What it does |
|---|---|
| `Icmp6` | echo and the errors of RFC 4443, with the checksum over the pseudo header |
| `error_quote` | the part of a packet that an error quotes. It fills the minimum MTU of 1280 bytes. |
| `ns`, `na` | ask for a neighbour, and answer |
| `rs` | asks for a router |
| `Nd` | all messages: also router advertisements with their flags and lifetimes, and redirects |
| `Nd::parse`, `check_ip` | read and check a message (RFC 4861 6.1 and 7.1), an `NdErr` says what is wrong |

The options are the link-layer address of source and target, prefix information, the MTU and the redirected
header. The checks are these:

* The hop limit is 255 and the code is 0.
* The lengths of the options are right.
* A router advertisement comes from a link-local address.
* Duplicate address detection (DAD) goes only to a solicited-node group.

| Address helper | What it gives |
|---|---|
| `Ipv6::solicited_node` | the group in which a neighbour is asked |
| `Ipv6::link_local_of(mac)`, `eui64_in(prefix, mac)` | an address made from the MAC (RFC 4291 appendix A) |
| `Mac::of_ipv6_multicast` | the MAC of a group |

### Choose the best address

A name often leads to several addresses, IPv4 and IPv6. `addrsel` puts them in the order in which a program
should try them (RFC 6724 6):

```rust
let mut d = vec![addrsel::Dest::new(v4, Some(my_v4)), addrsel::Dest::new(v6, Some(my_v6))];
addrsel::sort(&mut d);                              // v6 first: precedence 40 against 35
```

`Dest::new(addr, Some(src))` takes a destination and the source address it would be reached from. `None` stands
for one that cannot be reached. `src_len` is the length of the source's prefix. `src_deprecated` says that its
preferred lifetime has ended.

A host with a global IPv6 address tries IPv6 first. One with only a link-local IPv6 address tries IPv4 first.

#### The rules in their order

1. Destinations that cannot be reached come last.
2. Source and destination have the same scope.
3. The source is not deprecated.
4. Source and destination have the same label.
5. The higher precedence wins.
6. The smaller scope wins.
7. Between two IPv6 destinations the longest common prefix with the source wins. It counts up to the length of
   the source's prefix, as in glibc.
8. Otherwise the given order stays, because `sort` is stable.

`scope`, `precedence` and `label` give the values of the RFC's sections 3.1, 3.2 and its default table in 2.1.
There an IPv4 address counts as ::ffff:a.b.c.d. The RFC's rules 4 and 7 (home addresses, native transport) need
Mobile IPv6 and tunnels. They are left out.

### Read and write spanning tree frames

Switches use the spanning tree protocol to avoid loops. They exchange BPDUs, small frames that name the root of
the tree and the way to it. `stp` has those of STP (802.1D-1998: Configuration and TCN) and RSTP (802.1D-2004:
RST).

```rust
let t = Times { msg_age: 0, max_age: 20, hello: 2, fwd_delay: 15 };     // seconds
let me = BridgeId::new(4096, mac);
let b = Bpdu::rst(stp::F_PROPOSAL, me, 0, me, PortId::new(128, 1), t).with_role(Role::Designated);
let frame = b.frame(port_mac);                      // 60 bytes, padded
let back = stp::of_frame(&frame);                   // Some(b)
```

| Item | What it is |
|---|---|
| `BridgeId` | priority with the system ID extension, then the MAC. The lower one is better. |
| `PortId` | priority in steps of 16, and the port number |
| `Role` | the role of a port in an RST BPDU |
| `F_PROPOSAL`, `F_AGREEMENT`, ... | the flags |
| `path_cost(kbps)` | the cost of a link after 802.1D-2004 Table 17-3: 20 000 for 1G, 2 000 for 10G, 200 for 100G |
| `Bpdu::parse` | reads a BPDU and checks the protocol identifier, type and length (9.3.4). An MST BPDU reads as an RST BPDU. |
| `Bpdu::frame(src)` | writes the 802.3 frame with LLC 42 42 03 to 01:80:c2:00:00:00 |
| `stp::of_frame` | reads such a frame back |

### Read and write RIP

RIP is a simple routing protocol: routers tell their neighbours which networks they reach. `rip` has version 2
(RFC 2453) and version 1 (RFC 1058).

```rust
let m = rip::Rip::response(2, vec![rip::Rte::v2(net, Ipv4::UNSPECIFIED, 2, 0)]);
let mut p = Pkt::new(netpkt::pkt::HEADROOM, &m.to_bytes());
UdpHdr::new(udp::PORT_RIP, udp::PORT_RIP).push_v4(&mut p, src, rip::GROUP);
let heard = rip::RipView::parse(payload).map(|v| rip::Rip::read(&v));
```

| To write | What it does |
|---|---|
| `response` | a message with routes. You split at `rip::MAX_ENTRIES` yourself. |
| `request_all` | asks for the whole table |
| `Rte::v2(prefix, next_hop, metric, tag)` | an entry of version 2 |
| `Rte::v1(addr, metric)` | an entry of version 1 |
| `Auth::password` | an entry with a password in plain text |

| To read | What it gives |
|---|---|
| `RipView` | command, version and the complete entries of 20 bytes |
| `routes()` | the entries without the authentication entry |
| `auth()` | the authentication entry (RFC 2453 4.1), its password with `text()`. Keyed MD5 is recognised, not checked. |
| `trailing()` | bytes after the last entry |
| `Rte::prefix()` | the destination of a version 2 entry. Version 1 has no mask, the receiver has to work it out. |

### Read and write OSPF

With OSPF routers share a map of the whole network. `ospf` has version 2 (RFC 2328 appendix A). The map consists
of LSAs (link state advertisements), each a piece from one router.

```rust
let hdr = ospf::Header { kind: ospf::T_HELLO, router: rid, area: 0, autype: ospf::AU_NULL, auth: [0; 8] };
let bytes = ospf::Packet { hdr, body: ospf::Body::Hello(hello) }.to_bytes();
let back = ospf::OspfView::parse(&bytes).filter(|v| v.checksum_ok()).map(|v| ospf::Packet::read(&v));
```

#### Packets

`Packet::to_bytes` fills in the length and the checksum, `Packet::read` turns a view into a record.

| Item | What it is |
|---|---|
| `Header` | the fields all packets share |
| `Body::Hello` | finds neighbours |
| `Dd` | describes the database |
| `Lsr` | asks for LSAs |
| `Lsu` | an update with LSAs, kept byte for byte |
| `Ack` | confirms LSAs |

`OspfView` reads the header of 24 bytes: version, type, length, router ID, area, checksum, authentication type
and field. `checksum_ok()` checks the IP checksum without the authentication field. `lsu_spans()` finds the LSAs
of an update.

#### LSAs

```rust
let lsa = ospf::Lsa::new(ospf::LSA_ROUTER, rid, rid, ospf::INITIAL_SEQ, ospf::OPT_E, body).to_bytes();
assert!(ospf::lsa_checksum_ok(&lsa));
```

| Item | What it does |
|---|---|
| `Lsa::parse`, `Lsa::new(..).to_bytes()` | read and write an LSA, with its `LsaHeader` |
| `LsaBody::Router`, `Network`, `Summary`, `External`, `Other` | the contents. `Summary` stands for the types 3 and 4. |
| `lsa_checksum`, `lsa_checksum_ok` | the Fletcher checksum (12.1.7) |
| `set_age` | changes the age, which the checksum does not cover |
| `compare` | tells which of two instances is more recent (13.1) |
| `LsaKey` | names an LSA |

The constants of appendix B are there too, such as `MAX_AGE`, `LS_REFRESH_TIME`, `MIN_LS_INTERVAL` and
`MIN_LS_ARRIVAL`. So are the option bits, the DD flags and the types of LSAs and links.

### Read and write BGP

BGP connects the networks of the Internet. Its messages run over TCP, so you first cut them out of the byte
stream. `bgp` has the messages of BGP-4 (RFC 4271).

```rust
let caps = vec![bgp::Cap::Mp { afi: bgp::AFI_IPV4, safi: bgp::SAFI_UNICAST },
                bgp::Cap::RouteRefresh, bgp::Cap::As4(65001)];
let open = bgp::Message::Open(bgp::Open::new(65001, 180, rid, caps)).to_bytes(true);
while let Some(n) = bgp::frame(&stream)? {                  // Err: the NOTIFICATION to send
    let m = bgp::Message::read(&stream[..n], as4)?;
    stream.drain(..n);
}
```

| Function | What it does |
|---|---|
| `frame(stream)` | checks the header and gives the length of the first message once all of it is there. `Ok(None)` means that more bytes are needed. |
| `Message::read(bytes, as4)` | reads a message |
| `to_bytes(as4)` | writes it back, the same bytes |

`as4` says whether both sides agreed on AS numbers of 4 octets. An AS (autonomous system) is one network with
its own number.

#### The messages

| `Message` | Contents |
|---|---|
| `Open` | version, AS, hold time, identifier and the capabilities (RFC 5492) |
| `Update` | withdrawn routes, path attributes in their order with their flags, and the new prefixes (NLRI) |
| `Notification` | an error, after which the connection ends |
| `Keepalive` | shows that the other side is still there |
| `RouteRefresh` | asks for all routes again (RFC 2918) |

The capabilities are `Cap::Mp`, `RouteRefresh`, `As4` and `Other`. An AS above 65535 stands as `AS_TRANS` in
`Open`, the real number in the 4-octet capability.

#### Path attributes

| `AttrVal` | Meaning |
|---|---|
| `Origin`, `NextHop`, `Med`, `LocalPref` | the usual attributes |
| `AsPath` | the way through the networks, as `Segment`s of the kinds AS_SEQUENCE and AS_SET, with numbers of 2 or 4 octets |
| `AtomicAggregate`, `Aggregator` | a summarised route |
| `Communities` | marks on a route (RFC 1997) |
| `As4Path`, `As4Aggregator` | the 4-octet form for old routers |
| `Other` | an unknown attribute, byte for byte |

`Attr::new(val)` gives an attribute its usual flags, and the extended length bit when the value needs it.
`path_len` counts an AS_SET as one AS. `path_text` writes a path as "65002 {65010,65011}".

#### Errors

What a receiver must refuse (6.1 to 6.3) comes back as a `BgpErr`. It holds the code, subcode and data of the
NOTIFICATION to send. `error_name` and `code_name` give the names, also of the Cease subcodes (RFC 4486).

| Part | What is checked |
|---|---|
| Header | marker, length, type |
| `Open` | version, hold time, identifier, unknown parameters |
| `Update` | flags and lengths of attributes, a missing well-known attribute, ORIGIN, AS_PATH, prefixes |

### Read and write TFTP and FTP

#### TFTP

TFTP is a very simple file transfer, used by network devices to load their configuration. `tftp` has its packets
(RFC 1350) with options (RFC 2347).

```rust
let rrq = tftp::Packet::Rrq {
    file: "r1-config".into(), mode: "octet".into(),
    opts: vec![("blksize".into(), "1428".into())]
};
let ack = tftp::Packet::parse(payload)?;             // Packet::Ack { block: 1 }
```

| `Packet` | Meaning |
|---|---|
| `Rrq`, `Wrq` | asks to read or write a file, with a mode and options |
| `Data`, `Ack` | one block, and its confirmation |
| `Error` | an error. `error_of(code)` takes the text of the RFC. |
| `Oack` | the options the server accepts |

| Item | What it does |
|---|---|
| `TftpView` | reads the fields with their offsets, `Bad` says what is wrong |
| `opt("blksize")` | reads an option, upper and lower case are the same |
| `to_netascii`, `from_netascii` | convert line ends |
| `looks_like` | recognises a packet by its shape. A transfer leaves port 69 at once (RFC 1350 4), so the port does not help. |

#### FTP

`ftp` has the control connection (RFC 959), on which commands and replies travel as lines:

```rust
let mut replies = ftp::ReplyReader::new();
for r in replies.push(&bytes) { /* r.code, r.text() */ }
let (_, port) = ftp::host_port("Passive mode on (10,0,0,9,117,49).").unwrap_or_default();
```

| Item | What it does |
|---|---|
| `Command::parse`, `to_line` | read and write a command |
| `Reply`, `to_bytes` | a reply, also over several lines (4.2) |
| `is_preliminary`, `is_ok`, `is_intermediate` | what the code of a reply means |
| `Lines`, `ReplyReader` | take bytes in any pieces |
| `host_port`, `fmt_host_port` | the address in PORT and in a 227 reply, wherever its six numbers stand |
| `eprt`, `fmt_eprt`, `epsv_port`, `fmt_epsv` | the newer forms (RFC 2428) |

### Read and write mail protocols

`smtp` carries mail to a server, `pop3` and `imap` fetch it, and `imf` is the message itself. To send a mail
from your program, [`netio::smtp`](#send-e-mail) is enough.

#### SMTP as a client

```rust
let mut rd = smtp::ReplyReader::new();
for r in rd.push(&bytes) { /* r.code, r.status(): Some("5.1.1") */ }
```

| Item | What it does |
|---|---|
| `Command::parse`, `to_line` | read and write a command (RFC 5321) |
| `parse_path`, `fmt_path` | the address in `MAIL FROM:<a@b> SIZE=345` and `RCPT TO:<..>`. An empty address is the null reverse path. |
| `ReplyReader` | reads a server's replies from bytes in any pieces |
| `Ehlo::of_reply` | what a server can do: `has("PIPELINING")`, `size_limit()`, `auth("PLAIN")` |
| `stuff` | the bytes to send after DATA |
| `auth_plain` | the login with AUTH PLAIN (RFC 4954, 4616) |

A `Reply` may have several lines. `is_positive`, `is_intermediate`, `is_transient` and `is_permanent` tell what
it means.

#### SMTP as a server

`Stream` is the server's side of a connection:

```rust
let mut st = smtp::Stream::new();
st.push(&bytes);
while let Some(line) = st.line() { answer(&mut st, line); }    // a command; after DATA: st.begin_data(max)
if let Some(d) = st.data() { keep(d); }                        // d.body (CRLF, unstuffed), d.size, d.over
```

1. `line()` gives the commands in their order, also when several come at once.
2. After DATA you answer 354 and call `begin_data(max)`.
3. `data()` gives the message once the line with the single dot has come. Doubled dots are undone. What exceeds
   `max` is counted but not kept.

`Reply::enh(550, "5.1.1", ..)` puts the enhanced status code (RFC 3463) before the text, and `status()` reads it
back. `plain_of`, `LOGIN_USER` and `LOGIN_PASS` serve AUTH.

#### POP3

| Item (RFC 1939) | What it does |
|---|---|
| `Command` | a command |
| `Response` | an answer: `ok`, `err`, or `with_body` for one with several lines, whose dots `to_bytes` doubles |
| `multi_line(&cmd)` | whether an answer has several lines: LIST and UIDL without an argument, RETR, TOP, CAPA |
| `Reader` | reads answers. Tell it for each command whether a body may follow. |

#### IMAP

`imap` has a subset of IMAP (RFC 9051 and 3501), mainly for a server:

| Item | What it does |
|---|---|
| `LineReader` | turns bytes in pieces into whole lines with their literals. At `Read::NeedLiteral` a server answers "+". |
| `Command::parse`, `Response::parse` | read a line |
| `tokens` | the values of a line, each an `Item`: atom, quoted, literal, list or NIL |
| `ok`, `no`, `bad`, `untagged`, `cont` | write a server's lines |
| `astring`, `quoted` | write strings |
| `SeqSet` | a set of message numbers |
| `parse_fetch` | what a client wants to fetch (`FetchItem`, `Section`) |
| `parse_search` | what it searches for (`SearchKey`) |
| `envelope`, `internal_date`, `header_of`, `text_of`, `header_fields` | build the answers |

#### The message itself

`imf` has the format of a mail (RFC 5322) with the MIME that a plain text needs. A `Draft` writes one:

```rust
let msg = imf::Draft { from, to, subject, date, id, text, ..Default::default() }.to_bytes(true);
let wire = smtp::stuff(&msg);                            // the bytes after 354
```

`Draft::to_bytes(eight_bit)` writes UTF-8 text as 7bit, 8bit or quoted-printable.

| `Message` | What it does |
|---|---|
| `Message::parse` | reads a mail with CRLF or LF, and joins folded header fields |
| `get`, `set`, `prepend` | the header fields |
| `subject()`, `from()`, `to()`, `date()` | the usual fields |
| `text()` | the readable text: quoted-printable, base64, the charset and the first text part of a multipart are undone |
| `to_bytes` | writes it, header fields folded at 78 columns |

| Helper | What it does |
|---|---|
| `Mailbox` | an address with a display name, quoted or as encoded words (RFC 2047) |
| `parse_list`, `addr_ok` | read a list of addresses, check one |
| `date`, `parse_date`, `message_id` | the fields of the same name |
| `qp_encode`, `qp_decode`, `b64_encode`, `b64_decode` | quoted-printable and base64 |
| `split_multipart` | the parts of a multipart |

### Read and write SNMP

SNMP reads values from network devices, such as the name of a router or the state of a port. Every value has a
number, its OID. `snmp` has the messages of SNMPv1 (RFC 1157) and SNMPv2c (RFC 1901, RFC 3416), `mib` translates
OIDs into names.

```rust
let oid = mib::lookup("sysName.0").unwrap_or_default();
let get = snmp::Message::new(snmp::Version::V2c, "public",
    snmp::Pdu::new(snmp::Kind::Get, 4660, vec![snmp::VarBind::null(oid)]));
let answer = snmp::Message::parse(&payload)?;               // Err(snmp::Bad) for what is no SNMP
let lines: Vec<String> =
    answer.varbinds().iter().map(|vb| mib::show(vb.oid.arcs(), &vb.value, false)).collect();
```

`Message::new(version, community, pdu)` makes a message, `to_bytes` writes it and `parse` reads one.

#### Requests and traps

| Item | What it is |
|---|---|
| `Pdu` | Get, GetNext, GetBulk, Set, Response, SNMPv2-Trap, Inform and Report |
| `Pdu::bulk` | a GetBulk with non-repeaters and max-repetitions |
| `TrapV1` | the trap of version 1 |
| `error_name` | the name of an error status |
| `v1_error` | the error status for version 1 (RFC 3584 4.4) |
| `trap_oid`, `generic_of` | convert between traps of version 1 and notification OIDs (RFC 3584 3.1) |
| `SYS_UPTIME_0`, `SNMP_TRAP_OID_0`, ... | the OIDs every notification carries |

#### Names for OIDs

`mib` has a small MIB (a list of known objects) built in, with syntax, access and the names of enumerations:

| MIB | Contents |
|---|---|
| SNMPv2-MIB | system, snmp, the notifications |
| IF-MIB | ifTable, ifXTable, linkDown, linkUp |
| IP-MIB | ipAddrTable |
| IP-FORWARD-MIB | ipCidrRouteTable |

| Function | What it does |
|---|---|
| `lookup` | reads "sysName.0", "IF-MIB::ifDescr.2" or dotted numbers |
| `name_of` | writes "SNMPv2-MIB::sysName.0" |
| `show` | writes a value as net-snmp does: "IF-MIB::ifOperStatus.3 = INTEGER: up(1)" |
| `children` | the objects below a node, for a tree of the MIB |

#### The encoding: BER

SNMP packs its values with BER (Basic Encoding Rules). `ber` has them as SNMP uses them (RFC 3417 8): only
definite lengths, the simple types and SEQUENCE.

```rust
let mut w = ber::Writer::new();
w.begin(ber::T_SEQUENCE); w.int(5); w.octets(b"public"); w.end();
```

| Item | What it does |
|---|---|
| `Reader` | reads with `seq`, `int`, `uint`, `octets`, `null`, `oid`, `value` |
| `Writer` | writes, always in the shortest form. `begin(tag)` and `end()` enclose a SEQUENCE. |
| `Oid` | an OID: `parse`, `starts_with`, `child`. It sorts in SNMP's lexicographic order. |
| `Value` | every type of SNMPv2-SMI, and the exceptions noSuchObject, noSuchInstance and endOfMibView |

What the reader refuses comes back as `ber::Bad`:

* an indefinite length, or bytes after the end
* an INTEGER without contents or beyond 64 bits, or a value outside the range of its type
* an OID that is not in its shortest form, has more than 128 arcs (parts), or an arc above 2^32 - 1

#### SNMPv3: with a password

Version 3 adds users, signatures and encryption (USM). `snmpv3` has the message of RFC 3412 around the same
PDUs:

```rust
let kul = snmpv3::localize(AuthProto::Sha1, &snmpv3::password_to_key(AuthProto::Sha1, b"maplesyrup"), &engine);
let mut bytes = message.to_bytes();         // msgAuthenticationParameters: zeros of tag_len()
snmpv3::sign(&mut bytes, AuthProto::Sha1, &kul);
```

| Item | What it does |
|---|---|
| `V3`, `Usm`, `ScopedPdu` | the message and its parts |
| `password_to_key`, `localize` | make the key of one device from a password (RFC 3414 A.2) |
| `sign`, `check` | sign and check, with HMAC-MD5-96, HMAC-SHA-96 or the SHA-2 tags of RFC 7860 |
| `encrypt`, `decrypt` | AES-128-CFB (RFC 3826) |
| `engine_id_mac` | an engine ID, the number of a device, from its MAC |
| `USM_STATS_*`, `report_pdu`, `report_name` | the counters in reports, which tell a client why a message was refused |

### Read and write WLAN key frames

When a device joins a WLAN with a password, it agrees on keys with the access point. This takes four messages,
the 4-way handshake. `eapol` has these frames (IEEE 802.1X-2004, IEEE 802.11-2020 12.7.2). Their ethertype is
`eth::ET_EAPOL`, 0x888E.

```rust
let m1 = eapol::Key {
    info: eapol::KDV_SHA1 | eapol::KI_PAIRWISE | eapol::KI_ACK,
    key_len: 16, replay: 1, nonce: anonce, ..Default::default()
};
let frame = EthHdr { dst: sta, src: bssid, ethertype: eth::ET_EAPOL }.frame(&m1.pdu(eapol::VERSION_2004));
let mut pdu = m2.pdu(1);                       // message 2 of the station: KI_MIC set
let mic = crypto::hmac_sha1(&kck, &eapol::mic_input(&pdu).unwrap_or_default());
eapol::set_mic(&mut pdu, mic[..16].try_into().unwrap_or(&[0; 16]));
```

Every message but the first carries a MIC, a checksum that only the owner of the key can compute. `eapol` does no cryptography
itself. You get the bytes the MIC covers from `mic_input`: the message with its MIC field zeroed. Compute the
MIC with HMAC-SHA1-128 or AES-CMAC from `crypto`, then put it in with `set_mic`.

| Item | What it does |
|---|---|
| `EapolView` | reads the header |
| `Key` | reads and writes the key message: `KI_*` bits with the descriptor version, replay counter, nonce, IV, RSC, MIC, key data |
| `message()` | which message of the handshake it is, 1 to 4. `None` for group key messages and requests. |
| `Rsne` | the RSN element of a home network: CCMP, one of PSK, PSK-SHA256 or SAE, and the bits for protected management frames |
| `kde_gtk`, `kde_igtk` | the group keys in message 3 |
| `kdes`, `elements` | read the key data |
| `pad_key_data` | pads it for the AES key wrap |

### Log in to a network with EAP

In company networks a device logs in with a user name before a switch or an access point lets it in (802.1X).
The login itself runs over EAP (RFC 3748). The crate `eapm` has the methods EAP-MD5 and EAP-PWD as state
machines, for both sides:

```rust
let mut peer = eapm::Peer::new("anna", "secret", eapm::Method::Pwd);
let mut server = eapm::Server::new("radius", &[eapm::Method::Pwd]);
let lookup = |user: &str| (user == "anna").then(|| String::from("secret"));
let mut request = eap::Packet::identity_request(1, "").to_bytes();
loop {
    let eapm::PeerOut::Send(response) = peer.on_packet(&request, &mut rnd) else { break };
    match server.on_packet(&response, &lookup, &mut rnd) {
        eapm::ServerOut::Send(next) => request = next,
        eapm::ServerOut::Success { eap, msk, .. } => {
            peer.on_packet(&eap, &mut rnd); // now peer.msk() == msk.as_ref()
            break;
        }
        _ => break,
    }
}
```

`Peer` and `Server` take a packet and give the next one. You carry the bytes, keep the timers and pass in random
numbers. So a run is the same byte for byte every time.

#### The parts

| Item | What it is |
|---|---|
| `eap::Packet` | a Request, Response, Success or Failure |
| `identity_request`, `identity_response`, `nak` | make such packets |
| `identity()`, `nak_types()` | read them |
| `Md5Data`, `md5_value` | the data of EAP-MD5. You lend the MD5 function. |
| `Pwd` | the data of EAP-PWD: `Id`, `Commit`, `Confirm` |
| `info` | one line about a packet |

On a cable EAP travels in EAPOL frames. `eapol` writes them with `start`, `logoff` and `eap_pdu`, and
`PAE_GROUP` is their address. `AKM_8021X` and `AKM_8021X_SHA256` stand for company networks in the RSN element.
Behind the switch EAP travels in [RADIUS](#read-and-write-radius).

The mathematics of EAP-PWD is in `crypto::eappwd`. It uses the group functions of `crypto::p256`: `y_for_x`,
`mul_point`, `add_points`, `neg_point`, `scalar_add`.

### Read and write RADIUS

A switch, an access point or a VPN asks a RADIUS server whether to let a user in. `radius` has the packets for
logins (RFC 2865) and accounting (RFC 2866).

```rust
let hidden = radius::hide_password(b"secret", key, &auth, crypto::md5_parts);
let mut p = radius::Packet::new(radius::ACCESS_REQUEST, id, auth);
p.push(radius::Attr::text(radius::A_USER_NAME, "admin"));
p.push(radius::Attr::bytes(radius::A_USER_PASSWORD, &hidden));
```

| Item | What it does |
|---|---|
| `RadiusView`, `Packet` | read and write a packet. A vendor's attributes stay bytes. |
| `A_*`, `attr_name`, `value_name` | attributes by number and name, and the names of their values |
| `hide_password`, `reveal_password` | hide the password in User-Password, and back (5.2) |
| `accounting_auth`, `response_auth` | the authenticators of requests and responses |

The Message-Authenticator of RFC 3579 is there too. `radius` computes no digests itself, you lend it
`crypto::md5_parts` and `crypto::hmac_md5`.

A RADIUS packet can also carry these:

| Function | What it carries |
|---|---|
| `Packet::push_eap`, `eap` | an EAP packet, in pieces of 253 bytes (RFC 3579 3.1) |
| `push_vlan`, `vlan` | the VLAN for the user (RFC 3580) |
| `push_msk`, `msk` | the key an EAP method made, hidden with `mppe_seal` and `mppe_open` (RFC 2548) |

### Read and write Telnet

Telnet mixes data with commands. Every command starts with the byte `IAC`. `telnet` separates them (RFC 854):

```rust
let mut r = telnet::Reader::new(true);
for item in r.push(&bytes) { /* Item::Data / Opt / Cmd / Sub */ }
```

| Item | What it does |
|---|---|
| `Reader` | turns bytes in pieces into `Item`s: data, a command, a negotiation or a subnegotiation |
| `parse` | the same for one buffer |
| `escape`, `to_nvt` | prepare data for sending |
| `OPT_*` | the options, such as `ECHO` and `SGA` |
| `Options` | negotiates options without endless loops (the Q method of RFC 1143). `received` gives the answer to send, `enable_us` and `enable_him` ask for a change. |

### Take web addresses apart

`uri` reads addresses as RFC 3986 does, and resolves relative links:

```rust
let base = Uri::parse("http://example.org/docs/guide.html");
let link = base.join("../images/logo.png");          // http://example.org/images/logo.png
```

| Function | What it does |
|---|---|
| `Uri::parse(s)` | takes any text: scheme, authority, path, query, fragment, with `host()` and `port()` |
| `base.join(r)` | resolves a relative address. The examples of RFC 3986 5.4 are tests. |
| `remove_dot_segments` | resolves `.` and `..` in a path |
| `u.encoded()` | escapes what a URI cannot hold |
| `percent_encode`, `percent_decode` | `%20` and the like |
| `form_encode`, `form_decode` | the data of an HTML form (`application/x-www-form-urlencoded`) |
| `http::mime_of(path)` | the Content-Type of a file by its name |

### Run SSH without sockets

`netpkt::ssh` is SSH version 2 without a network, for simulators and tests. For real machines take
[`netio::ssh::Client`](#run-commands-on-another-machine-with-ssh).

A `Core` is one side of a connection. This example connects a client with a server in the same program:

```rust
let mut client = ssh::Core::client(ssh::Config::default(), &seed_a);
let mut server = ssh::Core::server(ssh::Config::default(), vec![ssh::KeyPair::ed25519(&key)], &seed_b);
loop {
    server.push(&client.take_out());
    client.push(&server.take_out());
    for e in client.take_events() {
        match e {
            ssh::Event::HostKey { blob, .. } => client.host_key_verdict(ssh::fingerprint(&blob) == pinned),
            ssh::Event::AuthReady => client.auth_password("admin", "secret"),
            ssh::Event::AuthSuccess => { client.open_session(); }
            _ => {}
        }
    }
    // ... the server's events the same way, until both are quiet
}
```

| Function | What it does |
|---|---|
| `Core::client(cfg, &seed)`, `Core::server(cfg, keys, &seed)` | make one side. All random bytes come from the seed, so the same seed gives the same bytes. |
| `push` | takes what the connection brought |
| `take_out` | gives what to send |
| `take_events` | tells what happened |

#### Decisions you make

| Event or request | Your answer |
|---|---|
| `Event::HostKey` | `host_key_verdict`: is this the right machine? |
| `Event::AuthRequest` | `auth_accept`, `auth_reject` or `auth_pk_ok`, also later if another server must be asked first |
| the other side opens a channel | `accept_channel` |
| a request on a channel | `reply` |

#### Keys

| Item | What it does |
|---|---|
| `KeyPair` | makes keys from your random bytes, signs, and reads and writes OpenSSH's key files, encrypted or not |
| `fingerprint`, `parse_public`, `verify` | work with public keys |
| `crypto::rsa::PrivateKey` | generates RSA keys and signs with them |
| `dissect` | shows packets, for inspectors |

#### Supported algorithms and logins

| Purpose | What there is |
|---|---|
| Key exchange | mlkem768x25519-sha256, curve25519-sha256 |
| Keys | ssh-ed25519, ecdsa-sha2-nistp256 and nistp384, rsa-sha2-256 and rsa-sha2-512 |
| Encryption | chacha20-poly1305@openssh.com, aes128-gcm@openssh.com, aes256-gcm@openssh.com |
| Encryption with a MAC | aes128-ctr and aes256-ctr, each with hmac-sha2-256 or hmac-sha2-512 |
| Logins | none, password, publickey |
| Channels | sessions, with windows |

## 18. Updates

`lib/update` brings new versions of your app to its users. It downloads a signed update, puts it in place at the
next start and goes back to the old version when the new one does not work. [UPDATES.md](../../../docs/UPDATES.md) describes
every detail.

### Add updates to an app

First describe where updates come from and who may sign them:

```rust
fn update_config() -> update::Config {
    update::Config::new("Kritzel", rt::app_version!(), "https://example.org/kritzel/stable/update.json", UPDATE_KEYS)
}
```

| Argument | Meaning |
|---|---|
| id | your app's id |
| version | the running version. `rt::app_version!()` takes the `version=` of your `PACKAGE`. |
| address | where `update.json` lies |
| keys | the Ed25519 public keys of the publisher, as hex constants in the code |

Then call `startup` as the first thing in `ui::main!`:

```rust
ui::main!({
    if let update::Startup::RolledBack(v) = update::startup(&update_config()) {
        // version v did not start and was rolled back: tell the user
    }
    ui::launch(&DESC, App::default(), &style::STYLE)
});
```

Finally call `update::healthy(&cfg)` once your app works, for example after the first frame.

> **Warning:** Without the call of `healthy` every new version counts as failed, and the next start goes back to
> the old one.

This is what happens with an update:

1. The app downloads it.
2. The next `startup()` puts it in place and restarts into it.
3. The new version runs on trial until it calls `healthy()`.
4. A start that finds the trial still open restores the old files and restarts the old version. That one learns
   of it through `Startup::RolledBack`.

### Check and download in the background

`update::Updater::new(cfg)` does the work on a thread and wakes the interface with `UIC_WAKE`:

| Function | Meaning |
|---|---|
| `start_check()` | looks for a newer version |
| `start_download()` | downloads it |
| `status()` | how far it is, for a dialog or a status line |
| `cancel()` | stops |
| `apply()` | puts the update in place now and restarts the program |

The phase in `status()` tells what to show:

| Phase | Meaning |
|---|---|
| `Available` | there is a newer version |
| `Downloading` | the download runs, `done` and `total` give the progress |
| `Ready` | downloaded, waits for the next start |
| `Failed` | it failed, with the error |

### Publish an update

A channel is the folder on your server with `update.json` and the files. These tools write it:

| Tool | What it does |
|---|---|
| `tools/update_manifest.py` | writes the channel and signs it |
| `tools/package.py --update DIR` | does the same for each style while it packages the app |

Windows and Linux on ARM64 are targets of their own, `windows-aarch64` and `linux-aarch64`. `update::target()`
gives the target of the running program. This command adds their files to the channel that the x86-64 run wrote
for the same version:

```sh
tools/package.py APP --arch aarch64 --update DIR
```

One `update.json` then serves both processors, and each program takes its own entry. See [ARM64.md](../../../docs/ARM64.md).

### Permissions and safety

Everything is checked against the signature. An app with a `PERMISSIONS` file needs these rules:

| Rule | What for |
|---|---|
| `net.connect` | the downloads |
| `fs.write $EXE/**` | putting files into the program's folder, which must be writable |
| `fs.write $APPIMAGE/**` | the same for an AppImage |

Programs in folders of the system use `package` updates.

### How each kind of installation is updated

The same calls work for every kind of installation. `update::install(&cfg)` tells which one it is, as a
`plat::pkg::Packaged`.

| Installation | What an update does |
|---|---|
| AppImage | replaces the `.AppImage` file with the channel's `appimage` entry, with trial and rollback as above. In a folder the user cannot write you get `Error::ReadOnly`. |
| signed AppImage | the same, but takes only an update signed with the same key |
| Flatpak | checks and installs through the Flatpak portal (`Kind::Flatpak`). `apply()` starts the new version. |
| MSIX, Snap | the check answers `Check::Managed(..)`: App Installer, the Store or snapd updates it |
| macOS app bundle | takes the channel's `app` entry and replaces the whole `NAME.app` in one step. Before that, its signature is checked against the installed one. |

[UPDATES.md](../../../docs/UPDATES.md) has more in the sections "Packages" and "macOS app bundles".

## 19. Accessibility (screen readers)

People who cannot see the screen let a screen reader read the app to them and operate it with the
keyboard. JFLib supports the screen readers of every platform, and you do not have to switch anything on. The
built-in widgets report themselves. Your part is to name every control and to describe what you draw
yourself.

| You want to | Read |
|---|---|
| see how little a normal app needs | [A form that a screen reader can read](#a-form-that-a-screen-reader-can-read) |
| give controls a name, give a page headings | [Name every control](#name-every-control), [Add headings](#add-headings) |
| draw a widget yourself | [Make a widget of your own accessible](#make-a-widget-of-your-own-accessible) |
| describe content inside a canvas | [Describe content drawn in a canvas](#describe-content-drawn-in-a-canvas) |
| let the screen reader say something | [Announce something](#announce-something) |
| look up what a widget reports | [What the built-in widgets report](#what-the-built-in-widgets-report) |
| publish tables, trees, landmarks, live regions | [A web page's tree (rich records)](#a-web-pages-tree-rich-records) |
| test all of this | [Test accessibility with a script](#test-accessibility-with-a-script) |
| know what each platform does | [Differences between the platforms](#differences-between-the-platforms-3) |

### A form that a screen reader can read

```rust
ui.heading(2, TS_SUBTITLE, "Konto");                // a heading, not only large text
ui.text(TS_BODY, "Name");                           // names the text box below it
ui.textbox(ID_NAME, None, &mut self.name, 200);
if ui.button(ID_SAVE, "Speichern") & EV_ACT != 0 {  // a click, Space, or the screen reader
    self.save();
    ui.announce("Gespeichert", LIVE_POLITE);        // the screen reader says it
}
```

1. `heading` draws a text like `text` does. A screen reader also knows it as a heading and can jump to it.
2. The text directly before the text box becomes the name of the text box.
3. The button is named by its label. A press by the screen reader arrives as the same `EV_ACT` as a click.
4. `announce` tells the user what happened, because they do not see the result.

**How it works:** every widget leaves a *record* in each frame. A record is a small note with the kind of the
widget, its label, its state and its rectangle. The test command `dump` prints the same records
([chapter 12](#12-testing-always-verify)). From the records JFLib builds the *accessibility tree*, and the
screen reader reads that tree.

### Name every control

A control without a name is announced only as "button" or "edit". This is where the names come from:

| Control | Its name |
|---|---|
| button, link, menu item, tab, list row | its label |
| check box, radio button, switch | its label |
| button with only an icon | its tooltip label |
| text box, slider, drop-down, progress bar, list | the text or heading directly before it |
| drawing | the label of its `K_CANVAS` record, see [Name the canvas](#name-the-canvas) |

"Directly before" means that the text comes right before the control in the code. It also has to stand at the
right place:

* to the left of the control in the same row, or
* directly above it with the same left edge.

### Add headings

Many people move through a window from heading to heading. Use `heading` instead of `text` for the title of a
section:

```rust
ui.heading(2, TS_SUBTITLE, "Konto");
```

| Argument | Meaning |
|---|---|
| level | 1 is the top level, 9 the lowest |
| style | the text style, as for `ui.text` |
| text | the title |

If a widget of your own draws the title, give it a `K_HEADING` record with the level as its value. The
document views `markdown_view` and `html_view` report their headings in the same way.

The keys H and 1 to 6 jump between headings in the browse modes of NVDA, JAWS and Orca. Narrator and TalkBack have
a heading navigation of their own. [Headings on each platform](#headings-on-each-platform) has the details.

### Make a widget of your own accessible

A widget that you draw yourself needs one more line: a record after `behave` or `hit_rect`.

```rust
let r = ui.place(ui.dp(120), ui.dp(28));
let ev = ui.hit_rect(ID_GRID, r[0], r[1], r[2], r[3], HB_FOCUS);
if ev & EV_ACT != 0 {
    self.grid = !self.grid; // a click, Space, or a screen reader's "toggle"
}
// ... draw it ...
let rec = ui.sem(K_CHECKBOX, ID_GRID, Some("Raster"), self.grid as i32);
if self.grid {
    rec.state |= SS_CHECKED;
}
```

#### The arguments of `ui.sem`

| Argument | Meaning |
|---|---|
| kind | what it is, a constant `K_*` such as `K_CHECKBOX` |
| id | the same id that you gave `behave` or `hit_rect` |
| label | its name, as `Some("...")` |
| value | a number, such as the position of a slider, the level of a heading, or 0 and 1 |

The function returns the record, and you can add to it. Records without an area, such as hidden probe records, are left
out of the tree.

#### Set the state

Some states do not follow from the kind. Set them in the returned record:

| State | Meaning |
|---|---|
| `SS_CHECKED` | switched on |
| `SS_SELECTED` | selected, a row or a tab |
| `SS_OPEN` | open, a menu or a tree node |

#### Accept a new value or text

A screen reader can set a slider or a text box directly. The built-in widgets handle this themselves. In a widget of
your own you ask for the new content:

| Your widget | What to do |
|---|---|
| like a slider | set `rec.min` and `rec.max` in the record, and apply `ui.a11y_value(id)` when it returns a value |
| like a text box | apply `ui.a11y_text(id)` when it returns a text |

#### Why the id matters

With the id of `behave`, a screen reader's click arrives as `EV_ACT`. A record with another id gets a pointer click
in its middle instead. A scroll view brings it into view first. When something else lies at that place,
there is no click at all.

### Describe content drawn in a canvas

An app may draw a whole page or a diagram into one canvas. For a screen reader this is one empty area.
`ui.sem_rect` adds a record for every part that matters, such as a link, a heading, an image or a shape.

```rust
let inp = ui.canvas(ID_PAGE, Some(d), 0, self.ver).clone();
for l in self.page.visible_links() {                     // rectangles relative to the page
    let r = [inp.rect[0] + l.x, inp.rect[1] + l.y, l.w, l.h];
    ui.sem_rect(K_LINK, 0, r, Some(&l.text), 0);
}
```

| Argument | Meaning |
|---|---|
| `kind` | what it is, see the table below |
| `id` | the widget id, 0 for none |
| `rect` | x, y, width and height in pixels of the window, like `last_rect` |
| `label` | the name or text |
| `value` | a number, for a heading its level |

Call it after the canvas, in every frame, for everything that is visible. The record has no hit box of its own and
does not change `last_rect`.

| Kind | Use it for |
|---|---|
| `K_LINK` | a link |
| `K_HEADING` | a heading, the value is its level |
| `K_IMAGE` | an image |
| `K_TEXT` | a text |
| `K_BUTTON` | a button |
| `K_LIST`, `K_LISTITEM` | a list and its rows |

A test script finds such a record by its label. A click on it, from a script with `click "Label"` or from a screen
reader, is a press in its middle. So it reaches the canvas like any other click.

Tables, landmarks and trees have kinds of their own, and a record can say much more than kind, label and
value. That is the topic of [A web page's tree](#a-web-pages-tree-rich-records).

#### Name the canvas

The canvas itself has a record of the kind `K_CANVAS`, which has no name at first. Set one right before the canvas:

```rust
ui.canvas_label("Webseite");
let inp = ui.canvas(ID_PAGE, Some(d), 0, self.ver).clone();
```

A screen reader then says the name, and a script finds the canvas as `canvas:"Webseite"`.

### Announce something

Some things only show on the screen: "saved", "3 results", "connection lost". `ui.announce` has the screen
reader say them.

```rust
ui.announce("Gespeichert", LIVE_POLITE);
```

| Politeness | When it is said |
|---|---|
| `LIVE_POLITE` | when the person is idle |
| `LIVE_ASSERTIVE` | at once, for errors and warnings |

The text goes out together with this frame's tree. While no screen reader listens, nothing is said or kept. At
most 16 texts per frame are taken.

| System | How it is done |
|---|---|
| Windows | UI Automation's notification event, Windows 10 1709 and later |
| Linux | AT-SPI2's `Announcement`, Orca 45 and later |
| Browser | the live region of the shadow tree |
| Android | `announceForAccessibility` |
| macOS, iOS | announcements are not passed on yet |

### What the built-in widgets report

Look up here what a screen reader can say about a widget and what it can do with it. The role each platform gives
the widget is listed in [Roles on Linux and Windows](#roles-on-linux-and-windows) and
[Roles in the browser and on Android](#roles-in-the-browser-and-on-android).

| Widget | Name | State and value | What a screen reader can do |
|---|---|---|---|
| `text` | the text | | |
| `heading`, the headings of a document view | the text | its level | |
| `button`, `tool_button`, `toggle_button`, `cmd_button` | the label | pressed, when it is checked | click |
| `icon_button` | its tooltip label | pressed, when it is checked | click |
| `checkbox` | the label | checked, or mixed with the value 2 | toggle |
| `radio` | the label | checked (selected) | select |
| `switch` | the label | checked | toggle |
| `slider`, `track_slider`, `slider_f`, `prop_slider` | the property label, else the text before it | value, smallest and largest value | set the value |
| `progress` | the text before it | value and largest value | |
| `textbox`, `number_box` | the text before it | the text, the caret with its rectangle, the selection | set the text, the caret and the selection |
| `combobox` | the text before it | the choice, open or not | open, close |
| `tabs`, segmented strips | the tab labels | selected | select |
| `list_begin` to `list_item` | the row labels | selected | select |
| `menubar`, menus, popups | the labels | open, checked | click, expand |
| `dialog_begin` | the title | | |
| `link` | the label | | click |
| colour swatch | `#RRGGBB` | | click |
| box with a title, such as a notification or info bar | the title | | |

#### Rectangle, focus and disabled widgets

* Every node of the tree has its rectangle.
* A disabled widget (`ST_DISABLED`, `disabled_push`) says that it is disabled and takes no actions.
* Nothing behind a modal dialog can be acted on.
* The focus is that of the focused widget. A focused list or tab strip passes it on to its selected row or tab.

#### What a screen reader learns by itself

Changes go out as events, so the screen reader can speak without being asked:

* a new focus,
* checked, selected, open or enabled has changed,
* a new name, for example a label whose text changes,
* a new value or text,
* nodes that appear or disappear.

#### What an action does

| Action of the screen reader | Effect in the app |
|---|---|
| click, toggle, select, open | like Space on the focused widget: `EV_ACT` from `behave` |
| a new slider value | goes through the widget like typed input: `EV_ACT`, for the value sliders also `EV_COMMIT` |
| a new text | goes through the widget like typed input: `EV_ACT` and `EV_COMMIT` |

### A web page's tree (rich records)

A browser engine has an accessibility tree of its own, with tables, landmarks, trees, live regions, descriptions,
form states and content out of view. The same is true for any large content that an app draws itself. This section
shows how to hand such a tree to the screen reader.

The app `apps/a11ytest` is a complete example. Its `src/page.rs` shows landmarks, a table with headers, a tree, a
form, live regions, a meter, a spin button, a scroll bar, and an article and a figure out of view.

#### Publish the tree

Publish each node with `ui.sem_rect`, [as in a canvas](#describe-content-drawn-in-a-canvas). Say the rest with
*setters* on the returned record. Each setter returns the record again, so you can chain them.

```rust
let page = ID_PAGE as u64; // the canvas's widget id: the page's top nodes hang under it
for n in tree.nodes.iter().filter(|n| ui.a11y_active() || !n.offscreen) {
    let r = [view[0] + n.rect.x, view[1] + n.rect.y, n.rect.width, n.rect.height];
    let rec = ui.sem_rect(kind_of(n.role), 0, r, Some(n.label()), value_of(n));
    rec.id64(n.id.get()).parent(n.parent.map_or(page, |p| p.get()));
    if !n.description.is_empty() { rec.desc(&n.description); }
    if let Some(c) = n.cell { rec.cell(c.row, c.column).span(c.row_span, c.column_span); }
    if let Some((pos, size)) = n.set { rec.set_pos(pos, size); }
    if n.offscreen { rec.states(AS_OFFSCREEN); }
    if n.states.contains(AxStates::REQUIRED) { rec.states(AS_REQUIRED); }
    // ... name (a text box's), url, level, live, range, value_text, text_sel
}
```

Then carry out what the screen reader asks for:

```rust
while let Some(q) = ui.a11y_request_take() {     // a screen reader acts on a node
    engine.act(AxNodeId::from_raw(q.id), action_of(q.action));
}
```

1. The loop goes over the nodes of the engine. Nodes out of view are only needed
   [while someone listens](#publish-only-while-someone-listens).
2. `id64` gives the record the engine's own id, and `parent` says where it hangs in the tree.
3. The other setters add what the engine knows about the node.
4. The second loop hands the [requests](#answer-requests) back to the engine.

#### Choose the kind

These kinds come in addition to the basic ones, such as `K_LINK`, `K_HEADING`, `K_TEXTBOX` and `K_LIST`.

**Tables and trees**

| Kind | Meaning | Setters and states that belong to it |
|---|---|---|
| `K_TABLE` | a table or grid | `.grid(rows, cols)` |
| `K_ROW` | a row | `.set_pos` |
| `K_CELL` | a cell | `.cell(row, col)`, `.span` |
| `K_COLHEADER` | the header of a column | `.cell(row, col)` |
| `K_ROWHEADER` | the header of a row | `.cell(row, col)` |
| `K_TREE` | a tree | |
| `K_TREEITEM` | an entry of a tree | `.level(n)`, `AS_COLLAPSED` when closed, `SS_OPEN` when open |

**Parts of a page**

| Kind | Meaning |
|---|---|
| `K_LANDMARK` | a landmark, a main area of the page to jump to. The value says which one. |
| `K_ARTICLE` | an article |
| `K_FIGURE` | a figure |
| `K_RADIOGROUP` | a group of radio buttons |
| `K_TOOLBAR` | a tool bar |
| `K_TOOLTIP` | a tooltip, the label is its text |
| `K_SEPARATOR` | a separator |

The value of a landmark, with the ARIA name that the browser and the test scripts use:

| Value | ARIA name | Area |
|---|---|---|
| `LM_BANNER` | `banner` | the head of the page |
| `LM_MAIN` | `main` | the main content |
| `LM_NAVIGATION` | `navigation` | the navigation |
| `LM_COMPLEMENTARY` | `complementary` | an addition to the main content |
| `LM_CONTENTINFO` | `contentinfo` | the foot of the page |
| `LM_SEARCH` | `search` | the search |
| `LM_FORM` | `form` | a form |
| `LM_REGION` | `region` | another area with a name |

**Values and live regions**

| Kind | Meaning |
|---|---|
| `K_METER` | a meter, a value between a smallest and a largest one |
| `K_SPIN` | a spin button |
| `K_SCROLLBAR` | a scroll bar |
| `K_ALERT` | a [live region](#live-regions) that is spoken at once |
| `K_STATUS` | a status line, spoken when the person is idle |
| `K_LOG` | a log, spoken when the person is idle |

**What has no kind of its own**, because the platforms do not tell it apart either:

| You have | Use |
|---|---|
| a grid | `K_TABLE` whose rows or cells have `AS_SELECTABLE`, and `AS_MULTISELECT` for several |
| a tree grid | a table |
| a search box | a text box |
| a timer, a marquee | a status |
| a group, a row group | `K_BOX` with a label. Without a label it is left out and passes its children on to its parent. |

Scripts select the kinds by name, for example `table:"Preise"` or `cell:"12,50 €"` (`kind_name`). Where a platform
has no name for a kind, JFLib gives it one in the UI language (`plat::a11y::SUB_TEXTS`, `sub_name`).

#### Say more with setters

The setters belong to `Sem`, the record. Their data (`SemAx`) only takes memory in records that use them. A text
may have up to 4 KB per field.

**Identity and texts**

| Setter | What it says |
|---|---|
| `id64(id)` | its own id, below 2^62. The node keeps it, parents name it, and its requests come back to the app. |
| `parent(id)` | the record it hangs under, see [Say where a record belongs](#say-where-a-record-belongs) |
| `name("Suche")` | the name, when the label is something else. The label of a text box or drop-down is its text. |
| `desc("..")` | a description |
| `url("https://..")` | the address of a link |

**Place and size**

| Setter | What it says |
|---|---|
| `set_pos(pos, size)` | its place in a set, counted from 1, and the size of the set |
| `level(n)` | its level, 1 is the top |
| `cell(row, col)` | the place of a cell, counted from 0 |
| `span(rows, cols)` | how many rows and columns the cell covers |
| `grid(rows, cols)` | the size of a table. Without it the cells are counted. |

**Value and state**

| Setter | What it says |
|---|---|
| `value_text("Montag")` | the value as a text |
| `range(v, min, max, step)` | a value with fractions, its limits and the step of a screen reader |
| `states(AS_*)` | one or more of the states below |
| `live(LIVE_*)` | how a live region speaks. `LIVE_OFF`: not at all. |
| `text_sel(anchor, caret)` | the selection in a field of the page, in characters |

**The states**

| State | Meaning |
|---|---|
| `AS_REQUIRED` | must be filled in |
| `AS_INVALID` | its content is not valid |
| `AS_READONLY` | a text box that cannot be changed |
| `AS_MULTILINE` | a text box with several lines |
| `AS_PASSWORD` | a password field |
| `AS_BUSY` | its content is being changed |
| `AS_HASPOPUP` | opens a menu, a list or a dialog |
| `AS_COLLAPSED` | can be expanded and is closed |
| `AS_VISITED` | a link that was visited |
| `AS_MODAL` | a modal dialog |
| `AS_SELECTABLE` | can be selected |
| `AS_MULTISELECT` | allows several selected items |
| `AS_FOCUSABLE` | takes the keyboard focus, though its kind normally does not |
| `AS_CLICKABLE` | a click does something, though its kind does not say so |
| `AS_OFFSCREEN` | lies outside the visible area |

#### Say where a record belongs

Without `parent` a record hangs by its rectangle: under the smallest container around its centre. For positioned
and overlapping web content this is often wrong. With `parent` the tree follows the engine's, whatever the
rectangles say.

The id is looked up among the records of the same frame and window. First the `id64` counts, then the widget id.

| Case | What happens |
|---|---|
| the parent is not published | a left-out record with an `id64` passes its children on to its own parent |
| the id is unknown, or the parents form a loop | the record hangs by its rectangle |

#### Content out of view

Screen readers can read a page from top to bottom without scrolling. So the page may also publish what is scrolled
away. Give these records `AS_OFFSCREEN` and the rectangle where the content lies, outside the canvas.

* The browse modes reach them: Narrator's scan mode, the virtual buffers of NVDA and JAWS, and Orca.
* The pointer does not reach them, and neither does `GetAccessibleAtPoint`.
* UI Automation reports `IsOffscreen`. In AT-SPI2 the state "showing" is missing.

They cost as much as any other record. A frame can hold 65 536 records (`SEMS_MAX`).

#### Publish only while someone listens

JFLib builds the tree only while a client listens, that is a screen reader or another program that reads it. Records
that only a screen reader needs are best published only then as well.

| Name | Meaning |
|---|---|
| `ui.a11y_active()` | true while a client listens. It turns true with a frame of its own. |
| `UIC_A11Y` | the command the app gets when this changes, also while it is idle. Argument 1: a client came, 0: it left. |

A page that does not move costs only its records. When the records, windows and carets of a frame equal those of the
tree published last, nothing is published. JFLib compares a key of the inputs for this and does not build the tree.

On Windows a client does not say when it leaves. So `a11y_active` turns false 10 s after the last question of a UI
Automation client. It stays true while one of these listens for events:

* a screen reader that says it runs (`SPI_GETSCREENREADER`), such as Narrator, NVDA or JAWS,
* the Magnifier.

Another client that only listens does not count. On Windows 11 the host of the touch keyboard, TextInputHost, always
does that.

#### Answer requests

What a screen reader does to a record with an `id64` comes back to the app, not to a widget. The second loop in
[Publish the tree](#publish-the-tree) takes these requests. `ui.a11y_request_take()` returns the oldest
`A11yRequest`, or `None`. Call it in every frame until it returns `None`, because at most 64 requests wait.

| Field | Meaning |
|---|---|
| `win` | the id of the window, 0 is the main window |
| `id` | the record's `id64` |
| `action` | what to do, an `A11yAction` |

These are the actions:

| `A11yAction` | What the screen reader wants |
|---|---|
| `Focus` | give it the keyboard focus |
| `Click` | its main action: press, follow, toggle, select, open |
| `ScrollIntoView` | scroll it into view |
| `Expand` | open it |
| `Collapse` | close it |
| `Increment` | one step up |
| `Decrement` | one step down |
| `SetValue(f64)` | a new number |
| `SetText(String)` | a new text |
| `SelectText(anchor, caret)` | a selection in a text box, in characters |
| `Select` | select it alone |
| `AddToSelection` | add it to the selection |
| `RemoveFromSelection` | take it out of the selection |

A disabled record, or one behind a modal dialog, only gets `ScrollIntoView`. Records without an `id64` keep the
way through the widgets: `EV_ACT`, `a11y_value` and `a11y_text`.

For the tests of your own app you can build a request with `A11yRequest::new(win, id, action)`.

#### Live regions

A live region is a part of the page whose changes are spoken by themselves, such as a status line. A record becomes
one through its kind or through `.live(..)`:

| Record | How it speaks |
|---|---|
| `K_ALERT` | assertive, at once |
| `K_STATUS`, `K_LOG` | polite, when the person is idle |
| any other with `.live(LIVE_POLITE)` or `.live(LIVE_ASSERTIVE)` | as the argument says |

It speaks when a name, text or value inside it changes, or when a node in it comes or goes. It stays silent in two
cases: while it is `AS_BUSY`, and a polite region says nothing about its first content.

| System | How it is done |
|---|---|
| Windows | `LiveRegionChanged` |
| Linux | an `Announcement` with the text |
| Browser | the browser's own `aria-live` |
| Android | `setLiveRegion`. A change inside the region is reported on the region. |

> **Tip:** A web engine may already tell you what to announce. Pass its texts to `ui.announce` and give its region
> records `.live(LIVE_OFF)`, so that nothing is said twice.

### Test accessibility with a script

The script command `a11y` looks at the tree and acts on it as a screen reader does. It runs without a window, like
every command of [chapter 12](#12-testing-always-verify), and `TARGET` names a widget in the same way. The code is
[`ui/a11y_auto.rs`](../../../lib/ui/a11y_auto.rs).

```uis
# from apps/a11ytest/tests/a11y.uis
a11y expect table:"Preise" role table
a11y expect table:"Preise" grid 3 2
a11y expect link:"Start" url "https://example.org/"

# as a screen reader opens it
a11y expand treeitem:"Dokumente"
expect treeitem:"Briefe" exists
a11y expect treeitem:"Briefe" parent treeitem:"Dokumente"

click "Ansage"

# what ui.announce said
a11y expect announced "Gespeichert"
```

| Command | What it does |
|---|---|
| [`a11y ACTION TARGET`](#a11y-action-target-act-like-a-screen-reader) | acts like a screen reader |
| [`a11y expect TARGET`](#a11y-expect-target-check-a-node) | checks a node of the tree |
| [`a11y expect announced`](#a11y-expect-announced-check-an-announcement) | checks what was announced |
| [`a11y dump`](#a11y-dump-print-the-tree) | prints the tree |

#### `a11y ACTION TARGET`: act like a screen reader

```syntax
a11y ACTION TARGET
a11y value TARGET N
a11y text TARGET "TEXT"
a11y selecttext TARGET ANCHOR CARET
```

Sends the request of a screen reader for this widget. For a record with an `id64` it reaches the app through
`ui.a11y_request_take`.

| Action | What it asks for |
|---|---|
| `click` | the main action: press, toggle, follow a link |
| `focus` | the keyboard focus |
| `scroll` | scroll it into view |
| `expand` | open it |
| `collapse` | close it |
| `increment` | one step up |
| `decrement` | one step down |
| `select` | select it alone |
| `add` | add it to the selection |
| `remove` | take it out of the selection |
| `value` | set the value to the whole number `N` |
| `text` | replace the text by `TEXT` |
| `selecttext` | select from the character `ANCHOR` to the character `CARET`. Equal numbers only move the caret. |

```uis
a11y click link:"Hilfe"
a11y value spin:"Menge" 7
a11y select row:"Birne 0,90 €"
a11y add row:"Apfel 1,20 €"
```

#### `a11y expect TARGET`: check a node

```syntax
a11y expect TARGET CONDITION
```

**Texts and kind**

| Condition | It holds when |
|---|---|
| `role ROLE` | the node has this role: an ARIA name such as `table`, `cell`, `banner`, `treeitem`, or a basic role such as `label`, `button`, `listitem` |
| `name "TEXT"` | this is its name |
| `text "TEXT"` | this is its text, of a text box for example |
| `desc "TEXT"` | this is its description |
| `url "TEXT"` | this is the address of the link |

**Place in the tree and in a table**

| Condition | It holds when |
|---|---|
| `level N` | this is its level |
| `set POS SIZE` | it is at this place of a set of this size |
| `cell ROW COL [RSPAN CSPAN]` | the cell lies here, counted from 0. The last two are the rows and columns it covers. |
| `grid ROWS COLS` | the table has this size |
| `parent TARGET2` | it hangs under this widget |
| `top` | it has no parent |
| `children N` | it has N children |
| `missing` | the widget has a record, but the tree has no node for it |

**States and actions**

| Condition | It holds when |
|---|---|
| `is STATE` | the node has this state |
| `not STATE` | it does not have it |
| `can ACTION` | a screen reader can do this with it |
| `cannot ACTION` | a screen reader cannot do this |
| `live polite`, `live assertive`, `live off` | this is how it speaks as a live region |

| For | Possible names |
|---|---|
| `STATE`, general | `focused`, `focusable`, `disabled`, `selected`, `selectable`, `multiselect`, `offscreen`, `modal`, `busy` |
| `STATE`, buttons and links | `checked`, `mixed`, `pressed`, `expanded`, `collapsed`, `haspopup`, `visited` |
| `STATE`, text boxes | `multiline`, `protected` (a password), `readonly`, `required`, `invalid` |
| `ACTION` | `click`, `focus`, `value`, `text`, `expand`, `step`, `scroll`, `select` |

```uis
a11y expect cell:"1,20 €" cell 1 1
a11y expect treeitem:"Dokumente" level 1
a11y expect treeitem:"Dokumente" can expand
a11y expect article:"Neuigkeiten" is offscreen
a11y expect status:"Bereit" live polite
a11y expect image:"Balkendiagramm" desc "Drei Balken, der letzte am höchsten"
```

The ordinary `expect TARGET STATE` helps as well. It knows `unfocused`, `unselected` and `closed` as the opposites
of `focused`, `selected` and `open`.

#### `a11y expect announced`: check an announcement

```syntax
a11y expect announced "TEXT"
a11y expect announced none
```

Compares the last text that `ui.announce` said since the last check of this kind. `none` wants that nothing was said.
Runs without a window keep these texts for the script.

#### `a11y dump`: print the tree

```syntax
a11y dump [FILE]
```

Prints the tree, or writes it to `FILE`. Every node is one line, indented by its depth. A line is built like
this, and it leaves out what the node does not have:

```text
ROLE/SUBROLE "NAME" text="..." desc="..." url="..." STATES level=N set=POS/SIZE cell=ROW,COL live=polite #KEY
```

| Part of the line | Meaning |
|---|---|
| `ROLE/SUBROLE` | the basic role and the exact one, for example `group/table` |
| `NAME` | the name |
| `text=`, `desc=`, `url=` | text, description, address |
| `value=`, `range=`, `valuetext=` | value, limits and spoken value of a slider, meter or progress bar |
| `STATES` | the states, by the names above |
| `level=`, `set=`, `cell=`, `live=` | level, place in a set, place in a table, live region |
| `KEY` | the node's key, in hex |

#### Read the tree in Rust

`ui.a11y_tree()` returns the tree as the platforms get it. It works without a window too, for example in a test with
`ui::Runtime`.

### Differences between the platforms

You need this section only when you want to know how something is done, or when a screen reader behaves in an
unexpected way.

#### How the tree reaches the screen reader

The first frame of a window starts the bridge to the platform. The tree is built only while a client listens.
Runs without a window have no bridge.

| System | Interface | Screen readers | When it starts to work |
|---|---|---|---|
| Linux | AT-SPI2 | Orca | when assistive technology is enabled (`org.a11y.Status`). Only then does it connect to the accessibility bus. |
| Windows | UI Automation | Narrator, NVDA | with the first question (`WM_GETOBJECT`) |
| macOS | `NSAccessibility` | VoiceOver | with the first question an assistive technology asks a window |
| iOS | `UIAccessibility` | VoiceOver | with the switches of VoiceOver and Switch Control, or a question to its view |
| Android | `AccessibilityNodeProvider` | TalkBack | with the system's accessibility switch |
| Browser | an ARIA shadow tree in the DOM | NVDA, JAWS, VoiceOver with the browser | always, because a page cannot tell |

#### Switch it on or off

| Setting | Effect |
|---|---|
| `jfgui_A11Y=1` | Linux: connects even if assistive technology is not enabled |
| `jfgui_A11Y=0` | off |
| `NO_AT_BRIDGE=1` | off |
| `?a11y=0` in the page address | browser: leaves out the shadow tree |

#### Roles on Linux and Windows

| Element | AT-SPI2 | UI Automation |
|---|---|---|
| text | label | Text |
| heading | heading | Text with `HeadingLevel` |
| button, colour swatch | push button | Button |
| check box | check box | CheckBox |
| radio button | radio button | RadioButton |
| switch | toggle button | Button with Toggle |
| slider | slider | Slider |
| progress bar | progress bar | ProgressBar |
| text box | entry | Edit |
| drop-down | combo box | ComboBox |
| tab strip, tab | page tab list, page tab | Tab, TabItem |
| list, row | list box, list item | List, ListItem |
| menus | menu bar, menu, menu item | the same |
| dialog | dialog | Pane |
| link | link | Hyperlink |
| box with a title | panel | Group |

#### Roles in the browser and on Android

| Element | Browser (ARIA role or element) | Android (class) |
|---|---|---|
| text | text | `TextView` |
| button | `button`, with `aria-pressed` when it can be switched | `Button`, `ToggleButton` |
| check box | `checkbox` (`aria-checked`, also mixed) | `CheckBox` |
| radio button | `radio` (`aria-checked`) | `RadioButton` |
| switch | `switch` (`aria-checked`) | `Switch` |
| slider | `<input type=range>` | `SeekBar` with range info |
| progress bar | `progressbar` (`aria-valuenow`) | `ProgressBar` with range info |
| text box | `<input>` or `<textarea>` with the text and the selection, a password as `type=password` | `EditText` with text, selection, several lines, password. The name is the hint. |
| list, row | `listbox`, `option` (`aria-selected`) | `ListView`, `TextView` (selected) |
| menu bar, menu, entry | `menubar`, `menu`, `menuitem` (`aria-haspopup`, `aria-expanded`) | `Button`, `ListView`, `TextView` |
| tab strip, tab | `tablist`, `tab` | `TabWidget`, `TextView` (selected) |
| drop-down | `combobox` with the choice and `aria-expanded`, its open list as `aria-controls` | `Spinner` |
| image, drawing | `img` | `ImageView` |
| dialog, window | `dialog` (`aria-modal`), the main window is a `region` | `ViewGroup` with its pane title |

#### Headings on each platform

| System | What a heading is |
|---|---|
| Windows | a Text element with `HeadingLevel1` to `HeadingLevel9`, the AriaRole `heading` and the AriaProperties `level=N`. A new level raises the property change. |
| Linux | the role `heading` with the object attribute `level:N` (`GetAttributes`). A new level raises `object:attributes-changed`. |
| Browser | `role="heading"` with `aria-level` |
| Android from API 28 | `setHeading(true)`. Android has no heading level. |
| Android API 26, 27 | the heading flag of a `CollectionItemInfo`, which `isHeading()` and TalkBack read there |

In the tree itself a heading has the role `Role::Heading`, and `Node::level()` returns its level.

#### The kinds of rich records on each platform

"Other" is what the bridges show that do not know the kind. This is the case for macOS and iOS, until the VoiceOver
bridge maps the kinds, and for the class on Android.

| Kind | UI Automation | AT-SPI2 | Browser | Other |
|---|---|---|---|---|
| `K_TABLE` | Table with Grid, Table, Selection | table with Table | `table` (`aria-rowcount`, `aria-colcount`) | group |
| `K_ROW` | DataItem | table row | `row` | group |
| `K_CELL` | DataItem with GridItem, TableItem | table cell with TableCell | `cell` (`aria-rowindex`, `aria-colindex`, spans) | label |
| `K_COLHEADER` | HeaderItem with GridItem, TableItem | column header with TableCell | `columnheader` | label |
| `K_ROWHEADER` | HeaderItem with GridItem, TableItem | row header with TableCell | `rowheader` | label |
| `K_LANDMARK` | Group with a LandmarkType | landmark, or form, with the attribute `xml-roles` | its ARIA name | group |
| `K_TREE` | Tree | tree | `tree` | list |
| `K_TREEITEM` | TreeItem with ExpandCollapse, SelectionItem | tree item with the attribute `level` | `treeitem` (`aria-level`, `aria-expanded`) | list item |
| `K_RADIOGROUP` | Group ("radio group") | panel, `xml-roles` radiogroup | `radiogroup` | group |
| `K_TOOLBAR` | ToolBar | tool bar | `toolbar` | group |
| `K_TOOLTIP` | ToolTip | tool tip | `tooltip` | label |
| `K_SEPARATOR` | Separator | separator | `separator` | group |
| `K_ALERT` | Text or Group ("alert") with LiveSetting, SystemAlert when it appears | notification, attribute `live` | `alert` (`aria-live`) | label |
| `K_STATUS` | StatusBar with LiveSetting | status bar, attribute `live` | `status` (`aria-live`) | label |
| `K_LOG` | Text or Group ("log") with LiveSetting | log, attribute `live` | `log` (`aria-live`) | label |
| `K_METER` | ProgressBar ("meter") | level bar with Value | `meter` | progress bar |
| `K_SPIN` | Spinner with RangeValue | spin button with Value | `<input type=number>` | slider |
| `K_SCROLLBAR` | ScrollBar with RangeValue | scroll bar with Value | `scrollbar` | slider |
| `K_ARTICLE` | Group ("article") | article | `article` | group |
| `K_FIGURE` | Group ("figure") | panel, `xml-roles` figure | `figure` | group |

The LandmarkType of UI Automation is Main, Navigation, Search or Form. The other areas are Custom with a
LocalizedLandmarkType.

#### The setters on each platform

`parent` has no property of its own, it shapes the tree. The others become:

| Setter | UI Automation | AT-SPI2 | Browser |
|---|---|---|---|
| `id64` | AutomationId | object path | `data-key` |
| `name` | Name | Name | `aria-label` |
| `desc` | FullDescription, HelpText | Description | `aria-description` |
| `url` | Value | Hyperlink | none |
| `value_text` | none | Value | `aria-valuetext` |
| `range` | RangeValue | Value | `aria-valuenow` |
| `states` | IsRequiredForForm, IsDataValidForForm, AriaProperties and others | the states | `aria-required` and others |
| `set_pos` | PositionInSet, SizeOfSet | `posinset`, `setsize` | `aria-posinset`, `aria-setsize` |
| `level` | Level | `level` | `aria-level` |
| `cell`, `span`, `grid` | Grid, GridItem, Table, TableItem | Table, TableCell | `aria-rowindex` and others |
| `live` | LiveSetting | `live` | `aria-live` |
| `text_sel` | the text patterns | the selection of Text | the selection of the field |

#### Where the requests come from

| System | What a client calls |
|---|---|
| Windows | SetFocus, Invoke, Toggle, ScrollItem, ExpandCollapse, Value, RangeValue, the text patterns, and SelectionItem with Select, AddToSelection and RemoveFromSelection |
| Linux, actions | GrabFocus, the actions click, expand, collapse, increment and decrement, Component.ScrollTo |
| Linux, content | Value, EditableText, the caret and the selection of Text, Selection on the container |
| Browser | the DOM's click and focus, the input of a range or number field, text and selection edits. A node out of view is scrolled in first. |

#### Screen magnifiers

A screen magnifier follows the focus and the text caret. The built-in text boxes report their caret. A text widget of
your own calls `ime_pos` with the rectangle of its caret, as it does for the input method.

The node of a focused text box then carries the caret offset, the selection and the rectangle of the caret. In Rust you
read it with `Node::caret_rect` and `char_rect(k)`. The rectangle is exact at the caret and estimated elsewhere.

**Windows**

* A hidden system caret sits in the window with the keyboard. Magnifier and ZoomText read it through
  `GetGUIThreadInfo` and the caret's location events.
* The Text and Text2 patterns serve the text, its ranges, `GetCaretRange` and the selection. NVDA, Narrator and
  Magnifier use them.
* A moved caret raises `TextSelectionChanged`.

**Linux**, for Orca and GNOME's zoom

* `CaretOffset` and `GetCharacterExtents` tell where the caret is, in screen coordinates.
* `object:text-caret-moved` reports a moved caret, also when a text box gets the focus.
* `SetCaretOffset` and `SetSelection` move the caret.

#### VoiceOver on the Mac

VoiceOver reads the tree in the app's own process. The code is in `lib/plat/apple_mac_a11y.rs`. Every node is an
accessibility element of its own, and it stays the same as long as its widget does. The window's view is no element
itself, so the nodes hang directly on the window.

| Element | On the Mac |
|---|---|
| switch | a check box with the subrole `AXSwitch` |
| tab | a radio button with `AXTabButton` |
| heading | `AXHeading` with its level as value |
| password box | `AXSecureTextField` |
| dialog window | `AXDialog` |
| app menu in the macOS menu bar | a real `NSMenu`, which VoiceOver reads without the tree |

* **Names** are title, description or value, as in AppKit's own controls.
* **Attributes** are values, the focus and frames.
* **Actions** are press, increment and decrement, and setting a value, the focus or a selection. A step is 5 % of a
  slider's range, as on Android.
* **Text boxes** answer for characters, lines, the insertion point, the selection and the rectangle of a range. So
  VoiceOver reads by character and word and follows the caret.
* **Notifications** report the focus, values, titles, the selection of a list, the layout, and popup menus that open
  or close.

#### VoiceOver on the iPhone

The code is in `apple_ios_a11y.rs`. The nodes are the elements of the host's view.

| Element | On the iPhone |
|---|---|
| list, dialog, menu, box with a title | a container |
| tab strip | a container, a tab bar |
| everything else | an element with its traits: header, button, selected, adjustable, not enabled |
| switch | the trait toggle button, from iOS 17 |

| Gesture | Effect |
|---|---|
| double tap | clicks |
| swipe up or down on a slider | sets it |
| VoiceOver's Escape gesture | presses Escape |

Each gesture runs a frame at once, so that VoiceOver reads the new state.

Text boxes and the view are `UITextInput`. VoiceOver reads and moves in the text. The keyboard sees the text around the
caret and composes into the preedit, the text that is not finished yet.

#### The browser

The browser and Android keep a copy of the tree. After every frame the library sends only the differences
(`plat::a11y::wire`): new and changed nodes, the order when nodes came or went, and the events. In the browser they go
from the WASM worker to the page.

The page (`web/a11y.js`) lays one transparent element per node over the canvas, at the node's rectangle. These elements
take no pointer events. They have `opacity: 0` and are still in the browser's accessibility tree.

* The DOM focus follows the app's focus as soon as the keyboard (Tab, arrows) or a screen reader drives it.
* A pointer on the canvas gives the keyboard back to the hidden text area that serves typing and the input method.
* Keys, typed text, the input method and paste reach the app the same way from either of them.
* A screen reader's click, a focus it moves, a range input it sets, a text it replaces and a selection it moves become
  the actions described above.

#### Android

The differences go to the Java host after the frame. `android/GalleryAccessibility.java` serves virtual views with
their bounds on the screen. TalkBack can use them like this:

* move its accessibility focus and explore by touch (hover),
* click and focus,
* set the progress of a slider or scroll it,
* set a text and a selection.

The app sends the events that TalkBack speaks: focus, text changed, selection changed, changes of state and value, and a
dialog that appears.

**Rich records on Android**

| Record | How Android shows it |
|---|---|
| table | a collection, its cells and headers with their place, for TalkBack's table navigation |
| tree | a hierarchical collection that expands and collapses |
| place in a set, address of a link, invalid field | as such |
| description | the hint text |
| landmark, tool bar, article, other kinds without a class | a group |

The further actions are show on screen, expand, collapse, increment, decrement and select. The hosts of the browser and of
Android read these records in the rich update format (`a11y_wire::VERSION2`, `jfgui_a11y(2)`).

### Tests of the library itself

You need these only when you work on JFLib.

| Test | What it checks |
|---|---|
| `plattest --test a11y` | the mapping, the actions, the caret and the update format of browser and Android, without a window |
| `plattest --test a11y-rich` | rich records: kinds, fields, parents, out of view, requests, live changes, the rich update format |
| `plattest --test uia` | Windows: the UI Automation providers through IUIAutomation |
| `plattest --test uia-rich` | Windows: the rich records through IUIAutomation |
| `plattest --test caret` | Windows: the caret alone, system caret and TextPattern2. Opens a window for a few seconds. |
| `plattest --test a11y-mac` | macOS: the elements as AppKit serves them to VoiceOver, in a real window |
| `plattest --test a11y-ios` | iOS: the elements and `UITextInput` under UIKit in the simulator |
| `plattest --test a11y-show` | shows the demo, for a check by hand with a screen reader |
| `tools/platshared/atspi_bus.py` | Linux: the AT-SPI2 bridge in WSL, with a fake bus |

They also check a heading and its level, such as the demo's `heading(2, ..)` or the section titles of the gallery.

#### Start the tests

```sh
# macOS and the iOS simulator
python3 tools/apple.py gui build/mac/plattest --test a11y-mac
tools/apple.py simapp build/ios-sim/plattest --test a11y-ios

# Linux (WSL): --real uses at-spi2-core through libatspi, --rich reads the page of rich records
python3 tools/platshared/atspi_bus.py --real
python3 tools/platshared/atspi_bus.py --rich

# the browser: the shadow tree in Chromium
python build_rs.py app a11ytest --target web
node apps/a11ytest/tests/a11y_web.mjs build
node apps/androidGallery/tests/a11y_web.mjs build

# Android: the provider of the debug APK
adb shell am instrument -w -r org.jflib.gallery/.GalleryA11yInstrumentation
```

* With and without `--real` the test of the AT-SPI2 bridge follows the caret.
* The browser test of the androidGallery reads Chromium's own accessibility tree through the DevTools protocol. It
  checks clicks, values, Tab, typing and selections. Playwright comes from `tools/tests/playwright.mjs`.
* `GalleryA11yInstrumentation` checks the Android provider through UiAutomation, the client side that TalkBack uses.

## 20. Secrets (passwords, tokens, keys)

Passwords, tokens and keys do not belong into a settings file. `plat::secret` puts them into the operating system's own
secret store. You need this chapter when your app offers "remember my password" or keeps a login token.
[SECRETS.md](../../../docs/SECRETS.md) has every detail.

### Save, read and delete a password

Add `secrets` to the app's `PERMISSIONS`. Then:

```rust
use plat::secret::{secret_available, secret_delete, secret_get, secret_set};

if secret_available() && self.remember {
    if let Err(e) = secret_set("imap.example.org", &self.user, self.password.as_bytes()) {
        self.error = Some(format!("Das Passwort wurde nicht gespeichert ({e})."));
    }
}
let saved: Option<Vec<u8>> = secret_get("imap.example.org", &self.user);
```

The value stays until you delete it, also after the app has ended. Do that when the user signs out:

```rust
if let Err(e) = secret_delete("imap.example.org", &self.user) {
    self.error = Some(format!("Das Passwort ist noch gespeichert ({e})."));
}
```

| Function | What it does |
|---|---|
| `secret_available()` | says whether there is a store. Offer "remember" only then. |
| `secret_set(service, account, value)` | stores a value or replaces it |
| `secret_get(service, account)` | reads a value. `None` for a missing entry and also after an error. |
| `secret_get_checked(service, account)` | reads a value and tells a missing entry from an error |
| `secret_delete(service, account)` | removes a value |

An entry belongs to the app (`vfs::app_id()`), a service and an account. Pass `""` as the account when there is one value
per service. Values are bytes, up to 64 KiB.

### When a call fails or waits

| Case | What happens |
|---|---|
| There is no store | Typical for WSL, a minimal Linux or a page without a secure context. Every call fails with `SecretError::Unavailable`. Nothing is ever written to a plain file instead. |
| The keyring is locked | The user is asked to unlock it. The call waits for the answer, at most five minutes. |
| The user dismisses that dialog | `SecretError::Dismissed` |

> **Tip:** Call the functions from a `plat::Job` when the window must keep drawing meanwhile.

### What the store protects against

It protects against other users and against stolen disks. It does not protect against malware that runs as the user:
other programs of the same user can read the store too.

In the browser it protects against other origins and against readers of the profile's storage. It does not protect
against the page itself, because every script of the page's origin can use the key.

### Differences between the platforms

| System | Store |
|---|---|
| Windows | the Credential Manager |
| Linux | the Secret Service: gnome-keyring, KWallet or KeePassXC |
| macOS, iOS | the keychain |
| Android | the Android Keystore |
| Browser | IndexedDB. The web host encrypts the values with a WebCrypto key that cannot be exported. |

### Test it

| Command | What it tests |
|---|---|
| `plattest --test secret` | the real store. It removes its entries again. |
| `tools/platshared/secret_bus.py` | a fake Secret Service in WSL |

## 21. Desktop integration: keeping awake, autostart, taskbar, file types, recent files, monitors, global shortcuts, the screen

A good desktop app works together with the system around it. It shows progress on its taskbar button, opens
its own file types and fills the list of recent files. Each section of this chapter covers one task and can be
read on its own.

| You want to | Read |
|---|---|
| keep the computer from going to sleep | [Keep the computer awake](#keep-the-computer-awake) |
| start the app when the user logs in | [Start the app at login](#start-the-app-at-login) |
| show progress, a number or tasks on the taskbar | [Use the taskbar button](#use-the-taskbar-button) |
| know how Windows tells apps apart | [The app's identity on Windows](#the-apps-identity-on-windows-appusermodelid) |
| open files and links with your app | [Register file types and URL schemes](#register-file-types-and-url-schemes) |
| make your app the default web browser | [Offer the app as the default web browser](#offer-the-app-as-the-default-web-browser) |
| list recently opened files | [Remember recent files](#remember-recent-files) |
| know the monitors and their size | [List the monitors](#list-the-monitors) |
| react to a key while another app is active | [Register a global shortcut](#register-a-global-shortcut) |
| pick a colour from the screen | [Pick a colour from anywhere on the screen](#pick-a-colour-from-anywhere-on-the-screen) |
| take a picture of the screen | [Take a picture of the screen](#take-a-picture-of-the-screen) |
| hand something to another app | [Open the share sheet](#open-the-share-sheet) |
| get a picture from a scanner | [Get a picture from a scanner](#get-a-picture-from-a-scanner) |
| test all of this | [Test the desktop integration](#test-the-desktop-integration) |

Some functions need a line in the app's `PERMISSIONS` file, see [PERMISSIONS.md](../../../docs/PERMISSIONS.md).

### Keep the computer awake

A download, a backup or a presentation should not stop because the computer goes to sleep. `plat::inhibit`
asks the system to stay awake:

```rust
// in the app: busy: Option<plat::Inhibit>
self.busy = plat::inhibit("Export läuft", plat::INHIBIT_SUSPEND); // None: not possible here
// ... when the export is done:
self.busy = None;
```

The request lasts as long as you keep the returned guard. When you drop it, the system may sleep again.

| Argument | Meaning |
|---|---|
| `reason` | a short text for the system's own list (`powercfg /requests`, the desktop's inhibitors) |
| `what` | what has to stay on, see the next table |

| Value of `what` | Effect | Use it for |
|---|---|---|
| `INHIBIT_SUSPEND` | the system keeps running, the screen may turn off | downloads, backups, long exports |
| `INHIBIT_IDLE` | the screen stays on too, and the session stays active | presentations, videos |

`plat::inhibited()` returns the bits that the live guards hold.

#### Notice when the system sleeps or shuts down

The opposite direction arrives as commands. [Chapter 3](#3-the-model-immediate-mode) describes them in full.

| Command | When |
|---|---|
| `UIC_SUSPEND` with 1 | the system goes to sleep |
| `UIC_SUSPEND` with 2 | the browser hid the tab, or Android stopped the activity |
| `UIC_SUSPEND` with 0 | the system woke up, or the app is visible again |
| `UIC_SESSION_END` | logout or shutdown |
| `UIC_ACTIVE` with 0 and 1 | on Android: `onPause` and `onResume` |

#### Staying awake: differences between the platforms

| System | How it is done |
|---|---|
| Windows | a power request |
| Linux | the Inhibit portal, also in Flatpak. Without it `org.freedesktop.ScreenSaver` and `PowerManagement`. |
| Browser | `INHIBIT_IDLE` takes the Screen Wake Lock. The browser drops it while the tab is hidden, and the page takes it again when it is visible. |
| Android, `INHIBIT_IDLE` | `FLAG_KEEP_SCREEN_ON` on the activity's window. It implies `INHIBIT_SUSPEND`. |
| Android, `INHIBIT_SUSPEND` | a partial WakeLock: the CPU keeps running with the screen off |
| macOS | IOKit power assertions |
| iOS | `INHIBIT_IDLE` turns the automatic lock off while the app is in front. `INHIBIT_SUSPEND` alone returns `None`. |

* Some Linux desktops can only keep the session from becoming idle. There `INHIBIT_SUSPEND` returns `None`, and
  `INHIBIT_IDLE` still works.
* The browser can only keep the screen on. `INHIBIT_SUSPEND` alone returns `None`, and so does a browser without the
  Wake Lock API.
* On Android the manifest needs `android.permission.WAKE_LOCK`. Drop the guard when `UIC_SUSPEND` with 2 says that the app
  is in the background and you do not need it there.

### Start the app at login

A chat program or a tray tool often starts together with the user's session. Offer a switch in your settings
and call:

```rust
plat::autostart_set(true, &["--tray"])?;    // start this program with --tray at login
plat::autostart_set(false, &[])?;           // remove the entry again
```

The system then starts the program that is running now, with these arguments. Two functions read the state:

| Function | What it returns |
|---|---|
| `autostart_get()` | whether the app starts at login. On Windows the Task Manager's switch counts too. |
| `autostart_entry()` | the command that the entry starts |

The app needs `autostart` in its `PERMISSIONS`, otherwise you get `AutostartError::Denied`.
`AutostartError::Dismissed` means that the user refused or did not answer in time.

> **Note:** The entry points at the executable that set it. After the program moved, for example a portable copy or
> an update into another folder, compare `autostart_entry()` and set it again.

#### Autostart: differences between the platforms

| System | Where the entry is |
|---|---|
| Windows | `HKCU\...\Run\<app id>` |
| Windows, MSIX package | the package's StartupTask |
| Linux | `~/.config/autostart/<desktop id>.desktop` |
| Flatpak | the Background portal, which asks the user |
| macOS | `~/Library/LaunchAgents/<app id>.plist` |
| Browser, Android, iOS | nowhere: `AutostartError::Unavailable` |

**Flatpak:** the call waits for the user's answer, up to two minutes. Call it from a `plat::Job` there.

**MSIX:** `tools/package.py` declares the task when `PERMISSIONS` allows `autostart`. `autostart_set` switches it
through WinRT (`StartupTask.RequestEnableAsync`). A task that the user switched off in Settings -> Apps -> Startup
stays off, and you get `Dismissed`. The task starts the program without arguments.

### Use the taskbar button

The app's button in the taskbar or dock can show progress, a number and a list of tasks:

```rust
ui.taskbar_progress(TaskbarProgress::Normal(done as f32 / total as f32));
ui.taskbar_progress(TaskbarProgress::Paused(0.4)); // Error(..), Indeterminate, None
ui.taskbar_badge(self.unread);                     // 0 removes the badge
ui.taskbar_tasks(&[JumpTask {
    title: String::from("Neues Dokument"),
    args: vec![String::from("--new")],
    desc: String::from("Startet mit einem leeren Dokument"),
}]);
```

Call these functions from the UI thread, in `frame` or `command`. What you set before the window is shown
appears together with its button. Each function returns `false` where the system cannot show it. Runs without a window
only print what they would show (`taskbar: ...`).

#### Show progress

| Value | Meaning | Look on Windows |
|---|---|---|
| `Normal(f)` | running, `f` from 0.0 to 1.0 is done | green |
| `Paused(f)` | paused at `f` | yellow |
| `Error(f)` | failed at `f` | red |
| `Indeterminate` | busy, the end is not known | a moving bar |
| `None` | no bar | nothing |

#### Show a number

`ui.taskbar_badge(n)` shows how many messages are unread, for example. On Windows it is a red dot with the number
over the icon.

#### Offer tasks in the jump list

The jump list is the menu that Windows opens with a right click on the button. Each `JumpTask` starts the program
with its arguments:

| Field | Meaning |
|---|---|
| `title` | the text of the entry |
| `args` | the arguments for the program |
| `desc` | the tooltip |

With `AF_SINGLE_INSTANCE` the arguments reach the app that is already running, as `UIC_OPEN`. Read them with
`ui.open_take()`.

#### The taskbar on Linux and macOS

On Linux:

* Progress and number go to the dock through the Unity launcher API. KDE Plasma, Ubuntu's dock, Dash to Dock and
  Plank understand it.
* The app's `.desktop` file must be installed under the app's id. `jfgui_DESKTOP_ID` overrides that id.
* `Paused`, `Error` and `Indeterminate` have no look of their own.
* There is no jump list at run time, so `taskbar_tasks` returns `false`.

On macOS the Dock tile shows the number and the progress: blue, yellow when paused, red on error, grey when
indeterminate. The tasks are in the Dock menu. A chosen task reaches the running app as `UIC_OPEN`, without a second
start. The browser and Android show nothing.

### The app's identity on Windows (AppUserModelID)

Windows sorts taskbar buttons, jump lists, recent files and notifications by a name, the AppUserModelID. A
program without one gets an id that Windows derives from its path. The same program in another folder is then
another app for Windows.

You do not have to do anything for a proper id. An app with a `PACKAGE` file runs under its `app_id`, such as
`org.jflib.X` or `org.jfreund.X` ([PACKAGING.md](../../../docs/PACKAGING.md)), as soon as it is installed or registered. The
macro `ui::main!` sets it before the first window.

#### When the app gets its own id

| How the program came to the computer | Id |
|---|---|
| installed by the setup | `app_id`. The file `install.ini` beside the program names it (`app_id=`). |
| registered with `--register` or `plat::assoc::assoc_register` | `app_id`, from the next start on. The record `config://assoc.list` names this program. |
| a build started from `build/` | derived by Windows |
| an app without `PACKAGE` | derived by Windows |
| an MSIX package | the package's id |

For tests, `jfgui_AUMID=ID` sets an id and `jfgui_AUMID=off` sets none. `plat::taskbar::app_user_model_id()` returns
the explicit id of the process.

#### What carries the id

| Part | How it gets the id |
|---|---|
| the process | `plat::assoc::app_id_boot` calls `SetCurrentProcessExplicitAppUserModelID` |
| the setup's desktop and start menu shortcuts | `System.AppUserModel.ID`, written by `plat::inst::shell_link_id` |
| file types (ProgIDs) of the setup and of `--register` | the value `AppUserModelID` |
| shortcuts that the user pinned from an earlier version | the setup adds the id in the folder `User Pinned` (`plat::inst::pins_set_app_id`) |
| the jump list, `plat::recent_*`, `IApplicationDestinations` | `SetAppID` |
| files of `plat::recent_add` | `SHARD_APPIDINFO` |

Those older shortcuts only name the program as their target. With the id they keep matching the button of the running
program.

### Register file types and URL schemes

When your app has its own file type, a double click on such a file should open the app. The setup, the `.deb`,
MSIX and Flatpak register the `filetypes=` and `schemes=` of `apps/NAME/PACKAGE` for you
([PACKAGING.md](../../../docs/PACKAGING.md)). A developer build or a portable copy has no setup, so it registers itself.

#### Register from the command line

Every app built with `ui::main!` understands these options:

```sh
PaintCraft.exe --register            # "Open with", own types and schemes for this program
PaintCraft.exe --register-replace    # also take defaults that belong to other programs
PaintCraft.exe --unregister          # remove exactly that again
```

The program prints what it did and ends. A Windows GUI program prints on the console it was started from.

| Exit code | Meaning |
|---|---|
| `0` | done |
| `1` | failed |
| `2` | not possible here, or nothing declared |

#### Register from the settings page

The app can do the same itself:

```rust
let pkg = plat::assoc::package();                       // PACKAGE, built in by build_rs.py
let asks = plat::assoc::assoc_conflicts(&pkg)?;         // defaults of other programs
let done = plat::assoc::assoc_register(&pkg, &mut |c| self.user_said_yes(&c.what, &c.holder))?;
// done.kept: the defaults that stayed; plat::assoc::assoc_unregister()? undoes it
```

| Function | What it does |
|---|---|
| `assoc_conflicts(pkg)` | lists the defaults of other programs that would be replaced, and writes nothing |
| `assoc_register(pkg, take)` | registers the program. `take` is asked for each of these defaults and answers yes or no. |
| `assoc_unregister()` | undoes the registration |

You need no line in `PERMISSIONS` for this. Only what `PACKAGE` declares is written, in the user's own part of the
system. In an MSIX package or a Flatpak the package declares the types, and you get `AssocError::Unavailable`.

#### When another program already owns the type

A default is only replaced when `take` says yes, or with `--register-replace`. These count as a default of
another program:

* an extension's default ProgID (the name of a file type in the Windows registry)
* a key of the same name with another command
* an entry in `mimeapps.list`
* another `.desktop` file with the type

What the user picked in Windows' own dialog (`UserChoice`) is never touched. On Linux another program's `.desktop` file
of the same name stops the registration with `AssocError::Declined`, unless it may be moved aside.

#### Undo a registration

Everything added and replaced is recorded in `config://assoc.list`.

* `--unregister` removes a value only while it still holds what was written.
* It puts back what was replaced: another program's keys, files and `mimeapps.list` lines, byte for byte.
* Registering again undoes the old registration first. This helps when a build moved to another folder.

#### Open the file that arrives

Linux file managers hand files over as `file://` URIs when the command contains `%U`. `Request::paths()` from
`ui.open_take()` turns local ones into paths, and so does the `fs.user` grant of the command line. An app that reads
`plat::args()` itself calls `plat::assoc::file_uri_path(arg)`.

#### What is written where

| System | Entry | Place |
|---|---|---|
| Windows | file type | ProgID `<app>.<ext>` and `.<ext>\OpenWithProgids` below `HKCU\Software\Classes` |
| Windows | a type marked `own` | also the extension's default |
| Windows | URL scheme | the scheme's key |
| Linux | program | `~/.local/share/applications/<app_id>.desktop` |
| Linux | a type marked `own` | `~/.local/share/mime/packages/<app_id>.xml` |
| Linux | defaults of own types and schemes | `~/.config/mimeapps.list` |

The Windows keys are the same that the setup writes. Afterwards Explorer is told about them (`SHChangeNotify`).

On Linux the `.desktop` file has `Exec=... %U` with schemes, else `%F`, and the types in `MimeType=`. The defaults are
written directly, without `xdg-mime`. Two tools refresh the caches when they are installed:

| Tool | When it runs |
|---|---|
| `update-mime-database` | always. Without it the own types are known after the next update of the MIME database. |
| `update-desktop-database` | when the folder has a `mimeinfo.cache` |

### Offer the app as the default web browser

An app that shows web pages can become the user's web browser. Declare it in `PACKAGE` with `browser=1` and
`schemes=http https`, together with its file types ([PACKAGING.md](../../../docs/PACKAGING.md), "Web browsers"). The setup, the
packages and `--register` then register the app as a browser.

Whether it becomes the default is the user's choice. Offer that on your settings page:

```rust
// the app keeps the answer: browser: Option<BrowserStatus> (None: ask again)
// the settings page
let status = *self.browser.get_or_insert_with(|| ui.default_browser()); // plat::default_browser_status()
match status {
    BrowserStatus::Default => ui.text(TS_BODY, "Narsil ist der Standardbrowser."),
    _ => {
        if ui.button(ID_DEFAULT, "Als Standardbrowser festlegen") & EV_ACT != 0 {
            match ui.default_browser_request() {      // plat::default_browser_request()
                Ok(()) => self.browser = None,        // Linux sets it at once: ask again
                Err(e) => self.note = format!("{e}"), // NotRegistered: --register first
            }
        }
    }
}
// in command(): back from the system's settings (Windows and macOS ask the user there)
UIC_ACTIVE if arg != 0 => self.browser = None,       // ask again in the next frame
```

1. `ui.default_browser()` tells whether the app is the default. It reads the registry or the `mimeapps.list` files, so
   keep the answer instead of asking in every frame.
2. `ui.default_browser_request()` lets the user change it. Call it only from the user's click.
3. The user decides in the system's settings, outside your app. Ask again when the app is active again
   (`UIC_ACTIVE` with 1).

| Status | Meaning |
|---|---|
| `BrowserStatus::Default` | web addresses open with this app |
| `BrowserStatus::NotDefault` | they open with another program |
| `BrowserStatus::Unknown` | the system does not say |

| Error | Meaning |
|---|---|
| `AssocError::NotRegistered` | the program is not registered as a browser, such as a build from `build/` without `--register`. Call `plat::assoc::assoc_register` first. |
| `AssocError::Unavailable` | not possible on this system |

#### Default browser: differences between the platforms

| System | What the request does | Where the status comes from |
|---|---|---|
| Windows | opens Settings at the app's page of the default apps. Since Windows 10 no program can take the default itself. | the user's choice of http and https |
| Linux | sets the default at once, as `xdg-settings set default-web-browser` does | the defaults in `mimeapps.list`. `Unknown` when none is set. |
| macOS | asks Launch Services, and macOS asks the user ("Do you want to change your default web browser?") | Launch Services |
| Flatpak, MSIX, browser, Android, iOS | returns `AssocError::Unavailable` | always `Unknown` |

On Linux the app's installed `.desktop` file becomes the user's default of `x-scheme-handler/http`,
`x-scheme-handler/https` and `text/html` in `mimeapps.list`. KDE's `BrowserApplication` is set too.

#### The question at the end of the Windows setup

The Windows setup of a browser asks once itself. Its last page has the option "Als Standardbrowser festlegen", in
English `Make <App> my default browser`. The setup speaks nine languages. The option is checked, as in Firefox's
setup, and the last button opens the same Settings page ([PACKAGING.md](../../../docs/PACKAGING.md)).

The Linux and macOS packages have no such pages. There only the app offers it.

#### Test the default browser

A run without a window never asks the system.

| Call | What it does in such a run |
|---|---|
| `ui.default_browser()` | answers what the script says, at first `NotDefault` |
| `ui.default_browser_request()` | prints `ui_default_browser_request` |
| `plat::default_browser_*` | the real calls. On Windows `jfgui_OPEN_DRYRUN=1` prints the Settings page instead of opening it. |

A script sets the answer with one of these lines. The command also sends the round trip through the system's
settings (`UIC_ACTIVE`).

```uis
system browser default
system browser other
system browser unknown
```

### Remember recent files

Most apps have a menu with the files that were open last. JFLib keeps this list for you and tells the system
about the files too. Call `ui.recent_add(path)` after you opened or saved a file.

| Function | What it does |
|---|---|
| `ui.recent_add(path)` | puts the file at the top of the app's list and into the system's list |
| `ui.recent_files()` | returns the app's list, newest first |
| `ui.recent_open(path)` | checks whether an entry can be opened |
| `ui.recent_remove(path)` | removes one entry |
| `ui.recent_clear()` | removes all entries |

The app's list is in `config://recent.list` and holds at most `ui::RECENT_KEEP` files, which is 20.

#### Open a recent file

Before you read an entry, ask with `ui.recent_open(path)`. Call it from the user's click or key:

```rust
// the menu row of a recent file
match ui.recent_open(&path) {
    RecentOpen::Ready => self.open(ui, &path),               // read it now
    RecentOpen::Asking => self.note = String::from("…"),     // the browser asks; UIC_RECENT follows
    RecentOpen::Missing => {                                 // gone or out of reach
        self.note = format!("{} ist nicht mehr da", plat::display_name(&path));
        ui.recent_remove(&path);
    }
}
// in command(): UIC_RECENT => if let Some(p) = ui.recent_reopened() { if arg == 1 { self.open(ui, &p) } }
```

| Answer | Meaning |
|---|---|
| `Ready` | you can read the file now |
| `Asking` | the browser asks the user for permission. `UIC_RECENT` follows, and `ui.recent_reopened()` names the file. |
| `Missing` | the file is gone or out of reach |

#### Which files are accepted

`plat::recent_add` only takes files that the app may read under its `PERMISSIONS`. Otherwise you see
`PERMDENY fs.read`.

Runs without a window (`--script`, `--shot`, agents) leave the system's list, the grants and `config://recent.list`
alone. One variable changes where the system's list is:

| Variable | Effect |
|---|---|
| `jfgui_RECENT=/path/x.xbel` | redirects the system's list to a file, on every system |
| `jfgui_RECENT=off` | switches it off |

#### Recent files on Windows

`SHAddToRecentDocs` puts the file into several places:

* Explorer's recent files: Home or Quick access, and the Recent folder
* the recommendations of the start menu
* the category "Recent" of the app's jump list, when Windows counts the app as a handler of the type.
  `ui.taskbar_tasks` keeps that category.

With an [id of its own](#the-apps-identity-on-windows-appusermodelid) the item is given to that id
(`SHARD_APPIDINFO`). `plat::recent_list(max)` reads the jump list back (`IApplicationDocumentLists`).

> **Note:** Show the app's own list in your menu. Whether the jump list shows a file is Windows' decision.

This was tested on Windows 11 25H2 (26200) with `plattest --test recent-win`. Windows creates the jump list of the
id, and its `AutomaticDestinations` file appears, but the list stays empty. The file does land in Explorer's own
lists. The list stayed empty in all of these cases:

* with the derived id and with the explicit one
* with the type registered for the program: its ProgID with `AppUserModelID`, as the default of the extension
* with a start menu shortcut that carries the id
* with COM kept on the thread

Windows documents the registered type as the condition. The setup and `--register` do that, with the id in the
ProgID.

#### Recent files on Linux

The file becomes a bookmark in `~/.local/share/recently-used.xbel`, in the format of GTK and KDE. It holds the MIME
type and the app's entry with its command and a count. The file is changed under a lock and written atomically, and
other programs' bookmarks stay as they are.

A Flatpak reaches the host's list only with the line `recent` in `PERMISSIONS`. The package then gets
`--filesystem=xdg-data/recently-used.xbel` ([PERMISSIONS.md](../../../docs/PERMISSIONS.md)). That file lists the recent files of
every program. Without the line the list stays in the sandbox's own data folder.

#### Recent files on macOS

The file goes into the app's recent documents (`NSDocumentController`). The Dock's menu of the app shows them.

#### Recent files in the browser

The app's list lives in the storage of the page's origin and survives a reload. This is also true for a list that was
emptied.

| Browser | What happens after a reload |
|---|---|
| Chromium, still allowed | a file from the system's picker (`/handles/ID/NAME`) is read in at the start: `Ready` |
| Chromium, not allowed any more | `recent_open` asks for the permission: `Asking`, then `UIC_RECENT` |
| Firefox, Safari | only the list is kept. A file opens when the app kept it in the storage itself (`plat::web::persist`), else `Missing`. |

#### Recent files on Android

The list is a file in the app's internal storage and survives restarts. The documents from the picker stay
reachable, because their grants are lasting.

Android keeps at most 128 or 512 grants. So the grant of a single document is given up when its entry leaves the
list. That happens when newer files push it out, or with `recent_remove` and `recent_clear`. The grant of a folder
stays.

### List the monitors

`ui.monitors()` tells you which monitors there are, how large they are and how they are scaled. You need it to
place a window or to choose a monitor for a presentation. `plat::monitors()` is the same without the UI.

```rust
for m in ui.monitors() {
    let hz = m.refresh_mhz as f32 / 1000.0;
    plat::log_info("app", &format!("{} {}x{} at {},{}, {} dpi, {hz} Hz", m.name, m.rect[2], m.rect[3], m.rect[0], m.rect[1], m.dpi));
}
```

The primary monitor comes first.

| Field | Meaning |
|---|---|
| `name` | the system's name |
| `rect` | position and size: x, y, width, height |
| `work` | the part without taskbars and panels, in the same form |
| `dpi` | the scale: 96 is 100 % |
| `refresh_mhz` | the refresh rate: 60000 is 60 Hz, 0 is unknown |
| `primary` | whether it is the primary monitor |
| `id` | a number that stays the same while the monitor is connected |

`plat::screen::monitor_at(x, y)` finds the monitor of a point, else it returns the primary one.

#### Notice a change

A monitor is plugged in, the resolution or the scale changes, or the taskbar moves. In all these cases the app gets
`UIC_SETTINGS` with `plat::SET_MONITORS` in `arg`. Read the list again then.

#### Units of the positions

| System | Unit |
|---|---|
| Windows | physical pixels. The process is DPI aware per monitor. |
| X11, Android | physical pixels |
| Wayland | the compositor's logical units (xdg-output). `dpi` comes from the physical and the logical width, so fractional scales show. |
| Browser | CSS pixels |

#### Monitors: differences between the platforms

| System | What is missing or special |
|---|---|
| Linux | the monitors are known only once the app has its first window |
| X11 | one `dpi` for all monitors, because the X server has only one |
| Wayland | no work area, `work` is the whole monitor. No primary monitor, the first output counts. |
| Browser | only the page's screen, and no refresh rate. All screens where the page already has the permission "window-management". The page never asks for it. |
| Without a window | one monitor: the window, or the virtual screen of the script command `screen X Y W H` |

In a script, `system settings monitors` sends the change.

| System | Where the data comes from |
|---|---|
| Windows | `EnumDisplayMonitors`, `GetMonitorInfoW` (names such as `\\.\DISPLAY1`, work area), `GetDpiForMonitor`, `EnumDisplaySettingsW` (refresh rate) |
| Windows, changes | `WM_DISPLAYCHANGE` and a changed work area |
| X11 | RandR 1.5: `GetMonitors` (names such as `HDMI-1`), the refresh rate of the CRTC's mode, the change events. The work area from `_NET_WORKAREA`. |
| Wayland | `wl_output` with `xdg-output` |
| macOS | `NSScreen` |
| Browser | `window.screen`, or `getScreenDetails` for every screen |
| Android | the displays of the `DisplayManager` |

### Register a global shortcut

A global shortcut reaches your app while another program has the keyboard, for example to bring your window to the
front. The app needs `input.global` in its `PERMISSIONS`.

```rust
match ui.hotkey_register(HK_SHOW, "Ctrl+Alt+K", "Fenster zeigen") {
    Ok(()) => {}
    Err(HotkeyError::Conflict) => self.note = String::from("Strg+Alt+K gehört schon einem anderen Programm."),
    Err(e) => self.note = format!("Kein globales Kürzel: {e}"),
}
// in command(): UIC_HOTKEY if arg == HK_SHOW => ui.bring_to_front(),
```

| Argument | Meaning |
|---|---|
| `id` | your number for the shortcut. It arrives as `arg` of `UIC_HOTKEY`. |
| `chord` | the keys, see the next section |
| `description` | what the shortcut does. Some desktops show it to the user. |

A chord that is held down reports once. `ui.hotkey_unregister(id)` removes the shortcut, and so does the end of the
program.

| Error | Meaning |
|---|---|
| `HotkeyError::Denied` | the permission is missing (`PERMDENY input.global`) |
| `HotkeyError::Conflict` | another program holds the chord |
| `HotkeyError::Dismissed` | the desktop did not bind it |
| `HotkeyError::Unavailable` | there are no global shortcuts here, `ui.hotkeys_available()` is false |

#### Names of the keys

A chord has any number of modifiers and one key, joined with `+`. Upper and lower case do not matter.
`plat::Chord::parse` reads it.

| Part | Names |
|---|---|
| Modifiers | `Ctrl`, `Alt`, `Shift`, `Super`. `Win`, `Meta` and `Logo` mean the same as `Super`. |
| Letters, digits, function keys | a letter, a digit, `F1` to `F24` |
| Editing | `Space`, `Enter`, `Tab`, `Esc`, `Backspace`, `Delete`, `Insert` |
| Moving | `Home`, `End`, `PageUp`, `PageDown`, `Left`, `Right`, `Up`, `Down` |
| Number pad | `Num0` to `Num9`, `NumAdd`, `NumSub`, `NumMul`, `NumDiv`, `NumDec` |
| Others | `Print`, `Pause`, `Minus`, `Plus`, `Comma`, `Period` |

> **Warning:** Never use Ctrl+Alt+F1 to F12. On Linux they switch the console.

#### Global shortcuts: differences between the platforms

| System | How it is done |
|---|---|
| Windows | `RegisterHotKey` on a message-only window of the UI thread |
| X11 | `XGrabKey` on the root window, for every keycode of the key and every combination of Caps Lock and Num Lock |
| Wayland, Flatpak | the GlobalShortcuts portal |
| macOS | `RegisterEventHotKey` of Carbon. `Ctrl` means the Command key, `Super` the Control key. |
| Browser, Android | `Unavailable` |
| Without a window | only recorded. The script command `system hotkey ID` presses it. |

With the portal the desktop shows the shortcuts with their descriptions, and the user binds them. The user may choose
another chord or none. So `hotkey_register` answers `Ok` at once. A shortcut that was not bound is reported later as
`UIC_HOTKEY_LOST`, and `ui.hotkey_error(id)` then says `Dismissed`.

### Pick a colour from anywhere on the screen

With `ui.pick_color()` the user clicks any pixel of the screen, also outside your windows. Esc or a right click
cancels. A colour picker with `CP_PIPETTE` does all this for you ([chapter 5](#5-widgets)).

```rust
if ui.pick_available() && ui.button(ID_PICK, "Pick a colour") & EV_ACT != 0 {
    ui.pick_color();
}
// in command(): 1 = picked, 0 = cancelled or failed (ui.screen_error() says why)
UIC_PICK if arg == 1 => self.colour = ui.picked_color(),   // Some(0xRRGGBB)
```

You need no permission, because the user chooses the one pixel that the app gets.

| System | How the user picks |
|---|---|
| Windows | on a frozen picture of every monitor in a topmost window, with a magnifier and the hex value beside the pointer |
| X11 | with a crosshair. The pixel is read from the root window, on a rootless server such as WSLg's Xwayland from the window under the pointer. |
| Wayland, Flatpak | with the desktop's own picker (`PickColor` of the screenshot portal) |
| macOS | with the system's loupe (`NSColorSampler`) |
| Chromium | with the `EyeDropper`. Call it from a click. |
| Other browsers, Android, iOS | `Unavailable` |

On Windows the arrow keys move the pointer by one pixel, with Shift by ten. Enter, Space or a click takes the pixel.
Runs without a window wait for the script's answer, `system pick RRGGBB` or `system pick cancel`.

### Take a picture of the screen

`ui.screenshot` takes a picture of the whole desktop or of a part. The app needs `screen.capture` in its
`PERMISSIONS`. Without it you get `ScreenError::Denied` and the line `PERMDENY screen.capture`.

```rust
ui.screenshot(None);                      // the whole desktop
ui.screenshot(Some([x, y, w, h]));        // or a rectangle
// in command(): the picture as a gfx::Surface
UIC_SCREENSHOT if arg == 1 => self.picture = ui.screenshot_take(),
```

Save the picture with `img_png::enc` or show it with `ui.image`.

| System | How it is done |
|---|---|
| Windows | `BitBlt` from the screen DC |
| X11 | `GetImage` of the root window. A rootless server refuses it: `Failed`. |
| Wayland, Flatpak | the screenshot portal. The desktop may ask the user. The rectangle is ignored, and the file stays where the portal wrote it. |
| macOS | ScreenCaptureKit. The user must give the program the right to record the screen, otherwise you get `Denied`. |
| Browser, Android, iOS, without a window | `Unavailable` |

`plat::screen::capture_start` does the same without the UI. It gives the picture as rows of B, G, R, x, or the bytes of
the PNG file when it comes from the portal.

### Open the share sheet

The share sheet is the system's window that hands a text, a link or files to another app. Windows, macOS, iOS,
Android and the browser have one, Linux has none. `plat::capabilities().supports(plat::CAP_SHARE)` tells you whether it
is there.

```rust
if ui.button(ID_SHARE, "Share") & EV_ACT != 0 {
    let s = plat::Share { title: "Report".into(), anchor: ui.last_rect(), ..plat::Share::files(&["data://report.pdf"]) };
    if plat::share(&s) == plat::SHARE_NONE {
        self.note = "No share sheet here";
    }
}
if let Some(r) = plat::share_poll() {
    self.shared = r == plat::SHARE_DONE; // or SHARE_CANCELLED, SHARE_FAILED
}
```

Call `plat::share` while you handle input, because the browser asks for that. `anchor` is what the sheet points at where
it is a popover, on macOS and on an iPad.

| Result | Meaning |
|---|---|
| `SHARE_PENDING` | the sheet is open. The answer comes once from `plat::share_poll()` and wakes the UI. |
| `SHARE_NONE` | it could not be opened |
| `SHARE_DONE` | another app took the items. This does not say that it delivered them. |
| `SHARE_CANCELLED` | the user closed the sheet |
| `SHARE_FAILED` | the other app or the system refused |

### Get a picture from a scanner

`plat::scan::scan_start(title)` opens the system's scan dialog. `plat::scan::scan_poll()` then answers once, with
`Scanned { name, data }` or a `ScanError`. `data` is the file as the scanner wrote it.

So far only macOS has this. Elsewhere `scan_available()` is false and the start answers `Unavailable`.

### Test the desktop integration

Two apps are there to try things by hand. `apps/traydemo` has buttons for keeping awake and for the taskbar button,
`apps/screentest` shows monitors, shortcuts, colours and pictures.

`plattest --test NAME` checks the platform part:

| Name | What it checks |
|---|---|
| `power` | real power requests on Windows |
| `autostart` | the real Run value, removed again. On Linux XDG autostart in a scratch folder. |
| `taskbar` | the dry run of the taskbar button |
| `taskbar-win` | by hand: a window with every state |
| `assoc` | registers a test package and a web browser, asks for the status and sends the request |
| `recent` | the xbel list through `jfgui_RECENT`. On Windows also the explicit id, with shortcuts and pins in a scratch folder. |
| `recent-win` | by hand, no window: the real shell and jump list with the derived and the explicit id |
| `screen` | monitors, colour, pictures and shortcuts |
| `screen-wl` | the Wayland outputs |
| `screen-policy` | an app without the permissions gets `Denied` |

Two of them work differently on each system:

| Test | On Windows | On Linux |
|---|---|---|
| `assoc` | test names in the real HKCU, removed again. The browser request is a dry run. | scratch XDG folders, `desktop-file-validate`, `mimeapps.list` and `kdeglobals` |
| `screen` | the monitors against `GetSystemMetrics`, a pattern window captured and picked, `RegisterHotKey` pressed through `SendInput`, a chord that another process holds | the same on WSLg's X server with RandR, `GetImage`, XTEST and `XGrabKey` |

These scripts test the rest:

| Script | What it checks |
|---|---|
| `tools/platshared/desktop_bus.py` | in WSL, on a fake bus: the Inhibit and Background portals and the LauncherEntry signals |
| `tools/platshared/screen_bus.py` | in WSL, on a fake bus: the Screenshot and GlobalShortcuts portals |
| `apps/androidGallery/tests/files_web.mjs` | the browser's list of recent files across reloads. Chromium: reopened with and without the permission. Firefox: only the list. |
| `android_files.py` | on an emulator: the list, `recent_open` and the released grants after a restart |
| `apps/screentest/tests/screen_web.mjs` | in the browser: the monitors of `window.screen`, the pipette (Chromium only), `Unavailable` for shortcuts and pictures |
| `apps/screentest/tests/android_screen.py` | on an emulator: the display against `wm size`, `wm density` and `dumpsys display`, and a change through `wm size` |

## 22. Diagrams: nodes, ports and edges

`ui.diagram` is a canvas for editors with boxes and lines, such as network plans or flow charts. The boxes are called
nodes, the lines edges, and an edge can start at a port of a node. Your app owns the model and paints it. The widget
keeps the view, the selection and the mouse gestures, and tells you what the user did.

| You want to | Read |
|---|---|
| get a canvas running | [Your first diagram](#your-first-diagram) |
| know what the user can do and react to it | [Tools and input](#choose-a-tool), [Events](#react-to-the-user) |
| paint nodes and edges, also very many | [Painting](#paint-the-diagram), [Large diagrams](#keep-large-diagrams-fast) |
| put frames around nodes, collapse groups | [Frames and groups](#add-frames-groups-and-a-backdrop) |
| test a diagram, or support screen readers | [Screen readers](#support-screen-readers-and-the-keyboard), [Scripts](#test-a-diagram-in-scripts) |
| edit drawings made of shapes | [Shapes](#edit-shapes-uishape_edit-and-uiruler) |

The code is `lib/ui/diagram.rs`, the test app is `apps/diagramtest`.

### Your first diagram

```rust
// in frame (self.st: DiagramState, self.scene: Rc<RefCell<Scene>>, self.painter: Rc<dyn DgPaint>)
ui.next_size(-1, -1);
let sc = self.scene.clone();
let sc = sc.borrow();
let m = DModel { nodes: &sc.nodes, ports: &sc.ports, edges: &sc.edges, wps: &sc.wps, ver: sc.ver };
let evs = ui.diagram(ID_DIAGRAM, &mut self.st, &m, DG_SELECT, Some(self.painter.clone()), 0);
ui.diagram_minimap(ID_MINI, &mut self.st, &m);
ui.diagram_sems(ID_DIAGRAM, &mut self.st, &m, &|k| sc.label(k));
drop(sc);
for ev in evs {
    match ev {
        DEv::Move { keys, d, .. } => self.move_nodes(&keys, d), // and bump the model's ver
        DEv::Connect { from, to, .. } => self.connect(from, to),
        DEv::Delete => self.delete_selection(),
        _ => {}
    }
}
```

Step by step:

1. `DModel` lends your lists of nodes, ports, edges and waypoints to the widget for this one call.
2. `ui.diagram` shows the canvas and returns the events of this frame.
3. `diagram_minimap` adds a small overview, in which the user can also move the view.
4. `diagram_sems` names the nodes for screen readers and scripts.
5. Your app applies the events to its model.

The arguments of `ui.diagram`:

| Argument | Meaning |
|---|---|
| `ID_DIAGRAM` | the id of the widget |
| `&mut self.st` | the `DiagramState` your app keeps: view, selection, gesture |
| `&m` | the model |
| `DG_SELECT` | the active tool, see [Choose a tool](#choose-a-tool) |
| `Some(painter)` | your painting, see [Paint the diagram](#paint-the-diagram) |
| `0` | a version (`ver`). Change it when the paint shows something new that is not in the model, such as states or labels. |

### Describe the model

| Type | Fields |
|---|---|
| `DNode` | `key`, `rect` (x, y, w, h in the world), `ports` (a range of the list of ports), `flags` |
| `DPort` | `key`, `at` (its place, relative to its node), `flags` |
| `DEdge` | `key`, `a` and `b` (keys of ports or nodes), `route`, `wps` (a range of the list of waypoints) |

A waypoint is a point an edge has to pass. The route says how the line runs: `DR_STRAIGHT`, `DR_BEZIER` or `DR_ORTHO`,
which means only horizontal and vertical pieces. A world unit is one DIP at a zoom of 100 %.

> **Warning:** Keys must not be 0 and must be unique over nodes, ports and edges together. Increase `ver` of the model
> with every change of the geometry. The routes and the spatial index are rebuilt only then.

### Choose a tool

| Tool | What the left button does |
|---|---|
| `DG_SELECT` | selects, moves and connects, see below |
| `DG_PAN` | moves the view |
| `DG_CONNECT` | connects a node or port to another one, with a drag or with two clicks |
| `DG_PLACE` | reports `DEv::Click` at a point snapped to the grid, so that you can place something there |
| `DG_EDIT` | leaves everything but the view to [`ui.shape_edit`](#edit-shapes-uishape_edit-and-uiruler) |

With `DG_SELECT` the user can do this:

| Action | Effect |
|---|---|
| Click | selects. Shift adds to the selection, Ctrl toggles. |
| Drag on the background | selects everything inside the frame that is drawn (a marquee) |
| Drag a node | moves the selection, snapped to `st.grid`. With Alt it moves freely. |
| Drag out of a port | connects |
| Drag a handle of a selected edge | moves a waypoint or inserts one |
| Double click on a handle | removes the waypoint |

#### Move the view

| Action | Effect |
|---|---|
| Drag with the middle button, Space + drag, wheel | moves the view |
| Ctrl + wheel | zooms at the mouse pointer |

#### Keys

These keys work while the canvas has the focus:

| Key | Effect |
|---|---|
| Arrows | move the selection a little |
| Del, Ctrl+A | delete, select all |
| Esc | cancels a gesture, else clears the selection |
| Tab | goes from node to node |
| Enter | activates the node with the focus |
| Ctrl + plus, minus | zoom |
| Ctrl+0 | fits everything into the view |

### React to the user

`ui.diagram` returns a list of `DEv` events. Besides `Move`, `Connect` and `Delete` from the example, these are
important:

| Event | When |
|---|---|
| `DEv::Click` | a click with `DG_PLACE`, or on the background |
| `DEv::Activate` | a double click on a node, port or edge, or Enter |
| `DEv::DoubleClick { at }` | a double click on the background with `DG_SELECT`, without Shift and Ctrl |
| `DEv::Toggle(key)` | a click on the collapse button of a node |
| `DEv::Resize { key, rect, done }` | the resize handle of a node was dragged |

The point `at` of `DEv::DoubleClick` is the world point of the second press, not snapped. Neither a marquee nor a second
`Click` follows. There is no double click when a press became a drag, or when a key was pressed in between. The time
between the clicks is `double_click_ms` of the theme.

### Paint the diagram

Your `DgPaint` paints nodes and edges when the window is rendered. The widget itself draws selection, hover, ports,
handles, marquee and rubber band on top.

`paint` gets a `DgFrame` with everything it needs:

| Field or method | Meaning |
|---|---|
| `vp` | converts between world units and pixels |
| `clip` | the part of the world that has to be painted |
| `geo.routes` | the finished line of every edge |
| `visible(rect)`, `route_visible(route, width)` | whether something lies in this part. Skip it if not. |
| `find(margin_px, edges)` | the nodes or edges near this part, see [Keep large diagrams fast](#keep-large-diagrams-fast) |
| `moving` | a gesture is running, so paint less detail |
| colours and fonts | those of the theme |

These functions help with the edges:

| Function | Use |
|---|---|
| `dg_stroke_edge` | draws an edge, with arrows (`gfx::dash` caps) and dash patterns |
| `dg_hairline` | draws an edge as an anti-aliased line of 1 px, for a fraction of the cost |
| `dg_point_at(&route.pts, f)` | the point at fraction `f` of the route, for things that move along it |

### Keep large diagrams fast

The widget paints the whole canvas once into a picture in memory. Hover, selection and moving things on top only copy
from it, so they never repaint your scene. JFNetworker's `tests/perf.uis` holds 500 devices and 800 cables this way.

Three rules keep your own painting fast:

1. Go through `f.find(margin_px, edges)` instead of every node and edge. It returns ascending indices from the spatial
   index near the clip.
2. Skip with `visible` or `route_visible` before you compute anything for an item.
3. Look at `f.moving`. With many things in view, leave out small labels and LEDs, and draw edges with `dg_hairline`. When
   the gesture ends, the canvas is painted again in full detail.

`f.moving` is set while a gesture moves the view or nodes: a pan, the wheel until 160 ms after its last turn, a drag of
nodes or of a waypoint.

#### How the picture in memory works

It is an XRGB surface in the `DiagramState`, from the corner of the window to the far corner of the canvas. It is painted
again when its version changes. The version covers the model, `ver`, the view, the theme and `DgFrame::moving`. A dirty
rectangle, the part of the window that needs new pixels, copies only its own piece.

### Add frames, groups and a backdrop

Flags of a node change how it behaves:

| Flag | The node |
|---|---|
| `DN_FRAME` | is a labelled frame around other nodes |
| `DN_TOGGLE` | has a button to collapse it |
| `DN_STEP` | moves by whole grid steps instead of snapping its corner |
| `DN_RESIZE` | shows a handle at the bottom right corner while it is selected |
| `DN_OUTLINE` | appears as an outline in the overview, for an area or a backdrop |
| `DN_HITMIN` | can be hit in a box of at least 16 x 16 DIP. So a line of text stays selectable at a low zoom. |

To see all of it, start `apps/diagramtest --frames`. It has a frame around four nodes that collapses into one, and an area
that can be resized (`tests/frames.uis`). The groups and the background picture of JFNetworker use it too
(`src/workspace/canvas/groups.rs`, `backdrop.rs`).

#### Draw a frame around nodes

Your app computes the box of a `DN_FRAME` node from the boxes of its members, with room for their labels and a title bar.
Put the frame before its members in `nodes`, so that they lie on top.

A frame is hit only on its title bar and on its border of 4 DIP. The title bar is the top `st.frame_bar` world units, 24
by default. The inside still counts as background: a marquee can start there, and the members can be clicked. In the
overview the frame is an outline. `diagram_sems` gives it a record over its title bar.

#### Collapse a group

`DN_TOGGLE` reserves the box `dg_toggle_rect(node, st.frame_bar)` for a button. It lies at the right end of the title bar
of a frame, otherwise in the top right corner of the node. A click there reports `DEv::Toggle(key)` and leaves the
selection alone. A right click there counts as one on the node.

What collapsing means is up to your app:

1. Hide the members, that is their nodes and the edges between them.
2. Show one node in their place.
3. Draw the edges to the outside to this node.

Give the frame or this node `DN_STEP`. The members, each snapped to the grid on its own, then stay on the grid.

#### Resize a node

Dragging the handle of a `DN_RESIZE` node reports `DEv::Resize { key, rect, done }` with the new box. The top left corner
stays, and the box is at least 8 units wide and high. Esc sends the old box with `done`.

#### Paint a backdrop

`DgPaint::paint_under(g, f)` paints what lies under the grid, for example a picture. By default it does nothing. It runs
with every repaint of the canvas, so keep the picture cached per zoom.

### Let the user type on the canvas

To edit a label in place, put a text box over the canvas:

1. Place it with `ui.next_rect_px`, then call `ui.textbox_presented`.
2. In a mirrored window the canvas is not mirrored. The logical x of the text box is then
   `ui.rtl_map(x + w - 1, r[0], r[2])`.
3. After a mouse gesture give the keyboard back with `ui.focus_quiet(id)`. This is `ui.focus` without the focus ring.

The labels of JFNetworker work this way (`canvas/labels.rs`).

### Support screen readers and the keyboard

| Call | Effect |
|---|---|
| `ui.diagram_sems` | makes every visible node a `listitem` with the label your app gives |
| `ui.diagram_edge_sems(id, &mut st, &m, &label)` | does the same for every visible edge: a small box around the middle of its route. A click of a screen reader selects it. |
| `st.tab_edges = true` | lets Tab go through the edges after the nodes |
| `st.name` | names the canvas |

An edge with the focus shows the focus ring along its route. Enter activates it, and the menu key opens its context menu.

### Test a diagram in scripts

```uis
click listitem:"R1"
expect listitem:"R1" selected

# else the next press would be a double click
wait 600

down listitem:"R1"
move 520,200
up

# Ctrl + wheel
wheel 470,164 120 ctrl
```

| Watch out for | Why |
|---|---|
| `wait 600` between a click and a drag of the same node | A second press within the double-click time activates the node. |
| Space or Ctrl held down | Hold them with `keydown space` and `keyup space`. An app can also set `DiagramState::test_keys` (1 Space, 2 Ctrl) from a command, as diagramtest does with `cmd 900 1`. |

### Edit shapes: `ui.shape_edit` and `ui.ruler`

Some drawings consist of shapes instead of nodes and ports. With the tool `DG_EDIT`, `ui.diagram` is only the view: paint,
zoom and pan. Call `ui.shape_edit` right after it with the same id. It takes over the left button, the keys and everything
drawn on top. This includes the selection, eight handles and a rotation handle, connection points with glue, and guides.

Your app owns the model here too, and applies what the user did:

```rust
ui.next_size(-1, -1);
ui.diagram(ID_CANVAS, &mut self.dg, &m, DG_EDIT, Some(self.painter.clone()), self.ver);
for ev in ui.shape_edit(ID_CANVAS, &mut self.se, &mut self.dg, &shapes, self.tool) {
    match ev {
        SeEv::Move { keys, total, done } => self.preview_move(&keys, total, done),
        SeEv::Resize { keys, from, to, done } => self.preview_resize(&keys, from, to, done),
        SeEv::Connect { a, ga, b, gb, .. } => self.add_connector(a, ga, b, gb),
        SeEv::Draw { tool, a, b } => self.add_shape(tool, a, b),
        SeEv::Cancel => self.drop_preview(),
        _ => {}
    }
}
```

A gesture reports with every step the whole change since the start of the drag, with `done = false`. When it ends, it
reports once more with `done = true`. So your app replaces its preview each time and keeps the last one as the undo step.

| Tool | For |
|---|---|
| `SE_POINTER` | selecting and changing shapes |
| `SE_CONNECT`, `SE_LINE` | connectors and lines |
| `SE_RECT`, `SE_ELLIPSE` | rectangles and ellipses |
| `SE_FREEFORM`, `SE_ARC` | freehand lines and arcs |
| `SE_TEXT` | texts |
| `SE_PLACE` | placing a shape that your app holds ready |
| `SE_CPOINT` | connection points |

`ui.shape_edit_sems` names the shapes and handles for screen readers and scripts.

`ui.ruler(id, &vp, &spec)` is a ruler along the canvas in the units of the document. Dragging out of it makes a guide
(`RulerEv::Guide`). The comments at the top of `lib/ui/shape_edit.rs` and `lib/ui/ruler.rs` describe every gesture.
JFDiagrammer uses both.

## 23. Consoles: `ui.terminal`

`ui.terminal` is a console with a command line, for a router's CLI, a shell like that of Linux, or a log. It keeps the
old output, understands colours, and brings an input line with history, completion and search. Your app keeps one
`TermState` per console and answers its events.

The code is in `lib/ui/term.rs`. The example `apps/termtest` shows a router console in the manner of IOS, the system of
Cisco's devices, and a made-up shell.

### Build a console

Load a font with fixed width first. Embed it in the app, with its licence next to it:

```rust
static MONO: &[u8] = include_bytes!("../../../lib/doc_view/assets/DejaVuSansMono.ttf"); // from apps/NAME/src/main.rs

fn init(&mut self, ui: &mut Ui) -> bool {
    let f = ui.text.load_mem(MONO, 0);   // embed a monospace font (licence next to it)
    if f >= 0 { ui.mono_font_set(f as u32); }
    self.con.set_prompt("Router#");
    true
}
```

Then draw the console in every frame and handle what it reports:

```rust
// in frame: the console fills its place; ids ID_CON .. ID_CON + 7
ui.next_size(-1, -1);
for ev in ui.terminal(ID_CON, &mut self.con, TF_QHELP | TF_CTRL_SHIFT6) {
    match ev {
        TermEv::Submit(line) => self.run(ui, &line),        // echoed and in the history
        TermEv::Help(line) => self.con.write_str(&help(&line)),
        TermEv::Complete { line, caret } => self.con.complete_reply(&complete(&line, caret), &[] as &[&str]),
        TermEv::Interrupt => self.stop_job(),
        _ => {}
    }
}
```

> **Note:** A console uses eight ids, from its own up to id + 7.

| Event | When it comes |
|---|---|
| `TermEv::Submit` | the user pressed Enter. The line is already shown and in the history. |
| `TermEv::Complete` | the user pressed Tab. Answer with `complete_reply`. |
| `TermEv::Help` | the user typed `?`, only with `TF_QHELP` |
| `TermEv::Interrupt` | Ctrl+C without a selection |
| `TermEv::PagerQuit` | the user left the [pager](#show-long-output-page-by-page) |
| `TermEv::Raw` | a key, only in the mode `TM_RAW` |

| Flag | Effect |
|---|---|
| `TF_QHELP` | a typed `?` gives `TermEv::Help` instead of a character |
| `TF_CTRL_SHIFT6` | Ctrl+Shift+6 interrupts too |
| `TF_NO_INPUT` | only output, no input line |
| `TF_NO_FRAME` | no frame |

### Write output

`write(&[u8])` and `write_str` take UTF-8 with a part of the ANSI control codes:

| Code | Effect |
|---|---|
| SGR | colours and attributes. The 16 colours come from the theme, so they suit light, dark and high contrast. |
| `\r`, `\t`, backspace | as usual |
| `ESC[K` | clears the line from the cursor on |
| `ESC[2J` | clears the screen, by scrolling |
| `ESC[nC/D/G` | moves the cursor in the line |
| BEL | the console flashes |

#### Show long output page by page

Call `pager(true)`, write everything, then call `pager(false)`. The console shows one screen at a time and waits with
`pager_text`, by default `" --More-- "`.

| Key | Effect |
|---|---|
| Space | the next page |
| Enter | the next line |
| q, Esc, Ctrl+C | ends the output (`TermEv::PagerQuit`) |

`page_len` sets a fixed number of lines per page, like `terminal length` of IOS. JFNetworker uses 23.

### Switch the mode of the input

`set_mode` says what happens with the keys:

| Mode | Use |
|---|---|
| `TM_LINE` | the normal input line |
| `TM_BUSY` | while a command runs. There is no input line. What the user types waits and comes back later, one `Submit` per line. Ctrl+C still interrupts. |
| `TM_RAW` | every key arrives as `TermEv::Raw` |
| `TM_SECRET` | a password, nothing is shown while typing |

While a console is busy or shows pages, it holds the keyboard like a text box as long as it has the focus. So plain
keys trigger no shortcuts. Ctrl+Z and Ctrl+Y stay with it as well, and the app's undo (`ui.undo_keys`) does not run.

### What the user can do

| Action | How |
|---|---|
| select | with the mouse |
| copy | Ctrl+C with a selection, or Ctrl+Shift+C |
| paste | several lines are submitted one by one |
| search | Ctrl+F |
| scroll | the wheel, PgUp, PgDn |

New output does not move the view while the user has scrolled up. A button "Neue Ausgabe" appears instead. The input
line is built on `textbox_surface`, so input methods, clipboard and selection work as in a text box.

### Test a console

Every visible line is a `K_TEXT` record in the widget tree, and the input line is the text box `ID_CON + 1`:

```uis
# the privileged level of termtest
type "enable\n"
expect text:"Router#" exists

# the input line
type "show "
expect #1001 text "show "
```

Pasted lines and lines typed ahead follow one per 16 ms. Write `wait 50` before you check the later ones.

### Run a real shell: `ui.vt`

`ui.terminal` is a console your app fills itself. To run a program that expects a terminal (a shell, vim, top), use two
other parts together: `Command::spawn_pty` starts it in a pseudo terminal, `ui.vt` shows its screen and collects the keys
and the mouse for it.

```rust
// fields: screen: VtState (VtState::new(10_000) keeps 10,000 lines), pty: Option<Pty>, buf: Vec<u8>,
// queue: Vec<u8>, started: bool; const T_SEND: u32 = 1, a timer

// in frame: the screen fills its place; ids ID_VT .. ID_VT + 6
ui.next_size(-1, -1);
for ev in ui.vt(ID_VT, &mut self.screen, 0) {
    if let VtEv::Resize(cols, rows) = ev {
        match &mut self.pty {
            Some(p) => drop(p.resize(cols, rows)),
            // the first layout: now the size is known (later: the shell has ended)
            None if !self.started => {
                self.started = true;
                self.pty = Command { program: "bash", args: &[], cwd: None, env: &[] }.spawn_pty(cols, rows).ok();
            }
            None => {}
        }
    }
}
self.send(ui);

// in command: the program wrote something, or it ended
UIC_WAKE => {
    if let Some(p) = &mut self.pty {
        if p.read(&mut self.buf) { self.screen.write(&self.buf); self.buf.clear(); }
        if p.ended().is_some() { self.pty = None; }
    }
    self.send(ui);   // answers to the program's questions
    return true;
}
// there may be room for the rest now
UIC_TIMER if arg == T_SEND => {
    self.send(ui);
    return false;
}

// what goes to the program: keys, pasted text, the mouse, answers
fn send(&mut self, ui: &mut Ui) {
    self.queue.extend(self.screen.take_input());
    if let Some(p) = &mut self.pty {
        if let Ok(n) = p.write(&self.queue) { self.queue.drain(..n); }
        if !self.queue.is_empty() { ui.timer(T_SEND, 20); }   // the rest later
    } else {
        self.queue.clear();   // nobody is there to read it
    }
}
```

The pseudo terminal has a small thread of its own that wakes the window when there is output, so reading needs no timer.
Writing does: a program that is busy takes a long paste in pieces, and nothing wakes the window when there is room again.

> **Note:** The screen keeps every key while it has the focus: Tab, Esc, Ctrl+W, Alt+letter. Name the shortcuts that
> stay with your app in `VtState::app_key`; they run from your command table.

| Event | When it comes |
|---|---|
| `VtEv::Resize` | the grid changed, also at the first layout |
| `VtEv::Open` | Ctrl+click: the link there, or the line of text and the clicked place in it |
| `VtEv::Menu` | a right click |

The user selects with the mouse (a double click takes a word, a triple click a line), copies with Ctrl+Shift+C, pastes
with Ctrl+Shift+V, searches with Ctrl+F and scrolls with the wheel or Shift+PgUp. A program that asked for the mouse gets
it; Shift keeps it with the app.

Windows needs version 10 1809 or later for this, Android and the browser have no processes. `apps/JFCode/src/term.rs`
is a complete example.

## 24. Multi-colour vector symbols

`ui::Symbol` draws small pictures with several colours, sharp at every size. Examples are device symbols, diagram nodes
and the tiles of a palette. The colours follow light, dark and high contrast by themselves. For icons in one colour
use `ui::paint_svg_icon`.

### Draw a symbol

```rust
// once: parse the art (tools/vsym.py writes it from SVG files)
let sym = Symbol::parse(art, [64.0, 48.0]);
// per frame: the theme's palette for the symbol's category colour (0xRRGGBB, light value)
let pal = SymPalette::from_theme(ui, 0x4F7396);
// at render time (a canvas Draw): the raster from the cache, blitted ...
self.cache.borrow_mut().draw(g, id, &sym, x, y, 64, &pal, 255);  // 64 px wide, opaque
// ... or the vectors at any scale and fractional position (a zoomed diagram)
sym.paint(g, x as f32, y as f32, 2.0, &pal);                     // 2 px per grid unit
```

`self.cache` is a `SymbolCache`. It keeps up to 256 ready pictures, one per id, width and palette. A symbol wider than
256 px is drawn from its vectors. Keep the cache in a `RefCell` next to the parsed symbols, because a `Draw` gets only
`&self`. The code is in [`lib/ui/symbol.rs`](../../../lib/ui/symbol.rs).

### Colours are roles

A symbol names no colours, only roles. `SymPalette` says which colour a role has, so a theme swaps the palette only.

| Role | Name | Used for |
|---|---|---|
| 0 | `SYM_INK` | outlines |
| 1 | `SYM_BODY` | the body |
| 2 | `SYM_SHADE` | parts of the body in the shade |
| 3 | `SYM_SCREEN` | screens |
| 4 | `SYM_TINT` | the colour of the category |
| 5 | `SYM_PORT` | ports and dark parts |
| 6 | `SYM_OK` | status LED: all is well |
| 7 | `SYM_WARN` | status LED: warning |
| 8 | `SYM_CRIT` | status LED: critical |
| 9 | `SYM_HI` | highlights |

#### Show the state of a device

Change the colour of a role: `pal.c[SYM_OK as usize] = ...`. For a device without power, `let pal = pal.powered_off();`
gives you a palette with the LEDs and screens off. Draw it at opacity 115, which is 45 %.

### Draw your own symbols in SVG

Put the SVG files into `apps/NAME/icons/` and convert them:

```sh
python tools/vsym.py apps/NAME
```

The tool reads `apps/NAME/icons/*.svg` and writes
`apps/NAME/src/workspace/icons/symbols_data.rs`. That file holds
`SYMBOLS: &[(&str, &str)]`, a list of names and art.

| Rule for the SVG | Details |
|---|---|
| Grid | viewBox `0 0 64 48`, with a margin of 2 units |
| Elements | `path`, `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon` and `g`, with any `transform`. `title`, `desc`, `metadata` and `style` are skipped. Other elements are errors. |
| Order | Layers paint in document order: fill a body, then its details, then the outline. |
| Fill | An element is filled unless it has `fill="none"`. |
| Stroke | An element is stroked when it has a `stroke`. |
| Colour values | They are ignored. They only make the file look right in a viewer. |

The `class` of an element names its roles:

| Class | Meaning |
|---|---|
| `"body"`, `"tint"` | this role |
| `"body port"` | fill in the role body, stroke in the role port |

`apps/symboltest` shows every symbol at 32, 64 and 128 DIP, with and without power, light and dark
(`tests/sheet.uis`).

### Details: the layer syntax

The art is a text of layers. Its syntax extends that of the one-colour icons (`tools/vicon.py`). Icon art is therefore valid
symbol art: it gets role 0, and an `A` layer gets role 4.

| Prefix | Meaning |
|---|---|
| `F` | the layer is filled (non-zero rule) |
| `E` | the layer is filled (even-odd rule) |
| `#n` | its role |
| `S<w>` | the stroke width in grid units, default 1.5. A layer without `F` or `E` is stroked. |

## 25. Event timeline and hex view

Two widgets show recorded data. The timeline shows when events happened and lets the user move through time. The
hex view shows bytes, with marked ranges such as the fields of a network packet. They were made for the simulation
mode of a network simulator, but fit any recorded events.

Both are on the page "Simulation" of `apps/datagallery`. The code is in
[`ui/timeline.rs`](../../../lib/ui/timeline.rs) and [`ui/hexview.rs`](../../../lib/ui/hexview.rs).

### Show events on a timeline

A timeline has a time axis, one lane with ticks per track, and a playhead, the line that marks the current time. The
app keeps a `TimelineState` and passes the recorded span and its tracks in every frame:

```rust
// state: tl: TimelineState; tcp, arp: Vec<(f64, u32)> -- (time in s, 0xAARRGGBB), sorted by time
let tracks = [TlTrack { label: "TCP", ticks: &self.tcp }, TlTrack { label: "ARP", ticks: &self.arp }];
ui.next_size(-1, 0); // natural height: the axis + 22 DIP per track
let ev = ui.timeline(ID_TL, &mut self.tl, (0.0, self.sim_end), &tracks);
if ev & EV_ACT != 0 {
    self.show_state_at(self.tl.t); // the user moved the playhead
}
```

| Event | When it comes |
|---|---|
| `EV_ACT` | the user moved the playhead |
| `EV_COMMIT` | a drag of the playhead ended. A key or a click gives both events. |

#### The state of the timeline

| Field | Meaning |
|---|---|
| `tl.t` | the playhead in seconds |
| `tl.view` | the visible range. Empty means the whole span. Zoomed out fully, it grows with the span. |
| `tl.sel` | the range selected with Shift+drag |
| `tl.follow` | keeps the playhead at the live end `span.1`. Moving it by hand ends that, End starts it again. |

`tl.fit()` shows everything again.

#### What the user can do

| Input | Effect |
|---|---|
| press or drag in the lanes | moves the playhead |
| drag the playhead's time on the axis | the same |
| drag the axis elsewhere | pans |
| click the axis | moves the playhead there |
| double-click the axis | shows the whole span |
| Shift+drag in the lanes | selects a range |
| Ctrl+wheel | zooms around the pointer |
| Shift+wheel, horizontal wheel | pan |
| Left, Right | the previous or next tick of any track |
| Home, End, PgUp, PgDn | start, live end, one view back or forward |
| + and - | zoom |
| Esc | clears the range |

The plain wheel stays with the scroll views around the timeline.

#### How ticks and times are drawn

Every pixel column of a lane draws its ticks as one bar. More ticks make it taller, and their colours are stacked by
share. Colour 0 is the chart palette colour of the track. The bars are one cached draw object, so tens of thousands
of ticks stay cheap.

The axis goes down to nanoseconds. Labels have up to nine decimals, and the narrowest view is 10 ns. So the frames of
a simulated LAN, which are microseconds apart, can be told apart. When the user points at a time, it is rounded to the
decimal resolution of a pixel.

### Show bytes in a hex view

The hex view shows bytes as hex and ASCII side by side. The app and the user share the selection:

```rust
// state: hex: HexState; fields: (offset, length, id) of the decoded layers
let marks: Vec<HexMark> = fields.iter().map(|f| HexMark { start: f.0, len: f.1, color: 0, key: f.2 }).collect();
// once, when a field was chosen elsewhere: select its bytes, the view scrolls to them
if let Some((off, len)) = self.chosen.take() { self.hex.sel = Some((off, len)); }
ui.next_size(-1, 240); // without next_size it fills its parent
let ev = ui.hex_view(ID_HEX, &mut self.hex, &self.pdu, &marks);
if let Some(key) = ev.clicked_key {
    self.select_field(key); // a byte was clicked: the smallest mark holding it
}
```

A row looks like this:

```text
0010  45 00 00 54 ...  |E..T....|
```

It uses the system's `monospace` font, else the UI font cell by cell. Only the visible rows are drawn, inside a scroll
view. `hex.cols` sets the bytes per row. With 0 it is 16 when they fit, else 8.

#### Mark ranges

A `HexMark` fills its bytes behind both columns, so that the text stays readable. Smaller ranges lie over larger ones.

| Field | Meaning |
|---|---|
| `start`, `len` | the bytes |
| `color` | the fill. 0 takes the chart palette. An opaque colour gets the transparency of a highlight. |
| `key` | your key of the range. `clicked_key` returns it. |

#### React to the user

| Field of the result | Meaning |
|---|---|
| `ev.clicked_key` | the key of the smallest mark that holds the clicked byte |
| `ev.hover` | the byte under the pointer. Its offset is also a tooltip. |
| `ev.ev` with `EV_ACT` | the selection changed |
| `ev.ev` with `EV_DOUBLE` | double click |
| `ev.ev` with `EV_RCLICK` | right click: open a context menu |

#### What the user can do with the bytes

| Input | Effect |
|---|---|
| click | selects a byte. On an offset it selects the row. |
| drag | selects a range. The view scrolls at its edges. |
| Shift+click | extends the selection |
| double-click | selects the mark |
| arrows, PgUp, PgDn, Home, End | move the caret. Shift extends. A move reports the caret's mark like a click. |
| Ctrl+A | selects all |
| Ctrl+C | copies the selection as hex, for example `45 00 00 54` |

### Test both widgets

Both keep their order from left to right in mirrored windows. The scripts
`apps/datagallery/tests/timeline.uis`, `hexview.uis` and `simulation.uis` test them in light, in dark and at 150 %.

* **Ctrl and the wheel:** a script cannot hold Ctrl during `wheel`. Set `tl.test_mods = MOD_CTRL`, then it counts as
  held. `datagallery` maps `cmd 9100 2` to it.
* **Find bytes:** each visible row has `K_TEXT` records, that is entries in the widget tree, for its offset
  (`text:"0010"`), its hex and its characters.
* **The view itself:** it is a `K_LIST`. Its value is the caret, its maximum the number of bytes.

## 26. Command trees: `base::cmdtree`

Network devices with an IOS-like console have a command line of their own kind. You may shorten every word, `?`
lists what can follow, and Tab completes. `base::cmdtree` gives your app such a command line. You describe the commands
as a tree, and it reads the lines the user types.

What it understands:

| Input | Effect |
|---|---|
| `sh ip int br` | any prefix of a keyword works, as long as only one keyword fits |
| `?` | lists what may follow, with a help text |
| Tab | completes the word |
| `no ...` | negates a command |
| a wrong word | gives an error with a `^` under the first wrong character |

The code is [`lib/base/cmdtree.rs`](../../../lib/base/cmdtree.rs). The large example is JFNetworker's IOS-like console
(`crates/jfn_sim/cli/ios.rs` in [JFNetworker](https://github.com/JFLibrary/JFNetworker)), the small one the group `cmdtree`
of `apps/coretest`.

### Describe the commands

The tree holds no actions. Each command gets a value of your own type `C`, usually an enum. Your app matches on it
later and does the work.

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum C { Enable, ShowRoute, Hostname, Interface, IpAddr, Shutdown }

let mut t: Tree<C> = Tree::new();
let exec = t.mode("#", "Commands at the privileged level:", None, None);
let conf = t.mode("(config)#", "Commands for the whole device:", Some(exec), Some("Undo a setting or restore its default"));
let ifm = t.mode("(config-if)#", "Commands for this interface:", Some(conf), Some("Undo a setting or restore its default"));
t.add(exec, "enable", "Switch to the privileged level", Some(C::Enable), 0);
t.add(exec, "show", "Display the state of the device", None, 0);
t.add(exec, "show ip", "IPv4 state", None, 0);
t.add(exec, "show ip route", "Routes this device knows", Some(C::ShowRoute), 0);
t.add(conf, "hostname", "Give the device a name", None, F_NO);      // "no hostname" too
t.add(conf, "hostname WORD=name", "The new name", Some(C::Hostname), 0);
t.add_no(conf, "hostname", C::Hostname);                            // the no-form ends early
t.add(conf, "interface NAME=if", "", Some(C::Interface), 0);        // names from the app
t.add(ifm, "ip address A.B.C.D=addr MASK=mask", "The network mask", Some(C::IpAddr), 0);
t.add(ifm, "shutdown", "Switch the interface off", Some(C::Shutdown), F_NO);
```

| Argument of `add` | Meaning |
|---|---|
| mode | the mode the command belongs to |
| path | the words of the command. The help text belongs to the last one. |
| help | the text for `?` |
| command | your value, or `None` while the command is not complete |
| flags | `F_NO`: it can be negated. `F_HIDDEN`: help and Tab do not show it. 0: neither. |

Paths with the same beginning share it. Calling `add` for a path that exists only sets its help, command and flags.

#### Add modes

A mode is a level of the console with a prompt and commands of its own. The arguments of `mode` are the end of the
prompt, the title of its help list, the mode to fall back to and the help text of its `no`.

An IOS-like console tries a line that fails in a configuration submode again in the global configuration. The mode only
names its parent, `mode_info(m).parent`. Your app decides when to try again.

`find_mode(prompt)` finds a mode by its prompt. So a part of the app that adds its own modes later needs no fixed mode
number. JFNetworker's access-list modes do this.

#### Use parameters

A word of a path is a keyword or a parameter. With `=` you give its value a key, under which you read it later.
`trunk=mode` stores the keyword `trunk` under the key `mode`.

| Parameter | Takes |
|---|---|
| `<lo-hi>` | a number in this range |
| `A.B.C.D` | an IPv4 address |
| `MASK` | a netmask. The value is its length. |
| `A.B.C.D/nn` | an IPv4 address with prefix length |
| `X:X:X:X::X` | an IPv6 address, as text of RFC 4291 2.2. `Parsed::ip6` gives its 16 bytes. |
| `X:X:X:X::X/<0-128>` | an IPv6 address with prefix length. Read it with `Parsed::prefix6`. |
| `H.H.H` | a MAC address |
| `WORD` | one word |
| `LINE` | the rest of the line |
| `NAME` .. `NAME9` | a name from a list your app gives through the trait `Names`, its interfaces for example. A `*` in a name is a number: `"Loopback*"`. |

A later value of a key hides an earlier one, so `name WORD=name` reads as the word. `cmdtree::parse_ipv6` reads an IPv6
address on its own.

#### Allow options in any order

`also(mode, path, target)` says that the words after `target` may follow `path` too. With it a user can type options in any
order, as in `ping X repeat 5 size 100 df-bit`.

### Read a line

```rust
match t.parse(conf, line, &names) {
    Ok(p) if p.cmd == C::Hostname => set_name(if p.no { "Router" } else { p.text("name").unwrap_or("") }),
    Ok(p) => run(p),
    Err(e) => out(&e.render(prompt.len(), line)),   // "% Invalid input detected at '^' marker."
}
```

The result holds your command in `cmd` and whether the line began with `no` in `no`. The values are read by their key.

#### How words are matched

* Case is ignored.
* A whole keyword wins over a longer one that begins the same way, such as `ip` over `ipv6`.
* `WORD` and `LINE` take only what no keyword takes.
* The type of a name may be shortened, and it may stand apart from its number: `Gi 0/0/0`.

#### Show errors

`Error::render(col, line)` writes the console text. `col` is the length of the prompt, so that the marker stands under the
right character.

| Error | Meaning |
|---|---|
| `Error::Invalid(byte)` | the first character that nothing accepts. For `show ip routee` it is the second `e`. |
| `Ambiguous` | several keywords fit: `% Ambiguous command:  "s"` |
| `Incomplete` | the line ends too early |

`Ambiguous` and `Incomplete` appear as the usual short `%` lines. `knows_first` tells an unknown first word from a later
error. An IOS-like EXEC looks such a word up as a host name.

### Answer `?` and Tab

```rust
out(&t.help(ifm, "ip address 10.0.0.1 ", &names).render(prompt.len(), line));   // "?" after a line
let c = t.complete(conf, "int gi", &names);   // c.line == Some("int GigabitEthernet")
```

`Help::render` writes the list:

* The labels are in ASCII order. Parameters and interface types with a capital letter come before the lowercase
  keywords.
* The help texts start two spaces after the longest label.
* `<cr>` appears when the line may end here.
* For an empty line the title of the mode comes first.
* For a partly typed word it lists what the word may become: `show  shutdown  `.

> **Tip:** Write help texts, mode titles and status lines in your own words. Only the command words, their syntax,
> configuration lines and the short `%` errors should follow the original. This is JFNetworker's rule, see its README.

## 27. Keyboard operation

Every app built with JFLib can be used without a mouse. The library does most of the work, in its widgets and in
[`ui/kbnav.rs`](../../../lib/ui/kbnav.rs). Your app only marks the places where its own layout means something, such as a tool
bar or a pane.

| You want to | Read |
|---|---|
| know which keys work already | [The keys of every app](#the-keys-of-every-app) |
| prepare your own layout for the keyboard | [Mark your layout](#mark-your-layout) |
| make a widget of your own usable with the keyboard | [A widget of your own](#a-widget-of-your-own) |
| find widgets that no key reaches | [Test the keyboard operation](#test-the-keyboard-operation) |

The most common case is a tool bar. The two `focus_group` lines make it one stop for the Tab key, and the arrows then
move between its buttons:

```rust
ui.box_begin(0, BOX_H | BOX_XCENTER, 4);
ui.focus_group_begin(0);
for &(id, icon, tip) in TOOLS.iter() {
    if ui.icon_button(id, icon, tip) & EV_ACT != 0 {
        ui.cmd_run(id, 0);
    }
}
ui.focus_group_end();
ui.box_end();
```

### The keys of every app

#### Move the focus

A Tab stop is a place where the Tab key halts. A focus group is several widgets that share one Tab stop. A pane is a
part of the window, such as a dock group, the document area or one side of a split view.

| Keys | Effect |
|---|---|
| Tab, Shift+Tab | the next or previous Tab stop of the window |
| arrows, Home, End | move inside a focus group |
| F6, Shift+F6 | the next or previous pane of the window. After the last one comes the next window. |
| Ctrl+F6, Ctrl+Shift+F6 | the next or previous window directly: the main window, tool windows, dialog windows that are not modal |
| F8, Shift+F8 | the window's splitters, see [below](#move-a-splitter) |

* **Tab** stays in the top layer, so an open dialog or flyout keeps it. The stops of one pane stay together, for a dock
  group its tab strip, its buttons and its panel. When the focused widget went away, Tab goes on from its place.
  Ctrl+Tab is left to the app.
* **Focus groups** exist without your help for radio buttons of one variable, tool buttons of one variable and the swatches
  of one box. With radio buttons the selection follows the focus. In a single row or column the arrows wrap around, in a
  grid they go to the nearest member.
* **F6** also reaches tool windows. They borrow the keys from the main window until Esc, F6 or a click elsewhere.

#### Use the focused widget

| Keys | Effect |
|---|---|
| Space, Enter | press the widget. Check boxes, radio buttons and switches only take Space, because Enter belongs to the dialog's default button. |
| Esc | goes to the widget first, a text box leaves the focus. Then come `UIC_ESCAPE` and the closing of the dialog. A tool window that got the keys through F6 gives them back. |
| menu key, Shift+F10 | opens the `context_menu` of the widget at its lower left corner, with the first row focused. In a list it belongs to the selected row. |
| Alt, F10, Alt+letter | the menu bar, see [chapter 6](#6-commands-menus-accelerators-popups) |
| shortcuts of the command table | work everywhere |

A widget without a `context_menu` gets a right click (`EV_RCLICK`) from the menu key, and `menu_popup` opens at the widget.

#### Move in lists, grids and trees

| Keys | Effect |
|---|---|
| Up, Down, Home, End, PgUp, PgDn | select a row |
| Enter | like a double click (`EV_DOUBLE`) |
| Space | the first check box of the selected row in a list, the check of the row in a tree |
| Ctrl+Up, Ctrl+Down, Ctrl+Home, Ctrl+End | move the selected row in a list with `LF_REORDER`. Your app gets `EV_DRAG` with from and to, as for a drop. |

The widgets in a row of your own are Tab stops only in the selected row.

#### Change values

Arrows, PgUp, PgDn, Home and End change sliders, number boxes and the colour picker. The spectrum, the hue bar and the
alpha bar of the picker are Tab stops. With Shift they move 10 steps.

#### Move a splitter

| Keys | Effect |
|---|---|
| F8, Shift+F8 | the next or previous splitter of split views, dock sides and dock groups |
| arrows | move it by 8 DIP |
| Shift+arrows | move it by 1 DIP |
| Home, End | move it to the ends |
| Enter, Esc, or F8 after the last one | go back |

### Where the focus goes with windows

| Window | Focus |
|---|---|
| dialog window | starts on its first control. The ring shows once a key is used. Esc closes the window at once, even when that control is a text box. |
| dialog inside the window (content dialog) | takes the focus and gives it back when it closes |
| popup, menu | gives the focus back to the widget that had it |
| tool window, dialog window | gives the keys back to its owner when it closes |

The focus ring appears only after a key was used. It is the `focus_ring` of the style, and every style draws one. In
high contrast it has the colour of the text.

### Mark your layout

| Call | Use |
|---|---|
| `ui.focus_group_begin(id)`, `ui.focus_group_end()` | make a tool bar, a row of segments or a grid of buttons one Tab stop. Id 0 means the current box. |
| `ui.group_arrived(id)` | asks whether the arrows reached this member in this pass. For a selection that follows the focus, such as tabs. |
| `ui.focus_pane_begin(id)`, `ui.focus_pane_end()` | mark a part of the window that F6 reaches. Dock areas and split views do it themselves. |
| `ui.next_flags(ST_NOFOCUS)` | before a button or swatch that is only decoration, so that it is no Tab stop |

> **Note:** Do not use F6, F8, Tab or the menu key as shortcuts unless your app needs them. A shortcut of the app wins.
> JFPainter keeps F5 to F8 for its windows, as paint.net does, and Ctrl+F6 still switches them.

### A widget of your own

Use the library's widgets where you can. When you build one with `behave` or `hit_rect`, it needs three things for the
keyboard:

1. Pass `HB_FOCUS` and react to `EV_ACT`, which also comes with Space and Enter.
2. Call `ui.focus_ring_draw(ev)` after painting.
3. Describe it with a `sem` record, so that tests and screen readers see it.

```rust
// a grid of swatches: focusable cells, a ring, Space = click, menu key = right click
ui.focus_group_begin(ID_GRID);
for i in 0..n {
    let ev = ui.hit_rect(ID_CELL0 + i, x(i), y(i), s, s, HB_FOCUS);
    paint_cell(ui, i);
    ui.focus_ring_draw(ev);
    ui.sem(K_SWATCH, ID_CELL0 + i, Some(&label(i)), 0);
}
ui.focus_group_end();
```

| Flag | Meaning |
|---|---|
| `HB_FOCUS` | is a Tab stop and takes the focus when pressed |
| `HB_NOTAB` | can have the focus, but is no Tab stop |
| `HB_CURRENT` | the member at which Tab enters a group |
| `HB_SPACE` | Space acts, Enter does not |
| `HB_OWNKEYS` | Space and Enter are the widget's own |
| `HB_KEYS` | every key is the widget's while it has the focus, also Tab, F6 and the shortcuts |
| `HB_SPLITTER` | a splitter that F8 reaches. `ui.splitter_keys(ev, along_x)` says how far (DIP) the arrows move it. |

`HB_KEYS` is for a canvas that shows a web page, for example. It takes the keys with `ui.key_take()` and has to give back
the focus itself, see [chapter 5](#5-widgets).

### Test the keyboard operation

In a test script ([chapter 12](#12-testing-always-verify)) you press keys and check where the focus is:

```uis
key tab
expect "Save" focused
key ctrl+f6

# the window with the id 2 has the keyboard
expect window 2 keys
```

`tools/kbwalk.py` checks the whole round. It presses a key again and again, without a window, and lists where the focus
goes:

```sh
python tools/kbwalk.py build/win/APP.exe
python tools/kbwalk.py build/win/APP.exe --keys f6 --pre "cmd N"
```

| Option | Meaning |
|---|---|
| `--keys` | the key to press, by default Tab |
| `--pre` | a script line that runs before |

It finds widgets that cannot be reached, a lost focus, a focus outside its window and widgets without a `sem` record.

## 28. Rich text and code editors: `ui.richtext`, `ui.code_editor`

JFLib has two ready-made editors. `ui.richtext` edits formatted text, like a small word processor. `ui.code_editor`
edits source code, with colours, line numbers and search. Use them when a text box from [chapter 5](#5-widgets) is
not enough. The app `apps/editortest` shows both.

| You want to | Read |
|---|---|
| let the user write formatted text | [Rich text: show an editor](#rich-text-show-an-editor) |
| let the user edit source code | [Code: show an editor](#code-show-an-editor) |
| mark errors and warnings in code | [Show errors and warnings](#show-errors-and-warnings) |
| offer completion, rename, breakpoints | [Add language services](#add-language-services) |
| colour a language of your own | [Colour your own language](#colour-your-own-language) |

### What both editors have in common

Your app keeps a document. The editor draws it in every frame and changes it while the user types. The smallest rich
text editor looks like this:

```rust
self.doc = RichDoc::from_plain("Hello");                                        // once
if ui.richtext(ID_ED, &mut self.doc, 0) & EV_ACT != 0 { self.dirty = true; }    // in every frame
```

`EV_ACT` says that the text changed in this frame.

#### The document

A text box works on one `String`. These editors have models of their own:

| Editor | Document | What it holds |
|---|---|---|
| `ui.richtext` | [`RichDoc`](../../../lib/ui/rich_doc.rs) | paragraphs of runs. A run is a piece of text with one format. |
| `ui.code_editor` | [`CodeDoc`](../../../lib/ui/code_doc.rs) | lines |

The document also carries its selection and its undo history (`ui::History`).

#### Leave room for the ids

An editor uses more ids than the one you pass. Keep the following ones free:

| Call | Ids it takes |
|---|---|
| `ui.richtext(ID, ..)` | `ID` to `ID + 5` |
| `ui.richtext_toolbar(ID, ..)` | `ID` to `ID + 149` |
| `ui.code_editor(ID, ..)` | `ID` to `ID + 15` |

#### Keys that work in both

A shared core ([`ed_core.rs`](../../../lib/ui/ed_core.rs)) gives both editors the keys of the text boxes. The caret moves
by whole visible characters (grapheme clusters).

| Keys | What they do |
|---|---|
| arrows | move the caret. Ctrl with Left or Right moves by a word. |
| Home / End, PgUp / PgDn | start and end of the line, one view up or down |
| Ctrl+A | select everything |
| Ctrl+C / X / V | copy, cut, paste |
| Ctrl+Z / Y | undo, redo |

Input methods (IME) and screen magnifiers follow the caret through `ime_pos`. Text that IBus or Wayland is still
composing is drawn at the caret. For screen readers and test scripts each editor is a `K_TEXTBOX` record.

### Rich text: show an editor

The document comes first, for example in your app's `init`. Here it is built from three paragraphs: a heading, a
line with a bold word and a list item.

```rust
self.doc = RichDoc::from_paras(vec![
    Para::new().with("Title", Fmt::default()).attrs(RA_LEFT, LS_NONE, 0, PS_H1),
    Para::new().with("Some ", Fmt::default()).with("bold", Fmt::bold()).with(" text.", Fmt::default()),
    Para::plain("an item").attrs(RA_LEFT, LS_BULLET, 0, PS_NORMAL),
]);
```

In the frame you draw a toolbar, which is optional, and the editor below it:

```rust
if ui.richtext_toolbar(ID_TOOLS, ID_ED, &mut self.doc, RTB_ALL) & EV_ACT != 0 { self.dirty = true; }
ui.next_size(-1, -1);                                             // fill the place that is left
if ui.richtext(ID_ED, &mut self.doc, 0) & EV_ACT != 0 { self.dirty = true; }
if let Some(url) = ui.richtext_link(ID_ED) { ui.open_url(&url); } // Ctrl+click on a link
```

| Call | Arguments |
|---|---|
| `richtext` | id, document, flags from [the table below](#flags-of-the-rich-text-editor) or 0 |
| `richtext_toolbar` | id of the toolbar, id of its editor, document, groups of buttons |
| `richtext_link` | id of the editor. Returns the link the user activated, once. |

`RTB_ALL` shows every group of the toolbar. For fewer, combine these:

| Group | Buttons |
|---|---|
| `RTB_HISTORY` | undo, redo |
| `RTB_STYLE` | paragraph style, font family, size |
| `RTB_CHARS` | bold, italic, underline, strike |
| `RTB_COLOR` | text and highlight colour |
| `RTB_LINK`, `RTB_ALIGN`, `RTB_CLEAR` | link, alignment, clear format |
| `RTB_LISTS` | lists and indent |

#### Load and save

```rust
let json = self.doc.to_json();           // keeps everything: for your own files
let html = self.doc.to_html();           // for other programs
let text = self.doc.to_plain();          // with list markers ("• ", "1. ")
```

Load your JSON again with `from_json`. For HTML there is `RichDoc::from_html`.

```rust
let doc = RichDoc::from_json(&saved).unwrap_or_default();
```

#### Offer fonts of your own

A font that comes with your app needs a family name. After that, documents and the toolbar can use it. Do this once,
in `init`:

```rust
let f = ui.text.load_mem(SERIF, 0);
if f >= 0 { ui.font_register("DejaVu Serif", 400, false, f as u32); }
```

`font_register` takes the family name, the weight, whether it is italic, and the font.

### Rich text: formats and editing

#### Format characters

A `Fmt` describes a run. A field that is 0 or empty takes the editor's default.

| Field | Meaning |
|---|---|
| `flags` | `RF_BOLD`, `RF_ITALIC`, `RF_UNDER`, `RF_STRIKE` |
| `color`, `bg` | text colour and highlight |
| `size` | in tenths of a point |
| `font` | a family of `font_register`, `"monospace"`, or a family that `ui.font_load` finds |
| `link` | the target of a link |

#### Format paragraphs

`attrs` sets the four properties of a `Para`, in this order:

| Argument | Values |
|---|---|
| alignment | `RA_LEFT`, `RA_CENTER`, `RA_RIGHT`, `RA_JUSTIFY` |
| list | `LS_NONE`, `LS_BULLET`, `LS_NUMBER` |
| level | 0 to 8. Bullets change by level (•, ◦, ▪), numbers too (1., a., i.). |
| style | `PS_NORMAL`, `PS_H1` to `PS_H3`, `PS_QUOTE` |

#### Change the document from code

Call the document's methods. Each call is one undo step.

| Method | What it does |
|---|---|
| `insert_text`, `insert_paras` | insert text or formatted paragraphs at the caret |
| `delete`, `split` | remove a range, start a new paragraph |
| `toggle(RF_BOLD)` | switches a flag of the selection on or off |
| `set_color`, `set_size`, `set_font` | format the selection |
| `set_link` | sets a link on the selection, or on the link at the caret. `""` removes it. |
| `set_align`, `set_style` | alignment and style of the selected paragraphs |
| `toggle_list`, `indent` | list on or off, list level |
| `undo`, `redo` | one step back or forward |
| `is_dirty`, `mark_saved` | whether there are unsaved changes, and "it is saved now" |

Without a selection, a format applies to what is typed next.

> **Note:** While you build a document you may set the attribute fields of a `Para` directly. Such a change cannot
> be undone.

#### Keys of the rich text editor

| Keys | What they do |
|---|---|
| Ctrl+B / I / U | bold, italic, underline |
| Ctrl+Shift+X | strike |
| Ctrl+Space | clear the format |
| Ctrl+K | open the flyout for a link |
| Ctrl+L / E / R / J | align left, centred, right, justified |
| Ctrl+Shift+8, Ctrl+Shift+7 | bullets, numbers |
| Tab / Shift+Tab | list level in, out |
| Ctrl+1 / 2 / 3, Ctrl+0 | headings, body text |
| Ctrl+] / [ | larger, smaller |
| Ctrl+Shift+V | paste the text only |
| Enter in an empty list item | ends the list |
| Backspace at the start of an item | makes it body text |

#### Flags of the rich text editor

| Flag | Meaning |
|---|---|
| `RT_READONLY` | the user can select and copy. A click opens a link. |
| `RT_NO_FRAME` | no frame |
| `RT_OPEN_LINKS` | the editor itself calls `open_url` for http, https and mailto links |
| `RT_TAB` | Tab inserts a tab when the caret is not in a list |
| `RT_PLAIN_PASTE` | always paste the text only |
| `RT_SPELL` | spell checking, each run in its own language, see [chapter 5](#5-widgets) |

#### Clipboard and high contrast

The editor copies text and HTML. The text has list markers when several paragraphs are copied. The HTML also holds
the exact piece as JSON in a comment, so copying from one rich text editor to another keeps every attribute. HTML
from browsers and office programs is read when you paste.

In high contrast, the colours of the system's scheme replace those of the document.

### Code: show an editor

A code editor needs a document and a highlighter, which knows the language and colours it. Set up both once:

```rust
let f = ui.text.load_mem(MONO, 0);
if f >= 0 { ui.mono_font_set(f as u32); }     // the monospace font, as for consoles
self.code = CodeDoc::from_text(&text);
self.code.tab_width = 4;                      // use_tabs = true indents with tabs
self.hl = Highlighter::for_name("main.rs");
```

Then draw the editor in every frame. `code_status` tells you where the caret is, for a status line:

```rust
ui.next_size(-1, -1);
if ui.code_editor(ID_CODE, &mut self.code, &self.hl, 0) & EV_ACT != 0 { self.dirty = true; }
let st = ui.code_status(ID_CODE);      // line / column of the caret, find matches
ui.text(TS_CAPTION, &format!("Zeile {}, Spalte {}", st.line, st.col));
```

To save, take the text back out of the document:

```rust
let text = self.code.text();
```

The editor shows line numbers, marks the current line and frames the pair of brackets at the caret. Brackets in
strings and comments do not count.

#### Choose the language

`Highlighter::for_name` finds the language by a file name, an extension or the language's name. Anything unknown
stays plain. You can also ask for a language directly:

| Language | Highlighter | Extensions for `for_name` |
|---|---|---|
| Rust | `rust()` | `rs` |
| JSON | `json()` | `json`, `jsonc`, `geojson` |
| INI | `ini()` | `ini`, `cfg`, `conf` and similar |
| TOML | `toml()` | `toml`, `lock` |
| Markdown | `markdown()` | `md`, `markdown`, `mdown` |
| JavaScript | `javascript()` | `js`, `mjs`, `cjs` |
| CSS | `css()` | `css` |
| HTML, XML, SVG | `html()` | `html`, `htm`, `xhtml`, `xml`, `svg` |
| WebAssembly text | `wat()` | `wat`, `wast` |
| JFScript | `jfs()` | `jfs` |
| no colours | `plain()` | everything else |

#### Flags of the code editor

| Flag | Meaning |
|---|---|
| `CE_READONLY` | select, copy and find only |
| `CE_NO_GUTTER` | no line numbers |
| `CE_NO_FRAME` | no frame |
| `CE_NO_FIND` | no find bar |
| `CE_NO_LINE` | the current line is not marked |
| `CE_MARKS` | keeps the column for [error markers](#show-errors-and-warnings), also when there are none |
| `CE_BREAKPOINTS` | a column for [breakpoints](#breakpoints-and-a-debuggers-line) |
| `CE_FOLDS` | keeps the column for [folding](#fold-parts-of-the-code), also when there is nothing to fold |

#### Find and replace

Ctrl+F opens the find bar and Ctrl+H the one with replace. It finds while the user types. It can match the case and
whole words only. "Alle ersetzen" replaces every match as one undo step.

To open the bar from a menu, call `ui.code_find(id, query, replace)`:

| Argument | Meaning |
|---|---|
| `id` | the editor |
| `query` | the text to look for |
| `replace` | `true` also shows the row for replacing |

#### Keys of the code editor

| Keys | What they do |
|---|---|
| Enter | new line with the same indentation. After an opening bracket it is one level deeper, and the closer of `{}` gets a line of its own. |
| a closing bracket on a blank line | goes one level out |
| Tab / Shift+Tab | indent the selected lines, or take the indent back |
| Home | first character of the line that is not blank, then column 0 |
| Ctrl+/ | line comments on or off |
| Alt+Up / Alt+Down | move the lines |
| Ctrl+C / X without a selection | copy or cut the whole line |
| F3 / Shift+F3, in the find box also Enter / Shift+Enter | next, previous match |

#### Colours and font size

| Call | What it does |
|---|---|
| `ui.code_theme()` | the colours that follow the UI: light or dark syntax colours on the colours of a text box |
| `ui.code_theme_set(Some(CodeTheme::dark()))` | fixes the colours, here to dark |
| `ui.code_font_size(pt)` | the size of the font. The default is 10 pt. |

In high contrast the editor uses the few colours of the system's scheme, with keywords in bold.

### Show errors and warnings

A message of a compiler or checker is called a diagnostic. It belongs to the document. This example checks a script
([chapter 29](#29-scripts-script-compiler-and-vm)) after every change:

```rust
if ui.code_editor(ID_CODE, &mut self.code, &self.hl, CE_MARKS) & EV_ACT != 0 {
    let d: Vec<Diag> = script::check(&self.code.text()).iter()
        .map(|x| Diag::new(x.line as usize, x.col as usize, x.end_col as usize,
                           if x.error { DIAG_ERROR } else { DIAG_WARNING }, &x.msg))
        .collect();
    self.code.set_diagnostics(&d);
    ui.repass();                       // the editor drew the old ones in this pass
}
```

The editor underlines the place with a wavy line. A marker appears in the gutter, the strip left of the text. The
pointer over either shows the message as a tooltip ("Fehler: …"), the most severe first.

#### Describe a diagnostic

`Diag::new(line, col, end_col, severity, msg)` marks a part of one line. `Diag::span` marks a part that runs over
several lines.

| Argument | Meaning |
|---|---|
| `line`, `col` | where it starts, counted from 1 as compilers print it. A column is a character, a tab is one. |
| `end_col` | where it ends. This column is no longer part of it. |
| `severity` | `DIAG_ERROR`, `DIAG_WARNING` or `DIAG_INFO` |
| `msg` | the message |

An end at or before the start marks one character. A column past the end of the line means the end of the line.

> **Warning:** The positions belong to the text as it is when you set them. If you check on another thread, compare
> `doc.revision()` before and after. Drop the result when it has changed.

#### Show the message in a status bar

```rust
let st = ui.code_status(ID_CODE);      // st.diags: errors / warnings / infos, st.diag: at the caret
if let Some(d) = ui.code_diag(ID_CODE) { self.status = format!("{}:{}: {}", d.line, d.col, d.msg); }
```

F8 moves the caret to the next diagnostic and Shift+F8 to the previous one. After the last it starts again at the
first. Without diagnostics F8 stays the window's key for the splitters.

#### Check later, not on every key

Diagnostics follow the text until you set new ones. So a check may wait for a pause in typing, and no underline
slides off its word. This holds for typing, Enter, deleting, indenting, comments, moved lines, undo and redo.

* Text before a change keeps its place, text after it shifts.
* When a part of the marked text is replaced, the diagnostic shrinks to what is left. When nothing is left, it goes
  away.
* Text typed at its edges stays outside.

These methods of the document tell where the diagnostics are now:

| Method | Result |
|---|---|
| `diagnostics()`, `diagnostic(i)` | all of them, or one, for a list of problems |
| `diagnostics_at(pos)` | those at a place |
| `next_diagnostic(pos, back)` | the next place, or the previous one |
| `diagnostic_counts()` | how many errors, warnings and infos |

#### How the markers look

| Severity | Marker |
|---|---|
| error | a filled circle with a cross |
| warning | a triangle |
| info | an "i" |

The shapes differ, so they can be told apart in high contrast and by colour-blind readers. The colours are in
`CodeTheme::diag`. `code_theme()` takes the UI's critical, warning and info colours for them.

The column for the markers is there while the document has diagnostics. With `CE_MARKS` it always stays, so the text
does not move when they come and go. For screen readers the diagnostics at the caret are a `K_TEXT` record at its
line.

### Add language services

The editor can complete words, explain them and jump to definitions. This has two sides:

* **The language answers the editor.** You implement the trait [`CodeAssist`](../../../lib/ui/code_assist.rs). Each method
  has a default that offers nothing, so write only the ones you need.
* **The app answers the user.** Going to a definition, renaming, formatting and breakpoints need your app. The
  editor reports them as events.

#### Complete words and explain them

This gives the editor JFScript's services for `.jfs` files:

```rust
struct Jfs;
impl CodeAssist for Jfs {
    fn complete(&mut self, doc: &CodeDoc, at: TextPos, _explicit: bool) -> Option<CompList> {
        let c = script::ls::complete(&doc.text(), doc.flat(at) as u32, &script::ls::CompleteCx::default());
        let items = c.items.into_iter()
            .map(|i| CompItem { label: i.label, detail: i.detail, doc: i.doc, kind: CI_FUNCTION, insert: String::new() })
            .collect();
        Some(CompList { start: doc.unflat(c.start as usize), items })
    }
    fn hover(&mut self, doc: &CodeDoc, at: TextPos) -> Option<String> {
        script::ls::hover(&doc.text(), doc.flat(at) as u32, &script::ls::CompleteCx::default()).map(|h| h.text())
    }
}
```

| Method | When the editor calls it |
|---|---|
| `complete` | a word is typed, a trigger character is typed, or Ctrl+Space is pressed (`explicit`) |
| `hover` | the pointer rests on a word, once per word and revision |
| `signature` | the caret is inside the parentheses of a call |
| `triggers` | returns the characters that open the list. The default is `.`. |

An item of the list (`CompItem`) has these fields:

| Field | Meaning |
|---|---|
| `label` | what the list shows |
| `detail` | a short text beside it, such as a signature |
| `doc` | a description, shown under the rows for the chosen item |
| `kind` | `CI_FUNCTION`, `CI_METHOD`, `CI_VARIABLE`, `CI_KEYWORD` and others: a badge with a letter in the colour of that kind |
| `insert` | the text it inserts. Empty means the label. |

#### Answer the editor's requests

Draw the editor with `code_editor_with`, which also takes the services. Then read its events:

```rust
ui.next_size(-1, -1);
ui.code_editor_with(ID_CODE, &mut self.code, &Highlighter::jfs(), Some(&mut Jfs), CE_BREAKPOINTS);
for e in ui.code_events(ID_CODE) {
    match e {
        CodeEv::Definition(p) => self.jump_to_definition(p),
        CodeEv::Rename(p) => self.ask_new_name(p),
        CodeEv::Format => {
            if let Ok(f) = script::fmt::format(&self.code.text()) {
                // one undo step
                if self.code.replace_text(&f, "Formatieren") { self.dirty = true; }
            }
        }
        CodeEv::Breakpoint(line) => self.toggle_breakpoint(line),
        _ => {} // more kinds may come
    }
}
```

| Event | What the user did |
|---|---|
| `Definition` | Ctrl+click or F12 on a word |
| `Rename` | F2 on a word |
| `Format` | Shift+Alt+F |
| `Breakpoint` | a click in the column of the breakpoints |

A rename changes many places. `apply_edits` makes them one undo step:

```rust
let edits: Vec<TextEdit> = script::ls::rename(&text, pos, "count")?.iter()
    .map(|e| TextEdit::new(doc.unflat(e.start as usize), doc.unflat(e.end as usize), &e.text)).collect();
doc.apply_edits(&edits, "Umbenennen");
```

#### How the completion list behaves

It opens while a word is typed, after a character of `triggers()`, and on Ctrl+Space. It opens once per word: when
there are no items, it stays closed until the word ends. It filters while the user types. Labels that start with the
typed part stay, and those with the same case come first.

| Keys | What they do |
|---|---|
| Up / Down, PgUp / PgDn | choose |
| Enter, Tab, a click | insert the item as one undo step. It replaces the word from `CompList::start` to the end of the word at the caret. |
| Enter after a word typed in full | breaks the line only |
| Esc | closes the list |

`ui.code_popup_item(id)` and `CodeStatus::popup` tell what the list shows.

#### How hover texts and signature help behave

The hover text shares the editor's tooltip with the diagnostics and stands below them. Separate its lines with `\n`.
Long ones are wrapped at 72 characters.

Signature help opens when `(` or `,` is typed, and on Ctrl+Shift+Space. It follows the caret and shows the current
parameter bold and underlined. It closes outside the call and on Esc.

The list and the signature help lie on the popup layer inside the window. They use the colours of the code theme,
also in high contrast.

#### Find the popups in a script or with a screen reader

| Record | What it is |
|---|---|
| `K_LIST` with the id of the editor + 14 | the completion list |
| `K_LISTITEM` | one visible row. The chosen one is selected. |
| `K_TEXT` "label – parameter – doc" | the signature help |

A script finds a row by its label and detail: `listitem:"split – s.split(sep, n)"`.

### Breakpoints and a debugger's line

Your app owns the breakpoints. The editor draws them and reports clicks as `CodeEv::Breakpoint(line)`.

| Call | What it does |
|---|---|
| `doc.set_breakpoints(&[(line, BP_ON)])` | sets all breakpoints. Each is a line, counted from 0, and a look. |
| `doc.set_exec_line(Some(line))` | marks the line where a debugger stopped, with an arrow and the colour `CodeTheme::exec_line` |
| `ui.code_reveal(id, line)` | scrolls to a line in the editor's next pass |

| Look | Drawn as |
|---|---|
| `BP_ON` | a filled circle |
| `BP_DISABLED` | a ring |
| `BP_COND` | a bar across the circle, for a breakpoint with a condition |

Breakpoints and the debugger's line follow the edits, like diagnostics.

`code_reveal` puts the line in the middle when it was not in view, and opens the folds that hide it. It leaves the
caret and the keyboard focus alone. So a debugger can show where it stopped while its toolbar keeps the keyboard.
`apps/editortest/tests/code_reveal.uis` shows this.

### Fold parts of the code

The language says which lines can be folded away. Give the ranges to the document when the text has changed:

```rust
if self.folds_rev != Some(self.code.revision()) {
    let f: Vec<(usize, usize)> = script::ls::folding(&self.code.text()).iter()
        .map(|x| (x.line as usize - 1, x.end as usize - 1)).collect();
    self.code.set_fold_ranges(&f);
    self.folds_rev = Some(self.code.revision());
}
```

A range is the first and the last line, counted from 0. The first line stays, the ones after it fold. A new range
stays folded when it starts where a folded one did.

The user folds with a click on the chevron after the line numbers, or with Ctrl+Shift+[ and Ctrl+Shift+]. From code,
`fold_all` folds or unfolds everything.

* The caret and the steps of the find bar skip folded lines.
* A "..." box after the line unfolds it.
* An edit inside unfolds the range. So does your app when it puts the caret there with `set_selection` or undo.
* When the range around the caret is folded, the caret moves to its first line.

### Colour your own language

A `Grammar` is a list of rules and a few switches. The editor tries the rules in order at every place of a line.
Make it a `static Grammar` and pass it to `Highlighter::new(&MY_GRAMMAR)`.

| Rule | What it matches |
|---|---|
| `LineComment` | from a text to the end of the line |
| `Block` | from an opener to a closer, over several lines, nested if you want |
| `Str` | a string, with escapes and over several lines if you want |
| `Words` | identifiers from a list |
| `Number`, `Punct` | numbers and single characters |
| `Custom` | whatever a function of yours recognizes |

The switches say, for example, that an identifier before `(` is a function and a capitalised one is a type.

#### Languages inside a language

| Rule | What it is for |
|---|---|
| `Rule::Interp { open, close, start }` | a string with code inside, such as `${…}` |
| `Rule::Nest { open, close, kind, inner }` | text between two delimiters that has a grammar of its own, such as an HTML tag. `close` does not count in the inner grammar's strings and comments. |
| `Rule::Element { name, tag, inner }` | an element whose content is another language, such as `<script>` |

The state at the end of a line also holds the state of the inner grammar. There is room for three levels: a page,
the template string in its script, and the code in its `${…}`.

`h.line(text, state, &mut tokens)` is the engine itself. Use it for tests or views of your own.

### What the built-in languages colour

The names `SY_...` are the kinds of token. A theme has one colour for each.

#### JFScript

| Part | Details |
|---|---|
| words | keywords, `true`, `false`, `nil` |
| numbers | `1_000`, `0xFF`, `0b101`, `1.5e-3` |
| comments | `//` and `/* */` |
| strings | escapes, and `${…}` with highlighted code. Its delimiters are `SY_META`, so their braces match as a pair. |

#### JavaScript

The grammar is `JAVASCRIPT`.

| Part | Details |
|---|---|
| keywords | never a member after a `.`, so `p.catch(..)` is a call |
| constants | `true`, `null`, `undefined`, `NaN` |
| strings | with escapes |
| regular expressions | `SY_STRING`, only where an expression may start. `a / b` stays a division. |
| template strings | over several lines. The code in `${…}` is highlighted, the delimiters are `SY_META`, braces inside count. |
| numbers | `1n`, `0x1F`, `1_000` |
| names | calls are functions, capitalised names are types |
| comments | `//` and `/* */` |

#### CSS

The grammar is `CSS`. Nested rules work, and a minified sheet gets the same colours.

| Part | Details |
|---|---|
| selectors | `.class` is `SY_TYPE`, `#id` is `SY_CONST`, `:hover` and `::before` are `SY_META` |
| at-rules | `SY_KEYWORD` |
| properties | `SY_KEY`, in blocks over several lines |
| values | numbers with units and `%`, colours such as `#fff` (`SY_NUMBER`), functions such as `calc(` and `url(`, `!important` |

#### HTML, XML and SVG

The grammar is `HTML`.

| Part | Details |
|---|---|
| tags | over several lines. Names are `SY_KEYWORD`, attributes `SY_KEY`. |
| values | `SY_STRING`, with or without quotes |
| `<!DOCTYPE>`, `<?xml?>` | `SY_META` |
| character references | `SY_ESCAPE` |
| other | comments, CDATA, a lone `<` is text |

`<script>` is highlighted as JavaScript and `<style>` as CSS. The end tag ends them whatever is still open, as in a
browser.

#### WAT, the text form of WebAssembly

The grammar is `WAT`.

| Part | Details |
|---|---|
| keywords | module fields and blocks |
| instructions | `SY_FUNC`: `i32.add`, `local.get`, `call` |
| types | value types and reference types |
| names | `$names` are `SY_META` |
| other | numbers, strings, comments with `;;` and nested `(; ;)` |

### Details

#### Large files

The editor lays out and highlights only the visible lines. It keeps the state in which each line starts and follows
`CodeDoc::changes_since`. After an edit it highlights again only until the old states agree. 100 000 lines scroll
and edit at the speed of a short file.

This also holds with 13 000 diagnostics, because only those of the visible lines are drawn. An underline is one
drawing command, however long it is. Without folding ranges a row is a line and nothing gets slower.

#### Very long lines

Minified JSON and logs often have huge lines. The editor has no soft wrap, so they scroll sideways. Of a line of 4
KB or more only the part in view is drawn.

For such a line the editor keeps checkpoints of its columns and tokens. After an edit it works them out again only
nearby, from 4 KB before the edit to where the old tokens agree again. Typing, moving the caret, selecting,
scrolling and finding stay well under a millisecond or two per pass. That holds for 100 000 characters and for a
file that is one line of 1 MB.

Some constructs look further ahead than 4 KB, such as Markdown emphasis waiting for its closer. They are right again
when the whole line is highlighted the next time. That happens when its start state or the grammar changes.

#### Testing editors

The record of a code editor is a text box, so a script can check its text. Beyond 64 KB it holds only the visible
lines. The code editor of `apps/editortest` has the id 3000:

```uis
expect #3000 text "fn main() {\n    "
click #3000
wait 1000
click #3000
```

> **Tip:** Put `wait 1000` between two clicks on the same editor. Otherwise they count as a double click.

These tests of `apps/editortest` show how it is done:

| Test | What it covers |
|---|---|
| `apps/editortest/tests/code_bench.uis` | speed with 100 000 lines |
| `apps/editortest/tests/code_longline.uis` | very long lines |
| `apps/editortest/tests/code_diag.uis` | diagnostics: hover, F8, edits, checking while typing, pictures |
| `apps/editortest/tests/code_assist.uis` | completion and signature help. `cmd 906` switches JFScript's services on for JFS. |
| `apps/editortest/tests/code_ide.uis` | folding, breakpoints and events, and the speed of 80 000 lines with 10 000 folded functions |
| `--test model` | the document models, without a window. The group `ide` is about language services. |

`editortest --test model` also compares JFScript's tokens one by one with `script::tokens`. It checks tokens and
states across lines of the four web languages, and the checkpoints of a minified page, script and style sheet.

## 29. Scripts: `script` (compiler and VM)

JFScript is the scripting language of JFNetworker. You can build it into your own app too, for example so that users
write scripts for it. The files end in `.jfs`. Since 2026-11-09 the language has a repository of its own:
[JFLibrary/JFScript](https://github.com/JFLibrary/JFScript).

### Add JFScript to an app

The crate is called `jfscript`, and you use it as `script`. Name the repository in your `Cargo.toml`:

```toml
[dependencies]
script = { package = "jfscript", git = "https://github.com/JFLibrary/JFScript" }
```

### Read about the language

The page [docs/LANGUAGE.md](https://github.com/JFLibrary/JFScript/blob/main/docs/LANGUAGE.md) describes:

* the compiler and the VM. The VM counts fuel, a limit on how much a script may run.
* the standard library and modules
* the host interface, through which a script calls your app
* the debug interface and the language services for an editor

### Edit scripts in your app

The editor's side stays in JFLib:

| What | Where |
|---|---|
| colours for `.jfs` | `Highlighter::jfs()`, see [chapter 28](#28-rich-text-and-code-editors-uirichtext-uicode_editor) |
| JFScript's language services in `ui.code_editor_with` | the example app `apps/editortest` |

### Details: one runtime

JFScript names `jflib-agent-core` from crates.io. JFLib's workspace takes that crate from itself, through
`[patch.crates-io]` in `Cargo.toml`. So `editortest` links one runtime only.

## 30. Live inspector

The inspector lets you look into a running app. Point at a widget, and it tells you what it is, which id it has and
where in the source it was built. In a development build you can also change the look of the app while it runs. You
do not have to change anything in the app for this.

| You want to | Read |
|---|---|
| open it | [Open the inspector](#open-the-inspector) |
| know what a widget is, or how to name it in a test | [Look at a widget](#look-at-a-widget) |
| find out why a frame is slow or paints too much | [Look at a frame](#look-at-a-frame) |
| try other colours, sizes, languages or styles | [Change the look of the running app](#change-the-look-of-the-running-app) |
| jump from a widget to its line of code | [Sources](#sources-where-the-app-called-a-widget) |
| see a change in the code at once | [Hot reload](#hot-reload-see-a-change-at-once) |
| use the inspector in a test script | [Script commands](#script-commands) |

Some parts only exist in a development build. `cargo` and `build_rs.py` make one unless you ask for `--release`. It
is compiled with `--cfg jfgui_dev`.

| Part | Development build | `--release` build |
|---|---|---|
| look at widgets and frames | yes | yes |
| change the look, operate widgets | yes | no, the inspector only reads |
| sources | yes | no |
| hot reload | yes, on Windows and Linux | no |

### Open the inspector

Start your app with `--inspect`:

```sh
target/debug/notes --inspect
```

A second window opens, the tool window "Inspector". Move the mouse over your app: the widget under the pointer gets an
orange outline. Press F12 to close the inspector and to open it again.

#### All ways to open it

*Armed* means that the inspector is closed, but its hot keys work. By default it is not even armed.

| Way | Effect |
|---|---|
| `--inspect` | opens it at the start |
| `jfgui_INSPECT=1` | arms it |
| `jfgui_INSPECT=open` | opens it |
| `ui.inspect_enable(true)` | arms it. With `false` it closes, and the app gets its keys back. |
| `ui.inspect_show(true)` | opens it and arms it. With `false` it closes. |
| `ui.inspect_open()` | tells whether it is open |

#### The hot keys

While the inspector is armed, **Ctrl+Shift+I** and **F12** open and close it. The app then does not get these keys.
You can choose others:

```rust
ui.inspect_keys(&[VK_F11 | MOD_CTRL << 16]);   // Ctrl+F11
ui.inspect_keys(&[]);                          // no hot keys
```

### Look at a widget

1. Point at the widget. The orange outline has a tag with the most important facts.
2. Press **Pick** ("Auswählen") in the tool window and click the widget. The click selects it and does not reach the
   app. Esc ends the pick without a choice.
3. The selected widget is outlined in blue. The tab **Widgets** shows its properties.
4. Press **Copy** ("Kopieren") to copy its script selector for a test.

#### The tag at the pointer

| Part | Example |
|---|---|
| kind | `button` |
| id | `#100`. A hashed id appears in hex, with its name from `ui.id("...")` when the frame used it. |
| label | `"Save"` |
| size | in DIP, device-independent pixels |
| states | the state flags |

#### The tab "Widgets"

The tab shows the tree of the current frame. It holds the records of every window of the app, inside the layout boxes
they were made in. Boxes without widgets are left out. Branches can be collapsed, and a selected row is highlighted in
the app.

Below the tree are the properties of the selected widget:

| Property | Meaning |
|---|---|
| kind | such as `button` |
| id | the number and the name |
| label | the text |
| rectangle | position and size, in DIP and in pixels |
| value | the value, the smallest and the largest |
| state | focused, checked and so on |
| layer | base, dialog, popup or tip |
| window | the window it is in |
| selector | how a script names it |

#### The script selector

The selector is what you write as the target of a [script command](#12-testing-always-verify). The inspector takes
the first form that works:

| Form | When |
|---|---|
| `kind:"Label"` | this names the widget alone |
| `#id` | the label is not enough |
| `X,Y` | the widget has no id. This is its centre. |

**Copy** or Ctrl+C in the inspector copies it.

#### Options of the overlay

| Option | In German | What it shows |
|---|---|---|
| **Outlines** | Umrisse | every layout box |
| **Tab order** | Tab-Reihenfolge | a number at every Tab stop, in the order in which Tab visits them |
| **Repaints** | Neu gezeichnet | the rectangles that each frame painted again, fading out |

> **Tip:** Switch on **Repaints** and use your app. A widget that repaints too much shows at once.

#### A widget is missing in the tree

A widget appears when it records itself with `ui.sem`, as every widget of the library does. A widget of your own that
is made of `hit_rect` and drawing calls has to do this itself. Call it after `behave`:

```rust
ui.sem(K_BUTTON, ID_MINE, Some("Label"), 0);   // kind, id, label, value
```

The widget dump, scripts, screen readers and the inspector all use the same records. More about them in
[chapter 19](#19-accessibility-screen-readers).

### Look at a frame

The tab **Frame** ("Bildaufbau") shows what the last frame cost:

| Value | Meaning |
|---|---|
| passes | how often the app's code ran for this frame |
| build | the time of `App::frame` |
| render | the time of drawing |
| repainted area | how much of the window was painted again |
| draw commands | their number, and the bytes of the command lists |
| widgets | their number |
| glyph cache | how full it is |

The tab **Colors** ("Farben") lists every colour of the theme with its name, the *token*.

### Change the look of the running app

Colours, sizes, font, style and language can be tried out while the app runs. This needs a development build. The app
has no function to call for it and no rules for its state. The code is in
[`ui/inspect_edit.rs`](../../../lib/ui/inspect_edit.rs).

The inspector never writes the values of the app itself, such as those of a slider, a check box or a text box. It gives
[input instead](#operate-the-selected-widget).

#### Change a colour

1. Open the tab **Colors** ("Farben") and select a token in the list.
2. Type a colour as `#RRGGBB` or `#AARRGGBB` into its box and press Enter. Or open the colour picker beside it.

The change applies to the mode in use: light, dark or high contrast. The row `T_ACCENT` sets the accent, from which the
style derives its other accent colours.

#### Change sizes, font, style and language

The tab **Appearance** ("Darstellung") has the rest:

| Setting | Notes |
|---|---|
| style | the styles the app links, see [chapter 34](#34-app-themes-and-the-style-at-run-time) |
| mode | light, dark or high contrast |
| accent | the accent colour |
| language | the columns of the app's catalogue, else German and English. The library's texts follow at once, and the inspector's too. |
| scale | the display scale of the main window. The window keeps its size in pixels, like a browser's zoom. |
| text scale | the size of all texts |
| corner radius, spacing, control height | the measures of the theme |
| font family | a font file or an installed family |
| text sizes | one for every text style |

#### Undo and reset

Every changed value is marked. Its name has the accent colour, and the list says "changed" ("geändert").

| To | Do this |
|---|---|
| take back one value | press the reset button beside it |
| see all changes | read the list **Changes** ("Änderungen"), with the old and the new value |
| take back everything | **Reset all** ("Alles zurücksetzen") |
| undo, redo | the buttons in the bar, or Ctrl+Z and Ctrl+Y in the tool window |

One drag of a slider or in the colour picker is one step (`History` with `Snapshot` steps). The changes hold until the
app ends, also when you close the inspector.

#### Keep the changes

| Button | What it does |
|---|---|
| **Save as theme** ("Als Theme speichern") | writes the app theme in use, with your changes, to a theme file |
| **Copy list** ("Liste kopieren") | copies a list with the title "What you changed" ("Das hast du geändert") |

The default for the theme file is `config://themes/inspector.theme`. A font file is written relative to the theme file.

The list holds the changed theme keys as lines of a theme file. The rest, that is style, mode, language and scales, is
written as lines of code in comments. So you can use the whole list as a theme file.

Layout and texts are changed in the code. [Hot reload](#hot-reload-see-a-change-at-once) helps with that.

#### Operate the selected widget

**Operate** ("Bedienen") in the tab **Widgets**, below the properties, sends input to the selected widget as a script
does. The matching script line is shown.

| Action | What happens |
|---|---|
| click | a click on the widget |
| drag | a drag by dx and dy from its centre |
| value | sets a slider the way a screen reader does. The widget takes it as input. |
| type | types a text into a text box: a click, Ctrl+A, the text |
| command | runs a command of the app, like `cmd ID` |

### Sources: where the app called a widget

Select a widget, and the tab **Widgets** shows its **Source** ("Quelle") below the selector: the file and the line where
the app built it, for example `apps/gallery/sec_edit.rs:66`. It works for layout boxes too. This needs a development
build and no change in the app. The code is in [`ui/inspect_src.rs`](../../../lib/ui/inspect_src.rs).

| Button | What it does |
|---|---|
| **Copy source** ("Quelle kopieren") | copies the file and the line |
| **Open in editor** ("Im Editor öffnen") | opens the file at this line |

#### Which line you see

| Widget | Line shown |
|---|---|
| widget of the library | the call in your app |
| composite widget | the call in your app, not the inner one of the library. Examples: a number box with its text box, a combo box, the rows of a menu bar or list, the buttons of `dialog_buttons`. |
| widget you build from drawing calls and `ui.sem` | the `ui.sem` line |
| widget with no call of the app around it | the call in the library. Examples: the window's own controls, the inspector's window. |

#### Choose the editor

The first editor that is set or found is used:

| Order | Where | How it is given |
|---|---|---|
| 1 | `jfgui_EDITOR` | a command line with placeholders |
| 2 | `VISUAL` | the name of a program |
| 3 | `EDITOR` | the name of a program |
| 4 | CLion, if it is installed | found by itself |
| 5 | VS Code, if it is installed | found by itself |

**`jfgui_EDITOR`** may contain these placeholders:

| Placeholder | Meaning |
|---|---|
| `{file}` | the file. Without it the file is appended at the end. |
| `{line}` | the line |
| `{col}` | the column |

Words with blanks go into `"..."` or `'...'`. Two examples of a value:

```text
code -g {file}:{line}
"C:\Program Files\...\clion64.exe" --line {line} {file}
```

**`VISUAL` and `EDITOR`** hold only a program. JFLib knows how these editors take the line:

| Editor | Arguments |
|---|---|
| `code`, `codium` | `-g FILE:LINE` |
| JetBrains IDEs | `--line N FILE` |
| `vi`, `vim`, `nano`, `emacs`, `gedit` | `+N FILE` |
| `kate` | `-l N FILE` |
| `subl` | `FILE:LINE` |
| `notepad++` | `-nN FILE` |

**Where CLion and VS Code are looked for:**

| Editor | Windows | Linux |
|---|---|---|
| CLion | `clion64.exe` in PATH, the Toolbox's `%LOCALAPPDATA%\Programs\CLion`, `%ProgramFiles%\JetBrains\CLion *` | `clion` or `clion.sh` in PATH, the Toolbox's script, the snap |
| VS Code | `code.cmd` in PATH with the `Code.exe` beside its `bin`, the install folders | `code` in PATH |

On macOS both are looked for in PATH and in `/Applications`, CLion also as the Toolbox's script.

The editor starts on its own (`plat::process::launch`). It has no pipes to the app and stays open when the app ends or
hot reload restarts it.

#### Where the file is looked for

The editor gets an absolute path. The first folder that is known counts:

1. the folder in `jfgui_SRC`,
2. the folder that holds the program's `build` folder,
3. the working folder.

#### The app may need a permission

Starting the editor means that the app starts a program. So the app's manifest `PERMISSIONS` decides, as for
`Command::spawn`:

| Manifest | What happens |
|---|---|
| no `PERMISSIONS` | the editor starts |
| a `process` rule that names the editor | the editor starts |
| an `ask process` line | the app asks. Open the source again after the answer. |
| none of these rules | refused. The inspector names the program below the source: "Die App darf … nicht starten (PERMISSIONS: process)". You can still copy the source. |

To open sources from an app with a manifest, you have two choices:

* Set `jfgui_EDITOR` to a program name and add this name to the manifest: `process code` or `ask process code`.
* Add the path that the refusal names.

The refusal is deliberate. The inspector runs in the app's process with the app's rights. An exception for development
builds would be an exception in every development run of every app.

### Hot reload: see a change at once

With hot reload you save a file, and the running app comes back with the change in it. It is at the same place as
before: the same page, the same texts, the same selection. The widgets stay compiled Rust, and your state needs no
special structure.

In the folder of your own app:

```sh
cargo jflib watch                       # Ctrl+C ends watch and the app
cargo jflib watch -p notes -- --size 800x600
```

1. `watch` builds the app and starts it.
2. You change something in the code and save.
3. `watch` builds again. This is an incremental development build.
4. The app ends, starts again and replays what you did so far.

#### Start it

```syntax
cargo jflib watch [-p PKG] [-- ARGS]
python build_rs.py watch NAME [--target win|linux] [-- ARGS]
```

The first line is for an app of your own, the second for an app of the JFLib repository.

| Argument | Meaning |
|---|---|
| `-p PKG` | the package, when the project has several |
| `NAME` | the app in `apps/` |
| `--target` | `win` or `linux`. `cargo jflib watch` always builds for the machine it runs on, as `cargo run` does. |
| `ARGS` | arguments for the app, at every start |

| Command | What it watches |
|---|---|
| `cargo jflib watch` | every file of the project's own packages |
| `build_rs.py watch` | the app's sources, its assets and build files, and the sources of every library and style crate it links |

There is no hot reload for `--release` builds.

#### When the build fails

The old version keeps running. The error appears in the console and at the top of the inspector, which opens for it
("Bau fehlgeschlagen", build failed).

#### What comes back

The app's state is not saved. Instead the app records your input and replays it after the restart, so the new code
builds the state from the same input.

| What | How |
|---|---|
| state of the app | the replay |
| position and size of the window | `window.ini` in the session folder, through `jfgui_STATE` |
| tool windows | open again when the replay opens them |
| style and text scale | `carry.ini` |
| the inspector: open or not, tab, options, selection | `carry.ini`. The selection is kept by its script selector. |

Apart from the state, all this is also kept when the app has to start afresh.

#### When the app starts afresh

Sometimes the recorded input does not fit the new code. Then the app starts without the replay.

| Reason | What happens |
|---|---|
| an event reaches another widget | The replay stops. `watch` puts the recording aside and starts the app again. |
| input that cannot be repeated | The recording is marked, and the next start is fresh. |
| you closed the app yourself | It starts afresh after the next change. |
| you start `watch` again | A new session begins. |

**An event reaches another widget** when your change moved widgets. This can be a press, a wheel turn, a release, a key
or a text. The start reports for example `diverged: a press reached #40 instead of #20` and ends with exit code 3.

**Input that cannot be repeated** is:

* a drop or a drag of another program,
* the system's file dialog,
* a drag out of the app,
* a clipboard content over 1 MiB.

#### What a replay does not know

Such parts of the state may differ after a restart:

* files that the app read or wrote,
* the network,
* the timing of background tasks,
* actions of an AI agent,
* the real clock.

#### How it works inside

A development build of `ui` (`lib/ui/hotreload.rs`) that was started with `jfgui_HOTRELOAD=DIR` records:

* every event that reaches the app, with its time: pointer, wheel, keys, text, texts of the input method, the close
  button of a window. These are the fields that `--log-events` prints.
* the size and dpi of the main window,
* whether the app has the keyboard (`UIC_ACTIVE`),
* what the app read from the clipboard.

The next start replays the recording before its first wait. The clock goes from record to record. Timers fire at their
deadlines, and animations jump. Each batch of events goes through the normal event handling.

Every event has to reach the same widget id as when it was recorded. For a pointer event this is the widget under the
pointer or the pressed one, for a key the focused one. The replay leaves the system's clipboard, file dialogs, sounds,
URLs and drags to other programs alone.

Without `jfgui_HOTRELOAD` the hooks test one flag, and nothing is recorded or read. In `--release` builds, in the
browser and on Android the flag is a constant false, and the hooks fold away.

#### The session folder

The session is in `target/jflib-watch/NAME`, in the JFLib repository in `build/<target>/hot/NAME/`.

| File | Content |
|---|---|
| `events.log` | the recorded input |
| `carry.ini` | style, text scale, inspector |
| `window.ini` | position and size of the windows |
| `replay.txt` | the report of the start |
| `build.txt` | the error of the last build |
| `ctl` | the request of `watch` that the app should end |

The program runs as a copy with the name `NAME.hot[.exe]`, in the repository `build/<target>/NAME.hot[.exe]`. So the
next build can write the real file.

When `watch` asks the app to end, it ends as with `--auto-close` and writes its placement, the recording and the carried
state. An app that does not end within 5 s is killed.

### Script commands

A [test script](#12-testing-always-verify) can use the inspector too, without a window. All commands start with
`inspect`, and `TARGET` names a widget by its label or id. A position does not work here.

```uis
# from apps/gallery/tests/inspect.uis
# remember how the main window looks
inspect snap
inspect arm

# the hot key opens it
key f12
inspect expect open
move "Standard"
inspect expect hover button:"Standard"
inspect pick

# selects; the app does not see the click
click "Standard"
inspect expect selected button:"Standard"
inspect expect selector "button:\"Standard\""
click button:"Kopieren"
inspect expect copied "button:\"Standard\""

# closed again
key f12

# renders byte for byte as at the snap
inspect expect same

# and did no work since it closed
inspect expect idle
```

The inspector's own window has the id 2147422208. With it you can use the window commands, for example
`expect window 2147422208 open` or `shot F window 2147422208`.

#### Open, select and copy

```syntax
inspect on|off|toggle|arm|disarm
inspect pick
inspect select TARGET|none
inspect tab widgets|frame|colors|look
inspect option outlines|order|dirty on|off
inspect copy
inspect snap
```

| Command | What it does |
|---|---|
| `on` | opens the inspector |
| `off` | closes it |
| `toggle` | opens or closes it |
| `arm` | switches its hot keys on |
| `disarm` | closes it and switches its hot keys off |
| `pick` | the next click into the app selects a widget |
| `select` | selects this widget, or none |
| `tab` | shows a tab: Widgets, Frame, Colors or Appearance (`look`, development builds) |
| `option` | switches the outlines, the Tab order or the repainted rectangles (`dirty`) |
| `copy` | copies the selector, like the button **Copy** |
| `snap` | remembers the picture of the main window for `inspect expect same` |

#### Check the inspector

Each of these checks follows `inspect expect`:

| Check | It holds when |
|---|---|
| `open`, `closed` | the inspector is open or closed |
| `pick on`, `pick off` | it waits for a click into the app, or not |
| `flash on`, `flash off` | repainted rectangles are shown right now, or not |
| `selected TARGET`, `selected none` | this widget is selected, or none |
| `hover TARGET`, `hover none` | this widget is under the pointer, or none |
| `selector "TEXT"` | this is the selector of the selected widget |
| `copied "TEXT"` | the clipboard holds this text |
| `idle` | the inspector did no work since it closed, or since the last check of this kind |
| `same` | the main window looks byte for byte as at `inspect snap` |
| `excluded` | the tree holds no record of the inspector's own window |

#### Change the look by script

These commands need a development build and an open inspector.

```syntax
inspect set KEY VALUE
inspect reset [KEY]
inspect undo|redo
inspect save PATH
inspect list
```

| Command | What it does |
|---|---|
| `set` | changes one value |
| `reset` | takes back this value, or all without `KEY` |
| `undo`, `redo` | one step back or forward |
| `save` | writes the app theme in use to a theme file |
| `list` | copies the list "Das hast du geändert" to the clipboard |

| `KEY` | `VALUE` | Example |
|---|---|---|
| `token NAME` | `#RRGGBB` or `#AARRGGBB`, a colour of the mode in use | `inspect set token bg #E0F0E0` |
| `accent` | `#RRGGBB` | `inspect set accent #6B4FBB` |
| `radius` | DIP, percent with `%`, or `none` for the style's own | `inspect set radius 8`, `inspect set radius 150%` |
| `spacing` | percent | `inspect set spacing 110` |
| `height` | the control height in DIP | `inspect set height 36` |
| `size STYLE` | the size of a text style in DIP, 4 to 200 | `inspect set size body 15` |
| `font` | a font file, an installed family, or `none` | `inspect set font none` |
| `mode` | `light`, `dark` or `contrast` | `inspect set mode dark` |
| `style` | a style the app links | `inspect set style kde` |
| `lang` | a language code | `inspect set lang en` |
| `scale` | the display scale of the main window in percent | `inspect set scale 150` |
| `textscale` | the text scale in percent, 50 to 300 | `inspect set textscale 130` |

The text styles are `caption`, `body`, `body_strong`, `subtitle`, `title`, `title_large` and `display`.

#### Operate the selected widget by script

```syntax
inspect do click
inspect do drag DX DY
inspect do value N
inspect do type "TEXT"
inspect do cmd ID [ARG]
```

| Command | What it does |
|---|---|
| `click` | clicks the selected widget |
| `drag` | drags from its centre by DX and DY, in DIP |
| `value` | sets the value of a slider |
| `type` | types the text into a text box |
| `cmd` | runs a command of the app. This one needs no selected widget. |

#### Check the changes

Each of these checks follows `inspect expect`:

| Check | It holds when |
|---|---|
| `changes N` | N values are changed |
| `value KEY "TEXT"` | the value is shown exactly like this in the tool window |
| `list "TEXT"` | the list of changes contains this text |
| `undo on`, `undo off` | there is a step to undo, or not |
| `redo on`, `redo off` | there is a step to redo, or not |
| `message "TEXT"`, `message none` | the last message contains this text, or there is none |

```uis
# from apps/gallery/tests/inspect_edit.uis
inspect on

# the colours in use (light)
inspect set token bg #E0F0E0
expect token bg #E0F0E0

# DIP, or 150%
inspect set radius 8
inspect expect changes 2
inspect expect value radius "8 DIP"

# the radius again as before
inspect undo

# the app theme with the changes
inspect save build/insp/edit.theme

# "Das hast du geändert" to the clipboard
inspect list

# every change back
inspect reset
inspect select #140

# a slider's value; also click, drag DX DY, type "s", cmd ID
inspect do value 75
```

#### Sources in a script

A script never starts the user's own editor. It only takes one that the script itself has set. Development builds only.

```syntax
inspect editor "COMMAND"
inspect editor none
inspect open [dry]
```

| Command | What it does |
|---|---|
| `editor "COMMAND"` | the editor of this run. Sets `jfgui_EDITOR`. |
| `editor none` | no editor |
| `open` | opens the source of the selected widget, like **Open in editor** |
| `open dry` | builds the command line and checks the permission, but starts nothing |

Each of these checks follows `inspect expect`:

| Check | It holds when |
|---|---|
| `source "PREFIX"`, `source none` | the source of the selected widget starts with this text, or it has none |
| `sources "PREFIX"` | the source of every record in the app's windows starts with this text |
| `opened "TEXT"`, `opened none` | the command line of the last opening contains this text, or nothing was opened. The check takes it, so the next one starts at nothing. |
| `note "TEXT"`, `note none` | the note below the source contains this text, or there is none |

`sources` finds widget calls of the library that were not marked: they show a line of `lib/ui`, and the check fails.

```uis
# from apps/gallery/tests/inspect_source.uis
inspect on

# a number box: the app's number_box call
inspect select #702
inspect expect source "apps/gallery/sec_edit.rs:"

# "apps/gallery/sec_edit.rs:71" to the clipboard
click button:"Quelle kopieren"
inspect editor "stub-editor --line {line} {file}"

# built and checked, nothing started
inspect open dry
inspect expect opened "stub-editor --line "

# a real start of a harmless program
inspect editor "whoami"
inspect open
```

### Details

#### What the inspector costs

Closed, it costs nothing. The runtime tests one flag, and nothing is recorded or drawn. The frames are byte for byte
those of an app without it, which `inspect expect same` and `idle` check. It is a part of `ui` (`lib/ui/inspect.rs`).

#### The overlay and your app

The overlay appears in every window of the app. It is drawn into the framebuffer after the app's commands and outside
their lists. So the app's dirty regions, the parts it paints again, stay its own. `--verify-dirty` checks the overlay
too.

#### The tool window

* It never takes the keyboard by itself. F6 and Ctrl+F6 reach it like any tool window.
* Its Esc, its close button and things dropped on it never reach the app.
* It never appears in the tree, the overlay or the pick.
* It takes one of the eight window slots (`WIN_MAX`).
* It keeps the look of the style. An app theme and a text scale that you edit do not reach it, so it stays usable. Style,
  mode and language do.

#### How a change of the look is applied

| Change | Goes through |
|---|---|
| colours, accent, measures, font, text sizes | the app theme: `ui.set_theme` over the app's own theme or none |
| mode | `theme_set`, `set_contrast` |
| style | `set_style` |
| language | `i18n::set_language_code` |
| text scale | `set_text_scale` |

#### How the source is recorded

Every public call of the library that builds a widget or a container is marked with
`#[cfg_attr(jfgui_dev, track_caller)]`. Examples are `ui.button`, `ui.textbox`, `ui.list_item`, `ui.box_begin` and
`ui.sem`.

The first statement of such a call opens a scope. While the inspector is open, the scope notes the calling line from
`core::panic::Location::caller()`. A call from inside the library keeps the app's call around it.

Closed, every scope tests one flag and nothing is stored. A `--release` build has no `#[track_caller]` and empty scopes
(`ui/inspect_src_off.rs`), so its code is the same as without the feature.

The path is the one that rustc got. `build_rs.py` makes it relative to the repository (`--remap-path-prefix`).

### Tests of the library itself

| Test | What it checks |
|---|---|
| `apps/gallery/tests/inspect.uis` | the inspector: hot keys, overlay, tree, pick, selector |
| `apps/gallery/tests/inspect_edit.uis` | changing the look, operating widgets |
| `apps/gallery/tests/inspect_edit_rtl.uis` | the same in mirrored windows at 150 % |
| `apps/themedemo/tests/inspect_edit.uis` | the linked styles, changes over an app theme |
| `apps/gallery/tests/inspect_source.uis` | sources: widget kinds, composite widgets, a menu, a dialog, a tool window, copying, the editor's command line, a missing and a real program. Closed, it stores nothing. |
| `apps/audiotest/tests/inspect_perm.uis` | a manifest without `process`: the editor is refused |
| `apps/plattest/tests/launch.uis` | `plat::process::launch`: the words arrive as given |
| `tools/tests/test_hotreload.py` | hot reload |

```sh
python tools/tests/test_hotreload.py [--quick] [--target win|linux]
```

The test suite runs only the first part of this test, the watcher with a stand-in program. The rest builds a temporary
app, records, replays, diverges and fails without a window, on Windows and Linux. The window loop runs on a Windows
desktop of its own, never on the user's screen.

## 31. SVG images and the image viewer

SVG files hold drawings as shapes, so they stay sharp at every size. JFLib reads them and shows them as pictures or
icons. The image viewer shows a photo or an SVG in a view that the user can zoom and move.

| You want to | Read |
|---|---|
| show an SVG in the UI | [Show an SVG](#show-an-svg) |
| get an SVG as a bitmap, or draw it yourself | [Turn an SVG into a bitmap](#turn-an-svg-into-a-bitmap), [Draw it yourself](#draw-it-yourself) |
| know which SVG features work | [What an SVG may contain](#what-an-svg-may-contain) |
| let the user zoom and move an image | [The image viewer](#show-an-image-the-user-can-zoom) |

[`lib/img_svg`](../../../lib/img_svg/lib.rs) reads a practical part of SVG 1.1 and SVG Tiny. It draws through the path
rasterizer of `gfx` and needs no libc.

### Show an SVG

Read and parse the file once. The result is an `Svg` that never changes, and you can draw it as often as you like:

```rust
// once: parse (UTF-8 XML; gzip data of .svgz is inflated); Err(img_core::ERR_*)
let Some(data) = plat::read_file("app://art/logo.svg") else { return };
let Ok(doc) = ui::Svg::parse(&data) else { return };
let doc = Rc::new(doc);
let (w, h) = doc.size();                     // intrinsic px: width / height, else the viewBox
```

Then show it in every frame:

```rust
ui.svg(ID_LOGO, &doc, 64, 0);                // 64 DIP wide, the height from the aspect ratio
```

The picture is drawn when the window is rendered, at the size it has on the screen. `currentColor` in the file is the
text colour of the theme, so icons follow light and dark. Screen readers get a `K_IMAGE` record with the `<title>` of the
file.

### Turn an SVG into a bitmap

This makes a bitmap of any size, also outside the UI:

```rust
let sf = doc.rasterize(256, 256, &mut img_svg::Opts::default())?;
```

`Opts::default()` has no font engine, so text is missing in the bitmap.

The runtime also registers SVG as the image format `IMGF_SVG`. So `img_core::io::load`, `load_ex` and `decode_ex` return
`.svg` and `.svgz` files as bitmaps in their intrinsic size, the size the file itself names.

### Draw it yourself

In the `Draw` of a canvas you have two ways:

```rust
doc.render_rect(g.sf, x, y, w, h, Some(g.dc.clip), &mut opts);   // into a rectangle
doc.render(sf, &matrix, clip, &mut opts);                        // through a matrix
```

| Method | Draws |
|---|---|
| `render_rect` | fits the viewBox into the rectangle, as the file's preserveAspectRatio says |
| `render` | draws the intrinsic size through any matrix, zoomed or rotated |

`Opts { color, text }` has two fields:

| Field | Meaning |
|---|---|
| `color` | the colour of `currentColor` |
| `text` | the font engine for `<text>`. Without one, text is skipped. |

To draw text with the fonts of the UI, pass `ui::SvgText { text: g.text, fonts: &fonts }`. Get the fonts with
`ui.svg_fonts()` while the frame is built, and keep them in the `Draw` object. An SVG can name these fonts:

| Font in the file | Drawn with |
|---|---|
| a family registered with `ui.font_register` | this family |
| `monospace` | the font of `ui.mono_font_set` |
| everything else | the fonts of the style |

Italic text is slanted.

### What an SVG may contain

| Area | Supported |
|---|---|
| Structure | `svg` (also nested), `g`, `defs`, `use` with `symbol`, `a`, `switch` (its first child), transforms |
| Shapes | `path` with every command and arcs, `rect` with rx and ry, `circle`, `ellipse`, `line`, `polyline`, `polygon` |
| Colours | hex, `rgb()`, `hsl()`, the 148 names, `currentColor`, opacities |
| Fill and stroke | fill-rule, width, caps, joins, miter limit, dashes |
| Gradients | linear and radial, with stops, units, transform, spread, focal point and inheritance through `href` |
| Groups and clipping | `opacity` of groups (as layers), `clipPath` |
| Visibility | `display`, `visibility` |
| Lengths | px, pt, pc, mm, cm, in, em, ex, % |
| CSS | `<style>` sheets, the `style` attribute, presentation attributes, `inherit` |
| Selectors | type, class, id and attribute, with descendant and child combinators |
| Text | `text` and `tspan`, one line per chunk: x, y, dx, dy, text-anchor, font size, weight, style and family |
| Images | `image` with `data:` URIs of the registered raster formats |

These parts are not supported. The file is drawn without them:

* `pattern`, its fallback colour is used
* `mask`, `marker`, `filter`
* text on paths and positions for single glyphs
* external files
* CSS pseudo-classes and `@media`
* animation and scripts

#### Broken and very large files

A malformed file never causes a panic. The reader forgives unclosed tags and unquoted attributes. A broken path is drawn
up to the error, and `svg.truncated()` tells you about it.

| Limit | Value |
|---|---|
| Size of a file, also after inflating | 32 MB |
| Elements | 250 000 |
| Depth | 256 levels |
| Entity references | expand once, so they cannot grow exponentially |
| `use` cycles | are cut |
| CSS | a step budget for selectors, and 128 MB of declarations that the cascade copies. Beyond it: `ERR_LIMIT`. |

Each render has limits too:

| Limit per render | Value |
|---|---|
| Element visits | 1 000 000 |
| Nesting | 64 levels |
| Work: pixels painted, layers and masks, path points | 64 per pixel drawn, at least 2^26 |

### Show an image the user can zoom

`ui.image_view` shows a bitmap or an SVG that the user can zoom and scroll. Your app keeps an `ImageViewState`:

```rust
// state: self.view = ImageViewState::default();      (fit mode at first)
let ev = ui.image_view(ID_VIEW, &mut self.view, ViewImage::Bitmap(&self.photo, self.photo_ver), 0);
// or ViewImage::Svg(&self.doc): drawn again at every zoom, only the visible part
if ev & EV_ACT != 0 {
    self.status = format!("{} %", self.view.zoom_pct());   // zoom or position changed
}
if ui.button(ID_FIT, "Einpassen") & EV_ACT != 0 { self.view.set_fit(); }
if ui.button(ID_ONE, "100 %") & EV_ACT != 0 { self.view.set_actual(); }
```

#### Read and change the view

| Field or method | Meaning |
|---|---|
| `zoom` | 1.0 is 100 %: one pixel of a bitmap on one pixel of the screen, an SVG at its intrinsic size in DIP |
| `cx`, `cy` | the point of the image in the middle of the view |
| `fit` | the zoom follows the size of the view |
| `zoom_to([x, y, w, h])` | shows this rectangle of the image |
| `zoom_by(f)` | multiplies the zoom |
| `label` | the name for screen readers. The default is the title of the SVG, or "Bild". |

The value of the screen reader's record is the zoom in percent. Another image, that is another `Rc`, starts in fit mode
again.

#### What the user can do

| Action | Effect |
|---|---|
| Wheel | zooms at the mouse pointer. The point of the image under it stays. |
| Shift + wheel | scrolls sideways |
| Drag with the left or middle button | moves the image |
| Ctrl + drag | zooms into a rectangle |
| Double click | switches between 100 % and fit |
| Scroll bars at the edges | move the view |

| Key | Effect |
|---|---|
| Arrows, PgUp, PgDn, Home, End | move the image |
| +, - | zoom in steps, from 1 % to 6400 % |
| Ctrl+0 | fits the image into the view |
| Ctrl+1 | shows 100 % |

#### Flags

| Flag | Effect |
|---|---|
| `IV_WHEEL_SCROLL` | the wheel scrolls, Ctrl + wheel zooms. For views inside pages that scroll. |
| `IV_SMOOTH` | never shows single pixels |
| `IV_NO_GRID` | no pixel grid |
| `IV_NO_BARS` | no scroll bars |
| `IV_NO_CHECKER` | no checkerboard behind transparent parts |
| `IV_TEXT_COLOR` | `currentColor` of an SVG follows the theme |

#### How bitmaps are drawn

| Zoom | Method |
|---|---|
| below 50 % | mip levels, which are smaller copies made with a 2 x 2 box |
| up to 400 % | bilinear |
| above 400 % | nearest neighbour, so that you see the pixels |
| from 800 % | with a pixel grid |

Transparent parts lie over a checkerboard, in high contrast over a plain background.

### Tests

The test app is `apps/svgtest`:

| Test | Checks |
|---|---|
| `--test unit` | 321 checks: parser, path data, transforms, gradients, clipping, CSS, the codec and malformed files. Text layout uses a font engine of boxes. |
| `gallery.uis` | every file in `apps/svgtest/fixtures`, in light, dark, high contrast and at 200 % |
| `viewer.uis`, `viewer_modes.uis` | zooming and moving by script |

The scripts of the gallery and the viewer run with `--verify-dirty`.

## 32. Markdown / HTML viewer and lists with rows of different heights

This chapter is about content that is longer than the window. The document view shows Markdown or HTML: help pages,
release notes, chat output, web pages. The list with rows of different heights shows many items of your own, such as
the messages of a chat. When all rows have the same height, use `list_begin` from [chapter 5](#5-widgets).

| You want to | Read |
|---|---|
| show a help page or release notes | [Show a document](#show-a-document) |
| know what users can do in it | [Reading with mouse and keyboard](#reading-with-mouse-and-keyboard) |
| know what a document may contain | [Which Markdown and HTML works](#which-markdown-and-html-works) |
| show pictures from the network | [Show images](#show-images) |
| let users fill in a form | [Show forms](#show-forms) |
| style an HTML page | [Style a page with CSS](#style-a-page-with-css) |
| change an HTML page from code | [Change a page from code](#change-a-page-from-code) |
| show thousands of rows of different heights | [Show a list with rows of different heights](#show-a-list-with-rows-of-different-heights) |

### Show a document

Keep an `MdViewState` for each view in your app. It holds the layout, the images, the scroll position and the
selection:

```rust
self.help = MdViewState::new();
self.help.base = String::from("app://help/");       // where relative image paths start
```

In every frame, draw the view with the text and look at what the user did:

```rust
ui.next_size(-1, -1);
let ev = ui.markdown_view(ID_HELP, &mut self.help, &self.page, 0);
if let Some(url) = ev.link {                 // a click on a link, Enter on the focused one
    if url.starts_with("#") { self.go_to(&url) } else { ui.open_url(&url); }
}
self.status = ev.hover.unwrap_or_default();   // the link under the pointer
```

You may pass the same text in every frame. The state keeps a hash of it, so it is parsed again only when it changes.

#### Three ways to give the content

| Call | Content |
|---|---|
| `ui.markdown_view(id, &mut st, text, flags)` | Markdown |
| `ui.html_view(ID_NOTES, &mut self.notes, &html, MV_NO_FRAME)` | HTML, here without a frame |
| `ui.doc_view(id, &mut st, flags)` | what you put into the state before |

For `doc_view`, fill the state once with `st.set_markdown(s)`, `set_html(s)` or `set_doc(MdDoc::markdown(s))`.
[`MdDoc`](../../../lib/ui/md_doc.rs) is the model of a document, blocks of formatted text. The views are in
[`md_view.rs`](../../../lib/ui/md_view.rs).

The view is for reading. The user can change only the fields of a form.

#### Flags

| Flag | Meaning |
|---|---|
| `MV_NO_FRAME` | no frame around the document |
| `MV_OPEN_LINKS` | the view also opens http, https and mailto links with `open_url` |
| `MV_RTL` | the document runs from right to left |
| `MV_LTR` | the document runs from left to right |

#### What the view reports

Each call returns an `MdEv` with these fields:

| Field | Meaning |
|---|---|
| `link` | the target of the link the user activated |
| `hover` | the target of the link under the pointer |
| `field` | a [form field](#show-forms) that changed, or a plain button that was pressed |
| `submit` | a form that was sent |
| `click` | the [element](#find-the-element-under-a-click) of an HTML page that was clicked |

The view never opens a link by itself. With `MV_OPEN_LINKS` it does so only after the user's click or Enter. The
rules of `open_url` for addresses and the app's `url` permission apply.

#### Methods of the state

| Method | What it does |
|---|---|
| `selection()`, `selected_text()`, `selected_html()` | what is selected |
| `select_all()` | selects everything |
| `scroll_to_block(i)` | shows a block |
| `scroll_to_end()` | goes to the end and stays there while the document grows |

`scroll_to_end` is made for chat output. A user who scrolls to the end of a long document gets the same.

### Reading with mouse and keyboard

| Mouse | What it does |
|---|---|
| drag | selects text. The view scrolls at its edges. |
| Shift + press | extends the selection |
| double click | selects a word |
| click on a link | activates it |

| Keys | What they do |
|---|---|
| Up / Down | scroll by a line |
| PgUp / PgDn, Shift+Space / Space | scroll by a view |
| Home / End | go to the start or the end |
| Tab / Shift+Tab | go through links and fields and scroll them into view. After the last one the focus leaves the view. |
| Enter, Esc | activate the focused link, drop it. The focused link has a frame. |
| Ctrl+A | select everything |
| Ctrl+C, Ctrl+Insert | copy as text and HTML |

Copied text has list markers. The cells of a table are separated by tabs, and an image becomes its alt text.

### Which Markdown and HTML works

#### Markdown

The parser follows CommonMark and adds GitHub's tables, task lists, strikethrough and bare links.

| Part | What works |
|---|---|
| headings | with `#` (ATX) or underlined (setext) |
| paragraphs, quotes | also with lazy continuation lines |
| lists | bullets, numbers with any start, tight or loose, tasks with `[ ]` and `[x]` |
| code | spans, fenced and indented blocks |
| tables | with alignment, and `\|` inside a cell |
| emphasis | by CommonMark's rules, and `~~strike~~` |
| links | inline, by reference, automatic, and bare `https://` and `www.` addresses |
| other | images, thematic breaks, hard and soft breaks, entities, backslash escapes |
| HTML blocks | read like an HTML page |
| inline HTML | `br`, `b`, `i`, `s`, `u`, `code`, `kbd`, `a href`, `img` |

#### HTML

The parser is that of the rich text editor ([chapter 28](#28-rich-text-and-code-editors-uirichtext-uicode_editor)),
with more:

| Part | What works |
|---|---|
| from `RichDoc::from_html` | headings `h1` to `h6`, paragraphs, lists, quotes, formats, colours, links |
| rules and images | `hr`, `img` with width and height |
| code | `pre`, and `code class="language-x"` for its colours |
| tables | `th`, `thead`, alignment |
| forms | see [Show forms](#show-forms) |

It does not run JavaScript. Your app can [change the page](#change-a-page-from-code) in its place.

### Show images

By default the view reads images from names such as `app://` or `data://` (the virtual file system, VFS) and from
paths. Relative ones start at `st.base`. It reads them when they are first shown.

> **Note:** The view never loads anything from the network. It shows the alt text in a frame instead, until your app
> delivers the image.

`st.images` says who supplies the images:

| Value | VFS names and paths | `http(s)` and `data:` addresses |
|---|---|---|
| `MI_LOCAL` | the view reads them | alt text. This is the default. |
| `MI_ASK` | the view reads them | your app supplies them |
| `MI_APP` | your app supplies them | your app supplies them |

Use `MI_APP` for pages from the network: then the view reads no file at all.

#### Supply images from your app

The view asks once for each address it lays out. Fetch it, and hand over the bytes when they arrive:

```rust
// once: st.images = MI_ASK (or MI_APP); in every frame:
for (addr, bytes) in self.fetched.drain(..) {        // what the app's downloads brought
    st.set_image(&addr, bytes.as_deref());           // None: failed -> the alt text stays
}
let ev = ui.html_view(ID_PAGE, &mut st, &self.html, 0);
for addr in st.image_requests() {                    // the addresses the view waits for
    self.start_download(addr);                       // (each one once)
}
```

`set_image` decodes at once, SVG through `img_svg` and the rest through `img_core`. Bytes it cannot decode count as
a failure. When bytes come outside a frame, call `set_image` and then `ui.invalidate()`.

Until the image is there, a frame of the size given in the HTML holds its place. After that the block is laid out
again, and the text you see does not move.

### Show forms

A form in HTML becomes real widgets of the library in the flow of the text. So style, high contrast, text scale,
HiDPI and a mirrored window apply to them. This also works in the HTML blocks of Markdown.

```rust
let ev = ui.html_view(ID_PAGE, &mut st, &self.html, 0);
if let Some(i) = ev.field { /* field i changed (or a plain button was pressed) */ }
if let Some(s) = ev.submit {                         // Enter in a field, a submit button
    self.navigate(&s.action, &s.method, &s.fields);
}
```

| Field of `submit` | Meaning |
|---|---|
| `s.action` | the address from the form, as written |
| `s.method` | `"get"` or `"post"` |
| `s.fields` | the pairs: `[(name, value)]` |
| `s.button` | the button that sent the form |

#### Which elements work

| Element | What is supported |
|---|---|
| `<form action method>` | the form |
| `<input>` for text | text and the other text types, `password` |
| `<input>` for choices | `checkbox`, `radio` |
| `<input>` for buttons | `submit`, `image`, `reset`, `button` |
| `<input>` without a view | `hidden` |
| `<textarea>`, `<button>` | as usual |
| `<select>`, `<option>` | one choice per list |
| `<label>` | around a field, or with `for=` and its id |

JavaScript and several choices in one list are not supported. File inputs become text fields.

#### Read and set the values

`doc.forms()` and `doc.fields()` hold what the page says, as `MdForm` and `MdField`: the kind (`MF_*`), name, first
value, label, options, size. What the user entered is in the state:

| Method of the state | What it does |
|---|---|
| `field_text(i)`, `field_checked(i)`, `field_selected(i)` | read a value. Each has a setter, such as `set_field_text`. |
| `form_data(form, button)` | the pairs a browser would send |
| `reset_form(form)` | back to the first values, like the reset button |

`form_data` contains named, enabled fields, checked boxes and radios, the chosen value of a list, and of the buttons
only the one that sends.

#### Keys in a form

| Keys | What they do |
|---|---|
| Tab / Shift+Tab | go through links and fields in reading order. A group of radios is one stop: the checked one. |
| arrows | choose inside a group of radios |
| Space | toggles |
| Enter in a text field, check box or radio | sends the form with its first submit button. When that is disabled, nothing happens. |
| Enter / Space on a button | press it |
| Esc in a text field | returns to the view |
| PgUp / PgDn on a field | scroll the view |

Password fields show dots and never copy. A screen reader gets dots too, and the protected state.

### Style a page with CSS

The view knows a subset of CSS. It takes `<style>` elements for the media screen and all, `style=` attributes, and
linked style sheets.

#### Load linked style sheets

The view reads nothing by itself, so your app fetches the text of a `<link rel="stylesheet">`:

| Call | What it does |
|---|---|
| `doc.sheet_links()` | the addresses as written, in document order, each once. Also those of links a script added. |
| `doc.set_sheet(href, Some(css))` | hands over a text. It counts where its link stands among the `<style>` elements, from the next update on. |
| `doc.set_sheet(href, None)` | takes it back |

A page without links costs nothing.

#### Selectors

These selectors work in style sheets and in the [queries](#find-elements) of your code:

| Selector | Example |
|---|---|
| tag, or any | `p`, `*` |
| id, class | `#id`, `.class` |
| attribute | `[attr]`, `[attr=v]`, also with `~=`, `\|=`, `^=`, `$=`, `*=` |
| descendant, child | `a b`, `a > b` |
| list | `h1, h2` |

Pseudo-classes and sibling combinators match nothing.

Rules apply by specificity, then by their order in the source. The `style` attribute comes above them, and
`!important` above all.

#### Properties of text

| Property | Notes |
|---|---|
| `color`, `background`, `background-color` | a link keeps the link colour unless a rule for it gives one |
| `font-weight`, `font-style`, `text-decoration` | as usual |
| `text-align` | as usual |
| `white-space: pre` | as usual |
| `display: none` | hides the element. So does the `hidden` attribute. |
| `font-family` | only `monospace`, shown as code |
| `font-size` | read, but not shown |

The properties of text are inherited. `doc.style_of(node)` tells what the rules give an element, as
`property:value;`, without what it inherits.

#### Properties of boxes

Block elements get a box around their blocks. These are `p`, `div`, `h1`, `li`, `table`, `tr` and others.

Lists (`ul`, `ol`), `nav`, `form` and `body` get one too.

`MdDoc::boxes()` lists them as `MdBox`, and `MdBlock::boxes` names those around a block.

| Property | Notes |
|---|---|
| `margin` | at the top or bottom it replaces the gap between blocks: `p { margin: 2px 0 }` sets paragraphs close |
| `padding` | grows with the text scale, like margins |
| `border` | the width in px, pt, em, or `thin`, `medium`, `thick`. Every visible style is drawn as a solid line. |
| background | lies under the blocks of the box |

Shorthands and single sides work, for a border also `-width`, `-style` and `-color`.

On the background of a box, text without a colour of its own takes one that is readable there. Fields keep the
theme's background behind them. In high contrast the page's colours and backgrounds go away, and borders take the
colour of the text.

#### What CSS does not do here

* Unknown properties, at-rules such as `@media` and `@import`, and the selectors above that match nothing are left
  out.
* There is no layout by CSS: no widths, heights, floats, flexbox, grid or positioning, no collapsing margins and no
  inline boxes.
* Left and right stay as written in a right-to-left document.
* The page's text colours stay as given, also in a dark theme.

The code is in [`rich_html.rs`](../../../lib/ui/rich_html.rs), "Style sheets".

### Change a page from code

An HTML document keeps its tree of elements ([`md_dom.rs`](../../../lib/ui/md_dom.rs)). You can change it as a script in a
web page does. The host for scripts is the app's own part. Markdown documents have no elements.

```rust
let d = st.doc_mut();                             // st: the view's MdViewState
if let Some(n) = d.select_first("#stand b") {     // tag, .class, #id, [attr=v], a b, a > b
    d.set_text(n, "3");
}
if let Some(list) = d.by_id("liste") {
    let li = d.create_element("li");
    let t = d.create_text("Neuer Eintrag");
    d.insert(li, None, t);
    let first = d.children(list).first().copied();
    d.insert(list, first, li);                    // before its first child (None: at the end)
}
for n in d.select("p.hinweis") { d.toggle_class(n, "neu"); }
```

The view takes the changes at its next frame. `st.update()` does it now.

An element is an `MdNode`, a handle that stays the same across changes. `raw()` and `MdNode::from_raw` turn it into
a number and back, for a script's objects. The handle of a freed node refers to nothing.

#### Find elements

| Method | Result |
|---|---|
| `root()` | the document itself |
| `by_id(id)` | the element with this id, from an index |
| `select(sel)`, `select_first` | all matches of a [selector](#selectors) in document order, or the first one |
| `select_in(n, sel)` | the matches inside an element |
| `matches(n, sel)` | whether an element matches |
| `parent`, `children`, `next_sibling`, `prev_sibling` | the neighbours in the tree |
| `field_of(n)` | the form field of an element |

`MdBlock::node`, `MdField::node` and `MdForm::node` lead from a block, a field or a form to its element.

#### Read an element

| Method | Result |
|---|---|
| `tag(n)` | the tag. `""` for a text. |
| `attr`, `attrs`, `has_class` | attributes and classes |
| `text_of(n)` | all its text, like `textContent` |
| `inner_html(n)` | its content as HTML |
| `alive`, `attached` | whether the node still exists, and whether it is in the document |

#### Change elements

| Method | What it does |
|---|---|
| `set_text`, `set_inner_html(n, html)` | replaces the content |
| `set_attr`, `remove_attr` | attributes |
| `add_class`, `remove_class`, `toggle_class` | classes |
| `create_element`, `create_text` | makes a node that is not in the document yet |
| `insert(parent, before, n)` | puts a node into the document, or moves it |
| `remove(n)` | takes a node out and keeps it |
| `free(n)` | deletes it |

#### Find the element under a click

`MdEv::click` names the element a click on the text hit:

| The click was | Element |
|---|---|
| on a character | the inline element around it, else the element of the block |
| beside the blocks | the root of the document |
| the end of a drag | none |
| Enter on a link | the element of the link |

The widget of a field keeps its own clicks and reports them as `MdEv::field` or `submit`. For any place in a block's
text, `MdDoc::element_at(block, byte)` finds the element.

#### What the view keeps

After a change, the user stays where they were:

* The block at the top of the view stays there.
* The selection and the focused link move with their blocks.
* What the user typed, checked or chose stays, and so does what your app set. A field nobody touched follows the
  document.
* A focused field keeps the focus when fields come or go before it.

A new document, that is `set_html` with another text, starts afresh.

### Show a list with rows of different heights

Your app builds only the rows the list asks for. Each row lies in a box, and the list measures how high it is
([`vlist.rs`](../../../lib/ui/vlist.rs)). It works like `list_begin` otherwise.

```rust
// once: self.vl = VListState::new();
ui.next_size(-1, -1);
let (first, end) = ui.vlist_begin(ID_LOG, &mut self.vl, self.msgs.len());
for i in first..end {
    ui.vlist_item_begin(i);                      // the row's box (BOX_V, the list's width)
    ui.text(TS_BODY_STRONG, &self.msgs[i].from);
    ui.text(TS_BODY | TX_WRAP, &self.msgs[i].text);
    ui.vlist_item_end();                         // measured: the rows below follow it
}
let ev = ui.vlist_end(&mut self.vl);
```

| Result of `vlist_end` | Meaning |
|---|---|
| `EV_ACT` | the selection changed |
| `EV_DOUBLE` | Enter or a double click |

#### Insert and remove rows

Tell the list when rows come or go. Then the view stays where it is, and the selection stays on its row. Here older
messages arrive at the top:

```rust
self.msgs.splice(0..0, older);
self.vl.insert(0, n);
```

| Method | What it does |
|---|---|
| `insert(at, n)`, `remove(at, n)` | n rows came or went at this place |
| `invalidate(i)`, `invalidate_all()` | measure a row again, or all of them |
| `set_height(i, dip)` | gives the height of a row, so that it is not measured |

A row whose content changed is measured again the next time it is built. You need `invalidate` only to force it.

#### Scroll from code

| Method | What it does |
|---|---|
| `reveal(i)` | scrolls a row fully into view, exactly once the rows on the way are measured |
| `scroll_to(i)` | shows a row at the top |
| `first_visible()` | the first visible row, and how many pixels of it are scrolled out at the top |
| `scroll_pos()`, `set_scroll_pos(px)` | the position in pixels |
| `total_height()` | the height of all rows |

#### Keys, mouse and records

| Input | What it does |
|---|---|
| Up / Down, PgUp / PgDn, Home / End | move the selection and scroll it into view |
| Enter | reports `EV_DOUBLE` |
| wheel, scroll bar | scrolls smoothly, drags |

| Record | Value |
|---|---|
| `K_LIST` | the selection. The largest value is the number of rows. |
| `K_LISTITEM` | one per row, with the id `id + 1 + i` |

#### How the heights are kept

Rows that were not measured yet count with `estimate`, in DIP (pixels at a display scale of 100 %). By default that
is 40 DIP at first, and then the mean of the measured rows. The first visible row is the anchor: rows above it may
change their height without moving what is shown.

The heights are in Fenwick trees, so finding a position costs O(log n). 100 000 rows scroll in about a millisecond
per frame. The document view scrolls its blocks with the same cache (`Rows`).

### Details

#### How a document is laid out

| Part | Look |
|---|---|
| headings | 2 / 1.5 / 1.25 / 1 / 0.875 / 0.85 times the text. The first two levels are underlined. |
| quotes | indented, with a bar |
| lists | bullets by depth, numbers or task boxes in front |
| code | monospace, coloured by `Highlighter::for_name` with the language of the fence and `ui.code_theme()` |
| tables | columns as wide as their cells need, wrapped to fit |
| images | their size in DIP, scaled down to the column. SVGs (`lib/img_svg`) are sharp at every size. |

Text wraps at the line breaks of `text::segment`.

#### Text from right to left

A paragraph takes its direction from its first strong character, a letter that has a direction. Hebrew and Arabic
run from right to left. `text_shape` shapes and orders them, with a fallback font that has the script.

Indents and markers follow the direction of the document. That is the direction of its first strong character,
unless `MV_RTL` or `MV_LTR` says otherwise. So a German page stays left to right in a mirrored window, and a Hebrew
one runs right to left in any window.

#### Long documents

Only the blocks in view are laid out and drawn. The result is kept per width, dpi, text scale and fonts. Scrolling
is anchored at the first visible block, so a block that is laid out for the first time never moves what is shown. 50
000 blocks scroll in about a millisecond per frame.

#### What a change of a page costs

The blocks follow the tree in `MdDoc::update()`, which the view calls every frame.

| Change | Cost |
|---|---|
| inside an element that shows one paragraph of plain text | that block alone |
| any other | all blocks again, about as much as parsing the page. Layouts of blocks that stay are kept. |

The first case also covers the formats in the text: inline elements, their attributes and classes. It does not apply
to a paragraph with links, images or fields. A change also applies the style sheets again, and so does a changed
`<style>`. Rules are indexed by the id, class or tag they need, and matching has a budget proportional to the page
and its sheets.

#### Accessibility and scripts

The view is a `K_BOX`. Its label is `st.label`, by default "Dokument", and its value is the scroll position in DIP.
Inside are the visible parts:

| Record | What it is |
|---|---|
| `K_HEADING` | a heading. The value is its level. |
| `K_TEXT` | a paragraph or code |
| `K_LISTITEM` | an item. The value is its number. |
| `K_CHECKBOX` | the box of a task |
| `K_LINK`, `K_IMAGE` | a link, an image with its alt text as label |
| `K_TABLE`, `K_ROW`, `K_CELL`, `K_COLHEADER` | a table, its rows, its cells and the cells of its head |
| `K_TEXTBOX`, `K_CHECKBOX`, `K_RADIO`, `K_COMBO`, `K_BUTTON` | a form field |

A field is named by its `<label>`, `aria-label`, `title` or placeholder. The id of its widget is
`md_field_id(view_id, i)`.

A test script selects such records as `heading:"Title"` or `link:"Docs"`. Screen readers get the headings with their
level on every platform, so a user can jump from heading to heading through the visible blocks ([chapter
19](#19-accessibility-screen-readers)).

#### Limits

Malformed input never panics and takes linear time.

| What | Limit |
|---|---|
| input | 16 MB |
| quotes and lists inside each other | 32 |
| open elements when HTML is read | 64 |
| the element tree | 256 open elements, 2^20 nodes |

The inline parser has a budget for link targets and tags. Code spans find their end through an index, and nested
images collapse as they form. The work of a query is bounded by the size of the tree. `dom_size()` gives the nodes
and bytes of the tree, for a host that limits what others write into it.

#### Tests

The app `apps/mdviewtest` shows everything of this chapter. Its scripts run with `--verify-dirty`.

| Start | Scripts |
|---|---|
| `--test unit` | the parser, limits with time measurement, the height cache, images, forms, records. The groups `dom`, `dom changes`, `dom view`, `dom cost` and `css` cover the tree and the style sheets. |
| without an option: the look | `doc_shots.uis` (light, dark, high contrast, HTML, Hebrew), `doc_rtl.uis` (mirrored window), `doc_scale.uis` (150 % text) |
| without an option: the use | `doc_links.uis`, `doc_select.uis`, `doc_keys.uis` (also 50 000 blocks), `vlist.uis` (100 000 rows) |
| `--page form` | `form_keys.uis`, `form_mouse.uis`, `form_images.uis`, `form_scale.uis` (150 %), `form_rtl.uis` |
| `--page dom` | `dom_steps.uis`, a page the app changes step by step |
| `--page css` | `css_shots.uis` (light, dark, high contrast, mirrored), `css_scale.uis` (150 %) |

## 33. Sound: streams, short sounds, the system's sounds, the microphone

An app can play a click or a chime, produce music or a tone of its own, and listen to the microphone. One module
does all of this on Windows, Linux, macOS, iOS, Android and in the browser:
[`plat::audio`](../../../lib/plat/audio.rs). You need this chapter as soon as your app should make a sound or hear one.

| You want to | Read |
|---|---|
| play a sound file or a short effect | [Play a short sound](#play-a-short-sound) |
| play the sound the system has for a warning or a question | [Play the system's sound for an event](#play-the-systems-sound-for-an-event) |
| produce sound yourself: a synthesizer, a decoder, music | [Play a stream](#play-a-stream) |
| allow or silence the sounds of an app | [Permissions](#permissions), [Turn sounds off](#turn-sounds-off) |
| test an app that plays sound | [Test sound](#test-sound) |
| record speech or show a level meter | [The microphone](#the-microphone) |
| let several people talk to each other | [Voice chat](#voice-chat) |

### Play a short sound

One call plays a WAV or Ogg Vorbis file once. The path goes through the VFS, JFLib's virtual file system, so a file
packed into the app works too:

```rust
use plat::audio::{self, Config, Stream};

audio::play_file("app://klick.wav")?;             // WAV or Ogg Vorbis through the VFS
```

`play_file` decodes the file at every call. For a sound that you play often, load it once and keep it:

```rust
let chime = audio::Sound::load("app://glocke.oga")?;   // keep it, play it often
let v = audio::play(&chime)?;                     // v.stop(), v.playing(), v.set_volume(0.3)
```

`play` returns a `Voice`, the handle of this one playback. With it you end the sound, ask whether it still plays, or
set its volume from 0 to 1. You may drop the `Voice` at once: the sound then plays on to its end.

Several sounds can play at the same time, `play` [mixes them](#the-mixer-behind-play).

#### Where a `Sound` comes from

| Call | Result |
|---|---|
| `Sound::load(path)` | a file through the VFS, WAV or Ogg Vorbis |
| `Sound::decode(bytes)` | a file in memory. Its first bytes tell which of the two formats it is. |
| `Sound::wav(bytes)` | a RIFF WAVE file in memory |
| `Sound::ogg(bytes)` | an Ogg Vorbis file in memory |
| `Sound::tone(freq, ms)` | a sine of this frequency and length |

`to_wav()` does the opposite and writes a `Sound` as a WAV file with 16-bit PCM.

| Format | What can be read |
|---|---|
| WAV | PCM with 8, 16, 24 or 32 bits and float with 32 or 64 bits, also in the extensible form |
| Ogg Vorbis | floor 1, residues 0, 1 and 2, coupling. The result matches libvorbis to 5e-5. |

> **Note:** A `Sound` holds everything decoded in memory, 10 minutes at most. An Ogg Vorbis file may have no more
> samples than 10 minutes of 48 kHz stereo, which is about 3 minutes of 5.1. Music belongs in a
> [stream](#play-a-stream).

### Play the system's sound for an event

The user has chosen sounds for warnings and questions in the system's sound scheme or theme. `ui.beep` plays the
sound for an event, and `ui.dialog_sound` does it for a dialog. Both are in
[`ui/sound.rs`](../../../lib/ui/sound.rs).

```rust
ui.beep(audio::SOUND_WARNING);
if ui.dialog_begin(ID_ASK, "Datei überschreiben?", &open) {
    ui.dialog_sound(audio::SOUND_QUESTION);       // once, as it opens
    // ...
}
```

You may call `dialog_sound` in every pass: it plays once, when the dialog has opened. It also plays only
where the system's own message dialogs make a sound. That is the case on Windows and on Linux desktops, not on
macOS, iOS and Android and not in the browser. `audio::dialog_sounds()` gives you the answer for the current system.

Without a `Ui` you call `plat::audio::sound(kind)`. The kinds and the names behind them are:

| Kind | Windows sound scheme | freedesktop sound theme (Linux) |
|---|---|---|
| `SOUND_DEFAULT` | `.Default` | `bell` |
| `SOUND_INFO` | `SystemAsterisk` | `dialog-information` |
| `SOUND_WARNING` | `SystemExclamation` | `dialog-warning` |
| `SOUND_ERROR` | `SystemHand` | `dialog-error` |
| `SOUND_QUESTION` | `SystemQuestion` | `dialog-question` |
| `SOUND_NOTIFY` | `Notification.Default` | `message-new-instant` |

[System sounds on each system](#system-sounds-on-each-system) has the rest, also for the systems without such names.

### Play a stream

A stream plays samples that your app produces while it runs. Samples are `f32` from -1 to 1. They are interleaved:
one value per channel, then the next frame. There are two ways to fill a stream:

| Open it with | How it works | Good for |
|---|---|---|
| `Stream::open_fill` | the stream calls your closure when it needs samples | a synthesizer, a tone generator, a short delay |
| `Stream::open` | your app writes samples when it has some | a decoder, a timer in the UI |

#### A stream that asks for its samples

This example plays a sine of 440 Hz:

```rust
let cfg = Config { rate: 48_000, channels: 2, latency_ms: 30, name: "Ton" };
let mut phase = 0.0f64;
let tone = Stream::open_fill(&cfg, move |buf: &mut [f32]| {
    for frame in buf.chunks_exact_mut(2) {
        let s = (0.2 * rt::x87::sin(phase)) as f32;  // (a table is cheaper)
        frame[0] = s;
        frame[1] = s;
        phase += core::f64::consts::TAU * 440.0 / 48_000.0;
    }
    true                                          // false: this was the last buffer
})?;
```

The fields of `Config`:

| Field | Meaning | `Config::new(rate, channels)` sets |
|---|---|---|
| `rate` | frames per second, 8000 to 192000 | your value |
| `channels` | 1 to 8, in the order of WAVE files | your value |
| `latency_ms` | the delay you aim for, 10 to 1000 ms, see [Latency](#latency) | 40 |
| `name` | the stream's name in the system's mixer | `""`, the app's name |

One channel is mono, two are left and right, six are 5.1 as FL FR FC LFE BL BR.

> **Warning:** The closure must not block: no locks, no files, no waiting. On Windows, Linux, macOS, iOS and Android it
> runs on the audio thread. In the browser it runs in the worker's pump, every 10 ms.

#### A stream you write into

```rust
let mut s = Stream::open(&Config::new(44_100, 2))?;   // 40 ms, the app's name

// from a timer, until everything is written (pos starts at 0)
let n = s.write(&samples[pos..]);                 // whole frames taken; s.writable() before
pos += n * 2;                                     // two channels: two samples per frame
if pos == samples.len() { s.finish(); }           // State::Ended once the ring is played
```

The stream has a ring, a buffer that your app fills and the audio thread empties.

`write` never blocks. It takes as many whole frames as fit and returns their number, so keep the rest
for the next time. `writable()` tells beforehand how many that are. `write_i16` does the same with 16-bit samples and
converts them.

A stream that runs dry plays silence and counts an underrun, see `underruns()`. After `finish()` an empty ring is
no underrun.

#### Volume, pause and stop

These calls work for both kinds of stream:

```rust
tone.set_volume(0.5);                             // ramped over one buffer, no click
tone.pause(); tone.start();                       // the queued frames stay while paused
drop(tone);                                       // closes the device stream
```

`stop()` empties the ring and the device's buffer, and `start()` plays again.

#### Latency

Latency is the time between writing a sample and hearing it. You set it with `Config::latency_ms`, and it is
split between two places:

| Kind of stream | The device's buffer | The ring |
|---|---|---|
| `Stream::open` | half, within 10 to 100 ms | the rest |
| `Stream::open_fill` | all of it, 200 ms at most | there is none |

Which value is right depends on who fills the stream:

* An app that writes from UI timers, in frames of 16 ms, wants 50 ms or more.
* A fill stream reaches 20 ms.
* In the browser, give an app with long busy frames more. A busy frame delays the pump.

`latency_ms()` measures it: what is queued now plus the device's own latency. That is WASAPI's stream latency,
PulseAudio's sink latency, Core Audio's device latency and safety offset, or the base and output latency of the
browser's AudioContext. `played()` counts the frames heard so far.

#### States of a stream

`state()` tells what a stream does right now:

| State | Meaning |
|---|---|
| `Starting` | the device is being opened. In the browser the host has not answered yet. |
| `Playing` | it plays |
| `Paused` | after `pause()` |
| `Stopped` | after `stop()`: the ring and the device's buffer are empty |
| `Ended` | after `finish()`, or after a fill that returned `false`. The device stream stops. `start()` or another `write` plays again. |
| `Blocked` | the browser waits for a user gesture, see [Sound in the browser](#sound-in-the-browser) |
| `Lost` | the device went away and there is no other. The stream plays again when one appears. |

#### When there is no sound

Without a device or a sound service `Stream::open` gives `AudioError::Unavailable`. `audio::available()` asks
beforehand. Without the app's permission the error is `AudioError::Denied`, see the next section.

### Permissions

An app with a `PERMISSIONS` manifest needs the line `audio.output` for any sound
([PERMISSIONS.md](../../../docs/PERMISSIONS.md)). List it only when your app plays sound. Without the line this happens:

| Call | Result without `audio.output` |
|---|---|
| `Stream::open`, `open_fill`, `play`, `play_file` | `AudioError::Denied` |
| `sound()`, `ui.beep` | `false`. A script sees `expect sound none`. |
| `ui.dialog_sound` | stays silent, without a question and without a record. Under `ask audio.output` too, until the line is allowed. |
| `available()` | `false` |
| stderr | shows `PERMDENY audio.output` once |

What a package needs so that sound works:

| Package | What it needs |
|---|---|
| Flatpak | `--socket=pulseaudio`, one socket for playing and recording. `tools/package.py` adds it only with `audio.output` or `audio.input`. |
| MSIX, the setup, .deb, .rpm, AppImage, Android | nothing for playing sound |

### Turn sounds off

These switches silence `ui.beep` and `ui.dialog_sound`:

| Switch | Who sets it |
|---|---|
| `ui.set_sounds(false)` | your app, for example from a setting |
| `jfgui_SOUNDS=0` | an environment variable, for one run |
| the scheme "No sounds" | the user, on Windows |
| `event-sounds` | the user, on Linux. It also applies to `plat::audio::sound`. |
| the system volume | the user, on Android |
| the alert volume | the user, on macOS. It also applies to `plat::audio::sound`. |
| the silent switch | the user, on an iPhone. It also applies to streams and `play`, except while a microphone is open. |

On Linux two variables override what the desktop says:

| Variable | Meaning |
|---|---|
| `jfgui_SOUND_THEME` | the name of the sound theme |
| `jfgui_EVENT_SOUNDS=0`, `jfgui_EVENT_SOUNDS=1` | event sounds off or on |

### Test sound

In a run without a window `ui.beep` and `ui.dialog_sound` play nothing. A script checks instead which sound the app
asked for:

```syntax
expect sound KIND|none
```

`KIND` is the last sound that one of the two asked for since the last check. The names are in
[chapter 12](#12-testing-always-verify).

`jfgui_AUDIO_DRYRUN=1` or `audio::set_dry_run` has the same effect for `plat::audio::sound`. The app prints
`sound: NAME` instead of playing, and a capture hears silence instead of the microphone.

> **Note:** Streams, `play` and `play_file` use the real output in a script too. Such a script needs the line
> `#!lock audio`.

#### The library's own tests

`apps/audiotest` is the demo: a tone generator, the chime as WAV and Ogg Vorbis, the system sounds, and a
dialog with its sound. It also holds the tests with a real output:

| Test | What it checks |
|---|---|
| `--test play` | push and fill streams, pause and stop, volume, a device change, the mixer. On Windows WASAPI loopback must hear the tones at their frequency. |
| `--test sounds` | the system sounds |
| `--test pulse` | Linux: the server lists the stream, corks it and reports its latency. Also with WSLg's server. |
| `--test silent` | the real device with silence only, see below |
| `--test hear` | by hand: the real microphone hears the device's own tones, `play` and a system sound at their frequency. A stream goes on while the microphone opens and closes. |
| `--test listen` | by hand: the microphone shows the levels of the tones that `--test play` plays on another machine beside it |
| `tests/audio_web.mjs` | Chromium and Firefox: an AnalyserNode hears the tone through the ring and through posted buffers, and the state is `Blocked` until a click |
| `tests/android_audio.py` | an emulator: audioserver plays the app's AAudio track, and the self-test passes |

`--test silent` sends zeros only and sets every volume to 0. So it runs on machines with a speaker in the room.
It works on Windows, Linux, macOS, an iPhone and the iOS simulator, and checks:

* how often and how much the device pulls, with the times
* the end, after which the device asks for no more
* pause, start, stop and a device change
* the mixer, which closes after 2 s and opens again

`plattest --test audio` needs no device. It covers WAV formats and damaged files, the ring, the resampler, Ogg Vorbis
files against their sines, the PulseAudio wire format and the sound theme.

### Differences between the platforms

#### How a stream plays on each system

| System | Interface | Details |
|---|---|---|
| Windows | WASAPI in shared mode, event-driven | a thread per stream in the MMCSS class "Audio", f32 with `AUTOCONVERTPCM` |
| Linux | the native protocol of PulseAudio over its Unix socket | a connection and a thread per stream, the cookie for authentication |
| Browser | WebAudio, an AudioWorklet per stream | [`web/audio.js`](../../../web/audio.js), see [Sound in the browser](#sound-in-the-browser) |
| Android | AAudio, shared, low latency | through the host in [`android/audio.c`](../../../android/audio.c). Its callback renders. |
| macOS | Core Audio's output unit (AUHAL) on the default output device | [`apple_audio.rs`](../../../lib/plat/apple_audio.rs), see [Core Audio on macOS and iOS](#core-audio-on-macos-and-ios) |
| iOS | the same unit as RemoteIO | the same file |

On Linux the socket is `$PULSE_SERVER` or `$XDG_RUNTIME_DIR/pulse/native`. Behind it is pipewire-pulse on current
desktops, else PulseAudio, or WSLg's server.

#### When the output device changes

A stream follows the system's default device. `device()` gives its name, and `device_changes()` counts the changes.

| System | What happens |
|---|---|
| Windows | `IMMNotificationClient` reports a new default device or an unplugged one. The stream is opened again there. `device()` is the friendly name. |
| Linux | the server moves the stream to the new default sink itself. `device()` is the sink's name. When the server is lost, the state is `Lost`, and the stream connects again every second. A server that hangs counts as none: `open` gives up after about a second. |
| Browser | the browser follows the system's output itself |
| Android | when the device is disconnected, the stream is opened again on the new default device |
| macOS | a listener on the default output device opens every stream again on the new one. `device()` is its name, such as "Mac mini-Lautsprecher". With no device the state is `Lost`, tried again every second. |
| iOS | the system routes the output itself. `device()` is the name of the route, such as "Speaker". |

#### System sounds on each system

| System | Where the sound comes from |
|---|---|
| Windows | `PlaySound` with the names of the sound scheme |
| Linux | the freedesktop sound theme as `.oga`, `.ogg` or `.wav`. `Inherits=` and `.disabled` are respected. Without a file: a generated tone. |
| Browser | generated tones |
| Android | the notification sound for `SOUND_NOTIFY`, else beeps of `ToneGenerator` on the system stream |
| macOS | the alert sound that the user chose, for every kind: macOS has no other event sounds. At alert volume 0 `sound()` gives `false`. |
| iOS | generated tones, because iOS offers an app no event sounds. The silent switch silences them. |

On Linux the name of the theme and the switch for event sounds come from `org.gnome.desktop.sound`, through the
settings portal.

#### Sound in the browser

A browser keeps an AudioContext suspended until the user has clicked or typed on the page. A stream opened
before that shows `State::Blocked`. The host listens for pointer and key events, and the first one resumes the sound.

The worklet gets its samples from a ring in a SharedArrayBuffer on pages that are cross-origin isolated. On other
pages it gets posted buffers.

Background tabs throttle the worker's timers less than the page's. A test finds the context and the nodes in
`window.jfguiAudio`, which is read-only.

#### Core Audio on macOS and iOS

* The unit takes f32 at the stream's rate and channels and converts them to the device's.
* Its render callback renders the samples. The IO buffer has the length of the device's part of the latency.
* On macOS a thread per stream starts, pauses and stops the unit.
* On iOS the app's audio session has the category Ambient. It mixes with the sound of other apps and follows the
  silent switch. It becomes active when a stream opens.
* On iOS a unit that stopped calling back is started again after 1.5 s.

### How it works inside

#### One model: the ring

A stream has a ring that the app writes into and that the platform's audio thread drains. `open_fill` is the same
stream without a ring. Its closure is called on that thread, on Apple's systems Core Audio's real-time IO thread.

There are two reasons for this model:

* The browser's sound runs in an AudioWorklet. It cannot call into the app's WASM instance, so a buffer has to
  feed it anyway.
* The ring keeps the app's code away from the real-time thread: its memory allocation, its locks and the pace of
  the UI.

#### Rate and channels

The device side always gets f32 at the stream's rate and channels. The system converts both where needed. In the
browser JFLib converts to the rate of the context itself, with a windowed sinc filter.

#### The mixer behind `play`

`play` mixes all sounds into one stream of 48 kHz stereo. Each sound is converted to 48 kHz while it plays. The
stream opens with the first sound and ends after 2 s of silence, because an idle open stream would keep the
computer from sleeping.

#### Not there yet

* Interruptions of the audio session on iOS, beyond starting the unit again.
* Output without a sound server on Linux (raw ALSA).
* The choice of an output device.
* The stream's name in Windows' volume mixer. It shows the name of the program.
* Video.

### The microphone

`Capture` records from the system's default microphone. It is a stream turned round: the platform's audio thread
fills a ring, and your app reads from it when it likes. The code is in
[`audio_capture.rs`](../../../lib/plat/audio_capture.rs).

```rust
use plat::audio::{Capture, CaptureConfig, CaptureState};

// the default microphone, 16 kHz mono, as speech for a call
let mut mic = Capture::open(&CaptureConfig { voice: true, ..CaptureConfig::new(16_000, 1) })?;
// each frame or timer:
if mic.state() == CaptureState::Denied {
    // the user said no: show how to allow it
}
let mut buf = [0.0f32; 1600];
let n = mic.read(&mut buf);                       // whole frames, 0: nothing yet; never blocks
show_level(mic.level());                          // a meter: 0 ..= 1
mic.pause(); mic.start();                         // the device stands still meanwhile
drop(mic);                                        // closes it
```

> **Note:** The microphone is open only while a `Capture` records. `pause()` and dropping it stop the device, and the
> system's own sign for a microphone in use goes out. Nothing opens the microphone before your app calls `open`.

The ring holds at least half a second. What comes while it is full is lost, and `overruns()` counts it. An app that
was busy calls `clear()` rather than hear the past.

#### Record speech for a call

`voice: true` asks the system to treat the sound as speech for a call. Where the system can, it removes the echo of the
loudspeakers, reduces noise and evens out the level. Without it the sound comes as the device gives it. JFLib has
no echo canceller of its own. [The table below](#the-microphone-on-each-system) says what each system does.

#### Get the permission

There are two hurdles before you hear anything:

1. **The manifest.** An app with a `PERMISSIONS` manifest needs the line `audio.input`
   ([PERMISSIONS.md](../../../docs/PERMISSIONS.md)). Without it `open` gives `AudioError::Denied`, and stderr shows
   `PERMDENY audio.input`.
2. **The user.** The browser, Android, macOS and iOS ask at the first capture. Windows asks nothing, but has the
   switch "Microphone access" in its settings.

While the system asks, `state()` is `Asking`. After a no it is `Denied`. A new `Capture` tries again, but the system
may remember the answer and not ask twice.

> **Warning:** A no can come in two places, and your app has to look at both: as an error of `open`, and later in
> `state()`.

| System | `open` gives `AudioError::Denied` | `open` gives `Ok`, later `state()` is `Denied` |
|---|---|---|
| Browser | never | always, also for a remembered no and on a page without https |
| Android | when the app has no activity | while the app has an activity |
| macOS, iOS | when the user had refused before | after the question |
| Windows, Linux | always | on Windows, when the user switches it off during a recording |

#### States of a capture

| State | Meaning |
|---|---|
| `Starting` | the device is being opened |
| `Asking` | the system asks the user |
| `Running` | it records |
| `Paused` | after `pause()` |
| `Denied` | the user or the system refused |
| `Lost` | there is no microphone right now. The capture goes on when one appears. |

If there is no microphone or no service when it opens, `open` gives `AudioError::Unavailable`.
`capture_available()` asks beforehand. It opens nothing and asks the user nothing.

#### The microphone on each system

| System | How it records | With another default microphone |
|---|---|---|
| Windows | WASAPI in shared mode, event-driven | the capture moves to it |
| Linux | a record stream of the PulseAudio server, also with pipewire-pulse | the server moves the stream |
| Browser | `getUserMedia` and an AudioWorklet. Needs a secure page: https or localhost. | the capture moves to it |
| Android | AAudio, with the runtime permission `RECORD_AUDIO` | opened again on the new one |
| macOS | Core Audio's input unit (AUHAL). The bundle needs `NSMicrophoneUsageDescription`, which the packagers write from `audio.input`. | the capture moves to it |
| iOS | RemoteIO. The audio session has the category PlayAndRecord while a capture is open. | the system routes it |

What `voice: true` means:

| System | What the system does |
|---|---|
| Windows | the communications category on the default communications device. The driver decides what it offers: often an echo canceller, not always. |
| Linux | the role `phone` and the wish `filter.want=echo-cancel`. PulseAudio has the module for it, PipeWire only when its own is set up. |
| Browser | its echo canceller, noise suppression and gain control |
| Android | the preset `VoiceCommunication` |
| macOS, iOS | Apple's voice-processing unit |

You cannot choose a microphone in the app yet. On Linux `$PULSE_SOURCE` names a source. The monitor of an output is
never taken by itself.

#### Test without a microphone

Tests should never open a microphone. So a capture hears silence in every headless run, with
`jfgui_AUDIO_DRYRUN=1`, and in every script that `build_rs.py test` or `cargo jflib test` starts. The variable
`jfgui_AUDIO_INPUT` decides what it hears instead of a device. Set it yourself when you start a program's own test by
hand that starts no UI: that is no headless run.

| Value | What the capture hears |
|---|---|
| `silence` | nothing |
| `tone`, `tone:HZ` | a tone with a quarter of full scale |
| a path | this WAV file, repeated. `app://...` works too. |
| `none` | there is no microphone |
| `asking` | the system is still asking the user |
| `denied` | the user said no |
| `device` | the microphone after all, also in a headless run: for an app that an agent runs with `--agent-mcp`, for example |

The library's own tests:

| Test | What it checks |
|---|---|
| `audiotest --test capture` | with fake inputs: the tone at three rates, the ring, pause, the meter, the states. On Linux also that headless runs hear silence. |
| `tests/audio_capture_web.mjs` | Chromium's fake device through the real host: the question granted and refused, the tone, the closed track. `--engines=firefox` is written but has not run yet. |
| `tests/audio_input_pieces.mjs` | the page's side of the samples, without a browser |
| `plattest --test policy`, `plattest --test permask` | the permission refused and asked for |
| `tests/pulse_capture.py` | Linux: the record stream against a PulseAudio server that the script makes up. It covers the tone, cork, a moving source (also to a monitor), a killed stream, the refusals, and a server that hangs. |

> **Warning:** Only an iPhone's capture has been heard with a real microphone so far. On Windows, Android and macOS it
> has only been built, on Linux it ran against the script's server.

### Voice chat

When several people talk to each other, [`lib/voice`](../../../lib/voice/README.md) does the work between the
microphone, the connection and the loudspeakers. Each client has a `voice::Chat`, the server has a `voice::Relay`.
Neither has I/O or a clock: samples and messages go in and out of plain functions. So any connection can carry them.

#### In the client

```rust
use voice::{Chat, ChatConfig, Everyone, Relay, RelayConfig, Talk};

let mut chat = Chat::new(ChatConfig { talk: Talk::Voice, ..ChatConfig::DEFAULT }); // or Push, Open
chat.connect(true);                              // connected; true: the connection is encrypted
// each step: the server's messages, the microphone, what to send, the loudspeakers
let own = !chat.message(&data, now_ns);          // not the voice chat's: the app's own message
chat.record(&microphone);                        // 16 kHz, mono (Capture at voice::RATE)
while let Some(m) = chat.take_out() {
    // m.reliable: send_reliable(&m.data), else send(&m.data)
}
chat.play(&mut loudspeakers);                    // 16 kHz, left and right (Stream at voice::RATE)
while chat.poll(now_ns).is_some() {}             // who began or ended to speak: use or drop the events
for s in chat.speakers() {
    // s.peer, s.speaking, s.level: the list in the window
}
```

`Talk` decides when the microphone's sound goes out: while a key is held (`Push`), while somebody speaks (`Voice`) or
always (`Open`). `wants_microphone()` says when the microphone is needed at all.

For each speaker there are `set_volume`, `mute`, `set_filter` and `place(peer, left, right)`. `place` takes the two
gains that `game::audio::gains` computes for a figure in a game's world.

#### In the server

The relay knows who is in which room. Who hears whom is a trait that you can implement. `Everyone` means all of the
room.

```rust
let mut relay = Relay::new(RelayConfig::DEFAULT);
relay.join(conn, peer, room, true);
relay.message(conn, &data, now_ns, &mut Everyone);
while let Some(m) = relay.take_out() {
    // send m.data to m.conn
}
```

#### What to keep in mind

* **One connection is enough.** It carries the voices beside your app's own messages and beside the netcode of
  `lib/game` (`game::net::link::serve_with`, `NetLink::pump_with`). A voice message begins with `V`.
* **Use a thread of its own** when people should hear each other while the window is minimized.
  [`apps/voicechat`](../../../apps/voicechat/README.md) does that, with the whole room in one file
  ([`room.rs`](../../../apps/voicechat/src/room.rs)).
* **Speech goes only over an encrypted connection.** Netchan seals what goes over UDP, a WebSocket needs `wss://`.
  Without encryption neither side sends speech, unless both set `allow_plain`.
* **It is not encrypted end to end.** The server passes speech on without decoding or keeping it.

[VOICECHAT.md](../../../docs/VOICECHAT.md) (in German) has the model, the codec, the wire format, the limits and the
measurements. The tests are in `apps/voicetest` and use computed speech.

## 34. App themes and the style at run time

You want your app to have its own colours, corners, spacing and fonts, but not write a whole style? Use an app
theme. It lies over the active style, comes from a small file or from code, and takes effect on the next frame. An
app can also link several styles and switch between them while it runs.

[STYLES.md](../../../docs/STYLES.md) describes the whole format and how the styles read it. The code is in
[`ui/theme_app.rs`](../../../lib/ui/theme_app.rs).

### Give the app its own look

Write a theme file and put it into the app's assets:

```ini
# app://themes/ocean.theme (apps/themedemo/assets/themes)
[theme]
name = Ozean
[light]
accent = #0F7B8A
bg = #EAF3F5
text = #0B2A33
[dark]
accent = #4FC3D1
bg = #0E1E24
[metrics]
radius = 8
spacing = 110%
control_height = 36
[text]
body.size = 15
subtitle.weight = bold
```

Then load it. The path can also be a file of the user in `config://`:

```rust
// a theme file of the app (apps/NAME/assets/themes/...) or of the user (config://)
match ui.load_theme("app://themes/ocean.theme") {
    Ok(()) => {}
    Err(e) => self.error = e.to_string(),   // "Zeile 5: „#12345“ ist keine Farbe (#RRGGBB oder #AARRGGBB)"
}
```

To try a theme without changing the app, start it with `--theme-file PATH`. It is applied after `App::init`.

#### What a theme file can set

| Key | What it changes |
|---|---|
| any `T_*` colour token, written `bg`, `text`, ... | the colour. `[light]` and `[dark]` set one of them, `[colors]` both, `[contrast]` high contrast. |
| `accent` | the accent colour. The style derives its shades from it. It wins over the app's and the system's. |
| `radius` | rounded corners that are not pills: `8` DIP or `150%` |
| `spacing` | padding of boxes and gaps, in percent |
| `control_height` | height of buttons, text boxes, combo boxes, drop-down and split buttons. It grows with a text scale above 100 %. |
| `body.size`, `subtitle.weight`, ... | size, line height and weight of each text style |
| `family` | a font family: a font file next to the theme, a VFS path, or an installed family |
| `family.axes` | axis values of a variable family, for example `family.axes = wdth=87.5, opsz=12` |

With a variable family, the faces for 400, 600 and 700 come from its `wght` axis. This also holds for a file, which
otherwise would get a synthetic bold. Without a value of its own, `opsz` follows 11 pt. The
axes are explained in [chapter 11](#11-styles-theme-fonts).

Whether the app is light, dark or in high contrast stays the choice of the app and the user. The theme only has
colours for each.

### Edit a theme in the app

Start from the active theme, change something, and apply it live:

```rust
use ui::theme::{Radius, Theme, THEME_DARK, THEME_LIGHT};

// an editor: start from the active theme, change a token, apply it live, save it
let mut th = ui.app_theme().cloned().unwrap_or_default();
th.name = String::from("Eigenes");
th.accent[THEME_LIGHT] = Some(0x6B4FBB);                 // the style derives its accent ramp
th.colors[THEME_DARK][(T_BG / 4) as usize] = Some(0xFF17_2029);
th.radius = Some(Radius::Dip(8));
th.spacing = 110;                                        // percent: box padding and gaps
th.control_height = 36;                                  // DIP: buttons, text / combo boxes
th.text[TS_BODY as usize].size_fx = Some(15 << 8);
ui.set_theme(&th)?;                                      // a font that cannot be loaded: Err, theme stays
th.save("config://themes/eigenes.theme");                // the text of a theme file (to_ini)
ui.clear_theme();                                        // the style's own look again
```

#### When a theme is wrong

An error names the line and comes in the language of the UI (`ThemeError { line, msg }`). A broken file or a missing
font leaves the previous theme as it was. Without a theme, the app looks exactly like the style, to the pixel.

### Switch the style at run time

`build_rs.py` links every style crate `style_NAME` that the sources name. Tell the UI about them, then switch by
name:

```rust
// several styles: build_rs.py links every style_NAME the sources name
ui.styles_add(&[&style_winui::STYLE, &style_classic::STYLE, &style_kde::STYLE]);
let names = ui.style_names();                            // the app's own style first
ui.set_style("kde");                                     // tokens, fonts, metrics, painters
```

`set_style` replaces tokens, fonts, metrics and the code that paints the widgets. It also replaces the embedded fonts
(`FONT_REG` to `FONT_ICON`) for the whole process. Fonts the app loaded itself keep their ids.

> **Note:** Some values of a style are fixed, and a theme cannot change them. Examples are the grey 3D face and the
> bevels of `classic`, which come from its palette and not from tokens, title bar fonts, and paddings inside a widget.

### Use themes in test scripts

| Command | What it does |
|---|---|
| `theme file PATH` | applies a theme file |
| `theme none` | removes the theme |
| `style NAME` | switches the style |
| `expect theme "NAME"` | this theme is active. `expect theme none`: no theme. |
| `expect theme error "TEXT"` | the last theme file gave this error |
| `expect style NAME` | this style is active |
| `expect token NAME #RRGGBB` | a token has this colour |
| `expect pixel X Y #RRGGBB` | a pixel has this colour |
| `expect same FILE.png` | the same pixels as an earlier shot |
| `expect TARGET rect * * * 36` | the rectangle of a widget, here only its height |

The syntax of scripts is in [chapter 12](#12-testing-always-verify).

### Try it out

`apps/themedemo` shows all of this on its page "Darstellung". You choose the style, light, dark or system, high
contrast and two sample themes. An editor changes accent, background, corners, spacing, control height, text size
and a system font live. It saves to `config://themes/eigenes.theme` and loads a theme file by its path. A preview
shows the common widgets.

`build_rs.py` passes the extra style crates on every target. The app is built and tested on Windows and Linux.

| Test | What it checks |
|---|---|
| `tests/themes.uis` of `themedemo` | tokens, pixels and rectangles of both themes in light, dark and high contrast, back to the same pixels, all four linked styles with and without a theme, broken files, the editor, save and load |
| `tests/text150.uis` of `themedemo` | the same app at 150 % text |
| `apps/gallery/tests/themes.uis`, `themes150.uis` | the sample themes and a font family from files over the gallery. They hold in the builds of every style. |
| `uitest --only themes` | the format, the errors with their lines, the text form, `Ini::items` |

## 35. Windows inside an area, a taskbar and full screen

Some apps host programs or documents of their own: a small desktop inside a window, or an IDE with editor windows.
JFLib gives them windows inside an area of the app's window, with title bars, moving, resizing, snapping and a
taskbar. This chapter also shows how a window fills the whole screen.

| You want to | Read |
|---|---|
| show windows inside an area | [Show windows in an area](#show-windows-in-an-area) |
| know what users can do with them | [What the user can do](#what-the-user-can-do-3) |
| control the windows from code, save the session | [Control the windows from code](#control-the-windows-from-code) |
| add a taskbar | [Add a taskbar](#add-a-taskbar) |
| fill the whole screen | [Full screen](#full-screen) |

### Show windows in an area

The library draws the windows, and your app fills them. It works like the docking area of
[chapter 15](#15-data-views-and-app-shells). The code is in [`ui/desk.rs`](../../../lib/ui/desk.rs).

Your app keeps two things: `desk`, a `DeskState` with the places of the windows, and a list of what is open.

```rust
// state: desk: DeskState (DeskState::new(), desk.set_reserve([0, 0, 0, 40]) for a taskbar
// inside the area), progs: Vec<Prog> (the open programs with their key, title and icon)
let wins: Vec<DeskWin> = self.progs.iter().map(|p| DeskWin::new(p.key, &p.title, p.icon).min(240, 120)).collect();
ui.next_size(SIZE_FILL, SIZE_FILL);
ui.desk_begin(ID_DESK, &mut self.desk, &wins);
while let Some(key) = ui.desk_next(&mut self.desk) {
    // the window's content: a vertical box that clips, emitted from the back to the front
    if let Some(p) = self.progs.iter_mut().find(|p| p.key == key) {
        p.draw(ui);
    }
}
ui.desk_taskbar_begin(ID_DESK); // takes the reserved strip at the area's bottom
ui.button(ID_START, "Start"); // the app's own items before ...
ui.desk_taskbar(ID_DESK, &mut self.desk, 0);
ui.text(TS_CAPTION, &self.clock); // ... and after the window buttons
ui.desk_taskbar_end();
for ev in ui.desk_end(&mut self.desk) {
    if let DeskEv::Close(key) = ev {
        self.progs.retain(|p| p.key != key); // or ask "save changes?" first
        self.desk.forget(key);
    }
}
```

Step by step:

1. `desk_begin` gets the list of open windows, new in every frame.
2. `desk_next` gives you one window after the other, and you draw its content. Minimised windows are left out. The
   order is from the back to the front, so the topmost window is drawn last and takes the pointer.
3. The [taskbar](#add-a-taskbar) is optional.
4. `desk_end` tells what the user did.

#### Describe a window

`DeskWin::new(key, title, icon)` describes one window. The key belongs to your app. It must stay the same and must
not be 0. Two calls set sizes in DIP, without the title bar:

| Call | Meaning |
|---|---|
| `.min(w, h)` | the smallest size of the content |
| `.size(w, h)` | the first size of the content |

`.flags(DWF_*)` changes what the window can do:

| Flag | Effect |
|---|---|
| `DWF_NOCLOSE` | no close button |
| `DWF_NOMIN` | no minimising |
| `DWF_NOMAX` | no maximising |
| `DWF_FIXED` | no resizing, no maximising, no halves |
| `DWF_MAXIMIZED` | a new window starts maximised, for an IDE for example |
| `DWF_NOTASK` | no button in the taskbar |

A key that the state does not know yet is a new window. It is cascaded from the top left, comes to the front and becomes
active. To bring a window forward that is already open, call `desk.activate(key)`.

#### React to what the user did

`desk_end` returns a list of events. The events of the taskbar come with the next `desk_end`.

| Event | When it comes |
|---|---|
| `DeskEv::Close` | the close button, the menu or the taskbar asked to close. Your app decides. |
| `Activate` | the window became the active one |
| `Move`, `Resize` | the user let go after moving or resizing |
| `State` | the window was minimised, maximised, restored or snapped |

### What the user can do

#### With the mouse

| Action | Effect |
|---|---|
| Press anywhere on a window | brings it to the front |
| Drag the title bar | moves the window. A maximised or snapped one comes back to its size under the pointer. The edges stick to the edges of the area. |
| Drag it until the pointer is at the left or right edge | fills that half. A preview shows where. |
| Drag it until the pointer is at the top edge | fills the whole area |
| Drag an edge or a corner | resizes the window, down to its minimum |
| Double click on the title bar | maximises or restores |
| Click the icon, right click on the title bar | opens the menu: Wiederherstellen, Minimieren, Maximieren, Schließen |
| Esc while dragging | cancels the drag |

The grips for resizing reach 4 DIP outside the frame, and at the corners they are squares of 12 DIP. Maximised windows
fill the area without the reserved strip. When the area shrinks, every window keeps its title bar and 64 DIP inside. Its
place in the state does not change.

#### With the keyboard

These keys work while the focus is inside the area, or nowhere:

| Key | Effect |
|---|---|
| Alt+F6 | the next window. The active one goes to the back. |
| Alt+Shift+F6 | the previous window |
| Alt+F10 | maximises or restores the active window |
| Alt+F9 | minimises it |
| Alt+- | opens its menu |

None of them clashes with the code editor or the text boxes. On GNOME the shell may keep Alt+F6 and Alt+F10 for
itself. For other keys, bind `DeskState::cycle`, `toggle_max` and `minimize` to commands of your own.

#### Where the focus goes

The content of the active window gets the keys. When a window becomes active, the focus returns to the widget
that had it last, else to the first Tab stop. Tab never enters the windows behind, because their widgets are no
Tab stops.

Each window is a pane for F6. When the focus arrives in a window behind, that window comes to the front. This
happens through F6, a screen reader or `focus(id)`.

### Control the windows from code

`DeskState` is plain data, and you can change it at any time:

| Call | What it does |
|---|---|
| `activate(key)` | brings the window to the front and makes it active |
| `minimize`, `maximize`, `restore` | as the user would |
| `toggle_max` | maximises or restores |
| `snap(key, DW_LEFT)`, `snap(key, DW_RIGHT)` | fills a half. `0` instead brings it back to its place. |
| `cycle` | the next or previous window |
| `set_rect` | sets the place of a window |
| `forget` | removes a closed window from the state |
| `reset` | forgets all windows |
| `set_reserve` | keeps a strip free, for a taskbar. It is not saved. |

And these calls ask it:

| Call | Answer |
|---|---|
| `order` | the windows from the back to the front |
| `active` | the active window |
| `state` | the bits `DW_MAX`, `DW_MIN`, `DW_LEFT`, `DW_RIGHT` |
| `rect` | the place of a window |
| `contains` | whether the state knows a window |

Places are logical: DIP from the start corner of the area. A mirrored window (RTL) shows them mirrored, with the
buttons of the title bar at the left.

#### Save the session

`save()` turns the state into text, and `load(text)` reads it back. The windows stand from the back to the front:

```syntax
desk 1
win KEY X Y W H STATE
active KEY
```

### Add a taskbar

`desk_taskbar` shows one button per window, with icon and title, in the order of the `DeskWin` list. The active
window's button is pressed, those of minimised windows are dimmed. A start menu, a clock or a tray are your own items
around it, as in [the example](#show-windows-in-an-area).

| Action | Effect |
|---|---|
| Click | activates the window. A minimised one comes back as it was. |
| Click on the active window's button | minimises it |
| Right click, menu key | opens the window's menu |
| Tab, then arrow keys | all buttons are one Tab stop, the arrows move inside |

What does not fit goes into a menu "Weitere Fenster" at the end. The active window always stays in the row. The
flag `DTB_ICONS` shows icons only.

### Full screen

`ui.window_fullscreen(id, on)` puts a window over its whole monitor, without a frame. With `false` it goes back to
its place and frame. The `id` is 0 for the main window, else the id of a tool window.

`window_state(id) & UWS_FULLSCREEN` tells the state at once.

#### Bind F11

The library binds no key for full screen. F11 is the usual one, and your app puts it into the command table:

```rust
Command::new(CMD_FULL, "Vollbild", 0, 0, VK_F11, 0)
```

In `App::command` you then switch:

```rust
ui.window_fullscreen(0, ui.window_state(0) & UWS_FULLSCREEN == 0)
```

Esc stays your app's key too. Leave full screen with it only where nothing else wants Esc.

#### When the system or the user changes it

The platform or the user can leave or enter full screen without your app. The state follows, and
`App::command(UIC_FULLSCREEN, id)` arrives.

#### What happens to the title bar

* A tool window drops its library title bar and border while it fills the screen.
* The library's title bar of the main window goes too (Wayland without decorations).
* An app with `AF_CUSTOM_TITLEBAR` leaves its own title bar out while `UWS_FULLSCREEN` is set.

#### Full screen on each system

| System | How it is done |
|---|---|
| Windows | a borderless popup over the monitor. The placement and the style come back afterwards. |
| macOS | the window's own `toggleFullScreen:` |
| Linux, X11 | `_NET_WM_STATE_FULLSCREEN` |
| Linux, Wayland | `xdg_toplevel.set_fullscreen`. The states of the configure event report it. Tool windows drawn inside their owner (`WST_CHILD`) do nothing. |
| Browser | the Fullscreen API. It needs a click or key that has just happened. Otherwise the browser refuses, and `UIC_FULLSCREEN` reports it. |
| Android, iOS | nothing happens, the app has the whole screen already |

> **Note:** A window manager may ignore the request without a word. Then `UWS_FULLSCREEN` stays as the app asked. This was
> seen with WSLg right after a maximise.

### Details

#### Screen readers

* Each shown window is a dialog with its title as the name. A maximised one has " (maximiert)" after it. The active
  window is selected.
* The buttons of its title bar ("Minimieren: Editor" and so on) and its content hang inside it in the tree. This
  is also so where a window above covers them, because the records are scoped by their order (`a11y.rs`).
* Minimised windows are named in the taskbar, with " (minimiert)".

#### Drawing and styles

A moved window redraws only the cells it left and the ones it covers. A style can replace these painters of
`StyleShell`:

| Painter | Draws |
|---|---|
| `desk_bg` | the background of the area |
| `desk_window` | shadow, surface and frame of a window |
| `desk_titlebar` | its title bar |
| `desk_button` | the buttons in it, by default the style's caption buttons |
| `desk_snap` | the preview while snapping |
| `taskbar` | the taskbar's surface |
| `taskbar_button_size`, `taskbar_button` | the size of a taskbar button and the button |

The stock painters use the theme's tokens. In high contrast they draw no shadows, frames of 2 px, and the active window in
the accent colour. NetLab has painters of its own. The sizes come from the style's `SM_WIN_TBH_DIALOG`,
`SM_CAP_W_TOOL`, `SM_WC_TITLE_PAD`, `SM_GRIP_CORNER` and `SM_CAP_LEFT`.

#### Tests

A run without a window records the full screen state. In a script you check and change it:

```uis
expect window main fullscreen

# the platform changed it: UIC_FULLSCREEN
system fullscreen off
expect window main windowed
```

`expect window` also takes the id of another window, and `system fullscreen on` or `off` can be followed by one.

The library's own tests are in `apps/desktest`. Each script has one topic, and all run with `--verify-dirty`:

```text
tests/move.uis      resize.uis   maxmin.uis   keys.uis         snap.uis   taskbar.uis
tests/shrink.uis    save.uis     rtl.uis      fullscreen.uis   a11y.uis   shots.uis
```

`desktest --check-fullscreen` checks the platform with real windows on Windows, X11 and Wayland.
`tests/fullscreen_web.mjs` does it for the browser's Fullscreen API.

## 36. Sensors and location: `plat::sensors`

Phones and tablets know how they are held, where north is and where on earth they are. `plat::sensors` gives your app
these values, for a spirit level, a compass or a map. It works on Android, on iOS and in the browser. On Windows, Linux
and macOS every sensor is `Unavailable`.

### Read the motion sensors

This page starts two sensors and shows how the device is held:

```rust
use plat::sensors::{self, SENSOR_GRAVITY, SENSOR_MAGNET, SENSOR_ROTATION};

// on opening the page (dropping the guard stops them)
self.watch = Some(sensors::watch(SENSOR_GRAVITY | SENSOR_MAGNET | SENSOR_ROTATION));

// App::frame: the latest values
if let Some(a) = sensors::attitude() {
    let heading = match a.heading {
        Some(h) if a.absolute => format!("{h:.0}"),       // from north
        _ => String::from("Kein Kompass"),
    };
    ui.text(TS_BODY, &format!("{:.1} {:.1} {heading}", a.pitch, a.roll));
} else {
    ui.text(TS_BODY, "Keine Lage");                       // no sensor, or no reading yet
}

// App::command: UIC_SENSOR with the SENSOR_* bits, UIC_LOCATION with the state: a new frame
fn command(&mut self, ui: &mut Ui, id: u32, _arg: u32) -> bool {
    if id == UIC_SENSOR || id == UIC_LOCATION {
        ui.invalidate();
        return true;
    }
    false
}
```

1. `watch` starts the sensors that the page needs. They run as long as you keep the returned guard.
2. `state` tells whether the device has a sensor and whether it runs. A missing sensor is no error.
3. `attitude` turns the readings into angles. The heading comes from `SENSOR_ROTATION`, or else from gravity and
   `SENSOR_MAGNET`. The browser has no magnetic sensor, so ask for both.
4. A new reading wakes the UI thread and arrives as `UIC_SENSOR`. You never have to poll.

Nothing runs without a guard. Several guards for the same sensor are counted, and the last one stops it.

#### Choose the sensors

| Constant | What it measures | Unit |
|---|---|---|
| `SENSOR_ACCEL` | acceleration, gravity included | m/s² |
| `SENSOR_GRAVITY` | gravity alone | m/s² |
| `SENSOR_GYRO` | how fast the device turns | rad/s |
| `SENSOR_MAGNET` | the magnetic field | microtesla |
| `SENSOR_ROTATION` | how the device is turned in the room | a unit quaternion from the device's axes to east, north, up |

The axes are those of the device: x points to the right of the screen, y to its top, z out of it. When the device
lies flat with the screen up, gravity is z = +9.81.

#### Get angles: `sensors::attitude()`

| Field | Meaning |
|---|---|
| `pitch`, `roll`, `side` | the tilt in degrees |
| `heading` | 0 to 360 degrees, clockwise from north, or from where the device pointed at the start when `absolute` is false. It is where the top points when the device lies flat, and where the back points when it is upright. |
| `absolute` | whether the heading really starts at north |
| `up` | the direction away from the earth, in the device's axes |

The function uses what runs:

| Value | Source, in this order |
|---|---|
| gravity | the gravity sensor, the rotation estimate, the accelerometer |
| heading | the rotation estimate, otherwise gravity and the magnetic field |

`sensors::attitude_of` computes the same from values you give it.

#### Get the raw reading: `sensors::read(bit)`

| Field | Meaning |
|---|---|
| `v` | x, y, z. For the rotation a quaternion. |
| `accuracy` | 0 to 3, from unreliable to high |
| `absolute` | for the rotation: its zero is north |

#### Check the state: `sensors::state(bit)`

| State | Meaning |
|---|---|
| `Off` | nobody asked for the sensor |
| `Waiting` | started, no reading yet |
| `Running` | readings arrive |
| `Paused` | the app is in the background |
| `Denied` | the `PERMISSIONS` file or Safari's question refused it |
| `Unavailable` | the device has no such sensor |

### Find out where the device is

The location works the same way, with a guard of its own:

```rust
// from the user's click: the first start may ask for the permission
self.place = Some(sensors::location_watch());

// App::frame
if let Some(fix) = sensors::location_fix() {
    ui.text(TS_BODY, &format!("{:.5} {:.5}", fix.latitude, fix.longitude));
}
```

A new position or a new state arrives as `UIC_LOCATION`.

> **Note:** Call `location_watch` from a user action, because the system may ask the user at the first start.

| Field of `Fix` | Meaning |
|---|---|
| `latitude`, `longitude` | the position in degrees |
| `accuracy`, `altitude`, `speed`, `bearing` | only when the provider gave them |
| `source` | where the position comes from |
| `age_ms()` | how old it is |

`sensors::location_state()` tells you why there is no position:

| State | Meaning |
|---|---|
| `Off` | nobody asked for it |
| `Searching` | started, no position yet |
| `Fix` | there is a position |
| `Paused` | the app is in the background |
| `Denied` | the `PERMISSIONS` file or the user refused, also when the user takes the permission back later |
| `Disabled` | location is switched off in the system |
| `Unavailable` | there is no location service |

### Ask for the permissions

`watch` needs the line `sensors` in the app's `PERMISSIONS`, `location_watch` needs `location`. With `ask` in front the user
decides, as for the other rights ([PERMISSIONS.md](../../../docs/PERMISSIONS.md)). Without the line the state is `Denied`, and stderr
shows `PERMDENY sensors` or `PERMDENY location`.

After the user answered an `ask` line (`UIC_PERMISSION`), start the guard again.

### What happens in the background

The library stops everything while the app is in the background, and starts it again when the app is back. That is
`UIC_SUSPEND` with 2: a hidden tab, or Android's `onStop`.

### Test pages with sensors

A script can feed readings with `sensor ...` and `location ...`, so you can test such a page on any computer
([chapter 12](#12-testing-always-verify)).

| Test | What it checks |
|---|---|
| `level.uis`, `attitude.uis`, `compass.uis`, `gps.uis` | the gallery's pages, with a script |
| `sensors_web.mjs` | the browser, through Playwright: geolocation, Chromium's virtual sensors, dispatched events |
| `android_sensors.py` | an emulator or a real phone |
| `android_back.py` | Back as a key and as a gesture, with the keyboard open, and the window in tablet sizes |
| `plattest --test sensors` | the arithmetic, without hardware |

All but the last row are in `apps/androidGallery/tests/`.

### Handle Android's back key

On Android `plat::back_trap(on)` turns the back key into an Esc for the app. A page can then go back on `UIC_ESCAPE`.
The back gesture from the edge of the screen does the same. Turn the trap on only while your app has something to go back to.
While it is off, the system handles Back itself and shows its preview of what lies behind your app.
`ui.quit()` ends the activity and its process there (`plat::app_finish`), and the next start is a new runtime.

An app with its own `android/AndroidManifest.xml` sets `android:enableOnBackInvokedCallback="true"` on `<application>`.
Android 13 to 15 then treat Back as Android 16 does. Without the line Back still works there, only the preview is missing.

The finger is described in [chapter 37](#37-the-finger).

### Differences between the platforms

#### Motion sensors

| System | How it is done |
|---|---|
| Android | `SensorManager` at about 30 Hz, all five sensors. Without a rotation vector the game rotation vector is used, which has no north. |
| Browser | `devicemotion` and `deviceorientation`, no magnetic field. The rotation is absolute with `deviceorientationabsolute` or Safari's `webkitCompassHeading`. |
| iOS | Core Motion at 30 Hz. With a magnetometer the rotation is absolute. |
| Windows, Linux, macOS | `Unavailable`. [ROADMAP_2026.md](../../../docs/ROADMAP_2026.md) §1 says what a native version would use. |

In the browser:

* Safari's `requestPermission` is asked from the click that started the sensor. When Safari wants a gesture of its own,
  the next tap asks.
* A sensor that gave nothing after 1.5 s is `Unavailable` until an event says otherwise.
* iOS reports the acceleration with the opposite sign, and this is corrected. It has not run on an iPhone yet.

#### Location

| System | How it is done |
|---|---|
| Android | `LocationManager` with the GPS and network providers, no Google Play services |
| Browser | `navigator.geolocation.watchPosition`. Needs a secure context, such as https. |
| iOS | Core Location, asked at the first start |
| Windows, Linux, macOS | `Unavailable` |

On Android the app's manifest needs `ACCESS_FINE_LOCATION` and `ACCESS_COARSE_LOCATION`. The user is asked at the first
start. With "approximate" only the network provider is used. A permission that was taken back shows as `Denied` when the
app is back.

In the browser the library follows the permission's change event. When the user takes it back you see `Denied`, and
when the user gives it again the location runs on.

The code is in [`android/GallerySensors.java`](../../../android/GallerySensors.java) and
[`web/sensors.js`](../../../web/sensors.js).

## 37. The finger

Apps built with JFLib work with a finger without code of yours: tapping, scrolling, long presses and sliders behave
as people expect. You need this chapter when a widget of your own should react differently, for example a canvas that
zooms with two fingers. The gestures are the same on every platform, so a script can test them anywhere.

| You want to | Read |
|---|---|
| know what a finger does | [What a finger does by itself](#what-a-finger-does-by-itself) |
| change what a widget does with a finger | [Decide what a widget does with a finger](#decide-what-a-widget-does-with-a-finger) |
| zoom or move with two fingers | [Zoom and move with two fingers](#zoom-and-move-with-two-fingers) |
| make a part of a widget draggable | [Make a part of a widget draggable](#make-a-part-of-a-widget-draggable) |
| know whether the user works with a finger | [Notice whether the user has a finger or a mouse](#notice-whether-the-user-has-a-finger-or-a-mouse) |
| move windows by touch | [Move and resize windows](#move-and-resize-windows) |
| test all this | [Test the finger](#test-the-finger) |
| bring the finger to a new platform | [Forward fingers from a new host](#forward-fingers-from-a-new-host) |

### What a finger does by itself

| Gesture | Effect |
|---|---|
| tap | a click |
| swipe over something that scrolls | scrolls it. Lifted with speed, it rolls on (a fling). |
| drag on a slider, a splitter or a title bar | moves it, as with the mouse |
| touch while something rolls on | stops it, without a click |
| rest for 100 ms | the widget hovers, and a tooltip can follow |
| rest for 400 ms | the right button, so `ui.context_menu` works |

These parts of the library scroll with the finger:

* `ui.scroll_begin`, lists, data views and `ui.vlist_begin`
* `ui.md_view`, the text views and the editors
* the console, row by row

Views with `SC_NOWHEEL` do not. A widget of your own that keeps its position elsewhere uses `canvas` and its input.
There `UiInput::ptype` is `PTR_TOUCH`.

#### Small widgets are easy to hit

A finger is wider than a mouse pointer. A widget smaller than 44 DIP (pixels at 100 % scale) in a direction is
therefore hit as if it were 44 DIP wide around its middle.

* This only applies to touches on the background: a title bar, an empty bar, or a place without any widget.
* An exact hit on another widget stays what it is. So neighbours do not take touches from each other.
* A covered widget is not reached. Grips and splitters have a width of their own.
* The widget sees the finger moved by that distance, so a slider does not jump.
* A mouse sees none of this, and nothing is drawn differently.

### Decide what a widget does with a finger

`ui.touch_take(flags)` replaces what a widget would do by itself. Call it right after the widget, in every frame:

```rust
let inp = ui.canvas(ID_CANVAS, draw, user, version).clone();
ui.touch_take(TF_BOTH | TF_SLOP);          // both axes, but only once the finger moved
```

The page "Container" of `apps/androidGallery` shows the flags in use.

**Which direction the widget wants**

| Flag | The widget wants |
|---|---|
| `TF_H` | a finger that moves sideways |
| `TF_V` | a finger that moves up or down |
| `TF_BOTH` | both directions. The press comes with the touch. |
| `TF_DECLINE` | no drag at all. A tap still clicks. The finger scrolls what is around it, or does nothing. |
| `0` | nothing special. The finger scrolls what is around it, and with nothing to scroll it drags the widget. |

**When the press comes**

| Flag | Meaning |
|---|---|
| `TF_SLOP` | with `TF_BOTH`: only once the finger moved. A canvas uses it to wait for a second finger. |
| `TF_HOLD` | only after resting for the long-press time, then the drag starts. There is no right button. Until then the finger scrolls what is around it, and a tap still clicks. |
| `TF_HOLD_LONG` | with `TF_HOLD`: after 600 ms instead of the long-press time. The title bar of a panel uses it. |
| `TF_REST` | a finger that rests presses like one that moved, without a right button. On a canvas this gives a dab of colour. A context menu is then out of reach. |
| `TF_TWO` | two fingers belong to the widget, see the next section |

### Zoom and move with two fingers

A widget that says `TF_TWO` gets two fingers for itself. Combine it with `TF_BOTH | TF_SLOP`, so that one finger waits to
see whether a second one comes. Read the gesture right after the widget, in every frame:

```rust
let inp = ui.canvas(ID_CANVAS, draw, user, version).clone();
ui.touch_take(TF_BOTH | TF_SLOP | TF_TWO | TF_REST);
if let Some(t) = ui.touch_two() {
    if t.began {
        // the image point under (t.start_x, t.start_y) and the zoom now are the anchor
    }
    // zoom = anchor zoom * t.scale, and the anchor's point goes to (t.x, t.y): zoom and pan in one
}
```

| Field of `TwoFingers` | Meaning |
|---|---|
| `x`, `y` | the point between the two fingers |
| `start_x`, `start_y` | where that point was when this pair came down |
| `scale` | their distance compared with the start. 1.0 is the same. |
| `began` | true at the first read of this pair |
| `taken_back` | the press of the first finger was taken back, see below |

With `TF_TWO` two fingers cause no press and no click. The app gets a pass whenever one of them moves. When one of the
two lifts, the gesture is over. Another finger then makes a new pair.

#### When the first finger already began to draw

* **Its press is younger than 200 ms:** it is taken back for the pair, and `taken_back` is true. Undo what the press
  began. Its release comes through as usual.
* **Its stroke is older:** it goes on, and `touch_two` stays `None` until it ends.

#### Read every finger

For other gestures `ui.touch_fingers()` returns all fingers that are down. A `Finger` has these fields:

| Field | Meaning |
|---|---|
| `id` | the finger's number while it is down |
| `x`, `y` | where it is now |
| `down_x`, `down_y` | where it came down |
| `time_ms` | the time of its last sample |

JFPainter's view
([`src/workspace/view.rs`](https://github.com/JFLibrary/JFPainter/blob/main/src/workspace/view.rs) there) is the full
example.

### Make a part of a widget draggable

Some parts have no hit box of their own. A hit box is the rectangle in which a widget receives the pointer. The handle
inside a list row is an example. Call `ui.touch_drag()` after such a widget: a finger that starts on its rectangle then
drags instead of scrolling. `apps/androidGallery/pg_lists.rs` shows it. Apps otherwise call nothing.

### Notice whether the user has a finger or a mouse

`ui.touch_mode()` is true while the pointer is a finger, that is, when the last pointer event came from one. On Android
and in a browser with `pointer: coarse` it is true from the first frame on.

In this mode there are no scroll bars of any kind, also none from `ui.scrollbar`. The room they would take stays, so
nothing jumps; on a phone or a tablet (`ui.mobile()`) a view keeps none. A real mouse brings them back, also over DeX or USB, and its wheel on Android counts too.

### Move and resize windows

The title bar of every window (`window_begin`, dialogs) moves it with the finger in all directions, from the place where
the finger came down.

| Title bar of | How it moves |
|---|---|
| a dialog or a free window | at once |
| a panel with `WF_TOUCH_HOLD` | after a press and hold (`TF_HOLD` with `TF_HOLD_LONG`) |
| the main window | the system's way, where the system has one. On Windows it moves, snaps and reacts to a double tap. |

Use `WF_TOUCH_HOLD` for a panel that lies over something a finger works on, as JFPainter's tool windows do. A line along
the bar's lower edge shows how far the hold is. For a bar of your own `ui.touch_hold_part(id)` gives you that value.

| Size | With a finger |
|---|---|
| resize band at the sides and the bottom | 14 DIP |
| resize band at the corners | 32 DIP |
| resize band at the top | stays thin, because the title bar is there |

These sizes also count on Windows, where the mouse has the system's frame. `plat::reach_clamp` keeps the title bar on the
screen and 48 DIP of the window at each side.

### The on-screen keyboard

When a finger gives a text field the focus, the keyboard appears. It goes away when the focus leaves the field. A scroll
or a mouse asks for nothing. The function behind it is `plat::touch_keyboard`.

| System | How it is done |
|---|---|
| Windows | `InputPane` through `IInputPaneInterop` |
| Wayland | `text-input-v3` follows the focus by itself, so the compositor decides |
| X11 | nothing, there is nobody to ask |
| Android | the keyboard follows a tap or a drag, not a scroll |
| Browser | `#input` has `inputmode="none"` under `pointer: coarse` until a text field has the focus. So a touch does not open the keyboard. |

A script checks it with `expect keyboard shown`.

### The rules in detail

You need this part when a gesture does something you did not expect. One recogniser decides for every platform
([`lib/ui/touch.rs`](../../../lib/ui/touch.rs)), including the physics of the fling. The *slop* is the distance a finger may
move and still count as resting: 8 DIP. On Android the slop, the speeds and the long-press time are the device's
(`ViewConfiguration`).

#### Tap

A finger that lifts within the slop clicks where it came down. Press and release come in one frame. A scroll that
starts instead therefore shows no press. A finger that rolls off the button within the slop still clicks it.

#### Scroll

* The position follows the finger's pixels, without smoothing.
* The direction is locked. A view that scrolls both ways stays free, unless the finger starts along an axis.
* The innermost view takes what it can, and the rest goes to the next one.
* The way of the slop is not lost and causes no jump. It is caught up over the next 16 DIP.

#### Fling

| Property | Value |
|---|---|
| speed that starts it | 50 to 8000 DIP/s, by least squares over the last 100 ms |
| no fling | the finger rested for 40 ms before it lifted |
| curve and friction | those of Android's `OverScroller` |
| end | it hands over along the same views and ends at the limit of the last one |

A finger that stops a fling and then moves on scrolls again.

#### Long press

After 400 ms the right button comes. On Android the system gives its long-press feedback. If the finger then moves, the
same decision as for every other movement follows.

An app that was busy gets the finger late. What counts then is how long the finger itself rested, by the times of its
samples: a short tap stays a click however late it is handled. As long as only the late touch is known, the 400 ms count
from the moment the app handled it. The same goes for the hover after 100 ms and for `TF_HOLD`.

#### Second finger

A second finger takes nothing from the first.

| The first finger | When a second one comes |
|---|---|
| nothing is decided yet | it is no tap and no long press any more |
| lifts while it scrolls | the scroll goes on with the other finger |
| lifts while it presses | the press ends |
| lifts in any other case | nothing happens until the last finger lifts |

#### Pen and system

* While a pen is down or hovers, and for 500 ms after it left, a finger is a palm. It causes no event and no finger
  mode.
* A pen that comes down ends the fingers on the screen.
* The system can take a finger away (`Cancel`). A press is then released outside everything, without a click or a fling.

#### Which widget gets the finger

When a finger moves along an axis, a widget that takes this axis gets the press and the moves like from a mouse.
Otherwise a view around it scrolls. `Ui::hit` reads the axes from the hit box:

| The hit box has | Axis | Examples |
|---|---|---|
| `HB_GRAB_H`, `HB_GRAB_V` | as named | sliders, `ui.canvas`, the image viewer, the diagram, the parts of a colour picker |
| the cursor `CUR_SIZE_WE` | sideways | splitters, column grips |
| the cursor `CUR_SIZE_NS` | up and down | |
| the cursor `CUR_IBEAM` | sideways | a text field: it selects sideways, and an upward swipe scrolls |
| a diagonal cursor, `CUR_MOVE`, `CUR_CROSS` | both | |

A widget that takes both axes gets the press when the finger comes down, without a slop. So does every title bar
(`HB_DRAG`). A horizontal slider in a vertical page therefore drags sideways, and a vertical swipe that starts on it
scrolls the page.

### Forward fingers from a new host

A host is the part that connects the library with a platform. It only forwards raw fingers. It calls one function for
every finger, in the order things happen:

```rust
plat::finger(win, plat::FingerPhase::Down, id, x, y, age_ms);   // also Move, Up, Cancel
```

| Argument | Meaning |
|---|---|
| `win` | the window, as for every pointer event |
| `id` | the host's number of this finger while it is down. A second finger has another one. |
| `x`, `y` | the position in pixels of that window |
| `age_ms` | how old the sample is now. 0 if unknown. The speed needs it, and so does a tap that is handled late. |

* A finger that goes away without an `Up` gets a `Cancel`.
* The system's mouse emulation of these fingers must be off, because a mouse event ends the finger mode.
* `plat::touch_primary()` says whether the main pointer is a finger at the start.
* Where the windows live in one surface (browser, Android), the host calls the export
  `jfgui_finger(phase, id, x, y, age_ms)` instead, then `jfgui_input`.
* The runtime's loop on Windows and Linux already keeps its clock running for a finger (`touch_busy`).

### Differences between the platforms

| System | Where fingers come from |
|---|---|
| Android | every tool but a mouse and a pen |
| Browser | `pointerType` touch |
| Windows | `WM_POINTER` of `PT_TOUCH` |
| Wayland | `wl_touch` |
| X11 | the touch events of XInput 2.2 |

On the desktop there is no mouse emulation, and no event comes twice.

#### Windows

The code is in `lib/plat/win_touch.rs`.

* The `WM_POINTER*` messages come with their coalesced samples and time stamps. Handled ones never reach
  `DefWindowProc`. It would make mouse messages, Ctrl + wheel from a pinch and a right click from a press and hold.
* A contact is wide, and the system gives it to a window frame that it touches. A finger over a border
  (`WM_NCPOINTER*`) therefore belongs to the window whose client area is under its centre.
* A window moved or sized by a finger follows it through `plat::begin_move` and `begin_resize`, with `window_snap` as for
  the system's move.
* The system's visuals for tap and press and hold are off for our windows.
* A slate posture (`SM_CONVERTIBLESLATEMODE`) counts as `plat::touch_primary()`.
* The system's mouse moves after a window changed under the hidden cursor do not count as a mouse.

#### Wayland

The code is in `linux_wl_input.rs`.

* `wl_touch` belongs to the window of its surface, for a popup to its owner. The scale is the window's.
* `xdg_toplevel.move` and `resize` get the finger's serial, so the compositor follows it.
* Child windows follow through the library's drag.

#### X11

The code is in `linux_x11_xi.rs`.

* `XI_TouchBegin`, `Update` and `End` come from the master devices, on a server with XI 2.2.
* A window that selects them gets no emulated pointer.
* The window manager's moveresize follows only a pointer. So the library moves such a window itself, in root coordinates.

### Frames and speed

While a finger is down or a fling runs, `frame_delay` is 0. That means a frame on every vsync, in the browser on
`requestAnimationFrame`. All samples of a frame make one pass. Without a finger the app sleeps as always.

While a finger scrolls, the picture is moved by a copy (`scrollcopy.rs`) whenever that is possible, for flat cells too.
What has to be drawn anew stays small. Measured on a Samsung SM-A566B with 120 Hz, on the start page:

| What was measured | Before | After |
|---|---|---|
| a frame, the median (`dumpsys gfxinfo`) | 24 ms | 11 ms |
| `nativeRender` | about 12 ms | about 6 ms |

These numbers belong to the Bitmap path, `apps/androidGallery/README.md` has more. The numbers of the UI thread through
the GPU and at the screen's whole resolution are in [GPU.md](../../../docs/GPU.md), "Ausgabe unter Android". A debug APK started with the
extra `jfgui_PERF` `1` logs `nativeRender` under the tag `jfgui-perf`.

### Test the finger

[Chapter 12](#12-testing-always-verify) describes the script commands for touch. These scripts run on Windows and Linux:

| Script | What it is for |
|---|---|
| `apps/androidGallery/tests/touch.uis`, `touch_rtl.uis` | the gallery, also from right to left |
| `apps/androidGallery/tests/touch_late.uis` | a finger that a busy app handles late |
| `apps/mdviewtest/tests/touch.uis` | the Markdown view |
| `apps/editortest/tests/touch.uis` | the editor |
| `apps/termtest/tests/touch.uis` | the console |
| `apps/desktest/tests/touch.uis` | two fingers, the hold, the keyboard |
| JFPainter's `tests/touch.uis` | the painting app |

The platform's part has its own tests:

| Test | What it does |
|---|---|
| `touch_web.mjs` | Chromium's touch emulation |
| `android_touch.py` | an emulator or a phone, with `input motionevent` and `input swipe`. The positions come from `uiautomator dump`. |
| `plattest --test touch` | on Windows fakes of the pointer API, on Linux fed `wl_touch` and XInput 2.2 events |
| `python tools/touchcheck.py` of JFPainter | on Windows: a real window and real contacts through `InjectTouchInput` |

`touchcheck.py` needs no touch screen. It skips with a message when the desktop is locked or the window is covered. What to
try on a real tablet is in JFPainter's
[`docs/TOUCH.md`](https://github.com/JFLibrary/JFPainter/blob/main/docs/TOUCH.md).

## 38. Phones and tablets

The same app runs on a desktop, a tablet and a phone. JFLib adapts title bar, menus and dialogs by itself. What only
your app can know, such as which panels fit on a phone, you decide with one question: `ui.form_factor()`.

### Ask what the app runs on

```rust
if ui.form_factor() != FF_PHONE {
    self.side_panel(ui);        // a phone has no room for it
}
```

| Value | Meaning |
|---|---|
| `FF_DESKTOP` | Windows, Linux, macOS and the browser, however small the window is |
| `FF_TABLET` | Android and iOS |
| `FF_PHONE` | Android and iOS, when the shorter side of the main window is below 600 DIP |

`ui.mobile()` is true on a phone and on a tablet. The code is in [`lib/ui/form.rs`](../../../lib/ui/form.rs).

The platform decides, never the window alone. So a narrow desktop window keeps the behaviour of the desktop. The limit of
600 DIP is Android's own (`sw600dp`):

* A turned phone stays a phone, because the shorter side counts.
* A tablet's app in a narrow split screen is laid out like a phone's.
* An iPad stays `FF_TABLET` in Split View, Slide Over and Stage Manager as long as the window is not that narrow. This is
  also true for a large window, because iPadOS owns the window and draws its controls ([APPLE.md](../../../docs/APPLE.md) AP9).

### What the library does by itself

These changes only happen on a phone or a tablet:

| Part | Change |
|---|---|
| Title bar | it has no caption buttons, because the system owns the app's window |
| Menu bar | when it does not fit its row, it becomes one menu button, see below |
| Status bar | its items roll sideways with the finger while they are wider than the bar |
| Vertical scroll view | when its content is wider than the view, it rolls sideways too, as far as the content reaches |
| Windows | they are at most as large as the screen. Those of the main window lie inside it. |
| Windows and dialogs that are too short | their content rolls, and a dialog's footer stays below |
| The system's bars | they take the colours at the app's edges, see below |

Two things do not make a scroll view roll sideways: a wrapping text, and a view inside that rolls sideways itself.

#### The menu button

The button shows `IC_MENU` and is named "Menü". Its menu has the menus of the bar as submenus. Keys work as on the bar,
and so does closing it by a touch outside.

The other widgets of the row count as wide as in the last pass. Fill widgets, which take the room that is left, give way
but keep 64 DIP. So an image list beside the bar stays visible.

#### The system's bars

Android paints the status bar, the navigation bar and the strip of a cut-out in the colours at the app's edges. The icons
are dark on light colours and light on dark ones. The system adds no scrim, which is a half-transparent veil. iOS does the
same around the safe area. An app with its own theme therefore gets bars in its own colours, not the system's.

### Decide what a phone shows

Use `form_factor()` for these questions:

* Which panels does a phone show?
* Which rows roll?
* Which hints speak of a mouse?

To make a tool bar row roll on small devices, open `scroll_begin` around it only when `ui.mobile()` is true. The row on
the desktop then stays as it was:

```rust
let small = ui.mobile();
if small { ui.scroll_begin(ID_TOOLS, SC_H | SC_NOBAR | BOX_XCENTER); }
self.tool_row(ui);
if small { ui.scroll_end(); }
```

### Test it on the desktop

`jfgui_FORM` decides instead of the platform, everywhere. It takes `desktop`, `tablet` or `phone`:

```sh
jfgui_FORM=phone target/debug/notes --size 390x780
```

In a script use this line:

```uis
system env jfgui_FORM phone
```

Examples are `apps/gallery/tests/form_factor.uis` and `apps/androidGallery/tests/touch_phone.uis`.

### Test it on an emulator or simulator

| Device | How to get it |
|---|---|
| Android tablet | the emulator's profile `pixel_tablet` |
| Android phone | the same emulator with `adb shell wm size 1080x2400` and `wm density 420` |
| iPad, narrow window | `jfgui_IOS_WINDOW=320x1376` starts the app in a window of that size inside its scene |

320 is the width of Slide Over. The sizes of Split View and Stage Manager work likewise, and `plattest --test ipad` goes
through all of them.

## 39. Games: pointer lock, raw mouse motion, key positions, game pads

A game needs more input than other apps. The mouse turns the camera and must never hit the edge of the screen. The
keys for walking must lie in the same place on every keyboard. And there are game pads. JFLib gives you all three
through `ui`, the same way on every system that has them.

| You want to | Read |
|---|---|
| turn a camera with the mouse | [Lock the pointer](#lock-the-pointer) |
| move with WASD on every keyboard | [Read keys by their place](#read-keys-by-their-place) |
| use a game pad | [Read a game pad](#read-a-game-pad) |
| do the same without `ui`, in a window of your own | [Without `ui`](#without-ui) |
| test all this without a mouse or a pad | [Test the input](#test-the-input) |

### Lock the pointer

A locked pointer is hidden and stays where it is. Your game gets only its motion. The motion is raw, so without
the system's acceleration, where the platform has that.

This example locks the pointer with a click and then turns the camera:

```rust
if ui.pointer_lock_state() == PointerLock::Locked {
    let (dx, dy) = ui.pointer_motion();
    self.yaw += dx * self.sens;
    self.pitch = (self.pitch + dy * self.sens).clamp(-89.0, 89.0);
} else if inp.pressed & (1 << BTN_LEFT) != 0 {
    ui.pointer_lock(true); // "click to play": in the browser only a press may ask
}
```

| Call | What it does |
|---|---|
| `ui.pointer_lock(true)` | asks for the lock for the window that is being drawn, and returns the state |
| `ui.pointer_lock(false)` | lets the pointer go, and returns the state |
| `ui.pointer_lock_state()` | the state at any time |
| `ui.pointer_motion()` | the motion since the window's last pass, `(dx, dy)` as `f64`. Right and down are positive. |

Multiply the motion by your game's sensitivity in every frame.

#### The states of the lock

The state is a `ui::PointerLock`, the same type as `plat::PointerLock`. Every change gives a pass.

| State | Meaning |
|---|---|
| `Off` | not locked: never asked for, or let go |
| `Pending` | asked for, but not granted yet. The window has no focus yet, the browser waits for the next press in the page, or the Wayland compositor has not confirmed it. |
| `Locked` | locked: there is no cursor, and `ui.pointer_motion()` has the motion |
| `Unsupported` | the platform cannot do it, see [below](#where-the-lock-is-not-possible) |
| `Refused` | the system said no: the browser's `pointerlockerror`, or another X11 program holds a grab |

#### When the lock ends

The user can always get the pointer back. The lock ends when:

* the user presses Esc. This Esc does not reach your app as a key. In the browser Esc belongs to the browser.
* the window loses the focus, is minimized or is closed
* your app calls `ui.pointer_lock(false)`

The lock never comes back by itself. Your app asks again, best after a press ("click to play"). A request while the
window has no focus waits and takes effect when it gets the focus. Only one window holds the lock at a time.

#### In the browser

A page may lock the pointer only after a press of the user. The host asks at once while the press that made your app
ask is still recent (`navigator.userActivation`). Else it asks with the next press in the canvas, and the state is
`Pending` until then.

### Read keys by their place

A game wants the keys around W, whatever the keyboard layout prints on them: W A S D on a German keyboard,
Z Q S D on a French one. So a key has a code for its place, the same on every platform:

```rust
if ui.key_code_down(plat::KC_W) {
    // forward, also with Z on a French keyboard
}
```

`ui.key_code_down` tells whether the key at this place is held. `ui.key_down(vk)` does the same for a key code of the
layout.

A canvas with `HB_KEYS` gets each down and up with `ui.key_event_take()`, see [chapter 5](#5-widgets). The event
describes the key in several ways:

| Field of `KeyEvent` | Meaning |
|---|---|
| `code` | the place of the key as a USB HID usage: `plat::KC_W` and so on |
| `scancode` | the platform's own code. Windows has its scan code, Linux and Android their evdev code. macOS, iOS and the browser have the usage itself. |
| `vk`, `ch` | what the layout makes of the key |

#### Show the keys in the settings

| Call | Result |
|---|---|
| `plat::key_label(code)` | what the current layout prints on the key, such as "Z" for `KC_W` on a French keyboard. Windows, Linux, macOS, and Android with a hardware keyboard. `None` in the browser and on iOS. |
| `plat::key_code_name(code)` | the name of the browser's `KeyboardEvent.code`, such as "KeyW" |
| `plat::key_code_from_name` | the way back from the name to the code |

> **Note:** On Android the keys of a hardware keyboard have a place. A key of the on-screen keyboard has none, its `code` is 0.

### Read a game pad

`ui.gamepads()` lists the pads that are connected now:

```rust
for p in ui.gamepads() {
    if p.went_down(plat::PAD_A) {
        self.jump();
    }
    let [x, y] = p.stick(0); // the left stick, raw: apply a dead zone (lib/game does it radially)
    self.walk(x, y);
}
```

The first call starts watching, and the pads appear in later frames. Every change gives a pass.

Each pad is a `plat::Gamepad`. The layout is the same on every platform, the "standard" mapping of the W3C Gamepad API:

| Field | Meaning |
|---|---|
| `buttons[PAD_A ..= PAD_HOME]` | the values of the buttons, 0 to 1. The triggers `PAD_LT` and `PAD_RT` are analog. |
| `pressed` | one bit per held button. A trigger counts above `PAD_TRIGGER_PRESS`. |
| `down`, `up` | the buttons that went down and up since the last batch of events. A tap between two frames is in both. |
| `axes[PAD_LX, PAD_LY, PAD_RX, PAD_RY]` | the sticks, -1 to 1. Right and down are positive. There is no dead zone. |
| `index` | the number of the pad, the same while it stays connected |
| `name` | its name |
| `style` | whose labels the buttons carry: Xbox, PlayStation, Nintendo |
| `mapped` | `false` for a browser pad without the "standard" mapping |

> **Tip:** A stick at rest jitters a little. Apply a dead zone, or use the input actions of `lib/game`. They
> take pads as sources, with a radial dead zone and a curve for looking around. Pads work there without the
> pointer lock. See [GAMECORE.md](../../../docs/GAMECORE.md).

#### Pads that come and go

When a pad comes or goes, your app gets `App::command(UIC_GAMEPAD, index | PADEV_CONNECT << 8)`, or the same with
`PADEV_DISCONNECT`.

Pads speak only to the app that has the focus, as the keyboard does. While none of its windows is active, every pad
reports nothing held.

#### Permission

An app with a `PERMISSIONS` file needs the line `gamepad` ([PERMISSIONS.md](../../../docs/PERMISSIONS.md)). Without it `ui.gamepads`
stays empty, and stderr shows `PERMDENY gamepad`. With `ask gamepad` the user is asked at the first call, and watching
starts in the frame after a yes. The pads of a test script need no permission.

### Without `ui`

A game that drives its own window, with its own swapchain, finds the same at the level of the platform:

| Call or event | Meaning |
|---|---|
| `plat::win_pointer_lock(w, on)` | asks for the lock or lets it go |
| `plat::win_pointer_lock_state(w)` | the state of the lock |
| `plat::win_raw_motion_take(w)` | takes the motion that waits |
| `E_POINTER_LOCK` | the state changed. Data 1 means locked. |
| `E_RAW_MOTION` | motion waits. There is one event until you take it. |
| `plat::pad_watch(true)` | starts watching for pads |
| `plat::pads()` | the pads. Call it once a frame, because it takes the downs and ups. |
| `E_GAMEPAD` | a pad changed, came or went |

### Test the input

In a run without a window the script plays the devices. `ui.pointer_lock(true)` locks at once.

```uis
# moves the locked pointer
motion 30 -10

# lets it go
key esc

# Z at the place of W (KC_W is usage 26), as on a French keyboard
keydown z code 26
keyup z code 26
pad connect 0 xbox Testpad
pad press 0 a
pad axis 0 lx 0.5
pad disconnect 0
```

`code N` names the place of the key as a USB HID usage, the same number on every system. The platform's own scan code would be
`scan N`. [Chapter 12](#12-testing-always-verify) describes the commands.

`apps/inputtest` shows the lock, the summed motion, the keys by place and the pads. Its `README.md` has a check list for
trying it by hand on each platform.

`plattest --test input` and `plattest --test pad` need no real input. They check the tables, the decoding of the raw
records and the pad backend of each platform.

### Differences between the platforms

#### Pointer lock

| System | How the pointer is locked |
|---|---|
| Windows | Raw Input (`WM_INPUT`). The cursor is hidden and clipped to the middle of the window (`ClipCursor`). |
| Linux, Wayland | `zwp_pointer_constraints_v1.lock_pointer` and `zwp_relative_pointer_v1` |
| Linux, X11 | `XI_RawMotion` (XInput 2) and a pointer grab, confined to the window and without a cursor |
| macOS | `CGAssociateMouseAndMouseCursorPosition(false)`, the cursor hidden |
| Android | pointer capture (`View.requestPointerCapture`), with a mouse or a touchpad connected |
| Browser | `requestPointerLock` on the canvas |

On Windows and X11 the cursor is back at its old place afterwards.

#### What the motion is measured in

| System | Units of `pointer_motion` |
|---|---|
| Windows | the counts of the mouse. An absolute device (remote desktop, tablet, some virtual machines) gives pixels. |
| Linux, Wayland | motion without acceleration, `dx_unaccel`. libinput gives the counts of a mouse with 1000 dpi. |
| Linux, X11 | the raw values of the device. An absolute device gives pixels. |
| macOS | `deltaX` and `deltaY` of the events: points, after the system's acceleration |
| Android | the counts of the mouse, without acceleration. A touchpad's finger counts as a mouse with 800 dpi. |
| Browser | `movementX` and `movementY`. Raw with `unadjustedMovement`, which Chrome has on Windows and macOS. Else CSS pixels after acceleration. |

#### Where the lock is not possible

The state is `Unsupported` on:

* iOS
* Android while neither a mouse nor a touchpad is connected
* a Wayland compositor without `zwp_pointer_constraints_v1` or `zwp_relative_pointer_manager_v1`
* an X server without XInput 2

#### Game pads

| System | Which pads work |
|---|---|
| Windows | Xbox-compatible pads, at most four. `index` is XInput's slot. |
| Linux | Xbox (xpad), PlayStation (hid-playstation, hid-sony), Nintendo, simple HID pads |
| macOS, iOS | Xbox, PlayStation, Switch Pro and MFi pads |
| Android | every pad the system has a key layout for (Xbox, PlayStation, Nintendo and many more), and other pads by Android's general layout. A joystick with numbered buttons comes with `mapped` false. |
| Browser | pads with the "standard" mapping. Others come with `mapped` false, and their buttons as the browser numbers them. |

| System | How the pads are read |
|---|---|
| Windows | XInput from `xinput1_4.dll`, else `xinput9_1_0.dll`. The guide button comes through `XInputGetStateEx`. A connected pad is polled every 4 ms, an empty slot every 250 ms. |
| Linux | evdev: the nodes `/dev/input/event*` that have the buttons of a game pad and that the user may read. inotify finds new ones. |
| macOS, iOS | GameController: the `extendedGamepad` of `GCController`, with its notifications for connect and disconnect. On iOS every change of a value comes as an event. |
| Android | the key and motion events of the view, and `InputManager` for pads that come and go. No button of a pad is a key of the app while pads are watched, and B does not go back. |
| Browser | the Gamepad API, polled by the page in every animation frame. A pad appears only after one of its buttons was pressed in the page. |

Inside a Flatpak the pads need `--device=input`, which comes from the manifest's `gamepad`. Rumble is not built.

## 40. PDF, tables, drawings and other files

JFLib works with common document formats: PDF, Excel, CSV, DXF, Visio, JSON and XML. The crates for them come with
`jflib` like the rest. They need no window and no GPU to read and write. They also limit what a crafted file can cost in
time and memory.

### Write your first PDF

```rust
use jflib::{pdf, plat};

let mut doc = pdf::Document::new();
let page = doc.add_page(pdf::A4.0, pdf::A4.1); // points, 1/72 inch
let font = doc.add_font(font_bytes, 0)?;       // a .ttf, .otf or a collection's face
doc.canvas(page, pdf::Origin::TopLeft).text(font, 12.0, 50.0, 60.0, "Hello");
let bytes = doc.write()?;
if !plat::write_file("documents://hello.pdf", &bytes) {
    // not saved: no permission or no space, say
}
```

1. `add_page` adds a page in A4. Sizes in a PDF are points, 1/72 of an inch.
2. `add_font` embeds a font. The number picks a face when the file is a collection of several.
3. `text` writes "Hello" in size 12, with its baseline starting 50 points from the left and 60 from the top.
4. `write` returns the finished file as bytes, and `write_file` saves it in the user's documents. It returns `false` when that failed.

An app with a `PERMISSIONS` file needs the line `fs.write $DOCUMENTS/**` in it for the last step.

> **Note:** On Android and in the browser `documents://` is a private folder of the app. To give the user the file there, save
> it through the file dialog ([chapter 7](#7-dialogs-windows-title-bar-files)).

### Find the right crate

| You want to | Crate | README |
|---|---|---|
| write a PDF, read, show or change one | `jflib::pdf` | [pdf](../../../lib/pdf/README.md) |
| read or write Excel workbooks and CSV files | `jflib::sheet_io` | [sheet_io](../../../lib/sheet_io/README.md) |
| read DXF drawings | `jflib::dxf` | [dxf](../../../lib/dxf/README.md) |
| model a diagram of the Visio kind | `jflib::diagram_core` | [diagram_core](../../../lib/diagram_core/README.md) |
| read or write Visio files | `diagram_io` | [diagram_io](../../../lib/diagram_io/README.md) |
| draw a diagram | `diagram_view` | [diagram_view](../../../lib/diagram_view/README.md) |
| handle JSON, XML or old text encodings | `jflib::formats` | [formats](../../../lib/formats/README.md) |

Each README has examples and lists what is supported.

### What each crate can do

| Crate | Details |
|---|---|
| `pdf` | Vector PDFs page by page, with `Document` and `Canvas`. It also fills in forms, and changes and encrypts existing files. |
| `sheet_io` | Files go in and out as typed tables. Formulas are not evaluated. |
| `dxf` | DXF in ASCII, R12 to 2018. `render2d::dxf` puts a drawing into a scene. |
| `diagram_core` | the model of a diagram, with its formulas |
| `diagram_io` | the VSDX family, in and out |
| `formats` | JSON, typed JSON records, a bounded part of XML, and the text encodings of the web and of old files |
