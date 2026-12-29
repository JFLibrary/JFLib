# 6. Commands, menus, accelerators, popups

Most apps offer the same action in several places: in a menu, on a button and as a keyboard shortcut. In JFLib
you describe such an action once, as a command. The library then draws the menu rows, runs the shortcuts, greys
out what is not available and writes the tooltips. This chapter also covers everything that opens on top of the
window, from a small flyout to a ribbon.

| You want to | Read |
|---|---|
| build a menu bar with shortcuts | [Build a menu bar from commands](#build-a-menu-bar-from-commands) |
| open a context menu or a flyout of your own | [Open flyouts and context menus](#open-flyouts-and-context-menus) |
| show a calendar without a popup | [Show a calendar in place](#show-a-calendar-in-place) |
| run something later | [Run something later with a timer](#run-something-later-with-a-timer) |
| build a ribbon like in Office | [Build a ribbon](#build-a-ribbon) |
| write an editor for formatted documents | [Write a document editor](#write-a-document-editor) |
| copy text together with its formatting | [Copy in several formats](#copy-in-several-formats) |
| know how popups and system menu bars behave | [Details](#details) |

## Build a menu bar from commands

This takes a table of commands, menus that refer to them, one call in `frame` and one function that does the
work.

### 1. Describe the commands

Every command gets a number and a row in a table:

```rust
const CMD_OPEN: u32 = 1;
const CMD_SAVE: u32 = 2;
const CMD_UNDO: u32 = 3;
const CMD_GRID: u32 = 4;
const CMD_RESET: u32 = 5;
const CMD_RECENT0: u32 = 20; // .. 27

static CMDS: [Command; 4] = [
    //           id         label           icon          mods      key            CF_* state
    Command::new(CMD_OPEN, "Ö&ffnen…", IC_OPEN_FILE, MOD_CTRL, b'O' as u32, 0),
    Command::new(CMD_SAVE, "&Speichern", IC_SAVE, MOD_CTRL, b'S' as u32, 0),
    Command::new(CMD_UNDO, "&Rückgängig", IC_UNDO, MOD_CTRL, b'Z' as u32, CF_DISABLED),
    Command::new(CMD_GRID, "&Raster", IC_GRID, MOD_CTRL, b'G' as u32, 0),
];
```

| Argument of `Command::new` | Meaning |
|---|---|
| id | the command's number, not 0 |
| label | the text. `&` stands before the mnemonic, the letter that chooses the row in an open menu. `&&` is a literal `&`. |
| icon | an `IC_*` symbol, or 0 |
| mods | the modifier keys: `MOD_CTRL`, `MOD_SHIFT`, `MOD_ALT`, combined with `\|` |
| key | the key as `VK_*` from `ui::keys`. The numbers are those of Win32 on every system. |
| state | how the command starts, see [Disable, check or hide a command](#disable-check-or-hide-a-command) |

### 2. Build menus from them

A menu is a list of `Mi` rows. Menus can contain other menus:

```rust
static MENUBAR: [Mi; 2] = [Mi::Menu("&Datei", &M_FILE), Mi::Menu("&Ansicht", &M_VIEW)];
static M_FILE: [Mi; 5] = [
    Mi::Cmd(CMD_OPEN),
    Mi::Cmd(CMD_SAVE),
    Mi::Sep,
    Mi::Sub("&Zuletzt geöffnet", &M_RECENT),
    Mi::Item(CMD_RESET, "&Zurücksetzen", 0),
];
static M_RECENT: [Mi; 1] = [Mi::List(CMD_RECENT0, 8, "Keine Dateien")];
static M_VIEW: [Mi; 1] = [Mi::Cmd(CMD_GRID)];
```

| Row | Meaning |
|---|---|
| `Mi::Menu(label, rows)` | a menu of the menu bar |
| `Mi::Cmd(id)` | a command of the table, with its icon, shortcut and state |
| `Mi::Item(id, label, icon)` | a plain row without an entry in the table |
| `Mi::Sub(label, rows)` | a submenu |
| `Mi::List(first, max, placeholder)` | rows that you set at run time. Row k has the id `first + k`. Without rows the placeholder is shown. |
| `Mi::Sep` | a separator line |

### 3. Show the menu bar

Name both tables in the `AppDesc`, and draw the bar at the top of `frame`, before the widgets:

```rust
const DESC: AppDesc = AppDesc { title: "Mein Werkzeug", flags: AF_RESIZABLE, w: 900, h: 640,
    cmds: &CMDS, menubar: &MENUBAR, ..AppDesc::NONE };

// in frame, before the widgets:
ui.cmd_state(CMD_GRID, CF_CHECKABLE | if self.grid { CF_CHECKED } else { 0 });
ui.menu_list(CMD_RECENT0, &self.recent); // the rows of Mi::List (Vec<String>)
ui.menubar(None);                        // the menu bar of the AppDesc
```

### 4. Do the work

A chosen menu row, a click on a `cmd_button` and a shortcut all end in the same place. They queue a call of
`App::command(cmd, 0)`:

```rust
fn command(&mut self, _ui: &mut Ui, id: u32, _arg: u32) -> bool {
    match id {
        CMD_SAVE => self.save(),
        CMD_GRID => self.grid = !self.grid,
        _ => return false, // not one of mine
    }
    true
}
```

### Disable, check or hide a command

`cmd_state(cmd, flags)` sets the state of a command for every menu and button. It stays until you change it. Set
it in every frame from your data, as in step 3.

| Flag | Meaning |
|---|---|
| `CF_DISABLED` | grey, cannot be chosen |
| `CF_CHECKED` | with a check mark |
| `CF_CHECKABLE` | can have a check mark, so the menu keeps a column for it |
| `CF_HIDDEN` | not shown |

Give `CF_CHECKABLE` to every toggle, and to choices of which none may be set. A `menu_item` takes `ST_CHECKABLE` for
the same purpose. Without it the WinUI style leaves the column out of a menu that shows no icon and no mark, and the
labels move when the first mark appears.

### Shortcuts

A shortcut runs only when no widget has used the key first with `ui.key(VK_*)`. Two functions write a shortcut
the way the menus do, with the key names of the user interface's language:

| Function | Result |
|---|---|
| `accel_text(cmd)` | the shortcut of a command, for example "Strg+S" |
| `key_text(vk, mods)` | any key, for example "Strg+F5" |

A row can also show a key that is not in the command table, because your app handles it itself. An example is a
pane that takes its keys with `capture_shortcut`:

```rust
ui.menu_item_keys(id, label, &ui.key_text(VK_F5, MOD_CTRL));
```

The IDE of JFNetworker builds its menus this way.

### Take a shortcut before the text box gets it

A focused text box handles keys such as Ctrl+Z itself. An editor that owns the history of the whole document
wants them first. Call `capture_shortcut(vk, mods)` before your widgets. It reserves exactly this key
combination, even one that normally belongs to a text box.

> **Note:** Do not capture keys while a modal dialog for a draft or a file is open. The text boxes in the dialog
> need them.

jfWord uses this for undo and redo of the document and for inserting a paragraph.

## Open flyouts and context menus

A flyout is a small panel that opens next to a widget and closes on a click elsewhere. It can hold menu rows or
any other widgets.

### Show a flyout under a button

A drop-down button opens its flyout itself. You only draw the content while it is open:

```rust
ui.combobox(ID_SHAPE, &mut self.shape, &["Kreis", "Quadrat", "Dreieck"]);
ui.dropdown_button(ID_MORE, "Mehr");
if ui.flyout_begin(ID_MORE, FL_BELOW) {
    if self.more != 0 {
        ui.next_flags(ST_CHECKED);
    }
    if ui.menu_item(ID_MORE_A, "Option A") & EV_ACT != 0 {
        self.more ^= 1;
    }
    ui.menu_sep();
    ui.menu_cmd(CMD_SAVE);
}
ui.flyout_end(); // always, also when flyout_begin returned false
```

`flyout_begin(id, FL_*)` returns `true` while the flyout is open. For any other button, call `popup_open(id)`
when the button returns `EV_ACT`.

These widgets open something:

| Widget | What it does |
|---|---|
| `dropdown_button(id, label)` | opens popup `id` |
| `split_button(id, label)` | two parts: the main part returns `EV_ACT`, the arrow opens popup `id` |
| `combobox(id, &mut sel, list)` | a list to choose one entry from |

These rows go into a flyout, next to any other widget:

| Row | What it does |
|---|---|
| `menu_item(id, label)` | a plain row, `EV_ACT` when chosen |
| `menu_cmd(cmd)` | a command of the table |
| `menu_sep()` | a separator line |

> **Tip:** A popup that opens inside a flyout is drawn where its `flyout_begin` stands. Put a drop-down such as
> a `date_picker` or a `combobox` last in the flyout. Otherwise its list lies under the widgets that follow.

### Add a context menu to a widget

Call `context_menu` directly after the widget. The menu opens on a right click, with the menu key and with
Shift+F10:

```rust
ui.button(ID_RCLICK, "Rechtsklick hier");
ui.context_menu(&M_CTX); // the last widget's menu
```

You can also open a menu yourself. `menu_popup(menu)` opens one at the mouse pointer.

A widget without `context_menu` reports the menu key as a right click, `EV_RCLICK`. When you answer it with
`menu_popup`, the menu opens at the widget. [Chapter 27](27-keyboard.md) lists the keys.

### Open a menu at a point you learn later

A web engine answers a right click only a moment later, with the rows and the place of the menu. Open the menu
in the frame in which the answer comes:

```rust
if inp.ev & EV_RCLICK != 0 {
    self.page.context_menu(inp.x, inp.y);          // the engine answers later
}
if let Some(info) = self.page.take_context_menu() { // a later frame
    ui.menu_popup_at(&M_PAGE, inp.rect[0] + info.x, inp.rect[1] + info.y);
}
```

| Function | What it opens |
|---|---|
| `menu_popup_at(menu, x, y)` | a menu |
| `popup_open_at(id, x, y)` | a flyout of your own, drawn with `flyout_begin(id, ..)` as usual |

The point is in pixels of the window, like `last_rect`. In a canvas it is `UiInput::rect` plus the input's `x`
and `y`. `apps/viewtest` (`tests/menus.uis`) shows both functions.

### Close popups

| Function | What it closes |
|---|---|
| `popup_close()` | every popup |
| `popup_close_id(id)` | popup `id` and the popups opened inside it. The flyout around it stays open. |

A `date_picker` inside your flyout uses `popup_close_id`: when the user picks a day, only the calendar closes.

## Show a calendar in place

`date_picker` opens its calendar as a popup. `calendar` draws the same month directly into your layout, for a
panel or the date input of a web page. It returns `EV_ACT` when the user picked something:

```rust
let range = DateRange::new(CAL_WEEK, (2026, 11, 5), (2027, 2, 10));
if ui.calendar(ID_WEEK, &mut self.y, &mut self.m, &mut self.d, &range) & EV_ACT != 0 {
    let (year, week) = datetime::iso_week(self.y, self.m as u8, self.d as u8); // "2026-W48"
    self.page.set_value(&format!("{year}-W{week:02}"));
}
```

| Argument | Meaning |
|---|---|
| `id` | the widget's id |
| `&mut y`, `&mut m`, `&mut d` | the date: year, month, day |
| `&DateRange::new(mode, min, max)` | what the user picks, and the first and last date allowed |

The mode decides what one click picks:

| Mode | The user picks | The date becomes |
|---|---|---|
| `CAL_DAY` | a day | this day |
| `CAL_WEEK` | an ISO week. Rows start on Monday and show the week's number. | the Monday of the week |
| `CAL_MONTH` | one of the twelve months of a year | the 1st of the month |

`DateRange::DAYS` allows any day of the years 1 to 9999. Everything before `min` or after `max` is disabled, and
so are the arrows that lead there. In week mode the limits mean the weeks that hold these dates, in month mode
their months. When your app changes the date, the calendar shows its month again.

`jflib::datetime` has the matching helpers:

| Function | Result |
|---|---|
| `days_in_month` | the number of days |
| `weekday` | the day of the week, 0 is Monday |
| `iso_week(y, m, d) -> (year, week)` | the ISO week of a date |
| `iso_weeks_in_year` | how many ISO weeks a year has |
| `iso_week_monday(year, week)` | the Monday of a week |

`apps/viewtest` (`tests/calendar.uis`) shows both calendars in a flyout at a point of its page.

## Run something later with a timer

`ui.timer(id, ms)` calls `App::command(UIC_TIMER, id)` once, after `ms` milliseconds. Start it again in the
command to get a periodic timer:

```rust
UIC_TIMER if arg == TIMER_POLL => ui.timer(TIMER_POLL, 1000), // once more in a second
```

* Starting a timer whose id is already waiting replaces it.
* The library's own timers, for the caret and tooltips, arrive here too. Ignore ids you did not start.
* Up to 4096 timers with different ids can wait at the same time.
* Timers fire in the order of their deadlines. Equal deadlines fire in the order in which they were set.

## Build a ribbon

A ribbon is the band of command groups below the title bar that Office made popular. JFLib has the ribbon
itself, the row of registers above it and the page behind the File register. Your app still decides which
commands exist, when they are available and what they do.

For real examples see `apps/jfWord/src/ui/ribbon_ui.rs`, and `apps/JFDiagrammer/src/shell.rs`, `ribbon.rs` and
`backstage.rs`. The code of the library is in `ribbon.rs` and `ribbon_shell.rs` of `lib/ui`.

### Draw the groups

Describe each group first, then draw its controls only when the library asks for them:

```rust
let groups = [
    RibbonGroup::new(1300, "Schriftart", 314, 314),
    RibbonGroup::new(1310, "Absatz", 220, 120),
];
let layout = ui.ribbon_begin(ID_RIBBON, &groups);
for (index, group) in groups.iter().enumerate() {
    if let Some(mode) = ui.ribbon_group_begin(&layout, index, group) {
        self.group_controls(ui, index);          // ribbon_button, ribbon_tile, ...
        ui.ribbon_group_end(mode, group.label);
    }
}
ui.ribbon_end();
```

| Argument of `RibbonGroup::new` | Meaning |
|---|---|
| `id` | the group's id. Keep `id..=id+3` free for it. |
| `caption` | the text below the group |
| `preferred_width` | the width in DIP when there is room |
| `compact_width` | the smallest width in DIP that still shows all controls |

DIP are pixels that do not depend on the display scale. When the window gets narrow, the groups first shrink.
Then they collapse into flyouts with a label, starting from the right. `ribbon_group_begin` returns `None` for a
group that is collapsed and closed, so you draw nothing.

Two controls are made for ribbons:

| Control | Use |
|---|---|
| `ribbon_button` | a compact action with an icon |
| `ribbon_tile` | a tile that previews a text style |

### Add the register row

`ribbon_tabs(id, &mut sel, &tabs)` draws the registers above the ribbon, as wide as the box around them. It
returns `EV_ACT` when `sel` changed.

| Register | Meaning |
|---|---|
| `RibbonTab::file(label)` | the File register. Activating it returns `EV_OPEN`, and `sel` stays. |
| `RibbonTab::new(label)` | a normal register |
| `RibbonTab::context(label, set, argb)` | a register that belongs to a selection, such as a table. List it only while that selection exists. |

A context register has a coloured edge and shows the name of its set in the tooltip. In test scripts a register
is a `K_TAB` record, for example `click tab:"Start"`. Its id is `id + 1 + i`.

The selected register opens towards the ribbon. A style draws this with these functions:

| Function of `Style` | Draws |
|---|---|
| `Style::ribbon_tab` | one register |
| `ribbon_tabs_strip` | the strip behind the registers |
| `ribbon_box_flags`, `ribbon_band` | a style that paints the band itself returns 0 from the first and draws in the second |

### Access keys

The register row also runs the access keys, also called key tips. They let the user reach every command by
typing letters:

1. A tap on Alt or F10 shows a small badge with a key on every register.
2. The keys of a register show a badge on every command of its ribbon.
3. The keys of a command activate it in the next pass, like a click.

Esc goes back one step, a click ends the mode. The keys come from the labels in the current language. The first
free letter wins, without its accent. After that come "0A" to "0Z". The ribbon's own buttons take part by
themselves. For other controls there are functions:

| Function | Use |
|---|---|
| `keytip(2, label)` | gives another control of the ribbon a key |
| `keytip_keys(1, "1")` | gives a quick access button a fixed key |
| `keytips_level()` | tells which step is active, 0 is off |
| `keytips_off()` | ends the mode |

### Show the File page

`backstage_begin(id, back, &items, &mut sel, nav_w)` replaces the content of the window with the page of the
File register. On the left is a navigation pane with a back item, on the right a scrolling area. You fill that
area until `backstage_end()`.

| Result | Meaning |
|---|---|
| `Some(-1)` | the user went back, also with Esc |
| `Some(i)` | item `i` was activated |

The entries of the pane are `BackstageItem`s. Flags change them:

| Flag | Meaning |
|---|---|
| `BS_FOOTER` | at the bottom of the pane |
| `BS_ACTION` | an action, not a page |
| `BS_SEP` | with a separator line before it |

For a page of options, `settings_section(id, &mut settings, section)` shows one section of a settings schema.

## Write a document editor

An ordinary `textbox` is enough for most apps. The functions here are for editors that lay out their own text,
such as a word processor. They change nothing about ordinary text boxes.

### Read and set the selection

| Function | Meaning |
|---|---|
| `textbox_selection(id)` | the selection of the focused text box as `(anchor, caret)`. Read it after you drew the text box. |
| `textbox_select(id, text, anchor, caret)` | selects a part of a text box that already has the focus. `text` must be its exact current text. |

Both positions are byte offsets in the UTF-8 text. `textbox_select` returns `false` when an offset lies inside a
character or when the text box does not have the focus. Use the two functions to format a selection or to
highlight a search result.

### Edit text in a font and colour of your own

`textbox_presented(id, placeholder, &mut text, cap_flags, presentation)` draws a text field without a border.
Editing, selection, clipboard and IME, the input method for Chinese or Japanese, work as in every text box. Your
app owns the geometry of the page and the history of the document.

| Field of `TextboxPresentation` | Meaning |
|---|---|
| font, size | the font, and its size in physical pixels as a 24.8 fixed-point number |
| line height, baseline | the distance of the lines and the place of the text in them |
| foreground, background | the two colours |
| underline | whether the text is underlined |

### Add input to text you draw yourself

`textbox_surface(id, &mut text, cap_flags, &lines)` goes one step further. You draw the formatted text and own
the scrolling. The widget draws the selection and the caret on top, and handles keyboard, clipboard and IME.

You describe each visible line with a `TextSurfaceLine`:

| Part | Meaning |
|---|---|
| start, end | the byte offsets of the line in the UTF-8 text |
| rectangle | its place in absolute pixels |
| caret stops | one place for the caret at every character boundary |

Lines may span several pages and may differ in alignment and font. The text buffer can hold an entire story,
which is one continuous text of a document. `doc_core::StoryText` gives the offsets of its paragraphs.

After `EV_ACT`, `textbox_surface_change()` tells what the user changed. It returns the replaced range of the
original text and the inserted text. The position is the real one, even when the neighbouring characters are the
same. Then:

1. Apply the change to your document in one step.
2. Reject it there when it touches a protected field.
3. Build the layout again.

`apps/jfWord/src/ui/rich_ui.rs` shows this together with the source ranges of `doc_layout`.

### Rules for lines, spaces and pasted text

| Case | What to do |
|---|---|
| spaces at the end of a line | give them caret stops of their own (`Line::trailing` in `doc_layout`). The caret then moves along them, and a click behind the text lands behind them. |
| a line that wraps (`Line::wrapped`) | the next line starts at this line's `end`. Give `end` the place of the stop before it. The caret then stands on the next line, and a click behind the text stays on this one. |
| a click on your canvas below the surface | `TextSurfaceLine::hit(x, wrapped)` gives the position |
| pasted line breaks | CRLF and a single CR become LF. Your model decides which breaks start a new paragraph. |
| a paste that is too long | it is rejected before anything is deleted, never cut off |

Choose the capacity for the text as it is displayed. Count the expanded fields and the terminator.

## Copy in several formats

`clip_set_many` puts up to four versions of the same selection on the clipboard:

```rust
if ui.clip_set_many(&[(CLIP_TEXT, text.as_bytes()), (CLIP_HTML, &html), (CLIP_RTF, &rtf)]) == 0 {
    self.delete_selection(); // Cut: remove the text only after success
}
```

It returns `0` on success and `-1` on failure.

| Format | Content |
|---|---|
| `CLIP_TEXT` | plain text, UTF-8 without a NUL |
| `CLIP_HTML` | an HTML fragment, UTF-8 without a NUL. Pass the fragment as it is. |
| `CLIP_RTF` | RTF, binary |
| `CLIP_DOCX` | a versioned document fragment of `doc_io`, binary. It is private to JFLib and not a DOCX file. |

All formats together may have up to 64 MiB. `clip_has` tells whether a format is there, `clip_get` reads it.

* The library adds the CF_HTML frame on Windows and offers the MIME types on Linux.
* Ordinary text boxes still paste plain text only.
* Writing plain text or an image removes older formatted versions.
* Test scripts use a clipboard inside the process. They never change the clipboard of the user.

For whole documents there are more helpers:

| Function | Use |
|---|---|
| `doc_core::Document::copy_story_range` | copies a part with formatting, sources and the text of notes |
| `Editor::replace_story_fragment` | inserts it as one step of the document's history |
| `doc_io` | reads and writes RTF with fixed limits, and writes HTML |

`apps/jfWord/src/ui/rich_ui.rs` shows how to take the shortcuts and which format to prefer.

## Details

### Where popups appear

Popups are flyouts, menus, combo lists, the calendar of `date_picker`, context menus and tooltips. They close on
a press elsewhere in the app, with Esc, and when the app loses the keyboard.

A popup may be larger than its window. What lies outside becomes a borderless popup window of the system. The
app window owns it, and it never becomes the active window. Its input arrives as events of your window, so
nothing changes for your app.

| System | Where a popup may go |
|---|---|
| Windows, X11 | the work area of the monitor. Popups open below or to the right when there is room. Otherwise they open above, and submenus and context menus to the left. |
| Wayland | Wayland does not tell where a window is. A popup that fits stays inside the window. A larger one becomes an `xdg_popup`, which the compositor keeps on the screen. |
| Test runs without a window | inside the main window, unless the script sets a virtual screen with `screen X Y W H`, see [chapter 12](12-testing.md) |

### The menu bar on Mac and iPad

Here the menus of the `AppDesc` go into the menu bar of the system. A row chosen there runs like a row in the
window.

| System | Behaviour |
|---|---|
| macOS | the menus stand between the app menu and the Window menu, as in every Mac app. `ui.menubar(None)` of the main window draws no row. `MOD_CTRL` is the Command key. |
| iPadOS | the menus stand between the application menu and Window. Rows with a key also show while Command is held. The window keeps its own row. |

The iPad shows its menu bar only after a swipe down from the top or with the pointer at the top edge. That is
why the row in the window stays, for the finger.

A pass that does not call `menubar(None)` takes the menus out of the system's bar again, for a page without a
menu bar. Test runs keep the row in the window, and so does `jfgui_SYSMENU=0`. The code is in `plat::sysmenu`.

### Limits

The queues and stacks of a pass grow as needed. This holds for keys, commands, timers, pointer positions, hit
boxes, widget records, clips, tabs and canvases. Their upper limits exist only to stop runaway memory.

Windows, popups and menus can be nested only to a fixed depth. When such a limit holds something back, a
`UIWARN` names it once. Test scripts check this with `expect_warn`.

The event ring of the platform holds 256 events. A larger burst, for example from synthetic keys or a flooding
client, waits behind it in order, up to 65536 events. `plat::evq_dropped()` counts what is lost beyond that.
