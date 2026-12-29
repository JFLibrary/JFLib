# 8. Files, settings, images

This chapter is about everything your app keeps or passes on: files, settings, pictures, PDF documents,
printed pages and its log. All of it works with the same calls on every system. The functions for files are in
the crate `plat`.

| You want to | Read |
|---|---|
| read, write, list or delete files | [Read and write files](#read-and-write-files) |
| ship files inside the program, find the app's own folders | [Use virtual paths](#use-virtual-paths) |
| limit what the app may touch | [Limit what the app may do](#limit-what-the-app-may-do) |
| keep settings and show a settings page | [Keep settings](#keep-settings) |
| open windows where they were last time | [Remember where the windows were](#remember-where-the-windows-were) |
| load and save pictures | [Load and save images](#load-and-save-images) |
| read, show or write PDF | [Work with PDF files](#work-with-pdf-files) |
| print | [Print](#print) |
| write a log | [Write a log](#write-a-log) |
| manage sources and notes of a text document | [Sources and notes in documents](#sources-and-notes-in-documents) |

## Read and write files

Reading and writing a whole file takes one call each:

```rust
if let Some(data) = plat::read_file(path) {      // the whole file as Vec<u8>
    plat::write_file(&copy, &data);              // true: written
}
```

For a file on disk `write_file` is atomic. It writes a temporary file and renames it, so a crash never leaves half a file
behind.

> **Note:** A document of another app on Android (`content://`) cannot be replaced by a rename, so it is written in place.
> Until the write ends, other apps may read a part of it. If the app crashes meanwhile, JFLib tries to
> complete the document when the app uses `content://` after its next start. For a mount of your own, its provider decides.

### The file functions

| Function | What it does |
|---|---|
| `read_file(path)` | returns the content, or `None` |
| `write_file(path, data)` | replaces the file, returns `true` when it worked |
| `file_exists(path)` | 0 missing, 1 file, 2 folder |
| `file_exists_checked(path)` | tells a missing path (`Some(0)`) from an access error (`None`). Linux also rejects special files. A mount that is no folder on disk answers `Some(0)` for both. |
| `mkdir(path)` | creates a folder and its missing parents |
| `delete(path)` | deletes a file or an empty folder for good |
| `rename(old, new)` | renames or moves |
| `dir_list(path, &mut \|name, is_dir, size\| ...)` | calls your closure for every entry of a folder |
| `trash(path)` | moves a file or folder into the trash |
| `display_name(path)` | the name to show the user. A `content://` document has a display name of its own. |
| `plat::File` | reads and writes at any position of a file |

### Delete with a way back

`plat::trash` moves the item into the recycle bin (Windows) or the freedesktop trash (Linux). When it returns
`false`, the item is still in its place. Offer `delete` then only after asking the user.

### Find folders

`plat::user_dir(plat::DIR_DOCUMENTS)` finds the user's documents where they really are. The other constants are
`DIR_DESKTOP`, `DIR_DOWNLOADS`, `DIR_PICTURES`, `DIR_MUSIC` and `DIR_VIDEOS`. On Windows these are the Known
Folders, also when they were moved to OneDrive. On Linux they are the XDG user dirs, so `~/Dokumente` on a German
system.

| Function | Folder |
|---|---|
| `config_dir()` | base folder of settings |
| `temp_dir()` | temporary files |
| `log_dir()` | base folder of logs |
| `cwd()` | the current folder |

On Android the app's folders are real files of its internal storage and survive restarts. See
[VFS.md](../VFS.md), "Android".

### Command line, environment and time

| Function | Returns |
|---|---|
| `args()` | all arguments of the command line |
| `arg_value("--open")` | the argument after `--open` |
| `env(name)` | an environment variable |
| `time_us()` | a clock in microseconds |
| `date()` | date and time |

### Lock a file against other processes

When several processes change the same file, take a lock first. `FileLock::acquire` does not wait:

```rust
let Some(lock) = plat::FileLock::acquire(&lock_path) else {
    return;                     // another process holds it, or an error
};
// read, compare and write the real file here
drop(lock);
```

The lock is a file of its own beside the real one. Keep the guard until the whole transaction is done.

> **Warning:** Leave the lock file on disk. If you delete it, another process can lock a different file under the
> same name.

## Use virtual paths

Every file function also takes a path of the form `scheme://path`. That way you need no code to find folders:

```rust
let logo = plat::read_file("app://images/logo.png");
let ini = base::Ini::load("config://settings.ini");
plat::write_file("documents://MeinWerkzeug/Bericht.txt", text.as_bytes());
if !plat::trash("documents://MeinWerkzeug/alt.txt") { /* still there: ask before delete */ }
```

| Scheme | What it holds |
|---|---|
| `app://` | the files of `apps/NAME/assets`, built into the program |
| `config://`, `data://`, `cache://`, `logs://` | the app's own folders |
| `mem://` | files in memory |
| `desktop://`, `documents://`, `downloads://` | folders of the user |
| `pictures://`, `music://`, `videos://` | more folders of the user |

With a permission manifest, the user's folders open only as far as its rules allow. You can also mount folders,
overlays, sub-folders and ZIP archives under a scheme of your own. [VFS.md](../VFS.md) has the details.

## Limit what the app may do

A file `apps/NAME/PERMISSIONS` lists what the app may touch. Without this file everything is allowed. With it,
everything that is not listed is refused. Only the app's own folders always stay open.

```text
fs.write $CONFIG/MeinWerkzeug/**
fs.write $DOCUMENTS/MeinWerkzeug/**
fs.user
url https
net.connect api.example.com:443
ask fs.read $PICTURES/** "Bilder einfügen"   # asked at the first access
agent.confirm document.save                  # an agent needs the user's OK
```

The rules cover files below patterns, the user's own files, programs, URL schemes, plugins, printing, the secret
store, network hosts and ports. The build checks the file, `ui::main!` installs it, and `plat` enforces it.
A refused path behaves like a missing one, and stderr shows `PERMDENY ...`. [PERMISSIONS.md](../PERMISSIONS.md)
has the syntax and the limits.

### Ask the user at the first access

Put `ask` in front of a rule. The library then shows a dialog at the first access, with the answers "Einmal
erlauben", "Immer erlauben", "Ablehnen" and "Nie erlauben". One answer covers the whole line.

On the UI thread the access is refused while the question is open. When the user has answered, the app gets the
command `UIC_PERMISSION`. Argument 1 means allowed, so try again:

```rust
fn command(&mut self, ui: &mut Ui, id: u32, arg: u32) -> bool {
    if id == UIC_PERMISSION && arg == 1 && self.pending_import {
        self.import(ui); // the user allowed it: the same access again
        return true;
    }
    false // not handled: a close request (UIC_CLOSE) closes the window
}
```

A worker thread waits for the answer instead. After 60 s without one the access is refused. Runs without a window
never ask; a test script answers with `perm answer ...`.

> **Tip:** Put `ui.permissions_page(ui.id("perms"))` into your settings. It lists the answers, each with a
> reset.

### Plugins and agents

Native plugins bring their own `<name>.permissions`. What `plat` does for a plugin needs the plugin's rights and
the app's (`plat::policy::on_behalf`).

An agent that controls the app can be limited too:

| In the manifest | In the code | The agent gets back |
|---|---|---|
| `agent.confirm` | `ActionSpec::confirm()` | `confirmation_required`, while the user has not answered |
| `agent.deny` | `local_only()` | `forbidden` |

### Let the operating system enforce it

A line `sandbox` in the manifest makes the operating system enforce the rules too. This protects against a bug or
native code that bypasses `plat`. It starts before the app's own code. With `sandbox strict` the app does not even
start when the system cannot enforce the rules. Apps without the line are unchanged.

| System | How |
|---|---|
| Linux | Landlock and seccomp |
| Windows | process mitigation policies |

Two limits to know:

* An app with `sandbox` but without a `process` rule cannot `spawn_self`.
* Files the user picks at run time need a Flatpak's documents portal, or an `fs.*` rule on the folder.

[PERMISSIONS.md](../PERMISSIONS.md), "OS sandbox", lists what each platform enforces.

## Keep settings

There are two ways. `base::Ini` reads and writes single values. `base::settings` adds types, limits, a format
version and a finished settings page.

> **Warning:** Passwords, tokens and keys never go into settings files. `plat::secret` keeps them in the system's
> store, see [chapter 20](20-secrets.md).

### Read and write single values

`base::Ini` handles files with `[section]` and `key=value` lines. Comments and unknown lines stay in the file.

```rust
let path = format!("{}/MeinWerkzeug/settings.ini", plat::config_dir().unwrap_or_default());
let mut ini = base::Ini::load(&path);       // a missing file is empty
let size = ini.get_int("view", "size", 10);
ini.set_int("view", "size", size + 1);
ini.save(&path);                            // atomic, creates the folder
```

Save settings in `App::command(UIC_EXIT)`, which is sent only after a real window ran. Never save them in test
runs.

### Declare typed settings

Declare each key once with its type, default, limits and label. A `Schema` lists the keys and has a format
version:

```rust
use base::{Key, Schema, Settings};
const DARK: Key<bool> = Key::bool("view.dark", false).label("Dunkles Design");
const ZOOM: Key<i64> = Key::int("view.zoom", 100, 10, 800).label("Zoom (%)").step(10);
const UNIT: Key<usize> = Key::choice("view.unit", 0, &[("px", "Pixel"), ("cm", "Zentimeter")]).label("Einheit");
const NAME: Key<String> = Key::text("user.name", "", 64).label("Name").help("Steht in neuen Dokumenten.");
const LAST: Key<String> = Key::text("state.last", "", 260).hidden();   // not on the page
static SCHEMA: Schema = Schema::new(2, &[DARK.d, ZOOM.d, UNIT.d, NAME.d, LAST.d])
    .sections(&[("view", "Ansicht"), ("user", "Benutzer")])
    .migrate(migrate);
```

Then open the file, use the values and show the page:

```rust
let mut s = Settings::open("config://settings.ini", &SCHEMA);   // in App::init
let zoom: i64 = s.get(&ZOOM);                                    // typed
s.set(&ZOOM, 120);                                               // clamped; true = changed
ui.settings_page(ui::wid("settings"), &mut s);                   // the whole page
s.save();                                                        // in UIC_EXIT
```

`settings_page` shows a card per section. Every key gets a control that fits its type and a reset button. Labels
go through `i18n::t`.

| Type | Made with | On the page | In the file |
|---|---|---|---|
| `Key<bool>` | `Key::bool` | switch | the value |
| `Key<i64>` | `Key::int` | number box | the value |
| `Key<f64>` | `Key::num`, with decimals | number box | the value |
| `Key<String>` | `Key::text`, at most N bytes | text box | the text |
| `Key<usize>` | `Key::choice` | combo box | the word of the choice |
| `Key<u32>` | `Key::color`, 0xRRGGBB | colour button | `#RRGGBB` |

`.restart()` marks a key that takes effect after a restart. `s.revision()` counts the changes. `s.ini_mut()` holds
free-form data, a list of recent files for example.

### Change the format later

Raise the version in `Schema::new` when you rename a key or change its meaning. An older file then runs your
`migrate` once:

```rust
fn migrate(from: u32, ini: &mut base::Ini) {
    if from < 2 {
        base::settings::rename(ini, "view.size", "view.zoom");   // version 1 called it so
    }
}
```

### What ends up in the file

* The file keeps only what differs from the default. Comments and unknown lines survive.
* A reset, or setting the default, removes every line of the key.
* A value that does not fit its type reads as the default, with a WARN in the log. Numbers are clamped, texts are
  cut.
* A restart reads back what was set. That is why line breaks in a text become blanks, and blanks around it go.
* A value too long for a line of the file (64 KiB) is not set.

## Remember where the windows were

Put `AF_SAVE_STATE` into the app flags. The next start then opens the windows where they were.

| Window | What is kept in `config://windows.ini` |
|---|---|
| main window | position, normal size, maximized or not |
| tool windows (palettes, `WF_TOOL`) | open or closed, placement |

Give tool windows stable ids, for example `ui::wid("palette.layers")`. For several layouts, or in tests, do the
same with any `Ini`: `ui.state_save(&mut ini)` and `ui.state_load(&ini)`.

Some cases have rules of their own:

* A position off every monitor is centred.
* The option `--size` wins over the saved size.
* Wayland places windows itself.
* `jfgui_STATE=FILE` uses another file, `jfgui_STATE=0` none. Test runs never touch it.

## Load and save images

Pictures are in `img_core::io`. `load_ex` reads any registered format and returns a surface in `FMT_PARGB`, that
is with premultiplied alpha:

```rust
match img_core::io::load_ex(path, None, None) {   // any registered format -> FMT_PARGB
    Ok(sf) => {
        self.photo = Some(Rc::new(sf));
        self.photo_ver += 1;
    }
    Err(e) => self.error = Some(format!("Die Datei konnte nicht geöffnet werden ({}).", e)),
}
```

`save_opt` chooses the format by the file name. `opt_init` fills in the defaults of paint.net:

```rust
let mut opt = img_core::io::opt_init(img_core::io::format_from_path(path)); // paint.net's defaults
opt.quality = 90;
if img_core::io::save_opt(path, sf, Some(&opt)) != 0 { /* ERR_* */ }
```

Errors are the `ERR_*` codes of `img_core`.

### Which formats are available

The runtime connects the file functions and registers the common formats at start-up. For all others call
`img_all::use_all_codecs()` once in `App::init`.

| Available | Formats |
|---|---|
| always | PNG, JPEG, BMP, GIF, SVG |
| after `use_all_codecs()` | TIFF, TGA, WebP, AVIF, HEIC, JPEG XL, JPEG XR, JPEG 2000, JBIG2, DDS, PDN, PSD |

SVG means `.svg` and `.svgz`. They are drawn at their intrinsic size, see
[chapter 31](31-images.md).

### The image functions

| Function | What it does |
|---|---|
| `load(path)`, `decode(data)` | read a picture from a file or from memory |
| `save(path, &sf)` | saves, format by the extension |
| `save_ex(path, &sf, quality)` | the same with a quality: PNG, JPEG, BMP, GIF |
| `load_ex`, `decode_ex(data, Some(&dec), Some(&mut meta))` | read with options and metadata |
| `encode(&sf, Some(&opt))`, `save_opt` | write with options, to memory or to a file |
| `detect(data, hint)` | recognizes the format |
| `probe(data, Some(&mut meta))` | reads only the header |
| `format_info(fmt)`, `format_from_path(path)` | describe a format, find it by the file name |
| `register_dyn(...)` | adds a format at run time, for plugins |

### Options and metadata

| Type | What it carries |
|---|---|
| `ImgDec` | how to read: straight alpha (`IMGD_STRAIGHT`), the frame or page, a pixel budget, which metadata blobs to keep |
| `ImgMeta` | what the file says: size, format details, frames, ICC, EXIF, XMP |
| `ImgOpt` | how to write: quality, effort, flags (`IOF_*`), bit depth, chroma, DDS and TIFF choices, metadata to embed |

Each codec's options are in its section of API.md. `img_jxl`, for example, has effort, progressive and photon
noise.

| Module | Purpose |
|---|---|
| `img_core::meta` | `convert` and `surf_convert` between `FMT_PARGB` and `FMT_ARGB`, `all_opaque` |
| `img_core::exif` | EXIF data |
| `img_core::icc`, `icc_xform` | colour management, see `legacy/ASMLIB/docs/modules/COLOR_MANAGEMENT.md` |

## Work with PDF files

The crate `pdf` writes, reads and draws PDF files.

### Write a PDF

`pdf::Document` writes a file. You draw its pages on a canvas. It embeds subsets of the fonts, images, links and
bookmarks.

### Read a PDF

`pdf::read::Document::open(bytes)` reads any PDF. For an encrypted one use
`open_with(bytes, &Options { password, .. })`. A damaged file is rebuilt from its objects. A hostile one gives an
error, never a panic.

| Function | What you get |
|---|---|
| `page_count` | the number of pages |
| `page(i).size()` | the size of a page |
| `text(i)` | the text of a page in reading order |
| `page_text(i)` | every glyph with its position, for search and selection |
| `info`, `outlines`, `links` | document data, bookmarks, links |
| `fields` | the values of the form |
| `attachments` | embedded files, such as the XML of a ZUGFeRD invoice |

### Show a page

`render(i, &RenderOptions { .. })` draws a page into a `gfx::Surface`. `page_pixels(i, dpi)` tells its size in
pixels.

| Field of `RenderOptions` | Meaning |
|---|---|
| `dpi` | the resolution |
| `region` | only a part of the page. A viewer asks for the tiles it shows. |
| `background` | the colour under the page |
| `annotations` | also draw form fields, stamps and comments |
| `fonts` | a `FontSource` for fonts the document does not embed. The default is `SystemFonts`: the installed fonts through `text::fontdb`. |

It draws every colour space, embedded and system fonts, images, shadings, patterns and transparency, in the way
Poppler's `pdftoppm` does.

## Print

`plat::print(&mut job)` prints one image on one page and shows the system's print dialog. The `PrintJob` holds the
pixels and the layout:

| Field | Values |
|---|---|
| `title` | the name of the document |
| `paper` | `PAPER_*` |
| `flags` | `PJF_LANDSCAPE`, `PJF_CENTER` |
| `scale` | `PJS_FIT`, `PJS_DPI`, `PJS_PERCENT` |
| `margin` | in 1/100 mm |

### Print several pages

A web page or a report is a `plat::PrintDoc`. `begin` opens the dialog. It returns an error when nothing is to be
printed:

```rust
let mut job = plat::PrintJob::new(None, "Seite");  // title, paper, PJF_*, margin, scale
job.margin = 1000;                                 // 10 mm (1/100 mm)
let mut d = match plat::PrintDoc::begin(&job, n) { // the dialog: printer, paper, copies, pages 1..=n
    Ok(d) => d,
    Err(_) => return,                              // ERR_CANCEL, ERR_UNSUPPORTED, ERR_IO
};
let page = d.page();                               // the chosen paper in pt (72 per inch), edges
```

Then add the pages the user chose, and end the job:

```rust
if d.pdf_native() && have_pdf {
    d.add_pdf(&pdf_bytes);                         // Linux: the app's own PDF as it is
} else {
    for k in 1..=n {
        if d.wants(k) {                            // the range the dialog chose
            d.add_image(&render_page(k, &page));   // a PrintSrc, laid out as layout() places it
        }
    }
}
let r = d.end();                                   // 0: on its way to the printer
```

* Draw each page for the size in `page()`, at the printer's resolution or a fixed one.
* For 300 dpi set `job.dpi_x = 300.0` with `PJS_DPI` and make the image `page.w / 72 * 300` pixels wide.
* `PJS_FIT` scales each image into the printable area.
* `d.abort()` drops the job. `end()` without a page returns `ERR_DIMS`.

### Differences between the platforms

| System | How several pages are printed |
|---|---|
| Windows | `PrintDlgExW` and GDI, one page after the other into the spooler. The dialog offers a page range of `1..=n` when `n > 0`. |
| Linux | the portal's dialog, then its `Print` gets one PDF: all pages, or the app's own PDF (`pdf_native()`) |
| Android | the pages, or the app's own PDF, go to the system's `PrintManager` as a PDF at `end()` |
| macOS, iOS, browser | not yet: `begin` returns `ERR_UNSUPPORTED`, outside the test variant |

Ask before you offer it: `plat::capabilities().supports(plat::CAP_PRINT_PAGES)`. `CAP_PRINT` stands for
`plat::print`, one page. macOS has that, iOS and the browser do not.

On Android there is no dialog before the pages. It comes after `end` returned, so 0 means that the dialog has the
job. There the user chooses a printer or "Save as PDF", paper, copies and pages, and sees a preview.
`plat::print` does the same with one page.

### Print in tests

Tests never see a dialog or paper. Without the variable `jfgui_PRINT_TO`, a run without a window answers
`ERR_UNSUPPORTED`. See `apps/plattest/tests/printdoc.uis`.

| Variable | Meaning |
|---|---|
| `jfgui_PRINT_TO=FILE` | prints into this file: on Windows through a printer, elsewhere as the PDF of the pages |
| `jfgui_PRINT_PRINTER` | Windows: the printer for it. The default is "Microsoft Print to PDF". |

## Write a log

```rust
plat::log!(plat::LOG_INFO, "net", "{} bytes from {}", n, host);
plat::log_warn("net", "no answer");
```

The macro `plat::log!` formats its text only when a sink wants the level. The short forms `log_error`, `log_warn`,
`log_info` and `log_debug` take a target and a finished message.

### Where the lines go

| Sink | Level | Details |
|---|---|---|
| ring in memory | up to DEBUG | the newest 64 KiB |
| stderr | WARN and above | |
| file `logs://APP.log` | INFO and above | only with `AF_LOG_FILE` in the app flags. At 1 MiB it moves to `.1`. Three older files are kept. |

`logs://` is the app's log folder:

| System | Folder |
|---|---|
| Windows | `%LOCALAPPDATA%/APP/Logs` |
| Linux | `$XDG_STATE_HOME/APP`, usually `~/.local/state/APP` |

### Change level and file from outside

| Variable | Values |
|---|---|
| `jfgui_LOG` | `error`, `warn`, `info`, `debug` or `trace`: the level |
| `jfgui_LOG_FILE` | a path, `1` for the default file or `0` for none |

### What else is in the log

`ui.warn` lines are in it too. The runtime logs start, exit, sleep, the end of the session and changed settings.
For a report of your own, `plat::log_recent(max)` returns the newest lines.

`log_file` refuses a file of a mount without streams or OS files, because its lines would arrive only when the log
stops.

### After a crash

A crash or panic prints the last lines of the ring and marks the log file, before the app's own crash hook runs.
This happens without allocating or waiting:

* A non-blocking stderr that takes nothing for half a second is given up.
* The crash line goes to an OS file only, not to a mount's stream, and it does not rotate the file.

## Sources and notes in documents

These parts are for apps that edit text documents.

### Keep a bibliography

| Type | Task |
|---|---|
| `doc_core::SourceLibrary` | holds a bibliography of its own and its ID watermark, so that no ID is given out twice |
| `SourceLibraryEditor` | adds atomic edits and a bounded undo and redo |
| `doc_io::LibraryStore` | reads and writes the file: a strict native XML codec, bounded reads, checks for locks and conflicts, an atomic sequence of backup and write |

`prepare_recovery` captures the main file and its backup, so that the user can look at them first. The returned
token restores only if both files are still unchanged. Paths of profiles, confirmation dialogs and the choice of a
library for a document belong in your app.

### Footnotes and endnotes

`doc_core::Note` holds the paragraphs of a note. An `Inline::NoteReference` anchors it exactly once in the main
body. Change notes through these edits, so that each is one atomic step in the history:

| Edit | Effect |
|---|---|
| `Edit::InsertNote` | adds a note |
| `SetNoteKind` | changes the kind: footnote or endnote |
| `RemoveNote` | removes the note |

Paragraph edits, search, citations and sources also accept the IDs of paragraphs inside a note.

`note_number` works out the decimal number from the order of the anchors, separately for each kind. Never store
that number as the note's identity.

* `doc_io` handles the bounded note parts of a DOCX file and their package relationships.
* `doc_layout` reserves room for footnotes at the bottom of the page, continues long notes and appends endnotes.
* Draw each item of `Page.separators` together with the page's lines.
* Note bodies have normal paragraph IDs in hit tests. So the app can jump from the preview to their editor.
