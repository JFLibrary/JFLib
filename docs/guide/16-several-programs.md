# 16. Several programs per app, app-local crates

An app folder in this repository builds one program with a window from `src/main.rs`. Sometimes an app needs more than
that: a server, a command-line tool, a background service. This chapter shows how to add such programs, how they
share code and how one of them becomes a system service. In an app of your own, Cargo's `[[bin]]` takes the place of
`BINS`.

## Add another program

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

## Share code between the programs

Shared code goes into a crate that belongs to the app only: `apps/NAME/crates/<crate>/lib.rs`. Such a crate is built, linted
and linked like a library crate. It needs `#![no_std]` and `#![forbid(unsafe_code)]`. Its dependencies are the crates its
sources name.

## What the programs of an app have in common

| Part | Where it comes from |
|---|---|
| the app's name for its folders | `config://` and the others |
| the assets | `app://` |
| the manifest | `apps/NAME/PERMISSIONS`, or `apps/NAME/PERMISSIONS.<bin>` for one program alone |

[PERMISSIONS.md](../PERMISSIONS.md), "Every program of the app", says more about the manifest.

## Write a console program

A console program starts with `rt::main!(run())` instead of `ui::main!`. The macro installs the manifest before `run`.

| Function | Use |
|---|---|
| `plat::args()` | all arguments |
| `plat::arg_value` | the value of one argument |
| `plat::write_stdout`, `write_stderr` | output |

## Write a background service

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
