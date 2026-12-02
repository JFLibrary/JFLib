// tabs -- (JD22 format, SS-08, TX-10) the tab stops of a shape's text: the text ruler over a
// text being edited and the dialog Text's register Tabstopps
//
//   ruler(app, ui)           every pass while a text is edited (and Textlineal is on): ui.tab_ruler
//                            over the edit box, as wide as the shape's text block (its top edge
//                            on the screen); a click sets a stop of the kind the selector shows,
//                            dragging moves one, dragging it off removes it (each one undo
//                            step), Ctrl + drag at the block's edge moves the ruler's zero (the
//                            numbers only, kept while the text is edited)
//   dialog_load / dialog_page / dialog_apply   the register Tabstopps (Visio's: the stops,
//                            Position, Ausrichtung, Hinzufügen, Ändern, Entfernen, Alle
//                            entfernen, Standard-Tabstopp); OK writes into every shape of the
//                            dialog, one undo step (the other registers' changes are one more,
//                            dlg_text.rs)
//
// The cells (diagram_core::render::tab_stops reads them the same way): the Tabs row the text's
// first tp mark names (none: row 0), made when missing; stop n as Position<n> (inches, shown in
// mm or in) and Alignment<n> (0 left, 1 centre, 2 right, 3 decimal, 4 comma), n from 0 by
// position (as Visio 16 counts them; [MS-VSDX] names them "Position#" / "Alignment#"); own
// cells past the last stop go.  At most MAX stops (FEATURES TX-10:
// ten per paragraph).  DefaultTabStop (Text Block Format) is written as "n mm" / "n in".

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::render::{tab_stops, MAX_TABS};
use diagram_core::{CellAddr, RowKey, SecKey, ShapeRef, SheetRef, TextItem, Unit, Value};
use ui::i18n::t;
use ui::*;

use crate::edit_canvas::shape_of;
use crate::format_cells::{self as fc, F};
use crate::{edit_doc, Diagrammer};

/// the register Tabstopps in the dialog Text
pub(crate) const REGISTER: i32 = 4;
/// the most stops the ruler and the dialog set
pub(crate) const MAX: usize = 10;

const ID: u32 = 0xC480;
const ID_RULER: u32 = 0xC500;

/// the ruler's and the register's state
#[derive(Default)]
pub(crate) struct State {
    /// Textlineal on (off at first, as in Visio; for the session, not saved)
    pub ruler_on: bool,
    ruler: TabRulerState,
    /// the kind a click on the ruler sets
    kind: u8,
    /// the text the zero belongs to (its shape key) and the zero (inches from the block's inner edge)
    zero_key: u64,
    zero: f32,
    dlg: Dlg,
}

/// the register's working values
#[derive(Default, Clone)]
struct Dlg {
    shapes: Vec<ShapeRef>,
    /// (inches from the text block's inner edge, alignment), by position
    stops: Vec<(f64, u32)>,
    stops0: Vec<(f64, u32)>,
    pick: i32,
    /// the Position field (mm or in)
    pos: f64,
    align: i32,
    /// DefaultTabStop (mm or in)
    default: f64,
    default0: f64,
    metric: bool,
}

/// the Tabs row a shape's text uses: its first tp mark (none: 0)
fn row_of(doc: &diagram_core::Document, s: ShapeRef) -> u32 {
    doc.shape(s).and_then(|x| x.text()).and_then(|t| t.items.iter().find_map(|i| if let TextItem::Tp(ix) = i { Some(*ix) } else { None })).unwrap_or(0)
}

/// the stops into the shapes' tab rows, one undo step
fn write(app: &mut Diagrammer, ui: &mut Ui, shapes: &[ShapeRef], stops: &[(f64, u32)], default: Option<f64>) {
    let metric = crate::edit_canvas::metric(app);
    let unit = if metric { Unit::Millimeters } else { Unit::Inches };
    let mut sorted: Vec<(f64, u32)> = stops.iter().copied().filter(|s| s.0.is_finite() && s.0 >= 0.0).collect();
    sorted.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(core::cmp::Ordering::Equal));
    sorted.truncate(MAX);
    let Some(o) = app.opened.as_mut() else { return };
    let rows: Vec<(ShapeRef, u32)> = shapes.iter().map(|&s| (s, row_of(&o.doc, s))).collect();
    let _ = edit_doc::edit(o, t("Tabstopps"), true, |tx, eng| {
        let sk = SecKey::one(tx.intern("Tabs"));
        for &(s, tp) in &rows {
            let sheet = SheetRef::Shape(s);
            let rk = RowKey::Index(tp);
            if !tx.doc().has_row(sheet, sk, rk) {
                tx.add_row(sheet, sk, Some(rk), None)?;
            }
            for (k, &(pos, al)) in sorted.iter().enumerate() {
                let pc = tx.intern(&format!("Position{k}"));
                tx.set_constant(sheet, &CellAddr::row(sk, rk, pc), Value::Num(pos), Some(unit))?;
                let ac = tx.intern(&format!("Alignment{k}"));
                tx.set_constant(sheet, &CellAddr::row(sk, rk, ac), Value::Num(al as f64), None)?;
            }
            // own stops past the new ones go
            for n in 0..=MAX_TABS {
                if n < sorted.len() {
                    continue;
                }
                for name in [format!("Position{n}"), format!("Alignment{n}")] {
                    if let Some(c) = tx.doc().sym(&name) {
                        tx.inherit_cell(sheet, &CellAddr::row(sk, rk, c))?;
                    }
                }
            }
            if let Some(d) = default {
                let a = tx.single("DefaultTabStop");
                tx.set_constant(sheet, &a, Value::Num(d), Some(unit))?;
            }
        }
        let sheets: Vec<SheetRef> = rows.iter().map(|r| SheetRef::Shape(r.0)).collect();
        eng.recalc(tx, &sheets)?;
        Ok(())
    });
    ui.repass();
}

// ---------------------------------------------------------------- the ruler

/// the text ruler over the text being edited (every pass)
pub(crate) fn ruler(app: &mut Diagrammer, ui: &mut Ui) {
    let st = &mut app.more.fmt.tabs;
    let key = match (&app.text, st.ruler_on) {
        (Some(te), true) => te.key,
        _ => {
            st.ruler = TabRulerState::default();
            return;
        }
    };
    let (Some(o), Some(page), Some(geo)) = (app.opened.as_ref(), app.model.page, app.model.geo) else { return };
    let doc = &o.doc;
    let s = shape_of(page, key);
    if doc.shape(s).is_none() {
        return;
    }
    let sheet = SheetRef::Shape(s);
    let n = |c: &str, d: f64| doc.sym(c).and_then(|c| doc.resolve(sheet, &CellAddr::single(c)).num()).filter(|v| v.is_finite()).unwrap_or(d);
    let (w, h) = (n("Width", 0.0), n("Height", 0.0));
    let tw = n("TxtWidth", w);
    let th = n("TxtHeight", h);
    let left = n("TxtPinX", w * 0.5) - n("TxtLocPinX", tw * 0.5);
    let top = n("TxtPinY", h * 0.5) - n("TxtLocPinY", th * 0.5) + th;
    let m = doc.page_xform(s);
    let vp = app.canvas.vp;
    // the stops count from inside the margins (as Visio 16), the ruler lies over that part
    let (ml, mr) = (n("LeftMargin", 0.0).max(0.0), n("RightMargin", 0.0).max(0.0));
    let iw = (tw - ml - mr).max(0.0);
    let a = vp.to_screen(geo.world(m.apply([left + ml, top])));
    let b = vp.to_screen(geo.world(m.apply([left + ml + iw, top])));
    let len = diagram_core::formula::math::sqrt(((b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1])) as f64);
    let paper = iw * geo.scale;
    if !(len > 8.0 && paper > 0.0) {
        return;
    }
    // above the edit box (edit_text.rs: the shape's box, at least 36 DIP high)
    let Some(sh) = app.model.shapes.iter().find(|x| x.key == key) else { return };
    let bb = sh.bx.aabb();
    let (p0, p1) = (vp.to_screen([bb[0], bb[1]]), vp.to_screen([bb[2], bb[3]]));
    let (mut by, bh, minh) = (p0[1] as i32, (p1[1] - p0[1]) as i32, ui.dp(36));
    if bh < minh {
        by -= (minh - bh) / 2;
    }
    let rh = ui.dp(18);
    let x0 = a[0].min(b[0]) as i32 - rh;
    let y0 = (a[1].min(b[1]) as i32).min(by) - rh - ui.dp(2);
    let stops = tab_stops(doc, sheet, row_of(doc, s));
    let marks: Vec<(f32, u8)> = stops.iter().map(|&(p, al)| (p as f32, al as u8)).collect();
    let metric = crate::edit_canvas::metric(app);
    let st = &mut app.more.fmt.tabs;
    if st.zero_key != key {
        st.zero_key = key;
        st.zero = 0.0;
        st.ruler = TabRulerState::default();
    }
    let spec = TabRulerSpec {
        px_per_unit: (len / paper) as f32,
        length: paper as f32,
        zero: st.zero,
        shown_per_unit: if metric { 25.4 } else { 1.0 },
        tabs: &marks,
        kind: st.kind,
        snap: if metric { 0.5 / 25.4 } else { 1.0 / 16.0 },
        max: MAX,
    };
    ui.next_rect_px(x0, y0, rh + len as i32, rh);
    let ev = ui.tab_ruler(ID_RULER, &mut st.ruler, &spec);
    let mut new = stops.clone();
    match ev {
        TabRulerEv::Kind(k) => st.kind = k,
        TabRulerEv::Zero { pos, .. } => st.zero = pos,
        TabRulerEv::Add { pos, kind } => {
            new.push((pos as f64, kind as u32));
            write(app, ui, &[s], &new, None);
        }
        TabRulerEv::Move { index, pos, done: true } if index < new.len() => {
            new[index].0 = pos as f64;
            write(app, ui, &[s], &new, None);
        }
        TabRulerEv::Remove { index } if index < new.len() => {
            new.remove(index);
            write(app, ui, &[s], &new, None);
        }
        _ => {}
    }
}

// ---------------------------------------------------------------- the dialog's register

/// the shapes' first's stops into the register (the dialog Text opens)
pub(crate) fn dialog_load(app: &mut Diagrammer, shapes: &[ShapeRef]) {
    let metric = crate::edit_canvas::metric(app);
    let k = if metric { 25.4 } else { 1.0 };
    let (stops, default) = match (app.opened.as_ref(), shapes.first()) {
        (Some(o), Some(&s)) => {
            let doc = &o.doc;
            let sheet = SheetRef::Shape(s);
            let d = doc.sym("DefaultTabStop").and_then(|c| doc.resolve(sheet, &CellAddr::single(c)).num()).filter(|v| v.is_finite() && *v > 0.0).unwrap_or(0.5);
            (tab_stops(doc, sheet, row_of(doc, s)), d)
        }
        _ => (Vec::new(), 0.5),
    };
    let round = |v: f64| diagram_core::formula::math::round(v * 100.0) / 100.0;
    let default = round(default * k);
    app.more.fmt.tabs.dlg = Dlg { shapes: shapes.to_vec(), stops0: stops.clone(), stops, pick: -1, pos: 0.0, align: 0, default, default0: default, metric };
}

/// the register Tabstopps
pub(crate) fn dialog_page(app: &mut Diagrammer, ui: &mut Ui) {
    let d = &mut app.more.fmt.tabs.dlg;
    let (k, unit) = if d.metric { (25.4, "mm") } else { (1.0, "in") };
    let kinds = [crate::tc("Links|Ausrichtung"), crate::tc("Zentriert|Ausrichtung"), crate::tc("Rechts|Ausrichtung"), t("Dezimal"), t("Komma")];
    ui.text(TS_CAPTION | TX_SECONDARY, t("Tabstopppositionen"));
    let rows: Vec<String> = d.stops.iter().map(|&(p, al)| format!("{} {unit}  ·  {}", fmt_num(p * k), kinds[(al as usize).min(4)])).collect();
    ui.next_size(-1, 120);
    let before = d.pick;
    let (a, b) = ui.list_begin(ID + 0x40, &mut d.pick, rows.len() as i32, 24);
    for i in a..b {
        ui.list_item(i, &rows[i as usize]);
    }
    ui.list_end(&mut d.pick);
    // a stop picked: its values into the fields
    if d.pick != before {
        if let Some(&(p, al)) = d.stops.get(d.pick.max(0) as usize).filter(|_| d.pick >= 0) {
            d.pos = diagram_core::formula::math::round(p * k * 100.0) / 100.0;
            d.align = al as i32;
        }
    }
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    ui.next_size(170, 0);
    ui.text(TS_BODY, t("Tabstoppposition"));
    ui.next_size(100, 0);
    ui.number_box_f(ID + 2, &mut d.pos, &RangeF::new(0.0, 10_000.0, if d.metric { 1.0 } else { 0.1 }, 2, 0));
    ui.text(TS_BODY, unit);
    ui.box_end();
    ui.box_begin(0, BOX_H | BOX_XCENTER, 10);
    ui.next_size(170, 0);
    ui.text(TS_BODY, t("Ausrichtung"));
    for (i, kname) in kinds.iter().enumerate() {
        ui.radio(ID + 3 + i as u32, kname, &mut d.align, i as i32);
    }
    ui.box_end();
    let has = d.pick >= 0 && (d.pick as usize) < d.stops.len();
    let full = d.stops.len() >= MAX;
    ui.box_begin(0, BOX_H, 6);
    let mut act = 0;
    for (n, name, on) in [(1, t("Hinzufügen"), !full), (2, t("Ändern"), has), (3, t("Entfernen"), has), (4, t("Alle entfernen"), !d.stops.is_empty())] {
        ui.next_flags(if on { 0 } else { ST_DISABLED });
        if ui.button(ID + 0x10 + n, name) & EV_ACT != 0 {
            act = n;
        }
    }
    ui.box_end();
    let at = d.pos / k;
    match act {
        1 => {
            d.stops.retain(|s| (s.0 - at).abs() > 1e-6);
            d.stops.push((at, d.align as u32));
        }
        2 if has => d.stops[d.pick as usize] = (at, d.align as u32),
        3 if has => {
            d.stops.remove(d.pick as usize);
            d.pick = -1;
        }
        4 => {
            d.stops.clear();
            d.pick = -1;
        }
        _ => {}
    }
    if act != 0 {
        d.stops.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(core::cmp::Ordering::Equal));
        if act <= 2 {
            d.pick = d.stops.iter().position(|s| (s.0 - at).abs() < 1e-9).map_or(-1, |p| p as i32);
        }
        ui.repass();
    }
    ui.spacer(4);
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    ui.next_size(170, 0);
    ui.text(TS_BODY, t("Standard-Tabstopp"));
    ui.next_size(100, 0);
    // (a lower bound above 0 made the box add it to a typed value: 0 here, positive below)
    ui.number_box_f(ID + 0x20, &mut d.default, &RangeF::new(0.0, 1000.0, if d.metric { 1.0 } else { 0.1 }, 2, 0));
    ui.text(TS_BODY, unit);
    ui.box_end();
}

/// OK: the register's stops into the dialog's shapes when they changed (one undo step)
pub(crate) fn dialog_apply(app: &mut Diagrammer, ui: &mut Ui) {
    let d = app.more.fmt.tabs.dlg.clone();
    let k = if d.metric { 25.4 } else { 1.0 };
    let default = ((d.default - d.default0).abs() > 1e-9 && d.default > 0.0).then_some(d.default / k);
    if d.stops == d.stops0 && default.is_none() {
        return;
    }
    if d.stops == d.stops0 {
        // only the default stop: through format_cells as any other format (F4 repeats it)
        let unit = if d.metric { "mm" } else { "in" };
        fc::set_on(app, ui, t("Tabstopps"), &d.shapes, &[(F::Cell("DefaultTabStop"), format!("{} {unit}", fmt_num(d.default)))]);
        return;
    }
    write(app, ui, &d.shapes, &d.stops, default);
}

fn fmt_num(v: f64) -> String {
    let s = format!("{:.2}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" { String::from("0") } else { String::from(s) }
}
