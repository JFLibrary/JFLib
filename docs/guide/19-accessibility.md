# 19. Accessibility (screen readers)

People who cannot see the screen let a screen reader read the app to them and operate it with the
keyboard. JFLib supports the screen readers of every platform, and you do not have to switch anything on. The
built-in widgets report themselves. Your part is to name every control and to describe what you draw
yourself.

| You want to | Read |
|---|---|
| see how little a normal app needs | [A form that a screen reader can read](#a-form-that-a-screen-reader-can-read) |
| give controls a name, give a page headings | [Name every control](#name-every-control), [Add headings](#add-headings) |
| draw a widget yourself | [Make a widget of your own accessible](#make-a-widget-of-your-own-accessible) |
| describe content inside a canvas | [Describe content drawn in a canvas](#describe-content-drawn-in-a-canvas) |
| let the screen reader say something | [Announce something](#announce-something) |
| look up what a widget reports | [What the built-in widgets report](#what-the-built-in-widgets-report) |
| publish tables, trees, landmarks, live regions | [A web page's tree (rich records)](#a-web-pages-tree-rich-records) |
| test all of this | [Test accessibility with a script](#test-accessibility-with-a-script) |
| know what each platform does | [Differences between the platforms](#differences-between-the-platforms) |

## A form that a screen reader can read

```rust
ui.heading(2, TS_SUBTITLE, "Konto");                // a heading, not only large text
ui.text(TS_BODY, "Name");                           // names the text box below it
ui.textbox(ID_NAME, None, &mut self.name, 200);
if ui.button(ID_SAVE, "Speichern") & EV_ACT != 0 {  // a click, Space, or the screen reader
    self.save();
    ui.announce("Gespeichert", LIVE_POLITE);        // the screen reader says it
}
```

1. `heading` draws a text like `text` does. A screen reader also knows it as a heading and can jump to it.
2. The text directly before the text box becomes the name of the text box.
3. The button is named by its label. A press by the screen reader arrives as the same `EV_ACT` as a click.
4. `announce` tells the user what happened, because they do not see the result.

**How it works:** every widget leaves a *record* in each frame. A record is a small note with the kind of the
widget, its label, its state and its rectangle. The test command `dump` prints the same records
([chapter 12](12-testing.md)). From the records JFLib builds the *accessibility tree*, and the
screen reader reads that tree.

## Name every control

A control without a name is announced only as "button" or "edit". This is where the names come from:

| Control | Its name |
|---|---|
| button, link, menu item, tab, list row | its label |
| check box, radio button, switch | its label |
| button with only an icon | its tooltip label |
| text box, slider, drop-down, progress bar, list | the text or heading directly before it |
| drawing | the label of its `K_CANVAS` record, see [Name the canvas](#name-the-canvas) |

"Directly before" means that the text comes right before the control in the code. It also has to stand at the
right place:

* to the left of the control in the same row, or
* directly above it with the same left edge.

## Add headings

Many people move through a window from heading to heading. Use `heading` instead of `text` for the title of a
section:

```rust
ui.heading(2, TS_SUBTITLE, "Konto");
```

| Argument | Meaning |
|---|---|
| level | 1 is the top level, 9 the lowest |
| style | the text style, as for `ui.text` |
| text | the title |

If a widget of your own draws the title, give it a `K_HEADING` record with the level as its value. The
document views `markdown_view` and `html_view` report their headings in the same way.

The keys H and 1 to 6 jump between headings in the browse modes of NVDA, JAWS and Orca. Narrator and TalkBack have
a heading navigation of their own. [Headings on each platform](#headings-on-each-platform) has the details.

## Make a widget of your own accessible

A widget that you draw yourself needs one more line: a record after `behave` or `hit_rect`.

```rust
let r = ui.place(ui.dp(120), ui.dp(28));
let ev = ui.hit_rect(ID_GRID, r[0], r[1], r[2], r[3], HB_FOCUS);
if ev & EV_ACT != 0 {
    self.grid = !self.grid; // a click, Space, or a screen reader's "toggle"
}
// ... draw it ...
let rec = ui.sem(K_CHECKBOX, ID_GRID, Some("Raster"), self.grid as i32);
if self.grid {
    rec.state |= SS_CHECKED;
}
```

### The arguments of `ui.sem`

| Argument | Meaning |
|---|---|
| kind | what it is, a constant `K_*` such as `K_CHECKBOX` |
| id | the same id that you gave `behave` or `hit_rect` |
| label | its name, as `Some("...")` |
| value | a number, such as the position of a slider, the level of a heading, or 0 and 1 |

The function returns the record, and you can add to it. Records without an area, such as hidden probe records, are left
out of the tree.

### Set the state

Some states do not follow from the kind. Set them in the returned record:

| State | Meaning |
|---|---|
| `SS_CHECKED` | switched on |
| `SS_SELECTED` | selected, a row or a tab |
| `SS_OPEN` | open, a menu or a tree node |

### Accept a new value or text

A screen reader can set a slider or a text box directly. The built-in widgets handle this themselves. In a widget of
your own you ask for the new content:

| Your widget | What to do |
|---|---|
| like a slider | set `rec.min` and `rec.max` in the record, and apply `ui.a11y_value(id)` when it returns a value |
| like a text box | apply `ui.a11y_text(id)` when it returns a text |

### Why the id matters

With the id of `behave`, a screen reader's click arrives as `EV_ACT`. A record with another id gets a pointer click
in its middle instead. A scroll view brings it into view first. When something else lies at that place,
there is no click at all.

## Describe content drawn in a canvas

An app may draw a whole page or a diagram into one canvas. For a screen reader this is one empty area.
`ui.sem_rect` adds a record for every part that matters, such as a link, a heading, an image or a shape.

```rust
let inp = ui.canvas(ID_PAGE, Some(d), 0, self.ver).clone();
for l in self.page.visible_links() {                     // rectangles relative to the page
    let r = [inp.rect[0] + l.x, inp.rect[1] + l.y, l.w, l.h];
    ui.sem_rect(K_LINK, 0, r, Some(&l.text), 0);
}
```

| Argument | Meaning |
|---|---|
| `kind` | what it is, see the table below |
| `id` | the widget id, 0 for none |
| `rect` | x, y, width and height in pixels of the window, like `last_rect` |
| `label` | the name or text |
| `value` | a number, for a heading its level |

Call it after the canvas, in every frame, for everything that is visible. The record has no hit box of its own and
does not change `last_rect`.

| Kind | Use it for |
|---|---|
| `K_LINK` | a link |
| `K_HEADING` | a heading, the value is its level |
| `K_IMAGE` | an image |
| `K_TEXT` | a text |
| `K_BUTTON` | a button |
| `K_LIST`, `K_LISTITEM` | a list and its rows |

A test script finds such a record by its label. A click on it, from a script with `click "Label"` or from a screen
reader, is a press in its middle. So it reaches the canvas like any other click.

Tables, landmarks and trees have kinds of their own, and a record can say much more than kind, label and
value. That is the topic of [A web page's tree](#a-web-pages-tree-rich-records).

### Name the canvas

The canvas itself has a record of the kind `K_CANVAS`, which has no name at first. Set one right before the canvas:

```rust
ui.canvas_label("Webseite");
let inp = ui.canvas(ID_PAGE, Some(d), 0, self.ver).clone();
```

A screen reader then says the name, and a script finds the canvas as `canvas:"Webseite"`.

## Announce something

Some things only show on the screen: "saved", "3 results", "connection lost". `ui.announce` has the screen
reader say them.

```rust
ui.announce("Gespeichert", LIVE_POLITE);
```

| Politeness | When it is said |
|---|---|
| `LIVE_POLITE` | when the person is idle |
| `LIVE_ASSERTIVE` | at once, for errors and warnings |

The text goes out together with this frame's tree. While no screen reader listens, nothing is said or kept. At
most 16 texts per frame are taken.

| System | How it is done |
|---|---|
| Windows | UI Automation's notification event, Windows 10 1709 and later |
| Linux | AT-SPI2's `Announcement`, Orca 45 and later |
| Browser | the live region of the shadow tree |
| Android | `announceForAccessibility` |
| macOS, iOS | announcements are not passed on yet |

## What the built-in widgets report

Look up here what a screen reader can say about a widget and what it can do with it. The role each platform gives
the widget is listed in [Roles on Linux and Windows](#roles-on-linux-and-windows) and
[Roles in the browser and on Android](#roles-in-the-browser-and-on-android).

| Widget | Name | State and value | What a screen reader can do |
|---|---|---|---|
| `text` | the text | | |
| `heading`, the headings of a document view | the text | its level | |
| `button`, `tool_button`, `toggle_button`, `cmd_button` | the label | pressed, when it is checked | click |
| `icon_button` | its tooltip label | pressed, when it is checked | click |
| `checkbox` | the label | checked, or mixed with the value 2 | toggle |
| `radio` | the label | checked (selected) | select |
| `switch` | the label | checked | toggle |
| `slider`, `track_slider`, `slider_f`, `prop_slider` | the property label, else the text before it | value, smallest and largest value | set the value |
| `progress` | the text before it | value and largest value | |
| `textbox`, `number_box` | the text before it | the text, the caret with its rectangle, the selection | set the text, the caret and the selection |
| `combobox` | the text before it | the choice, open or not | open, close |
| `tabs`, segmented strips | the tab labels | selected | select |
| `list_begin` to `list_item` | the row labels | selected | select |
| `menubar`, menus, popups | the labels | open, checked | click, expand |
| `dialog_begin` | the title | | |
| `link` | the label | | click |
| colour swatch | `#RRGGBB` | | click |
| box with a title, such as a notification or info bar | the title | | |

### Rectangle, focus and disabled widgets

* Every node of the tree has its rectangle.
* A disabled widget (`ST_DISABLED`, `disabled_push`) says that it is disabled and takes no actions.
* Nothing behind a modal dialog can be acted on.
* The focus is that of the focused widget. A focused list or tab strip passes it on to its selected row or tab.

### What a screen reader learns by itself

Changes go out as events, so the screen reader can speak without being asked:

* a new focus,
* checked, selected, open or enabled has changed,
* a new name, for example a label whose text changes,
* a new value or text,
* nodes that appear or disappear.

### What an action does

| Action of the screen reader | Effect in the app |
|---|---|
| click, toggle, select, open | like Space on the focused widget: `EV_ACT` from `behave` |
| a new slider value | goes through the widget like typed input: `EV_ACT`, for the value sliders also `EV_COMMIT` |
| a new text | goes through the widget like typed input: `EV_ACT` and `EV_COMMIT` |

## A web page's tree (rich records)

A browser engine has an accessibility tree of its own, with tables, landmarks, trees, live regions, descriptions,
form states and content out of view. The same is true for any large content that an app draws itself. This section
shows how to hand such a tree to the screen reader.

The app `apps/a11ytest` is a complete example. Its `src/page.rs` shows landmarks, a table with headers, a tree, a
form, live regions, a meter, a spin button, a scroll bar, and an article and a figure out of view.

### Publish the tree

Publish each node with `ui.sem_rect`, [as in a canvas](#describe-content-drawn-in-a-canvas). Say the rest with
*setters* on the returned record. Each setter returns the record again, so you can chain them.

```rust
let page = ID_PAGE as u64; // the canvas's widget id: the page's top nodes hang under it
for n in tree.nodes.iter().filter(|n| ui.a11y_active() || !n.offscreen) {
    let r = [view[0] + n.rect.x, view[1] + n.rect.y, n.rect.width, n.rect.height];
    let rec = ui.sem_rect(kind_of(n.role), 0, r, Some(n.label()), value_of(n));
    rec.id64(n.id.get()).parent(n.parent.map_or(page, |p| p.get()));
    if !n.description.is_empty() { rec.desc(&n.description); }
    if let Some(c) = n.cell { rec.cell(c.row, c.column).span(c.row_span, c.column_span); }
    if let Some((pos, size)) = n.set { rec.set_pos(pos, size); }
    if n.offscreen { rec.states(AS_OFFSCREEN); }
    if n.states.contains(AxStates::REQUIRED) { rec.states(AS_REQUIRED); }
    // ... name (a text box's), url, level, live, range, value_text, text_sel
}
```

Then carry out what the screen reader asks for:

```rust
while let Some(q) = ui.a11y_request_take() {     // a screen reader acts on a node
    engine.act(AxNodeId::from_raw(q.id), action_of(q.action));
}
```

1. The loop goes over the nodes of the engine. Nodes out of view are only needed
   [while someone listens](#publish-only-while-someone-listens).
2. `id64` gives the record the engine's own id, and `parent` says where it hangs in the tree.
3. The other setters add what the engine knows about the node.
4. The second loop hands the [requests](#answer-requests) back to the engine.

### Choose the kind

These kinds come in addition to the basic ones, such as `K_LINK`, `K_HEADING`, `K_TEXTBOX` and `K_LIST`.

**Tables and trees**

| Kind | Meaning | Setters and states that belong to it |
|---|---|---|
| `K_TABLE` | a table or grid | `.grid(rows, cols)` |
| `K_ROW` | a row | `.set_pos` |
| `K_CELL` | a cell | `.cell(row, col)`, `.span` |
| `K_COLHEADER` | the header of a column | `.cell(row, col)` |
| `K_ROWHEADER` | the header of a row | `.cell(row, col)` |
| `K_TREE` | a tree | |
| `K_TREEITEM` | an entry of a tree | `.level(n)`, `AS_COLLAPSED` when closed, `SS_OPEN` when open |

**Parts of a page**

| Kind | Meaning |
|---|---|
| `K_LANDMARK` | a landmark, a main area of the page to jump to. The value says which one. |
| `K_ARTICLE` | an article |
| `K_FIGURE` | a figure |
| `K_RADIOGROUP` | a group of radio buttons |
| `K_TOOLBAR` | a tool bar |
| `K_TOOLTIP` | a tooltip, the label is its text |
| `K_SEPARATOR` | a separator |

The value of a landmark, with the ARIA name that the browser and the test scripts use:

| Value | ARIA name | Area |
|---|---|---|
| `LM_BANNER` | `banner` | the head of the page |
| `LM_MAIN` | `main` | the main content |
| `LM_NAVIGATION` | `navigation` | the navigation |
| `LM_COMPLEMENTARY` | `complementary` | an addition to the main content |
| `LM_CONTENTINFO` | `contentinfo` | the foot of the page |
| `LM_SEARCH` | `search` | the search |
| `LM_FORM` | `form` | a form |
| `LM_REGION` | `region` | another area with a name |

**Values and live regions**

| Kind | Meaning |
|---|---|
| `K_METER` | a meter, a value between a smallest and a largest one |
| `K_SPIN` | a spin button |
| `K_SCROLLBAR` | a scroll bar |
| `K_ALERT` | a [live region](#live-regions) that is spoken at once |
| `K_STATUS` | a status line, spoken when the person is idle |
| `K_LOG` | a log, spoken when the person is idle |

**What has no kind of its own**, because the platforms do not tell it apart either:

| You have | Use |
|---|---|
| a grid | `K_TABLE` whose rows or cells have `AS_SELECTABLE`, and `AS_MULTISELECT` for several |
| a tree grid | a table |
| a search box | a text box |
| a timer, a marquee | a status |
| a group, a row group | `K_BOX` with a label. Without a label it is left out and passes its children on to its parent. |

Scripts select the kinds by name, for example `table:"Preise"` or `cell:"12,50 €"` (`kind_name`). Where a platform
has no name for a kind, JFLib gives it one in the UI language (`plat::a11y::SUB_TEXTS`, `sub_name`).

### Say more with setters

The setters belong to `Sem`, the record. Their data (`SemAx`) only takes memory in records that use them. A text
may have up to 4 KB per field.

**Identity and texts**

| Setter | What it says |
|---|---|
| `id64(id)` | its own id, below 2^62. The node keeps it, parents name it, and its requests come back to the app. |
| `parent(id)` | the record it hangs under, see [Say where a record belongs](#say-where-a-record-belongs) |
| `name("Suche")` | the name, when the label is something else. The label of a text box or drop-down is its text. |
| `desc("..")` | a description |
| `url("https://..")` | the address of a link |

**Place and size**

| Setter | What it says |
|---|---|
| `set_pos(pos, size)` | its place in a set, counted from 1, and the size of the set |
| `level(n)` | its level, 1 is the top |
| `cell(row, col)` | the place of a cell, counted from 0 |
| `span(rows, cols)` | how many rows and columns the cell covers |
| `grid(rows, cols)` | the size of a table. Without it the cells are counted. |

**Value and state**

| Setter | What it says |
|---|---|
| `value_text("Montag")` | the value as a text |
| `range(v, min, max, step)` | a value with fractions, its limits and the step of a screen reader |
| `states(AS_*)` | one or more of the states below |
| `live(LIVE_*)` | how a live region speaks. `LIVE_OFF`: not at all. |
| `text_sel(anchor, caret)` | the selection in a field of the page, in characters |

**The states**

| State | Meaning |
|---|---|
| `AS_REQUIRED` | must be filled in |
| `AS_INVALID` | its content is not valid |
| `AS_READONLY` | a text box that cannot be changed |
| `AS_MULTILINE` | a text box with several lines |
| `AS_PASSWORD` | a password field |
| `AS_BUSY` | its content is being changed |
| `AS_HASPOPUP` | opens a menu, a list or a dialog |
| `AS_COLLAPSED` | can be expanded and is closed |
| `AS_VISITED` | a link that was visited |
| `AS_MODAL` | a modal dialog |
| `AS_SELECTABLE` | can be selected |
| `AS_MULTISELECT` | allows several selected items |
| `AS_FOCUSABLE` | takes the keyboard focus, though its kind normally does not |
| `AS_CLICKABLE` | a click does something, though its kind does not say so |
| `AS_OFFSCREEN` | lies outside the visible area |

### Say where a record belongs

Without `parent` a record hangs by its rectangle: under the smallest container around its centre. For positioned
and overlapping web content this is often wrong. With `parent` the tree follows the engine's, whatever the
rectangles say.

The id is looked up among the records of the same frame and window. First the `id64` counts, then the widget id.

| Case | What happens |
|---|---|
| the parent is not published | a left-out record with an `id64` passes its children on to its own parent |
| the id is unknown, or the parents form a loop | the record hangs by its rectangle |

### Content out of view

Screen readers can read a page from top to bottom without scrolling. So the page may also publish what is scrolled
away. Give these records `AS_OFFSCREEN` and the rectangle where the content lies, outside the canvas.

* The browse modes reach them: Narrator's scan mode, the virtual buffers of NVDA and JAWS, and Orca.
* The pointer does not reach them, and neither does `GetAccessibleAtPoint`.
* UI Automation reports `IsOffscreen`. In AT-SPI2 the state "showing" is missing.

They cost as much as any other record. A frame can hold 65 536 records (`SEMS_MAX`).

### Publish only while someone listens

JFLib builds the tree only while a client listens, that is a screen reader or another program that reads it. Records
that only a screen reader needs are best published only then as well.

| Name | Meaning |
|---|---|
| `ui.a11y_active()` | true while a client listens. It turns true with a frame of its own. |
| `UIC_A11Y` | the command the app gets when this changes, also while it is idle. Argument 1: a client came, 0: it left. |

A page that does not move costs only its records. When the records, windows and carets of a frame equal those of the
tree published last, nothing is published. JFLib compares a key of the inputs for this and does not build the tree.

On Windows a client does not say when it leaves. So `a11y_active` turns false 10 s after the last question of a UI
Automation client. It stays true while one of these listens for events:

* a screen reader that says it runs (`SPI_GETSCREENREADER`), such as Narrator, NVDA or JAWS,
* the Magnifier.

Another client that only listens does not count. On Windows 11 the host of the touch keyboard, TextInputHost, always
does that.

### Answer requests

What a screen reader does to a record with an `id64` comes back to the app, not to a widget. The second loop in
[Publish the tree](#publish-the-tree) takes these requests. `ui.a11y_request_take()` returns the oldest
`A11yRequest`, or `None`. Call it in every frame until it returns `None`, because at most 64 requests wait.

| Field | Meaning |
|---|---|
| `win` | the id of the window, 0 is the main window |
| `id` | the record's `id64` |
| `action` | what to do, an `A11yAction` |

These are the actions:

| `A11yAction` | What the screen reader wants |
|---|---|
| `Focus` | give it the keyboard focus |
| `Click` | its main action: press, follow, toggle, select, open |
| `ScrollIntoView` | scroll it into view |
| `Expand` | open it |
| `Collapse` | close it |
| `Increment` | one step up |
| `Decrement` | one step down |
| `SetValue(f64)` | a new number |
| `SetText(String)` | a new text |
| `SelectText(anchor, caret)` | a selection in a text box, in characters |
| `Select` | select it alone |
| `AddToSelection` | add it to the selection |
| `RemoveFromSelection` | take it out of the selection |

A disabled record, or one behind a modal dialog, only gets `ScrollIntoView`. Records without an `id64` keep the
way through the widgets: `EV_ACT`, `a11y_value` and `a11y_text`.

For the tests of your own app you can build a request with `A11yRequest::new(win, id, action)`.

### Live regions

A live region is a part of the page whose changes are spoken by themselves, such as a status line. A record becomes
one through its kind or through `.live(..)`:

| Record | How it speaks |
|---|---|
| `K_ALERT` | assertive, at once |
| `K_STATUS`, `K_LOG` | polite, when the person is idle |
| any other with `.live(LIVE_POLITE)` or `.live(LIVE_ASSERTIVE)` | as the argument says |

It speaks when a name, text or value inside it changes, or when a node in it comes or goes. It stays silent in two
cases: while it is `AS_BUSY`, and a polite region says nothing about its first content.

| System | How it is done |
|---|---|
| Windows | `LiveRegionChanged` |
| Linux | an `Announcement` with the text |
| Browser | the browser's own `aria-live` |
| Android | `setLiveRegion`. A change inside the region is reported on the region. |

> **Tip:** A web engine may already tell you what to announce. Pass its texts to `ui.announce` and give its region
> records `.live(LIVE_OFF)`, so that nothing is said twice.

## Test accessibility with a script

The script command `a11y` looks at the tree and acts on it as a screen reader does. It runs without a window, like
every command of [chapter 12](12-testing.md), and `TARGET` names a widget in the same way. The code is
[`ui/a11y_auto.rs`](../../lib/ui/a11y_auto.rs).

```uis
# from apps/a11ytest/tests/a11y.uis
a11y expect table:"Preise" role table
a11y expect table:"Preise" grid 3 2
a11y expect link:"Start" url "https://example.org/"

a11y expand treeitem:"Dokumente"          # as a screen reader opens it
expect treeitem:"Briefe" exists
a11y expect treeitem:"Briefe" parent treeitem:"Dokumente"

click "Ansage"
a11y expect announced "Gespeichert"       # what ui.announce said
```

| Command | What it does |
|---|---|
| [`a11y ACTION TARGET`](#a11y-action-target-act-like-a-screen-reader) | acts like a screen reader |
| [`a11y expect TARGET`](#a11y-expect-target-check-a-node) | checks a node of the tree |
| [`a11y expect announced`](#a11y-expect-announced-check-an-announcement) | checks what was announced |
| [`a11y dump`](#a11y-dump-print-the-tree) | prints the tree |

### `a11y ACTION TARGET`: act like a screen reader

```syntax
a11y ACTION TARGET
a11y value TARGET N
a11y text TARGET "TEXT"
a11y selecttext TARGET ANCHOR CARET
```

Sends the request of a screen reader for this widget. For a record with an `id64` it reaches the app through
`ui.a11y_request_take`.

| Action | What it asks for |
|---|---|
| `click` | the main action: press, toggle, follow a link |
| `focus` | the keyboard focus |
| `scroll` | scroll it into view |
| `expand` | open it |
| `collapse` | close it |
| `increment` | one step up |
| `decrement` | one step down |
| `select` | select it alone |
| `add` | add it to the selection |
| `remove` | take it out of the selection |
| `value` | set the value to the whole number `N` |
| `text` | replace the text by `TEXT` |
| `selecttext` | select from the character `ANCHOR` to the character `CARET`. Equal numbers only move the caret. |

```uis
a11y click link:"Hilfe"
a11y value spin:"Menge" 7
a11y select row:"Birne 0,90 €"
a11y add row:"Apfel 1,20 €"
```

### `a11y expect TARGET`: check a node

```syntax
a11y expect TARGET CONDITION
```

**Texts and kind**

| Condition | It holds when |
|---|---|
| `role ROLE` | the node has this role: an ARIA name such as `table`, `cell`, `banner`, `treeitem`, or a basic role such as `label`, `button`, `listitem` |
| `name "TEXT"` | this is its name |
| `text "TEXT"` | this is its text, of a text box for example |
| `desc "TEXT"` | this is its description |
| `url "TEXT"` | this is the address of the link |

**Place in the tree and in a table**

| Condition | It holds when |
|---|---|
| `level N` | this is its level |
| `set POS SIZE` | it is at this place of a set of this size |
| `cell ROW COL [RSPAN CSPAN]` | the cell lies here, counted from 0. The last two are the rows and columns it covers. |
| `grid ROWS COLS` | the table has this size |
| `parent TARGET2` | it hangs under this widget |
| `top` | it has no parent |
| `children N` | it has N children |
| `missing` | the widget has a record, but the tree has no node for it |

**States and actions**

| Condition | It holds when |
|---|---|
| `is STATE` | the node has this state |
| `not STATE` | it does not have it |
| `can ACTION` | a screen reader can do this with it |
| `cannot ACTION` | a screen reader cannot do this |
| `live polite`, `live assertive`, `live off` | this is how it speaks as a live region |

| For | Possible names |
|---|---|
| `STATE`, general | `focused`, `focusable`, `disabled`, `selected`, `selectable`, `multiselect`, `offscreen`, `modal`, `busy` |
| `STATE`, buttons and links | `checked`, `mixed`, `pressed`, `expanded`, `collapsed`, `haspopup`, `visited` |
| `STATE`, text boxes | `multiline`, `protected` (a password), `readonly`, `required`, `invalid` |
| `ACTION` | `click`, `focus`, `value`, `text`, `expand`, `step`, `scroll`, `select` |

```uis
a11y expect cell:"1,20 €" cell 1 1
a11y expect treeitem:"Dokumente" level 1
a11y expect treeitem:"Dokumente" can expand
a11y expect article:"Neuigkeiten" is offscreen
a11y expect status:"Bereit" live polite
a11y expect image:"Balkendiagramm" desc "Drei Balken, der letzte am höchsten"
```

The ordinary `expect TARGET STATE` helps as well. It knows `unfocused`, `unselected` and `closed` as the opposites
of `focused`, `selected` and `open`.

### `a11y expect announced`: check an announcement

```syntax
a11y expect announced "TEXT"
a11y expect announced none
```

Compares the last text that `ui.announce` said since the last check of this kind. `none` wants that nothing was said.
Runs without a window keep these texts for the script.

### `a11y dump`: print the tree

```syntax
a11y dump [FILE]
```

Prints the tree, or writes it to `FILE`. Every node is one line, indented by its depth. A line is built like
this, and it leaves out what the node does not have:

```text
ROLE/SUBROLE "NAME" text="..." desc="..." url="..." STATES level=N set=POS/SIZE cell=ROW,COL live=polite #KEY
```

| Part of the line | Meaning |
|---|---|
| `ROLE/SUBROLE` | the basic role and the exact one, for example `group/table` |
| `NAME` | the name |
| `text=`, `desc=`, `url=` | text, description, address |
| `value=`, `range=`, `valuetext=` | value, limits and spoken value of a slider, meter or progress bar |
| `STATES` | the states, by the names above |
| `level=`, `set=`, `cell=`, `live=` | level, place in a set, place in a table, live region |
| `KEY` | the node's key, in hex |

### Read the tree in Rust

`ui.a11y_tree()` returns the tree as the platforms get it. It works without a window too, for example in a test with
`ui::Runtime`.

## Differences between the platforms

You need this section only when you want to know how something is done, or when a screen reader behaves in an
unexpected way.

### How the tree reaches the screen reader

The first frame of a window starts the bridge to the platform. The tree is built only while a client listens.
Runs without a window have no bridge.

| System | Interface | Screen readers | When it starts to work |
|---|---|---|---|
| Linux | AT-SPI2 | Orca | when assistive technology is enabled (`org.a11y.Status`). Only then does it connect to the accessibility bus. |
| Windows | UI Automation | Narrator, NVDA | with the first question (`WM_GETOBJECT`) |
| macOS | `NSAccessibility` | VoiceOver | with the first question an assistive technology asks a window |
| iOS | `UIAccessibility` | VoiceOver | with the switches of VoiceOver and Switch Control, or a question to its view |
| Android | `AccessibilityNodeProvider` | TalkBack | with the system's accessibility switch |
| Browser | an ARIA shadow tree in the DOM | NVDA, JAWS, VoiceOver with the browser | always, because a page cannot tell |

### Switch it on or off

| Setting | Effect |
|---|---|
| `jfgui_A11Y=1` | Linux: connects even if assistive technology is not enabled |
| `jfgui_A11Y=0` | off |
| `NO_AT_BRIDGE=1` | off |
| `?a11y=0` in the page address | browser: leaves out the shadow tree |

### Roles on Linux and Windows

| Element | AT-SPI2 | UI Automation |
|---|---|---|
| text | label | Text |
| heading | heading | Text with `HeadingLevel` |
| button, colour swatch | push button | Button |
| check box | check box | CheckBox |
| radio button | radio button | RadioButton |
| switch | toggle button | Button with Toggle |
| slider | slider | Slider |
| progress bar | progress bar | ProgressBar |
| text box | entry | Edit |
| drop-down | combo box | ComboBox |
| tab strip, tab | page tab list, page tab | Tab, TabItem |
| list, row | list box, list item | List, ListItem |
| menus | menu bar, menu, menu item | the same |
| dialog | dialog | Pane |
| link | link | Hyperlink |
| box with a title | panel | Group |

### Roles in the browser and on Android

| Element | Browser (ARIA role or element) | Android (class) |
|---|---|---|
| text | text | `TextView` |
| button | `button`, with `aria-pressed` when it can be switched | `Button`, `ToggleButton` |
| check box | `checkbox` (`aria-checked`, also mixed) | `CheckBox` |
| radio button | `radio` (`aria-checked`) | `RadioButton` |
| switch | `switch` (`aria-checked`) | `Switch` |
| slider | `<input type=range>` | `SeekBar` with range info |
| progress bar | `progressbar` (`aria-valuenow`) | `ProgressBar` with range info |
| text box | `<input>` or `<textarea>` with the text and the selection, a password as `type=password` | `EditText` with text, selection, several lines, password. The name is the hint. |
| list, row | `listbox`, `option` (`aria-selected`) | `ListView`, `TextView` (selected) |
| menu bar, menu, entry | `menubar`, `menu`, `menuitem` (`aria-haspopup`, `aria-expanded`) | `Button`, `ListView`, `TextView` |
| tab strip, tab | `tablist`, `tab` | `TabWidget`, `TextView` (selected) |
| drop-down | `combobox` with the choice and `aria-expanded`, its open list as `aria-controls` | `Spinner` |
| image, drawing | `img` | `ImageView` |
| dialog, window | `dialog` (`aria-modal`), the main window is a `region` | `ViewGroup` with its pane title |

### Headings on each platform

| System | What a heading is |
|---|---|
| Windows | a Text element with `HeadingLevel1` to `HeadingLevel9`, the AriaRole `heading` and the AriaProperties `level=N`. A new level raises the property change. |
| Linux | the role `heading` with the object attribute `level:N` (`GetAttributes`). A new level raises `object:attributes-changed`. |
| Browser | `role="heading"` with `aria-level` |
| Android from API 28 | `setHeading(true)`. Android has no heading level. |
| Android API 26, 27 | the heading flag of a `CollectionItemInfo`, which `isHeading()` and TalkBack read there |

In the tree itself a heading has the role `Role::Heading`, and `Node::level()` returns its level.

### The kinds of rich records on each platform

"Other" is what the bridges show that do not know the kind. This is the case for macOS and iOS, until the VoiceOver
bridge maps the kinds, and for the class on Android.

| Kind | UI Automation | AT-SPI2 | Browser | Other |
|---|---|---|---|---|
| `K_TABLE` | Table with Grid, Table, Selection | table with Table | `table` (`aria-rowcount`, `aria-colcount`) | group |
| `K_ROW` | DataItem | table row | `row` | group |
| `K_CELL` | DataItem with GridItem, TableItem | table cell with TableCell | `cell` (`aria-rowindex`, `aria-colindex`, spans) | label |
| `K_COLHEADER` | HeaderItem with GridItem, TableItem | column header with TableCell | `columnheader` | label |
| `K_ROWHEADER` | HeaderItem with GridItem, TableItem | row header with TableCell | `rowheader` | label |
| `K_LANDMARK` | Group with a LandmarkType | landmark, or form, with the attribute `xml-roles` | its ARIA name | group |
| `K_TREE` | Tree | tree | `tree` | list |
| `K_TREEITEM` | TreeItem with ExpandCollapse, SelectionItem | tree item with the attribute `level` | `treeitem` (`aria-level`, `aria-expanded`) | list item |
| `K_RADIOGROUP` | Group ("radio group") | panel, `xml-roles` radiogroup | `radiogroup` | group |
| `K_TOOLBAR` | ToolBar | tool bar | `toolbar` | group |
| `K_TOOLTIP` | ToolTip | tool tip | `tooltip` | label |
| `K_SEPARATOR` | Separator | separator | `separator` | group |
| `K_ALERT` | Text or Group ("alert") with LiveSetting, SystemAlert when it appears | notification, attribute `live` | `alert` (`aria-live`) | label |
| `K_STATUS` | StatusBar with LiveSetting | status bar, attribute `live` | `status` (`aria-live`) | label |
| `K_LOG` | Text or Group ("log") with LiveSetting | log, attribute `live` | `log` (`aria-live`) | label |
| `K_METER` | ProgressBar ("meter") | level bar with Value | `meter` | progress bar |
| `K_SPIN` | Spinner with RangeValue | spin button with Value | `<input type=number>` | slider |
| `K_SCROLLBAR` | ScrollBar with RangeValue | scroll bar with Value | `scrollbar` | slider |
| `K_ARTICLE` | Group ("article") | article | `article` | group |
| `K_FIGURE` | Group ("figure") | panel, `xml-roles` figure | `figure` | group |

The LandmarkType of UI Automation is Main, Navigation, Search or Form. The other areas are Custom with a
LocalizedLandmarkType.

### The setters on each platform

`parent` has no property of its own, it shapes the tree. The others become:

| Setter | UI Automation | AT-SPI2 | Browser |
|---|---|---|---|
| `id64` | AutomationId | object path | `data-key` |
| `name` | Name | Name | `aria-label` |
| `desc` | FullDescription, HelpText | Description | `aria-description` |
| `url` | Value | Hyperlink | none |
| `value_text` | none | Value | `aria-valuetext` |
| `range` | RangeValue | Value | `aria-valuenow` |
| `states` | IsRequiredForForm, IsDataValidForForm, AriaProperties and others | the states | `aria-required` and others |
| `set_pos` | PositionInSet, SizeOfSet | `posinset`, `setsize` | `aria-posinset`, `aria-setsize` |
| `level` | Level | `level` | `aria-level` |
| `cell`, `span`, `grid` | Grid, GridItem, Table, TableItem | Table, TableCell | `aria-rowindex` and others |
| `live` | LiveSetting | `live` | `aria-live` |
| `text_sel` | the text patterns | the selection of Text | the selection of the field |

### Where the requests come from

| System | What a client calls |
|---|---|
| Windows | SetFocus, Invoke, Toggle, ScrollItem, ExpandCollapse, Value, RangeValue, the text patterns, and SelectionItem with Select, AddToSelection and RemoveFromSelection |
| Linux, actions | GrabFocus, the actions click, expand, collapse, increment and decrement, Component.ScrollTo |
| Linux, content | Value, EditableText, the caret and the selection of Text, Selection on the container |
| Browser | the DOM's click and focus, the input of a range or number field, text and selection edits. A node out of view is scrolled in first. |

### Screen magnifiers

A screen magnifier follows the focus and the text caret. The built-in text boxes report their caret. A text widget of
your own calls `ime_pos` with the rectangle of its caret, as it does for the input method.

The node of a focused text box then carries the caret offset, the selection and the rectangle of the caret. In Rust you
read it with `Node::caret_rect` and `char_rect(k)`. The rectangle is exact at the caret and estimated elsewhere.

**Windows**

* A hidden system caret sits in the window with the keyboard. Magnifier and ZoomText read it through
  `GetGUIThreadInfo` and the caret's location events.
* The Text and Text2 patterns serve the text, its ranges, `GetCaretRange` and the selection. NVDA, Narrator and
  Magnifier use them.
* A moved caret raises `TextSelectionChanged`.

**Linux**, for Orca and GNOME's zoom

* `CaretOffset` and `GetCharacterExtents` tell where the caret is, in screen coordinates.
* `object:text-caret-moved` reports a moved caret, also when a text box gets the focus.
* `SetCaretOffset` and `SetSelection` move the caret.

### VoiceOver on the Mac

VoiceOver reads the tree in the app's own process. The code is in `lib/plat/apple_mac_a11y.rs`. Every node is an
accessibility element of its own, and it stays the same as long as its widget does. The window's view is no element
itself, so the nodes hang directly on the window.

| Element | On the Mac |
|---|---|
| switch | a check box with the subrole `AXSwitch` |
| tab | a radio button with `AXTabButton` |
| heading | `AXHeading` with its level as value |
| password box | `AXSecureTextField` |
| dialog window | `AXDialog` |
| app menu in the macOS menu bar | a real `NSMenu`, which VoiceOver reads without the tree |

* **Names** are title, description or value, as in AppKit's own controls.
* **Attributes** are values, the focus and frames.
* **Actions** are press, increment and decrement, and setting a value, the focus or a selection. A step is 5 % of a
  slider's range, as on Android.
* **Text boxes** answer for characters, lines, the insertion point, the selection and the rectangle of a range. So
  VoiceOver reads by character and word and follows the caret.
* **Notifications** report the focus, values, titles, the selection of a list, the layout, and popup menus that open
  or close.

### VoiceOver on the iPhone

The code is in `apple_ios_a11y.rs`. The nodes are the elements of the host's view.

| Element | On the iPhone |
|---|---|
| list, dialog, menu, box with a title | a container |
| tab strip | a container, a tab bar |
| everything else | an element with its traits: header, button, selected, adjustable, not enabled |
| switch | the trait toggle button, from iOS 17 |

| Gesture | Effect |
|---|---|
| double tap | clicks |
| swipe up or down on a slider | sets it |
| VoiceOver's Escape gesture | presses Escape |

Each gesture runs a frame at once, so that VoiceOver reads the new state.

Text boxes and the view are `UITextInput`. VoiceOver reads and moves in the text. The keyboard sees the text around the
caret and composes into the preedit, the text that is not finished yet.

### The browser

The browser and Android keep a copy of the tree. After every frame the library sends only the differences
(`plat::a11y::wire`): new and changed nodes, the order when nodes came or went, and the events. In the browser they go
from the WASM worker to the page.

The page (`web/a11y.js`) lays one transparent element per node over the canvas, at the node's rectangle. These elements
take no pointer events. They have `opacity: 0` and are still in the browser's accessibility tree.

* The DOM focus follows the app's focus as soon as the keyboard (Tab, arrows) or a screen reader drives it.
* A pointer on the canvas gives the keyboard back to the hidden text area that serves typing and the input method.
* Keys, typed text, the input method and paste reach the app the same way from either of them.
* A screen reader's click, a focus it moves, a range input it sets, a text it replaces and a selection it moves become
  the actions described above.

### Android

The differences go to the Java host after the frame. `android/GalleryAccessibility.java` serves virtual views with
their bounds on the screen. TalkBack can use them like this:

* move its accessibility focus and explore by touch (hover),
* click and focus,
* set the progress of a slider or scroll it,
* set a text and a selection.

The app sends the events that TalkBack speaks: focus, text changed, selection changed, changes of state and value, and a
dialog that appears.

**Rich records on Android**

| Record | How Android shows it |
|---|---|
| table | a collection, its cells and headers with their place, for TalkBack's table navigation |
| tree | a hierarchical collection that expands and collapses |
| place in a set, address of a link, invalid field | as such |
| description | the hint text |
| landmark, tool bar, article, other kinds without a class | a group |

The further actions are show on screen, expand, collapse, increment, decrement and select. The hosts of the browser and of
Android read these records in the rich update format (`a11y_wire::VERSION2`, `jfgui_a11y(2)`).

## Tests of the library itself

You need these only when you work on JFLib.

| Test | What it checks |
|---|---|
| `plattest --test a11y` | the mapping, the actions, the caret and the update format of browser and Android, without a window |
| `plattest --test a11y-rich` | rich records: kinds, fields, parents, out of view, requests, live changes, the rich update format |
| `plattest --test uia` | Windows: the UI Automation providers through IUIAutomation |
| `plattest --test uia-rich` | Windows: the rich records through IUIAutomation |
| `plattest --test caret` | Windows: the caret alone, system caret and TextPattern2. Opens a window for a few seconds. |
| `plattest --test a11y-mac` | macOS: the elements as AppKit serves them to VoiceOver, in a real window |
| `plattest --test a11y-ios` | iOS: the elements and `UITextInput` under UIKit in the simulator |
| `plattest --test a11y-show` | shows the demo, for a check by hand with a screen reader |
| `tools/platshared/atspi_bus.py` | Linux: the AT-SPI2 bridge in WSL, with a fake bus |

They also check a heading and its level, such as the demo's `heading(2, ..)` or the section titles of the gallery.

### Start the tests

```sh
# macOS and the iOS simulator
python3 tools/apple.py gui build/mac/plattest --test a11y-mac
tools/apple.py simapp build/ios-sim/plattest --test a11y-ios

# Linux (WSL): --real uses at-spi2-core through libatspi, --rich reads the page of rich records
python3 tools/platshared/atspi_bus.py --real
python3 tools/platshared/atspi_bus.py --rich

# the browser: the shadow tree in Chromium
python build_rs.py app a11ytest --target web
node apps/a11ytest/tests/a11y_web.mjs build
node apps/androidGallery/tests/a11y_web.mjs build

# Android: the provider of the debug APK
adb shell am instrument -w -r org.jflib.gallery/.GalleryA11yInstrumentation
```

* With and without `--real` the test of the AT-SPI2 bridge follows the caret.
* The browser test of the androidGallery reads Chromium's own accessibility tree through the DevTools protocol. It
  checks clicks, values, Tab, typing and selections. Playwright comes from `tools/tests/playwright.mjs`.
* `GalleryA11yInstrumentation` checks the Android provider through UiAutomation, the client side that TalkBack uses.
