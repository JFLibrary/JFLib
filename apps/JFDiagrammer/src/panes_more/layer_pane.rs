// layer_pane -- (JD22 panes, AB-09, LY-05) the task pane Ebenen: the layers of the page shown,
// switched in place
//
//   pane(app, ui)              a row per layer with the switches of Ebeneneigenschaften as
//                              icons (Sichtbar, Drucken, Aktiv, Sperren, Einrasten, Kleben,
//                              Farbe; their names in the QuickInfos): a click changes the layer at
//                              once; the chosen row's number of shapes and colour; Neu…
//                              and Umbenennen with the name box, Löschen (asked first: the shapes
//                              on no other layer go with it, LY-04), Eigenschaften… (the dialog,
//                              for the transparency), Nach Ebene auswählen (the chosen layer's
//                              shapes, select_type.rs)
//
// Every change is one undo step "Ebeneneigenschaften" through layers.rs (apply_rows: the cells as
// the dialog writes them); the rows are layers.rs' and kept while the drawing does not change.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::PageRef;
use ui::i18n::{t, tf};
use ui::*;

use crate::layers::{self, Row, COLORS, COLUMNS};
use crate::Diagrammer;

const ID: u32 = 0xCE00;
/// the table's rows: ID_ROWS + 16 * k + c
const ID_ROWS: u32 = 0x0CE0_0000;

/// the switches' icons (layers.rs' COLUMNS: Sichtbar, Drucken, Aktiv, Sperren, Einrasten,
/// Kleben, Farbe)
const ICONS: [u32; 7] = [IC_VIEW, IC_PRINT, IC_PENCIL, IC_LOCK, IC_GRID, IC_LINK, IC_COLOR];

// a switch of the table: an icon that shows pressed while on, its name for QuickInfo, scripts
// and screen readers
fn icon_toggle(ui: &mut Ui, id: u32, name: &str, icon: u32, v: &mut i32) -> bool {
    ui.next_icon(icon);
    ui.next_size(24, 24);
    ui.next_flags(ST_SUBTLE | ST_ICON_ONLY | ST_COMPACT);
    let ev = ui.toggle_button(id, name, v);
    ui.tooltip(name);
    ev & EV_ACT != 0
}

/// the pane's state
#[derive(Default)]
pub(crate) struct LayerPane {
    /// the chosen row
    sel: i32,
    /// the name box (a new layer, a new name)
    name: String,
    /// Löschen asked for this row
    ask: Option<usize>,
    /// the rows and what they were made for: drawing serial, revision, page
    made: Option<(u32, u32, PageRef)>,
    rows: Vec<Row>,
}

/// the pane
pub(crate) fn pane(app: &mut Diagrammer, ui: &mut Ui) {
    ui.next_size(-1, -1);
    ui.box_begin(ID, BOX_V | pad(10), 8);
    let (Some(o), Some(page)) = (app.opened.as_ref(), app.model.page) else {
        ui.empty_state(crate::icons::JD_LAYER_PROPERTIES, t("Keine Zeichnung geöffnet"), t("Öffnen Sie eine Zeichnung, um die Ebenen ihrer Seiten hier zu sehen."));
        ui.box_end();
        return;
    };
    let st = &mut app.more.panes.layers;
    if st.made != Some((o.serial, o.ed.rev, page)) {
        st.made = Some((o.serial, o.ed.rev, page));
        st.rows = layers::rows_of(&o.doc, page);
        st.sel = st.sel.clamp(0, (st.rows.len() as i32 - 1).max(0));
        st.ask = None;
    }
    let doomed = match st.ask {
        Some(k) => st.rows.get(k).and_then(|r| r.ix).map_or(0, |ix| layers::doomed(&o.doc, page, &[ix]).len()),
        None => 0,
    };
    // what the user asked for; applied after the widgets
    let mut rows = st.rows.clone();
    let mut deleted: Vec<u32> = Vec::new();
    let mut apply = false;
    let mut select: Option<u32> = None;
    let mut props = false;
    // new, rename, delete, properties
    ui.box_begin(0, BOX_H | BOX_XCENTER, 6);
    ui.next_size(-1, 0);
    ui.textbox(ID + 1, Some(t("Name der neuen Ebene")), &mut st.name, 128);
    let name = String::from(st.name.trim());
    let fresh = !name.is_empty() && !rows.iter().any(|r| r.name == name);
    ui.next_flags(if fresh { 0 } else { ST_DISABLED });
    if ui.button(ID + 2, t("Neu…")) & EV_ACT != 0 && fresh {
        rows.push(Row::new(&name));
        st.sel = rows.len() as i32 - 1;
        st.name.clear();
        apply = true;
    }
    ui.box_end();
    let sel = st.sel.max(0) as usize;
    let has = rows.get(sel).is_some();
    ui.box_begin(0, BOX_H | BOX_XCENTER, 6);
    ui.next_flags(if fresh && has { 0 } else { ST_DISABLED });
    if ui.button(ID + 3, t("Umbenennen")) & EV_ACT != 0 && fresh && has {
        rows[sel].name = name.clone();
        st.name.clear();
        apply = true;
    }
    ui.next_flags(if has { 0 } else { ST_DISABLED });
    if ui.button(ID + 4, t("Löschen")) & EV_ACT != 0 && has {
        st.ask = Some(sel);
    }
    ui.box_end();
    // LY-04: asked before
    if let Some(k) = st.ask {
        let lname = rows.get(k).map(|r| r.name.clone()).unwrap_or_default();
        ui.next_size(-1, 0);
        ui.text(TS_BODY | TX_WRAP, &tf("„{}“ löschen? {} Shapes, die auf keiner anderen Ebene liegen, werden mit gelöscht.", &[&lname, &format!("{doomed}")]));
        ui.box_begin(0, BOX_H, 6);
        if ui.button(ID + 6, t("Ebene löschen")) & EV_ACT != 0 {
            if let Some(r) = (k < rows.len()).then(|| rows.remove(k)) {
                deleted.extend(r.ix);
                apply = true;
            }
            st.ask = None;
            st.sel = st.sel.min(rows.len() as i32 - 1).max(0);
        }
        if ui.button(ID + 7, t("Behalten")) & EV_ACT != 0 {
            st.ask = None;
        }
        ui.box_end();
    }
    if rows.is_empty() {
        ui.text(TS_BODY | TX_SECONDARY, t("Diese Seite hat keine Ebenen."));
    } else {
        // a row per layer: its name, its switches as icons (the column's name in the QuickInfo
        // and for screen readers)
        ui.next_size(-1, 0);
        ui.scroll_begin(ID + 8, SC_V);
        for (k, r) in rows.iter_mut().enumerate() {
            let base = ID_ROWS + k as u32 * 16;
            ui.box_begin(0, BOX_H | BOX_XCENTER, 2);
            ui.next_size(-1, 0);
            ui.radio(base, &r.name, &mut st.sel, k as i32);
            ui.tooltip(&r.name);
            for (c, col) in COLUMNS.iter().enumerate() {
                let label = format!("{}: {}", r.name, t(col));
                if icon_toggle(ui, base + 1 + c as u32, &label, ICONS[c], &mut r.flags[c]) {
                    apply = true;
                }
            }
            ui.box_end();
        }
        ui.scroll_end();
        // the chosen row: its shapes, its colour
        let sel = st.sel.clamp(0, rows.len() as i32 - 1) as usize;
        let r = &mut rows[sel];
        ui.text(TS_BODY | TX_SECONDARY, &tf("Shapes auf dieser Ebene: {}", &[&format!("{}", r.count)]));
        ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
        ui.text(TS_BODY, t("Farbe der Ebene"));
        let names: Vec<&str> = COLORS.iter().map(|c| t(c)).collect();
        ui.next_size(140, 0);
        ui.next_flags(if r.flags[6] != 0 { 0 } else { ST_DISABLED });
        let mut c = r.color.clamp(0, 7);
        if ui.combobox(ID + 10, &mut c, &names) & EV_ACT != 0 && c != r.color {
            r.color = c;
            apply = true;
        }
        ui.box_end();
        // LY-05 from the pane
        let ix = r.ix;
        if ui.button(ID + 11, t("Nach Ebene auswählen")) & EV_ACT != 0 {
            select = ix;
        }
        ui.tooltip(t("Alle Shapes der gewählten Ebene auswählen"));
    }
    if ui.button(ID + 5, t("Eigenschaften…")) & EV_ACT != 0 {
        props = true;
    }
    ui.tooltip(crate::commands::label(crate::commands::LAYER_PROPERTIES));
    ui.box_end();
    if apply {
        layers::apply_rows(app, ui, page, &rows, &deleted, t("Ebeneneigenschaften"));
        app.more.panes.layers.made = None;
    }
    if props {
        crate::layers::open_props(app, ui);
    }
    if let Some(ix) = select {
        crate::select_type::select_layers(app, ui, &[ix], false);
    }
}
