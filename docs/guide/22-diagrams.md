# 22. Diagrams: nodes, ports and edges

`ui.diagram` is a canvas for editors with boxes and lines, such as network plans or flow charts. The boxes are called
nodes, the lines edges, and an edge can start at a port of a node. Your app owns the model and paints it. The widget
keeps the view, the selection and the mouse gestures, and tells you what the user did.

| You want to | Read |
|---|---|
| get a canvas running | [Your first diagram](#your-first-diagram) |
| know what the user can do and react to it | [Tools and input](#choose-a-tool), [Events](#react-to-the-user) |
| paint nodes and edges, also very many | [Painting](#paint-the-diagram), [Large diagrams](#keep-large-diagrams-fast) |
| put frames around nodes, collapse groups | [Frames and groups](#add-frames-groups-and-a-backdrop) |
| test a diagram, or support screen readers | [Screen readers](#support-screen-readers-and-the-keyboard), [Scripts](#test-a-diagram-in-scripts) |
| edit drawings made of shapes | [Shapes](#edit-shapes-uishape_edit-and-uiruler) |

The code is `lib/ui/diagram.rs`, the test app is `apps/diagramtest`.

## Your first diagram

```rust
// in frame (self.st: DiagramState, self.scene: Rc<RefCell<Scene>>, self.painter: Rc<dyn DgPaint>)
ui.next_size(-1, -1);
let sc = self.scene.clone();
let sc = sc.borrow();
let m = DModel { nodes: &sc.nodes, ports: &sc.ports, edges: &sc.edges, wps: &sc.wps, ver: sc.ver };
let evs = ui.diagram(ID_DIAGRAM, &mut self.st, &m, DG_SELECT, Some(self.painter.clone()), 0);
ui.diagram_minimap(ID_MINI, &mut self.st, &m);
ui.diagram_sems(ID_DIAGRAM, &mut self.st, &m, &|k| sc.label(k));
drop(sc);
for ev in evs {
    match ev {
        DEv::Move { keys, d, .. } => self.move_nodes(&keys, d), // and bump the model's ver
        DEv::Connect { from, to, .. } => self.connect(from, to),
        DEv::Delete => self.delete_selection(),
        _ => {}
    }
}
```

Step by step:

1. `DModel` lends your lists of nodes, ports, edges and waypoints to the widget for this one call.
2. `ui.diagram` shows the canvas and returns the events of this frame.
3. `diagram_minimap` adds a small overview, in which the user can also move the view.
4. `diagram_sems` names the nodes for screen readers and scripts.
5. Your app applies the events to its model.

The arguments of `ui.diagram`:

| Argument | Meaning |
|---|---|
| `ID_DIAGRAM` | the id of the widget |
| `&mut self.st` | the `DiagramState` your app keeps: view, selection, gesture |
| `&m` | the model |
| `DG_SELECT` | the active tool, see [Choose a tool](#choose-a-tool) |
| `Some(painter)` | your painting, see [Paint the diagram](#paint-the-diagram) |
| `0` | a version (`ver`). Change it when the paint shows something new that is not in the model, such as states or labels. |

## Describe the model

| Type | Fields |
|---|---|
| `DNode` | `key`, `rect` (x, y, w, h in the world), `ports` (a range of the list of ports), `flags` |
| `DPort` | `key`, `at` (its place, relative to its node), `flags` |
| `DEdge` | `key`, `a` and `b` (keys of ports or nodes), `route`, `wps` (a range of the list of waypoints) |

A waypoint is a point an edge has to pass. The route says how the line runs: `DR_STRAIGHT`, `DR_BEZIER` or `DR_ORTHO`,
which means only horizontal and vertical pieces. A world unit is one DIP at a zoom of 100 %.

> **Warning:** Keys must not be 0 and must be unique over nodes, ports and edges together. Increase `ver` of the model
> with every change of the geometry. The routes and the spatial index are rebuilt only then.

## Choose a tool

| Tool | What the left button does |
|---|---|
| `DG_SELECT` | selects, moves and connects, see below |
| `DG_PAN` | moves the view |
| `DG_CONNECT` | connects a node or port to another one, with a drag or with two clicks |
| `DG_PLACE` | reports `DEv::Click` at a point snapped to the grid, so that you can place something there |
| `DG_EDIT` | leaves everything but the view to [`ui.shape_edit`](#edit-shapes-uishape_edit-and-uiruler) |

With `DG_SELECT` the user can do this:

| Action | Effect |
|---|---|
| Click | selects. Shift adds to the selection, Ctrl toggles. |
| Drag on the background | selects everything inside the frame that is drawn (a marquee) |
| Drag a node | moves the selection, snapped to `st.grid`. With Alt it moves freely. |
| Drag out of a port | connects |
| Drag a handle of a selected edge | moves a waypoint or inserts one |
| Double click on a handle | removes the waypoint |

### Move the view

| Action | Effect |
|---|---|
| Drag with the middle button, Space + drag, wheel | moves the view |
| Ctrl + wheel | zooms at the mouse pointer |

### Keys

These keys work while the canvas has the focus:

| Key | Effect |
|---|---|
| Arrows | move the selection a little |
| Del, Ctrl+A | delete, select all |
| Esc | cancels a gesture, else clears the selection |
| Tab | goes from node to node |
| Enter | activates the node with the focus |
| Ctrl + plus, minus | zoom |
| Ctrl+0 | fits everything into the view |

## React to the user

`ui.diagram` returns a list of `DEv` events. Besides `Move`, `Connect` and `Delete` from the example, these are
important:

| Event | When |
|---|---|
| `DEv::Click` | a click with `DG_PLACE`, or on the background |
| `DEv::Activate` | a double click on a node, port or edge, or Enter |
| `DEv::DoubleClick { at }` | a double click on the background with `DG_SELECT`, without Shift and Ctrl |
| `DEv::Toggle(key)` | a click on the collapse button of a node |
| `DEv::Resize { key, rect, done }` | the resize handle of a node was dragged |

The point `at` of `DEv::DoubleClick` is the world point of the second press, not snapped. Neither a marquee nor a second
`Click` follows. There is no double click when a press became a drag, or when a key was pressed in between. The time
between the clicks is `double_click_ms` of the theme.

## Paint the diagram

Your `DgPaint` paints nodes and edges when the window is rendered. The widget itself draws selection, hover, ports,
handles, marquee and rubber band on top.

`paint` gets a `DgFrame` with everything it needs:

| Field or method | Meaning |
|---|---|
| `vp` | converts between world units and pixels |
| `clip` | the part of the world that has to be painted |
| `geo.routes` | the finished line of every edge |
| `visible(rect)`, `route_visible(route, width)` | whether something lies in this part. Skip it if not. |
| `find(margin_px, edges)` | the nodes or edges near this part, see [Keep large diagrams fast](#keep-large-diagrams-fast) |
| `moving` | a gesture is running, so paint less detail |
| colours and fonts | those of the theme |

These functions help with the edges:

| Function | Use |
|---|---|
| `dg_stroke_edge` | draws an edge, with arrows (`gfx::dash` caps) and dash patterns |
| `dg_hairline` | draws an edge as an anti-aliased line of 1 px, for a fraction of the cost |
| `dg_point_at(&route.pts, f)` | the point at fraction `f` of the route, for things that move along it |

## Keep large diagrams fast

The widget paints the whole canvas once into a picture in memory. Hover, selection and moving things on top only copy
from it, so they never repaint your scene. JFNetworker's `tests/perf.uis` holds 500 devices and 800 cables this way.

Three rules keep your own painting fast:

1. Go through `f.find(margin_px, edges)` instead of every node and edge. It returns ascending indices from the spatial
   index near the clip.
2. Skip with `visible` or `route_visible` before you compute anything for an item.
3. Look at `f.moving`. With many things in view, leave out small labels and LEDs, and draw edges with `dg_hairline`. When
   the gesture ends, the canvas is painted again in full detail.

`f.moving` is set while a gesture moves the view or nodes: a pan, the wheel until 160 ms after its last turn, a drag of
nodes or of a waypoint.

### How the picture in memory works

It is an XRGB surface in the `DiagramState`, from the corner of the window to the far corner of the canvas. It is painted
again when its version changes. The version covers the model, `ver`, the view, the theme and `DgFrame::moving`. A dirty
rectangle, the part of the window that needs new pixels, copies only its own piece.

## Add frames, groups and a backdrop

Flags of a node change how it behaves:

| Flag | The node |
|---|---|
| `DN_FRAME` | is a labelled frame around other nodes |
| `DN_TOGGLE` | has a button to collapse it |
| `DN_STEP` | moves by whole grid steps instead of snapping its corner |
| `DN_RESIZE` | shows a handle at the bottom right corner while it is selected |
| `DN_OUTLINE` | appears as an outline in the overview, for an area or a backdrop |
| `DN_HITMIN` | can be hit in a box of at least 16 x 16 DIP. So a line of text stays selectable at a low zoom. |

To see all of it, start `apps/diagramtest --frames`. It has a frame around four nodes that collapses into one, and an area
that can be resized (`tests/frames.uis`). The groups and the background picture of JFNetworker use it too
(`src/workspace/canvas/groups.rs`, `backdrop.rs`).

### Draw a frame around nodes

Your app computes the box of a `DN_FRAME` node from the boxes of its members, with room for their labels and a title bar.
Put the frame before its members in `nodes`, so that they lie on top.

A frame is hit only on its title bar and on its border of 4 DIP. The title bar is the top `st.frame_bar` world units, 24
by default. The inside still counts as background: a marquee can start there, and the members can be clicked. In the
overview the frame is an outline. `diagram_sems` gives it a record over its title bar.

### Collapse a group

`DN_TOGGLE` reserves the box `dg_toggle_rect(node, st.frame_bar)` for a button. It lies at the right end of the title bar
of a frame, otherwise in the top right corner of the node. A click there reports `DEv::Toggle(key)` and leaves the
selection alone. A right click there counts as one on the node.

What collapsing means is up to your app:

1. Hide the members, that is their nodes and the edges between them.
2. Show one node in their place.
3. Draw the edges to the outside to this node.

Give the frame or this node `DN_STEP`. The members, each snapped to the grid on its own, then stay on the grid.

### Resize a node

Dragging the handle of a `DN_RESIZE` node reports `DEv::Resize { key, rect, done }` with the new box. The top left corner
stays, and the box is at least 8 units wide and high. Esc sends the old box with `done`.

### Paint a backdrop

`DgPaint::paint_under(g, f)` paints what lies under the grid, for example a picture. By default it does nothing. It runs
with every repaint of the canvas, so keep the picture cached per zoom.

## Let the user type on the canvas

To edit a label in place, put a text box over the canvas:

1. Place it with `ui.next_rect_px`, then call `ui.textbox_presented`.
2. In a mirrored window the canvas is not mirrored. The logical x of the text box is then
   `ui.rtl_map(x + w - 1, r[0], r[2])`.
3. After a mouse gesture give the keyboard back with `ui.focus_quiet(id)`. This is `ui.focus` without the focus ring.

The labels of JFNetworker work this way (`canvas/labels.rs`).

## Support screen readers and the keyboard

| Call | Effect |
|---|---|
| `ui.diagram_sems` | makes every visible node a `listitem` with the label your app gives |
| `ui.diagram_edge_sems(id, &mut st, &m, &label)` | does the same for every visible edge: a small box around the middle of its route. A click of a screen reader selects it. |
| `st.tab_edges = true` | lets Tab go through the edges after the nodes |
| `st.name` | names the canvas |

An edge with the focus shows the focus ring along its route. Enter activates it, and the menu key opens its context menu.

## Test a diagram in scripts

```uis
click listitem:"R1"
expect listitem:"R1" selected
wait 600                       # else the next press would be a double click
down 470,164                   # a point, not a listitem
move 520,200
up
wheel 470,164 120 ctrl         # Ctrl + wheel
```

| Watch out for | Why |
|---|---|
| `down` and `up` take a point | They read a first letter `l`, `r` or `m` as the button, so `listitem:` does not work there. |
| `wait 600` between a click and a drag of the same node | A second press within the double-click time activates the node. |
| Space or Ctrl held down | Hold them with `keydown space` and `keyup space`. An app can also set `DiagramState::test_keys` (1 Space, 2 Ctrl) from a command, as diagramtest does with `cmd 900 1`. |

## Edit shapes: `ui.shape_edit` and `ui.ruler`

Some drawings consist of shapes instead of nodes and ports. With the tool `DG_EDIT`, `ui.diagram` is only the view: paint,
zoom and pan. Call `ui.shape_edit` right after it with the same id. It takes over the left button, the keys and everything
drawn on top. This includes the selection, eight handles and a rotation handle, connection points with glue, and guides.

Your app owns the model here too, and applies what the user did:

```rust
ui.next_size(-1, -1);
ui.diagram(ID_CANVAS, &mut self.dg, &m, DG_EDIT, Some(self.painter.clone()), self.ver);
for ev in ui.shape_edit(ID_CANVAS, &mut self.se, &mut self.dg, &shapes, self.tool) {
    match ev {
        SeEv::Move { keys, total, done } => self.preview_move(&keys, total, done),
        SeEv::Resize { keys, from, to, done } => self.preview_resize(&keys, from, to, done),
        SeEv::Connect { a, ga, b, gb, .. } => self.add_connector(a, ga, b, gb),
        SeEv::Draw { tool, a, b } => self.add_shape(tool, a, b),
        SeEv::Cancel => self.drop_preview(),
        _ => {}
    }
}
```

A gesture reports with every step the whole change since the start of the drag, with `done = false`. When it ends, it
reports once more with `done = true`. So your app replaces its preview each time and keeps the last one as the undo step.

| Tool | For |
|---|---|
| `SE_POINTER` | selecting and changing shapes |
| `SE_CONNECT`, `SE_LINE` | connectors and lines |
| `SE_RECT`, `SE_ELLIPSE` | rectangles and ellipses |
| `SE_FREEFORM`, `SE_ARC` | freehand lines and arcs |
| `SE_TEXT` | texts |
| `SE_PLACE` | placing a shape that your app holds ready |
| `SE_CPOINT` | connection points |

`ui.shape_edit_sems` names the shapes and handles for screen readers and scripts.

`ui.ruler(id, &vp, &spec)` is a ruler along the canvas in the units of the document. Dragging out of it makes a guide
(`RulerEv::Guide`). The comments at the top of `lib/ui/shape_edit.rs` and `lib/ui/ruler.rs` describe every gesture.
JFDiagrammer uses both.
