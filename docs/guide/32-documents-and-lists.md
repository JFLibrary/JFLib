# 32. Markdown / HTML viewer and lists with rows of different heights

This chapter is about content that is longer than the window. The document view shows Markdown or HTML: help pages,
release notes, chat output, web pages. The list with rows of different heights shows many items of your own, such as
the messages of a chat. When all rows have the same height, use `list_begin` from [chapter 5](05-widgets.md).

| You want to | Read |
|---|---|
| show a help page or release notes | [Show a document](#show-a-document) |
| know what users can do in it | [Reading with mouse and keyboard](#reading-with-mouse-and-keyboard) |
| know what a document may contain | [Which Markdown and HTML works](#which-markdown-and-html-works) |
| show pictures from the network | [Show images](#show-images) |
| let users fill in a form | [Show forms](#show-forms) |
| style an HTML page | [Style a page with CSS](#style-a-page-with-css) |
| change an HTML page from code | [Change a page from code](#change-a-page-from-code) |
| show thousands of rows of different heights | [Show a list with rows of different heights](#show-a-list-with-rows-of-different-heights) |

## Show a document

Keep an `MdViewState` for each view in your app. It holds the layout, the images, the scroll position and the
selection:

```rust
self.help = MdViewState::new();
self.help.base = String::from("app://help/");       // where relative image paths start
```

In every frame, draw the view with the text and look at what the user did:

```rust
ui.next_size(-1, -1);
let ev = ui.markdown_view(ID_HELP, &mut self.help, &self.page, 0);
if let Some(url) = ev.link {                 // a click on a link, Enter on the focused one
    if url.starts_with("#") { self.go_to(&url) } else { ui.open_url(&url); }
}
self.status = ev.hover.unwrap_or_default();   // the link under the pointer
```

You may pass the same text in every frame. The state keeps a hash of it, so it is parsed again only when it changes.

### Three ways to give the content

| Call | Content |
|---|---|
| `ui.markdown_view(id, &mut st, text, flags)` | Markdown |
| `ui.html_view(ID_NOTES, &mut self.notes, &html, MV_NO_FRAME)` | HTML, here without a frame |
| `ui.doc_view(id, &mut st, flags)` | what you put into the state before |

For `doc_view`, fill the state once with `st.set_markdown(s)`, `set_html(s)` or `set_doc(MdDoc::markdown(s))`.
[`MdDoc`](../../lib/ui/md_doc.rs) is the model of a document, blocks of formatted text. The views are in
[`md_view.rs`](../../lib/ui/md_view.rs).

The view is for reading. The user can change only the fields of a form.

### Flags

| Flag | Meaning |
|---|---|
| `MV_NO_FRAME` | no frame around the document |
| `MV_OPEN_LINKS` | the view also opens http, https and mailto links with `open_url` |
| `MV_RTL` | the document runs from right to left |
| `MV_LTR` | the document runs from left to right |

### What the view reports

Each call returns an `MdEv` with these fields:

| Field | Meaning |
|---|---|
| `link` | the target of the link the user activated |
| `hover` | the target of the link under the pointer |
| `field` | a [form field](#show-forms) that changed, or a plain button that was pressed |
| `submit` | a form that was sent |
| `click` | the [element](#find-the-element-under-a-click) of an HTML page that was clicked |

The view never opens a link by itself. With `MV_OPEN_LINKS` it does so only after the user's click or Enter. The
rules of `open_url` for addresses and the app's `url` permission apply.

### Methods of the state

| Method | What it does |
|---|---|
| `selection()`, `selected_text()`, `selected_html()` | what is selected |
| `select_all()` | selects everything |
| `scroll_to_block(i)` | shows a block |
| `scroll_to_end()` | goes to the end and stays there while the document grows |

`scroll_to_end` is made for chat output. A user who scrolls to the end of a long document gets the same.

## Reading with mouse and keyboard

| Mouse | What it does |
|---|---|
| drag | selects text. The view scrolls at its edges. |
| Shift + press | extends the selection |
| double click | selects a word |
| click on a link | activates it |

| Keys | What they do |
|---|---|
| Up / Down | scroll by a line |
| PgUp / PgDn, Shift+Space / Space | scroll by a view |
| Home / End | go to the start or the end |
| Tab / Shift+Tab | go through links and fields and scroll them into view. After the last one the focus leaves the view. |
| Enter, Esc | activate the focused link, drop it. The focused link has a frame. |
| Ctrl+A | select everything |
| Ctrl+C, Ctrl+Insert | copy as text and HTML |

Copied text has list markers. The cells of a table are separated by tabs, and an image becomes its alt text.

## Which Markdown and HTML works

### Markdown

The parser follows CommonMark and adds GitHub's tables, task lists, strikethrough and bare links.

| Part | What works |
|---|---|
| headings | with `#` (ATX) or underlined (setext) |
| paragraphs, quotes | also with lazy continuation lines |
| lists | bullets, numbers with any start, tight or loose, tasks with `[ ]` and `[x]` |
| code | spans, fenced and indented blocks |
| tables | with alignment, and `\|` inside a cell |
| emphasis | by CommonMark's rules, and `~~strike~~` |
| links | inline, by reference, automatic, and bare `https://` and `www.` addresses |
| other | images, thematic breaks, hard and soft breaks, entities, backslash escapes |
| HTML blocks | read like an HTML page |
| inline HTML | `br`, `b`, `i`, `s`, `u`, `code`, `kbd`, `a href`, `img` |

### HTML

The parser is that of the rich text editor ([chapter 28](28-text-editors.md)),
with more:

| Part | What works |
|---|---|
| from `RichDoc::from_html` | headings `h1` to `h6`, paragraphs, lists, quotes, formats, colours, links |
| rules and images | `hr`, `img` with width and height |
| code | `pre`, and `code class="language-x"` for its colours |
| tables | `th`, `thead`, alignment |
| forms | see [Show forms](#show-forms) |

It does not run JavaScript. Your app can [change the page](#change-a-page-from-code) in its place.

## Show images

By default the view reads images from names such as `app://` or `data://` (the virtual file system, VFS) and from
paths. Relative ones start at `st.base`. It reads them when they are first shown.

> **Note:** The view never loads anything from the network. It shows the alt text in a frame instead, until your app
> delivers the image.

`st.images` says who supplies the images:

| Value | VFS names and paths | `http(s)` and `data:` addresses |
|---|---|---|
| `MI_LOCAL` | the view reads them | alt text. This is the default. |
| `MI_ASK` | the view reads them | your app supplies them |
| `MI_APP` | your app supplies them | your app supplies them |

Use `MI_APP` for pages from the network: then the view reads no file at all.

### Supply images from your app

The view asks once for each address it lays out. Fetch it, and hand over the bytes when they arrive:

```rust
// once: st.images = MI_ASK (or MI_APP); in every frame:
for (addr, bytes) in self.fetched.drain(..) {        // what the app's downloads brought
    st.set_image(&addr, bytes.as_deref());           // None: failed -> the alt text stays
}
let ev = ui.html_view(ID_PAGE, &mut st, &self.html, 0);
for addr in st.image_requests() {                    // the addresses the view waits for
    self.start_download(addr);                       // (each one once)
}
```

`set_image` decodes at once, SVG through `img_svg` and the rest through `img_core`. Bytes it cannot decode count as
a failure. When bytes come outside a frame, call `set_image` and then `ui.invalidate()`.

Until the image is there, a frame of the size given in the HTML holds its place. After that the block is laid out
again, and the text you see does not move.

## Show forms

A form in HTML becomes real widgets of the library in the flow of the text. So style, high contrast, text scale,
HiDPI and a mirrored window apply to them. This also works in the HTML blocks of Markdown.

```rust
let ev = ui.html_view(ID_PAGE, &mut st, &self.html, 0);
if let Some(i) = ev.field { /* field i changed (or a plain button was pressed) */ }
if let Some(s) = ev.submit {                         // Enter in a field, a submit button
    self.navigate(&s.action, &s.method, &s.fields);
}
```

| Field of `submit` | Meaning |
|---|---|
| `s.action` | the address from the form, as written |
| `s.method` | `"get"` or `"post"` |
| `s.fields` | the pairs: `[(name, value)]` |
| `s.button` | the button that sent the form |

### Which elements work

| Element | What is supported |
|---|---|
| `<form action method>` | the form |
| `<input>` for text | text and the other text types, `password` |
| `<input>` for choices | `checkbox`, `radio` |
| `<input>` for buttons | `submit`, `image`, `reset`, `button` |
| `<input>` without a view | `hidden` |
| `<textarea>`, `<button>` | as usual |
| `<select>`, `<option>` | one choice per list |
| `<label>` | around a field, or with `for=` and its id |

JavaScript and several choices in one list are not supported. File inputs become text fields.

### Read and set the values

`doc.forms()` and `doc.fields()` hold what the page says, as `MdForm` and `MdField`: the kind (`MF_*`), name, first
value, label, options, size. What the user entered is in the state:

| Method of the state | What it does |
|---|---|
| `field_text(i)`, `field_checked(i)`, `field_selected(i)` | read a value. Each has a setter, such as `set_field_text`. |
| `form_data(form, button)` | the pairs a browser would send |
| `reset_form(form)` | back to the first values, like the reset button |

`form_data` contains named, enabled fields, checked boxes and radios, the chosen value of a list, and of the buttons
only the one that sends.

### Keys in a form

| Keys | What they do |
|---|---|
| Tab / Shift+Tab | go through links and fields in reading order. A group of radios is one stop: the checked one. |
| arrows | choose inside a group of radios |
| Space | toggles |
| Enter in a text field, check box or radio | sends the form with its first submit button. When that is disabled, nothing happens. |
| Enter / Space on a button | press it |
| Esc in a text field | returns to the view |
| PgUp / PgDn on a field | scroll the view |

Password fields show dots and never copy. A screen reader gets dots too, and the protected state.

## Style a page with CSS

The view knows a subset of CSS. It takes `<style>` elements for the media screen and all, `style=` attributes, and
linked style sheets.

### Load linked style sheets

The view reads nothing by itself, so your app fetches the text of a `<link rel="stylesheet">`:

| Call | What it does |
|---|---|
| `doc.sheet_links()` | the addresses as written, in document order, each once. Also those of links a script added. |
| `doc.set_sheet(href, Some(css))` | hands over a text. It counts where its link stands among the `<style>` elements, from the next update on. |
| `doc.set_sheet(href, None)` | takes it back |

A page without links costs nothing.

### Selectors

These selectors work in style sheets and in the [queries](#find-elements) of your code:

| Selector | Example |
|---|---|
| tag, or any | `p`, `*` |
| id, class | `#id`, `.class` |
| attribute | `[attr]`, `[attr=v]`, also with `~=`, `\|=`, `^=`, `$=`, `*=` |
| descendant, child | `a b`, `a > b` |
| list | `h1, h2` |

Pseudo-classes and sibling combinators match nothing.

Rules apply by specificity, then by their order in the source. The `style` attribute comes above them, and
`!important` above all.

### Properties of text

| Property | Notes |
|---|---|
| `color`, `background`, `background-color` | a link keeps the link colour unless a rule for it gives one |
| `font-weight`, `font-style`, `text-decoration` | as usual |
| `text-align` | as usual |
| `white-space: pre` | as usual |
| `display: none` | hides the element. So does the `hidden` attribute. |
| `font-family` | only `monospace`, shown as code |
| `font-size` | read, but not shown |

The properties of text are inherited. `doc.style_of(node)` tells what the rules give an element, as
`property:value;`, without what it inherits.

### Properties of boxes

Block elements get a box around their blocks. These are `p`, `div`, `h1`, `li`, `table`, `tr` and others.

Lists (`ul`, `ol`), `nav`, `form` and `body` get one too.

`MdDoc::boxes()` lists them as `MdBox`, and `MdBlock::boxes` names those around a block.

| Property | Notes |
|---|---|
| `margin` | at the top or bottom it replaces the gap between blocks: `p { margin: 2px 0 }` sets paragraphs close |
| `padding` | grows with the text scale, like margins |
| `border` | the width in px, pt, em, or `thin`, `medium`, `thick`. Every visible style is drawn as a solid line. |
| background | lies under the blocks of the box |

Shorthands and single sides work, for a border also `-width`, `-style` and `-color`.

On the background of a box, text without a colour of its own takes one that is readable there. Fields keep the
theme's background behind them. In high contrast the page's colours and backgrounds go away, and borders take the
colour of the text.

### What CSS does not do here

* Unknown properties, at-rules such as `@media` and `@import`, and the selectors above that match nothing are left
  out.
* There is no layout by CSS: no widths, heights, floats, flexbox, grid or positioning, no collapsing margins and no
  inline boxes.
* Left and right stay as written in a right-to-left document.
* The page's text colours stay as given, also in a dark theme.

The code is in [`rich_html.rs`](../../lib/ui/rich_html.rs), "Style sheets".

## Change a page from code

An HTML document keeps its tree of elements ([`md_dom.rs`](../../lib/ui/md_dom.rs)). You can change it as a script in a
web page does. The host for scripts is the app's own part. Markdown documents have no elements.

```rust
let d = st.doc_mut();                             // st: the view's MdViewState
if let Some(n) = d.select_first("#stand b") {     // tag, .class, #id, [attr=v], a b, a > b
    d.set_text(n, "3");
}
if let Some(list) = d.by_id("liste") {
    let li = d.create_element("li");
    let t = d.create_text("Neuer Eintrag");
    d.insert(li, None, t);
    let first = d.children(list).first().copied();
    d.insert(list, first, li);                    // before its first child (None: at the end)
}
for n in d.select("p.hinweis") { d.toggle_class(n, "neu"); }
```

The view takes the changes at its next frame. `st.update()` does it now.

An element is an `MdNode`, a handle that stays the same across changes. `raw()` and `MdNode::from_raw` turn it into
a number and back, for a script's objects. The handle of a freed node refers to nothing.

### Find elements

| Method | Result |
|---|---|
| `root()` | the document itself |
| `by_id(id)` | the element with this id, from an index |
| `select(sel)`, `select_first` | all matches of a [selector](#selectors) in document order, or the first one |
| `select_in(n, sel)` | the matches inside an element |
| `matches(n, sel)` | whether an element matches |
| `parent`, `children`, `next_sibling`, `prev_sibling` | the neighbours in the tree |
| `field_of(n)` | the form field of an element |

`MdBlock::node`, `MdField::node` and `MdForm::node` lead from a block, a field or a form to its element.

### Read an element

| Method | Result |
|---|---|
| `tag(n)` | the tag. `""` for a text. |
| `attr`, `attrs`, `has_class` | attributes and classes |
| `text_of(n)` | all its text, like `textContent` |
| `inner_html(n)` | its content as HTML |
| `alive`, `attached` | whether the node still exists, and whether it is in the document |

### Change elements

| Method | What it does |
|---|---|
| `set_text`, `set_inner_html(n, html)` | replaces the content |
| `set_attr`, `remove_attr` | attributes |
| `add_class`, `remove_class`, `toggle_class` | classes |
| `create_element`, `create_text` | makes a node that is not in the document yet |
| `insert(parent, before, n)` | puts a node into the document, or moves it |
| `remove(n)` | takes a node out and keeps it |
| `free(n)` | deletes it |

### Find the element under a click

`MdEv::click` names the element a click on the text hit:

| The click was | Element |
|---|---|
| on a character | the inline element around it, else the element of the block |
| beside the blocks | the root of the document |
| the end of a drag | none |
| Enter on a link | the element of the link |

The widget of a field keeps its own clicks and reports them as `MdEv::field` or `submit`. For any place in a block's
text, `MdDoc::element_at(block, byte)` finds the element.

### What the view keeps

After a change, the user stays where they were:

* The block at the top of the view stays there.
* The selection and the focused link move with their blocks.
* What the user typed, checked or chose stays, and so does what your app set. A field nobody touched follows the
  document.
* A focused field keeps the focus when fields come or go before it.

A new document, that is `set_html` with another text, starts afresh.

## Show a list with rows of different heights

Your app builds only the rows the list asks for. Each row lies in a box, and the list measures how high it is
([`vlist.rs`](../../lib/ui/vlist.rs)). It works like `list_begin` otherwise.

```rust
// once: self.vl = VListState::new();
ui.next_size(-1, -1);
let (first, end) = ui.vlist_begin(ID_LOG, &mut self.vl, self.msgs.len());
for i in first..end {
    ui.vlist_item_begin(i);                      // the row's box (BOX_V, the list's width)
    ui.text(TS_BODY_STRONG, &self.msgs[i].from);
    ui.text(TS_BODY | TX_WRAP, &self.msgs[i].text);
    ui.vlist_item_end();                         // measured: the rows below follow it
}
let ev = ui.vlist_end(&mut self.vl);
```

| Result of `vlist_end` | Meaning |
|---|---|
| `EV_ACT` | the selection changed |
| `EV_DOUBLE` | Enter or a double click |

### Insert and remove rows

Tell the list when rows come or go. Then the view stays where it is, and the selection stays on its row. Here older
messages arrive at the top:

```rust
self.msgs.splice(0..0, older);
self.vl.insert(0, n);
```

| Method | What it does |
|---|---|
| `insert(at, n)`, `remove(at, n)` | n rows came or went at this place |
| `invalidate(i)`, `invalidate_all()` | measure a row again, or all of them |
| `set_height(i, dip)` | gives the height of a row, so that it is not measured |

A row whose content changed is measured again the next time it is built. You need `invalidate` only to force it.

### Scroll from code

| Method | What it does |
|---|---|
| `reveal(i)` | scrolls a row fully into view, exactly once the rows on the way are measured |
| `scroll_to(i)` | shows a row at the top |
| `first_visible()` | the first visible row, and how many pixels of it are scrolled out at the top |
| `scroll_pos()`, `set_scroll_pos(px)` | the position in pixels |
| `total_height()` | the height of all rows |

### Keys, mouse and records

| Input | What it does |
|---|---|
| Up / Down, PgUp / PgDn, Home / End | move the selection and scroll it into view |
| Enter | reports `EV_DOUBLE` |
| wheel, scroll bar | scrolls smoothly, drags |

| Record | Value |
|---|---|
| `K_LIST` | the selection. The largest value is the number of rows. |
| `K_LISTITEM` | one per row, with the id `id + 1 + i` |

### How the heights are kept

Rows that were not measured yet count with `estimate`, in DIP (pixels at a display scale of 100 %). By default that
is 40 DIP at first, and then the mean of the measured rows. The first visible row is the anchor: rows above it may
change their height without moving what is shown.

The heights are in Fenwick trees, so finding a position costs O(log n). 100 000 rows scroll in about a millisecond
per frame. The document view scrolls its blocks with the same cache (`Rows`).

## Details

### How a document is laid out

| Part | Look |
|---|---|
| headings | 2 / 1.5 / 1.25 / 1 / 0.875 / 0.85 times the text. The first two levels are underlined. |
| quotes | indented, with a bar |
| lists | bullets by depth, numbers or task boxes in front |
| code | monospace, coloured by `Highlighter::for_name` with the language of the fence and `ui.code_theme()` |
| tables | columns as wide as their cells need, wrapped to fit |
| images | their size in DIP, scaled down to the column. SVGs (`lib/img_svg`) are sharp at every size. |

Text wraps at the line breaks of `text::segment`.

### Text from right to left

A paragraph takes its direction from its first strong character, a letter that has a direction. Hebrew and Arabic
run from right to left. `text_shape` shapes and orders them, with a fallback font that has the script.

Indents and markers follow the direction of the document. That is the direction of its first strong character,
unless `MV_RTL` or `MV_LTR` says otherwise. So a German page stays left to right in a mirrored window, and a Hebrew
one runs right to left in any window.

### Long documents

Only the blocks in view are laid out and drawn. The result is kept per width, dpi, text scale and fonts. Scrolling
is anchored at the first visible block, so a block that is laid out for the first time never moves what is shown. 50
000 blocks scroll in about a millisecond per frame.

### What a change of a page costs

The blocks follow the tree in `MdDoc::update()`, which the view calls every frame.

| Change | Cost |
|---|---|
| inside an element that shows one paragraph of plain text | that block alone |
| any other | all blocks again, about as much as parsing the page. Layouts of blocks that stay are kept. |

The first case also covers the formats in the text: inline elements, their attributes and classes. It does not apply
to a paragraph with links, images or fields. A change also applies the style sheets again, and so does a changed
`<style>`. Rules are indexed by the id, class or tag they need, and matching has a budget proportional to the page
and its sheets.

### Accessibility and scripts

The view is a `K_BOX`. Its label is `st.label`, by default "Dokument", and its value is the scroll position in DIP.
Inside are the visible parts:

| Record | What it is |
|---|---|
| `K_HEADING` | a heading. The value is its level. |
| `K_TEXT` | a paragraph or code |
| `K_LISTITEM` | an item. The value is its number. |
| `K_CHECKBOX` | the box of a task |
| `K_LINK`, `K_IMAGE` | a link, an image with its alt text as label |
| `K_TABLE`, `K_ROW`, `K_CELL`, `K_COLHEADER` | a table, its rows, its cells and the cells of its head |
| `K_TEXTBOX`, `K_CHECKBOX`, `K_RADIO`, `K_COMBO`, `K_BUTTON` | a form field |

A field is named by its `<label>`, `aria-label`, `title` or placeholder. The id of its widget is
`md_field_id(view_id, i)`.

A test script selects such records as `heading:"Title"` or `link:"Docs"`. Screen readers get the headings with their
level on every platform, so a user can jump from heading to heading through the visible blocks ([chapter
19](19-accessibility.md)).

### Limits

Malformed input never panics and takes linear time.

| What | Limit |
|---|---|
| input | 16 MB |
| quotes and lists inside each other | 32 |
| open elements when HTML is read | 64 |
| the element tree | 256 open elements, 2^20 nodes |

The inline parser has a budget for link targets and tags. Code spans find their end through an index, and nested
images collapse as they form. The work of a query is bounded by the size of the tree. `dom_size()` gives the nodes
and bytes of the tree, for a host that limits what others write into it.

### Tests

The app `apps/mdviewtest` shows everything of this chapter. Its scripts run with `--verify-dirty`.

| Start | Scripts |
|---|---|
| `--test unit` | the parser, limits with time measurement, the height cache, images, forms, records. The groups `dom`, `dom changes`, `dom view`, `dom cost` and `css` cover the tree and the style sheets. |
| without an option: the look | `doc_shots.uis` (light, dark, high contrast, HTML, Hebrew), `doc_rtl.uis` (mirrored window), `doc_scale.uis` (150 % text) |
| without an option: the use | `doc_links.uis`, `doc_select.uis`, `doc_keys.uis` (also 50 000 blocks), `vlist.uis` (100 000 rows) |
| `--page form` | `form_keys.uis`, `form_mouse.uis`, `form_images.uis`, `form_scale.uis` (150 %), `form_rtl.uis` |
| `--page dom` | `dom_steps.uis`, a page the app changes step by step |
| `--page css` | `css_shots.uis` (light, dark, high contrast, mirrored), `css_scale.uis` (150 %) |
