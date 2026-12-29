# 38. Phones and tablets

The same app runs on a desktop, a tablet and a phone. JFLib adapts title bar, menus and dialogs by itself. What only
your app can know, such as which panels fit on a phone, you decide with one question: `ui.form_factor()`.

## Ask what the app runs on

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

`ui.mobile()` is true on a phone and on a tablet. The code is in [`lib/ui/form.rs`](../../lib/ui/form.rs).

The platform decides, never the window alone. So a narrow desktop window keeps the behaviour of the desktop. The limit of
600 DIP is Android's own (`sw600dp`):

* A turned phone stays a phone, because the shorter side counts.
* A tablet's app in a narrow split screen is laid out like a phone's.
* An iPad stays `FF_TABLET` in Split View, Slide Over and Stage Manager as long as the window is not that narrow. This is
  also true for a large window, because iPadOS owns the window and draws its controls ([APPLE.md](../APPLE.md) AP9).

## What the library does by itself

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

### The menu button

The button shows `IC_MENU` and is named "Menü". Its menu has the menus of the bar as submenus. Keys work as on the bar,
and so does closing it by a touch outside.

The other widgets of the row count as wide as in the last pass. Fill widgets, which take the room that is left, give way
but keep 64 DIP. So an image list beside the bar stays visible.

### The system's bars

Android paints the status bar, the navigation bar and the strip of a cut-out in the colours at the app's edges. The icons
are dark on light colours and light on dark ones. The system adds no scrim, which is a half-transparent veil. iOS does the
same around the safe area. An app with its own theme therefore gets bars in its own colours, not the system's.

## Decide what a phone shows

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

## Test it on the desktop

`jfgui_FORM` decides instead of the platform, everywhere. It takes `desktop`, `tablet` or `phone`:

```sh
jfgui_FORM=phone target/debug/notes --size 390x780
```

In a script use this line:

```uis
system env jfgui_FORM phone
```

Examples are `apps/gallery/tests/form_factor.uis` and `apps/androidGallery/tests/touch_phone.uis`.

## Test it on an emulator or simulator

| Device | How to get it |
|---|---|
| Android tablet | the emulator's profile `pixel_tablet` |
| Android phone | the same emulator with `adb shell wm size 1080x2400` and `wm density 420` |
| iPad, narrow window | `jfgui_IOS_WINDOW=320x1376` starts the app in a window of that size inside its scene |

320 is the width of Slide Over. The sizes of Split View and Stage Manager work likewise, and `plattest --test ipad` goes
through all of them.
