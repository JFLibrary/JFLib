// nav -- (JD22 panes, AB-07) the task pane Navigation: the page's top-level shapes in reading
// order, the order the screen reader goes through them (ZF-18)
//
//   pane(app, ui)              the list (a row per shape: its alternative text, else its text's
//                              first line, else its name); a click or the arrow keys select the
//                              shape and bring it into view; dragging a row, Strg+Pfeil and the
//                              buttons Nach oben / Nach unten move it (one undo step
//                              "Lesereihenfolge ändern" each)
//   refresh_reading_order(app) / reading_order(&state)   (with JD20) the keys of the canvas'
//                              top-level shapes in reading order, for its Tab key and its screen
//                              reader records (edit_canvas.rs, ui's SeModel::order); the members of
//                              an open group in the group's place
//
// The order is diagram_core::navorder (Visio's User.visNavOrder, numbered as Visio numbers it).
// Visio's Navigation pane (Ansicht › Aufgabenbereiche › Navigation) lists the shapes the same
// way (Annahme for the labels: the alternative text first, as a screen reader names a shape).
// The selection follows the canvas: the row of the one selected shape is marked.

use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::{navorder, Document, Owner, PageRef, ShapeRef};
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
    /// the canvas' top-level shapes in reading order (keys) and what they were made for: page,
    /// drawing serial, revision, the open group
    keys: Vec<u64>,
    keys_for: Option<(PageRef, u32, u32, Option<ShapeRef>)>,
}

/// a shape's name in the list: the canvas' own (its alternative text, else its text's first line, else
/// its name)
pub(crate) fn label(doc: &Document, s: ShapeRef) -> String {
    shape_label(doc, s)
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

/// the keys of the canvas' top-level shapes in reading order, made again when the page, the drawing or
/// the open group changed (edit_canvas.rs calls it before reading_order)
pub(crate) fn refresh_reading_order(app: &mut Diagrammer) {
    let open = crate::groups_view::scope(app);
    let (Some(o), Some(page)) = (app.opened.as_ref(), app.model.page) else {
        let st = &mut app.more.panes.nav;
        st.keys.clear();
        st.keys_for = None;
        return;
    };
    let made_for = Some((page, o.serial, o.ed.rev, open));
    let st = &mut app.more.panes.nav;
    if st.keys_for == made_for {
        return;
    }
    st.keys_for = made_for;
    st.keys.clear();
    // the group an open group is in (itself when it is on the page): its members read in its place
    let top = |mut s: ShapeRef| {
        while let Some(p) = o.doc.shape(s).and_then(|x| x.parent()) {
            s = p;
        }
        s
    };
    let around = open.map(top);
    for s in navorder::order(&o.doc, Owner::Page(page)) {
        if Some(s) != open {
            st.keys.push(key_of(s));
        }
        if let Some(g) = open.filter(|_| around == Some(s)).and_then(|g| o.doc.shape(g)) {
            st.keys.extend(g.children().map(key_of));
        }
    }
}

/// the keys of the canvas' top-level shapes in reading order (ui's SeModel::order)
pub(crate) fn reading_order(st: &crate::panes_more::State) -> &[u64] {
    &st.nav.keys
}
