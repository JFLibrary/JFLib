# 7. Dialogs, windows, title bar, files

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

## Ask the user with a dialog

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

### Ask before closing with unsaved changes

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

## Show messages and a status bar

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

## Undo and redo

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

## Open more windows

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

There are a few more flags, [API.md](../API.md) lists every `WF_*`. These functions control an open window:

| Function | Use |
|---|---|
| `window_place` | moves it and changes its size |
| `window_state` | tells whether it is open, visible, active or minimized |
| `window_activate` | gives it the keyboard |
| `window_destroy` | frees its state and its buffers |

### Open an independent app window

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

### Differences between the platforms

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

## Run the app only once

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
[PERMISSIONS.md](../PERMISSIONS.md)). File types and URL schemes that open your app are listed in `PACKAGE`, see
[PACKAGING.md](../PACKAGING.md).

There is one running copy per user and app. The two talk through a pipe on Windows and an abstract socket on
Linux (`plat::instance`). This holds only for real windows, not for `--shot` and `--script`.

## Notifications and the notification area

`apps/traydemo` shows everything of this section.

### Send a notification

```rust
let id = ui.notify("Sicherung", "Alle Dateien sind gesichert.", None); // title, text, icon
```

`notify` returns the id of the notification. What happens to it arrives as a command:

| Command | Meaning |
|---|---|
| `UIC_NOTE` | the user clicked it. The argument is the id. |
| `UIC_NOTE_GONE` | it went away without a click |

`ui.bring_to_front()` restores the window, for example after a click.

### Show a symbol in the notification area

`ui.tray_set(icon, tooltip, &MENU)` shows a symbol there. `None` as the icon takes the program's own. The menu
consists of `Mi` rows of the command table, see [chapter 6](06-commands-and-menus.md).

| Command | Meaning |
|---|---|
| `App::command(cmd, 0)` | the user chose a row of the menu |
| `UIC_TRAY` | the user clicked the symbol. The argument is `TRAY_ACTIVATE` or `TRAY_SECONDARY`. |

Call `tray_set` again after you changed a state with `cmd_state`.

### Notifications on each platform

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
21](21-desktop-integration.md).
Windows files its notifications under this id. For that it wants a start menu shortcut with the same id, which
the setup creates.

## Title bar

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

### Follow the desktop's settings on Linux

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

### Edges that resize the window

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

## Open a file dialog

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

### Choose several files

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

### Use the library's own dialog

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

### File dialogs on each platform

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
after the page was reloaded. [VFS.md](../VFS.md) explains both systems in the sections "Android" and "The browser".

## Drag and drop

The user can drag a widget of your app onto another one, drag content to other programs, and drop files or text
from them on your window. You need two calls: `drag_source` makes a widget draggable, `drop_target` lets a
widget take a drop.

The code is in [`ui/dnd.rs`](../../lib/ui/dnd.rs) and [`plat/dnd.rs`](../../lib/plat/dnd.rs). `apps/dndtest` is an app
that uses all of it.

### Make a widget draggable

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

### Accept a drop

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

### What a drag carries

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

### What the user sees inside the app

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

### Drag to other programs

When the pointer leaves the window with content that other programs know, the system takes the drag over by
itself. `ui.drag_out(data)` starts such a drag at once, while the left button is held.

| System | How it is done |
|---|---|
| Windows | `DoDragDrop` with an `IDataObject` in the formats CF_UNICODETEXT, CF_HDROP, HTML Format, UniformResourceLocator, PNG and CF_DIBV5 |
| X11 | an XDND source |
| Wayland | `wl_data_device.start_drag` |

When the user brings such a drag back to your app, it arrives with your own kind and its bytes again.

### Take drops from other programs

Every window takes drops, through `IDropTarget` on Windows, XDND 5 on X11 and `wl_data_device` on Wayland. The
system asks the targets of the last pass directly and gives their answer to the source.

* While such a drag is over the window, the matching targets report `DS_HOVER`. `ui.drag_over()` returns its
  kinds and its position.
* A drop goes to the target at that point.
* Outside every target `ui.drop_accept(types)` decides what the window takes. The default is `DT_FILES`. Such a
  drop arrives as the command `UIC_DROP`, with `drop_list()` and `drop_data()`.

Files are never moved, because their source would delete them. Shift gives a copy too. Your app may read and
write dropped files (`fs.user`).

### Choose the effect for each target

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

### Find out what the source allows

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

### Answer a drop later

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

### Get exact positions

| Function | Unit |
|---|---|
| `drop_pos()`, `drag_over()` | DIP of the window, rounded |
| `drop_pos_px()`, `drag_over_px()` | pixels of the window, like `last_rect` |

At a display scale of 150 % three pixels share two DIP. A canvas that draws in the resolution of the display
needs the exact pixels. `(x - inp.rect[0], y - inp.rect[1])` is then the pixel inside the canvas. The `x` and
`y` of `UiInput` are pixels too.

### Test drag and drop

Test scripts play all roles. [Chapter 12](12-testing.md) explains how to write them.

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
