# 31. SVG images and the image viewer

SVG files hold drawings as shapes, so they stay sharp at every size. JFLib reads them and shows them as pictures or
icons. The image viewer shows a photo or an SVG in a view that the user can zoom and move.

| You want to | Read |
|---|---|
| show an SVG in the UI | [Show an SVG](#show-an-svg) |
| get an SVG as a bitmap, or draw it yourself | [Turn an SVG into a bitmap](#turn-an-svg-into-a-bitmap), [Draw it yourself](#draw-it-yourself) |
| know which SVG features work | [What an SVG may contain](#what-an-svg-may-contain) |
| let the user zoom and move an image | [The image viewer](#show-an-image-the-user-can-zoom) |

[`lib/img_svg`](../../lib/img_svg/lib.rs) reads a practical part of SVG 1.1 and SVG Tiny. It draws through the path
rasterizer of `gfx` and needs no libc.

## Show an SVG

Read and parse the file once. The result is an `Svg` that never changes, and you can draw it as often as you like:

```rust
// once: parse (UTF-8 XML; gzip data of .svgz is inflated); Err(img_core::ERR_*)
let Some(data) = plat::read_file("app://art/logo.svg") else { return };
let Ok(doc) = ui::Svg::parse(&data) else { return };
let doc = Rc::new(doc);
let (w, h) = doc.size();                     // intrinsic px: width / height, else the viewBox
```

Then show it in every frame:

```rust
ui.svg(ID_LOGO, &doc, 64, 0);                // 64 DIP wide, the height from the aspect ratio
```

The picture is drawn when the window is rendered, at the size it has on the screen. `currentColor` in the file is the
text colour of the theme, so icons follow light and dark. Screen readers get a `K_IMAGE` record with the `<title>` of the
file.

## Turn an SVG into a bitmap

This makes a bitmap of any size, also outside the UI:

```rust
let sf = doc.rasterize(256, 256, &mut img_svg::Opts::default())?;
```

`Opts::default()` has no font engine, so text is missing in the bitmap.

The runtime also registers SVG as the image format `IMGF_SVG`. So `img_core::io::load`, `load_ex` and `decode_ex` return
`.svg` and `.svgz` files as bitmaps in their intrinsic size, the size the file itself names.

## Draw it yourself

In the `Draw` of a canvas you have two ways:

```rust
doc.render_rect(g.sf, x, y, w, h, Some(g.dc.clip), &mut opts);   // into a rectangle
doc.render(sf, &matrix, clip, &mut opts);                        // through a matrix
```

| Method | Draws |
|---|---|
| `render_rect` | fits the viewBox into the rectangle, as the file's preserveAspectRatio says |
| `render` | draws the intrinsic size through any matrix, zoomed or rotated |

`Opts { color, text }` has two fields:

| Field | Meaning |
|---|---|
| `color` | the colour of `currentColor` |
| `text` | the font engine for `<text>`. Without one, text is skipped. |

To draw text with the fonts of the UI, pass `ui::SvgText { text: g.text, fonts: &fonts }`. Get the fonts with
`ui.svg_fonts()` while the frame is built, and keep them in the `Draw` object. An SVG can name these fonts:

| Font in the file | Drawn with |
|---|---|
| a family registered with `ui.font_register` | this family |
| `monospace` | the font of `ui.mono_font_set` |
| everything else | the fonts of the style |

Italic text is slanted.

## What an SVG may contain

| Area | Supported |
|---|---|
| Structure | `svg` (also nested), `g`, `defs`, `use` with `symbol`, `a`, `switch` (its first child), transforms |
| Shapes | `path` with every command and arcs, `rect` with rx and ry, `circle`, `ellipse`, `line`, `polyline`, `polygon` |
| Colours | hex, `rgb()`, `hsl()`, the 148 names, `currentColor`, opacities |
| Fill and stroke | fill-rule, width, caps, joins, miter limit, dashes |
| Gradients | linear and radial, with stops, units, transform, spread, focal point and inheritance through `href` |
| Groups and clipping | `opacity` of groups (as layers), `clipPath` |
| Visibility | `display`, `visibility` |
| Lengths | px, pt, pc, mm, cm, in, em, ex, % |
| CSS | `<style>` sheets, the `style` attribute, presentation attributes, `inherit` |
| Selectors | type, class, id and attribute, with descendant and child combinators |
| Text | `text` and `tspan`, one line per chunk: x, y, dx, dy, text-anchor, font size, weight, style and family |
| Images | `image` with `data:` URIs of the registered raster formats |

These parts are not supported. The file is drawn without them:

* `pattern`, its fallback colour is used
* `mask`, `marker`, `filter`
* text on paths and positions for single glyphs
* external files
* CSS pseudo-classes and `@media`
* animation and scripts

### Broken and very large files

A malformed file never causes a panic. The reader forgives unclosed tags and unquoted attributes. A broken path is drawn
up to the error, and `svg.truncated()` tells you about it.

| Limit | Value |
|---|---|
| Size of a file, also after inflating | 32 MB |
| Elements | 250 000 |
| Depth | 256 levels |
| Entity references | expand once, so they cannot grow exponentially |
| `use` cycles | are cut |
| CSS | a step budget for selectors, and 128 MB of declarations that the cascade copies. Beyond it: `ERR_LIMIT`. |

Each render has limits too:

| Limit per render | Value |
|---|---|
| Element visits | 1 000 000 |
| Nesting | 64 levels |
| Work: pixels painted, layers and masks, path points | 64 per pixel drawn, at least 2^26 |

## Show an image the user can zoom

`ui.image_view` shows a bitmap or an SVG that the user can zoom and scroll. Your app keeps an `ImageViewState`:

```rust
// state: self.view = ImageViewState::default();      (fit mode at first)
let ev = ui.image_view(ID_VIEW, &mut self.view, ViewImage::Bitmap(&self.photo, self.photo_ver), 0);
// or ViewImage::Svg(&self.doc): drawn again at every zoom, only the visible part
if ev & EV_ACT != 0 {
    self.status = format!("{} %", self.view.zoom_pct());   // zoom or position changed
}
if ui.button(ID_FIT, "Einpassen") & EV_ACT != 0 { self.view.set_fit(); }
if ui.button(ID_ONE, "100 %") & EV_ACT != 0 { self.view.set_actual(); }
```

### Read and change the view

| Field or method | Meaning |
|---|---|
| `zoom` | 1.0 is 100 %: one pixel of a bitmap on one pixel of the screen, an SVG at its intrinsic size in DIP |
| `cx`, `cy` | the point of the image in the middle of the view |
| `fit` | the zoom follows the size of the view |
| `zoom_to([x, y, w, h])` | shows this rectangle of the image |
| `zoom_by(f)` | multiplies the zoom |
| `label` | the name for screen readers. The default is the title of the SVG, or "Bild". |

The value of the screen reader's record is the zoom in percent. Another image, that is another `Rc`, starts in fit mode
again.

### What the user can do

| Action | Effect |
|---|---|
| Wheel | zooms at the mouse pointer. The point of the image under it stays. |
| Shift + wheel | scrolls sideways |
| Drag with the left or middle button | moves the image |
| Ctrl + drag | zooms into a rectangle |
| Double click | switches between 100 % and fit |
| Scroll bars at the edges | move the view |

| Key | Effect |
|---|---|
| Arrows, PgUp, PgDn, Home, End | move the image |
| +, - | zoom in steps, from 1 % to 6400 % |
| Ctrl+0 | fits the image into the view |
| Ctrl+1 | shows 100 % |

### Flags

| Flag | Effect |
|---|---|
| `IV_WHEEL_SCROLL` | the wheel scrolls, Ctrl + wheel zooms. For views inside pages that scroll. |
| `IV_SMOOTH` | never shows single pixels |
| `IV_NO_GRID` | no pixel grid |
| `IV_NO_BARS` | no scroll bars |
| `IV_NO_CHECKER` | no checkerboard behind transparent parts |
| `IV_TEXT_COLOR` | `currentColor` of an SVG follows the theme |

### How bitmaps are drawn

| Zoom | Method |
|---|---|
| below 50 % | mip levels, which are smaller copies made with a 2 x 2 box |
| up to 400 % | bilinear |
| above 400 % | nearest neighbour, so that you see the pixels |
| from 800 % | with a pixel grid |

Transparent parts lie over a checkerboard, in high contrast over a plain background.

## Tests

The test app is `apps/svgtest`:

| Test | Checks |
|---|---|
| `--test unit` | 321 checks: parser, path data, transforms, gradients, clipping, CSS, the codec and malformed files. Text layout uses a font engine of boxes. |
| `gallery.uis` | every file in `apps/svgtest/fixtures`, in light, dark, high contrast and at 200 % |
| `viewer.uis`, `viewer_modes.uis` | zooming and moving by script |

The scripts of the gallery and the viewer run with `--verify-dirty`.
