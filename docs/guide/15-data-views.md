# 15. Data views and app shells

Business apps are made of a few recurring parts: a navigation pane, a command bar, tables, status badges,
charts, panels the user can move. JFLib brings these parts, so that you only fill them with your data. This
chapter shows them, and also how an app speaks several languages.

| You want to | Read |
|---|---|
| show many rows or a hierarchy | [Tables](#show-rows-in-a-table), [Trees](#show-a-tree) |
| build the frame of an app | [App shell](#build-the-app-shell) |
| let the user arrange panels | [Docking](#let-the-user-dock-panels) |
| draw values | [Small charts](#draw-small-charts), [Line charts](#draw-a-line-chart-over-time) |
| translate an app | [Languages](#languages), [Check the catalogues](#check-the-translation-catalogues) |
| sort, format and phrase texts per language | [Sorting](#sort-and-compare-texts), [Messages](#write-messages-with-placeholders), [Formats](#format-numbers-dates-and-money) |
| support Arabic or Hebrew | [Right to left](#support-right-to-left-languages) |

The parts live in `lib/ui/data.rs`, `shell.rs`, `dock.rs`, `chart.rs`, `notify.rs` and `datepick.rs`. The
console of BackupCraft is the large example in the repository.

Every style draws them. The default painters use the theme tokens, and a style may bring its own through
`StyleData` and `StyleShell`, see [STYLES.md](../STYLES.md).

## Show rows in a table

A grid is a table with sorting, columns the user can resize and multiple selection. It is virtualized, which
means that your app emits only the rows the grid asks for.

```rust
let cols = [GridCol::new("Name", 240).flags(GC_FILL), GridCol::new("Größe", 110)];
let keys: Vec<u64> = self.rows.iter().map(|r| r.key).collect();
let (first, end) = ui.grid_begin(ID_GRID, &mut self.grid, &cols, &keys);
for i in first..end {
    let r = &self.rows[i as usize];
    ui.grid_row(&mut self.grid, i);
    ui.grid_text(&self.grid, 0, &r.name);
    ui.grid_text(&self.grid, 1, &r.size);
}
let ev = ui.grid_end(&mut self.grid);
if ev.sort_changed { /* sort self.rows by self.grid.sort */ }
```

Step by step:

1. Your app keeps a `GridState` (`self.grid`) from frame to frame.
2. `grid_begin` gets the columns and one key per row, in display order. The column with `GC_FILL` takes the
   width the others leave.
3. It returns the range of rows to emit.
4. `grid_row` starts a row, `grid_text` writes a text into a column.
5. `grid_end` tells what the user did.

To put something else into a cell, call `grid_cell(st, c)` first. The next widget goes into that cell, for
example a badge, or an icon with a text.

The value of `grid_end` has these fields:

| Field | Meaning |
|---|---|
| `ev.ev` | `EV_ACT`: the selection changed. `EV_DOUBLE`: a row was double-clicked. `EV_RCLICK`: a row was right-clicked. |
| `ev.row` | the row of `EV_DOUBLE` or `EV_RCLICK` |
| `ev.sort_changed` | the user clicked a column header: sort your rows by `self.grid.sort` |

The selection is kept by key, so it survives a reload of the data. You find it in `self.grid.sel`, or in
display order with `selected_in_order`.

## Show a tree

Your app turns its hierarchy into a flat list of visible rows. `TreeState::expanded` says which nodes are open.
Then one call draws the tree:

```rust
let ev = ui.tree(ID_TREE, &mut self.tree, &rows, 0);    // 0: the row height of the grid
```

Each `TreeRow` describes one line:

| Field | Meaning |
|---|---|
| `key` | the stable key of the node |
| `depth` | how deep it lies in the tree |
| `has_children` | whether it can be opened |
| `check` | the state of its check box: 0 off, 1 on, 2 partly. `None` means no check box. |
| `icon`, `label` | what the row shows |
| `detail` | an optional second text after the label, a size for example |

The returned event reports nodes that were opened or closed and check boxes that were toggled. Use the opening
to load children only when they are needed.

## Show a status

| Call | Shows |
|---|---|
| `badge(kind, label)` | a small pill with a text |
| `status_dot(kind)` | a coloured dot |
| `meter(id, value, max, kind)` | a bar that shows how full something is |

The kinds are the `BADGE_*` constants: neutral, info, ok, warn, crit and accent. Their colours are the theme
tokens `T_OK`, `T_WARN`, `T_CRIT` and `T_INFO`, with `_BG` at the end for the background.

## Build the app shell

The shell is what stays around your content: navigation, commands, titles and messages.

### Add a navigation pane

```rust
ui.nav_begin(ID_NAV, &mut self.nav);                    // state: self.nav: NavState
ui.nav_section("Start");
if ui.nav_item(ID_HOME, IC_HOME, "Overview", self.page == 0, None) & EV_ACT != 0 {
    self.page = 0;
}
if ui.nav_item(ID_JOBS, IC_HISTORY, "Jobs", self.page == 1, Some("2")) & EV_ACT != 0 {
    self.page = 1;
}
ui.nav_footer();                                        // what follows stays at the bottom
if ui.nav_item(ID_SETTINGS, IC_SETTINGS, "Settings", self.page == 2, None) & EV_ACT != 0 {
    self.page = 2;
}
ui.nav_end();
```

`nav_item` returns `EV_ACT` when the entry was clicked. Its arguments, in this order:

| Argument | Meaning |
|---|---|
| `id` | the id of the entry |
| `icon`, `label` | what it shows |
| `selected` | whether it is the current page |
| `badge` | an optional short text at the end, a count for example |

The pane is wide, or compact with icons only. `NavState` remembers which.

### Offer commands and split the page

| Function | Part |
|---|---|
| `command_bar(id, &[CmdItem])` | a row of primary and secondary commands. Returns `Option<u32>`, the id of the clicked one. What does not fit goes into an overflow menu. |
| `split_begin(id, pos, vertical)` | starts two panes with a splitter the user can drag, for a list and its details, say |
| `split_next` | ends the first pane and starts the second |
| `split_end(&mut pos)` | ends both and stores the new position |

### Title a page and show its details

| Function | Part |
|---|---|
| `page_header` | a page title with a line below it |
| `breadcrumb` | the path to the current page |
| `key_value` | a row with a label and its value |
| `empty_state` | what an empty page says, with a call to action |
| `link` | a text that acts like a link |

### Let the user choose

| Function | Part |
|---|---|
| `segmented(id, &mut sel, items)` | a segmented control, for filters or kinds of a schedule |
| `wizard_steps(id, steps, current, states)` | the list of steps beside a wizard that fills the page |
| `date_picker` | a date, chosen in a month calendar that opens |
| `time_box` | a time of day |
| `weekday_toggles` | the days of the week as a bit mask, for schedules |
| `calendar(id, &mut y, &mut m, &mut d, &DateRange)` | the month calendar of `date_picker` in place, for a panel or a flyout of your own |

`DateRange` says what the calendar picks and between which dates. `CAL_DAY` picks a day. `CAL_WEEK` picks an ISO week
and gives its Monday. `CAL_MONTH` picks a month and gives its first day.

### Show a card that does one thing

`action_card(id, name, &CardDesc)` is a card or a list row that does one thing when it is chosen: a template on
a start page or a recent file, for example.

| What it can show | Notes |
|---|---|
| title | with an icon and a badge beside it |
| text | wrapped or cut |
| caption | at the far end |
| picture area | with a drawing of your app |

Set its look before the call:

| Setting | Effect |
|---|---|
| `next_size` | the width of the card |
| `ST_SUBTLE` | a list row instead of a card |
| `ST_CHECKED` | selected |
| `ST_DISABLED` | cannot be chosen |

Cards in one row all take the row's height. A card is one Tab stop. Screen readers and scripts see a button
called `name`. The code is in [`ui/action_card.rs`](../../lib/ui/action_card.rs).

### Show a notification or that the app is busy

| Function | Part |
|---|---|
| `toast(kind, title, msg, ms)` | a notification that disappears after `ms` milliseconds, with 0 after 5 seconds. The kinds are `IB_INFO`, `IB_SUCCESS`, `IB_WARNING` and `IB_ERROR`. |
| `toast_host()` | draws the notifications. Call it once per frame, last. |
| `spinner(id, size)` | a turning ring while something loads |
| `progress_indeterminate(id)` | a progress bar without a known end |

Screen readers and scripts see three things of a notification: the card with its title, its message
(`text:"…"`) and its close button.

## Let the user dock panels

A dock area has your document in the middle and panels around it, at the left, right and bottom. The panels are
tabs in groups, with splitters between them. The user can:

* drag a tab onto a drop marker to move the panel,
* float a panel in a small window of its own and dock it again,
* hide a panel,
* collapse a side to a narrow rail of icons.

Your app keeps the layout in a `DockState` and describes its panels in every frame. The area then hands out the
places, and you fill them one by one:

```rust
// state: dock: DockState (DockState::load(&text) at the start, dock.save() to keep it)
let panels = [
    DockPanel::new(P_FILES, "Dateien", IC_FOLDER).at(DOCK_LEFT, 0),
    DockPanel::new(P_OUTLINE, "Gliederung", IC_BULLETED_LIST).at(DOCK_LEFT, 0), // a tab beside it
    DockPanel::new(P_PROPS, "Eigenschaften", IC_SETTINGS).at(DOCK_RIGHT, 0),
    DockPanel::new(P_OUTPUT, "Ausgabe", IC_DOCUMENT).at(DOCK_BOTTOM, 0).flags(DP_NOCLOSE),
    DockPanel::new(P_HISTORY, "Verlauf", IC_HISTORY).at(DOCK_RIGHT, 1).flags(DP_HIDDEN),
];
ui.dock_begin(ID_DOCK, &mut self.dock, &panels); // fills the rest of the box (or next_size)
while let Some(p) = ui.dock_next(&mut self.dock) {
    match p {
        DOCK_CENTER => self.document(ui), // the middle, always first
        P_FILES => self.files(ui),        // each in a vertical box that clips
        _ => {}
    }
}
if ui.dock_end(&mut self.dock) {
    self.settings_dirty = true; // the user changed the layout: store self.dock.save()
}
```

A command of the app, say a menu item or Ctrl+3, can show a panel and give it the keyboard:

```rust
self.dock.focus(P_PROPS);
```

The code is in [`ui/dock.rs`](../../lib/ui/dock.rs).

### Describe a panel

`DockPanel::new` takes an id, a title and an icon. The id must not be 0. It should never change, because the saved
layout refers to it.

`DockPanel::at(side, group)` sets only the *first* place. Panels with the same group number start as tabs of one
group, and the groups follow each other by number. At the left and right the groups lie one above the other, at the
bottom side by side.

| Flag | Effect |
|---|---|
| `DP_HIDDEN` | starts hidden |
| `DP_NOCLOSE` | has no hide button |
| `DP_NOFLOAT` | never floats |
| `DP_GROUP` | takes its whole group along, see [Move a whole group](#move-a-whole-group) |
| `DP_ASK` | is not hidden at once. `DockState::hide_asked` returns its id, so that your app can ask first and then call `hide`. |

A panel that your app no longer describes stays in the layout but is not shown.

### What the user can do with the mouse

Each group has a strip with its tabs, a menu, a collapse button and a hide button. The menu can float the panel,
dock it to a side, collapse the side or hide the panel.

| Action | Result |
|---|---|
| Drag a tab | moves this panel |
| Drag the empty part of a strip | moves the whole group |
| Release over a marker at an edge of the area | docks at that side |
| Release over a marker on a group | docks as a tab, before or after the group |
| Release over a tab strip | inserts the tab there |
| Release anywhere else, also outside the window | the panel floats in a tool window |
| Drag a splitter | changes the size, which the layout stores |
| Esc | cancels the drag. The release is then not a click. |

A floating window goes back in several ways. Its tabs can be dragged onto the markers. Its pin button, or a
double click, docks it where it came from. Its close button hides its panels.

> **Note:** A drag starts only after the button was held for `DOCK_HOLD_MS` (300 ms). So a slip of the hand
> during a click neither moves nor floats a panel. Clicks, double clicks, the menu and the splitters need no hold.

### Move a whole group

Some panels belong together, for example the developer tools of an app. Give them `DP_GROUP`. As long as such a
panel is the shown tab, these actions move or float every tab of its group:

* the entries "Links / Rechts / Unten andocken" and "Lösen" (dock left, right or at the bottom, and float) of the
  group's menu,
* a double click on the empty part of the strip.

The tabs keep their order, and the shown one stays shown. Without the flag these actions take the shown panel
alone. A double click on a tab always floats only that panel.

Your own commands do the same with `DockState::dock_group_to(id, side)` and `float_group(id, rect)`.

### Change the layout from code

These methods of `DockState` change something:

| Method | Effect |
|---|---|
| `show`, `hide`, `toggle` | show or hide a panel |
| `focus` | shows a panel and gives it the keyboard |
| `activate` | makes a panel the shown tab of its group |
| `float`, `dock_to` | floats a panel, docks it to a side |
| `float_group`, `dock_group_to` | the same for its whole group |
| `collapse` | collapses a side or opens it again |
| `set_size` | the size of a side |
| `reset` | the first layout again |

These tell you how things are, for menus and status lines:

| Method | Returns |
|---|---|
| `groups(side)` | the tab groups of a side |
| `floats()` | the panels of every floating window |
| `hidden_panels()` | the hidden panels |
| `side(id)` | where a panel is |
| `visible` | whether it is docked or floating, so not hidden |
| `front` | whether it is the shown tab of its group |
| `shown` | whether its content is on the screen |
| `size` | the size of a side |

`show` brings a panel back between the neighbours it had in its group, whichever of them are back already. So
panels hidden one by one and shown again in any order keep their tab order. `save` and `load` keep this order
too.

### Save the layout

`save()` returns a few lines of text, and `load(text)` reads them. The first line is `dock 1`. When the text is no
dock layout, `load` returns `None`. Unknown lines and bad values are skipped.

### Use the keyboard

| Keys | Effect |
|---|---|
| Left, Right, Home, End | switch tabs while the strip has the focus. The strip of a group is one focus stop. |
| Menu key, Shift+F10 | open the group's menu |
| Ctrl+PgDn, Ctrl+PgUp | switch tabs while the focus is anywhere in the group |

A mirrored window for a right-to-left language shows the left side at the right, together with its markers. Menus
and markers name the sides as the user sees them.

### Test docking in scripts

A plain `drag` lasts 128 ms and never gets past the hold. Tell the script to hold longer:

```uis
drag tab:"Eigenschaften" 460,200 hold 320     # hold, then drag

down tab:"Eigenschaften"                      # the same in single steps
wait 320
move 460,200
up
```

A `move` during the hold does not count towards the drag. The first floating window is `window 501` when the id
of the area is 500. After `window any`, a `drag` with `hold 320` pulls its tab onto a marker of the main window.

The app `apps/docktest` tests all of this:

| Topic | Scripts in its folder `tests/` |
|---|---|
| Mouse | `drag.uis`, `hold.uis`, `float.uis`, `group.uis` |
| Layout | `layout.uis`, `save.uis`, `load.uis`, `order.uis` |
| Keyboard, right to left, pictures | `keys.uis`, `rtl.uis`, `shots.uis` |

### Details

* **What you see during the hold.** Once the time is over, the pointer becomes the move cursor and the tab shows
  that it can be moved. Painters get `DOCK_TAB_HOLD` in the `sp.flags` of `StyleShell::dock_tab`. On the empty
  part of a strip every tab of the group shows it.
* **When the drag starts.** It starts when the pointer moves past the usual threshold, counted from where it is
  when the hold ends. Movement during the hold cancels nothing and never counts.
* **Release without a drag.** It is a click if it is over the tab. Esc also cancels a hold.
* **Floating windows.** They are tool windows (`WF_TOOL`), six at most (`DOCK_FLOAT_MAX`).
* **Their ids.** In the main window they are `ID + 1 .. ID + DOCK_FLOAT_MAX`, in general
  `dock_float_id(ID, window, k)`. An area with the same id in another window floats in windows of its own.
* **Painters.** They are `StyleShell::dock_*`. The stock ones use the theme tokens.
* **JFPainter** uses a different model: its palettes float inside the main window. See its
  [`src/workspace/panels/dock.rs`](https://github.com/JFLibrary/JFPainter/blob/main/src/workspace/panels/dock.rs).

## Draw small charts

These charts need only a list of values:

| Function | Draws |
|---|---|
| `sparkline(id, values, color)` | a small line with a filled area, without axes |
| `bar_chart(id, labels, &[BarSeries], stacked)` | bars side by side, or stacked |
| `donut(id, &[DonutSlice], center, sub)` | a ring of slices, with a text and a smaller line in the middle |
| `legend(items)` | the names and colours of the series |

A colour of 0 takes the next colour of the style's chart palette.

## Draw a line chart over time

`line_chart` shows values that keep coming in, such as metrics or measurements. Your app keeps each series in a
`SeriesBuf`. This is a ring of `(t, value)` points with a fixed capacity, and a full one drops its oldest point.
The chart is described anew in every frame:

```rust
// state: p50, p95: SeriesBuf (SeriesBuf::new(1200)), faults: Vec<(f64, &'static str)>
self.p50.push(t, 0.012); // t in s, never decreasing; the value in s; f64::NAN is a gap
let series = [
    LcSeries::new("p50", &self.p50).unit(LcUnit::Secs),
    LcSeries::new("p95", &self.p95).pal(3).unit(LcUnit::Secs),
];
let crit = ui.color(T_CRIT);
let marks: Vec<LcMarker> = self.faults.iter().map(|f| LcMarker::line(f.0, f.1).color(crit)).collect();
let slo = [LcThreshold::new(0.25, "SLO 250 ms")];
let chart = LineChart::new(&series).name("Latenz").follow(60.0).y_range(0.0, f64::NAN).markers(&marks).thresholds(&slo);
ui.next_size(-1, 240); // the plot with its axes and the legend below it
if let Some((i, t)) = ui.line_chart(ID_LATENCY, &chart) {
    // the pointer is over series i at its point t
}
```

This chart shows the last 60 seconds of two latencies. Every fault is a vertical line, and the limit of 250 ms is
a dashed one.

### Set the time axis

| Setting | Meaning |
|---|---|
| `follow(span)` | shows the newest `span`. While there are fewer data, the view starts at the first point. |
| `x_range(a, b)` | shows a fixed part. To pause a chart, keep `chart.view()` and pass it here. |
| `x_axis` | how the axis is labelled, one of the constants below |

| Constant | Labels |
|---|---|
| `LX_SECS` | time in seconds, the default: `0:05`, `1:00`, `1:30`, from an hour on `1:00:00`. Below one second with decimals. |
| `LX_NANOS` | the same for a clock in nanoseconds, for example of a simulation |
| `LX_NUM` | plain numbers |

### Set the value axis

`y_range(from, to)` sets the ends. An end that is NaN is automatic: it covers the visible values and the
thresholds, out to the next tick. The ticks have round steps (1, 2, 2.5 or 5 × 10^k).

The unit of the first series labels the axis:

| Unit | Example |
|---|---|
| `LcUnit::Secs` | ns, µs, ms or s, whatever fits |
| `LcUnit::Si("B")` | kB, MB, GB. Also for `"bit/s"`. |
| `LcUnit::Num("req/s")` | 1,5k req/s. Also for `"%"`, and `""` gives plain numbers. |

`unit.text(v, ui.decimal_sep())` writes a value exactly as the chart does. This is useful for a tile with the
current value beside it.

### Style series, markers and thresholds

| Part | How it looks |
|---|---|
| Series | a line. `.area()` adds a translucent fill. |
| Colour of a series | colour 0 takes the palette colour `.pal(k)`, without `.pal` the colour of the series' index |
| `LcMarker::line` | a vertical line with a tag at the top |
| `LcMarker::range` | a shaded range with a tag at the top |
| `LcThreshold` | a dashed line with a tag at its right end |

Tags never overlap. A marker's tag takes the first of up to three rows that has room. If there is none, the tag is
left out, but the hover card still lists the markers under the pointer with their time.

### How the user reads values

Hovering shows a crosshair at the nearest point, a dot on every series and a card with the value of every series
there. `line_chart` returns the series nearest to the pointer and that x. It runs one more pass when they change,
so that a readout above the chart is current.

The plot is also a Tab stop with a cursor of its own. Crosshair and card follow it:

| Key | Effect |
|---|---|
| Left, Right | the previous or next point of the series |
| Up, Down | another series |
| Home, End | the first or last point |
| Esc | ends the cursor |
| Click | puts the cursor on the point under the pointer |

### Details

* **No points.** The chart shows its `empty` text. The default is "Keine Daten" in the UI language.
* **Many points.** Up to two points per pixel column are drawn as they are. More become one band per column, from
  the smallest to the largest value (`SeriesBuf::columns`). So 100 000 points draw as fast as 500.
* **Caching.** Statistics and drawing are kept per id until the view or a series' `ver()` changes. A change reads
  the visible points once, which takes about a millisecond for 100 000.
* **High contrast.** The chart uses the scheme's colours and a dash pattern per series, also in the legend. There
  are no fills.
* **Mirrored windows.** The plot keeps its order from left to right, the legend is mirrored.
* **Screen readers.** They get a `K_CANVAS` record whose label sums the chart up: "Latenz – p50: aktuell 12 ms,
  min. 9,8 ms, max. 41 ms; ...". Axis labels, tags and the card's rows are `K_TEXT` records.
* **Screen readers with the cursor.** The label then starts with the cursor's point, such as
  "p95, 1:45: 88,1 ms. Latenz – ...". So the values can be read one by one.

To see and test it, open the page "Metriken" of `apps/datagallery`. Its scripts are `tests/linechart.uis` and
`linechart_hc.uis`. `uitest --only chart` checks the ring and the maths of the axes.

## Languages

An app writes its texts in German in the source code. A catalogue, a table with one column per language, brings
the translations. JFLib then picks the column that fits the user.

### Translate an app

A catalogue is a TSV file: cells separated by tabs. The first line names the languages, every other line is one
text with the German source first:

```text
de	en	fr
Neuer Job	New job	Nouvelle tâche
```

Install it at the start of the app:

```rust
ui::main!({
    i18n::set_catalog(i18n::Catalog::from_tsv(include_str!("locales/ui.tsv")));
    ui::launch(&DESC.translated(), App::new(), &style::STYLE)
});
```

| Call | Translates |
|---|---|
| `i18n::t(s)` | one text |
| `DESC.translated()` | the title, the command labels and the menu bar of a static app description |
| `i18n::menu(table)` | a static menu, for example a context menu |

BackupCraft wraps these calls in a file of its own, `src/tr.rs`.

### Which language the user sees

The first of these that is there decides:

1. The app chose a language itself, for example on its settings page: `i18n::set_language(LANG_EN)` or
   `set_language_code("fr")`.
2. The option `--lang` or the variable `jfgui_LANG`. Both take a language such as `fr-CA`, or a list such as
   `fr-CA:en`. `ui::main!` reads them.
3. With a window, the system's languages:

| System | Source |
|---|---|
| Windows | the UI languages |
| Linux | `LANGUAGE`, `LC_*`, `LANG` |
| macOS, phones, browser | the languages the user prefers there |

If the catalogue does not have the language, the app shows English, and without English the source text.

> **Note:** A run without a window stays German, so that its pictures are the same on every machine. A script
> picks another language with `#!args --lang ar`.

### The texts of the library

The library has texts too: in the file dialog, the names of shortcuts, the date picker, the tree, the tabs and
the command bar. They follow the language of your catalogue. `i18n::library_languages()` lists what they know:
German, English, French, Spanish, Italian, Dutch, Polish, Arabic and Hebrew. Every other language gets English.

| Your app | What to do |
|---|---|
| has no catalogue | it stays German, the library's texts too |
| has texts that need no translation | install a catalogue that only names languages: `Catalog::from_tsv("de\ten\tfr\tar\n")`. The library then follows the user. |
| has fewer languages than the library | add `Catalog::with_library_languages()`. In the added languages the library's texts follow the user, and Arabic and Hebrew mirror the window. Your own texts show English. |

The demos and `apps/gallery` use the last way. In the browser Arabic and Hebrew stay out, because the bundle has no
font for them. Those users get English.

## Check the translation catalogues

This command compares the texts in the sources with the catalogues, for every app that has one
(`apps/NAME/**/locales/*.tsv`) and for the library:

```sh
python build_rs.py i18n                  # all apps and the library
python build_rs.py i18n APP              # the gaps of one app, also its unused rows
python build_rs.py i18n lib              # the library's tr("…") against LIB_TEXTS
python build_rs.py i18n APP --update     # add the missing texts to the catalogue
python build_rs.py i18n --check          # what the test suite runs
```

The code is in [`tools/i18n_check.py`](../../tools/i18n_check.py).

### Read the report

| Report | Meaning |
|---|---|
| `missing` | a text of the sources has no row. The app shows it in German in every language. |
| `untranslated` | a row has an empty or missing cell for a language |
| `unused` | the text of a row is no string literal of the app's sources any more. These are only counted. `--unused` or `i18n APP` lists them. |
| `error` | a translation is wrong, see below |

These are errors:

* The placeholders differ from the source: `{}`, `{0}`, `{name}`, or the kinds as in `{n, number}`.
* A `plural` has no `other`, or lacks a category of its language. Polish (`pl`) needs `one few many`, and English
  (`en`) never uses `few`.
* The translation of a `tf` text uses more than `"{}"`. `i18n::fill` fills only those.
* A message template has formats or names.
* A text is translated differently in two rows.

### Add missing texts

`--update` adds each missing text as a row with empty cells. The rows go to the end of the catalogue whose texts
come from the same folder (`src/` or `crates/`), in source order. Existing rows never change. The app shows German
there until you fill the cells.

The test suite runs `i18n --check`. It fails on errors, and on gaps in catalogues that count as complete. These are
in the list `COMPLETE`, today all of them and the library. In other catalogues gaps are only counted.

### Which texts are found

| Place in the code | Notes |
|---|---|
| `t("…")`, `tc("…")`, `tr("…")` | not the library's own `i18n::tr` |
| `tf("…")` | a text with `{}` placeholders |
| `msg!`, `Msg::new`, `phrase` | their templates |
| `list(&TABLE)` | the texts of the table |
| a table marked `// i18n` | `// i18n: name title` takes only these fields. At the end of a line, `… // i18n` marks this line. |
| `Command::new`, `Mi::*` | their labels, when the app translates its command table and menus |
| `PERMISSIONS` files of the app | the reasons of the `ask` lines. The permission dialog reads them through the catalogue. |

A text that the library translates (`LIB_TEXTS`) needs no row when the app installs its catalogue with
`i18n::set_catalog`, because `t` falls back to the library. A catalogue that the app reads itself, without
`Catalog::from_tsv`, names its languages in a comment: `# languages: de en fr`.

### Check an app outside the repository

Give the path of the app. A relative path counts from the current folder, and `.` works inside the app:

```sh
python tools/i18n_check.py ../BrowserGUI --update
```

A bare name means `apps/NAME` of the repository first. The tool reads all folders of the app except build output
(`build/`, `target/`), hidden folders and git submodules, such as an engine taken by path. It prints places from
the folder that holds the app, for example `BrowserGUI/src/main.rs:12`.

## Sort and compare texts

Sorting by code points puts "ä" after "z". `i18n::collate(a, b)` sorts as the user expects, by the rules of their
format locale, as Windows' `CompareStringEx` does. Base letters count first, then accents, then case:
"a" < "A" < "ä" < "b".

```rust
let coll = i18n::collator().numeric(true);              // "Datei 2" before "Datei 10"
coll.sort(&mut rows, |r| &r.name);                      // makes one sort key per row
```

The rules of the language apply. In Swedish å ä ö come after z, in Spanish ñ after n, in Czech ch after h, in
Turkish ı before i.

| Making a collator | For |
|---|---|
| `i18n::collator()` | the user's language |
| `Collator::new("de-DE")` | a fixed language |
| `Locale::collate` | one comparison for a fixed region |

| Option or method | Effect |
|---|---|
| `.numeric(true)` | compares numbers by value |
| `.strength(COLL_SECONDARY)` | ignores case |
| `.phonebook(true)` | the order of the German phone book (ä = ae) |
| `.key(s)` | a sort key |
| `.sort(&mut rows, …)` | sorts, and makes the key once per row |

Sort the rows of a grid this way when `sort_changed` comes. `datagallery` does it with
`coll.compare(x.name, y.name)`, and the file dialog does it already.

### Change the case, ignore the case

| Function | Notes |
|---|---|
| `i18n::to_upper(s)`, `to_lower(s)` | all of Unicode (ß becomes SS, the final sigma) and the Turkish i |
| `fold(s)` | brings a text into a form for comparisons without case |
| `eq_ignore_case(a, b)` | whether two texts are equal without case |
| `_in(lang, s)` at the end of the name | the same for a given language, as in `to_upper_in` |

Rust's `str::to_lowercase` is right except for Turkish and Azeri. `to_ascii_lowercase` is right only for ASCII.

## Write messages with placeholders

Other languages order words differently and have other plural forms. `i18n::msg` fills a message so that a
translation can reorder and inflect. It understands a subset of ICU MessageFormat:

```rust
let s = i18n::msg(i18n::t("{n, plural, =0 {Keine Dateien} one {# Datei} other {# Dateien}} in {dir}"),
                  &[("n", count.into()), ("dir", name.into())]);
```

For the folder "Bilder" this gives "3 Dateien in Bilder", "1 Datei in Bilder" or "Keine Dateien in Bilder".

| Placeholder | Becomes |
|---|---|
| `{name}`, `{0}`, `{}` | an argument by name, by number, or the next one |
| `{n, number}` | a number with separators for thousands |
| `{n, number, percent}` | a percentage |
| `{n, number, integer}` | a whole number |
| `{n, number, size}` | a size in bytes |
| `{n, number, currency/EUR}` | an amount of money |
| `{d, date}`, `{d, date, long}` | a date, short or long |
| `{d, time}`, `{d, datetime}` | a time, or date and time |
| `{n, plural, ...}` | one of several texts, by number |
| `{g, select, ...}` | one of several texts, by a word |
| `'{'` | a brace itself |

Dates are given as `datetime::Civil`. A `plural` uses the CLDR categories of the UI language:
`zero one two few many other`. In it `=N` matches an exact number, `#` stands for the number, and `offset:N`
subtracts N first.

## Format numbers, dates and money

Numbers and dates follow the user's format locale, `i18n::locale()`. It need not be the UI language.

| Where the format locale comes from | When |
|---|---|
| `--lang`, `jfgui_LANG` | always, when one of them is set |
| the regional setting | Windows |
| `LC_TIME`, `LANG` | Linux |
| the first language of the user | otherwise |
| `de-DE` | in a run without a window |

| Function | Example in German |
|---|---|
| `i18n::fmt_int` | 1.234.567 |
| `fmt_num(v, decimals)` | 1.234,56 |
| `fmt_percent` | 25 % for 0.25 |
| `fmt_currency(v, "USD")` | 1.234,56 $ |
| `fmt_money` | the same in the currency of the region |
| `fmt_size(bytes)` | 1,5 MB |
| `fmt_date(&civil, DATE_SHORT)` | 17.10.2026 |
| `fmt_date(&civil, DATE_LONG)` | 17. Oktober 2026 |
| `fmt_time`, `fmt_date_time` | 19:58, or date and time |

`locale()` also answers `.first_weekday()`, `.rtl()` and `.decimal()`. `Locale::get("en-GB")` formats for a fixed
region. Number boxes and the date picker use the user's format.

## Support right-to-left languages

Arabic, Hebrew, Persian and Urdu are written from right to left. When the UI language is one of them
(`i18n::rtl_language()`), every window is mirrored as a whole, as Windows does with `WS_EX_LAYOUTRTL`. You write
the UI as usual.

| Part | In a mirrored window |
|---|---|
| Boxes, menus, controls | flip, with scroll bars, submenus, check boxes and sliders |
| Text, images, canvases | keep their direction |
| Icons with a direction | are swapped: chevrons, back and forward, undo and redo, indent |
| Mouse pointer | is mirrored on input |
| Left and Right without a modifier | swap, so the keys follow what is on the screen |

To see your app mirrored, start it with `--rtl`. In code it is `ui.set_rtl(Some(true))`. `--ltr` or
`Some(false)` turns mirroring off.

### Protect content that must not flip

Text fields, the canvas, colour pads, pan and angle controls of the library already keep their direction. Do the
same for a region of your own:

```rust
ui.ltr_begin(x, w);             // the columns x .. x + w keep their order
let px = ui.ltr_x(mx);          // the pointer inside this region
// ... draw ...
ui.ltr_end();
```

An app that lays out text itself for `textbox_surface` wraps it this way.

### Logical and physical coordinates

Layout, `last_rect` and hit tests stay logical: the first child of a box is its start, which is now at the right.
The recorded commands are mirrored before rendering. Rectangles that leave the UI are physical. These are `expect rect` in
scripts, the agent, popup windows and the hit tests of the platform.

### Lines with right-to-left text

A line with right-to-left characters is drawn in its visual order, in mirrored windows and in others. JFLib uses
the Unicode bidi algorithm (`text::Text::set_bidi`), and the fallback font joins Arabic letters. This works in labels,
buttons, check boxes, headings and lists, and in text fields with their caret and selection.

The rich-text and code editors keep such letters in logical order for now, because their carets are logical.
