# 25. Event timeline and hex view

Two widgets show recorded data. The timeline shows when events happened and lets the user move through time. The
hex view shows bytes, with marked ranges such as the fields of a network packet. They were made for the simulation
mode of a network simulator, but fit any recorded events.

Both are on the page "Simulation" of `apps/datagallery`. The code is in
[`ui/timeline.rs`](../../lib/ui/timeline.rs) and [`ui/hexview.rs`](../../lib/ui/hexview.rs).

## Show events on a timeline

A timeline has a time axis, one lane with ticks per track, and a playhead, the line that marks the current time. The
app keeps a `TimelineState` and passes the recorded span and its tracks in every frame:

```rust
// state: tl: TimelineState; tcp, arp: Vec<(f64, u32)> -- (time in s, 0xAARRGGBB), sorted by time
let tracks = [TlTrack { label: "TCP", ticks: &self.tcp }, TlTrack { label: "ARP", ticks: &self.arp }];
ui.next_size(-1, 0); // natural height: the axis + 22 DIP per track
let ev = ui.timeline(ID_TL, &mut self.tl, (0.0, self.sim_end), &tracks);
if ev & EV_ACT != 0 {
    self.show_state_at(self.tl.t); // the user moved the playhead
}
```

| Event | When it comes |
|---|---|
| `EV_ACT` | the user moved the playhead |
| `EV_COMMIT` | a drag of the playhead ended. A key or a click gives both events. |

### The state of the timeline

| Field | Meaning |
|---|---|
| `tl.t` | the playhead in seconds |
| `tl.view` | the visible range. Empty means the whole span. Zoomed out fully, it grows with the span. |
| `tl.sel` | the range selected with Shift+drag |
| `tl.follow` | keeps the playhead at the live end `span.1`. Moving it by hand ends that, End starts it again. |

`tl.fit()` shows everything again.

### What the user can do

| Input | Effect |
|---|---|
| press or drag in the lanes | moves the playhead |
| drag the playhead's time on the axis | the same |
| drag the axis elsewhere | pans |
| click the axis | moves the playhead there |
| double-click the axis | shows the whole span |
| Shift+drag in the lanes | selects a range |
| Ctrl+wheel | zooms around the pointer |
| Shift+wheel, horizontal wheel | pan |
| Left, Right | the previous or next tick of any track |
| Home, End, PgUp, PgDn | start, live end, one view back or forward |
| + and - | zoom |
| Esc | clears the range |

The plain wheel stays with the scroll views around the timeline.

### How ticks and times are drawn

Every pixel column of a lane draws its ticks as one bar. More ticks make it taller, and their colours are stacked by
share. Colour 0 is the chart palette colour of the track. The bars are one cached draw object, so tens of thousands
of ticks stay cheap.

The axis goes down to nanoseconds. Labels have up to nine decimals, and the narrowest view is 10 ns. So the frames of
a simulated LAN, which are microseconds apart, can be told apart. When the user points at a time, it is rounded to the
decimal resolution of a pixel.

## Show bytes in a hex view

The hex view shows bytes as hex and ASCII side by side. The app and the user share the selection:

```rust
// state: hex: HexState; fields: (offset, length, id) of the decoded layers
let marks: Vec<HexMark> = fields.iter().map(|f| HexMark { start: f.0, len: f.1, color: 0, key: f.2 }).collect();
ui.next_size(-1, 240); // without next_size it fills its parent
let ev = ui.hex_view(ID_HEX, &mut self.hex, &self.pdu, &marks);
if let Some(key) = ev.clicked_key {
    self.select_field(key); // a byte was clicked: the smallest mark holding it
}
// the other way round, once when a field was chosen elsewhere: select its bytes, the view scrolls to them
if let Some((off, len)) = self.chosen.take() { self.hex.sel = Some((off, len)); }
```

A row looks like this:

```text
0010  45 00 00 54 ...  |E..T....|
```

It uses the system's `monospace` font, else the UI font cell by cell. Only the visible rows are drawn, inside a scroll
view. `hex.cols` sets the bytes per row. With 0 it is 16 when they fit, else 8.

### Mark ranges

A `HexMark` fills its bytes behind both columns, so that the text stays readable. Smaller ranges lie over larger ones.

| Field | Meaning |
|---|---|
| `start`, `len` | the bytes |
| `color` | the fill. 0 takes the chart palette. An opaque colour gets the transparency of a highlight. |
| `key` | your key of the range. `clicked_key` returns it. |

### React to the user

| Field of the result | Meaning |
|---|---|
| `ev.clicked_key` | the key of the smallest mark that holds the clicked byte |
| `ev.hover` | the byte under the pointer. Its offset is also a tooltip. |
| `ev.ev` with `EV_ACT` | the selection changed |
| `ev.ev` with `EV_DOUBLE` | double click |
| `ev.ev` with `EV_RCLICK` | right click: open a context menu |

### What the user can do with the bytes

| Input | Effect |
|---|---|
| click | selects a byte. On an offset it selects the row. |
| drag | selects a range. The view scrolls at its edges. |
| Shift+click | extends the selection |
| double-click | selects the mark |
| arrows, PgUp, PgDn, Home, End | move the caret. Shift extends. A move reports the caret's mark like a click. |
| Ctrl+A | selects all |
| Ctrl+C | copies the selection as hex, for example `45 00 00 54` |

## Test both widgets

Both keep their order from left to right in mirrored windows. The scripts
`apps/datagallery/tests/timeline.uis`, `hexview.uis` and `simulation.uis` test them in light, in dark and at 150 %.

* **Ctrl and the wheel:** a script cannot hold Ctrl during `wheel`. Set `tl.test_mods = MOD_CTRL`, then it counts as
  held. `datagallery` maps `cmd 9100 2` to it.
* **Find bytes:** each visible row has `K_TEXT` records, that is entries in the widget tree, for its offset
  (`text:"0010"`), its hex and its characters.
* **The view itself:** it is a `K_LIST`. Its value is the caret, its maximum the number of bytes.
