# 24. Multi-colour vector symbols

`ui::Symbol` draws small pictures with several colours, sharp at every size. Examples are device symbols, diagram nodes
and the tiles of a palette. The colours follow light, dark and high contrast by themselves. For icons in one colour
use `ui::paint_svg_icon`.

## Draw a symbol

```rust
// once: parse the art (tools/vsym.py writes it from SVG files)
let sym = Symbol::parse(art, [64.0, 48.0]);
// per frame: the theme's palette for the symbol's category colour (0xRRGGBB, light value)
let pal = SymPalette::from_theme(ui, 0x4F7396);
// at render time (a canvas Draw): the raster from the cache, blitted ...
self.cache.borrow_mut().draw(g, id, &sym, x, y, 64, &pal, 255);  // 64 px wide, opaque
// ... or the vectors at any scale and fractional position (a zoomed diagram)
sym.paint(g, x as f32, y as f32, 2.0, &pal);                     // 2 px per grid unit
```

`self.cache` is a `SymbolCache`. It keeps up to 256 ready pictures, one per id, width and palette. A symbol wider than
256 px is drawn from its vectors. Keep the cache in a `RefCell` next to the parsed symbols, because a `Draw` gets only
`&self`. The code is in [`lib/ui/symbol.rs`](../../lib/ui/symbol.rs).

## Colours are roles

A symbol names no colours, only roles. `SymPalette` says which colour a role has, so a theme swaps the palette only.

| Role | Name | Used for |
|---|---|---|
| 0 | `SYM_INK` | outlines |
| 1 | `SYM_BODY` | the body |
| 2 | `SYM_SHADE` | parts of the body in the shade |
| 3 | `SYM_SCREEN` | screens |
| 4 | `SYM_TINT` | the colour of the category |
| 5 | `SYM_PORT` | ports and dark parts |
| 6 | `SYM_OK` | status LED: all is well |
| 7 | `SYM_WARN` | status LED: warning |
| 8 | `SYM_CRIT` | status LED: critical |
| 9 | `SYM_HI` | highlights |

### Show the state of a device

Change the colour of a role: `pal.c[SYM_OK as usize] = ...`. For a device without power, `let pal = pal.powered_off();`
gives you a palette with the LEDs and screens off. Draw it at opacity 115, which is 45 %.

## Draw your own symbols in SVG

Put the SVG files into `apps/NAME/icons/` and convert them:

```sh
python tools/vsym.py apps/NAME
```

The tool reads `apps/NAME/icons/*.svg` and writes
`apps/NAME/src/workspace/icons/symbols_data.rs`. That file holds
`SYMBOLS: &[(&str, &str)]`, a list of names and art.

| Rule for the SVG | Details |
|---|---|
| Grid | viewBox `0 0 64 48`, with a margin of 2 units |
| Elements | `path`, `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon` and `g`, with any `transform`. `title`, `desc`, `metadata` and `style` are skipped. Other elements are errors. |
| Order | Layers paint in document order: fill a body, then its details, then the outline. |
| Fill | An element is filled unless it has `fill="none"`. |
| Stroke | An element is stroked when it has a `stroke`. |
| Colour values | They are ignored. They only make the file look right in a viewer. |

The `class` of an element names its roles:

| Class | Meaning |
|---|---|
| `"body"`, `"tint"` | this role |
| `"body port"` | fill in the role body, stroke in the role port |

`apps/symboltest` shows every symbol at 32, 64 and 128 DIP, with and without power, light and dark
(`tests/sheet.uis`).

## Details: the layer syntax

The art is a text of layers. Its syntax extends that of the one-colour icons (`tools/vicon.py`). Icon art is therefore valid
symbol art: it gets role 0, and an `A` layer gets role 4.

| Prefix | Meaning |
|---|---|
| `F` | the layer is filled (non-zero rule) |
| `E` | the layer is filled (even-odd rule) |
| `#n` | its role |
| `S<w>` | the stroke width in grid units, default 1.5. A layer without `F` or `E` is stroked. |
