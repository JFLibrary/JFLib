// plan_ui -- (JD31, SH-213) walls, doors and windows in the gestures of structures.rs and
// edit_canvas.rs (diagram_core::plan)
//
//   docked(tx, eng, owner, shapes)   after a drop, a move or a dragged end: a door, window or
//                                    opening lying on a wall goes into it (both ends glued to
//                                    points on the wall's axis, the wall's thickness); a wall's
//                                    free end lying on another wall is glued there; what is glued
//                                    to them follows
//
// The masters are stencils/walls (make_walls.py): walls and rooms name their axis (User.
// JFD_WallAxis), openings carry User.JFD_Opening.  The code knows only these cells.  The snap
// happens when the gesture ends, like the rack's (rack.rs).

use diagram_core::formula::Engine;
use diagram_core::{dock, plan, EditError, Owner, ShapeRef, Transaction};

use crate::edit_canvas;

/// how near on paper an opening's middle must come to a wall beyond its half thickness (4 mm)
const REACH_PAPER: f64 = 4.0 / 25.4;

/// after a drop, a move or a dragged end of `shapes`
pub(crate) fn docked(tx: &mut Transaction, eng: &mut Engine, owner: Owner, shapes: &[ShapeRef]) -> Result<(), EditError> {
    let reach = dock::reach(tx.doc(), owner, REACH_PAPER);
    let changed = plan::docked(tx, eng, owner, shapes, reach)?;
    if changed.is_empty() {
        return Ok(());
    }
    edit_canvas::follow(tx, eng, owner, &changed)
}
