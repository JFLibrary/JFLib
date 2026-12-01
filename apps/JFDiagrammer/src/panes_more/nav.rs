// nav -- (JD22 panes, AB-07) the task pane Navigation: the page's top-level shapes in reading
// order, the order the screen reader goes through them (ZF-18)
//
//   pane(app, ui)              the list (a row per shape: its alternative text, else its text's
//                              first line, else its name); a click or the arrow keys select the
//                              shape and bring it into view; dragging a row, Strg+Pfeil and the
//                              buttons Nach oben / Nach unten move it (one undo step
//                              "Lesereihenfolge ändern" each)
//   refresh_reading_order(app) / reading_order(&state)   the canvas' shapes in reading order for
//                              its screen reader records (edit_canvas.rs; None: the page has no
//                              order of its own, z-order is the reading order); the Tab key still
//                              goes through z-order (lib/ui's shape_edit)
//
// The order is diagram_core::navorder (Visio's User.visNavOrder, numbered as Visio numbers it).
// Visio's Navigation pane (Ansicht › Aufgabenbereiche › Navigation) lists the shapes the same
// way (Annahme for the labels: the alternative text first, as a screen reader names a shape).
// The selection follows the canvas: the row of the one selected shape is marked.

use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::{navorder, CellAddr, Document, Owner, PageRef, RowKey, SecKey, ShapeRef, SheetRef};
use ui::i18n::t;
use ui::*;

use crate::edit_canvas::{key_of, shape_label};
use crate::{edit_doc, Diagrammer};

const ID: u32 = 0xCC00;
/// the list; its rows ID_LIST + 1 + i
const ID_LIST: u32 = 0x0CC0_0000;

/// the pane's rows and the canvas' order, kept while the drawing does not change
#[derive(Default)]
pub(crate) struct NavState {
    /// what the rows were made for: drawing serial, edit revision, page
    key: Option<(u32, u32, PageRef)>,
    rows: Vec<(ShapeRef, String)>,
    /// the canvas' records: made for (model version, drawing serial, revision); the model's
    /// shapes in reading order (None: in z-order)
    sems: Option<((u32, u32, u32), Option<Vec<SeShape>>)>,
}

// a user cell's text (User.<row>.Value)
fn user_text(doc: &Document, s: ShapeRef, row: &str) -> Option<String> {
    let a = CellAddr::row(SecKey::one(doc.sym("User")?), RowKey::Named(doc.sym(row)?), doc.sym("Value")?);
    let v = doc.resolve(SheetRef::Shape(s), &a).value().text()?;
    let t = doc.str(v).trim();
    (!t.is_empty()).then(|| String::from(t))
}

/// a shape's name in the list: its alternative text (Visio's User.visAltText), else its text's
/// first line, else its name
pub(crate) fn label(doc: &Document, s: ShapeRef) -> String {
    user_text(doc, s, "visAltText").unwrap_or_else(|| shape_label(doc, s))
}

// the rows for the page shown
fn refresh(app: &mut Diagrammer, page: PageRef) {
    let Some(o) = app.opened.as_ref() else { return };
    let key = (o.serial, o.ed.rev, page);
    let st = &mut app.more.panes.nav;
    if st.key == Some(key) {
        return;
    }
    st.key = Some(key);
    st.rows = navorder::order(&o.doc, Owner::Page(page)).into_iter().map(|s| (s, label(&o.doc, s))).collect();
}

/// the pane
pub(crate) fn pane(app: &mut Diagrammer, ui: &mut Ui) {
    ui.next_size(-1, -1);
    ui.box_begin(ID, BOX_V | pad(10), 6);
    let Some(page) = app.model.page.filter(|_| app.opened.is_some()) else {
        ui.empty_state(crate::icons::JD_TASK_PANES, t("Keine Zeichnung geöffnet"), t("Öffnen Sie eine Zeichnung, um ihre Shapes hier zu sehen."));
        ui.box_end();
        return;
    };
    refresh(app, page);
    let n = app.more.panes.nav.rows.len();
    if n == 0 {
        ui.empty_state(crate::icons::JD_TASK_PANES, t("Keine Shapes"), t("Die Shapes dieser Seite erscheinen hier in ihrer Lesereihenfolge."));
        ui.box_end();
        return;
    }
    ui.next_size(-1, 0);
    ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, t("Bildschirmleser lesen die Shapes in dieser Reihenfolge. Ziehen oder die Pfeile ändern sie."));
    // the row of the one selected shape
    let one = if app.se.sel.len() == 1 { app.se.sel.iter().next().copied() } else { None };
    let rows = &app.more.panes.nav.rows;
    let mut sel = one.and_then(|k| rows.iter().position(|r| key_of(r.0) == k)).map_or(-1, |p| p as i32);
    let before = sel;
    let mut mv: Option<(usize, usize)> = None;
    ui.box_begin(0, BOX_H, 6);
    let (up, down) = (sel > 0, sel >= 0 && sel + 1 < n as i32);
    ui.next_flags(if up { 0 } else { ST_DISABLED });
    if ui.button(ID + 2, t("Nach oben")) & EV_ACT != 0 && up {
        mv = Some((sel as usize, sel as usize - 1));
    }
    ui.next_flags(if down { 0 } else { ST_DISABLED });
    if ui.button(ID + 3, t("Nach unten")) & EV_ACT != 0 && down {
        mv = Some((sel as usize, sel as usize + 1));
    }
    ui.box_end();
    ui.next_size(-1, -1);
    let (first, end) = ui.list_begin(ID_LIST, &mut sel, n as i32, 28 | LF_REORDER);
    for i in first..end {
        ui.list_item(i, &rows[i as usize].1);
    }
    let r = ui.list_end_full(&mut sel);
    if let Some(d) = r.drop {
        mv = Some(d);
    }
    ui.box_end();
    let rows = &app.more.panes.nav.rows;
    if let Some((from, to)) = mv {
        if let Some(&(s, _)) = rows.get(from) {
            move_shape(app, ui, page, s, to);
        }
    } else if sel != before && sel >= 0 {
        if let Some(&(s, _)) = rows.get(sel as usize) {
            let k = app.page_index();
            crate::cmds_text::show_shape(app, ui, k, Some(s));
        }
    }
}

// a shape to place `to` of the reading order: one undo step, the shape selected
fn move_shape(app: &mut Diagrammer, ui: &mut Ui, page: PageRef, s: ShapeRef, to: usize) {
    let Some(o) = app.opened.as_mut() else { return };
    let r = edit_doc::edit(o, t("Lesereihenfolge ändern"), true, |tx, _| navorder::move_to(tx, Owner::Page(page), s, to));
    if r.is_ok() {
        app.se.select(&[key_of(s)]);
    }
    app.more.panes.nav.key = None;
    ui.repass();
}

/// the canvas' shapes (the edit layer's model of the page shown) in reading order for its
/// screen reader records, made again when the model or the drawing changed (edit_canvas.rs
/// calls it before reading_order)
pub(crate) fn refresh_reading_order(app: &mut Diagrammer) {
    let (Some(o), Some(page)) = (app.opened.as_ref(), app.model.page) else {
        app.more.panes.nav.sems = None;
        return;
    };
    let key = (app.model.ver, o.serial, o.ed.rev);
    let st = &mut app.more.panes.nav;
    if st.sems.as_ref().is_some_and(|s| s.0 == key) {
        return;
    }
    let doc = &o.doc;
    let order = navorder::order(doc, Owner::Page(page));
    // only a page whose order is not z-order needs its own list
    let own = order.iter().any(|&s| navorder::value(doc, s).is_some());
    let list = own.then(|| {
        let rank: alloc::collections::BTreeMap<u64, usize> = order.iter().enumerate().map(|(k, &s)| (key_of(s), k)).collect();
        let mut v: Vec<SeShape> = app.model.shapes.clone();
        // subshapes with their top-level group (they are listed only while selected)
        v.sort_by_key(|sh| rank.get(&sh.key).or_else(|| rank.get(&sh.parent)).copied().unwrap_or(usize::MAX));
        v
    });
    st.sems = Some((key, list));
}

/// the canvas' shapes in reading order (None: the page has no reading order of its own, the
/// model's z-order is it)
pub(crate) fn reading_order(st: &crate::panes_more::State) -> Option<&[SeShape]> {
    st.nav.sems.as_ref().and_then(|s| s.1.as_deref())
}
