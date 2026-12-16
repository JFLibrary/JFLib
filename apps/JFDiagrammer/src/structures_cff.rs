// structures_cff -- (JD10) the cross-functional flowchart in the app (ST-05, RK-03): its
// register Funktionsübergreifendes Flussdiagramm and the flowchart a dropped lane brings
//
//   around(tx, eng, src, page, s, lane)   a lane (or phase) dropped outside a flowchart: the
//                                   flowchart around it (pool, lane list, phase list, a phase or
//                                   a lane to go with it), Visio's five shapes
//   new_flowchart(app, ui)          Swimlane on a page without a flowchart: one with two lanes
//                                   and a phase in the middle of the view
//   insert_lane / insert_phase      after the selected lane / phase, else at the end
//   (JD15, ST-05) Bahn davor / danach einfügen   the selected lane's context menu: a lane before
//                                   or after it; menu_states hides both while no lane is selected
//   title, separators, upright labels   the switches of Entwurf (pool / phases / lanes cells)
//   orientation                     new flowcharts horizontal or vertical; (JD52) the selected
//                                   flowchart (else the page's first) turned to the other
//                                   orientation (cff::reorient: its shapes keep their lane, phase
//                                   and place in them, connectors follow), one undo step
//   (JD52, RK-03) Richtung          left to right or right to left (cff::set_direction)
//   (JD52, RK-03) Ränder            the lanes' and phases' margin (msvSDContainerMargin: none,
//                                   2, 4 (the masters'), 8 mm), the lanes then fitted
//   (JD52, RK-03) Formatvorlage     four looks for the lanes and phases (their fill and line as
//                                   cells of their own, User.JFD_CffStyle on the pool): Hell
//                                   (the masters'), Grau, Farbig (the design's accent), Kontur
//   (JD52, RK-03) Seite             a new page after the one shown; with a flowchart on it the
//                                   question whether its lanes come along (Visio's: OK copies the
//                                   bands, Cancel gives an empty page): cff::copy_to
//
// The masters come from the built-in stencil "cff" (stencils/cff): Swimlane, Separator, their
// vertical forms and the hidden CFF Container, Swimlane List, Phase List.  The structure and
// the layout are diagram_core::structure::cff's.

use diagram_core::formula::Engine;
use diagram_core::structure::cff::{lane_master, phase_master};
use diagram_core::structure::{self, cff};
use diagram_core::{Document, EditError, Owner, PageRef, ShapeRef, SheetRef, Transaction, Unit, Value};
use ui::i18n::t;
use ui::*;

use crate::commands::*;
use crate::edit_canvas::{self, key_of};
use crate::edit_doc;
use crate::structures::{self, place_master};
use crate::Diagrammer;

const ID_PAGE_DLG: u32 = 0x7854_0000;

/// (JD52) the margins: none, narrow, medium (the masters'), wide (mm; US: inches)
const MARGINS: [(u32, f64, f64); 4] = [(CFF_MARGIN_0, 0.0, 0.0), (CFF_MARGIN_1, 2.0, 0.08), (CFF_MARGIN_2, 4.0, 0.15), (CFF_MARGIN_3, 8.0, 0.3)];

/// (JD52) the looks: (command, fill, line; None: the masters' cells again, "-": no fill)
const STYLES: [(u32, Option<&str>, Option<&str>); 4] = [
    (CFF_STYLE_1, None, None),
    (CFF_STYLE_2, Some("RGB(237,237,237)"), Some("RGB(110,110,110)")),
    (CFF_STYLE_3, Some("THEMEGUARD(TINT(THEMEVAL(\"AccentColor\"),180))"), Some("THEMEGUARD(THEMEVAL(\"AccentColor\"))")),
    (CFF_STYLE_4, Some("-"), Some("RGB(77,85,96)")),
];

/// whether `id` is a command of the flowchart's register
pub(crate) fn owns(id: u32) -> bool {
    matches!(id, CFF_LANE | CFF_SEPARATOR | CFF_HORIZONTAL | CFF_VERTICAL | CFF_TITLE | CFF_SEPARATORS | CFF_ROTATE | CFF_ORIENTATION)
        || matches!(id, CFF_LANE_BEFORE | CFF_LANE_AFTER)
        || matches!(id, CFF_PAGE | CFF_DIRECTION | CFF_LTR | CFF_RTL | CFF_MARGINS | CFF_STYLE)
        || MARGINS.iter().any(|m| m.0 == id)
        || STYLES.iter().any(|s| s.0 == id)
}

// (JD15, ST-05) whether a lane of a flowchart is selected
fn lane_selected(app: &Diagrammer) -> bool {
    let (Some(o), Some(f)) = (app.opened.as_ref(), current(app)) else { return false };
    let lanes = cff::lanes(&o.doc, &f);
    edit_canvas::selected(app).iter().any(|s| lanes.contains(s))
}

/// (JD15, ST-05) every pass after commands::states: Bahn davor / danach einfügen show in the
/// shape's menu only while a lane is selected
pub(crate) fn menu_states(app: &Diagrammer, ui: &mut Ui) {
    if !lane_selected(app) {
        for id in [CFF_LANE_BEFORE, CFF_LANE_AFTER] {
            ui.cmd_state(id, CF_DISABLED | CF_HIDDEN);
        }
    }
}

// the flowchart of the selection, else the page's first
fn current(app: &Diagrammer) -> Option<cff::Cff> {
    let o = app.opened.as_ref()?;
    let page = app.model.page?;
    let doc = &o.doc;
    edit_canvas::selected(app).into_iter().find_map(|s| cff::find(doc, s)).or_else(|| cff::pools(doc, Owner::Page(page)).into_iter().next())
}

pub(crate) fn available(app: &Diagrammer, id: u32) -> bool {
    match id {
        CFF_LANE | CFF_HORIZONTAL | CFF_VERTICAL | CFF_ORIENTATION | CFF_PAGE => app.opened.is_some(),
        CFF_LANE_BEFORE | CFF_LANE_AFTER => lane_selected(app),
        _ => current(app).is_some(),
    }
}

fn user(doc: &Document, s: ShapeRef, name: &str) -> Option<f64> {
    structure::user_num(doc, s, name)
}

pub(crate) fn checked(app: &Diagrammer, id: u32) -> bool {
    let f = current(app);
    let doc = app.opened.as_ref().map(|o| &o.doc);
    match (id, f, doc) {
        (CFF_HORIZONTAL, Some(f), _) => f.horizontal,
        (CFF_VERTICAL, Some(f), _) => !f.horizontal,
        (CFF_HORIZONTAL, None, _) => !app.structs.cff_vertical,
        (CFF_VERTICAL, None, _) => app.structs.cff_vertical,
        (CFF_TITLE, Some(f), Some(doc)) => user(doc, f.pool, "JFD_HeadingSize").is_some_and(|v| v > 0.0),
        (CFF_SEPARATORS, Some(f), Some(doc)) => cff::phases(doc, &f).iter().any(|&p| user(doc, p, "JFD_HeadingSize").is_some_and(|v| v > 0.0)),
        (CFF_ROTATE, Some(f), Some(doc)) => cff::lanes(doc, &f).first().is_some_and(|&l| user(doc, l, "JFD_LabelUpright").is_some_and(|v| v != 0.0)),
        // (JD52) Richtung, Ränder (the first lane's), Formatvorlage (the pool's mark)
        (CFF_LTR, Some(f), Some(doc)) => !cff::rtl(doc, &f),
        (CFF_RTL, Some(f), Some(doc)) => cff::rtl(doc, &f),
        (_, Some(f), Some(doc)) if MARGINS.iter().any(|m| m.0 == id) => {
            let us = !crate::edit_canvas::metric(app);
            let m = MARGINS.iter().find(|m| m.0 == id).expect("one");
            let want = if us { m.2 } else { m.1 / 25.4 };
            cff::lanes(doc, &f).first().and_then(|&l| user(doc, l, "msvSDContainerMargin")).is_some_and(|v| (v - want).abs() < 1e-3)
        }
        (_, Some(f), Some(doc)) if STYLES.iter().any(|s| s.0 == id) => {
            let k = user(doc, f.pool, "JFD_CffStyle").map_or(1, |v| v as usize).clamp(1, STYLES.len());
            STYLES[k - 1].0 == id
        }
        _ => false,
    }
}

pub(crate) fn run(app: &mut Diagrammer, ui: &mut Ui, id: u32) {
    match id {
        CFF_LANE => insert(app, ui, true, false),
        CFF_SEPARATOR => insert(app, ui, false, false),
        CFF_LANE_BEFORE if lane_selected(app) => insert(app, ui, true, true),
        CFF_LANE_AFTER if lane_selected(app) => insert(app, ui, true, false),
        // (JD52) a flowchart there turns; new ones follow too
        CFF_HORIZONTAL | CFF_VERTICAL => {
            app.structs.cff_vertical = id == CFF_VERTICAL;
            if current(app).is_some_and(|f| f.horizontal != (id == CFF_HORIZONTAL)) {
                reorient(app, ui);
            }
        }
        CFF_ORIENTATION => app.structs.cff_vertical = !app.structs.cff_vertical,
        CFF_DIRECTION | CFF_MARGINS | CFF_STYLE => crate::cmds_shell::open_menu(app, ui, id),
        CFF_LTR | CFF_RTL => direction(app, ui, id == CFF_RTL),
        CFF_PAGE => page(app, ui),
        _ if MARGINS.iter().any(|m| m.0 == id) => margins(app, ui, id),
        _ if STYLES.iter().any(|s| s.0 == id) => style(app, ui, id),
        CFF_TITLE => switch(app, ui, id),
        CFF_SEPARATORS => switch(app, ui, id),
        CFF_ROTATE => switch(app, ui, id),
        _ => {}
    }
    ui.repass();
}

/// the flowchart around a dropped lane (`lane`) or phase `s` that joined none: pool, both
/// lists and the other part (a phase for a lane, a lane for a phase), laid out from the
/// dropped shape's top left corner
pub(crate) fn around(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, s: ShapeRef, lane: bool) -> Result<(), EditError> {
    // the orientation from the dropped shape: a lane's heading on its left is horizontal
    let edge = structure::user_text(tx.doc(), s, "JFD_HeadingEdge").unwrap_or_default();
    // ((JD52) right to left: a lane's heading on its right, a phase's on top all the same)
    let horizontal = if lane { edge.eq_ignore_ascii_case("Left") || edge.eq_ignore_ascii_case("Right") } else { edge.eq_ignore_ascii_case("Top") };
    let b = structure::shape_box(tx.doc(), s);
    build(tx, eng, src, page, [b[0], b[3]], horizontal, if lane { Some(s) } else { None }, if lane { None } else { Some(s) }, 1)
}

// a flowchart from top left corner `at`: the given lane (else `lanes` new ones) and phase (else
// a new one), built by diagram_core (cff::create_with, JD13: the template build tool makes its
// flowcharts the same way); connectors glued to its parts follow
#[allow(clippy::too_many_arguments)]
fn build(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, at: [f64; 2], horizontal: bool, lane: Option<ShapeRef>, phase: Option<ShapeRef>, lanes: usize) -> Result<(), EditError> {
    let f = cff::create_with(tx, eng, src, page, at, horizontal, lane, phase, lanes, 1, crate::stencils::lang())?;
    let mut parts = alloc::vec![f.pool];
    for l in [f.lane_list, f.phase_list].into_iter().flatten() {
        parts.push(l);
        parts.extend(structure::items(tx.doc(), l));
    }
    edit_canvas::follow(tx, eng, Owner::Page(page), &parts)
}

// Swimlane / Trennlinie: after the selected one (before: before it), else at the end; without a
// flowchart a new one
fn insert(app: &mut Diagrammer, ui: &mut Ui, lane: bool, before: bool) {
    let (Some(page), Some(geo)) = (app.model.page, app.model.geo) else { return };
    let f = current(app);
    let sel = edit_canvas::selected(app);
    let vertical = app.structs.cff_vertical;
    let centre = geo.page([app.canvas.vp.cx as f32, app.canvas.vp.cy as f32]);
    let ms = structures::masters(&app.stencils);
    let Some(src) = ms.cff else { return };
    let Some(o) = app.opened.as_mut() else { return };
    let owner = Owner::Page(page);
    let label = if lane { t("Bahn einfügen") } else { t("Trennlinie einfügen") };
    let r = edit_doc::edit(o, label, true, |tx, eng| {
        let Some(f) = f else {
            // a new flowchart: two lanes, a phase
            let at = [centre[0] - 4.0, centre[1] + 2.0];
            build(tx, eng, src, page, at, !vertical, None, None, 2)?;
            return Ok(None);
        };
        let list = if lane { f.lane_list } else { f.phase_list };
        let Some(list) = list else { return Err(EditError::Invalid) };
        let items = structure::items(tx.doc(), list);
        // after the selected item (or the item a selected shape is in)
        let after = sel.iter().find_map(|&s| {
            if let Some(i) = items.iter().position(|&x| x == s) {
                return Some(i);
            }
            let cs = structure::containers_of(tx.doc(), s);
            items.iter().position(|x| cs.contains(x))
        });
        let at = after.map_or(items.len(), |i| if before { i } else { i + 1 });
        let pb = structure::shape_box(tx.doc(), f.pool);
        let name = if lane { lane_master(f.horizontal) } else { phase_master(f.horizontal) };
        let s = place_master(tx, eng, src, name, page, [pb[2], pb[1]])?;
        // the size of its neighbour (a lane as long as the others)
        if let Some(&n) = items.get(after.unwrap_or(items.len().saturating_sub(1))) {
            let nb = structure::shape_box(tx.doc(), n);
            let sb = structure::shape_box(tx.doc(), s);
            let to = [sb[0], sb[3] - (nb[3] - nb[1]), sb[0] + (nb[2] - nb[0]), sb[3]];
            diagram_core::ops::set_frame(tx, eng, s, &diagram_core::ops::Frame::from_box(to))?;
        }
        diagram_core::ops::reorder(tx, &[s], diagram_core::ops::Z::Back)?;
        for p in [list, f.pool] {
            diagram_core::ops::reorder(tx, &[p], diagram_core::ops::Z::Back)?;
        }
        structure::add_members(tx, eng, list, &[s], Some(at))?;
        let moved = cff::layout(tx, eng, &f)?;
        edit_canvas::follow(tx, eng, owner, &moved)?;
        Ok(Some(s))
    });
    if let Ok(Some(s)) = r {
        app.se.select(&[key_of(s)]);
    }
    ui.repass();
}

// Titelleiste / Trennlinien / Bahnbeschriftungen drehen: the cells of the pool, the phases, the
// lanes and phases; then the layout again
fn switch(app: &mut Diagrammer, ui: &mut Ui, id: u32) {
    let Some(f) = current(app) else { return };
    let on = checked(app, id);
    let Some(page) = app.model.page else { return };
    let Some(o) = app.opened.as_mut() else { return };
    let owner = Owner::Page(page);
    let label = crate::commands::label(id);
    let _ = edit_doc::edit(o, label, true, |tx, eng| {
        let doc = tx.doc();
        let (lanes, phases) = (cff::lanes(doc, &f), cff::phases(doc, &f));
        match id {
            CFF_TITLE => heading(tx, eng, f.pool, !on)?,
            CFF_SEPARATORS => {
                for &p in &phases {
                    heading(tx, eng, p, !on)?;
                    // the phase's line goes with its heading
                    let a = tx.single("LinePattern");
                    if on {
                        tx.force_constant(SheetRef::Shape(p), &a, Value::Num(0.0), None)?;
                    } else {
                        tx.inherit_cell(SheetRef::Shape(p), &a)?;
                    }
                }
            }
            _ => {
                for &s in lanes.iter().chain(phases.iter()) {
                    tx.set_user(SheetRef::Shape(s), "JFD_LabelUpright", Value::Num(if on { 0.0 } else { 1.0 }), Some(Unit::Bool))?;
                    eng.recalc(tx, &[SheetRef::Shape(s)])?;
                }
            }
        }
        let moved = cff::layout(tx, eng, &f)?;
        edit_canvas::follow(tx, eng, owner, &moved)
    });
    ui.repass();
}

// a heading shown (the master's size again) or hidden (0)
fn heading(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, show: bool) -> Result<(), EditError> {
    let sheet = SheetRef::Shape(s);
    let Some(a) = structure::user_addr(tx.doc(), "JFD_HeadingSize") else { return Ok(()) };
    if show {
        tx.inherit_cell(sheet, &a)?;
    } else {
        tx.set_user(sheet, "JFD_HeadingSize", Value::Num(0.0), Some(Unit::Millimeters))?;
    }
    eng.recalc(tx, &[sheet])?;
    eng.recalc_cells(tx, &[(sheet, a)])?;
    Ok(())
}

// ---------------------------------------------------------------- (JD52, RK-03) Anordnen, Entwurf, Seite

// Ausrichtung of the flowchart there: rebuilt the other way (cff::reorient), connectors follow
fn reorient(app: &mut Diagrammer, ui: &mut Ui) {
    let Some(f) = current(app) else { return };
    let ms = structures::masters(&app.stencils);
    let Some(src) = ms.cff else { return };
    let Some(o) = app.opened.as_mut() else { return };
    let owner = f.pool.owner;
    let r = edit_doc::edit(o, t("Ausrichtung ändern"), true, |tx, eng| {
        let (nf, moved) = cff::reorient(tx, eng, src, &f, crate::stencils::lang())?;
        let mut parts = alloc::vec![nf.pool];
        for l in [nf.lane_list, nf.phase_list].into_iter().flatten() {
            parts.push(l);
            parts.extend(structure::items(tx.doc(), l));
        }
        parts.extend(moved);
        edit_canvas::follow(tx, eng, owner, &parts)?;
        Ok(nf.pool)
    });
    if let Ok(p) = r {
        app.se.select(&[key_of(p)]);
    }
    ui.repass();
}

// Richtung: left to right or right to left
fn direction(app: &mut Diagrammer, ui: &mut Ui, rtl: bool) {
    let Some(f) = current(app) else { return };
    let Some(o) = app.opened.as_mut() else { return };
    let owner = f.pool.owner;
    let _ = edit_doc::edit(o, t("Richtung ändern"), true, |tx, eng| {
        let moved = cff::set_direction(tx, eng, &f, rtl)?;
        edit_canvas::follow(tx, eng, owner, &moved)
    });
    ui.repass();
}

// Ränder: the lanes' and phases' margin, then the lanes fitted around what they hold
fn margins(app: &mut Diagrammer, ui: &mut Ui, id: u32) {
    let Some(f) = current(app) else { return };
    let Some(m) = MARGINS.iter().find(|m| m.0 == id) else { return };
    let us = !crate::edit_canvas::metric(app);
    let (v, u) = if us { (m.2, Unit::Inches) } else { (m.1 / 25.4, Unit::Millimeters) };
    let Some(o) = app.opened.as_mut() else { return };
    let owner = f.pool.owner;
    let _ = edit_doc::edit(o, t("Rand ändern"), true, |tx, eng| {
        let doc = tx.doc();
        let parts: alloc::vec::Vec<ShapeRef> = cff::lanes(doc, &f).into_iter().chain(cff::phases(doc, &f)).collect();
        for &s in &parts {
            tx.set_user(SheetRef::Shape(s), "msvSDContainerMargin", Value::Num(v), Some(u))?;
        }
        structure::recalc(tx, eng, &parts)?;
        let moved = structure::settle(tx, eng, owner, &parts, false)?;
        edit_canvas::follow(tx, eng, owner, &moved)
    });
    ui.repass();
}

// Formatvorlage: the look of pool, lanes and phases (cells of their own; Hell takes them back)
fn style(app: &mut Diagrammer, ui: &mut Ui, id: u32) {
    let Some(f) = current(app) else { return };
    let Some(k) = STYLES.iter().position(|s| s.0 == id) else { return };
    let (_, fill, line) = STYLES[k];
    let Some(o) = app.opened.as_mut() else { return };
    let _ = edit_doc::edit(o, t("Formatvorlage übernehmen"), true, |tx, eng| {
        let doc = tx.doc();
        // the lanes and phases (the pool's title band keeps its look: its text is light)
        let parts: alloc::vec::Vec<ShapeRef> = cff::lanes(doc, &f).into_iter().chain(cff::phases(doc, &f)).collect();
        apply_style(tx, eng, &parts, fill, line)?;
        tx.set_user(SheetRef::Shape(f.pool), "JFD_CffStyle", Value::Num((k + 1) as f64), None)?;
        structure::recalc(tx, eng, &parts)
    });
    ui.repass();
}

// a look onto shapes: fill and line formulas, None: the master's again
fn apply_style(tx: &mut Transaction, eng: &mut Engine, parts: &[ShapeRef], fill: Option<&str>, line: Option<&str>) -> Result<(), EditError> {
    let (fg, bg, pat, lc) = (tx.single("FillForegnd"), tx.single("FillBkgnd"), tx.single("FillPattern"), tx.single("LineColor"));
    for &s in parts {
        let sheet = SheetRef::Shape(s);
        match fill {
            None => {
                for a in [&fg, &bg, &pat] {
                    tx.inherit_cell(sheet, a)?;
                }
            }
            Some("-") => {
                tx.inherit_cell(sheet, &fg)?;
                tx.inherit_cell(sheet, &bg)?;
                tx.force_constant(sheet, &pat, Value::Num(0.0), None)?;
            }
            Some(c) => {
                tx.set_formula(sheet, &fg, c)?;
                tx.set_formula(sheet, &bg, c)?;
                tx.inherit_cell(sheet, &pat)?;
            }
        }
        match line {
            None => tx.inherit_cell(sheet, &lc)?,
            Some(c) => tx.set_formula(sheet, &lc, c)?,
        }
        eng.recalc(tx, &[sheet])?;
    }
    Ok(())
}

// Einfügen › Seite: with a flowchart on the page shown the question, else a new page
fn page(app: &mut Diagrammer, ui: &mut Ui) {
    if current(app).is_some() {
        app.structs.cff_page.set(1);
    } else {
        crate::pages::new_page(app, ui, CFF_PAGE);
    }
    ui.repass();
}

/// every pass: the question of Einfügen › Seite (Mit Bahnen: the lanes and phases come along,
/// empty; Ohne Bahnen: an empty page)
pub(crate) fn page_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let open = app.structs.cff_page.clone();
    if !ui.dialog_begin(ID_PAGE_DLG, t("Funktionsübergreifendes Flussdiagramm"), &open) {
        return;
    }
    ui.next_size(380, 0);
    ui.text(TS_BODY | TX_WRAP, t("Sollen die Bahnen dieses Blatts auf das neue Blatt übernommen werden?"));
    let r = ui.dialog_buttons(Some(t("Mit Bahnen")), Some(t("Ohne Bahnen")), Some(t("Abbrechen")));
    ui.dialog_end();
    match r {
        DLG_PRIMARY => {
            let (Some(f), Some(o)) = (current(app), app.opened.as_ref()) else { return };
            let at = structure::shape_box(&o.doc, f.pool);
            let ms = structures::masters(&app.stencils);
            let Some(src) = ms.cff else { return };
            // (the stencil lives in the app: a copy for the closure)
            let src = src.clone();
            let lang = crate::stencils::lang();
            crate::pages::new_page_then(app, ui, crate::commands::label(CFF_PAGE), |tx, eng, p| {
                cff::copy_to(tx, eng, &src, &f, p, [at[0], at[3]], lang).map(|_| ())
            });
        }
        DLG_SECONDARY => crate::pages::new_page(app, ui, CFF_PAGE),
        _ => {}
    }
}
