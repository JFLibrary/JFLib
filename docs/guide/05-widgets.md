# 5. Widgets

Widgets are the parts of a window that people see and use: buttons, text boxes, lists, sliders. In JFLib each
one is a method of `Ui` that you call in every frame. This chapter sorts them by task. At the end comes the
canvas, an area that you draw and control yourself.

| You want to | Read |
|---|---|
| show text, buttons and icons | [Text and buttons](#text-and-buttons) |
| let the user choose something or set a number | [Choices and numbers](#choices-and-numbers) |
| let the user type | [Text input](#text-input) |
| copy and paste | [Clipboard](#clipboard) |
| mark misspelled words | [Spell checking](#spell-checking) |
| pick a colour or an angle | [Colours and special sliders](#colours-and-special-sliders) |
| build tabs, lists and areas that scroll | [Tabs, lists and scroll views](#tabs-lists-and-scroll-views) |
| show a picture or draw something | [Images and drawing](#images-and-drawing) |
| build a widget of your own | [Canvas](#canvas), [Keyboard input for a canvas](#keyboard-input-for-a-canvas) |

This is the smallest useful example, a button that does something:

```rust
if ui.button(ID_APPLY, "Übernehmen") & EV_ACT != 0 {
    // the user pressed it
}
```

A widget needs an id, and it returns `EV_*` flags that say what happened ([chapter 3](03-model.md)).
Labels are copied, so they may come from a temporary `String`. The exact signatures are in [API.md](../API.md),
sections Widgets, Text boxes, Lists and Values.

## Text and buttons

A row with several kinds of buttons:

```rust
ui.box_begin(0, BOX_H | BOX_XCENTER, 12);
if ui.accent_button(ID_APPLY, "Übernehmen") & EV_ACT != 0 {
    ui.cmd_run(CMD_RESET, 0); // the work runs in App::command after the frame
}
ui.next_flags(ST_DISABLED);
ui.button(ID_APPLY + 1, "Deaktiviert");
ui.next_icon(IC_ADD);
ui.button(ID_APPLY + 2, "Mit Icon");
ui.icon_button(ID_APPLY + 3, IC_SAVE, "Speichern"); // the label becomes the tooltip
ui.cmd_button(CMD_SAVE, ST_ICON_ONLY | ST_SUBTLE);   // a button for a command (chapter 6)
ui.tooltip("Speichert das Bild");                     // tooltip of the last widget
ui.box_end();
```

### Show text

```rust
ui.heading(1, TS_TITLE, "Einstellungen");
ui.text(TS_BODY | TX_SECONDARY | TX_WRAP, "Ein längerer Text, der umbricht.");
```

The first flag is the text style. The sizes are font size and line height in DIP, the pixels of a display at 100 %.

| Text style | Size | Text style | Size |
|---|---|---|---|
| `TS_CAPTION` | 12 / 16 | `TS_TITLE` | 28 / 36 |
| `TS_BODY` | 14 / 20 | `TS_TITLE_LARGE` | 40 / 52 |
| `TS_BODY_STRONG` | 14 / 20 | `TS_DISPLAY` | 68 / 92 |
| `TS_SUBTITLE` | 20 / 28 | | |

Add flags for the colour, the alignment and long texts:

| Flag | Effect |
|---|---|
| `TX_SECONDARY`, `TX_TERTIARY` | weaker text colours |
| `TX_ACCENT` | the accent colour |
| `TX_CENTER`, `TX_RIGHT` | centred or at the right |
| `TX_WRAP` | wraps at the width of the box |
| `TX_HYPHENATE` | with `TX_WRAP`: hyphenates words that do not fit, see [chapter 11](11-styles-and-fonts.md) |
| `TX_ELLIPSIS` | cuts with "…". With `TX_WRAP` it cuts at the height of `next_size`. |

`heading(level, style, text)` draws the same text as a section title. Level 1 is the top. Screen readers know it as
a heading, and their heading navigation finds it ([chapter 19](19-accessibility.md)).

### Choose a button

| Button | Use |
|---|---|
| `button(id, label)` | the normal button |
| `accent_button(id, label)` | the main action, in the accent colour |
| `icon_button(id, IC_*, label)` | only an icon, the label becomes the tooltip |
| `toggle_button(id, label, &mut v)` | stays pressed while `v` is not 0 |
| `tool_button(id, IC_*, label, &mut sel, mine)` | one tool of a palette, checked when `sel` equals `mine` |
| `cmd_button(cmd, ST_*)` | a button for a command, see [chapter 6](06-commands-and-menus.md) |

### Change the look of the next widget

Call `next_flags` or `next_icon` before the widget. `next_icon(IC_*)` adds an icon.

| Flag for `next_flags` | Effect |
|---|---|
| `ST_DISABLED` | cannot be used |
| `ST_SUBTLE` | transparent, as in a tool bar |
| `ST_ACCENT` | the accent colour |
| `ST_CHECKED` | looks checked |
| `ST_LARGE` | icon button with a big icon above the label |
| `ST_COMPACT` | less high |
| `ST_NOFOCUS` | not reachable with Tab |
| `ST_ICON_ONLY` | hides the label |

### Add a tooltip or a context menu

These calls come after the widget and belong to the last one.

| Call | Effect |
|---|---|
| `tooltip(s)` | shows a tooltip |
| `tooltip_part(s, part)` | a tooltip for one part, such as an item on a canvas. The delay starts again when `part` changes. |
| `context_menu(menu)` | opens a menu with a right click |

### Icons, lines and progress

| Call | Shows |
|---|---|
| `icon(IC_*, size_dip)` | an icon |
| `separator()` | a dividing line |
| `progress(id, v, max)` | a progress bar |

## Choices and numbers

```rust
const RG_SIZE: Range = Range::new(1, 100, 1, 0);     // min, max, step, flags

ui.checkbox(ID_SHOW, "Anzeigen", &mut self.show);
for (k, label) in ["Rot", "Grün", "Blau"].iter().enumerate() {
    ui.radio(ID_MODE + k as u32, label, &mut self.mode, k as i32);
}
ui.switch(ID_SHOW + 1, "WLAN", &mut self.wlan);
ui.next_size(200, 0);
if ui.slider(ID_SIZE, &mut self.size, &RG_SIZE) & EV_COMMIT != 0 {
    // released: a good moment for expensive work
}
ui.number_box(ID_SIZE + 1, &mut self.size, &RG_SIZE);
```

Each widget changes your variable itself. A `Range` can have these flags:

| Flag | Effect |
|---|---|
| `RG_VERT` | a vertical slider. It needs a height: `next_size(60, 100)`. |
| `RG_TICKS` | tick marks |
| `RG_TIP` | shows the value while dragging |

### Numbers with decimals

`slider_f` and `number_box_f` work with an `f64` and a `RangeF`:

```rust
const RF_ZOOM: RangeF = RangeF::new(10.0, 800.0, 0.0, 1, 0);  // min, max, step, decimals, flags

ui.next_size(200, 0);
ui.slider_f(ID_ZOOM, &mut self.zoom, &RF_ZOOM);
ui.number_box_f(ID_ZOOM + 1, &mut self.zoom, &RF_ZOOM);
```

What happens to a number that the user types:

| Widget | Typed number |
|---|---|
| `number_box` | is only limited to the range |
| `number_box_f` | also snaps to the step, as `slider_f` does |
| `number_box_f` with `RG_FREE` | keeps its value, so 82 stays 82. The step is only for the keys and for dragging a slider. |

The steps are the multiples of the step and the minimum. A range of 1 to 600 by 10 gives 1, 10, 20 and so on. With
step 0 nothing snaps.

`ui.fmt_f64(v, decimals)` and `ui.parse_f64(s)` turn numbers into text and back. They use the decimal separator of
the UI, by default `,`. `set_decimal_sep` changes it.

## Text input

```rust
let ev = ui.textbox(ID_NAME, Some("Name"), &mut self.name, 256);
if ev & EV_COMMIT != 0 {
    // Enter was pressed, or the box lost the focus
}
```

| Argument | Meaning |
|---|---|
| `id` | the id of the box |
| `placeholder` | the text an empty box shows, or `None` |
| `buf` | your `String` |
| `cap_flags` | the capacity in bytes, combined with `TB_*` flags. It takes the bits 0..22, so 8 MB is the limit. |

`EV_ACT` means that the text changed. `EV_COMMIT` means that the user is done: with Enter, with Esc, or by going
somewhere else.

| Flag | Effect |
|---|---|
| `TB_PASSWORD` | hides the text |
| `TB_READONLY` | can be selected and copied, not changed |
| `TB_DIGITS` | only digits |
| `TB_SIGNED`, `TB_DECIMAL` | with `TB_DIGITS`: also a minus sign, also a decimal separator |
| `TB_MULTI` | several lines. Give the box a height with `next_size`. |
| `TB_WRAP` | with `TB_MULTI`: wraps long lines |
| `TB_HYPHENATE` | with `TB_WRAP`: hyphenation, see [chapter 11](11-styles-and-fonts.md) |
| `TB_SPELL` | [spell checking](#spell-checking) |

For formatted text with bold, lists and links, or for source code with highlighting, use the editors `ui.richtext`
and `ui.code_editor` ([chapter 28](28-text-editors.md)).

### How the cursor moves and lines break

Text boxes follow the rules of Unicode 15.0 (UAX #29 and #14), so they treat text the way people see it:

| Action | What happens |
|---|---|
| arrow keys, Delete | work on whole visible characters: an accented letter made of two code points, an emoji family, a flag |
| Backspace | removes an emoji sequence whole. Of other characters it removes the last code point. |
| Ctrl+arrow, double click | work on words. `can't` and `3.14` are one word each, a run of punctuation is one unit. |

Lines break after spaces and hyphens, and between ideographs. They never break inside a number or before a closing
bracket. A soft hyphen (U+00AD) is invisible inside a line, and a line that breaks there gets a hyphen. This holds
for wrapped boxes and for `TX_WRAP`.

Code of your own finds the same functions in `text::segment`:

| Function | Purpose |
|---|---|
| `graphemes` | the visible characters |
| `word_bounds`, `word_at` | words |
| `line_breaks`, `wrap_end` | where a line may break, where it ends |
| `wrap_end_hyph` | the same with soft hyphens and a hook for hyphenation, such as `spell::Hyphenator::hyphenate` |

### Password boxes and input methods

An input method is the system's helper for typing Japanese or Chinese, for example. A `TB_PASSWORD` box switches it
to the purpose `IP_PASSWORD` while it has the keyboard. Afterwards, or when its window closes, the old purpose comes
back. Your app does not have to call `plat::ime_purpose`. The test is `tests/password.uis` in `viewtest`.

| System | What `IP_PASSWORD` does |
|---|---|
| Windows | takes the input method away |
| X11 | keeps the keys from IBus, as GTK does |
| Wayland | tells the compositor |

## Clipboard

| Call | Purpose |
|---|---|
| `clip_set`, `clip_get` | write and read text and other formats |
| `clip_set_image`, `clip_get_image` | write and read a picture |

Runs without a window use a private clipboard, so tests never touch yours.

On Android the calls use the system's `ClipboardManager`, with some limits:

* Text and HTML reach other apps.
* A picture travels as a PNG through the app's `GalleryFiles` provider, which the manifest declares. Without it,
  pictures stay in the app.
* The library's RTF and DOCX forms stay in the app. They count as long as the system's clip is the one the app set.
* Only the app with the focus may read the clipboard. A paste right after the system's picker may find it empty.

## Spell checking

A text box with `TB_SPELL` underlines misspelled words with a red wavy line. It works with one line and with
`TB_MULTI`:

```rust
ui.textbox(ID_BODY, None, &mut self.body, 4096 | TB_MULTI | TB_WRAP | TB_SPELL);
ui.spell_enable(self.settings.spelling);      // the switch for the whole UI (default on)
ui.spell_language("en-GB");                   // default "": the user's languages
let bad = ui.spell_errors(ID_BODY);           // misspelled byte ranges, as last checked
if let Some(sp) = ui.speller() { sp.add("JFLib"); } // spell::Speller: check, suggest, add, ignore
```

A right click on a marked word opens a menu. So does the menu key or Shift+F10 with the text cursor in the word.

| Menu item | Effect |
|---|---|
| up to five suggestions | replace the word |
| "Zum Wörterbuch hinzufügen" | writes the word to `config://spell/<language>.dic`, one word per line |
| "Ignorieren" | accepts the word for this session |

On words without a mark the app's own `context_menu()` still opens. The word being typed is marked only once the
text cursor leaves it. Password, read-only and digit boxes are never checked.

### Several languages and rich text

A rich-text editor with `RT_SPELL` checks the same way. Each run, a piece of text with one format, is checked in
its own language. `Fmt::lang` holds it as a BCP 47 tag such as `de-DE`, and "" means the language of the UI.

| Call | Purpose |
|---|---|
| `ui.spell_for(tag)` | the checker of a language. There is one per language, loaded like the UI's own. |
| `ui.spell_set_for("de", speller)` | uses the app's own checker for a language |
| `ui.spell_options(spell::Opts::office())` | skips words in UPPER CASE, words with digits and addresses, and marks repeated words |
| `spell::AutoCorrect` | corrects while the user types |

### Where the dictionaries come from

The crate `spell` first asks the system's checker. When that does not know the language, the library reads Hunspell
dictionaries itself.

| System | The system's checker | Its folders with Hunspell dictionaries |
|---|---|---|
| Windows | `ISpellChecker` | `DICPATH` |
| macOS | `NSSpellChecker` | `DICPATH`, `~/Library/Spelling` |
| iOS | `UITextChecker` | `DICPATH` |
| Linux | none | `DICPATH`, `~/.local/share/hunspell`, `/usr/share/hunspell` and `myspell` beside it |
| Web, Android | none | none |

`DICPATH` is an environment variable with a list of folders. On every system the library then looks into
`config://hunspell` and into the app's own folder `apps/NAME/assets/hunspell`. A language needs two files, such as
`de_DE.aff` and `de_DE.dic`.

`spell_sources(SRC_APP)` limits the search to the app's dictionaries. `spell_set(Speller::with_dictionary(..))` sets
one checker of your own.

### Speed

* Results are kept per text and per word, so typing checks only new words.
* A long text is checked in slices of at most 6 ms per frame.
* `spell_state()` is `SPELL_LOADING` while a dictionary is read in the background.
* Suggestions from Hunspell are made on a worker thread, because a long German compound takes up to a few tenths of
  a second. The menu opens at once with "Vorschläge werden gesucht …" and fills when they are there. Windows'
  checker answers at once.

### Test it

Runs without a window read only `app://hunspell` and keep the word list and the ignored words in memory. So a script
gives the same result everywhere. They also make suggestions at once. With `ui.spell_suggest_async(true)` a script
sees the waiting menu, and `sync` waits for the worker (`apps/spelltest/tests/async.uis`).

The reader follows Hunspell 1.7: affixes, compounds, `COMPOUNDRULE` and case rules. It was compared with the real
de_DE, en_US and en_GB dictionaries and twelve more ([ROADMAP_2026.md](../ROADMAP_2026.md), 4).

| Test | Checks |
|---|---|
| scripts of `apps/spelltest` | marks, menu, word list, typing, language |
| `apps/spelltest` with `--test engine` | the Hunspell rules |
| `apps/spelltest` with `--compare AFF DIC WORDS [--sug N]` | a word list with any dictionary, for example to compare it with Hunspell |
| `plattest --test spell` | the real `ISpellChecker` |

## Colours and special sliders

```rust
ui.angle(ID_ANGLE, &mut self.angle, 0);
ui.swatch(ID_COLOR, self.color, false);
ui.color_picker(ID_COLOR + 1, &mut self.color);
```

| Widget | Purpose |
|---|---|
| `angle(id, &mut deg, flags)` | a dial for an angle |
| `swatch(id, argb, selected)` | a small field that shows a colour |
| `color_picker(id, &mut argb)` | a colour picker |
| `color_picker_ex(id, &mut argb, CP_*)` | the picker with more parts, see below |
| `color_wheel(id, &mut hsv_or_argb, CW_HSV)` | a colour wheel. With `CW_HSV` the slice holds hue, saturation and value, else one ARGB value. |
| `prop_slider(id, label, &mut v, &range, default)` | a row as in paint.net, with label, slider and a reset button |
| `prop_slider_f` | the same for an `f64` |
| `track_slider(id, &mut v, &range, Some(&track))` | a slider over a gradient: `Track::new(TK_*, &stops)` |
| `pan(id, &mut x, &mut y, thumb, ver, flags)` | picks a point on a small picture |

`hsv_to_rgb` and `rgb_to_hsv` convert colours. Hue is in tenths of a degree, saturation and value go from 0 to 1000.

| Flag for `color_picker_ex` | Adds |
|---|---|
| `CP_ALPHA` | a slider for transparency |
| `CP_FIELDS` | number boxes and a box for the hex value |
| `CP_PIPETTE` | a pipette button beside the preview, to pick a colour anywhere on the screen |

The pipette works on Windows, on X11, through the screenshot portal of Wayland and Flatpak, and through the
EyeDropper of Chromium. Elsewhere the button is not shown. The picked colour keeps the alpha value. It arrives in
the picker's next pass as `EV_ACT | EV_COMMIT`. To pick without the picker, call `ui.pick_color()`
([chapter 21](21-desktop-integration.md)).

## Tabs, lists and scroll views

Two tabs, the first with a list, the second with a part that opens and closes:

```rust
ui.tabs(ID_TABS, &mut self.tab, &["Allgemein", "Erweitert"]);
if self.tab == 0 {
    ui.next_size(0, 200);
    let (first, end) = ui.list_begin(ID_LIST, &mut self.sel, 1000, 0); // 1000 rows, default height
    for i in first..end {                                              // only the visible rows
        if ui.list_item(i, &format!("Eintrag {}", i + 1)) & EV_DOUBLE != 0 {
            ui.cmd_run(CMD_OPEN, i as u32);
        }
    }
    let (_ev, _v) = ui.list_end(&mut self.sel);
} else {
    if ui.expander_begin(ID_EXP, "Erweiterte Einstellungen", &mut self.exp) != 0 {
        ui.checkbox(ID_AUTO, "Automatisch speichern", &mut self.auto);
    }
    ui.expander_end();
}
```

`expander_begin(id, header, &mut open)` returns a value other than 0 when you have to emit the content.
`expander_end()` always follows.

### Fill a list

`list_begin(id, &mut sel, count, row_h)` returns the rows that are visible. You emit only those, so a list may have
any number of rows.

| Row | How to emit it |
|---|---|
| a text | `list_item(i, label)` |
| other widgets | `list_item_begin(i)`, then the widgets, then `list_item_end()` |

End the list with `list_end_full(&mut sel)`. It returns a `ListEnd { ev, sel, drop }`:

| Event | Meaning |
|---|---|
| `EV_ACT` | another row is selected |
| `EV_DOUBLE` | a double click |
| `EV_DRAG` | a row was dragged to a new place, `drop` is `Some((from, to))` |

Rows can be dragged when you write `row_h | LF_REORDER`. Your app then moves the item itself, as the section
"Listen" of the gallery shows.

`list_end(&mut sel)` is the older form. It returns `(EV_*, value)` with `from | to << 16` as the value. So it does not
report a move from or to a row past 65 535.

### Make an area scroll

Put the content between `scroll_begin(id, flags)` and `scroll_end()`, and give the view a size, such as
`next_size(0, -1)`. The flags can be combined with the `BOX_*` flags.

| Flag or call | Purpose |
|---|---|
| `SC_V`, `SC_H` | scrolls vertically, horizontally |
| `SC_NOBAR` | no scroll bars |
| `scroll_to`, `scroll_pos` | set and read the position |
| `scroll_extent` | the size of the content |
| `scrollbar(id, &mut pos, content, view, vertical)` | a scroll bar alone, for a canvas of your own |

### Fast scrolling in a widget of your own

JFLib draws only what changed. It divides the window into cells of 32 × 32 px, computes a hash of the commands in
each cell and compares it with the last frame. The changed cells are the dirty regions.

When only the content of a scroll view moved, the pixels that stay visible are **copied**. Only the band that came
into view and what really changed is drawn. The result is byte for byte that of a full redraw. Scroll views, lists,
data views, `vlist`, document and code views and multi-line text boxes do this.

A widget that draws its content at `origin - offset` can join in:

1. Call `ui.scroll_copy_begin(id, ox, oy)` right after its `clip_push`. `ox` and `oy` are the origin of the content in
   window px, that is its place minus the scroll offset. They are `i64`, for long contents.
2. Draw the content.
3. Call `ui.scroll_copy_end()` before the `clip_pop`.

| Content | What happens |
|---|---|
| text, icons, images | are copied |
| rounded corners, circles, lines, `Draw` objects | are drawn again, because the rasterizer works in absolute coordinates |
| what does not move with the origin, such as a sticky header | is drawn again |
| flat areas, such as cards and backgrounds | are cheaper to fill again than to copy |

Copying costs memory bandwidth. So JFLib measures for each view whether a frame copies.

## Images and drawing

`image(id, &Rc<Surface>, ver)` shows a picture in its natural size, or in the size of `next_size`. A `Surface` is
a rectangle of pixels in memory. Raise `ver` when its pixels change, because the renderer compares only this number.

### Draw between the widgets

You can draw at any place of a frame. This line under the last widget is one pixel high:

```rust
let r = ui.last_rect();
let c = ui.color(T_ACCENT);
ui.draw_color(c);
ui.draw_rect(r[0], r[1] + r[3] - ui.hair(), r[2], ui.hair());
```

All positions are physical pixels, on the current layer. The colours of the theme come from `ui.color(T_*)`.

| Call | Draws |
|---|---|
| `draw_color(argb)` | sets the colour for the next calls |
| `draw_rect`, `draw_rrect`, `draw_frame` | a rectangle, a rounded one, only its border |
| `draw_text(x, y, s, FONT_* \| size_fx << 8)` | text |
| `draw_icon(IC_*, x, y, size_fx)` | an icon |
| `draw_circle`, `draw_line` | a circle, a line. They take 24.8 fixed point numbers, that is px × 256. |
| `draw_image(&rc, ver, x, y, w, h)` | a picture |
| `draw_clip`, `draw_unclip` | limits the drawing to a rectangle, ends the limit |

### Work with the pixels yourself

A paint program changes pixels directly. Start with `gfx::Surface::new(w, h, FMT_PARGB)`.

| Tool | Purpose |
|---|---|
| `gfx::Dc` | `fill`, `blit` and `blit_scaled`, with clip and origin |
| `gfx::path`, `raster`, `stroke` | anti-aliased vector paths |
| `gfx::blendmode` | blend modes |
| `gfx::tmask` | selection masks |
| `gfx::flood`, `gfx::gradient` | flood fill, gradients |
| `ui.text` | the text engine (`text::Text`). It draws text into any surface with `set_font`, `draw` and `measure`. |
| `img_core::ops` | rotates, flips, scales and crops |
| `img_core::resample` | resizes with filters |
| `img_core::xform` | affine transforms |

## Canvas

A canvas is an area that you draw yourself, and that gets all input of the mouse, the pen and the finger. Use it for a
drawing board, a map, a game board or a web page.

`canvas(id, Some(draw), user, version)` takes an object that implements `ui::Draw`. The renderer calls it when the
area has to be drawn:

```rust
struct Board {
    img: RefCell<gfx::Surface>,
}

impl Draw for Board {
    fn draw(&self, g: &mut Gfx, r: [i32; 4]) {
        g.dc.set_color(0xFFFF_FFFF);
        g.dc.fill(g.sf, r[0], r[1], r[2], r[3]);
        g.dc.blit(g.sf, &self.img.borrow(), r[0], r[1]);
        g.dc.set_color(0xFF00_78D4);
        g.shapes().stroke_rrect(r[0] + 4, r[1] + 4, r[2] - 8, r[3] - 8, 6, 2);
    }
}
```

In `frame` you place the canvas and react to its input. Here the user paints with the left button:

```rust
// in frame (board: Rc<Board>, board_ver: u32):
ui.next_size(320, 200);
let d: DrawRef = self.board.clone();
let inp = ui.canvas(ID_CANVAS, Some(d), 0, self.board_ver).clone();
let news = inp.pressed != 0 || inp.pts.len() > 1; // a press, or points beside the last known one
if news && inp.ev & EV_HELD != 0 && inp.btn & (1 << BTN_LEFT) != 0 {
    let mut img = self.board.img.borrow_mut();
    let mut dc = gfx::Dc::new(img.w, img.h);
    dc.set_color(self.color);
    for p in &inp.pts {                       // every move point since the last frame
        dc.fill(&mut img, p[0] - 2, p[1] - 2, 5, 5);
    }
    self.board_ver += 1; // the content changed: the canvas must be redrawn
    ui.repass();         // ... in this frame (its command carries the old version)
}
```

1. `ui.canvas` returns a borrow of `ui`. Clone the input before you call more methods of `ui`.
2. The version tells the renderer that the content changed. Raise it after every change.
3. `ui.repass()` runs the frame function again, so the new version counts at once.
4. In that second pass the button is still held, but there is nothing new. `news` is false then, so the passes end.

`canvas_damage(id, x, y, w, h)` redraws a part without a new version.

### Rules for the draw object

`draw` gets a `Gfx` and the rectangle of the widget. The clip, the area that can be painted, is already set.

| Part of `Gfx` | Purpose |
|---|---|
| `g.dc` | the draw context |
| `g.sf` | the surface to draw on |
| `g.shapes()` | anti-aliased rounded rectangles, circles and lines |

The text engine is there too, as `g.text`.

* Draw the same pixels whatever the clip is. It may be only a part of the widget: a dirty rectangle or a band of rows.
* `draw` always runs on the UI thread. Large redraws draw the other commands on several threads
  ([chapter 9](09-threads.md)).
* Share the data with your app through `Rc`, `RefCell` or `Cell`.

### Read the mouse and the pen

`UiInput` holds the input of the canvas. All positions are relative to it.

| Field | Meaning |
|---|---|
| `x`, `y` | the pointer |
| `press_x`, `press_y` | where the button went down |
| `btn`, `pressed`, `released` | buttons held, newly pressed, newly released. Each is the bit `1 << BTN_*`. |
| `pts` | all move points since the last frame |
| `wheel_x`, `wheel_y` | [the wheel](#scroll-with-the-wheel-and-the-touchpad) |
| `mods` | Shift, Ctrl, Alt and so on |
| `key` | the first key that nobody consumed |
| `pressure`, `ppress` | pressure of the pen, now and for each move point |
| `ptype` | mouse, pen, eraser or finger |
| `tilt_x`, `tilt_y` | tilt of the pen |

### Scroll with the wheel and the touchpad

A mouse wheel turns in notches. A touchpad, a trackpad or a high-resolution wheel scrolls by pixels, and then
`wheel_precise` is set. Handle both:

```rust
let inp = ui.canvas(ID_PAGE, Some(d), 0, self.ver).clone();
if inp.wheel_precise {
    self.page.scroll_px(inp.wheel_px_x, -inp.wheel_px_y);        // a touchpad: at once
} else if inp.wheel_x != 0 || inp.wheel_y != 0 {
    let (line, page) = (self.page.line_px(), self.page.height_px());
    let dy = -inp.wheel_y * ui.wheel_notch_px(line, page, false) / 120; // a page: WHEEL_PAGE
    let dx = inp.wheel_x * ui.wheel_notch_px(line, page, true) / 120;
    self.page.scroll_smooth(dx, dy);
}
```

| Field or call | Meaning |
|---|---|
| `wheel_x`, `wheel_y` | notches, 120 each. Up and right are positive. |
| `wheel_px_x`, `wheel_px_y` | the turn in physical pixels, for a precise device. Up and right are positive. Scroll by them at once, without smooth scrolling. |
| `ui.wheel_lines()` | how many lines a notch scrolls. `plat::WHEEL_PAGE` stands for a page. |
| `ui.wheel_chars()` | how many characters a notch scrolls sideways |
| `ui.wheel_notch_px(line_px, page_px, horizontal)` | the same in pixels, for the lines of your view |

A precise turn also sets `wheel_x` and `wheel_y`. What is left of a fraction counts for the next turn.

The number of lines is the user's setting in the system. Its change reaches the app as `UIC_SETTINGS`.

| System | Where the number of lines comes from |
|---|---|
| Windows | the mouse settings (`SPI_GETWHEELSCROLLLINES`) |
| KDE | `WheelScrollLines` |
| elsewhere, and without a window | 3 |

The library's own views follow it too. In scroll views, lists and documents a line is `WHEEL_LINE_DIP`, 16 DIP, so a
notch of three lines scrolls 48 DIP. Text boxes, editors and the terminal use the height of their own lines.

### What each system reports for a touchpad

| System | Report |
|---|---|
| macOS and iPad (trackpad), Wayland (fingers), Android 14 and later (touchpad) | pixels, `plat::WHEEL_PIXELS` |
| Windows (precision touchpad, high-resolution wheel) | fine steps of the 120, `plat::WHEEL_FINE` |
| Wayland, Android (high-resolution wheel) | the same fine steps |
| X11 | only notches. Its smooth scrolling through XInput 2 is not read yet. |
| Browser | 120 per notch |

A turn on Windows counts as fine when it comes from a touchpad or is no multiple of 120. JFLib turns it into pixels:
120 are `wheel_lines()` lines of 16 DIP. Chromium takes 100/3 DIP a line. A browser that wants its distances scales
Windows' pixels by 25/12.

A test script plays all this ([chapter 12](12-testing.md)). `viewtest` and `gallery` each have an example,
`tests/wheel.uis`.

```uis
# a touchpad on Windows
wheel #101 -30 fine

# a trackpad: down 24, right 10
wheel #101 -24 10 pixels

# the user's setting: 5 lines per notch, or: page
system env jfgui_WHEEL_LINES 5

# tells the app about it
system settings other
```

### Set the mouse pointer

Without anything from you a canvas shows the crosshair. Pick another shape before you call it:

```rust
let shape = match css { Css::NotAllowed => CUR_NOT_ALLOWED, Css::Grab => CUR_GRAB, Css::Url(k) => {
    ui.cursor_custom(self.page_cursors[k]); CUR_CUSTOM }, .. };
ui.cursor_next(shape);
let inp = ui.canvas(ID_PAGE, Some(d), 0, self.ver).clone();
```

| Way | Shapes |
|---|---|
| `ui.cursor_next(shape)` | every shape. It counts for the next hit box, that is a canvas, a button or a `hit_rect`, and wins over the flags. |
| `next_flags(CUR_* << HB_CURSOR_SHIFT)` | only the first shapes, `CUR_ARROW` to `CUR_NONE`, and `CUR_CUSTOM`, because there are only 4 bits |

The arrow `CUR_ARROW` is 0. So add `HB_CURSOR_SET` to the flags when you mean the arrow and not the crosshair. The
pointer of a web page changes with what lies under it, so set it every frame.

Besides the usual shapes there are those of the CSS property `cursor` (`CUR_X0` to `CUR_X_END`):

| Group | Shapes |
|---|---|
| Not possible, help, busy | `CUR_NOT_ALLOWED`, `CUR_NO_DROP`, `CUR_HELP`, `CUR_PROGRESS` |
| Hand | `CUR_GRAB`, `CUR_GRABBING` |
| Zoom | `CUR_ZOOM_IN`, `CUR_ZOOM_OUT` |
| Tables and text | `CUR_CELL`, `CUR_VTEXT` |
| Link, copy, menu | `CUR_ALIAS`, `CUR_COPY`, `CUR_CONTEXT_MENU` |
| Scroll and columns | `CUR_ALL_SCROLL`, `CUR_COL_RESIZE`, `CUR_ROW_RESIZE` |
| Edges | `CUR_SIZE_N`, `CUR_SIZE_S`, `CUR_SIZE_E`, `CUR_SIZE_W` |
| Corners | `CUR_SIZE_NE`, `CUR_SIZE_NW`, `CUR_SIZE_SE`, `CUR_SIZE_SW` |

You can also draw a pointer yourself, such as the picture of a page's `cursor: url(..)`:

| Call | Purpose |
|---|---|
| `ui.cursor_new(draw, w, h, hot)` | makes a pointer and returns its handle. `hot` is the point that clicks. 32 are possible at most. |
| `ui.cursor_custom(handle)` | the pointer that `CUR_CUSTOM` shows from now on |
| `ui.cursor_replace(handle, draw, w, h, hot)` | draws it anew under the same handle |
| `ui.cursor_free(handle)` | gives the slot back |
| `ui.cursor_at(x, y)` | the shape at a point (px) in the last pass |

The example is `tests/cursors.uis` in `apps/viewtest`. Not every system has every shape, see
[Mouse pointers of the systems](#mouse-pointers-of-the-systems).

### Zoom and pan without drawing anew

A large map or picture is expensive to draw for every step of a zoom. With `ui.canvas_gpu` you tell the library what
the canvas shows. While the view moves and the content stays, the graphics card then moves and scales tiles that were
drawn once.

Call `ui.canvas_gpu(CanvasDesc { .. })` right after the canvas:

| Field of `CanvasDesc` | Meaning |
|---|---|
| `id`, `name` | the id and a name |
| `rect` | the rectangle in the window that the content fills |
| `view` | the `CanvasView { scale, ox, oy }`. The window px are o + content × scale. |
| `ver` | the version of everything the content shows |
| `content` | an `Rc<dyn CanvasContent>` |
| `gpu` | what the GPU may do, see below |
| `exact_pan` | the picture does not depend on the place, so moved pixels must match exactly |

`CanvasContent` has one function, `draw_view(g, view, rect)`. It draws the content through any view, opaque, and
paints what your `Draw` paints at that view.

| `gpu` | Effect |
|---|---|
| `CanvasGpu::Pan` | only moves, by whole pixels at the same scale. Exact when the raster does not depend on the place. |
| `CanvasGpu::Zoom` | also scales the tiles during a zoom, which looks soft for a moment |
| `CanvasGpu::Cpu` | never uses the GPU |

* The tiles are textures of 256 x 256 px, kept under a memory budget.
* A moment after the last move the CPU draws the picture. At rest it is byte for byte the one without a GPU.
* `ui.canvas_gpu_damage(id, r)` reports a rectangle of the content that changed.
* Selections, handles and all else you record after the canvas stay normal commands above it.
* Without a GPU, on other targets and in runs without a window the call does nothing. The code is the same, and your
  `Draw` paints every frame.
* While a canvas is shown this way, `ui.fb()` lacks its view. Call `ui.gpu_settle()` first, outside a pass.

`image_view` (`ImageViewState::gpu`) and `diagram` (`DiagramState::gpu`) do all this themselves. Details and numbers
are in [GPU.md](../GPU.md), "Leinwände".

## Keyboard input for a canvas

A web page, a terminal or an emulator needs the keyboard for itself. With the flag `HB_KEYS` every key belongs to the
canvas while it has the focus. A click gives it the focus, and so does `ui.focus(id)`.

```rust
ui.next_flags(HB_KEYS | HB_CURSOR_SET | self.cursor << HB_CURSOR_SHIFT);
let inp = ui.canvas(ID_PAGE, Some(d), 0, self.ver).clone();
if inp.ev & EV_FOCUS != 0 {
    loop {
        let k = ui.key_take();
        if k == 0 {
            break;
        }
        if reserved(k) {
            ui.accel_run(k);         // the app's own shortcut
        } else {
            self.page.key_down(k);   // the engine; one it did not use comes back as accel_run(k)
        }
    }
}
```

| Call | Purpose |
|---|---|
| `ui.key_take()` | takes the first unconsumed key as `VK \| mods << 16`, or 0 when none is left |
| `ui.text_take` | takes the typed text |
| `ui.accel_run(key)` | gives a key back to the command table. Returns `true` when a command ran. |

Take the keys that your app needs itself first, such as Ctrl+T and Ctrl+Tab in a browser. In the example `reserved`
decides that.

What `HB_KEYS` switches off while the canvas has the focus:

* the shortcuts of the command table and `ui.undo_keys`
* Tab, the arrows and F6 of the keyboard navigation ([chapter 27](27-keyboard.md))
* the action of Enter and Space

An open popup of the window, such as a menu, keeps its keys, and `key_take` returns none then. Unlike `HB_TEXT`, the
flag brings no rules of a text box: no reserved keys, no input method, no on-screen keyboard. `apps/viewtest` is such
a page (`tests/keys.uis`).

### Pass every key on, down and up

A web page wants to know each `keydown` and `keyup`. Use `ui.key_event_take()` instead of `key_take`. It returns one
`KeyEvent` after the other, then `None`:

```rust
while let Some(k) = ui.key_event_take() {
    if k.down && reserved(k.vk | k.mods << 16) {
        ui.accel_run(k.vk | k.mods << 16);
    } else {
        let key = char::from_u32(k.ch).filter(|_| k.ch != 0);   // None: a named key ("Enter")
        self.page.key(k.down, k.vk, key, k.dead, k.mods, k.repeat, k.scancode, k.location);
    }
}
```

| Field | Meaning |
|---|---|
| `vk`, `mods` | the key and Shift, Ctrl, Alt and so on |
| `down`, `repeat` | pressed or released, and whether the system repeats a held key |
| `code` | the place on the keyboard as a USB HID usage (`plat::KC_*`), the same on every platform and layout. See [chapter 39](39-games.md). |
| `scancode` | the platform's own code for the place, see below |
| `location` | `KL_LEFT` or `KL_RIGHT` for the two Shift, Ctrl, Alt and Windows keys, `KL_NUMPAD`, else `KL_STANDARD` |
| `ch` | the character of the key in the user's keyboard layout, or 0 |
| `dead` | a dead key, such as ´ ^ ~. `ch` is then its spacing character. |

`plat::key_code_name(code)` returns the name a web page uses for `code`. A key that you take here is taken for
`key_take` too. The text still comes through `text_take`. A released key gives a pass of its own while such a canvas
has the focus.

### The character of a key

`ch` respects Shift, Caps Lock and AltGr, but not Ctrl, Alt and the Windows or Super key. A browser names a key the
same way, also when Ctrl is held and nothing is typed. On a German keyboard, whose Z sits at the US layout's Y:

| Keys | `vk` | `ch` |
|---|---|---|
| Ctrl+Z | `VK_Z` | `'z'` |
| Ctrl+Shift+Z | `VK_Z` | `'Z'` |
| Ctrl++ | `VK_OEM_PLUS`, the "=" of the US layout | `'+'` |
| AltGr+Q | `VK_Q` | `'@'` |
| Enter, Tab, Esc, Backspace, arrows, F1 | their own | 0, because they type no character |

| System | Source of `ch` | `scancode` |
|---|---|---|
| Windows | `ToUnicodeEx`, from Windows 10 1607 on. A pending dead key stays for the text. | the scan code, 0xE0.. for extended keys |
| Linux | the keymap of X11 and Wayland | the evdev code |
| macOS | `charactersIgnoringModifiers` | the USB HID usage |
| iOS, browser | 0 | the USB HID usage |
| Android | the layout of the hardware keyboard (`KeyCharacterMap`) | the evdev code. For a key of the on-screen keyboard 0, and `code` is 0 too. |

### Use an input method in a field of your own

A page may draw an input field itself, and the user wants to type Japanese or Chinese into it. Then you tell the
library where the field is, and you draw the text that is still being composed:

```rust
let want = self.page.focus_editable() && inp.ev & EV_FOCUS != 0;
if want != self.ime_on { self.ime_on = want; ui.ime_enable(want, IP_TEXT); }
if want {
    let c = self.page.caret_rect();                     // px of the window
    ui.ime_pos(c[0], c[1], c[3]);
    self.page.set_composition(&ui.ime_preedit());       // drawn by the page at its caret
    let typed = ui.text_take(256);                      // commits and typed text
    self.page.insert_text(&typed);
}
```

1. `ui.ime_enable(true, IP_TEXT)` when the field gets the focus, `ui.ime_enable(false, 0)` when it loses it.
2. `ui.ime_pos(x, y, h)` in every frame, at the text cursor of the field in window px. The list of candidates follows it.
3. `ui.ime_preedit()` returns the composed text and its cursor as a byte offset. It is empty when nothing is being
   composed. Draw it underlined at the text cursor. A change gives a pass.
4. The finished text comes through `text_take`, like typed text.

Other purposes are `IP_URL`, `IP_EMAIL`, `IP_NUMBER`, `IP_PHONE` and `IP_SEARCH`. `IP_PASSWORD` does here what it does
in a [password box](#password-boxes-and-input-methods), also when the purpose changes from one field to the next.

| System | Composition |
|---|---|
| Windows | hides the input method's own composition window, its list of candidates stays |
| IBus, Wayland | have no such window |
| Android | the on-screen keyboard reaches the field the same way. Its composition is the preedit, its commits are typed text. Deleting past the composition and Enter come as keys. |

The library's code and rich-text editors draw the composition in the text too. Its text boxes leave it to the window of
the input method. On Android, text boxes and `textbox_surface` get the keyboard's edits of their mirrored text instead.

### Play keys in a test script

| Command | Plays |
|---|---|
| `keydown CHORD`, `keyup CHORD` | holds a key and lets it go |
| `preedit "text" [CURSOR]` | a composition |
| `commit "text"` | its finished text |

`keydown` takes these options:

| Option | Meaning |
|---|---|
| `scan N` | the platform's scan code |
| `code N` | the key at the USB HID usage N, with this platform's scan code for it |
| `left`, `right`, `numpad` | the location |
| `char "c"`, `char none` | the character of another layout. Without it the keys have the characters of the US layout. |
| `dead` | a dead key |

The tests `keyraw.uis`, `keychar.uis` and `ime.uis` in `apps/viewtest/tests` show them.

The platform's own events carry the character and the location in `Event::y`. Read them with `plat::key_y`,
`key_location`, `key_char` and `key_dead`.

## Mouse pointers of the systems

| System | Shapes it has |
|---|---|
| Wayland with cursor-shape, browser | all |
| macOS | most |
| Windows | not-allowed, help, progress and the shapes for resizing |
| X11 | those of its cursor font, a few more than Windows |

JFLib draws some of the missing ones itself on Windows, X11 and Wayland without cursor-shape. These are grab,
grabbing, zoom-in, zoom-out, cell, vertical text, alias, copy and context menu.

* They are small bitmaps from `lib/plat/cursor_art.rs`, made once per size. They have the size of the system's
  pointers for the window's dpi.
* They are white with a black outline, as Windows' own. On X11 they are black with a white outline, as in the themes
  Adwaita and Breeze.
* Without the RENDER extension X11 keeps the shapes of its cursor font.

Where a shape is still missing, the system shows the one of `plat::cursor_fallback(shape)`. On macOS zoom and cell
become the crosshair, and an edge becomes its double arrow.
