# 27. Keyboard operation

Every app built with JFLib can be used without a mouse. The library does most of the work, in its widgets and in
[`ui/kbnav.rs`](../../lib/ui/kbnav.rs). Your app only marks the places where its own layout means something, such as a tool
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

## The keys of every app

### Move the focus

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

### Use the focused widget

| Keys | Effect |
|---|---|
| Space, Enter | press the widget. Check boxes, radio buttons and switches only take Space, because Enter belongs to the dialog's default button. |
| Esc | goes to the widget first, a text box leaves the focus. Then come `UIC_ESCAPE` and the closing of the dialog. A tool window that got the keys through F6 gives them back. |
| menu key, Shift+F10 | opens the `context_menu` of the widget at its lower left corner, with the first row focused. In a list it belongs to the selected row. |
| Alt, F10, Alt+letter | the menu bar, see [chapter 6](06-commands-and-menus.md) |
| shortcuts of the command table | work everywhere |

A widget without a `context_menu` gets a right click (`EV_RCLICK`) from the menu key, and `menu_popup` opens at the widget.

### Move in lists, grids and trees

| Keys | Effect |
|---|---|
| Up, Down, Home, End, PgUp, PgDn | select a row |
| Enter | like a double click (`EV_DOUBLE`) |
| Space | the first check box of the selected row in a list, the check of the row in a tree |
| Ctrl+Up, Ctrl+Down, Ctrl+Home, Ctrl+End | move the selected row in a list with `LF_REORDER`. Your app gets `EV_DRAG` with from and to, as for a drop. |

The widgets in a row of your own are Tab stops only in the selected row.

### Change values

Arrows, PgUp, PgDn, Home and End change sliders, number boxes and the colour picker. The spectrum, the hue bar and the
alpha bar of the picker are Tab stops. With Shift they move 10 steps.

### Move a splitter

| Keys | Effect |
|---|---|
| F8, Shift+F8 | the next or previous splitter of split views, dock sides and dock groups |
| arrows | move it by 8 DIP |
| Shift+arrows | move it by 1 DIP |
| Home, End | move it to the ends |
| Enter, Esc, or F8 after the last one | go back |

## Where the focus goes with windows

| Window | Focus |
|---|---|
| dialog window | starts on its first control. The ring shows once a key is used. Esc closes the window at once, even when that control is a text box. |
| dialog inside the window (content dialog) | takes the focus and gives it back when it closes |
| popup, menu | gives the focus back to the widget that had it |
| tool window, dialog window | gives the keys back to its owner when it closes |

The focus ring appears only after a key was used. It is the `focus_ring` of the style, and every style draws one. In
high contrast it has the colour of the text.

## Mark your layout

| Call | Use |
|---|---|
| `ui.focus_group_begin(id)`, `ui.focus_group_end()` | make a tool bar, a row of segments or a grid of buttons one Tab stop. Id 0 means the current box. |
| `ui.group_arrived(id)` | asks whether the arrows reached this member in this pass. For a selection that follows the focus, such as tabs. |
| `ui.focus_pane_begin(id)`, `ui.focus_pane_end()` | mark a part of the window that F6 reaches. Dock areas and split views do it themselves. |
| `ui.next_flags(ST_NOFOCUS)` | before a button or swatch that is only decoration, so that it is no Tab stop |

> **Note:** Do not use F6, F8, Tab or the menu key as shortcuts unless your app needs them. A shortcut of the app wins.
> JFPainter keeps F5 to F8 for its windows, as paint.net does, and Ctrl+F6 still switches them.

## A widget of your own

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
the focus itself, see [chapter 5](05-widgets.md).

## A keyboard on Android

A keyboard connected to a phone or tablet works like the one of a computer: every key, held keys, shortcuts and dead
keys. A few things are different:

* **Back, volume and media keys** belong to the system, and the app gets no event for them. Only Back can become an Esc,
  see [chapter 36](36-sensors.md#handle-androids-back-key).
* **The right Alt** is AltGr when the keyboard's layout has characters for it, else a second Alt. Without a layout chosen
  Android puts characters on both: then it is AltGr for the keys that have one. The left Alt is always for the menu bar
  and shortcuts.
* **The layout** is the one that the user chose for the keyboard in the settings of Android. From Android 14 on it
  follows the language of the on-screen keyboard.
* **An app with its own `android/AndroidManifest.xml`** names `keyboard|navigation` in `configChanges`. Without them
  Android starts the activity anew when the keyboard comes or goes.

## Test the keyboard operation

In a test script ([chapter 12](12-testing.md)) you press keys and check where the focus is:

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
