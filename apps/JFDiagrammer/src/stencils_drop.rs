// stencils_drop -- JD9: shapes from the Shapes panel onto the page (FEATURES SL-03, MS-02,
// LG-04): dragged and dropped, click + click (the tile armed, then a click on the page), Enter
// on a tile (the middle of the view)
//
//   DT_SHAPE                    the drag kind of the panel's tiles (stencil key, tile index)
//   drop_target(app, ui, id)    (edit_canvas::canvas, right after ui.diagram) the canvas as the
//                               tiles' drop target; Esc disarms an armed tile
//   clicked(app, ui, at)        (edit_canvas::apply) the click of an armed tile: ui.shape_edit
//                               runs SE_PLACE while one is armed (edit_canvas::tool_of); (JD22
//                               view) the stamp tool keeps the tile armed, Esc ends it
//   place_center(app, ui, key, k)   the shape in the middle of the view
//
// (JD21 autoconn) A shape dropped on a connector splits it and the shapes after it make room
// (CN-08), with the connector tool it is connected to the shape selected before (CN-10), the
// page's PlowCode pushes shapes away (autoconn::dropped, before the connectors follow); several
// tiles marked with Ctrl are dropped together (autoconn::place_many); while a tile is dragged
// over the canvas, the containers it would join and the connector it would split glow
// (autoconn::drag_over).
//
// Each drop is one edit of the drawing (edit_doc::edit, JD7: one undo step, the drawing's
// formula engine): the master is taken into the drawing if it is not there
// (instance::import_master, matched by UniqueID), the instance goes to the point
// (instance::place: Name in the current language, NameU the master's), the engine
// recalculates the new shapes, connectors follow (edit_canvas::follow); then the new shape is
// selected and viewer::sync draws the page again (a new master: the whole page).  (JD21) While a
// group is open the shape joins it; else a shape that may be dropped into groups joins a group that
// takes drops (groups_view::adopt).
//
// Coordinates: world points of the canvas (DIP at 100 %, y down) become the page's inches with
// y up through edit_canvas's Geo (app.model.geo, which knows the drawing scale).

use alloc::vec::Vec;

use diagram_core::instance;
use diagram_core::{Owner, ShapeRef, SheetRef};
use ui::i18n::tf;
use ui::*;

use crate::edit_canvas;
use crate::Diagrammer;

/// the drag kind of the panel's tiles
pub(crate) const DT_SHAPE: u32 = DT_USER0 << 2;

/// right after ui.diagram (its rectangle is the last one): drops of tiles; Esc disarms
pub(crate) fn drop_target(app: &mut Diagrammer, ui: &mut Ui, id: u32) {
    // (JD22 view) Esc ends the stamp tool (view_more.rs)
    crate::view_more::stamp_keys(app, ui);
    let ds = ui.drop_target(id, DT_SHAPE);
    // (JD21 autoconn, SL-03) a master dragged over the canvas: what it would join or split glows
    if ds == DS_HOVER {
        crate::autoconn::drag_over(app, ui);
    }
    if ds == DS_DROP {
        let d = ui.drop_data();
        if d.app & DT_SHAPE != 0 {
            if let Some((key, k)) = stencil_drag_decode(&d.bytes) {
                let (x, y) = ui.drop_pos_px();
                let at = app.canvas.vp.to_world(x as f32, y as f32);
                // (JD21 autoconn, SL-03) one of several tiles marked with Ctrl: all of them
                match crate::autoconn::many(app, key, k as usize) {
                    Some(tiles) => crate::autoconn::place_many(app, ui, &tiles, at),
                    None => place_world(app, ui, key, k as usize, at),
                }
            }
        }
    }
    if app.stencils.armed.is_some() && ui.key(VK_ESCAPE) {
        app.stencils.armed = None;
        // (JD21 autoconn) the tiles marked with Ctrl too
        app.autoconn.multi.clear();
        ui.repass();
    }
}

/// the click of an armed tile at world point `at`; Shift keeps the tile armed for the next one
pub(crate) fn clicked(app: &mut Diagrammer, ui: &mut Ui, at: [f32; 2]) {
    let Some((key, k)) = app.stencils.armed else { return };
    // (JD21 autoconn, SL-03) several tiles marked with Ctrl: all of them
    match crate::autoconn::many(app, key, k) {
        Some(tiles) => crate::autoconn::place_many(app, ui, &tiles, at),
        None => place_world(app, ui, key, k, at),
    }
    // (JD22 view) the stamp tool keeps it armed for the next click (ZF-19)
    if ui.mods() & MOD_SHIFT == 0 && !crate::view_more::stamping(app) {
        app.stencils.armed = None;
    }
    ui.repass();
}

/// the shape of tile (key, k) in the middle of the view (Enter on a tile)
pub(crate) fn place_center(app: &mut Diagrammer, ui: &mut Ui, key: u32, k: usize) {
    let vp = &app.canvas.vp;
    let at = [vp.cx as f32, vp.cy as f32];
    place_world(app, ui, key, k, at);
}

// the shape of tile (key, k) at world point `at`
fn place_world(app: &mut Diagrammer, ui: &mut Ui, key: u32, k: usize, at: [f32; 2]) {
    let (Some(geo), Some(page)) = (app.model.geo, app.model.page) else { return };
    let [x, y] = geo.page(at);
    // (JD21 autoconn) on a connector it splits it, the connector tool chains (CN-08, CN-10)
    let rules = crate::autoconn::drop_rules(app);
    let lang = crate::stencils::lang();
    let st = &app.stencils;
    let Some((l, e)) = st.entry(key, k) else { return };
    // (JD21 groups) the group open on the canvas
    let scope = crate::groups_view::scope(app);
    let Some(o) = app.opened.as_mut() else { return };
    let label = tf("{} ablegen", &[e.texts.name(lang)]);
    // (JD10) the structure masters: a dropped lane may bring its flowchart
    let masters = crate::structures::masters(st);
    let placed = crate::edit_doc::edit(o, &label, true, |tx, eng| {
        let m = instance::import_master(tx, &l.doc, e.master)?;
        let shape = instance::place(tx, page, m, x, y, lang)?;
        // the new shapes' values (their formulas come from the master), connectors that follow
        let mut sheets = Vec::new();
        collect(tx.doc(), shape, &mut sheets);
        eng.recalc(tx, &sheets)?;
        // (JD21 autoconn) before the connectors follow (they would route around it)
        crate::autoconn::dropped(tx, eng, Owner::Page(page), &[shape], &rules)?;
        edit_canvas::follow(tx, eng, Owner::Page(page), &[shape])?;
        // (JD29) a list brings its starting items (a class its member rows, an entity its keys
        // and attributes: msvSDListItemMaster1, 2 ...) from the same stencil
        diagram_core::structure::add_start_items(tx, eng, shape, &l.doc, lang)?;
        // (JD10) it joins the containers it lies in, a callout ties to the shape under it
        crate::structures::dropped(tx, eng, &masters, Owner::Page(page), shape)?;
        // (JD21 groups) into the open group, onto a group that takes drops
        crate::groups_view::adopt(tx, eng, Owner::Page(page), scope, &[shape])?;
        // (JD28) a card dropped on a card reports to it; the markers become cards
        crate::orgchart_ui::dropped(tx, eng, Owner::Page(page), shape, l, &mut app.org)?;
        // (JD33) a timeline gets its dates and ticks, a marker on a timeline is set onto it
        crate::timeline_ui::dropped(tx, eng, Owner::Page(page), shape, &mut app.tl)?;
        // (JD40) a Gantt chart or calendar sheet set up, a row onto a chart, an entry onto a day
        crate::schedule_ui::dropped(tx, eng, Owner::Page(page), shape, &mut app.sched)?;
        // (JD51) a component gets the next tag of its kind when the drawing asks for it
        crate::process_register::dropped(tx, eng, shape)?;
        Ok(shape)
    });
    match placed {
        Ok(shape) => {
            let said = app.opened.as_ref().and_then(|o| o.doc.shape(shape)).map(|s| s.name()).unwrap_or_default();
            app.se.select(&[edit_canvas::key_of(shape)]);
            // screen readers (and scripts) hear what was dropped
            ui.announce(&tf("„{}“ abgelegt", &[&said]), LIVE_POLITE);
            // (JD18, SP-13) its fields marked "ask on drop"
            crate::data_ask::after_drop(app, ui, &[shape]);
        }
        Err(err) => {
            app.stencils.error = Some(tf("Das Shape lässt sich nicht ablegen: {}", &[&alloc::format!("{err:?}")]));
        }
    }
    ui.repass();
}

// a shape and its subshapes as sheets
fn collect(doc: &diagram_core::Document, s: ShapeRef, out: &mut Vec<SheetRef>) {
    out.push(SheetRef::Shape(s));
    if let Some(sh) = doc.shape(s) {
        for c in sh.children() {
            collect(doc, c, out);
        }
    }
}
