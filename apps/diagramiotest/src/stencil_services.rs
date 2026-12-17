// stencil_services -- (JD44) the building services stencils of apps/JFDiagrammer/stencils (Pläne und
// Grundrisse › Haustechnik, SH-175, SH-184 to SH-187, SH-201 to SH-206), written by
// stencils/make_services.py; own sources only
//
//   stencils/services/names   NameU unique in these stencils and against every other stencil
//   stencils/services/<folder>/grid   (symbols on paper) every box a multiple of 10 mm, every connection
//                       point on the 5 mm grid of the box
//   stencils/services/<folder>/<measure>   both measures build; write -> read is the same; names and
//                       QuickInfos in five languages, the category services; the engine keeps nothing
//   stencils/services/drop   every master dropped in French and recalculated: no error values
//   stencils/services/variants/<master>/<row>   every context menu row run on a fresh instance: no
//                       error values, the drawing changes
//   stencils/services/inline   a valve dropped onto a building pipe sits in it (JD38's mechanism)
//   stencils/services/dock   a damper docks into a duct and takes its width, not into a wall; a door
//                       does not dock into a duct; a wall grille docks into a wall (diagram_core::plan,
//                       User.JFD_DockKind)
//   stencils/services/label   a duct shows the code of its air and its cross-section
//
//   diagramiotest --write-jd44-probe DIR   probeblatt-jd44.vsdx and a PNG per page: symbols of every
//                       stencil and a small air handling unit at 1:1, a room at 1:50
//   diagramiotest --write-jd44-gegenprobe DIR   the Visio counter-check: stencils, templates, drawings
//                       from the starters, the probe sheet, every master, every variant
//   diagramiotest --write-jd44-overview DIR [--folder F]   <folder>-alle.png, -alle-kontrast.png and
//                       <folder>-varianten.png (with JFD_SOURCES_DIR the tables on disk)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::autoconn;
use diagram_core::formula::Engine;
use diagram_core::glue::{self, End, Target};
use diagram_core::instance::{self, MasterTexts};
use diagram_core::render::Options;
use diagram_core::{ops, plan, CellAddr, DocKind, Document, MasterRef, Owner, PageRef, RowKey, SecKey, ShapeRef, SheetRef, Transaction, Unit, Value};
use diagram_io::stencil;
use diagram_io::vsdx::{self, Measure};
use diagram_view::export::raster;
use diagram_view::PageView;

use crate::stencil_business::paint as paint_marker;
use crate::stencil_software::metrics_engine;
use crate::stencil_structs::{none, put, set_single, sheet_doc};
use crate::templates::files_of;
use crate::{out, H};

const MM: f64 = 1.0 / 25.4;
const G: &str = "stencils/services";

/// the stencils of JD44 (folder names)
pub(crate) const FOLDERS: [&str; 10] = [
    "hvac_equipment", "hvac_ducts", "hvac_controls", "hvac_schematic", "piping_pipes1", "piping_pipes2", "piping_valves1",
    "piping_valves2", "sanitary", "hvac_diffusers",
];

/// the stencils of symbols on paper on the 5 mm grid (JD38's rules)
const GRID: [&str; 6] = ["hvac_equipment", "hvac_controls", "piping_pipes1", "piping_pipes2", "piping_valves1", "piping_valves2"];

// x rounded to the nearest whole number (no_std)
fn rnd(x: f64) -> f64 {
    if x >= 0.0 { (x + 0.5) as i64 as f64 } else { (x - 0.5) as i64 as f64 }
}

// every symbol's box a multiple of two grid steps, every connection point on the grid of the box
// (hidden pattern masters and 1-D masters aside)
fn grid(h: &mut H, doc: &Document, tag: &str, step: f64) {
    let mut bad = Vec::new();
    for m in doc.masters() {
        let nu = MasterTexts::of(doc, m).name_u;
        let Some(s) = master_shape(doc, m) else { continue };
        if glue::is_one_d(doc, s) || hidden(doc, m) {
            continue;
        }
        let (w, hh) = (num(doc, s, "Width"), num(doc, s, "Height"));
        let on = |v: f64, k: f64| ((v / (step * k)) - rnd(v / (step * k))).abs() < 1e-6;
        if !on(w, 2.0) || !on(hh, 2.0) {
            bad.push(format!("{nu}: box {:.2} x {:.2}", w / step, hh / step));
            continue;
        }
        let (px, py) = (num(doc, s, "PinX") - w * 0.5, num(doc, s, "PinY") - hh * 0.5);
        for p in glue::connection_points(doc, s) {
            let (x, y) = (p.at[0] - px, p.at[1] - py);
            if !on(x, 1.0) || !on(y, 1.0) {
                bad.push(format!("{nu}: point {} at {:.3}, {:.3} steps", p.row, x / step, y / step));
            }
        }
    }
    h.check(tag, bad.is_empty(), format!("off the grid: {bad:?}"));
}

fn built(folder: &'static str) -> Result<Document, String> {
    stencil::build(&files_of("stencils", folder), Measure::Metric).map(|b| b.doc).map_err(|e| format!("stencils/{folder}/{e}"))
}

fn all_built() -> Vec<(&'static str, Document)> {
    let mut v = Vec::new();
    for f in FOLDERS {
        match built(f) {
            Ok(d) => v.push((f, d)),
            Err(e) => out(&format!("error: {e}\n")),
        }
    }
    v
}

fn find<'d>(docs: &'d [(&str, Document)], f: &str) -> Option<&'d Document> {
    docs.iter().find(|(n, _)| *n == f).map(|(_, d)| d)
}

fn recalc_shape(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef) {
    let mut sheets = Vec::new();
    let mut stack = alloc::vec![s];
    while let Some(c) = stack.pop() {
        sheets.push(SheetRef::Shape(c));
        if let Some(sh) = tx.doc().shape(c) {
            stack.extend(sh.children());
        }
    }
    let _ = eng.recalc(tx, &sheets);
}

fn kids(doc: &Document, s: ShapeRef) -> Vec<ShapeRef> {
    let mut out = Vec::new();
    let mut stack = alloc::vec![s];
    while let Some(c) = stack.pop() {
        if let Some(sh) = doc.shape(c) {
            for k in sh.children() {
                out.push(k);
                stack.push(k);
            }
        }
    }
    out
}

fn num(doc: &Document, s: ShapeRef, n: &str) -> f64 {
    crate::stencils::cell(doc, SheetRef::Shape(s), None, None, n).and_then(|c| c.value.num()).unwrap_or(f64::NAN)
}

fn master_shape(doc: &Document, m: MasterRef) -> Option<ShapeRef> {
    doc.master(m).and_then(|x| x.master_shape()).map(|slot| ShapeRef { owner: Owner::Master(m), slot })
}

fn hidden(doc: &Document, m: MasterRef) -> bool {
    let h = doc.sym("Hidden");
    doc.master(m).and_then(|x| h.and_then(|s| diagram_core::attr(&x.header.attrs, s))).is_some_and(|v| doc.str(v) == "1")
}

// the rows of a shape's Actions section that do something (not a list's parent row with Action 0)
fn action_rows(doc: &Document, s: ShapeRef) -> Vec<String> {
    let mut out = Vec::new();
    let (Some(sec), Some(act)) = (doc.sym("Actions"), doc.sym("Action")) else { return out };
    for r in doc.rows(SheetRef::Shape(s), SecKey::one(sec)) {
        let RowKey::Named(n) = r.key else { continue };
        let a = CellAddr::row(SecKey::one(sec), r.key, act);
        let r = doc.resolve(SheetRef::Shape(s), &a);
        if !r.cell.is_some_and(|c| matches!(c.formula, diagram_core::Formula::Expr(f) if doc.str(f).contains("SETF"))) {
            continue;
        }
        out.push(String::from(doc.str(n)));
    }
    out
}

// a drawing with an instance of folder/nu at (100, 100) mm, computed
fn one(docs: &[(&str, Document)], folder: &str, nu: &str) -> Option<(Document, PageRef, ShapeRef)> {
    let src = find(docs, folder)?;
    let m = src.masters().find(|&m| MasterTexts::of(src, m).name_u == nu)?;
    let (mut doc, page) = sheet_doc(300.0, 200.0)?;
    let s = {
        let mut tx = doc.transaction("drop");
        let local = instance::import_master(&mut tx, src, m).ok()?;
        let s = instance::place(&mut tx, page, local, 100.0 * MM, 100.0 * MM, 0).ok()?;
        let mut eng = Engine::new();
        recalc_shape(&mut tx, &mut eng, s);
        let _ = tx.commit();
        s
    };
    Some((doc, page, s))
}

fn run_action(doc: &mut Document, s: ShapeRef, row: &str) -> bool {
    let mut tx = doc.transaction("action");
    let a = CellAddr::row(SecKey::one(tx.intern("Actions")), RowKey::Named(tx.intern(row)), tx.intern("Action"));
    let mut eng = Engine::new();
    let ok = eng.run_action(&mut tx, SheetRef::Shape(s), &a).is_ok();
    recalc_shape(&mut tx, &mut eng, s);
    let _ = tx.commit();
    ok
}

fn act(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, row: &str) {
    let a = CellAddr::row(SecKey::one(tx.intern("Actions")), RowKey::Named(tx.intern(row)), tx.intern("Action"));
    let _ = eng.run_action(tx, SheetRef::Shape(s), &a);
    recalc_shape(tx, eng, s);
}

// the drawing of a shape: its items as text (what changes when a variant changes); the fonts are
// loaded once by the caller (loading them per row made the group the slowest of the whole check)
fn drawn(doc: &mut Document, page: PageRef, s: ShapeRef, fonts: &mut diagram_view::FontSet) -> Vec<String> {
    let mine: Vec<ShapeRef> = core::iter::once(s).chain(kids(doc, s)).collect();
    let v = PageView::new(doc, page, fonts, &Options::default());
    v.drawing().items.iter().filter(|i| mine.contains(&i.shape)).map(|i| format!("{:?}", i.kind)).collect()
}

/// the group "stencils/services"
pub fn run(h: &mut H) {
    let mut docs: Vec<(&'static str, Document)> = Vec::new();
    for folder in FOLDERS {
        for m in [Measure::Metric, Measure::Us] {
            let tag = format!("{G}/{folder}/{}", if m == Measure::Us { "us" } else { "metric" });
            let bytes = match stencil::build_vssx(&files_of("stencils", folder), m) {
                Ok((_, b)) => b,
                Err(e) => {
                    h.check(&tag, false, format!("{e}"));
                    continue;
                }
            };
            let Some(doc) = crate::stencils::read_back(h, &format!("{tag}/roundtrip"), &bytes) else { continue };
            let n = doc.masters().count();
            let five = doc.masters().all(|mr| {
                let t = MasterTexts::of(&doc, mr);
                t.names.iter().chain(t.prompts.iter()).all(|x| !x.is_empty())
            });
            let st = diagram_core::instance::StencilTexts::of(&doc);
            h.check(&format!("{tag}/masters"), n > 0 && five && st.category == "services" && st.names.iter().all(|x| !x.is_empty()), format!("{n} masters, five languages {five}, category {}", st.category));
            let (cells, written, bad) = crate::stencil_shapes::engine_state(&doc);
            h.check(&format!("{tag}/engine"), bad.is_empty() && written == 0, format!("{cells} formula cells, {written} changed, kept {bad:?}"));
            if m == Measure::Metric {
                docs.push((folder, doc));
            }
        }
    }
    if docs.len() != FOLDERS.len() {
        return;
    }
    names(h, &docs);
    for (folder, doc) in &docs {
        if GRID.contains(folder) {
            grid(h, doc, &format!("{G}/{folder}/grid"), 5.0 * MM);
        }
    }
    drop_all(h, &docs);
    variants(h, &docs);
    inline(h, &docs);
    dock(h, &docs);
    label(h, &docs);
}

// NameU: unique in the JD44 stencils and not the NameU of a master of any other stencil (a shared JD38
// drawing gets a NameU of its own)
fn names(h: &mut H, docs: &[(&str, Document)]) {
    use alloc::collections::BTreeMap;
    let mut ours: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for (folder, src) in docs.iter() {
        for m in src.masters() {
            ours.entry(MasterTexts::of(src, m).name_u).or_default().push(folder);
        }
    }
    let twice: Vec<String> = ours.iter().filter(|(_, f)| f.len() > 1).map(|(n, f)| format!("{n} {f:?}")).collect();
    let mut clash = Vec::new();
    if let Ok(all) = crate::templates::stencils(Measure::Metric) {
        for b in all.iter().filter(|b| !FOLDERS.contains(&b.file.as_str())) {
            for m in b.doc.masters() {
                let nu = MasterTexts::of(&b.doc, m).name_u;
                if ours.contains_key(&nu) {
                    clash.push(format!("{nu} ({})", b.file));
                }
            }
        }
    }
    h.check(&format!("{G}/names"), twice.is_empty() && clash.is_empty(), format!("{} NameU, in two stencils {twice:?}, also elsewhere {clash:?}", ours.len()));
}

// every master dropped in French and recalculated: no error values, nothing kept
fn drop_all(h: &mut H, docs: &[(&str, Document)]) {
    let Some((mut doc, page)) = sheet_doc(600.0, 400.0) else { return };
    let fr = instance::lang_index("fr").unwrap_or(4);
    let mut tx = doc.transaction("drop");
    let mut eng = Engine::new();
    let (mut placed, mut kept, mut fail) = (0usize, 0usize, String::new());
    for (k, (_, src)) in docs.iter().enumerate() {
        for (i, m) in src.masters().enumerate() {
            let nu = MasterTexts::of(src, m).name_u;
            match instance::import_master(&mut tx, src, m).and_then(|local| instance::place(&mut tx, page, local, 1.0 + 1.0 * (i % 20) as f64, 1.0 + 1.5 * (k * 4 + i / 20) as f64, fr)) {
                Ok(s) => {
                    let sheets: Vec<SheetRef> = core::iter::once(s).chain(kids(tx.doc(), s)).map(SheetRef::Shape).collect();
                    kept += eng.recalc(&mut tx, &sheets).map_or(usize::MAX / 2, |r| r.kept.len());
                    placed += 1;
                }
                Err(e) => fail.push_str(&format!(" {nu}: {e:?}")),
            }
        }
    }
    let _ = tx.commit();
    let (_, _, bad) = crate::stencil_shapes::engine_state(&doc);
    let want: usize = docs.iter().map(|(_, d)| d.masters().count()).sum();
    h.check(&format!("{G}/drop"), fail.is_empty() && placed == want && kept == 0 && bad.is_empty(), format!("{placed} instances of {want}, recalc kept {kept}, errors {bad:?}{fail}"));
}

// every context menu row on a fresh instance: no error values and the drawing changes (a list's
// row that is checked already draws the same)
fn variants(h: &mut H, docs: &[(&str, Document)]) {
    let mut n = 0;
    let mut fonts = crate::render::fonts();
    for (folder, src) in docs {
        for m in src.masters() {
            let nu = MasterTexts::of(src, m).name_u;
            let Some((doc0, page, s)) = one(docs, folder, &nu) else { continue };
            for row in action_rows(&doc0, s) {
                n += 1;
                let mut doc = doc0.clone();
                // what is drawn, and whether the text is hidden (a switch of the label on an empty text
                // draws the same but changes HideText)
                let before = (drawn(&mut doc, page, s, &mut fonts), num(&doc, s, "HideText").max(-1.0));
                let ok = run_action(&mut doc, s, &row);
                let after = (drawn(&mut doc, page, s, &mut fonts), num(&doc, s, "HideText").max(-1.0));
                let (_, _, bad) = crate::stencil_shapes::engine_state(&doc);
                let (Some(sec), Some(r), Some(c)) = (doc0.sym("Actions"), doc0.sym(&row), doc0.sym("Checked")) else { continue };
                let checked = doc0.resolve(SheetRef::Shape(s), &CellAddr::row(SecKey::one(sec), RowKey::Named(r), c)).num() == Some(1.0);
                let child = doc0.sym("FlyoutChild").is_some_and(|f| doc0.resolve(SheetRef::Shape(s), &CellAddr::row(SecKey::one(sec), RowKey::Named(r), f)).num() == Some(1.0));
                let changed = before != after;
                h.check(&format!("{G}/variants/{nu}/{row}"), ok && bad.is_empty() && changed == !(checked && child), format!("ran {ok}, errors {bad:?}, checked before {checked}, list row {child}, drawing changed {changed}"));
            }
        }
    }
    h.check(&format!("{G}/variants"), n >= 20, format!("{n} context menu rows"));
}

// a valve dropped onto a building pipe between two pumps sits in it
fn inline(h: &mut H, docs: &[(&str, Document)]) {
    let (Some(eq), Some(pipes), Some(valves)) = (find(docs, "hvac_equipment"), find(docs, "piping_pipes1"), find(docs, "piping_valves1")) else { return };
    let Some((mut doc, page)) = sheet_doc(300.0, 200.0) else { return };
    let mut tx = doc.transaction("inline");
    let mut eng = metrics_engine();
    let a = put(&mut tx, eq, page, "HVAC equipment pump", (40.0, 50.0), (0.0, 0.0), None, &none);
    let b = put(&mut tx, eq, page, "HVAC equipment pump", (160.0, 50.0), (0.0, 0.0), None, &none);
    let (Some(a), Some(b)) = (a, b) else {
        h.check(&format!("{G}/inline"), false, String::from("no pumps"));
        return;
    };
    recalc_shape(&mut tx, &mut eng, a);
    recalc_shape(&mut tx, &mut eng, b);
    let Some(p) = crate::stencil_pid::pipe(&mut tx, &mut eng, pipes, page, "Building pipe", (a, 1), (b, 0)) else {
        h.check(&format!("{G}/inline"), false, String::from("no pipe"));
        return;
    };
    let got = crate::stencil_pid::drop_in(&mut tx, &mut eng, valves, page, "Building ball valve", (100.0, 51.0), None);
    let ok = got.is_some_and(|(v, half)| {
        let gp = glue::glued(tx.doc(), p);
        let gh = glue::glued(tx.doc(), half);
        matches!(gp[1], Target::Point { shape, .. } if shape == v) && matches!(gh[0], Target::Point { shape, .. } if shape == v) && autoconn::in_line(tx.doc(), v)
    });
    h.check(&format!("{G}/inline"), ok, String::from("the ball valve splits the pipe and both halves glue to it"));
}

// a page of w x h mm at 1:scale (drawing mm per paper mm), named
fn add_page(doc: &mut Document, first: bool, name: &str, w: f64, h: f64, scale: f64) -> Option<PageRef> {
    let page = if first {
        doc.pages().next()?
    } else {
        let mut tx = doc.transaction("page");
        let p = tx.add_page(name, name, false, None).ok()?;
        let _ = tx.commit();
        p
    };
    let mut tx = doc.transaction("page");
    let sheet = SheetRef::Page(page);
    set_single(&mut tx, sheet, "PageWidth", w * scale * MM, Some(Unit::Millimeters));
    set_single(&mut tx, sheet, "PageHeight", h * scale * MM, Some(Unit::Millimeters));
    set_single(&mut tx, sheet, "PageScale", MM, Some(Unit::Millimeters));
    set_single(&mut tx, sheet, "DrawingScale", scale * MM, Some(Unit::Millimeters));
    set_single(&mut tx, sheet, "DrawingScaleType", if scale == 1.0 { 0.0 } else { 4.0 }, None);
    set_single(&mut tx, sheet, "DrawingSizeType", 3.0, None);
    let _ = tx.rename_page(page, name, name);
    let _ = tx.commit();
    Some(page)
}

fn line(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, b: (f64, f64), e: (f64, f64)) -> Option<ShapeRef> {
    let s = crate::stencil_business::put_1d(tx, src, page, nu, b, e)?;
    recalc_shape(tx, eng, s);
    Some(s)
}

fn at(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, p: (f64, f64), text: Option<&str>) -> Option<ShapeRef> {
    let s = put(tx, src, page, nu, p, (0.0, 0.0), text, &none)?;
    recalc_shape(tx, eng, s);
    Some(s)
}

fn turn(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, deg: f64) {
    set_single(tx, SheetRef::Shape(s), "Angle", deg * core::f64::consts::PI / 180.0, Some(Unit::Degrees));
    recalc_shape(tx, eng, s);
}

// a text in the shape data (Prop.<row>)
fn set_text_prop(tx: &mut Transaction, s: ShapeRef, row: &str, v: &str) {
    let a = CellAddr::row(SecKey::one(tx.intern("Property")), RowKey::Named(tx.intern(row)), tx.intern("Value"));
    let t = tx.intern(v);
    let _ = tx.set_constant(SheetRef::Shape(s), &a, Value::Text(t), None);
}

fn height(doc: &Document, s: ShapeRef) -> f64 {
    num(doc, s, "Height") / MM
}

// the design NetLab on every page (Visio and the renderer colour a page without a theme of its own
// with the default theme, JD34)
fn netlab(doc: &mut Document) {
    use diagram_core::design::apply::{self as design_apply, Scope};
    use diagram_core::design::catalog;
    let Some(d) = catalog::all().into_iter().find(|d| d.id == catalog::NETLAB) else { return };
    let mut tx = doc.transaction("design");
    let mut eng = Engine::new();
    if design_apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), Scope::All, 0).is_ok() {
        let _ = tx.commit();
    }
}

// a damper docks into a duct (its width 400 -> the duct's 315 mm), not into a wall; a door not into
// a duct; the wall grille into a wall
fn dock(h: &mut H, docs: &[(&str, Document)]) {
    let (Some(ducts), Some(diff)) = (find(docs, "hvac_ducts"), find(docs, "hvac_diffusers")) else { return };
    let Ok(walls) = crate::stencil_plans::built("walls") else { return };
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = add_page(&mut doc, true, "Plan", 420.0, 297.0, 50.0) else { return };
    let owner = Owner::Page(page);
    let mut tx = doc.transaction("dock");
    let mut eng = metrics_engine();
    let reach = 200.0 * MM;
    let duct = line(&mut tx, &mut eng, ducts, page, "Duct", (1000.0, 2000.0), (5000.0, 2000.0));
    let wall = line(&mut tx, &mut eng, &walls, page, "Wall", (1000.0, 6000.0), (5000.0, 6000.0));
    let (Some(duct), Some(_wall)) = (duct, wall) else {
        h.check(&format!("{G}/dock"), false, String::from("no duct or wall"));
        return;
    };
    crate::stencil_business::set_prop(&mut tx, duct, "Width", 315.0 * MM);
    recalc_shape(&mut tx, &mut eng, duct);
    let d1 = line(&mut tx, &mut eng, ducts, page, "Damper", (2000.0, 2050.0), (2250.0, 2050.0));
    let d2 = line(&mut tx, &mut eng, ducts, page, "Damper", (2000.0, 6050.0), (2250.0, 6050.0));
    let door = line(&mut tx, &mut eng, &walls, page, "Door", (3000.0, 2000.0), (3885.0, 2000.0));
    let grille = line(&mut tx, &mut eng, diff, page, "Wall grille", (3000.0, 6000.0), (3500.0, 6000.0));
    let (Some(d1), Some(d2), Some(door), Some(grille)) = (d1, d2, door, grille) else {
        h.check(&format!("{G}/dock"), false, String::from("missing masters"));
        return;
    };
    let in_duct = plan::dock(&mut tx, &mut eng, owner, d1, reach).ok().flatten().is_some_and(|f| f.wall == duct);
    let in_wall = plan::dock(&mut tx, &mut eng, owner, d2, reach).ok().flatten().is_some();
    let door_in_duct = plan::dock(&mut tx, &mut eng, owner, door, reach).ok().flatten().is_some();
    let grille_in_wall = plan::dock(&mut tx, &mut eng, owner, grille, reach).ok().flatten().is_some_and(|f| f.wall != duct);
    recalc_shape(&mut tx, &mut eng, d1);
    let w1 = height(tx.doc(), d1);
    let g = glue::glued(tx.doc(), d1);
    let glued = matches!(g[0], Target::Point { shape, .. } if shape == duct) && matches!(g[1], Target::Point { shape, .. } if shape == duct);
    h.check(&format!("{G}/dock"), in_duct && glued && (w1 - 315.0).abs() < 0.01 && !in_wall && !door_in_duct && grille_in_wall,
        format!("damper in duct {in_duct} glued {glued} width {w1:.1} mm, damper in wall {in_wall}, door in duct {door_in_duct}, wall grille in wall {grille_in_wall}"));
    // the duct moves: the damper follows (its ends are glued by formula)
    let px = num(tx.doc(), duct, "PinX");
    set_single(&mut tx, SheetRef::Shape(duct), "BeginY", 2500.0 * MM, Some(Unit::Millimeters));
    set_single(&mut tx, SheetRef::Shape(duct), "EndY", 2500.0 * MM, Some(Unit::Millimeters));
    recalc_shape(&mut tx, &mut eng, duct);
    let _ = glue::update(&mut tx, &mut eng, &[d1]);
    recalc_shape(&mut tx, &mut eng, d1);
    let by = num(tx.doc(), d1, "BeginY") / MM;
    h.check(&format!("{G}/dock/follow"), (by - 2500.0).abs() < 0.5 && (num(tx.doc(), duct, "PinX") - px).abs() < 1e-9, format!("damper begin y {by:.1} mm after the duct moved to 2500"));
    let _ = tx.commit();
}

// a duct's label: the code of its air and its cross-section
// (on a page of 1:50 as the plan's masters: on 1:1 Visio's range of eight draws them in paper size)
fn label(h: &mut H, docs: &[(&str, Document)]) {
    let Some(src) = find(docs, "hvac_ducts") else { return };
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = add_page(&mut doc, true, "Plan", 420.0, 297.0, 50.0) else { return };
    let s = {
        let mut tx = doc.transaction("drop");
        let mut eng = metrics_engine();
        let s = line(&mut tx, &mut eng, src, page, "Duct", (1000.0, 2000.0), (4000.0, 2000.0));
        let _ = tx.commit();
        s
    };
    let Some(s) = s else { return };
    let shown = run_action(&mut doc, s, "Air2");
    let t0 = diagram_core::field::plain(&doc, s);
    let ok = run_action(&mut doc, s, "Section1");
    let t1 = diagram_core::field::plain(&doc, s);
    h.check(&format!("{G}/label"), shown && t0 == "ZUL 400×200" && ok && t1 == "ZUL Ø400", format!("{t0:?} -> round {t1:?}"));
}

// ---------------------------------------------------------------- the probe sheet

type Cell<'a> = (&'a Document, &'a str, &'a [&'a str], &'a str);

// a row of symbols: each at its master's size, the caption under it
fn row(tx: &mut Transaction, eng: &mut Engine, st: &Document, page: PageRef, marked: &mut Vec<ShapeRef>, x0: f64, dx: f64, y: f64, title: &str, cells: &[Cell]) -> f64 {
    let mut x = x0;
    let mut top = 0.0f64;
    for (src, nu, rows, cap) in cells.iter() {
        let Some(m) = src.masters().find(|&m| MasterTexts::of(src, m).name_u == *nu) else {
            out(&format!("error: no master {nu}\n"));
            continue;
        };
        let ms = master_shape(src, m);
        let one_d = ms.is_some_and(|s| glue::is_one_d(src, s));
        let hh = if one_d { 6.0 } else { ms.map_or(10.0 * MM, |s| num(src, s, "Height")) / MM };
        let ww = if one_d { 30.0 } else { ms.map_or(10.0 * MM, |s| num(src, s, "Width")) / MM };
        let step = dx.max(ww + 12.0);
        top = top.max(hh);
        x += step * 0.5;
        let s = if one_d {
            line(tx, eng, src, page, nu, (x - 15.0, y + 3.0), (x + 15.0, y + 3.0))
        } else {
            at(tx, eng, src, page, nu, (x, y + hh * 0.5), None)
        };
        if let Some(s) = s {
            for r in rows.iter() {
                act(tx, eng, s, r);
            }
            if !one_d {
                marked.push(s);
            }
        }
        put(tx, st, page, "Text box", (x, y - 8.0), (step - 2.0, 5.0), Some(cap), &crate::stencil_business::centred);
        x += step * 0.5;
    }
    put(tx, st, page, "Text box", (x0 + 200.0, y + top + 9.0), (400.0, 6.0), Some(title), &none);
    x
}

fn probe_doc() -> Option<(Document, Vec<ShapeRef>)> {
    let docs = all_built();
    let eq = find(&docs, "hvac_equipment")?;
    let du = find(&docs, "hvac_ducts")?;
    let co = find(&docs, "hvac_controls")?;
    let sc = find(&docs, "hvac_schematic")?;
    let p1 = find(&docs, "piping_pipes1")?;
    let p2 = find(&docs, "piping_pipes2")?;
    let v1 = find(&docs, "piping_valves1")?;
    let v2 = find(&docs, "piping_valves2")?;
    let sa = find(&docs, "sanitary")?;
    let di = find(&docs, "hvac_diffusers")?;
    let st = crate::stencil_business::built("standard").ok()?;
    let walls = crate::stencil_plans::built("walls").ok()?;
    let install = crate::stencil_plans::built("electrical_install").ok()?;
    let el = &install;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let pa = add_page(&mut doc, true, "Symbole", 594.0, 420.0, 1.0)?;
    let pb = add_page(&mut doc, false, "Haustechnik 1:50", 420.0, 297.0, 50.0)?;
    netlab(&mut doc);
    let mut marked: Vec<ShapeRef> = Vec::new();
    let mut eng = metrics_engine();
    let eng = &mut eng;
    let mut tx = doc.transaction("probe");
    put(&mut tx, &st, pa, "Text box", (297.0, 412.0), (580.0, 8.0), Some("JD44 Probeblatt: Haustechnik im NetLab-Stil – gelbe Raute = Steuerpunkt, blauer Punkt = Verbindungspunkt; Normformen nach DIN EN/ISO, wo unsicher als Deutung markiert"), &none);

    let x = row(&mut tx, eng, &st, pa, &mut marked, 10.0, 27.0, 375.0, "Elektrik und Telekommunikation (SH-175, in SH-E03 aufgenommen), HLK-Geräte (SH-184)", &[
        (el, "Recessed luminaire", &[], "Einbauleuchte"),
        (el, "Light strip", &[], "Lichtband"),
        (el, "Room thermostat", &[], "Raumthermostat"),
        (el, "Ceiling fan", &[], "Deckenventilator"),
        (el, "Pull switch", &[], "Zugschalter"),
        (el, "Manual call point", &[], "Brandmeldetaster"),
    ]);
    row(&mut tx, eng, &st, pa, &mut marked, x + 5.0, 26.0, 375.0, "", &[
        (eq, "HVAC equipment pump", &[], "Pumpe"),
        (eq, "HVAC rotary lobe pump", &[], "Drehkolbenpumpe"),
        (eq, "HVAC centrifugal fan", &[], "Radialventilator"),
        (eq, "HVAC axial fan", &[], "Axialventilator"),
        (eq, "HVAC air filter", &[], "Luftfilter"),
        (eq, "HVAC coil", &[], "Heiz-/Kühlregister"),
        (eq, "HVAC silencer", &[], "Schalldämpfer"),
    ]);
    let x = row(&mut tx, eng, &st, pa, &mut marked, 10.0, 26.0, 318.0, "HLK-Regelung (SH-186: Messstellen nach ISA 5.1 / IEC 62424), Rohre und Ventile – Rohre 1 (SH-201)", &[
        (co, "Temperature sensor", &[], "Temperatur TE"),
        (co, "Humidity sensor", &[], "Feuchte ME"),
        (co, "Pressure sensor", &["Kind1"], "Druck, Leitsystem"),
        (co, "Flow sensor", &["Place1"], "Strömung, Leitwarte"),
        (co, "IO module", &[], "E/A-Modul"),
    ]);
    row(&mut tx, eng, &st, pa, &mut marked, x + 5.0, 25.0, 318.0, "", &[
        (p1, "Pipe crossing", &[], "Kreuzung"),
        (p1, "Pipe junction", &[], "Abzweig"),
        (p1, "Pipe anchor", &[], "Festpunkt"),
        (p1, "Pipe guide", &[], "Rohrführung"),
        (p1, "Expansion joint", &[], "Kompensator"),
    ]);
    let x = row(&mut tx, eng, &st, pa, &mut marked, 10.0, 23.0, 262.0, "Rohre 2 (SH-202), Ventile 1 (SH-203: JD38-Zeichnung geteilt), Ventile 2 (SH-204: Antrieb als eigener Master)", &[
        (p2, "Building flanged joint", &[], "Flansch"),
        (p2, "Building pipe closure", &[], "Verschluss"),
        (p2, "Building Y-strainer", &[], "Schmutzfänger"),
        (p2, "Building siphon", &[], "Siphon"),
        (p2, "Socket", &[], "Muffe"),
        (p2, "Sleeve coupling", &[], "Überschiebm."),
        (v1, "Building valve", &[], "Durchgang"),
        (v1, "Building gate valve", &[], "Schieber"),
        (v1, "Building globe valve", &[], "Ventil"),
        (v1, "Building ball valve", &[], "Kugelhahn"),
        (v1, "Building check valve", &[], "Rückschlag"),
        (v1, "Building safety valve", &[], "Sicherheitsv."),
    ]);
    row(&mut tx, eng, &st, pa, &mut marked, x + 5.0, 22.0, 262.0, "", &[
        (v2, "Building manual valve", &[], "Hand"),
        (v2, "Building motor valve", &[], "Motor"),
        (v2, "Building solenoid valve", &[], "Magnet"),
        (v2, "Building diaphragm valve", &[], "Membran"),
    ]);
    // the building pipe in every medium
    put(&mut tx, &st, pa, "Text box", (85.0, 222.0), (150.0, 6.0), Some("Rohrleitung (SH-201): Medium setzt Farbe, Linienart, Kürzel"), &none);
    let media = ["Keines", "Trinkwasser kalt PWC", "Trinkwasser warm PWH", "Zirkulation PWH-C", "Heizung Vorlauf", "Heizung Rücklauf", "Schmutzwasser", "Regenwasser", "Gas"];
    for (k, cap) in media.iter().enumerate() {
        let y = 212.0 - 8.0 * k as f64;
        if let Some(s) = line(&mut tx, eng, p1, pa, "Building pipe", (15.0, y), (75.0, y)) {
            if k > 0 {
                act(&mut tx, eng, s, &format!("Medium{k}"));
            }
            set_text_prop(&mut tx, s, "LineSize", "DN 20");
            recalc_shape(&mut tx, eng, s);
        }
        put(&mut tx, &st, pa, "Text box", (115.0, y), (70.0, 5.0), Some(cap), &none);
    }
    // the signal lines of the controls
    put(&mut tx, &st, pa, "Text box", (225.0, 222.0), (120.0, 6.0), Some("Wirklinien (SH-186, JD38 geteilt)"), &none);
    for (k, (nu, cap)) in [("HVAC signal line", "Wirklinie"), ("HVAC electric signal", "elektrisch")].iter().enumerate() {
        let y = 212.0 - 8.0 * k as f64;
        line(&mut tx, eng, co, pa, nu, (175.0, y), (235.0, y));
        put(&mut tx, &st, pa, "Text box", (265.0, y), (50.0, 5.0), Some(cap), &none);
    }
    // ducts of the control diagram in every kind of air (the code shown)
    put(&mut tx, &st, pa, "Text box", (225.0, 190.0), (120.0, 6.0), Some("Luftarten (DIN EN 16798-3) am Zuluftkanal"), &none);
    for k in 0..6usize {
        let y = 176.0 - 24.0 * k as f64;
        if let Some(s) = line(&mut tx, eng, sc, pa, "Supply duct", (175.0, y), (235.0, y)) {
            act(&mut tx, eng, s, &format!("Air{k}"));
            act(&mut tx, eng, s, "ShowSize");
        }
    }

    // ---- a small air handling unit: outdoor air duct with damper and filter, supply duct with heating
    // coil, cooling coil and fan; a temperature sensor on the supply side wired to the I/O module; the
    // heating coil's water with a pump and a three-way valve dropped on the pipe
    put(&mut tx, &st, pa, "Text box", (440.0, 200.0), (300.0, 6.0), Some("Kleine Lüftungsanlage (SH-187): Bauteile in die Kanäle gedockt, Dreiwegeventil auf die Leitung gezogen"), &none);
    let y = 90.0;
    let aul = line(&mut tx, eng, sc, pa, "Supply duct", (300.0, y), (380.0, y));
    let zul = line(&mut tx, eng, sc, pa, "Supply duct", (380.0, y), (560.0, y));
    let owner = Owner::Page(pa);
    let reach = 5.0 * MM;
    if let (Some(aul), Some(_zul)) = (aul, zul) {
        act(&mut tx, eng, aul, "Air1");
        for (src, nu, x0) in [(sc, "Control damper", 315.0), (sc, "Air filter", 345.0), (sc, "Heating coil", 395.0), (sc, "Cooling coil", 425.0), (sc, "AHU fan", 465.0)] {
            let Some(p) = line(&mut tx, eng, src, pa, nu, (x0, y), (x0 + 20.0, y)) else { continue };
            let _ = plan::dock(&mut tx, eng, owner, p, reach);
            recalc_shape(&mut tx, eng, p);
            marked.push(p);
            if nu != "Heating coil" {
                continue;
            }
            // water: the coil's top up to the pump, the three-way valve dropped on the rising pipe
            let Some(pump) = at(&mut tx, eng, sc, pa, "HVAC pump", (440.0, 150.0), Some("P1")) else { continue };
            marked.push(pump);
            if crate::stencil_pid::pipe(&mut tx, eng, sc, pa, "HVAC pipe", (p, 2), (pump, 0)).is_some() {
                if let Some((v, _)) = crate::stencil_pid::drop_in(&mut tx, eng, sc, pa, "HVAC three-way valve", (405.0, 125.0), Some("V1")) {
                    marked.push(v);
                }
            }
        }
        if let (Some(te), Some(io)) = (at(&mut tx, eng, co, pa, "Temperature sensor", (530.0, 125.0), None), at(&mut tx, eng, co, pa, "IO module", (530.0, 165.0), None)) {
            marked.push(te);
            marked.push(io);
            crate::stencil_pid::pipe(&mut tx, eng, co, pa, "HVAC electric signal", (te, 2), (io, 2));
            if let Some(tep) = line(&mut tx, eng, co, pa, "HVAC signal line", (530.0, 120.0), (530.0, y + 10.0)) {
                let _ = crate::stencil_business::glue_to(&mut tx, eng, tep, End::Begin, te, 0);
                let _ = glue::update(&mut tx, eng, &[tep]);
            }
        }
    }

    // ---- page 2: an office and a bathroom at 1:50
    put(&mut tx, &st, pb, "Text box", (10500.0, 14200.0), (20000.0, 400.0), Some("JD44 Probeblatt, Seite 2: Haustechnik im Maßstab 1:50 – Zuluftkanal mit Klappe, Übergang, Bogen und Zuluftdurchlass, Wandgitter, Heizkörper, Waschtisch mit PWC/PWH und Kugelhahn, Steckdosen und Schalter (SH-E03)"), &none);
    let (x0, x1, xi, y0, y1) = (3000.0, 17000.0, 11000.0, 2000.0, 12000.0);
    let ow = Owner::Page(pb);
    let wl: Vec<ShapeRef> = [((x0, y0), (x1, y0)), ((x1, y0), (x1, y1)), ((x1, y1), (x0, y1)), ((x0, y1), (x0, y0))]
        .iter()
        .filter_map(|&(b, e)| line(&mut tx, eng, &walls, pb, "Wall", b, e))
        .collect();
    for &s in &wl {
        crate::stencil_business::set_prop(&mut tx, s, "Thickness", 300.0 * MM);
        recalc_shape(&mut tx, eng, s);
    }
    if let Some(inner) = line(&mut tx, eng, &walls, pb, "Wall", (xi, y0), (xi, y1)) {
        crate::stencil_business::set_prop(&mut tx, inner, "Thickness", 115.0 * MM);
        recalc_shape(&mut tx, eng, inner);
        let _ = plan::join(&mut tx, eng, ow, inner, 10.0 * MM);
    }
    for (nu, b, e) in [
        ("Door", (xi, y0 + 1000.0), (xi, y0 + 1885.0)),
        ("Window", (x0 + 1500.0, y1), (x0 + 3510.0, y1)),
        ("Window", (x0 + 5000.0, y1), (x0 + 7010.0, y1)),
        ("Window", (xi + 2600.0, y1), (xi + 3600.0, y1)),
        ("Door", (x0 + 4000.0, y0), (x0 + 4885.0, y0)),
    ] {
        if let Some(o) = line(&mut tx, eng, &walls, pb, nu, b, e) {
            let _ = plan::dock(&mut tx, eng, ow, o, 50.0 * MM);
            recalc_shape(&mut tx, eng, o);
        }
    }
    // the wall grille in the inner wall (overflow to the bathroom)
    if let Some(o) = line(&mut tx, eng, di, pb, "Wall grille", (xi, y0 + 6000.0), (xi, y0 + 6500.0)) {
        let _ = plan::dock(&mut tx, eng, ow, o, 50.0 * MM);
        recalc_shape(&mut tx, eng, o);
    }
    // radiators under the windows, sockets and a switch
    for x in [x0 + 2500.0, x0 + 6000.0] {
        at(&mut tx, eng, sa, pb, "Radiator", (x, y1 - 150.0 - 150.0), None);
    }
    for (nu, p, ang) in [
        ("Socket outlet", (x0 + 1000.0, y0 + 150.0 + 150.0), 0.0),
        ("Double socket outlet", (x0 + 150.0 + 150.0, y0 + 3500.0), -90.0),
        ("Switch", (xi - 58.0 - 150.0, y0 + 2300.0), 90.0),
    ] {
        if let Some(s) = at(&mut tx, eng, &install, pb, nu, p, None) {
            turn(&mut tx, eng, s, ang);
        }
    }
    // the supply duct: from the left wall with a damper docked in it, a transition 400 -> 250, an
    // elbow turning down, a duct to the supply diffuser; the ducts' ends glued to the fittings' points
    let yd = y0 + 7000.0;
    let tr = at(&mut tx, eng, du, pb, "Duct transition", (x0 + 4500.0, yd), None);
    let el = at(&mut tx, eng, du, pb, "Elbow", (x0 + 6400.0, yd - 75.0), None);
    let pt = |doc: &Document, s: ShapeRef, row: u32| glue::connection_points(doc, s).into_iter().find(|c| c.row == row).map(|c| (c.at[0] / MM, c.at[1] / MM));
    if let Some(el) = el {
        crate::stencil_business::set_prop(&mut tx, el, "Width", 250.0 * MM);
        crate::stencil_business::set_prop(&mut tx, el, "Radius", 150.0 * MM);
        set_single(&mut tx, SheetRef::Shape(el), "FlipY", 1.0, None);
        recalc_shape(&mut tx, eng, el);
    }
    // the diffuser right under the elbow's outlet
    let sx = el.and_then(|e| pt(tx.doc(), e, 1)).map_or(x0 + 6600.0, |p| p.0);
    let sd = at(&mut tx, eng, di, pb, "Supply diffuser", (sx, y0 + 3500.0), None);
    if let (Some(tr), Some(el), Some(sd)) = (tr, el, sd) {
        let duct = |tx: &mut Transaction, eng: &mut Engine, a: Option<(ShapeRef, u32)>, from: (f64, f64), b: (ShapeRef, u32), width: f64| -> Option<ShapeRef> {
            let doc = tx.doc();
            let b0 = match a {
                Some((s, r)) => pt(doc, s, r)?,
                None => from,
            };
            let e0 = pt(doc, b.0, b.1)?;
            let d = line(tx, eng, du, pb, "Duct", b0, e0)?;
            crate::stencil_business::set_prop(tx, d, "Width", width * MM);
            if width < 400.0 {
                crate::stencil_business::set_prop(tx, d, "Depth", 200.0 * MM);
            }
            act(tx, eng, d, "Air2");
            if let Some((s, r)) = a {
                let _ = crate::stencil_business::glue_to(tx, eng, d, End::Begin, s, r);
            }
            let _ = crate::stencil_business::glue_to(tx, eng, d, End::End, b.0, b.1);
            recalc_shape(tx, eng, d);
            Some(d)
        };
        if duct(&mut tx, eng, None, (x0 + 150.0, yd), (tr, 0), 400.0).is_some() {
            if let Some(k) = line(&mut tx, eng, du, pb, "Damper", (x0 + 1200.0, yd), (x0 + 1450.0, yd)) {
                let _ = plan::dock(&mut tx, eng, ow, k, 50.0 * MM);
                recalc_shape(&mut tx, eng, k);
            }
        }
        duct(&mut tx, eng, Some((tr, 1)), (0.0, 0.0), (el, 0), 250.0);
        duct(&mut tx, eng, Some((el, 1)), (0.0, 0.0), (sd, 0), 250.0);
        for s in [tr, el] {
            act(&mut tx, eng, s, "Air2");
        }
    }
    // the bathroom: washbasin, WC and shower; cold and hot water from the washbasin along the wall,
    // a ball valve dropped on the cold water pipe
    let top = y1 - 150.0;
    let wb = at(&mut tx, eng, sa, pb, "Sanitary washbasin", (xi + 2600.0, top - 240.0), None);
    at(&mut tx, eng, sa, pb, "Sanitary toilet", (xi + 4500.0, top - 350.0), None);
    at(&mut tx, eng, sa, pb, "Sanitary shower tray", (x1 - 150.0 - 450.0, y0 + 150.0 + 450.0), None);
    if let Some(wb) = wb {
        for (k, row, xoff) in [(1usize, 0u32, 700.0), (2, 1, 400.0)] {
            let Some(p) = crate::stencil_business::put_1d(&mut tx, p1, pb, "Building pipe", (xi + 2600.0, top), (xi + xoff, y0 + 4500.0)) else { continue };
            recalc_shape(&mut tx, eng, p);
            let _ = crate::stencil_business::glue_to(&mut tx, eng, p, End::Begin, wb, row);
            act(&mut tx, eng, p, &format!("Medium{k}"));
            act(&mut tx, eng, p, "Flow0");
            set_text_prop(&mut tx, p, "LineSize", "DN 15");
            let _ = glue::update(&mut tx, eng, &[p]);
            recalc_shape(&mut tx, eng, p);
            if k == 1 {
                // the middle of the pipe's longest straight piece
                let path = glue::path(tx.doc(), p);
                let best = path.windows(2).max_by(|a, b| {
                    let l = |s: &[[f64; 2]]| (s[1][0] - s[0][0]).abs() + (s[1][1] - s[0][1]).abs();
                    l(a).total_cmp(&l(b))
                });
                if let Some(seg) = best {
                    let m = ((seg[0][0] + seg[1][0]) * 0.5 / MM, (seg[0][1] + seg[1][1]) * 0.5 / MM);
                    crate::stencil_pid::drop_in(&mut tx, eng, v1, pb, "Building ball valve", m, None);
                }
            }
        }
    }
    put(&mut tx, &st, pb, "Text box", ((x0 + xi) * 0.5, y0 + 1500.0), (3000.0, 400.0), Some("Büro"), &none);
    put(&mut tx, &st, pb, "Text box", ((xi + x1) * 0.5, y0 + 1500.0), (3000.0, 400.0), Some("Bad"), &none);
    for p in [pa, pb] {
        let all: Vec<ShapeRef> = tx.doc().top_shapes(Owner::Page(p)).collect();
        for s in all {
            recalc_shape(&mut tx, eng, s);
        }
    }
    let _ = tx.commit();
    Some((doc, marked))
}

// the page as PNG at `dpi`, computed with the fonts' metrics
fn render_page(doc: &mut Document, page: PageRef, path: &str, dpi: f64) -> bool {
    {
        let mut tx = doc.transaction("recalc");
        let sheets: Vec<SheetRef> = tx.doc().all_shapes(Owner::Page(page)).map(SheetRef::Shape).collect();
        let _ = metrics_engine().recalc(&mut tx, &sheets);
        let _ = tx.commit();
    }
    let mut fonts = crate::render::fonts();
    let mut v = PageView::new(doc, page, &mut fonts, &Options::default());
    let ro = raster::RasterOptions { dpi, ..Default::default() };
    let Some(img) = raster::render(&mut v, &ro) else { return false };
    let ok = plat::write_file(path, &crate::render::png(&img));
    out(&format!("{} {path} ({} x {})\n", if ok { "wrote" } else { "error: cannot write" }, img.w, img.h));
    ok
}

/// diagramiotest --write-jd44-probe DIR
pub fn previews(dir: &str) -> i32 {
    let Ok(st) = crate::stencil_business::built("standard") else { return 1 };
    let Some((mut doc, marked)) = probe_doc() else { return 1 };
    let mut ok = crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd44.vsdx"));
    let pages: Vec<PageRef> = doc.pages().collect();
    // page 1 with the markers of control and connection points
    let mut marks: Vec<([f64; 2], bool)> = Vec::new();
    for &s in &marked {
        marks.extend(ops::controls(&doc, s).into_iter().map(|c| (c.at, true)));
        marks.extend(glue::connection_points(&doc, s).into_iter().map(|p| (p.at, false)));
    }
    let mut tx = doc.transaction("markers");
    for (p, ctl) in marks {
        let (x, y) = (p[0] / MM, p[1] / MM);
        if ctl {
            put(&mut tx, &st, pages[0], "Diamond", (x, y), (2.0, 2.0), None, &|tx, s| paint_marker(tx, s, "#FFD21F", Some("#6B5600")));
        } else {
            put(&mut tx, &st, pages[0], "Ellipse", (x, y), (1.2, 1.2), None, &|tx, s| paint_marker(tx, s, "#2F7FD8", None));
        }
    }
    let _ = tx.commit();
    for (k, &p) in pages.iter().enumerate() {
        ok &= render_page(&mut doc, p, &format!("{dir}/probeblatt-jd44-{}.png", k + 1), if k == 0 { 150.0 } else { 200.0 });
    }
    if ok { 0 } else { 1 }
}

// ---------------------------------------------------------------- overviews while drawing

/// diagramiotest --write-jd44-overview DIR [FOLDER]: for every JD44 stencil (or the one named)
/// DIR/<folder>-alle.png, -alle-kontrast.png (stencil_overview.rs) and <folder>-varianten.png
pub fn overview(dir: &str, only: Option<&str>) -> i32 {
    let mut ok = true;
    for f in FOLDERS {
        if only.is_some_and(|o| o != f) {
            continue;
        }
        ok &= crate::stencil_overview::write(dir, f);
        ok &= variants_sheet(dir, f);
    }
    if ok { 0 } else { 1 }
}

// every master in a row, first as dropped, then once per context menu row on a fresh instance
fn variants_sheet(dir: &str, folder: &'static str) -> bool {
    let Ok(src) = built(folder) else {
        out(&format!("error: stencils/{folder} does not build\n"));
        return false;
    };
    let Ok(st) = crate::stencil_business::built("standard") else { return false };
    let masters: Vec<MasterRef> = src.masters().filter(|&m| !hidden(&src, m)).collect();
    let mut plan: Vec<(String, Vec<String>, f64, f64, bool)> = Vec::new();
    for &m in &masters {
        let nu = MasterTexts::of(&src, m).name_u;
        let Some(ms) = master_shape(&src, m) else { continue };
        let one_d = glue::is_one_d(&src, ms);
        // the stencils in real sizes at 1:50 come onto this page of 1:1 in paper size (Visio's range of eight)
        let f = if SCALED.contains(&folder) { 50.0 } else { 1.0 };
        let (w, h) = if one_d { (40.0, 10.0) } else { (num(&src, ms, "Width") / MM / f, num(&src, ms, "Height") / MM / f) };
        plan.push((nu, action_rows(&src, ms), w, h, one_d));
    }
    let cols = plan.iter().map(|p| p.1.len() + 1).max().unwrap_or(1);
    let cw = plan.iter().map(|p| p.2).fold(20.0f64, f64::max) + 18.0;
    let pw = 60.0 + cw * cols as f64;
    let rh: Vec<f64> = plan.iter().map(|p| p.3.max(10.0) + 22.0).collect();
    let ph = 20.0 + rh.iter().sum::<f64>();
    let Some((mut doc, page)) = sheet_doc(pw, ph) else { return false };
    let mut tx = doc.transaction("variants");
    let mut eng = metrics_engine();
    let mut y = ph - 14.0;
    for ((nu, rows, w, h, one_d), dy) in plan.iter().zip(&rh) {
        let base = y - dy + 16.0;
        put(&mut tx, &st, page, "Text box", (28.0, base + h * 0.5), (52.0, 6.0), Some(nu), &none);
        for k in 0..=rows.len() {
            let x = 60.0 + cw * (k as f64 + 0.5);
            let s = if *one_d {
                line(&mut tx, &mut eng, &src, page, nu, (x - w * 0.5, base + 5.0), (x + w * 0.5, base + 5.0))
            } else {
                put(&mut tx, &src, page, nu, (x, base + h * 0.5), (0.0, 0.0), None, &none)
            };
            let Some(s) = s else { continue };
            recalc_shape(&mut tx, &mut eng, s);
            let cap = if k == 0 {
                String::from("(abgelegt)")
            } else {
                act(&mut tx, &mut eng, s, &rows[k - 1]);
                rows[k - 1].clone()
            };
            put(&mut tx, &st, page, "Text box", (x, base - 9.0), (cw - 2.0, 5.0), Some(&cap), &crate::stencil_business::centred);
        }
        y -= dy;
    }
    let _ = tx.commit();
    render_page(&mut doc, page, &format!("{dir}/{folder}-varianten.png"), 110.0)
}

// ---------------------------------------------------------------- the Visio counter-check

/// the stencils drawn in real sizes on a master page of 1:50 (their pages of every shape are 1:50 too)
const SCALED: [&str; 3] = ["hvac_ducts", "hvac_diffusers", "sanitary"];
/// the templates of JD44 (VL-62)
const TEMPLATES: [&str; 3] = ["hvac_plan", "hvac_control", "plumbing_plan"];

/// diagramiotest --write-jd44-gegenprobe DIR: schablonen/ (the ten stencils and the electrical
/// installation with SH-175's symbols, metric and US), vorlagen/ (hvac_plan, hvac_control and
/// plumbing_plan, both measures, blank and with their starters), a drawing made from each starter with a
/// PNG, JD44-Probeblatt.vsdx, JD44-Alle-Shapes.vsdx (every master, a page per stencil, each page also as
/// PNG) and JD44-Alle-Varianten.vsdx (every master once per context menu row, a page per stencil)
pub fn gegenprobe(dir: &str) -> i32 {
    let mut ok = true;
    let _ = plat::fs::mkdir_private(&format!("{dir}/schablonen"));
    for folder in FOLDERS.iter().copied().chain(["electrical_install"]) {
        for m in [Measure::Metric, Measure::Us] {
            match stencil::build_vssx(&files_of("stencils", folder), m) {
                Ok((b, bytes)) => ok &= plat::write_file(&format!("{dir}/schablonen/{}", b.vssx_name()), &bytes),
                Err(e) => {
                    out(&format!("error: stencils/{folder}/{e}\n"));
                    ok = false;
                }
            }
        }
    }
    let _ = plat::fs::mkdir_private(&format!("{dir}/vorlagen"));
    for m in [Measure::Metric, Measure::Us] {
        let Ok(st) = crate::templates::stencils(m) else {
            out("error: the stencils do not build\n");
            return 1;
        };
        for (folder, r) in crate::templates::build_all(m, &st) {
            if !TEMPLATES.contains(&folder) {
                continue;
            }
            let Ok(forms) = r else {
                out(&format!("error: templates/{folder}\n"));
                ok = false;
                continue;
            };
            for (b, bytes) in forms {
                ok &= plat::write_file(&format!("{dir}/vorlagen/{}", b.vstx_name()), &bytes);
                let (Some(starter), Measure::Metric) = (b.starter.as_ref(), m) else { continue };
                let Ok(l) = diagram_io::vsdx::read(&bytes, &diagram_io::vsdx::Limits::VSDX) else {
                    ok = false;
                    continue;
                };
                let mut doc = l.doc;
                diagram_io::template::to_drawing(&mut doc, 0);
                let Some(page) = doc.pages().next() else { continue };
                let name = format!("JD44-{folder}-{starter}");
                ok &= crate::stencil_business::save(&doc, &format!("{dir}/{name}.vsdx"));
                ok &= render_page(&mut doc, page, &format!("{dir}/{name}.png"), 150.0);
            }
        }
    }
    match probe_doc() {
        Some((doc, _)) => ok &= crate::stencil_business::save(&doc, &format!("{dir}/JD44-Probeblatt.vsdx")),
        None => ok = false,
    }
    let mut docs = all_built();
    if let Ok(e) = crate::stencil_plans::built("electrical_install") {
        docs.push(("electrical_install", e));
    }
    for (variants, name) in [(false, "JD44-Alle-Shapes"), (true, "JD44-Alle-Varianten")] {
        let Some((mut doc, good)) = all_shapes_doc(&docs, variants) else { return 1 };
        ok &= good;
        ok &= crate::stencil_business::save(&doc, &format!("{dir}/{name}.vsdx"));
        if !variants {
            let pages: Vec<PageRef> = doc.pages().collect();
            for (k, &p) in pages.iter().enumerate() {
                if let Some((f, _)) = docs.get(k) {
                    ok &= render_page(&mut doc, p, &format!("{dir}/{name}-{f}.png"), 150.0);
                }
            }
        }
    }
    if ok { 0 } else { 1 }
}

// every shown master of the stencils, a page per stencil (594 x 420 mm; the stencils in real sizes at
// 1:50), ten to a row 55 mm apart on paper with its German name as text (1-D: a line 40 mm long on
// paper); with `variants` each master once more per context menu row (run on it), the row's name as text
fn all_shapes_doc(docs: &[(&str, Document)], variants: bool) -> Option<(Document, bool)> {
    let mut ok = true;
    let st = crate::stencil_business::built("standard").ok()?;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let mut pages = Vec::new();
    for (k, (folder, src)) in docs.iter().enumerate() {
        let title = String::from(diagram_core::instance::StencilTexts::of(src).name(0));
        let scale = if SCALED.contains(folder) { 50.0 } else { 1.0 };
        let Some(p) = add_page(&mut doc, k == 0, &title, 594.0, 420.0, scale) else { return None };
        pages.push((p, scale));
    }
    netlab(&mut doc);
    let mut tx = doc.transaction("Alle Shapes");
    let mut eng = metrics_engine();
    for ((_, src), &(page, f)) in docs.iter().zip(&pages) {
        let mut i = 0usize;
        for m in src.masters().filter(|&m| !hidden(src, m)) {
            let t = MasterTexts::of(src, m);
            let Some(ms) = master_shape(src, m) else { continue };
            let rows = if variants { action_rows(src, ms) } else { Vec::new() };
            for k in 0..=rows.len() {
                if variants && k == 0 && !rows.is_empty() {
                    continue;
                }
                let (x, y) = (30.0 + 55.0 * (i % 10) as f64, 390.0 - 42.0 * (i / 10) as f64);
                i += 1;
                let local = instance::import_master(&mut tx, src, m);
                let Ok(s) = local.and_then(|l| instance::place(&mut tx, page, l, x * f * MM, y * f * MM, 0)) else {
                    ok = false;
                    continue;
                };
                recalc_shape(&mut tx, &mut eng, s);
                if glue::is_one_d(tx.doc(), s) {
                    let _ = glue::glue(&mut tx, &mut eng, s, End::Begin, [(x - 20.0) * f * MM, y * f * MM], Target::None);
                    let _ = glue::glue(&mut tx, &mut eng, s, End::End, [(x + 20.0) * f * MM, y * f * MM], Target::None);
                    let _ = glue::update(&mut tx, &mut eng, &[s]);
                }
                if k > 0 {
                    act(&mut tx, &mut eng, s, &rows[k - 1]);
                }
                let cap = if k > 0 { format!("{} {}", t.names[0], rows[k - 1]) } else { t.names[0].clone() };
                put(&mut tx, &st, page, "Text box", (x * f, (y - 18.0) * f), (52.0 * f, 5.0 * f), Some(&cap), &crate::stencil_business::centred);
            }
        }
    }
    let _ = tx.commit();
    Some((doc, ok))
}
