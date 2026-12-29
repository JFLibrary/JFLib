# 21. Desktop integration: keeping awake, autostart, taskbar, file types, recent files, monitors, global shortcuts, the screen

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

Some functions need a line in the app's `PERMISSIONS` file, see [PERMISSIONS.md](../PERMISSIONS.md).

## Keep the computer awake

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

### Notice when the system sleeps or shuts down

The opposite direction arrives as commands. [Chapter 3](03-model.md) describes them in full.

| Command | When |
|---|---|
| `UIC_SUSPEND` with 1 | the system goes to sleep |
| `UIC_SUSPEND` with 2 | the browser hid the tab, or Android stopped the activity |
| `UIC_SUSPEND` with 0 | the system woke up, or the app is visible again |
| `UIC_SESSION_END` | logout or shutdown |
| `UIC_ACTIVE` with 0 and 1 | on Android: `onPause` and `onResume` |

### Staying awake: differences between the platforms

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

## Start the app at login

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

### Autostart: differences between the platforms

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

## Use the taskbar button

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

### Show progress

| Value | Meaning | Look on Windows |
|---|---|---|
| `Normal(f)` | running, `f` from 0.0 to 1.0 is done | green |
| `Paused(f)` | paused at `f` | yellow |
| `Error(f)` | failed at `f` | red |
| `Indeterminate` | busy, the end is not known | a moving bar |
| `None` | no bar | nothing |

### Show a number

`ui.taskbar_badge(n)` shows how many messages are unread, for example. On Windows it is a red dot with the number
over the icon.

### Offer tasks in the jump list

The jump list is the menu that Windows opens with a right click on the button. Each `JumpTask` starts the program
with its arguments:

| Field | Meaning |
|---|---|
| `title` | the text of the entry |
| `args` | the arguments for the program |
| `desc` | the tooltip |

With `AF_SINGLE_INSTANCE` the arguments reach the app that is already running, as `UIC_OPEN`. Read them with
`ui.open_take()`.

### The taskbar on Linux and macOS

On Linux:

* Progress and number go to the dock through the Unity launcher API. KDE Plasma, Ubuntu's dock, Dash to Dock and
  Plank understand it.
* The app's `.desktop` file must be installed under the app's id. `jfgui_DESKTOP_ID` overrides that id.
* `Paused`, `Error` and `Indeterminate` have no look of their own.
* There is no jump list at run time, so `taskbar_tasks` returns `false`.

On macOS the Dock tile shows the number and the progress: blue, yellow when paused, red on error, grey when
indeterminate. The tasks are in the Dock menu. A chosen task reaches the running app as `UIC_OPEN`, without a second
start. The browser and Android show nothing.

## The app's identity on Windows (AppUserModelID)

Windows sorts taskbar buttons, jump lists, recent files and notifications by a name, the AppUserModelID. A
program without one gets an id that Windows derives from its path. The same program in another folder is then
another app for Windows.

You do not have to do anything for a proper id. An app with a `PACKAGE` file runs under its `app_id`, such as
`org.jflib.X` or `org.jfreund.X` ([PACKAGING.md](../PACKAGING.md)), as soon as it is installed or registered. The
macro `ui::main!` sets it before the first window.

### When the app gets its own id

| How the program came to the computer | Id |
|---|---|
| installed by the setup | `app_id`. The file `install.ini` beside the program names it (`app_id=`). |
| registered with `--register` or `plat::assoc::assoc_register` | `app_id`, from the next start on. The record `config://assoc.list` names this program. |
| a build started from `build/` | derived by Windows |
| an app without `PACKAGE` | derived by Windows |
| an MSIX package | the package's id |

For tests, `jfgui_AUMID=ID` sets an id and `jfgui_AUMID=off` sets none. `plat::taskbar::app_user_model_id()` returns
the explicit id of the process.

### What carries the id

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

## Register file types and URL schemes

When your app has its own file type, a double click on such a file should open the app. The setup, the `.deb`,
MSIX and Flatpak register the `filetypes=` and `schemes=` of `apps/NAME/PACKAGE` for you
([PACKAGING.md](../PACKAGING.md)). A developer build or a portable copy has no setup, so it registers itself.

### Register from the command line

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

### Register from the settings page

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

### When another program already owns the type

A default is only replaced when `take` says yes, or with `--register-replace`. These count as a default of
another program:

* an extension's default ProgID (the name of a file type in the Windows registry)
* a key of the same name with another command
* an entry in `mimeapps.list`
* another `.desktop` file with the type

What the user picked in Windows' own dialog (`UserChoice`) is never touched. On Linux another program's `.desktop` file
of the same name stops the registration with `AssocError::Declined`, unless it may be moved aside.

### Undo a registration

Everything added and replaced is recorded in `config://assoc.list`.

* `--unregister` removes a value only while it still holds what was written.
* It puts back what was replaced: another program's keys, files and `mimeapps.list` lines, byte for byte.
* Registering again undoes the old registration first. This helps when a build moved to another folder.

### Open the file that arrives

Linux file managers hand files over as `file://` URIs when the command contains `%U`. `Request::paths()` from
`ui.open_take()` turns local ones into paths, and so does the `fs.user` grant of the command line. An app that reads
`plat::args()` itself calls `plat::assoc::file_uri_path(arg)`.

### What is written where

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

## Offer the app as the default web browser

An app that shows web pages can become the user's web browser. Declare it in `PACKAGE` with `browser=1` and
`schemes=http https`, together with its file types ([PACKAGING.md](../PACKAGING.md), "Web browsers"). The setup, the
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

### Default browser: differences between the platforms

| System | What the request does | Where the status comes from |
|---|---|---|
| Windows | opens Settings at the app's page of the default apps. Since Windows 10 no program can take the default itself. | the user's choice of http and https |
| Linux | sets the default at once, as `xdg-settings set default-web-browser` does | the defaults in `mimeapps.list`. `Unknown` when none is set. |
| macOS | asks Launch Services, and macOS asks the user ("Do you want to change your default web browser?") | Launch Services |
| Flatpak, MSIX, browser, Android, iOS | returns `AssocError::Unavailable` | always `Unknown` |

On Linux the app's installed `.desktop` file becomes the user's default of `x-scheme-handler/http`,
`x-scheme-handler/https` and `text/html` in `mimeapps.list`. KDE's `BrowserApplication` is set too.

### The question at the end of the Windows setup

The Windows setup of a browser asks once itself. Its last page has the option "Als Standardbrowser festlegen", in
English `Make <App> my default browser`. The setup speaks nine languages. The option is checked, as in Firefox's
setup, and the last button opens the same Settings page ([PACKAGING.md](../PACKAGING.md)).

The Linux and macOS packages have no such pages. There only the app offers it.

### Test the default browser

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

## Remember recent files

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

### Open a recent file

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

### Which files are accepted

`plat::recent_add` only takes files that the app may read under its `PERMISSIONS`. Otherwise you see
`PERMDENY fs.read`.

Runs without a window (`--script`, `--shot`, agents) leave the system's list, the grants and `config://recent.list`
alone. One variable changes where the system's list is:

| Variable | Effect |
|---|---|
| `jfgui_RECENT=/path/x.xbel` | redirects the system's list to a file, on every system |
| `jfgui_RECENT=off` | switches it off |

### Recent files on Windows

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

### Recent files on Linux

The file becomes a bookmark in `~/.local/share/recently-used.xbel`, in the format of GTK and KDE. It holds the MIME
type and the app's entry with its command and a count. The file is changed under a lock and written atomically, and
other programs' bookmarks stay as they are.

A Flatpak reaches the host's list only with the line `recent` in `PERMISSIONS`. The package then gets
`--filesystem=xdg-data/recently-used.xbel` ([PERMISSIONS.md](../PERMISSIONS.md)). That file lists the recent files of
every program. Without the line the list stays in the sandbox's own data folder.

### Recent files on macOS

The file goes into the app's recent documents (`NSDocumentController`). The Dock's menu of the app shows them.

### Recent files in the browser

The app's list lives in the storage of the page's origin and survives a reload. This is also true for a list that was
emptied.

| Browser | What happens after a reload |
|---|---|
| Chromium, still allowed | a file from the system's picker (`/handles/ID/NAME`) is read in at the start: `Ready` |
| Chromium, not allowed any more | `recent_open` asks for the permission: `Asking`, then `UIC_RECENT` |
| Firefox, Safari | only the list is kept. A file opens when the app kept it in the storage itself (`plat::web::persist`), else `Missing`. |

### Recent files on Android

The list is a file in the app's internal storage and survives restarts. The documents from the picker stay
reachable, because their grants are lasting.

Android keeps at most 128 or 512 grants. So the grant of a single document is given up when its entry leaves the
list. That happens when newer files push it out, or with `recent_remove` and `recent_clear`. The grant of a folder
stays.

## List the monitors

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

### Notice a change

A monitor is plugged in, the resolution or the scale changes, or the taskbar moves. In all these cases the app gets
`UIC_SETTINGS` with `plat::SET_MONITORS` in `arg`. Read the list again then.

### Units of the positions

| System | Unit |
|---|---|
| Windows | physical pixels. The process is DPI aware per monitor. |
| X11, Android | physical pixels |
| Wayland | the compositor's logical units (xdg-output). `dpi` comes from the physical and the logical width, so fractional scales show. |
| Browser | CSS pixels |

### Monitors: differences between the platforms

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

## Register a global shortcut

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

### Names of the keys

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

### Global shortcuts: differences between the platforms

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

## Pick a colour from anywhere on the screen

With `ui.pick_color()` the user clicks any pixel of the screen, also outside your windows. Esc or a right click
cancels. A colour picker with `CP_PIPETTE` does all this for you ([chapter 5](05-widgets.md)).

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

## Take a picture of the screen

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

## Open the share sheet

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

## Get a picture from a scanner

`plat::scan::scan_start(title)` opens the system's scan dialog. `plat::scan::scan_poll()` then answers once, with
`Scanned { name, data }` or a `ScanError`. `data` is the file as the scanner wrote it.

So far only macOS has this. Elsewhere `scan_available()` is false and the start answers `Unavailable`.

## Test the desktop integration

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
