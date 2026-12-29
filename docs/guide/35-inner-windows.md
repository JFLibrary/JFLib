# 35. Windows inside an area, a taskbar and full screen

Some apps host programs or documents of their own: a small desktop inside a window, or an IDE with editor windows.
JFLib gives them windows inside an area of the app's window, with title bars, moving, resizing, snapping and a
taskbar. This chapter also shows how a window fills the whole screen.

| You want to | Read |
|---|---|
| show windows inside an area | [Show windows in an area](#show-windows-in-an-area) |
| know what users can do with them | [What the user can do](#what-the-user-can-do) |
| control the windows from code, save the session | [Control the windows from code](#control-the-windows-from-code) |
| add a taskbar | [Add a taskbar](#add-a-taskbar) |
| fill the whole screen | [Full screen](#full-screen) |

## Show windows in an area

The library draws the windows, and your app fills them. It works like the docking area of
[chapter 15](15-data-views.md). The code is in [`ui/desk.rs`](../../lib/ui/desk.rs).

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

### Describe a window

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

### React to what the user did

`desk_end` returns a list of events. The events of the taskbar come with the next `desk_end`.

| Event | When it comes |
|---|---|
| `DeskEv::Close` | the close button, the menu or the taskbar asked to close. Your app decides. |
| `Activate` | the window became the active one |
| `Move`, `Resize` | the user let go after moving or resizing |
| `State` | the window was minimised, maximised, restored or snapped |

## What the user can do

### With the mouse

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

### With the keyboard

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

### Where the focus goes

The content of the active window gets the keys. When a window becomes active, the focus returns to the widget
that had it last, else to the first Tab stop. Tab never enters the windows behind, because their widgets are no
Tab stops.

Each window is a pane for F6. When the focus arrives in a window behind, that window comes to the front. This
happens through F6, a screen reader or `focus(id)`.

## Control the windows from code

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

### Save the session

`save()` turns the state into text, and `load(text)` reads it back. The windows stand from the back to the front:

```syntax
desk 1
win KEY X Y W H STATE
active KEY
```

## Add a taskbar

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

## Full screen

`ui.window_fullscreen(id, on)` puts a window over its whole monitor, without a frame. With `false` it goes back to
its place and frame. The `id` is 0 for the main window, else the id of a tool window.

`window_state(id) & UWS_FULLSCREEN` tells the state at once.

### Bind F11

The library binds no key for full screen. F11 is the usual one, and your app puts it into the command table:

```rust
Command::new(CMD_FULL, "Vollbild", 0, 0, VK_F11, 0)
```

In `App::command` you then switch:

```rust
ui.window_fullscreen(0, ui.window_state(0) & UWS_FULLSCREEN == 0)
```

Esc stays your app's key too. Leave full screen with it only where nothing else wants Esc.

### When the system or the user changes it

The platform or the user can leave or enter full screen without your app. The state follows, and
`App::command(UIC_FULLSCREEN, id)` arrives.

### What happens to the title bar

* A tool window drops its library title bar and border while it fills the screen.
* The library's title bar of the main window goes too (Wayland without decorations).
* An app with `AF_CUSTOM_TITLEBAR` leaves its own title bar out while `UWS_FULLSCREEN` is set.

### Full screen on each system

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

## Details

### Screen readers

* Each shown window is a dialog with its title as the name. A maximised one has " (maximiert)" after it. The active
  window is selected.
* The buttons of its title bar ("Minimieren: Editor" and so on) and its content hang inside it in the tree. This
  is also so where a window above covers them, because the records are scoped by their order (`a11y.rs`).
* Minimised windows are named in the taskbar, with " (minimiert)".

### Drawing and styles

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

### Tests

A run without a window records the full screen state. In a script you check and change it:

```uis
expect window main fullscreen
system fullscreen off               # the platform changed it: UIC_FULLSCREEN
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
