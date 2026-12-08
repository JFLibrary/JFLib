// plan_register -- (JD51, RK-12) the register Plan of the building plans (Visio 16 shows it in
// drawings of its floor, home, office, electrical, HVAC, plumbing, ceiling, plant and security
// plan templates: Plan › In Wände konvertieren, Anzeigeoptionen) and the walls' own entries of the
// shape menu (Bemaßung hinzufügen, Führungslinie hinzufügen, In Wände konvertieren, Anzeigeoptionen
// festlegen) -- own dialogs on diagram_core::plan
//
//   PlanState                the dialogs' fields
//   has_plan(app)            the register shows: the drawing's template brought it (User.JFD_
//                            Registers "plan"), Visio made the drawing from one of its building
//                            plan templates (template::visio_registers), or the page shown has
//                            walls (User.JFD_WallAxis of the walls stencil)
//   owns / available / run / menu_states / dialogs   the commands PLAN_* (commands.rs)
//
// In Wände konvertieren: the selected shapes that are no walls, openings or guides become walls of
// the wall master chosen (the 1-D masters with a wall axis of the drawing and of the open
// stencils): one wall on each straight edge of their outlines (plan::wall_edges; an edge two
// shapes share once, arcs left out), the walls joined at their ends like dropped ones
// (plan::docked).  Options: an aligned dimension along each new wall (the walls stencil's
// "Dimension", its line beside the wall), a guide on each wall's axis; the shapes themselves
// deleted, kept, or (rectangles only) replaced by an area (walls stencil "Area" in its frame).
// One undo step.
//
// Anzeigeoptionen: how the plan's parts are drawn on every page of the drawing: walls, rooms and
// pillars filled, hatched or as an outline (their shape data Darstellung, Prop.Display, set to
// INDEX(k,Prop.Display.Format) as the masters do), the leaves and swings of doors shown or hidden
// (the door's geometry section with the arc, its NoShow).  One undo step.
//
// Not as in Visio: our walls lie centred on their axis, so Wachstumsrichtung wechseln and Wand an
// Referenzlinie spiegeln have no counterpart; Visio's door components (frame, header, threshold
// ...) are not parts of our doors.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::{math, Engine};
use diagram_core::tools::dimension::{self, Kind};
use diagram_core::{dock, glue, instance, ops, plan, structure, CellAddr, Document, EditError, MasterRef, Owner, PageRef, RowKey, SecKey, ShapeKind, ShapeRef, SheetRef, Transaction, Value};
use ui::i18n::{t, tf};
use ui::*;

use crate::commands::*;
use crate::edit_canvas::{self, key_of};
use crate::{edit_doc, structures, Diagrammer};

const ID_WALLS: u32 = 0x7F10_0000;
const ID_DISP: u32 = 0x7F11_0000;

/// how near on paper an edge's end must come to another wall to join it (as plan_ui's drop)
const REACH_PAPER: f64 = 4.0 / 25.4;
/// the shortest edge that becomes a wall, on paper
const MIN_PAPER: f64 = 1.0 / 25.4;
/// the dimension line's clearance from the wall's face, on paper
const CLEAR_PAPER: f64 = 6.0 / 25.4;

// i18n
const ORIGINALS: [&str; 3] = ["Löschen", "Behalten", "Durch eine Fläche ersetzen (Rechtecke)"];
// i18n
const DISPLAYS: [&str; 4] = ["Wie bisher", "Gefüllt", "Schraffiert", "Umriss"];

/// where a wall master comes from
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Src {
    /// the drawing's own master
    Doc(MasterRef),
    /// a master of a loaded stencil (its panel key)
    Stencil(u32, MasterRef),
}

/// the dialogs' state
#[derive(Default)]
pub(crate) struct PlanState {
    // In Wände konvertieren
    walls: Shared<i32>,
    w_shapes: Vec<ShapeRef>,
    w_masters: Vec<(String, Src)>,
    w_pick: i32,
    w_dims: i32,
    w_guides: i32,
    w_orig: i32,
    w_err: String,
    // Anzeigeoptionen
    disp: Shared<i32>,
    d_walls: i32,
    d_leaves: i32,
    d_err: String,
}

// ---------------------------------------------------------------- what the register sees

fn page_doc(app: &Diagrammer) -> Option<(&Document, Owner)> {
    let page = app.model.page?;
    Some((&app.opened.as_ref()?.doc, Owner::Page(page)))
}

// a wall of a building (not an air duct: dock kind 0)
fn is_wall(doc: &Document, s: ShapeRef) -> bool {
    plan::axis_section(doc, s).is_some() && plan::dock_kind(doc, s) == 0.0
}

/// whether the register Plan of the building plans shows
pub(crate) fn has_plan(app: &Diagrammer) -> bool {
    if crate::templates::has_register(app, "space_plan") {
        return false;
    }
    crate::templates::has_register(app, "plan") || page_doc(app).is_some_and(|(doc, owner)| doc.top_shapes(owner).any(|s| is_wall(doc, s)))
}

/// whether `id` is one of the register's commands
pub(crate) fn owns(id: u32) -> bool {
    (PLAN_TO_WALLS..=PLAN_DISPLAY_SHAPE).contains(&id)
}

// the selected shapes In Wände konvertieren takes: no walls, openings, guides
fn convertible(app: &Diagrammer) -> Vec<ShapeRef> {
    let Some((doc, _)) = page_doc(app) else { return Vec::new() };
    edit_canvas::selected(app)
        .into_iter()
        .filter(|&s| {
            doc.shape(s).is_some_and(|x| x.header().kind != ShapeKind::Guide)
                && plan::axis_section(doc, s).is_none()
                && plan::opening_kind(doc, s).is_none()
                && !plan::wall_edges(doc, &[s], 1e-6, 1e-9).is_empty()
        })
        .collect()
}

fn selected_walls(app: &Diagrammer) -> Vec<ShapeRef> {
    let Some((doc, _)) = page_doc(app) else { return Vec::new() };
    edit_canvas::selected(app).into_iter().filter(|&s| is_wall(doc, s) && glue::is_one_d(doc, s)).collect()
}

/// when a command can run
pub(crate) fn available(app: &Diagrammer, id: u32) -> bool {
    if !owns(id) {
        return true;
    }
    if page_doc(app).is_none() {
        return false;
    }
    match id {
        PLAN_TO_WALLS => !convertible(app).is_empty(),
        PLAN_DIMENSION | PLAN_GUIDE => !selected_walls(app).is_empty(),
        PLAN_DISPLAY => true,
        PLAN_DISPLAY_SHAPE => {
            let Some((doc, _)) = page_doc(app) else { return false };
            edit_canvas::selected(app).iter().any(|&s| is_wall(doc, s) || plan::opening_kind(doc, s).is_some())
        }
        _ => false,
    }
}

/// every pass after commands::states: the shape menu's plan entries only where they apply
pub(crate) fn menu_states(app: &Diagrammer, ui: &mut Ui) {
    let plan = has_plan(app) || crate::templates::has_register(app, "space_plan");
    for id in [PLAN_DIMENSION, PLAN_GUIDE, PLAN_DISPLAY_SHAPE] {
        if !available(app, id) {
            ui.cmd_state(id, CF_DISABLED | CF_HIDDEN);
        }
    }
    if !plan || !available(app, PLAN_TO_WALLS) {
        ui.cmd_state(PLAN_TO_WALLS, CF_DISABLED | CF_HIDDEN);
    }
}

// ---------------------------------------------------------------- commands

/// run a command of the register
pub(crate) fn run(app: &mut Diagrammer, ui: &mut Ui, id: u32) {
    match id {
        PLAN_TO_WALLS => open_walls(app),
        PLAN_DISPLAY | PLAN_DISPLAY_SHAPE => open_display(app),
        PLAN_DIMENSION => dimensions(app),
        PLAN_GUIDE => guides(app),
        _ => {}
    }
    ui.repass();
}

// the wall masters: the drawing's own 1-D masters with a wall axis, then the open stencils' ones
// not in the drawing, by their names in the app's language
fn wall_masters(app: &Diagrammer) -> Vec<(String, Src)> {
    let lang = crate::stencils::lang();
    let mut out: Vec<(String, Src)> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let fits = |doc: &Document, m: MasterRef| doc.top_shapes(Owner::Master(m)).next().is_some_and(|s| is_wall(doc, s) && glue::is_one_d(doc, s));
    if let Some(o) = app.opened.as_ref() {
        let doc = &o.doc;
        for m in doc.masters() {
            if !fits(doc, m) {
                continue;
            }
            let Some(ms) = doc.master(m) else { continue };
            let nu = ms.header.name_u.map(|n| String::from(doc.str(n))).unwrap_or_default();
            let name = ms.header.name.or(ms.header.name_u).map(|n| String::from(doc.str(n))).unwrap_or_default();
            seen.push(nu.to_lowercase());
            out.push((name, Src::Doc(m)));
        }
    }
    for l in &app.stencils.loaded {
        for e in &l.entries {
            if !fits(&l.doc, e.master) || seen.contains(&e.texts.name_u.to_lowercase()) {
                continue;
            }
            seen.push(e.texts.name_u.to_lowercase());
            out.push((String::from(e.texts.name(lang)), Src::Stencil(l.key, e.master)));
        }
    }
    out
}

fn open_walls(app: &mut Diagrammer) {
    let shapes = convertible(app);
    if shapes.is_empty() {
        app.error = Some((String::from(t("In Wände konvertieren")), String::from(t("Wählen Sie die Shapes aus, aus deren Umriss Wände werden sollen."))));
        return;
    }
    let masters = wall_masters(app);
    if masters.is_empty() {
        app.error = Some((String::from(t("In Wände konvertieren")), String::from(t("Es gibt keine Wand: Öffnen Sie die Schablone Wände, Türen und Fenster."))));
        return;
    }
    let s = &mut app.plan;
    // the plain wall first, when there is one
    s.w_pick = masters.iter().position(|(_, src)| matches!(src, Src::Doc(_) | Src::Stencil(..))).unwrap_or(0) as i32;
    s.w_masters = masters;
    s.w_shapes = shapes;
    s.w_err.clear();
    s.walls.set(1);
}

// a wall master placed on the page at `at` (computed)
fn place_wall(tx: &mut Transaction, eng: &mut Engine, st: &crate::stencils::Stencils, page: PageRef, src: Src, at: [f64; 2]) -> Result<ShapeRef, EditError> {
    let m = match src {
        Src::Doc(m) => m,
        Src::Stencil(key, m) => {
            let l = st.loaded.iter().find(|l| l.key == key).ok_or(EditError::NoMaster)?;
            instance::import_master(tx, &l.doc, m)?
        }
    };
    let s = instance::place(tx, page, m, at[0], at[1], crate::stencils::lang())?;
    eng.recalc(tx, &tree(tx.doc(), s))?;
    Ok(s)
}

fn tree(doc: &Document, s: ShapeRef) -> Vec<SheetRef> {
    let mut out = Vec::new();
    let mut stack = alloc::vec![s];
    while let Some(c) = stack.pop() {
        out.push(SheetRef::Shape(c));
        if let Some(sh) = doc.shape(c) {
            stack.extend(sh.children());
        }
    }
    out
}

// a master of the open built-in stencil `file` (or the drawing's own of that name)
fn builtin_master(tx: &mut Transaction, eng: &mut Engine, st: &crate::stencils::Stencils, file: &str, nu: &str, page: PageRef, at: [f64; 2]) -> Result<ShapeRef, EditError> {
    if let Some(m) = structures::master_in(tx.doc(), nu) {
        let s = instance::place(tx, page, m, at[0], at[1], crate::stencils::lang())?;
        eng.recalc(tx, &tree(tx.doc(), s))?;
        return Ok(s);
    }
    let src = st
        .loaded
        .iter()
        .find(|l| matches!(l.origin, crate::stencils::Origin::Builtin(k) if crate::stencils::BUILTIN.get(k).is_some_and(|b| b.file == file)))
        .map(|l| &l.doc)
        .ok_or(EditError::NoMaster)?;
    structures::place_master(tx, eng, src, nu, page, at)
}

// an aligned dimension along wall `w`, its line beside the wall's right face (seen from its begin)
fn dimension_along(tx: &mut Transaction, eng: &mut Engine, st: &crate::stencils::Stencils, page: PageRef, w: ShapeRef, clear: f64) -> Result<ShapeRef, EditError> {
    let (a, b) = glue::ends(tx.doc(), w).ok_or(EditError::Invalid)?;
    let mid = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
    let d = builtin_master(tx, eng, st, "walls", "Dimension", page, mid)?;
    let (ba, bb) = dimension::of_shape(tx.doc(), w, Kind::Aligned);
    dimension::place(tx, eng, d, Kind::Aligned, &ba, &bb, 0.0)?;
    // the line: half the wall's thickness and the clearance to the right of begin -> end
    let half = plan::thickness(tx.doc(), w).unwrap_or(0.0) * 0.5;
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = math::sqrt(dx * dx + dy * dy).max(1e-12);
    let right = [dy / len, -dx / len];
    let (pa, _) = glue::ends(tx.doc(), d).ok_or(EditError::Invalid)?;
    let line = ops::controls(tx.doc(), d).into_iter().find(|c| c.name.eq_ignore_ascii_case("Line"));
    if let Some(c) = line {
        // the dimension runs from its begin; its local y points to the left of that direction:
        // put the line where the right face plus the clearance is
        let to = [mid[0] + right[0] * (half + clear), mid[1] + right[1] * (half + clear)];
        let _ = pa;
        ops::set_control(tx, eng, d, c.row, to)?;
    }
    Ok(d)
}

// a guide on wall `w`'s axis
fn guide_along(tx: &mut Transaction, doc_style: Option<u32>, page: PageRef, w: ShapeRef) -> Result<ShapeRef, EditError> {
    let (a, b) = glue::ends(tx.doc(), w).ok_or(EditError::Invalid)?;
    let angle = math::atan2(b[1] - a[1], b[0] - a[0]);
    edit_canvas::new_guide(tx, page, a, angle, doc_style)
}

// whether shape `s` is a rectangle in its own frame: its straight edges run along its box
fn is_rectangle(doc: &Document, s: ShapeRef, tol: f64) -> bool {
    let edges = plan::wall_edges(doc, &[s], tol, tol);
    if edges.len() != 4 {
        return false;
    }
    let f = ops::frame(doc, s);
    let corners = [f.at([0.0, 0.0]), f.at([f.w, 0.0]), f.at([f.w, f.h]), f.at([0.0, f.h])];
    let near = |p: [f64; 2]| corners.iter().any(|c| (c[0] - p[0]).abs() <= tol && (c[1] - p[1]).abs() <= tol);
    edges.iter().all(|e| near(e[0]) && near(e[1]))
}

// In Wände konvertieren
fn walls_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    if app.plan.walls.get() == 0 {
        return;
    }
    let open = app.plan.walls.clone();
    if !ui.dialog_begin(ID_WALLS, t("In Wände konvertieren"), &open) {
        return;
    }
    let owned: Vec<String> = app.plan.w_masters.iter().map(|(n, _)| n.clone()).collect();
    let names: Vec<&str> = owned.iter().map(String::as_str).collect();
    let originals: Vec<&str> = ORIGINALS.iter().map(|s| t(s)).collect();
    let s = &mut app.plan;
    ui.next_size(420, 0);
    ui.box_begin(ID_WALLS + 1, BOX_V, 6);
    ui.next_size(420, 0);
    ui.text(TS_BODY | TX_WRAP, t("Aus den Umrissen der ausgewählten Shapes werden Wände: eine auf jeder geraden Kante."));
    combo(ui, ID_WALLS + 2, t("Wand"), &mut s.w_pick, &names);
    ui.checkbox(ID_WALLS + 3, t("Jede Wand bemaßen"), &mut s.w_dims);
    ui.checkbox(ID_WALLS + 4, t("Führungslinie auf jeder Wandachse"), &mut s.w_guides);
    combo(ui, ID_WALLS + 5, t("Die Shapes selbst"), &mut s.w_orig, &originals);
    if !s.w_err.is_empty() {
        ui.next_size(420, 0);
        ui.text(TS_BODY | TX_WRAP, &s.w_err);
    }
    ui.box_end();
    match buttons(ui, &open) {
        Some(true) => {}
        _ => return,
    }
    let (Some(page), Some(geo)) = (app.model.page, app.model.geo) else { return };
    let scale = geo.scale.max(1e-9);
    let owner = Owner::Page(page);
    let s = &app.plan;
    let Some(&(_, src)) = s.w_masters.get(s.w_pick.max(0) as usize) else { return };
    let (shapes, dims, guides, orig) = (s.w_shapes.clone(), s.w_dims != 0, s.w_guides != 0, s.w_orig);
    let st = &app.stencils;
    let Some(o) = app.opened.as_mut() else { return };
    let style = o.doc.settings.default_guide_style;
    let r = edit_doc::edit(o, t("In Wände konvertieren"), true, |tx, eng| {
        let tol = MIN_PAPER / scale * 0.1;
        let edges = plan::wall_edges(tx.doc(), &shapes, MIN_PAPER / scale, tol);
        if edges.is_empty() {
            return Err(EditError::Invalid);
        }
        // the areas first (they lie under the walls), from the rectangles' frames
        let mut areas = Vec::new();
        if orig == 2 {
            for &sh in &shapes {
                if is_rectangle(tx.doc(), sh, tol) {
                    let f = ops::frame(tx.doc(), sh);
                    let a = builtin_master(tx, eng, st, "walls", "Area", page, f.centre())?;
                    ops::set_frame(tx, eng, a, &f)?;
                    areas.push(sh);
                }
            }
        }
        let mut walls = Vec::new();
        for e in &edges {
            let mid = [(e[0][0] + e[1][0]) * 0.5, (e[0][1] + e[1][1]) * 0.5];
            let w = place_wall(tx, eng, st, page, src, mid)?;
            plan::lay_wall(tx, eng, w, e[0], e[1])?;
            walls.push(w);
        }
        let reach = dock::reach(tx.doc(), owner, REACH_PAPER);
        plan::docked(tx, eng, owner, &walls, reach)?;
        edit_canvas::follow(tx, eng, owner, &walls)?;
        if dims {
            for &w in &walls {
                dimension_along(tx, eng, st, page, w, CLEAR_PAPER / scale)?;
            }
        }
        if guides {
            for &w in &walls {
                guide_along(tx, style, page, w)?;
            }
        }
        // the shapes themselves: deleted, kept, the rectangles replaced by their areas
        let gone: Vec<ShapeRef> = match orig {
            0 => shapes.clone(),
            2 => areas,
            _ => Vec::new(),
        };
        if !gone.is_empty() {
            structure::forget(tx, eng, &gone)?;
            glue::detach(tx, eng, owner, &gone)?;
            tx.delete_shapes(&gone)?;
        }
        Ok(walls)
    });
    match r {
        Ok(walls) => {
            app.se.select(&walls.iter().map(|&w| key_of(w)).collect::<Vec<_>>());
            app.plan.walls.set(0);
        }
        Err(EditError::Invalid) => app.plan.w_err = String::from(t("Die Shapes haben keine geraden Kanten, aus denen Wände werden könnten.")),
        Err(e) => app.plan.w_err = tf("Die Wände lassen sich nicht anlegen: {}", &[&format!("{e:?}")]),
    }
    ui.repass();
}

// Bemaßung hinzufügen: a dimension along each selected wall
fn dimensions(app: &mut Diagrammer) {
    let walls = selected_walls(app);
    let (Some(page), Some(geo)) = (app.model.page, app.model.geo) else { return };
    let clear = CLEAR_PAPER / geo.scale.max(1e-9);
    let st = &app.stencils;
    let Some(o) = app.opened.as_mut() else { return };
    let r = edit_doc::edit(o, t("Bemaßung hinzufügen"), true, |tx, eng| {
        let mut made = Vec::new();
        for &w in &walls {
            made.push(dimension_along(tx, eng, st, page, w, clear)?);
        }
        Ok(made)
    });
    match r {
        Ok(made) => app.se.select(&made.iter().map(|&d| key_of(d)).collect::<Vec<_>>()),
        Err(EditError::NoMaster) => app.error = Some((String::from(t("Bemaßung hinzufügen")), String::from(t("Öffnen Sie die Schablone Wände, Türen und Fenster: ihre Bemaßung misst die Wand.")))),
        Err(e) => app.error = Some((String::from(t("Bemaßung hinzufügen")), format!("{e:?}"))),
    }
}

// Führungslinie hinzufügen: a guide on each selected wall's axis
fn guides(app: &mut Diagrammer) {
    let walls = selected_walls(app);
    let Some(page) = app.model.page else { return };
    let Some(o) = app.opened.as_mut() else { return };
    let style = o.doc.settings.default_guide_style;
    let r = edit_doc::edit(o, t("Führungslinie hinzufügen"), true, |tx, _eng| {
        for &w in &walls {
            guide_along(tx, style, page, w)?;
        }
        Ok(())
    });
    if let Err(e) = r {
        app.error = Some((String::from(t("Die Führungslinie lässt sich nicht anlegen.")), format!("{e:?}")));
    }
}

// ---------------------------------------------------------------- Anzeigeoptionen

// a wall, room or pillar whose Darstellung the dialog sets: shape data Display and Thickness,
// User.Mode (the walls stencil's masters)
fn display_row(doc: &Document, s: ShapeRef) -> bool {
    let sheet = SheetRef::Shape(s);
    let rows = doc.shape_data(sheet);
    let has = |n: &str| rows.iter().any(|r| r.name().is_some_and(|x| x == n));
    has("Display") && has("Thickness") && structure::user_num(doc, s, "Mode").is_some()
}

// the geometry section of a door that holds its leaf and swing (the one with an arc)
fn leaf_section(doc: &Document, s: ShapeRef) -> Option<(u32, bool)> {
    if plan::opening_kind(doc, s) != Some(1) {
        return None;
    }
    let sheet = SheetRef::Shape(s);
    let f = ops::frame(doc, s);
    let geometry = doc.sym("Geometry")?;
    for (g, _) in doc.geometry_tagged(sheet, f.w, f.h) {
        let sk = SecKey { name: geometry, index: g.index };
        let arc = doc.rows(sheet, sk).iter().any(|r| r.kind.is_some_and(|k| matches!(doc.str(k), "EllipticalArcTo" | "ArcTo")));
        if arc {
            return Some((g.index, g.no_show));
        }
    }
    None
}

// every top shape of every foreground page (and the shapes in groups)
fn all_shapes(doc: &Document) -> Vec<ShapeRef> {
    let mut out = Vec::new();
    for p in doc.pages() {
        out.extend(doc.all_shapes(Owner::Page(p)));
    }
    out
}

fn open_display(app: &mut Diagrammer) {
    let Some(o) = app.opened.as_ref() else { return };
    let doc = &o.doc;
    let shapes = all_shapes(doc);
    // the doors' leaves: shown when any door shows its leaf (or there is no door)
    let leaves: Vec<bool> = shapes.iter().filter_map(|&s| leaf_section(doc, s)).map(|(_, hidden)| !hidden).collect();
    let s = &mut app.plan;
    s.d_walls = 0;
    s.d_leaves = i32::from(leaves.is_empty() || leaves.iter().any(|&v| v));
    s.d_err.clear();
    s.disp.set(1);
}

fn display_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    if app.plan.disp.get() == 0 {
        return;
    }
    let open = app.plan.disp.clone();
    if !ui.dialog_begin(ID_DISP, t("Anzeigeoptionen"), &open) {
        return;
    }
    let displays: Vec<&str> = DISPLAYS.iter().map(|s| t(s)).collect();
    let s = &mut app.plan;
    ui.next_size(420, 0);
    ui.box_begin(ID_DISP + 1, BOX_V, 6);
    ui.text(TS_SUBTITLE, t("Wände, Räume und Stützen"));
    combo(ui, ID_DISP + 2, t("Darstellung"), &mut s.d_walls, &displays);
    ui.text(TS_SUBTITLE, t("Türen"));
    ui.checkbox(ID_DISP + 3, t("Türflügel und Aufschlag zeigen"), &mut s.d_leaves);
    ui.next_size(420, 0);
    ui.text(TS_CAPTION | TX_WRAP, t("Gilt für alle Seiten der Zeichnung."));
    if !s.d_err.is_empty() {
        ui.next_size(420, 0);
        ui.text(TS_BODY | TX_WRAP, &s.d_err);
    }
    ui.box_end();
    match buttons(ui, &open) {
        Some(true) => {}
        _ => return,
    }
    let (mode, leaves) = (app.plan.d_walls, app.plan.d_leaves != 0);
    let Some(o) = app.opened.as_mut() else { return };
    let r = edit_doc::edit(o, t("Anzeigeoptionen"), true, |tx, eng| set_display(tx, eng, mode, leaves));
    match r {
        Ok(()) => app.plan.disp.set(0),
        Err(e) => app.plan.d_err = tf("Die Anzeigeoptionen lassen sich nicht setzen: {}", &[&format!("{e:?}")]),
    }
    ui.repass();
}

// the walls' Darstellung (mode 1 .. 3; 0: unchanged), the doors' leaves shown or hidden
fn set_display(tx: &mut Transaction, eng: &mut Engine, mode: i32, leaves: bool) -> Result<(), EditError> {
    let shapes = all_shapes(tx.doc());
    let mut touched = Vec::new();
    if mode > 0 {
        let f = format!("INDEX({},Prop.Display.Format)", mode - 1);
        for &s in &shapes {
            if display_row(tx.doc(), s) {
                let sk = SecKey::one(tx.intern("Property"));
                let rk = RowKey::Named(tx.intern("Display"));
                let addr = CellAddr::row(sk, rk, tx.intern("Value"));
                tx.set_formula(SheetRef::Shape(s), &addr, &f)?;
                touched.push(SheetRef::Shape(s));
            }
        }
    }
    for &s in &shapes {
        let Some((index, hidden)) = leaf_section(tx.doc(), s) else { continue };
        if hidden == !leaves {
            continue;
        }
        let sk = SecKey { name: tx.intern("Geometry"), index };
        let addr = CellAddr::section(sk, tx.intern("NoShow"));
        tx.set_constant(SheetRef::Shape(s), &addr, Value::Num(if leaves { 0.0 } else { 1.0 }), None)?;
        touched.push(SheetRef::Shape(s));
    }
    if !touched.is_empty() {
        eng.recalc(tx, &touched)?;
    }
    Ok(())
}

// ---------------------------------------------------------------- dialog parts

/// every pass: the dialogs
pub(crate) fn dialogs(app: &mut Diagrammer, ui: &mut Ui) {
    walls_dialog(app, ui);
    display_dialog(app, ui);
}

fn combo(ui: &mut Ui, id: u32, label: &str, value: &mut i32, items: &[&str]) {
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    ui.next_size(170, 0);
    ui.text(TS_BODY, label);
    ui.next_size(240, 0);
    ui.combobox(id, value, items);
    ui.box_end();
}

// the buttons: None while open, Some(true) OK, Some(false) cancelled (closed)
fn buttons(ui: &mut Ui, open: &Shared<i32>) -> Option<bool> {
    let r = ui.dialog_buttons(Some(t("OK")), None, Some(t("Abbrechen")));
    ui.dialog_end();
    if r == DLG_NONE {
        return None;
    }
    if r != DLG_PRIMARY {
        open.set(0);
        ui.repass();
        return Some(false);
    }
    Some(true)
}
