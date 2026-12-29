# 40. PDF, tables, drawings and other files

JFLib works with common document formats: PDF, Excel, CSV, DXF, Visio, JSON and XML. The crates for them come with
`jflib` like the rest. They need no window and no GPU to read and write. They also limit what a crafted file can cost in
time and memory.

## Write your first PDF

```rust
use jflib::{pdf, plat};

let mut doc = pdf::Document::new();
let page = doc.add_page(pdf::A4.0, pdf::A4.1); // points, 1/72 inch
let font = doc.add_font(font_bytes, 0)?;       // a .ttf, .otf or a collection's face
doc.canvas(page, pdf::Origin::TopLeft).text(font, 12.0, 50.0, 60.0, "Hello");
let bytes = doc.write()?;
if !plat::write_file("documents://hello.pdf", &bytes) {
    // not saved: no permission or no space, say
}
```

1. `add_page` adds a page in A4. Sizes in a PDF are points, 1/72 of an inch.
2. `add_font` embeds a font. The number picks a face when the file is a collection of several.
3. `text` writes "Hello" in size 12, with its baseline starting 50 points from the left and 60 from the top.
4. `write` returns the finished file as bytes, and `write_file` saves it in the user's documents. It returns `false` when that failed.

An app with a `PERMISSIONS` file needs the line `fs.write $DOCUMENTS/**` in it for the last step.

> **Note:** On Android and in the browser `documents://` is a private folder of the app. To give the user the file there, save
> it through the file dialog ([chapter 7](07-dialogs-and-windows.md)).

## Find the right crate

| You want to | Crate | README |
|---|---|---|
| write a PDF, read, show or change one | `jflib::pdf` | [pdf](../../lib/pdf/README.md) |
| read or write Excel workbooks and CSV files | `jflib::sheet_io` | [sheet_io](../../lib/sheet_io/README.md) |
| read DXF drawings | `jflib::dxf` | [dxf](../../lib/dxf/README.md) |
| model a diagram of the Visio kind | `jflib::diagram_core` | [diagram_core](../../lib/diagram_core/README.md) |
| read or write Visio files | `diagram_io` | [diagram_io](../../lib/diagram_io/README.md) |
| draw a diagram | `diagram_view` | [diagram_view](../../lib/diagram_view/README.md) |
| handle JSON, XML or old text encodings | `jflib::formats` | [formats](../../lib/formats/README.md) |

Each README has examples and lists what is supported.

## What each crate can do

| Crate | Details |
|---|---|
| `pdf` | Vector PDFs page by page, with `Document` and `Canvas`. It also fills in forms, and changes and encrypts existing files. |
| `sheet_io` | Files go in and out as typed tables. Formulas are not evaluated. |
| `dxf` | DXF in ASCII, R12 to 2018. `render2d::dxf` puts a drawing into a scene. |
| `diagram_core` | the model of a diagram, with its formulas |
| `diagram_io` | the VSDX family, in and out |
| `formats` | JSON, typed JSON records, a bounded part of XML, and the text encodings of the web and of old files |
