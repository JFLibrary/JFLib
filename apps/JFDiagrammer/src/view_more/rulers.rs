// rulers -- (JD22 view) the rulers' zero point (ZF-21), the rulers and the grid following the page's
// Ruler & Grid cells, the dialog Lineal und Gitternetz (RA-04)
//
//   ruler_zero(app, geo, vertical)  (edit_canvas::ruler) the world coordinate the ruler counts from:
//                                   XRulerOrigin / YRulerOrigin of the page (0: its bottom left corner)
//   ruler_opts(app, vertical)       its subdivisions (XRulerDensity / YRulerDensity: fine 5, normal
//                                   10, coarse 20 DIP between small ticks) and Ctrl + drag for the zero
//                                   point
//   ruler_event(app, ui, ev, vertical)   a ruler's Origin events: the zero point of its axis
//   corner(app, ui, size)           (edit_canvas::canvas) the corner where the rulers meet: Ctrl + drag
//                                   moves both zero points, a double click puts them back to 0
//   grid(app) -> (x, y, origin)     (edit_canvas::canvas) the grid's steps in world units and the
//                                   world point it runs through, from XGridDensity / YGridDensity,
//                                   XGridSpacing / YGridSpacing, XGridOrigin / YGridOrigin
//   open_dialog(app, ui) / frame    RULER_GRID: the dialog (OK writes the cells, one undo step); the
//                                   cross-hair of a zero point being dragged
//
// Visio's rules: the zero point is stored as XRulerOrigin / YRulerOrigin in page coordinates (drawing
// units); moving it changes nothing else -- Größe und Position keeps showing page coordinates
// (pane_sizepos.rs; Annahme, to be checked in Visio).  The dropped zero point snaps to the grid like a
// shape does (Alt: free; Annahme).  A variable grid (XGridDensity fine / normal / coarse) puts a line
// every 16 / 32 / 64 DIP on the screen at round steps of the page's unit, never closer than
// XGridSpacing; a fixed grid (0) a line every XGridSpacing (none given: as fine).  Numbers and
// encodings: the ShapeSheet reference (diagram_core::pagesetup).

use alloc::format;
use alloc::string::String;

use diagram_core::pagesetup::{self, RulerGrid, GRID_COARSE, GRID_FINE, GRID_FIXED, GRID_NORMAL, RULER_COARSE, RULER_FINE, RULER_NORMAL};
use diagram_core::Unit;
use ui::i18n::{self, t};
use ui::*;

use crate::edit_canvas::{self, Geo};
use crate::viewer::DIP;
use crate::Diagrammer;

const ID_CORNER: u32 = super::ID + 0x10;
const ID_DLG: u32 = super::ID + 0x20;

/// the zero point being dragged, the dialog
#[derive(Default)]
pub(crate) struct Rulers {
    /// the world point under the pointer while a zero point is dragged: which axes move
    drag: Option<([f32; 2], [bool; 2])>,
    dlg: Shared<i32>,
    /// the dialog's choices: subdivisions H, V (0 fine .. 2 coarse), grid H, V (0 fine .. 3 fixed)
    kinds: [i32; 4],
    /// zero point H, V, spacing H, V, grid origin H, V as typed
    texts: [String; 6],
    /// the page the dialog was opened for
    page: Option<diagram_core::PageRef>,
    error: bool,
}

// the page shown and its Ruler & Grid cells
fn cells(app: &Diagrammer) -> Option<(diagram_core::PageRef, RulerGrid)> {
    let o = app.opened.as_ref()?;
    let page = o.tabs.get(app.page_index())?.page;
    Some((page, pagesetup::ruler_grid(&o.doc, page)))
}

/// (edit_canvas::ruler) the world coordinate of the ruler's 0
pub(crate) fn ruler_zero(app: &Diagrammer, geo: &Geo, vertical: bool) -> f32 {
    let rg = cells(app).map_or_else(RulerGrid::default, |c| c.1);
    let w = geo.world(rg.ruler_origin);
    if vertical { w[1] } else { w[0] }
}

/// (edit_canvas::ruler) the subdivisions of the ruler, Ctrl + drag for the zero point
pub(crate) fn ruler_opts(app: &Diagrammer, vertical: bool) -> RulerOpts {
    let rg = cells(app).map_or_else(RulerGrid::default, |c| c.1);
    let minor_dip = match rg.ruler_density[vertical as usize] {
        RULER_FINE => 5,
        RULER_COARSE => 20,
        _ => 10,
    };
    RulerOpts { minor_dip, origin_drag: true }
}

/// (edit_canvas::ruler) a ruler's events about the zero point: its own axis moves
pub(crate) fn ruler_event(app: &mut Diagrammer, ui: &mut Ui, ev: RulerEv, vertical: bool) {
    let axes = if vertical { [false, true] } else { [true, false] };
    origin_event(app, ui, ev, axes);
}

/// (edit_canvas::canvas) the corner of the rulers, `size` DIP square
pub(crate) fn corner(app: &mut Diagrammer, ui: &mut Ui, size: i32) {
    let vp = app.canvas.vp;
    let opts = RulerOpts { origin_drag: app.opened.is_some(), ..RulerOpts::default() };
    ui.next_size(size, size);
    let ev = ui.ruler_corner(ID_CORNER, &vp, &opts);
    ui.tooltip(t("Strg+Ziehen verschiebt den Nullpunkt der Lineale, ein Doppelklick setzt ihn zurück."));
    origin_event(app, ui, ev, [true, true]);
}

// a drag of the zero point (axes: x, y) or the corner's double click
fn origin_event(app: &mut Diagrammer, ui: &mut Ui, ev: RulerEv, axes: [bool; 2]) {
    match ev {
        RulerEv::Origin { at, done: false } => app.more.view.rulers.drag = Some((at, axes)),
        RulerEv::Origin { at, done: true } => {
            app.more.view.rulers.drag = None;
            // onto the grid like a shape (Alt: free)
            let at = if app.canvas.snap && ui.mods() & MOD_ALT == 0 { app.canvas.grid_snap(at) } else { at };
            let Some(geo) = app.model.geo else { return };
            let p = geo.page(at);
            set_origin(app, ui, [axes[0].then_some(p[0]), axes[1].then_some(p[1])]);
        }
        RulerEv::OriginCancel => app.more.view.rulers.drag = None,
        RulerEv::OriginReset => set_origin(app, ui, [Some(0.0), Some(0.0)]),
        _ => {}
    }
}

// the zero point of the axes given (page coordinates), one undo step
fn set_origin(app: &mut Diagrammer, ui: &mut Ui, to: [Option<f64>; 2]) {
    let Some((page, mut rg)) = cells(app) else { return };
    for k in 0..2 {
        if let Some(v) = to[k] {
            rg.ruler_origin[k] = v;
        }
    }
    write(app, ui, page, &rg, t("Nullpunkt der Lineale"));
}

// the cells into the page (the lengths in the page's unit), one undo step
fn write(app: &mut Diagrammer, ui: &mut Ui, page: diagram_core::PageRef, rg: &RulerGrid, label: &str) {
    let unit = if edit_canvas::metric(app) { Unit::Millimeters } else { Unit::Inches };
    let Some(o) = app.opened.as_mut() else { return };
    let r = crate::edit_doc::edit(o, label, true, |tx, eng| pagesetup::set_ruler_grid(tx, eng, page, rg, unit));
    if let Err(e) = r {
        app.error = Some((String::from(t("Lineal und Gitternetz lassen sich nicht ändern.")), format!("{e:?}")));
    }
    ui.repass();
}

/// (edit_canvas::canvas) the grid: steps across and down in world units, the world point it runs
/// through
pub(crate) fn grid(app: &Diagrammer) -> (f32, f32, [f32; 2]) {
    let Some(geo) = app.model.geo else { return (16.0, 0.0, [0.0; 2]) };
    let rg = cells(app).map_or_else(RulerGrid::default, |c| c.1);
    let metric = edit_canvas::metric(app);
    // world units per drawing unit (mm or inch), per drawing inch
    let per_inch = DIP * geo.scale;
    let unit = if metric { per_inch / 25.4 } else { per_inch };
    let zoom = app.canvas.vp.zoom.max(0.1) as f64;
    let steps: &[f64] = if metric { &[0.5, 1.0, 2.0, 2.5, 5.0, 10.0, 20.0, 25.0, 50.0, 100.0, 200.0, 500.0, 1000.0] } else { &[1.0 / 32.0, 1.0 / 16.0, 0.125, 0.25, 0.5, 1.0, 2.0, 4.0, 6.0, 12.0, 24.0, 60.0, 120.0] };
    let axis = |k: usize| -> f64 {
        let spacing = rg.grid_spacing[k] * per_inch;
        if rg.grid_density[k] == GRID_FIXED && spacing > 0.0 {
            return spacing;
        }
        let px = match rg.grid_density[k] {
            GRID_NORMAL => 32.0,
            GRID_COARSE => 64.0,
            _ => 16.0,
        };
        let want = (px / zoom).max(spacing);
        steps.iter().map(|s| s * unit).find(|&s| s >= want).unwrap_or_else(|| (steps[steps.len() - 1] * unit).max(want))
    };
    let (gx, gy) = (axis(0), axis(1));
    // the world point of the grid origin, moved by whole steps next to the world's 0 (in f64: the
    // page's bottom left corner of an A4 page lies on the same lines as its top left corner, and
    // snapping there stays exactly where it was)
    let wo = [rg.grid_origin[0] * per_inch, (geo.h - rg.grid_origin[1] * geo.scale) * DIP];
    let near = |o: f64, g: f64| -> f32 {
        if !(g > 0.0) {
            return 0.0;
        }
        let k = o / g;
        let r = o - (if k >= 0.0 { (k + 0.5) as i64 } else { (k - 0.5) as i64 }) as f64 * g;
        if r.abs() < 1e-9 { 0.0 } else { r as f32 }
    };
    let o = [near(wo[0], gx), near(wo[1], gy)];
    let (gx32, gy32) = (gx as f32, gy as f32);
    (gx32, if (gy - gx).abs() < 1e-9 { 0.0 } else { gy32 }, o)
}

/// once a pass: the cross-hair of a zero point being dragged, the dialog
pub(crate) fn frame(app: &mut Diagrammer, ui: &mut Ui) {
    if let Some((at, axes)) = app.more.view.rulers.drag {
        if app.view_rulers && app.opened.is_some() {
            let vp = app.canvas.vp;
            let r = vp.rect;
            let wr = vp.world_rect();
            ui.clip_push(r[0], r[1], r[2], r[3]);
            ui.draw_color(ui.color(T_ACCENT) | 0xFF00_0000);
            let w = (ui.hair().max(1) * 256) as i32;
            let mut line = |a: [f32; 2], b: [f32; 2]| {
                let (a, b) = (vp.to_screen(a), vp.to_screen(b));
                ui.draw_line((a[0] * 256.0) as i32, (a[1] * 256.0) as i32, (b[0] * 256.0) as i32, (b[1] * 256.0) as i32, w);
            };
            if axes[0] {
                line([at[0], wr[1]], [at[0], wr[3]]);
            }
            if axes[1] {
                line([wr[0], at[1]], [wr[2], at[1]]);
            }
            ui.clip_pop();
        } else {
            app.more.view.rulers.drag = None;
        }
    }
    dialog(app, ui);
}

// ------------------------------------------------------------------ Lineal und Gitternetz (RA-04)

// the choices of the dialog (Visio's order) and the cells' values they stand for
// i18n
const RULER_KINDS: [&str; 3] = ["Fein", "Normal", "Grob"];
const RULER_VALUES: [u32; 3] = [RULER_FINE, RULER_NORMAL, RULER_COARSE];
// i18n
const GRID_KINDS: [&str; 4] = ["Fein", "Normal", "Grob", "Fest"];
const GRID_VALUES: [u32; 4] = [GRID_FINE, GRID_NORMAL, GRID_COARSE, GRID_FIXED];

// a length (inches) in the page's unit for a field
fn length(v: f64, metric: bool) -> String {
    let s = if metric { format!("{:.2}", v * 25.4) } else { format!("{:.3}", v) };
    let s = if s.contains('.') { String::from(s.trim_end_matches('0').trim_end_matches('.')) } else { s };
    let s = if s == "-0" { String::from("0") } else { s };
    let dec = i18n::locale().decimal();
    format!("{} {}", s.replace('.', dec.encode_utf8(&mut [0; 4])), if metric { "mm" } else { "in" })
}

/// RULER_GRID (the launcher of Ansicht › Anzeigen): the page's values in the dialog
pub(crate) fn open_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let Some((page, rg)) = cells(app) else { return };
    let metric = edit_canvas::metric(app);
    let st = &mut app.more.view.rulers;
    let rk = |v: u32| RULER_VALUES.iter().position(|&x| x == v).unwrap_or(1) as i32;
    let gk = |v: u32| GRID_VALUES.iter().position(|&x| x == v).unwrap_or(0) as i32;
    st.kinds = [rk(rg.ruler_density[0]), rk(rg.ruler_density[1]), gk(rg.grid_density[0]), gk(rg.grid_density[1])];
    st.texts = [
        length(rg.ruler_origin[0], metric),
        length(rg.ruler_origin[1], metric),
        length(rg.grid_spacing[0], metric),
        length(rg.grid_spacing[1], metric),
        length(rg.grid_origin[0], metric),
        length(rg.grid_origin[1], metric),
    ];
    st.page = Some(page);
    st.error = false;
    st.dlg.set(1);
    ui.repass();
}

// a row of the dialog: its label, then the horizontal and the vertical control
fn row_label(ui: &mut Ui, label: &str) {
    ui.next_size(150, 0);
    ui.text(TS_BODY, label);
}

// every pass while the dialog is open
fn dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let dlg = app.more.view.rulers.dlg.clone();
    if !ui.dialog_begin(ID_DLG, t("Lineal und Gitternetz"), &dlg) {
        return;
    }
    let ruler_kinds: alloc::vec::Vec<&str> = RULER_KINDS.iter().map(|s| t(s)).collect();
    let grid_kinds: alloc::vec::Vec<&str> = GRID_KINDS.iter().map(|s| t(s)).collect();
    let st = &mut app.more.view.rulers;
    ui.next_size(460, 0);
    ui.box_begin(ID_DLG + 1, BOX_V, 6);
    // the column heads
    ui.box_begin(0, BOX_H, 8);
    row_label(ui, "");
    for h in [t("Horizontal"), t("Vertikal")] {
        ui.next_size(140, 0);
        ui.text(TS_BODY_STRONG, h);
    }
    ui.box_end();
    ui.text(TS_BODY_STRONG, t("Lineal"));
    let combo_row = |ui: &mut Ui, id: u32, label: &str, kinds: &mut [i32], list: &[&str]| {
        ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
        row_label(ui, label);
        for (k, v) in kinds.iter_mut().enumerate() {
            ui.next_size(140, 0);
            ui.combobox(id + k as u32, v, list);
            ui.tooltip(&format!("{}: {}", label, if k == 0 { t("Horizontal") } else { t("Vertikal") }));
        }
        ui.box_end();
    };
    let text_row = |ui: &mut Ui, id: u32, label: &str, texts: &mut [String]| {
        ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
        row_label(ui, label);
        for (k, s) in texts.iter_mut().enumerate() {
            ui.next_size(140, 0);
            ui.textbox(id + k as u32, None, s, 32);
            ui.tooltip(&format!("{}: {}", label, if k == 0 { t("Horizontal") } else { t("Vertikal") }));
        }
        ui.box_end();
    };
    combo_row(ui, ID_DLG + 0x10, t("Unterteilungen"), &mut st.kinds[0..2], &ruler_kinds);
    text_row(ui, ID_DLG + 0x12, t("Nullpunkt"), &mut st.texts[0..2]);
    ui.separator();
    ui.text(TS_BODY_STRONG, t("Gitternetz"));
    combo_row(ui, ID_DLG + 0x14, t("Rasterabstand"), &mut st.kinds[2..4], &grid_kinds);
    text_row(ui, ID_DLG + 0x16, t("Mindestabstand"), &mut st.texts[2..4]);
    text_row(ui, ID_DLG + 0x18, t("Ursprung"), &mut st.texts[4..6]);
    if st.error {
        ui.text(TS_BODY | TX_WRAP | TX_ACCENT, t("Ein Wert ist keine Länge."));
    }
    ui.box_end();
    let r = ui.dialog_buttons(Some(t("OK")), None, Some(t("Abbrechen")));
    ui.dialog_end();
    if r == DLG_PRIMARY {
        if !apply(app, ui) {
            // (dialog_buttons closed it) open again with the note
            app.more.view.rulers.error = true;
            app.more.view.rulers.dlg.set(1);
            ui.repass();
            return;
        }
    }
    if r != DLG_NONE {
        app.more.view.rulers.dlg.set(0);
        ui.repass();
    }
}

// OK: the choices into the page's cells (one undo step) -> false when a length does not parse
fn apply(app: &mut Diagrammer, ui: &mut Ui) -> bool {
    let metric = edit_canvas::metric(app);
    let st = &app.more.view.rulers;
    let Some(page) = st.page else { return true };
    let mut v = [0.0f64; 6];
    for (k, s) in st.texts.iter().enumerate() {
        match crate::pane_sizepos::parse(s, false, metric) {
            Some((x, u)) => v[k] = u.to_internal(x),
            None => return false,
        }
    }
    let kind = |k: usize, vals: &[u32]| vals[(st.kinds[k].max(0) as usize).min(vals.len() - 1)];
    let rg = RulerGrid {
        ruler_density: [kind(0, &RULER_VALUES), kind(1, &RULER_VALUES)],
        ruler_origin: [v[0], v[1]],
        grid_density: [kind(2, &GRID_VALUES), kind(3, &GRID_VALUES)],
        grid_spacing: [v[2].max(0.0), v[3].max(0.0)],
        grid_origin: [v[4], v[5]],
    };
    write(app, ui, page, &rg, t("Lineal und Gitternetz"));
    true
}
