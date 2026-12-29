# 28. Rich text and code editors: `ui.richtext`, `ui.code_editor`

JFLib has two ready-made editors. `ui.richtext` edits formatted text, like a small word processor. `ui.code_editor`
edits source code, with colours, line numbers and search. Use them when a text box from [chapter 5](05-widgets.md) is
not enough. The app `apps/editortest` shows both.

| You want to | Read |
|---|---|
| let the user write formatted text | [Rich text: show an editor](#rich-text-show-an-editor) |
| let the user edit source code | [Code: show an editor](#code-show-an-editor) |
| mark errors and warnings in code | [Show errors and warnings](#show-errors-and-warnings) |
| offer completion, rename, breakpoints | [Add language services](#add-language-services) |
| colour a language of your own | [Colour your own language](#colour-your-own-language) |

## What both editors have in common

Your app keeps a document. The editor draws it in every frame and changes it while the user types. The smallest rich
text editor looks like this:

```rust
self.doc = RichDoc::from_plain("Hello");                                        // once
if ui.richtext(ID_ED, &mut self.doc, 0) & EV_ACT != 0 { self.dirty = true; }    // in every frame
```

`EV_ACT` says that the text changed in this frame.

### The document

A text box works on one `String`. These editors have models of their own:

| Editor | Document | What it holds |
|---|---|---|
| `ui.richtext` | [`RichDoc`](../../lib/ui/rich_doc.rs) | paragraphs of runs. A run is a piece of text with one format. |
| `ui.code_editor` | [`CodeDoc`](../../lib/ui/code_doc.rs) | lines |

The document also carries its selection and its undo history (`ui::History`).

### Leave room for the ids

An editor uses more ids than the one you pass. Keep the following ones free:

| Call | Ids it takes |
|---|---|
| `ui.richtext(ID, ..)` | `ID` to `ID + 5` |
| `ui.richtext_toolbar(ID, ..)` | `ID` to `ID + 149` |
| `ui.code_editor(ID, ..)` | `ID` to `ID + 15` |

### Keys that work in both

A shared core ([`ed_core.rs`](../../lib/ui/ed_core.rs)) gives both editors the keys of the text boxes. The caret moves
by whole visible characters (grapheme clusters).

| Keys | What they do |
|---|---|
| arrows | move the caret. Ctrl with Left or Right moves by a word. |
| Home / End, PgUp / PgDn | start and end of the line, one view up or down |
| Ctrl+A | select everything |
| Ctrl+C / X / V | copy, cut, paste |
| Ctrl+Z / Y | undo, redo |

Input methods (IME) and screen magnifiers follow the caret through `ime_pos`. Text that IBus or Wayland is still
composing is drawn at the caret. For screen readers and test scripts each editor is a `K_TEXTBOX` record.

## Rich text: show an editor

The document comes first, for example in your app's `init`. Here it is built from three paragraphs: a heading, a
line with a bold word and a list item.

```rust
self.doc = RichDoc::from_paras(vec![
    Para::new().with("Title", Fmt::default()).attrs(RA_LEFT, LS_NONE, 0, PS_H1),
    Para::new().with("Some ", Fmt::default()).with("bold", Fmt::bold()).with(" text.", Fmt::default()),
    Para::plain("an item").attrs(RA_LEFT, LS_BULLET, 0, PS_NORMAL),
]);
```

In the frame you draw a toolbar, which is optional, and the editor below it:

```rust
if ui.richtext_toolbar(ID_TOOLS, ID_ED, &mut self.doc, RTB_ALL) & EV_ACT != 0 { self.dirty = true; }
ui.next_size(-1, -1);                                             // fill the place that is left
if ui.richtext(ID_ED, &mut self.doc, 0) & EV_ACT != 0 { self.dirty = true; }
if let Some(url) = ui.richtext_link(ID_ED) { ui.open_url(&url); } // Ctrl+click on a link
```

| Call | Arguments |
|---|---|
| `richtext` | id, document, flags from [the table below](#flags-of-the-rich-text-editor) or 0 |
| `richtext_toolbar` | id of the toolbar, id of its editor, document, groups of buttons |
| `richtext_link` | id of the editor. Returns the link the user activated, once. |

`RTB_ALL` shows every group of the toolbar. For fewer, combine these:

| Group | Buttons |
|---|---|
| `RTB_HISTORY` | undo, redo |
| `RTB_STYLE` | paragraph style, font family, size |
| `RTB_CHARS` | bold, italic, underline, strike |
| `RTB_COLOR` | text and highlight colour |
| `RTB_LINK`, `RTB_ALIGN`, `RTB_CLEAR` | link, alignment, clear format |
| `RTB_LISTS` | lists and indent |

### Load and save

```rust
let json = self.doc.to_json();           // keeps everything: for your own files
let html = self.doc.to_html();           // for other programs
let text = self.doc.to_plain();          // with list markers ("• ", "1. ")
```

Load your JSON again with `from_json`. For HTML there is `RichDoc::from_html`.

```rust
let doc = RichDoc::from_json(&saved).unwrap_or_default();
```

### Offer fonts of your own

A font that comes with your app needs a family name. After that, documents and the toolbar can use it. Do this once,
in `init`:

```rust
let f = ui.text.load_mem(SERIF, 0);
if f >= 0 { ui.font_register("DejaVu Serif", 400, false, f as u32); }
```

`font_register` takes the family name, the weight, whether it is italic, and the font.

## Rich text: formats and editing

### Format characters

A `Fmt` describes a run. A field that is 0 or empty takes the editor's default.

| Field | Meaning |
|---|---|
| `flags` | `RF_BOLD`, `RF_ITALIC`, `RF_UNDER`, `RF_STRIKE` |
| `color`, `bg` | text colour and highlight |
| `size` | in tenths of a point |
| `font` | a family of `font_register`, `"monospace"`, or a family that `ui.font_load` finds |
| `link` | the target of a link |

### Format paragraphs

`attrs` sets the four properties of a `Para`, in this order:

| Argument | Values |
|---|---|
| alignment | `RA_LEFT`, `RA_CENTER`, `RA_RIGHT`, `RA_JUSTIFY` |
| list | `LS_NONE`, `LS_BULLET`, `LS_NUMBER` |
| level | 0 to 8. Bullets change by level (•, ◦, ▪), numbers too (1., a., i.). |
| style | `PS_NORMAL`, `PS_H1` to `PS_H3`, `PS_QUOTE` |

### Change the document from code

Call the document's methods. Each call is one undo step.

| Method | What it does |
|---|---|
| `insert_text`, `insert_paras` | insert text or formatted paragraphs at the caret |
| `delete`, `split` | remove a range, start a new paragraph |
| `toggle(RF_BOLD)` | switches a flag of the selection on or off |
| `set_color`, `set_size`, `set_font` | format the selection |
| `set_link` | sets a link on the selection, or on the link at the caret. `""` removes it. |
| `set_align`, `set_style` | alignment and style of the selected paragraphs |
| `toggle_list`, `indent` | list on or off, list level |
| `undo`, `redo` | one step back or forward |
| `is_dirty`, `mark_saved` | whether there are unsaved changes, and "it is saved now" |

Without a selection, a format applies to what is typed next.

> **Note:** While you build a document you may set the attribute fields of a `Para` directly. Such a change cannot
> be undone.

### Keys of the rich text editor

| Keys | What they do |
|---|---|
| Ctrl+B / I / U | bold, italic, underline |
| Ctrl+Shift+X | strike |
| Ctrl+Space | clear the format |
| Ctrl+K | open the flyout for a link |
| Ctrl+L / E / R / J | align left, centred, right, justified |
| Ctrl+Shift+8, Ctrl+Shift+7 | bullets, numbers |
| Tab / Shift+Tab | list level in, out |
| Ctrl+1 / 2 / 3, Ctrl+0 | headings, body text |
| Ctrl+] / [ | larger, smaller |
| Ctrl+Shift+V | paste the text only |
| Enter in an empty list item | ends the list |
| Backspace at the start of an item | makes it body text |

### Flags of the rich text editor

| Flag | Meaning |
|---|---|
| `RT_READONLY` | the user can select and copy. A click opens a link. |
| `RT_NO_FRAME` | no frame |
| `RT_OPEN_LINKS` | the editor itself calls `open_url` for http, https and mailto links |
| `RT_TAB` | Tab inserts a tab when the caret is not in a list |
| `RT_PLAIN_PASTE` | always paste the text only |
| `RT_SPELL` | spell checking, each run in its own language, see [chapter 5](05-widgets.md) |

### Clipboard and high contrast

The editor copies text and HTML. The text has list markers when several paragraphs are copied. The HTML also holds
the exact piece as JSON in a comment, so copying from one rich text editor to another keeps every attribute. HTML
from browsers and office programs is read when you paste.

In high contrast, the colours of the system's scheme replace those of the document.

## Code: show an editor

A code editor needs a document and a highlighter, which knows the language and colours it. Set up both once:

```rust
let f = ui.text.load_mem(MONO, 0);
if f >= 0 { ui.mono_font_set(f as u32); }     // the monospace font, as for consoles
self.code = CodeDoc::from_text(&text);
self.code.tab_width = 4;                      // use_tabs = true indents with tabs
self.hl = Highlighter::for_name("main.rs");
```

Then draw the editor in every frame. `code_status` tells you where the caret is, for a status line:

```rust
ui.next_size(-1, -1);
if ui.code_editor(ID_CODE, &mut self.code, &self.hl, 0) & EV_ACT != 0 { self.dirty = true; }
let st = ui.code_status(ID_CODE);      // line / column of the caret, find matches
ui.text(TS_CAPTION, &format!("Zeile {}, Spalte {}", st.line, st.col));
```

To save, take the text back out of the document:

```rust
let text = self.code.text();
```

The editor shows line numbers, marks the current line and frames the pair of brackets at the caret. Brackets in
strings and comments do not count.

### Choose the language

`Highlighter::for_name` finds the language by a file name, an extension or the language's name. Anything unknown
stays plain. You can also ask for a language directly:

| Language | Highlighter | Extensions for `for_name` |
|---|---|---|
| Rust | `rust()` | `rs` |
| JSON | `json()` | `json`, `jsonc`, `geojson` |
| INI | `ini()` | `ini`, `cfg`, `conf` and similar |
| TOML | `toml()` | `toml`, `lock` |
| Markdown | `markdown()` | `md`, `markdown`, `mdown` |
| JavaScript | `javascript()` | `js`, `mjs`, `cjs` |
| CSS | `css()` | `css` |
| HTML, XML, SVG | `html()` | `html`, `htm`, `xhtml`, `xml`, `svg` |
| WebAssembly text | `wat()` | `wat`, `wast` |
| JFScript | `jfs()` | `jfs` |
| no colours | `plain()` | everything else |

### Flags of the code editor

| Flag | Meaning |
|---|---|
| `CE_READONLY` | select, copy and find only |
| `CE_NO_GUTTER` | no line numbers |
| `CE_NO_FRAME` | no frame |
| `CE_NO_FIND` | no find bar |
| `CE_NO_LINE` | the current line is not marked |
| `CE_MARKS` | keeps the column for [error markers](#show-errors-and-warnings), also when there are none |
| `CE_BREAKPOINTS` | a column for [breakpoints](#breakpoints-and-a-debuggers-line) |
| `CE_FOLDS` | keeps the column for [folding](#fold-parts-of-the-code), also when there is nothing to fold |

### Find and replace

Ctrl+F opens the find bar and Ctrl+H the one with replace. It finds while the user types. It can match the case and
whole words only. "Alle ersetzen" replaces every match as one undo step.

To open the bar from a menu, call `ui.code_find(id, query, replace)`:

| Argument | Meaning |
|---|---|
| `id` | the editor |
| `query` | the text to look for |
| `replace` | `true` also shows the row for replacing |

### Keys of the code editor

| Keys | What they do |
|---|---|
| Enter | new line with the same indentation. After an opening bracket it is one level deeper, and the closer of `{}` gets a line of its own. |
| a closing bracket on a blank line | goes one level out |
| Tab / Shift+Tab | indent the selected lines, or take the indent back |
| Home | first character of the line that is not blank, then column 0 |
| Ctrl+/ | line comments on or off |
| Alt+Up / Alt+Down | move the lines |
| Ctrl+C / X without a selection | copy or cut the whole line |
| F3 / Shift+F3, in the find box also Enter / Shift+Enter | next, previous match |

### Colours and font size

| Call | What it does |
|---|---|
| `ui.code_theme()` | the colours that follow the UI: light or dark syntax colours on the colours of a text box |
| `ui.code_theme_set(Some(CodeTheme::dark()))` | fixes the colours, here to dark |
| `ui.code_font_size(pt)` | the size of the font. The default is 10 pt. |

In high contrast the editor uses the few colours of the system's scheme, with keywords in bold.

## Show errors and warnings

A message of a compiler or checker is called a diagnostic. It belongs to the document. This example checks a script
([chapter 29](29-scripts.md)) after every change:

```rust
if ui.code_editor(ID_CODE, &mut self.code, &self.hl, CE_MARKS) & EV_ACT != 0 {
    let d: Vec<Diag> = script::check(&self.code.text()).iter()
        .map(|x| Diag::new(x.line as usize, x.col as usize, x.end_col as usize,
                           if x.error { DIAG_ERROR } else { DIAG_WARNING }, &x.msg))
        .collect();
    self.code.set_diagnostics(&d);
    ui.repass();                       // the editor drew the old ones in this pass
}
```

The editor underlines the place with a wavy line. A marker appears in the gutter, the strip left of the text. The
pointer over either shows the message as a tooltip ("Fehler: …"), the most severe first.

### Describe a diagnostic

`Diag::new(line, col, end_col, severity, msg)` marks a part of one line. `Diag::span` marks a part that runs over
several lines.

| Argument | Meaning |
|---|---|
| `line`, `col` | where it starts, counted from 1 as compilers print it. A column is a character, a tab is one. |
| `end_col` | where it ends. This column is no longer part of it. |
| `severity` | `DIAG_ERROR`, `DIAG_WARNING` or `DIAG_INFO` |
| `msg` | the message |

An end at or before the start marks one character. A column past the end of the line means the end of the line.

> **Warning:** The positions belong to the text as it is when you set them. If you check on another thread, compare
> `doc.revision()` before and after. Drop the result when it has changed.

### Show the message in a status bar

```rust
let st = ui.code_status(ID_CODE);      // st.diags: errors / warnings / infos, st.diag: at the caret
if let Some(d) = ui.code_diag(ID_CODE) { self.status = format!("{}:{}: {}", d.line, d.col, d.msg); }
```

F8 moves the caret to the next diagnostic and Shift+F8 to the previous one. After the last it starts again at the
first. Without diagnostics F8 stays the window's key for the splitters.

### Check later, not on every key

Diagnostics follow the text until you set new ones. So a check may wait for a pause in typing, and no underline
slides off its word. This holds for typing, Enter, deleting, indenting, comments, moved lines, undo and redo.

* Text before a change keeps its place, text after it shifts.
* When a part of the marked text is replaced, the diagnostic shrinks to what is left. When nothing is left, it goes
  away.
* Text typed at its edges stays outside.

These methods of the document tell where the diagnostics are now:

| Method | Result |
|---|---|
| `diagnostics()`, `diagnostic(i)` | all of them, or one, for a list of problems |
| `diagnostics_at(pos)` | those at a place |
| `next_diagnostic(pos, back)` | the next place, or the previous one |
| `diagnostic_counts()` | how many errors, warnings and infos |

### How the markers look

| Severity | Marker |
|---|---|
| error | a filled circle with a cross |
| warning | a triangle |
| info | an "i" |

The shapes differ, so they can be told apart in high contrast and by colour-blind readers. The colours are in
`CodeTheme::diag`. `code_theme()` takes the UI's critical, warning and info colours for them.

The column for the markers is there while the document has diagnostics. With `CE_MARKS` it always stays, so the text
does not move when they come and go. For screen readers the diagnostics at the caret are a `K_TEXT` record at its
line.

## Add language services

The editor can complete words, explain them and jump to definitions. This has two sides:

* **The language answers the editor.** You implement the trait [`CodeAssist`](../../lib/ui/code_assist.rs). Each method
  has a default that offers nothing, so write only the ones you need.
* **The app answers the user.** Going to a definition, renaming, formatting and breakpoints need your app. The
  editor reports them as events.

### Complete words and explain them

This gives the editor JFScript's services for `.jfs` files:

```rust
struct Jfs;
impl CodeAssist for Jfs {
    fn complete(&mut self, doc: &CodeDoc, at: TextPos, _explicit: bool) -> Option<CompList> {
        let c = script::ls::complete(&doc.text(), doc.flat(at) as u32, &script::ls::CompleteCx::default());
        let items = c.items.into_iter()
            .map(|i| CompItem { label: i.label, detail: i.detail, doc: i.doc, kind: CI_FUNCTION, insert: String::new() })
            .collect();
        Some(CompList { start: doc.unflat(c.start as usize), items })
    }
    fn hover(&mut self, doc: &CodeDoc, at: TextPos) -> Option<String> {
        script::ls::hover(&doc.text(), doc.flat(at) as u32, &script::ls::CompleteCx::default()).map(|h| h.text())
    }
}
```

| Method | When the editor calls it |
|---|---|
| `complete` | a word is typed, a trigger character is typed, or Ctrl+Space is pressed (`explicit`) |
| `hover` | the pointer rests on a word, once per word and revision |
| `signature` | the caret is inside the parentheses of a call |
| `triggers` | returns the characters that open the list. The default is `.`. |

An item of the list (`CompItem`) has these fields:

| Field | Meaning |
|---|---|
| `label` | what the list shows |
| `detail` | a short text beside it, such as a signature |
| `doc` | a description, shown under the rows for the chosen item |
| `kind` | `CI_FUNCTION`, `CI_METHOD`, `CI_VARIABLE`, `CI_KEYWORD` and others: a badge with a letter in the colour of that kind |
| `insert` | the text it inserts. Empty means the label. |

### Answer the editor's requests

Draw the editor with `code_editor_with`, which also takes the services. Then read its events:

```rust
ui.next_size(-1, -1);
ui.code_editor_with(ID_CODE, &mut self.code, &Highlighter::jfs(), Some(&mut Jfs), CE_BREAKPOINTS);
for e in ui.code_events(ID_CODE) {
    match e {
        CodeEv::Definition(p) => self.jump_to_definition(p),
        CodeEv::Rename(p) => self.ask_new_name(p),
        CodeEv::Format => {
            if let Ok(f) = script::fmt::format(&self.code.text()) {
                // one undo step
                if self.code.replace_text(&f, "Formatieren") { self.dirty = true; }
            }
        }
        CodeEv::Breakpoint(line) => self.toggle_breakpoint(line),
        _ => {} // more kinds may come
    }
}
```

| Event | What the user did |
|---|---|
| `Definition` | Ctrl+click or F12 on a word |
| `Rename` | F2 on a word |
| `Format` | Shift+Alt+F |
| `Breakpoint` | a click in the column of the breakpoints |

A rename changes many places. `apply_edits` makes them one undo step:

```rust
let edits: Vec<TextEdit> = script::ls::rename(&text, pos, "count")?.iter()
    .map(|e| TextEdit::new(doc.unflat(e.start as usize), doc.unflat(e.end as usize), &e.text)).collect();
doc.apply_edits(&edits, "Umbenennen");
```

### How the completion list behaves

It opens while a word is typed, after a character of `triggers()`, and on Ctrl+Space. It opens once per word: when
there are no items, it stays closed until the word ends. It filters while the user types. Labels that start with the
typed part stay, and those with the same case come first.

| Keys | What they do |
|---|---|
| Up / Down, PgUp / PgDn | choose |
| Enter, Tab, a click | insert the item as one undo step. It replaces the word from `CompList::start` to the end of the word at the caret. |
| Enter after a word typed in full | breaks the line only |
| Esc | closes the list |

`ui.code_popup_item(id)` and `CodeStatus::popup` tell what the list shows.

### How hover texts and signature help behave

The hover text shares the editor's tooltip with the diagnostics and stands below them. Separate its lines with `\n`.
Long ones are wrapped at 72 characters.

Signature help opens when `(` or `,` is typed, and on Ctrl+Shift+Space. It follows the caret and shows the current
parameter bold and underlined. It closes outside the call and on Esc.

The list and the signature help lie on the popup layer inside the window. They use the colours of the code theme,
also in high contrast.

### Find the popups in a script or with a screen reader

| Record | What it is |
|---|---|
| `K_LIST` with the id of the editor + 14 | the completion list |
| `K_LISTITEM` | one visible row. The chosen one is selected. |
| `K_TEXT` "label – parameter – doc" | the signature help |

A script finds a row by its label and detail: `listitem:"split – s.split(sep, n)"`.

## Breakpoints and a debugger's line

Your app owns the breakpoints. The editor draws them and reports clicks as `CodeEv::Breakpoint(line)`.

| Call | What it does |
|---|---|
| `doc.set_breakpoints(&[(line, BP_ON)])` | sets all breakpoints. Each is a line, counted from 0, and a look. |
| `doc.set_exec_line(Some(line))` | marks the line where a debugger stopped, with an arrow and the colour `CodeTheme::exec_line` |
| `ui.code_reveal(id, line)` | scrolls to a line in the editor's next pass |

| Look | Drawn as |
|---|---|
| `BP_ON` | a filled circle |
| `BP_DISABLED` | a ring |
| `BP_COND` | a bar across the circle, for a breakpoint with a condition |

Breakpoints and the debugger's line follow the edits, like diagnostics.

`code_reveal` puts the line in the middle when it was not in view, and opens the folds that hide it. It leaves the
caret and the keyboard focus alone. So a debugger can show where it stopped while its toolbar keeps the keyboard.
`apps/editortest/tests/code_reveal.uis` shows this.

## Fold parts of the code

The language says which lines can be folded away. Give the ranges to the document when the text has changed:

```rust
if self.folds_rev != Some(self.code.revision()) {
    let f: Vec<(usize, usize)> = script::ls::folding(&self.code.text()).iter()
        .map(|x| (x.line as usize - 1, x.end as usize - 1)).collect();
    self.code.set_fold_ranges(&f);
    self.folds_rev = Some(self.code.revision());
}
```

A range is the first and the last line, counted from 0. The first line stays, the ones after it fold. A new range
stays folded when it starts where a folded one did.

The user folds with a click on the chevron after the line numbers, or with Ctrl+Shift+[ and Ctrl+Shift+]. From code,
`fold_all` folds or unfolds everything.

* The caret and the steps of the find bar skip folded lines.
* A "..." box after the line unfolds it.
* An edit inside unfolds the range. So does your app when it puts the caret there with `set_selection` or undo.
* When the range around the caret is folded, the caret moves to its first line.

## Colour your own language

A `Grammar` is a list of rules and a few switches. The editor tries the rules in order at every place of a line.
Make it a `static Grammar` and pass it to `Highlighter::new(&MY_GRAMMAR)`.

| Rule | What it matches |
|---|---|
| `LineComment` | from a text to the end of the line |
| `Block` | from an opener to a closer, over several lines, nested if you want |
| `Str` | a string, with escapes and over several lines if you want |
| `Words` | identifiers from a list |
| `Number`, `Punct` | numbers and single characters |
| `Custom` | whatever a function of yours recognizes |

The switches say, for example, that an identifier before `(` is a function and a capitalised one is a type.

### Languages inside a language

| Rule | What it is for |
|---|---|
| `Rule::Interp { open, close, start }` | a string with code inside, such as `${…}` |
| `Rule::Nest { open, close, kind, inner }` | text between two delimiters that has a grammar of its own, such as an HTML tag. `close` does not count in the inner grammar's strings and comments. |
| `Rule::Element { name, tag, inner }` | an element whose content is another language, such as `<script>` |

The state at the end of a line also holds the state of the inner grammar. There is room for three levels: a page,
the template string in its script, and the code in its `${…}`.

`h.line(text, state, &mut tokens)` is the engine itself. Use it for tests or views of your own.

## What the built-in languages colour

The names `SY_...` are the kinds of token. A theme has one colour for each.

### JFScript

| Part | Details |
|---|---|
| words | keywords, `true`, `false`, `nil` |
| numbers | `1_000`, `0xFF`, `0b101`, `1.5e-3` |
| comments | `//` and `/* */` |
| strings | escapes, and `${…}` with highlighted code. Its delimiters are `SY_META`, so their braces match as a pair. |

### JavaScript

The grammar is `JAVASCRIPT`.

| Part | Details |
|---|---|
| keywords | never a member after a `.`, so `p.catch(..)` is a call |
| constants | `true`, `null`, `undefined`, `NaN` |
| strings | with escapes |
| regular expressions | `SY_STRING`, only where an expression may start. `a / b` stays a division. |
| template strings | over several lines. The code in `${…}` is highlighted, the delimiters are `SY_META`, braces inside count. |
| numbers | `1n`, `0x1F`, `1_000` |
| names | calls are functions, capitalised names are types |
| comments | `//` and `/* */` |

### CSS

The grammar is `CSS`. Nested rules work, and a minified sheet gets the same colours.

| Part | Details |
|---|---|
| selectors | `.class` is `SY_TYPE`, `#id` is `SY_CONST`, `:hover` and `::before` are `SY_META` |
| at-rules | `SY_KEYWORD` |
| properties | `SY_KEY`, in blocks over several lines |
| values | numbers with units and `%`, colours such as `#fff` (`SY_NUMBER`), functions such as `calc(` and `url(`, `!important` |

### HTML, XML and SVG

The grammar is `HTML`.

| Part | Details |
|---|---|
| tags | over several lines. Names are `SY_KEYWORD`, attributes `SY_KEY`. |
| values | `SY_STRING`, with or without quotes |
| `<!DOCTYPE>`, `<?xml?>` | `SY_META` |
| character references | `SY_ESCAPE` |
| other | comments, CDATA, a lone `<` is text |

`<script>` is highlighted as JavaScript and `<style>` as CSS. The end tag ends them whatever is still open, as in a
browser.

### WAT, the text form of WebAssembly

The grammar is `WAT`.

| Part | Details |
|---|---|
| keywords | module fields and blocks |
| instructions | `SY_FUNC`: `i32.add`, `local.get`, `call` |
| types | value types and reference types |
| names | `$names` are `SY_META` |
| other | numbers, strings, comments with `;;` and nested `(; ;)` |

## Details

### Large files

The editor lays out and highlights only the visible lines. It keeps the state in which each line starts and follows
`CodeDoc::changes_since`. After an edit it highlights again only until the old states agree. 100 000 lines scroll
and edit at the speed of a short file.

This also holds with 13 000 diagnostics, because only those of the visible lines are drawn. An underline is one
drawing command, however long it is. Without folding ranges a row is a line and nothing gets slower.

### Very long lines

Minified JSON and logs often have huge lines. The editor has no soft wrap, so they scroll sideways. Of a line of 4
KB or more only the part in view is drawn.

For such a line the editor keeps checkpoints of its columns and tokens. After an edit it works them out again only
nearby, from 4 KB before the edit to where the old tokens agree again. Typing, moving the caret, selecting,
scrolling and finding stay well under a millisecond or two per pass. That holds for 100 000 characters and for a
file that is one line of 1 MB.

Some constructs look further ahead than 4 KB, such as Markdown emphasis waiting for its closer. They are right again
when the whole line is highlighted the next time. That happens when its start state or the grammar changes.

### Testing editors

The record of a code editor is a text box, so a script can check its text. Beyond 64 KB it holds only the visible
lines. The code editor of `apps/editortest` has the id 3000:

```uis
expect #3000 text "fn main() {\n    "
click #3000
wait 1000
click #3000
```

> **Tip:** Put `wait 1000` between two clicks on the same editor. Otherwise they count as a double click.

These tests of `apps/editortest` show how it is done:

| Test | What it covers |
|---|---|
| `apps/editortest/tests/code_bench.uis` | speed with 100 000 lines |
| `apps/editortest/tests/code_longline.uis` | very long lines |
| `apps/editortest/tests/code_diag.uis` | diagnostics: hover, F8, edits, checking while typing, pictures |
| `apps/editortest/tests/code_assist.uis` | completion and signature help. `cmd 906` switches JFScript's services on for JFS. |
| `apps/editortest/tests/code_ide.uis` | folding, breakpoints and events, and the speed of 80 000 lines with 10 000 folded functions |
| `--test model` | the document models, without a window. The group `ide` is about language services. |

`editortest --test model` also compares JFScript's tokens one by one with `script::tokens`. It checks tokens and
states across lines of the four web languages, and the checkpoints of a minified page, script and style sheet.
