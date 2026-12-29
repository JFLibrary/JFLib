# 4. Layout

You do not give widgets coordinates. You put them into boxes, and a box places its children in a row, in a column or
in a grid. This chapter shows how to build such boxes, how to set sizes and how to animate a value.

## Put widgets into boxes

```rust
ui.text(TS_TITLE, "Hallo");

// a row, children centred vertically, 8 DIP between them
ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
ui.text(TS_BODY, "Name:");
ui.next_size(-1, 0); // the text box takes the remaining width
ui.textbox(ID_NAME, Some("Name eingeben"), &mut self.name, 64);
ui.next_size(120, 0); // 120 DIP wide, natural height
ui.button(ID_OK, "OK");
ui.box_end();

// a card with a 16 DIP padding
ui.box_begin(0, BOX_V | BOX_CARD | PAD_16, 4);
ui.text(TS_BODY_STRONG, "Karte");
ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, "Karten gruppieren Inhalte.");
ui.box_end();
```

A box starts with `box_begin(id, flags, gap)` and ends with `box_end()`. Boxes can contain boxes.

| Argument | Meaning |
|---|---|
| `id` | the id of the box, 0 for an automatic one |
| `flags` | direction, alignment, padding and look, joined with `\|` |
| `gap` | the space between two children, in DIP |

DIP is a pixel at a display scale of 100 % (96 dpi).

### Direction and alignment

The main axis is the direction in which the children follow each other. The cross axis is the other one.

| Flag | Meaning |
|---|---|
| `BOX_H` | children from left to right |
| `BOX_V` | children from top to bottom |
| `BOX_CENTER` | main axis: children in the middle |
| `BOX_END` | main axis: children at the end |
| `BOX_XCENTER` | cross axis: natural size, in the middle |
| `BOX_XSTART` | cross axis: natural size, at the start |
| `BOX_XEND` | cross axis: natural size, at the end |

Without one of the last three flags children are stretched across the cross axis.

### Space inside and between

* The padding is the space between the edge of the box and its children. Add `PAD_8`, or `pad(24)` for any number of DIP.
* `spacer(dip)` leaves space between two children. `spacer(-1)` is flexible and takes the rest.

### Look and behaviour

| Flag | Meaning |
|---|---|
| `BOX_CARD` | draws the box as a card |
| `BOX_LAYER` | the background of command bars |
| `BOX_BG` | the background of the window |
| `BOX_CLIP` | cuts off what sticks out |
| `BOX_BLOCK` | swallows clicks |
| `BOX_DISABLED` | disables everything inside |
| `BOX_FIXED` | for a fill box whose size never depends on its content. Saves layout passes when boxes are deeply nested. |

## Set the size

`next_size(w, h)` sets the size of the next widget or box. Both values are in DIP:

| Value | Meaning |
|---|---|
| greater than 0 | a fixed size |
| `0` | the natural size |
| less than 0 | a share of the space that is left. `-1` takes all of it when it is the only one. |

## Wrap a row into several lines

`BOX_WRAP` is for horizontal boxes such as rows of buttons, legends or tile palettes. A child that does not fit
after the others starts a new row:

```rust
ui.box_begin(0, BOX_H | BOX_XCENTER | BOX_WRAP, 8);
for (i, tag) in self.tags.iter_mut().enumerate() {
    ui.toggle_button(ID_TAG + i as u32, &tag.name, &mut tag.on); // on: i32
}
ui.box_end();
```

* Each row is as tall as its tallest child. Stretched children take this height.
* The alignment flags apply to each row by itself: `BOX_XCENTER` and its relatives, `BOX_CENTER`, `BOX_END`.
* The gap separates the children and also the rows.
* The first child of a row stays there, however wide it is.
* Children that fill the rest share it only while everything fits on one row. Else they keep their natural size.

The natural width of the box is one row with every child, the natural height is the rows plus their gaps. The box wraps
where its parent gives it less width: a column that stretches it, a share of the rest, a fixed width, or the
room left in a row.

## Build a form with a grid

A grid box lines up labels, fields and buttons in columns:

```rust
ui.gridbox_begin(ID_FORM, &[0, -1, 120], BOX_CARD | pad(16), 8);
ui.text(TS_BODY, "Name");
ui.textbox(ID_NAME, None, &mut self.name, 64);
ui.button(ID_PICK, "Wählen …");
ui.text(TS_BODY, "Beschreibung");
ui.next_span(2, 1); // the field takes the last two columns
ui.textbox(ID_DESC, None, &mut self.desc, 256);
ui.gridbox_end();
```

The children fill the cells row by row. `gridbox_begin` takes these arguments:

| Argument | Meaning |
|---|---|
| `id` | the id of the grid |
| `cols` | one number per column, see the next table |
| `flags` | padding and look as for a box, and the alignment of all children |
| `gap` | the space between the cells, in DIP |

| Number for a column | Width |
|---|---|
| greater than 0 | fixed, in DIP |
| `0` | as wide as its widest child |
| less than 0 | a share of the width that is left |

A row is as tall as its tallest child. `gridbox_rows(&[..])` sets the heights of rows with the same kinds of numbers.

### Place a single child

Call these functions before the child:

| Function | Meaning |
|---|---|
| `next_span(cols, rows)` | the child covers that many cells |
| `next_cell(col, row)` | the child starts in this cell |
| `next_align(h, v)` | its alignment: `AL_START`, `AL_CENTER`, `AL_END` or `AL_STRETCH` |

For all children, flags of the grid set the alignment: `GRID_H_*` across and `GRID_V_*` down. By default children
are stretched across and centred vertically.

### Labels and long values

A text with `TX_WRAP` wraps at the width of its cell, and its row grows with the lines. That suits a list of labels and
values:

```rust
ui.gridbox_begin(id, &[92, -1], 0, 6);
ui.text(TS_BODY, "Pfad");
ui.text(TS_BODY | TX_WRAP, &self.path);
ui.gridbox_end();
```

## Place something at a fixed position

Overlays and panels that float over a canvas need a position of their own. Call one of these before the widget:

| Function | Units and origin |
|---|---|
| `next_rect(x, y, w, h)` | DIP, relative to the current box |
| `next_rect_px(x, y, w, h)` | pixels of the window |

## Animate a value

```rust
let v = ui.anim(ID_PANEL, if self.open { 256 } else { 0 }, 200);
```

`ui.anim(id, target, ms)` moves a value between 0 and 256 towards `target`. It starts fast and ends softly.

| Function | Meaning |
|---|---|
| `ui.anim_ex(id, target, ms, EASE_*)` | the same with another curve |
| `ui.anim_color(id, argb, ms, curve)` | fades a colour, for hover fills or the colour of a state |
| `ease(curve, t)` | the bare curve, to calculate with it yourself |

| Curve | Movement |
|---|---|
| `EASE_LINEAR` | the same speed all the way |
| `EASE_IN` | a soft start |
| `EASE_IN_OUT` | a soft start and a soft end |
| `EASE_OUT_CUBIC` | an even softer end than `ui.anim` |
| `EASE_OUT_BACK` | overshoots the target a little |

The user can turn animations off with "reduce motion". Then `ui.anim_off()` is true, and every value jumps to its target.

## Details: units and measuring

What you pass to layout and widgets is DIP. Drawing calls and the rectangles the library returns are physical pixels.

| Function | Returns |
|---|---|
| `ui.dp(dip)` | DIP converted to pixels |
| `ui.hair()` | the width of a thin line at the current dpi |
| `last_rect()` | the rectangle `[x, y, w, h]` of the last widget, in pixels |
| `box_rect()` | the content rectangle of the current box, in pixels |

> **Tip:** Test your app with `--scale 150`. Mixed-up units show there at once.

The library measures sizes over several passes. A new layout settles within 2-3 internal passes, and you never see
the states in between. The grid box is in [ui/grid.rs](../../lib/ui/grid.rs).
