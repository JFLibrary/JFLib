# 13. Pitfalls

This chapter collects mistakes that are easy to make and hard to find. Look here when a click seems to get lost, a picture
does not update or a script cannot write its file.

| What you see | Read |
|---|---|
| clicks get lost, or a click acts on another widget | [Give every widget its own id](#give-every-widget-its-own-id) |
| two windows with the same ids | [Use the same ids in several windows](#use-the-same-ids-in-several-windows) |
| a picture is out of date, the borrow checker complains | [Draw and show pictures](#draw-and-show-pictures) |
| an action happens several times | [Build the frame correctly](#build-the-frame-correctly) |
| the program ends, or a file is not written | [Errors, files and tools](#errors-files-and-tools) |

## Give every widget its own id

Two widgets with the same id in one frame share their hover and press state. Clicks then seem to get lost, or a click on
one acts on the other. This often happens next to widgets that take several ids. An example is a text box below a
segmented control: the segments already use `id + 1 ..`.

* Scripts print a `UIWARN` for an id that two widgets of one pass share, with both positions. So does `jfgui_DEBUG=1`.
* `expect_nowarn` in a script fails on it.

## Use the same ids in several windows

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

### What all windows share

* the theme and font size of the code editors
* the spell checker
* the folder a file dialog used last, and `filedlg_paths()`
* the ids of the dock's floating windows: the area's `id + 1 ..`

> **Note:** Two windows whose dock areas float panels need different ids for these areas.

### Which window a call with an id means

A call that names an id means the window being built, if that window has such a widget. Otherwise it depends on the call.
That is the case outside the passes, in `App::command` or a task, and in a window without the widget:

| Call | Which widget it takes |
|---|---|
| `code_status`, `code_events`, `code_diag` | the one in the first window that has it, the main window first |
| `code_popup_item`, `spell_errors` | the same |
| `code_find`, `code_reveal` | the first editor with this id that is built next |
| `richtext_link` | outside the passes the editor with this id in any window |
| `canvas_damage`, `canvas_gpu_damage` | the canvas with this id in every window |

## Draw and show pictures

### A canvas shows its change one frame late

`ui.canvas(...)` records the version of the content before you react to the input. When handling the returned `UiInput`
changes the content, bump the version and call `ui.repass()`. Otherwise the renderer, which redraws only changed
regions, shows the change one frame late. `--verify-dirty` reports this.

### An image does not update

A surface shown with `image`, `draw_image` or a `Draw` object is compared by its version. Bump the version on every
pixel change.

### The borrow checker complains

`ui.canvas`, `ui.title()` and a few others return borrows of `ui`. Clone or copy the value before the next `ui` call.

### An overlay spills over its neighbours

Wrap overlays over a canvas in `ui.clip_push(rect)` and `ui.clip_pop()`, so they never cover neighbouring panels. Boxes
placed with `next_rect` are fine next to normal children.

## Build the frame correctly

### Always close what you open

These calls come in pairs. Call the second one also when the first returned "closed":

| Opens | Closes |
|---|---|
| `flyout_begin` | `flyout_end` |
| `dialog_begin` | `dialog_end` |
| `window_begin` | `window_end` |
| `box_begin` | `box_end` |
| `list_begin` | `list_end` |

### Keep the work out of `frame`

`frame` may run several times per input event, until the layout has settled. Do structural work in `App::command`, see
[chapter 3](03-model.md).

## Errors, files and tools

| Topic | What to know |
|---|---|
| Panics | They end the program with exit code 3 and a crash line on stderr. |
| Decoders | They return `ERR_*` for bad input instead of panicking. |
| Paths on Windows | `/` works everywhere. The file dialog returns `/` too. |
| `shot` and `dump` in a script | They create no folders. `build_rs.py test` creates them for its scripts. For runs by hand create them yourself. |
| Python scripts that patch sources | `Path.write_text` writes CRLF on Windows, so use `write_bytes`. |
| Shell heredocs | They turn `\\n` into newlines. |
