# 3. The model: immediate mode

In JFLib you do not create widgets and keep them. Your app describes its whole user interface anew for every
frame, and each widget call returns at once what the user did with it. This is called immediate mode. This chapter
explains how `frame` and `command` work together, which messages the library sends and how widgets get their ids.

| You want to | Read |
|---|---|
| react to a click or a changed value | [Build the interface in `frame`](#build-the-interface-in-frame) |
| load a file or open a dialog after a click | [Do the work in `command`](#do-the-work-in-command) |
| save before the app ends, react to a timer | [React to messages of the library](#react-to-messages-of-the-library) |
| give the rows of a list their ids | [Give widgets their ids](#give-widgets-their-ids) |

## Build the interface in `frame`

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

### What a widget returns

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

## Do the work in `command`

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

### Limits

| Limit | What happens there |
|---|---|
| three rounds of frame and commands in one go | If the third round's commands changed something, the next frame follows at once. |
| 8 frames in a row that ask for another one, without an event | The frames wait for the next event, with a `UIWARN`. |
| 65536 waiting commands | New ones are dropped, with a `UIWARN`. Up to there the queue grows as needed. |

The second limit stops endless frames. They arise when every `App::frame` queues a command or calls `ui.invalidate()`.

## Prepare the start: `init`

`App::init(ui)` runs before the first frame. Register codecs there, read arguments and load settings. If it returns
`false`, the program ends with exit code 2.

## React to messages of the library

The library sends its own messages to `App::command`, too. Their ids start with `UIC_`. Handle the ones you need and
return `false` for all others. Some features send further messages, such as game pads, sensors and the tray symbol. They are
in the chapters about them and in [API.md](../API.md).

### Close, save and end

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

### Timer, keyboard and other threads

| Id | When it arrives |
|---|---|
| `UIC_TIMER` | A timer of `ui.timer(id, ms)` ran out, `arg` is its id. It fires once. Timers of the library arrive too: ignore ids you do not know. |
| `UIC_ESCAPE` | Esc was pressed and no widget used it. |
| `UIC_ACTIVE` | `arg` 1: one of the app's windows got the keyboard. 0: none has it. Pause animations then and poll less. |
| `UIC_WAKE` | Another thread called `plat::wake()`, for example because a background job finished. |
| `UIC_HOTKEY` | A global shortcut was pressed anywhere, `arg` is its id. |
| `UIC_HOTKEY_LOST` | The desktop dropped a global shortcut, `arg` is its id. `ui.hotkey_error(id)` tells why. |

More about global shortcuts is in [chapter 21](21-desktop-integration.md).

### Files, drag and drop, the screen

| Id | When it arrives |
|---|---|
| `UIC_DROP` | Files were dropped outside every drop target, `arg` is the window's id. With `drop_accept` also text. Read them with `ui.drop_list()`, `ui.drop_data()` and `ui.drop_pos()`. |
| `UIC_DRAG_END` | A drag that your app started has ended. `arg` is its `DE_*` effect, 0 means cancelled or refused. See [chapter 7](07-dialogs-and-windows.md). |
| `UIC_RECENT` | The browser answered for `ui.recent_open(..)`. `arg` 1: the file is readable now, `ui.recent_reopened()` names it. 0: refused or gone. |
| `UIC_PICK` | `arg` 1: the user picked a colour on the screen, read it with `ui.picked_color()`. 0: cancelled or failed, see `ui.screen_error()`. |
| `UIC_SCREENSHOT` | `arg` 1: the picture of `ui.screenshot(..)` is there, take it with `ui.screenshot_take()`. 0: failed. |

More about recent files and the screen is in [chapter 21](21-desktop-integration.md).

### Changed settings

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

### Sleep and background

`UIC_SUSPEND` has one of three values in `arg`:

| `arg` | Meaning | What to do |
|---|---|---|
| `1` | The system goes to sleep. | Save and close connections. |
| `2` | The app went to the background. The browser hid the tab (`visibilitychange`), or Android stopped the activity (`onStop`). | Save here too. The app may be ended without another message. |
| `0` | The system woke up, or the app is visible again. | Go on. |

To keep the system awake, use `plat::inhibit`, see [chapter 21](21-desktop-integration.md).

## Give widgets their ids

The library recognises a widget by its id, a `u32`. An id must be unique within a frame. Two widgets with the same id
break the tracking of hover and press. There are two ways to get ids, and you can mix them.

### Numbers as constants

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

### Names instead of numbers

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

### Find mistakes with ids

Test scripts and `jfgui_DEBUG=1` warn you in three cases:

* Two names give the same id.
* One id is used twice. The warning names it.
* A scope is still open at the end of the frame.
