# 37. The finger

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

## What a finger does by itself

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

### Small widgets are easy to hit

A finger is wider than a mouse pointer. A widget smaller than 44 DIP (pixels at 100 % scale) in a direction is
therefore hit as if it were 44 DIP wide around its middle.

* This only applies to touches on the background: a title bar, an empty bar, or a place without any widget.
* An exact hit on another widget stays what it is. So neighbours do not take touches from each other.
* A covered widget is not reached. Grips and splitters have a width of their own.
* The widget sees the finger moved by that distance, so a slider does not jump.
* A mouse sees none of this, and nothing is drawn differently.

## Decide what a widget does with a finger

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

## Zoom and move with two fingers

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

### When the first finger already began to draw

* **Its press is younger than 200 ms:** it is taken back for the pair, and `taken_back` is true. Undo what the press
  began. Its release comes through as usual.
* **Its stroke is older:** it goes on, and `touch_two` stays `None` until it ends.

### Read every finger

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

## Make a part of a widget draggable

Some parts have no hit box of their own. A hit box is the rectangle in which a widget receives the pointer. The handle
inside a list row is an example. Call `ui.touch_drag()` after such a widget: a finger that starts on its rectangle then
drags instead of scrolling. `apps/androidGallery/pg_lists.rs` shows it. Apps otherwise call nothing.

## Notice whether the user has a finger or a mouse

`ui.touch_mode()` is true while the pointer is a finger, that is, when the last pointer event came from one. On Android
and in a browser with `pointer: coarse` it is true from the first frame on.

In this mode there are no scroll bars of any kind, also none from `ui.scrollbar`. The room they would take stays, so
nothing jumps; on a phone or a tablet (`ui.mobile()`) a view keeps none. A real mouse brings them back, also over DeX or USB, and its wheel on Android counts too.

## Move and resize windows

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

## The on-screen keyboard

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

## The rules in detail

You need this part when a gesture does something you did not expect. One recogniser decides for every platform
([`lib/ui/touch.rs`](../../lib/ui/touch.rs)), including the physics of the fling. The *slop* is the distance a finger may
move and still count as resting: 8 DIP. On Android the slop, the speeds and the long-press time are the device's
(`ViewConfiguration`).

### Tap

A finger that lifts within the slop clicks where it came down. Press and release come in one frame. A scroll that
starts instead therefore shows no press. A finger that rolls off the button within the slop still clicks it.

### Scroll

* The position follows the finger's pixels, without smoothing.
* The direction is locked. A view that scrolls both ways stays free, unless the finger starts along an axis.
* The innermost view takes what it can, and the rest goes to the next one.
* The way of the slop is not lost and causes no jump. It is caught up over the next 16 DIP.

### Fling

| Property | Value |
|---|---|
| speed that starts it | 50 to 8000 DIP/s, by least squares over the last 100 ms |
| no fling | the finger rested for 40 ms before it lifted |
| curve and friction | those of Android's `OverScroller` |
| end | it hands over along the same views and ends at the limit of the last one |

A finger that stops a fling and then moves on scrolls again.

### Long press

After 400 ms the right button comes. On Android the system gives its long-press feedback. If the finger then moves, the
same decision as for every other movement follows.

An app that was busy gets the finger late. What counts then is how long the finger itself rested, by the times of its
samples: a short tap stays a click however late it is handled. As long as only the late touch is known, the 400 ms count
from the moment the app handled it. The same goes for the hover after 100 ms and for `TF_HOLD`.

### Second finger

A second finger takes nothing from the first.

| The first finger | When a second one comes |
|---|---|
| nothing is decided yet | it is no tap and no long press any more |
| lifts while it scrolls | the scroll goes on with the other finger |
| lifts while it presses | the press ends |
| lifts in any other case | nothing happens until the last finger lifts |

### Pen and system

* While a pen is down or hovers, and for 500 ms after it left, a finger is a palm. It causes no event and no finger
  mode.
* A pen that comes down ends the fingers on the screen.
* The system can take a finger away (`Cancel`). A press is then released outside everything, without a click or a fling.

### Which widget gets the finger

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

## Forward fingers from a new host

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

## Differences between the platforms

| System | Where fingers come from |
|---|---|
| Android | every tool but a mouse and a pen |
| Browser | `pointerType` touch |
| Windows | `WM_POINTER` of `PT_TOUCH` |
| Wayland | `wl_touch` |
| X11 | the touch events of XInput 2.2 |

On the desktop there is no mouse emulation, and no event comes twice.

### Windows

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

### Wayland

The code is in `linux_wl_input.rs`.

* `wl_touch` belongs to the window of its surface, for a popup to its owner. The scale is the window's.
* `xdg_toplevel.move` and `resize` get the finger's serial, so the compositor follows it.
* Child windows follow through the library's drag.

### X11

The code is in `linux_x11_xi.rs`.

* `XI_TouchBegin`, `Update` and `End` come from the master devices, on a server with XI 2.2.
* A window that selects them gets no emulated pointer.
* The window manager's moveresize follows only a pointer. So the library moves such a window itself, in root coordinates.

## Frames and speed

While a finger is down or a fling runs, `frame_delay` is 0. That means a frame on every vsync, in the browser on
`requestAnimationFrame`. All samples of a frame make one pass. Without a finger the app sleeps as always.

While a finger scrolls, the picture is moved by a copy (`scrollcopy.rs`) whenever that is possible, for flat cells too.
What has to be drawn anew stays small. Measured on a Samsung SM-A566B with 120 Hz, on the start page:

| What was measured | Before | After |
|---|---|---|
| a frame, the median (`dumpsys gfxinfo`) | 24 ms | 11 ms |
| `nativeRender` | about 12 ms | about 6 ms |

These numbers belong to the Bitmap path, `apps/androidGallery/README.md` has more. The numbers of the UI thread through
the GPU and at the screen's whole resolution are in [GPU.md](../GPU.md), "Ausgabe unter Android". A debug APK started with the
extra `jfgui_PERF` `1` logs `nativeRender` under the tag `jfgui-perf`.

## Test the finger

[Chapter 12](12-testing.md) describes the script commands for touch. These scripts run on Windows and Linux:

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
