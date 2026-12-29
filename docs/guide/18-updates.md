# 18. Updates

`lib/update` brings new versions of your app to its users. It downloads a signed update, puts it in place at the
next start and goes back to the old version when the new one does not work. [UPDATES.md](../UPDATES.md) describes
every detail.

## Add updates to an app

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

## Check and download in the background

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

## Publish an update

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

One `update.json` then serves both processors, and each program takes its own entry. See [ARM64.md](../ARM64.md).

## Permissions and safety

Everything is checked against the signature. An app with a `PERMISSIONS` file needs these rules:

| Rule | What for |
|---|---|
| `net.connect` | the downloads |
| `fs.write $EXE/**` | putting files into the program's folder, which must be writable |
| `fs.write $APPIMAGE/**` | the same for an AppImage |

Programs in folders of the system use `package` updates.

## How each kind of installation is updated

The same calls work for every kind of installation. `update::install(&cfg)` tells which one it is, as a
`plat::pkg::Packaged`.

| Installation | What an update does |
|---|---|
| AppImage | replaces the `.AppImage` file with the channel's `appimage` entry, with trial and rollback as above. In a folder the user cannot write you get `Error::ReadOnly`. |
| signed AppImage | the same, but takes only an update signed with the same key |
| Flatpak | checks and installs through the Flatpak portal (`Kind::Flatpak`). `apply()` starts the new version. |
| MSIX, Snap | the check answers `Check::Managed(..)`: App Installer, the Store or snapd updates it |
| macOS app bundle | takes the channel's `app` entry and replaces the whole `NAME.app` in one step. Before that, its signature is checked against the installed one. |

[UPDATES.md](../UPDATES.md) has more in the sections "Packages" and "macOS app bundles".
