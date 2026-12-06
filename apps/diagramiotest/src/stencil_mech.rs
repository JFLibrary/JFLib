// stencil_mech -- (JD41) the mechanical engineering stencils of apps/JFDiagrammer/stencils (Weitere
// Shapes › Konstruktion › Maschinenbau, SH-077 to SH-084): fluid power after ISO 1219-1, standard
// parts to scale, geometrical tolerances after ISO 1101 and welding symbols after ISO 2553, written
// by stencils/make_mech.py; own sources only
//
//   stencils/mech/<folder>/<measure>   both measures build; write -> read is the same; names and
//                       QuickInfos in five languages, the category mechanical; the engine keeps
//                       nothing
//   stencils/mech/grid  every fluid symbol's box a multiple of 10 mm (0.4 in), every port on the 5 mm
//                       (0.2 in) grid of the box
//   stencils/mech/drop  every master dropped in French and recalculated: no error values
//   stencils/mech/variants/<master>/<row>   every context menu row run on a fresh instance: no error
//                       values, the drawing changes
//   stencils/mech/inline every inline fluid part dropped onto a working line sits in it: the line
//                       split, both halves glued to its first two points, the inlet on the line
//   stencils/mech/glue  a working line glued to two ports of a valve and a cylinder follows the
//                       cylinder when it moves
//   stencils/mech/sizes a hexagon head screw is as long as its head and length, a bigger thread
//                       size makes it bigger (the table of the standard)
//   stencils/mech/fields the tolerance frame shows Ø and its value, its datum letters (an empty one
//                       hides its cell); the welding symbol its size
//
//   diagramiotest --write-jd41-probe DIR   probeblatt-jd41.png (and .vsdx): symbols of every stencil
//                       with their variants, a small pneumatic circuit and a part drawing with a
//                       tolerance frame and a welding symbol; control points yellow, connection points
//                       blue; -zeileN.png enlarged, -kontur.png and -kontrast.png in the other designs
//   diagramiotest --write-jd41-overview DIR [--folder F]   <folder>-alle.png, -alle-kontrast.png and
//                       -varianten.png (with JFD_SOURCES_DIR the tables as they are on disk)
//   diagramiotest --write-jd41-gegenprobe DIR   the files of the Visio counter-check

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::autoconn;
use diagram_core::design::apply::{self as design_apply, Scope};
use diagram_core::design::catalog;
use diagram_core::formula::Engine;
use diagram_core::glue::{self, End, Target};
use diagram_core::instance::{self, MasterTexts};
use diagram_core::render::Options;
use diagram_core::{field, ops, orgchart, CellAddr, Document, MasterRef, Owner, PageRef, RowKey, SecKey, ShapeRef, SheetRef, Transaction, Unit, Value};
use diagram_io::stencil;
use diagram_io::vsdx::Measure;
use diagram_view::export::raster;
use diagram_view::PageView;

use crate::stencil_business::paint as paint_marker;
use crate::stencil_software::metrics_engine;
use crate::stencil_structs::{none, put, set_single, sheet_doc};
use crate::templates::files_of;
use crate::{out, H};

const MM: f64 = 1.0 / 25.4;

// x rounded to the nearest whole number (no_std)
fn rnd(x: f64) -> f64 {
    if x >= 0.0 { (x + 0.5) as i64 as f64 } else { (x - 0.5) as i64 as f64 }
}

/// the stencils of JD41 (folder names)
pub(crate) const FOLDERS: [&str; 8] = ["fluid_equipment", "fluid_valve_kit", "fluid_valves", "mech_springs", "mech_tolerances", "mech_screws", "mech_screws2", "mech_welding"];
/// the fluid power stencils: symbols on the 5 mm grid
const FLUID: [&str; 3] = ["fluid_equipment", "fluid_valve_kit", "fluid_valves"];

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

// the drawing of a shape: its items as text (what changes when a variant changes)
fn drawn(doc: &mut Document, page: PageRef, s: ShapeRef) -> Vec<String> {
    let mine: Vec<ShapeRef> = core::iter::once(s).chain(kids(doc, s)).collect();
    let mut fonts = crate::render::fonts();
    let v = PageView::new(doc, page, &mut fonts, &Options::default());
    v.drawing().items.iter().filter(|i| mine.contains(&i.shape)).map(|i| format!("{:?}", i.kind)).collect()
}

/// the group "stencils/mech"
pub fn run(h: &mut H) {
    let mut docs: Vec<(&'static str, Document)> = Vec::new();
    for folder in FOLDERS {
        for m in [Measure::Metric, Measure::Us] {
            let tag = format!("stencils/mech/{folder}/{}", if m == Measure::Us { "us" } else { "metric" });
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
            h.check(&format!("{tag}/masters"), n > 0 && five && st.category == "mechanical" && st.names.iter().all(|x| !x.is_empty()), format!("{n} masters, five languages {five}, category {}", st.category));
            let (cells, written, bad) = crate::stencil_shapes::engine_state(&doc);
            h.check(&format!("{tag}/engine"), bad.is_empty() && written == 0, format!("{cells} formula cells, {written} changed, kept {bad:?}"));
            if FLUID.contains(&folder) {
                grid(h, &doc, &format!("{tag}/grid"), if m == Measure::Us { 0.2 } else { 5.0 * MM });
            }
            if m == Measure::Metric {
                docs.push((folder, doc));
            }
        }
    }
    if docs.len() != FOLDERS.len() {
        return;
    }
    drop_all(h, &docs);
    variants(h, &docs);
    inline(h, &docs);
    glue_follow(h, &docs);
    sizes(h, &docs);
    fields(h, &docs);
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
    h.check("stencils/mech/drop", fail.is_empty() && placed == want && kept == 0 && bad.is_empty(), format!("{placed} instances of {want}, recalc kept {kept}, errors {bad:?}{fail}"));
}

// every context menu row on a fresh instance: no error values and the drawing changes (a list's
// row that is checked already draws the same)
fn variants(h: &mut H, docs: &[(&str, Document)]) {
    let mut n = 0;
    for (folder, src) in docs {
        for m in src.masters() {
            let nu = MasterTexts::of(src, m).name_u;
            let Some((doc0, page, s)) = one(docs, folder, &nu) else { continue };
            for row in action_rows(&doc0, s) {
                n += 1;
                let mut doc = doc0.clone();
                let before = drawn(&mut doc, page, s);
                let ok = run_action(&mut doc, s, &row);
                let after = drawn(&mut doc, page, s);
                let (_, _, bad) = crate::stencil_shapes::engine_state(&doc);
                let (Some(sec), Some(r), Some(c)) = (doc0.sym("Actions"), doc0.sym(&row), doc0.sym("Checked")) else { continue };
                let checked = doc0.resolve(SheetRef::Shape(s), &CellAddr::row(SecKey::one(sec), RowKey::Named(r), c)).num() == Some(1.0);
                // a list's row (FlyoutChild) that is checked draws the same; a switch always changes
                let child = doc0.sym("FlyoutChild").is_some_and(|f| doc0.resolve(SheetRef::Shape(s), &CellAddr::row(SecKey::one(sec), RowKey::Named(r), f)).num() == Some(1.0));
                let changed = before != after;
                // a fluid symbol keeps its ports on the 5 mm grid of its box in every variant (the
                // valve bodies' points follow the number of ports by formula)
                let off: Vec<String> = if FLUID.contains(folder) && !glue::is_one_d(&doc, s) {
                    let (w, hh) = (num(&doc, s, "Width"), num(&doc, s, "Height"));
                    let (px, py) = (num(&doc, s, "PinX") - w * 0.5, num(&doc, s, "PinY") - hh * 0.5);
                    let on = |v: f64| ((v / (5.0 * MM)) - rnd(v / (5.0 * MM))).abs() < 1e-6;
                    glue::connection_points(&doc, s).into_iter().filter(|p| !on(p.at[0] - px) || !on(p.at[1] - py)).map(|p| format!("{}", p.row)).collect()
                } else {
                    Vec::new()
                };
                h.check(&format!("stencils/mech/variants/{nu}/{row}"), ok && bad.is_empty() && changed == !(checked && child) && off.is_empty(), format!("ran {ok}, errors {bad:?}, checked before {checked}, list row {child}, drawing changed {changed}, points off the grid {off:?}"));
            }
        }
    }
    h.check("stencils/mech/variants", n >= 40, format!("{n} context menu rows"));
}

/// a line (`nu` of fluid_valve_kit) from connection point a.1 of a.0 to b.1 of b.0, glued and routed
pub(crate) fn pipe(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, a: (ShapeRef, u32), b: (ShapeRef, u32)) -> Option<ShapeRef> {
    let p = |tx: &Transaction, s: ShapeRef, row: u32| glue::connection_points(tx.doc(), s).into_iter().find(|c| c.row == row).map(|c| c.at);
    let (pa, pb) = (p(tx, a.0, a.1)?, p(tx, b.0, b.1)?);
    let w = put(tx, src, page, nu, ((pa[0] + pb[0]) * 0.5 / MM, (pa[1] + pb[1]) * 0.5 / MM), (0.0, 0.0), None, &none)?;
    recalc_shape(tx, eng, w);
    glue::glue(tx, eng, w, End::Begin, pa, Target::Point { shape: a.0, row: a.1 }).ok()?;
    glue::glue(tx, eng, w, End::End, pb, Target::Point { shape: b.0, row: b.1 }).ok()?;
    glue::update(tx, eng, &[w]).ok()?;
    Some(w)
}

/// a part `nu` of `src` dropped at (x, y) mm onto the line there, as the app does it
/// (autoconn::split_target, autoconn::insert) -> the part and the new half of the line
pub(crate) fn drop_in(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, at: (f64, f64), text: Option<&str>) -> Option<(ShapeRef, ShapeRef)> {
    let owner = Owner::Page(page);
    let s = put(tx, src, page, nu, at, (0.0, 0.0), text, &none)?;
    recalc_shape(tx, eng, s);
    let c = {
        let doc = tx.doc();
        let skip = diagram_core::structure::carried(doc, &[s]);
        autoconn::split_target(doc, owner, diagram_core::structure::shape_box(doc, s), &skip)?
    };
    let gap = autoconn::spacing(tx.doc(), page);
    let r = autoconn::insert(tx, eng, owner, s, c, gap).ok()?;
    Some((s, r.connector))
}

// every inline fluid part dropped onto a straight working line between two junctions sits in it
fn inline(h: &mut H, docs: &[(&str, Document)]) {
    let Some(kit) = find(docs, "fluid_valve_kit") else { return };
    let mut bad: Vec<String> = Vec::new();
    let mut n = 0;
    for f in FLUID {
        let Some(src) = find(docs, f) else { continue };
        for m in src.masters() {
            let nu = MasterTexts::of(src, m).name_u;
            let Some(ms) = master_shape(src, m) else { continue };
            if !autoconn::in_line(src, ms) {
                continue;
            }
            n += 1;
            let Some((mut doc, page)) = sheet_doc(300.0, 200.0) else { return };
            let mut tx = doc.transaction("inline");
            let mut eng = metrics_engine();
            let (Some(a), Some(b)) = (put(&mut tx, kit, page, "Junction", (40.0, 50.0), (0.0, 0.0), None, &none), put(&mut tx, kit, page, "Junction", (220.0, 50.0), (0.0, 0.0), None, &none)) else { return };
            recalc_shape(&mut tx, &mut eng, a);
            recalc_shape(&mut tx, &mut eng, b);
            let Some(p) = pipe(&mut tx, &mut eng, kit, page, "Working line", (a, 0), (b, 0)) else {
                bad.push(String::from("no working line"));
                continue;
            };
            let got = drop_in(&mut tx, &mut eng, src, page, &nu, (130.0, 52.0), None);
            let _ = tx.commit();
            let Some((v, half)) = got else {
                bad.push(format!("{nu}: not inserted"));
                continue;
            };
            let pts = glue::connection_points(&doc, v);
            let g1 = glue::glued(&doc, p);
            let gn = glue::glued(&doc, half);
            let glued = matches!(g1[1], Target::Point { shape, row } if shape == v && row == pts[0].row)
                && matches!(gn[0], Target::Point { shape, row } if shape == v && row == pts[1].row);
            let on = (pts[0].at[1] / MM - 50.0).abs() < 1e-6 && (pts[1].at[1] / MM - 50.0).abs() < 1e-6;
            if !glued || !on {
                bad.push(format!("{nu}: glued {glued}, inlet at {:.2} mm, outlet at {:.2} mm", pts[0].at[1] / MM, pts[1].at[1] / MM));
            }
        }
    }
    h.check("stencils/mech/inline", bad.is_empty() && n >= 3, format!("{n} inline masters, {bad:?}"));
}

// a working line from a valve's port 2 to a cylinder's port B follows the cylinder
fn glue_follow(h: &mut H, docs: &[(&str, Document)]) {
    let (Some(kit), Some(val), Some(equ)) = (find(docs, "fluid_valve_kit"), find(docs, "fluid_valves"), find(docs, "fluid_equipment")) else { return };
    let Some((mut doc, page)) = sheet_doc(300.0, 200.0) else { return };
    let mut tx = doc.transaction("glue");
    let mut eng = metrics_engine();
    let (Some(v), Some(c)) = (put(&mut tx, val, page, "5/2-way valve", (100.0, 50.0), (0.0, 0.0), None, &none), put(&mut tx, equ, page, "Double-acting cylinder", (110.0, 140.0), (0.0, 0.0), None, &none)) else { return };
    recalc_shape(&mut tx, &mut eng, v);
    recalc_shape(&mut tx, &mut eng, c);
    // the valve's points: 1, 2, 3, 4, 5, pilot left, pilot right; the cylinder's: A, B
    let w = pipe(&mut tx, &mut eng, kit, page, "Working line", (v, 1), (c, 1));
    let Some(w) = w else {
        h.check("stencils/mech/glue", false, String::from("no line"));
        return;
    };
    let along = diagram_core::structure::carried(tx.doc(), &[c]);
    let _ = ops::move_shapes(&mut tx, &mut eng, &along, [20.0 * MM, 10.0 * MM]);
    let _ = glue::update(&mut tx, &mut eng, &[w]);
    let _ = tx.commit();
    let way = glue::path(&doc, w);
    let pb = glue::connection_points(&doc, c).into_iter().find(|p| p.row == 1).map(|p| p.at);
    let end = way.last().copied();
    let follows = matches!((end, pb), (Some(e), Some(p)) if (e[0] - p[0]).abs() < 1e-6 && (e[1] - p[1]).abs() < 1e-6);
    let g = glue::glued(&doc, w);
    let glued = matches!(g[0], Target::Point { shape, row: 1 } if shape == v) && matches!(g[1], Target::Point { shape, row: 1 } if shape == c);
    h.check("stencils/mech/glue", follows && glued, format!("glued {glued} ({g:?}), end {end:?}, port B {pb:?}"));
    // the hose (a 1-D master with its own arc) between two junctions: glued at both ends, its end
    // follows the junction it is glued to
    let Some((mut doc, page)) = sheet_doc(300.0, 200.0) else { return };
    let Some(hose) = kit.masters().map(|m| MasterTexts::of(kit, m).name_u).find(|n| n == "Flexible line") else {
        h.check("stencils/mech/glue/hose", false, String::from("no master Flexible line"));
        return;
    };
    let mut tx = doc.transaction("hose");
    let mut eng = metrics_engine();
    let (Some(a), Some(b)) = (put(&mut tx, kit, page, "Junction", (40.0, 50.0), (0.0, 0.0), None, &none), put(&mut tx, kit, page, "Junction", (120.0, 50.0), (0.0, 0.0), None, &none)) else { return };
    recalc_shape(&mut tx, &mut eng, a);
    recalc_shape(&mut tx, &mut eng, b);
    let hs = pipe(&mut tx, &mut eng, kit, page, &hose, (a, 0), (b, 0));
    let Some(hs) = hs else {
        h.check("stencils/mech/glue/hose", false, String::from("not glued"));
        return;
    };
    let along = diagram_core::structure::carried(tx.doc(), &[b]);
    let _ = ops::move_shapes(&mut tx, &mut eng, &along, [10.0 * MM, 20.0 * MM]);
    let _ = glue::update(&mut tx, &mut eng, &[hs]);
    let _ = tx.commit();
    let g = glue::glued(&doc, hs);
    let end = glue::ends(&doc, hs).map(|e| e.1);
    let pb = glue::connection_points(&doc, b).first().map(|p| p.at);
    let follows = matches!((end, pb), (Some(e), Some(p)) if (e[0] - p[0]).abs() < 1e-6 && (e[1] - p[1]).abs() < 1e-6);
    let glued = matches!(g[0], Target::Point { shape, .. } if shape == a) && matches!(g[1], Target::Point { shape, .. } if shape == b);
    h.check("stencils/mech/glue/hose", follows && glued, format!("glued {glued} ({g:?}), end {end:?}, junction {pb:?}"));
}

fn set_prop_num(doc: &mut Document, s: ShapeRef, name: &str, v: f64) {
    let mut tx = doc.transaction("prop");
    let a = CellAddr::row(SecKey::one(tx.intern("Property")), RowKey::Named(tx.intern(name)), tx.intern("Value"));
    let _ = tx.set_constant(SheetRef::Shape(s), &a, Value::Num(v), None);
    let mut eng = Engine::new();
    recalc_shape(&mut tx, &mut eng, s);
    let _ = tx.commit();
}

// the hexagon head screw: M10 x 40 is k + l = 6.4 + 40 mm long and e = 17.77 mm high; M16 (the
// context menu) 10 + 40 and 26.75; a length of 60 makes it 20 mm longer
fn sizes(h: &mut H, docs: &[(&str, Document)]) {
    let Some((mut doc, _, s)) = one(docs, "mech_screws", "Hexagon head screw") else { return };
    let a = (num(&doc, s, "Width") / MM, num(&doc, s, "Height") / MM);
    run_action(&mut doc, s, "Size7");
    let b = (num(&doc, s, "Width") / MM, num(&doc, s, "Height") / MM);
    set_prop_num(&mut doc, s, "Length", 60.0);
    let c = num(&doc, s, "Width") / MM;
    let near = |x: f64, y: f64| (x - y).abs() < 1e-6;
    h.check("stencils/mech/sizes", near(a.0, 46.4) && near(a.1, 17.77) && near(b.0, 50.0) && near(b.1, 26.75) && near(c, 70.0), format!("M10x40 {a:?}, M16x40 {b:?}, M16x60 width {c:.3}"));
}

// the tolerance frame's parts show its value and datums; the welding symbol its size
fn fields(h: &mut H, docs: &[(&str, Document)]) {
    let Some((mut doc, _, s)) = one(docs, "mech_tolerances", "Tolerance frame") else { return };
    let texts = |doc: &Document, s: ShapeRef| -> Vec<String> { kids(doc, s).into_iter().map(|k| field::plain(doc, k).replace('\r', "")).collect() };
    let hidden_texts = |doc: &Document, s: ShapeRef| -> usize { kids(doc, s).into_iter().filter(|&k| num(doc, k, "HideText") != 0.0 && !field::plain(doc, k).is_empty()).count() };
    let first = texts(&doc, s);
    let w0 = num(&doc, s, "Width") / MM;
    {
        let mut tx = doc.transaction("data");
        let mut eng = Engine::new();
        let _ = orgchart::set_field(&mut tx, &mut eng, s, "Tolerance", "0.1");
        let _ = orgchart::set_field(&mut tx, &mut eng, s, "Datum2", "");
        recalc_shape(&mut tx, &mut eng, s);
        let _ = tx.commit();
    }
    let then = texts(&doc, s);
    let w1 = num(&doc, s, "Width") / MM;
    let ok = first.iter().any(|t| t == "Ø0,05") && first.iter().any(|t| t == "A") && first.iter().any(|t| t == "B") && then.iter().any(|t| t == "Ø0.1") && w1 < w0 - 6.0;
    h.check("stencils/mech/fields", ok, format!("parts {first:?} -> {then:?}, width {w0:.1} -> {w1:.1} mm, hidden {}", hidden_texts(&doc, s)));
    let Some((doc, _, s)) = one(docs, "mech_welding", "Welding symbol") else { return };
    let t = texts(&doc, s);
    h.check("stencils/mech/fields/weld", t.iter().any(|x| x == "a5"), format!("parts {t:?}"));
}

// ---------------------------------------------------------------- the probe sheet

const PW: f64 = 841.0;
const PH: f64 = 594.0;

// a menu row run on an instance (as a click does)
fn act(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, row: &str) {
    let a = CellAddr::row(SecKey::one(tx.intern("Actions")), RowKey::Named(tx.intern(row)), tx.intern("Action"));
    let _ = eng.run_action(tx, SheetRef::Shape(s), &a);
    recalc_shape(tx, eng, s);
}

// a shape kept for the markers of the probe sheet
fn mk(marked: &mut Vec<ShapeRef>, s: Option<ShapeRef>) -> Option<ShapeRef> {
    marked.extend(s);
    s
}

// a shape data text of an instance
fn data(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, name: &str, v: &str) {
    let _ = orgchart::set_field(tx, eng, s, name, v);
    recalc_shape(tx, eng, s);
}

// a control point of an instance at (x, y) mm on the page
fn handle(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, row: &str, at: (f64, f64)) {
    let f = ops::frame(tx.doc(), s);
    let (px, py) = (num(tx.doc(), s, "PinX"), num(tx.doc(), s, "PinY"));
    let (lx, ly) = (num(tx.doc(), s, "LocPinX"), num(tx.doc(), s, "LocPinY"));
    let _ = f;
    let x = at.0 * MM - px + lx;
    let y = at.1 * MM - py + ly;
    let ctl = tx.intern("Control");
    let r = tx.intern(row);
    let (cx, cy) = (tx.intern("X"), tx.intern("Y"));
    let _ = tx.set_constant(SheetRef::Shape(s), &CellAddr::row(SecKey::one(ctl), RowKey::Named(r), cx), Value::Num(x), Some(Unit::Millimeters));
    let _ = tx.set_constant(SheetRef::Shape(s), &CellAddr::row(SecKey::one(ctl), RowKey::Named(r), cy), Value::Num(y), Some(Unit::Millimeters));
    recalc_shape(tx, eng, s);
}

/// the probe sheet as a drawing: the page and the shapes to mark
fn probe_doc() -> Option<(Document, PageRef, Vec<ShapeRef>)> {
    let docs = all_built();
    let equ = find(&docs, "fluid_equipment")?;
    let kit = find(&docs, "fluid_valve_kit")?;
    let val = find(&docs, "fluid_valves")?;
    let spr = find(&docs, "mech_springs")?;
    let tol = find(&docs, "mech_tolerances")?;
    let scr = find(&docs, "mech_screws")?;
    let sc2 = find(&docs, "mech_screws2")?;
    let wel = find(&docs, "mech_welding")?;
    let st = crate::stencil_business::built("standard").ok()?;
    let (mut doc, page) = sheet_doc(PW, PH)?;
    let mut marked: Vec<ShapeRef> = Vec::new();
    let mut tx = doc.transaction("probe");
    let mut eng = metrics_engine();
    let eng = &mut eng;
    let label = |tx: &mut Transaction, x: f64, y: f64, w: f64, t: &str| {
        put(tx, &st, page, "Text box", (x, y), (w, 5.0), Some(t), &crate::stencil_business::centred);
    };
    put(&mut tx, &st, page, "Text box", (420.0, PH - 8.0), (800.0, 8.0), Some("JD41 Probeblatt: Maschinenbau – Fluidtechnik nach ISO 1219-1, Normteile maßstäblich, Form- und Lagetoleranzen (ISO 1101), Schweißangaben (ISO 2553) – gelbe Raute = Steuerpunkt, blauer Punkt = Verbindungspunkt"), &none);

    // a row of symbols: (stencil, NameU, menu rows, text, caption), x step, bottom line y
    type Cell<'a> = (&'a Document, &'a str, &'a [&'a str], &'a str, &'a str);
    let mut row = |tx: &mut Transaction, eng: &mut Engine, x0: f64, dx: f64, y: f64, title: &str, cells: &[Cell]| {
        let mut x = x0;
        let mut top = 0.0f64;
        for (src, nu, rows, text, cap) in cells.iter() {
            let Some(m) = src.masters().find(|&m| MasterTexts::of(src, m).name_u == *nu) else {
                out(&format!("error: no master {nu}\n"));
                continue;
            };
            let Some(s) = put(tx, src, page, nu, (x, y), (0.0, 0.0), if text.is_empty() { None } else { Some(text) }, &none) else { continue };
            recalc_shape(tx, eng, s);
            for r in rows.iter() {
                act(tx, eng, s, r);
            }
            let _ = m;
            let (ww, hh) = (num(tx.doc(), s, "Width") / MM, num(tx.doc(), s, "Height") / MM);
            let step = dx.max(ww + 12.0);
            top = top.max(hh);
            // the shape's bottom on the line y, its middle in the step
            let d = [((x + step * 0.5) - num(tx.doc(), s, "PinX") / MM) * MM, ((y + hh * 0.5) - num(tx.doc(), s, "PinY") / MM) * MM];
            let along = diagram_core::structure::carried(tx.doc(), &[s]);
            let _ = ops::move_shapes(tx, eng, &along, d);
            marked.push(s);
            label(tx, x + step * 0.5, y - 9.0, step - 2.0, cap);
            x += step;
        }
        put(tx, &st, page, "Text box", (x0 + 400.0, y + top + 12.0), (800.0, 6.0), Some(title), &none);
    };
    row(&mut tx, eng, 10.0, 30.0, 525.0, "Fluidtechnik – Ventile: Wegeventile aus Schaltstellungen (Betätigungen, Ruhe- und Mittelstellung im Kontextmenü), Sperr- und Stromventile (setzen sich in Leitungen)", &[
        (val, "3/2-way valve", &[], "1V1", "3/2 NC, Taster"),
        (val, "3/2-way valve", &["Rest1", "ActLeft9"], "", "3/2 NO, Hebel"),
        (val, "5/2-way valve", &[], "1V2", "5/2 Magnet/Feder"),
        (val, "5/2-way valve", &["ActLeft4", "ActRight4"], "", "5/2 Steuerdruck"),
        (val, "5/3-way valve", &[], "", "5/3 gesperrt"),
        (val, "5/3-way valve", &["Centre1"], "", "5/3 entlüftet"),
        (val, "5/3-way valve", &["Centre2", "ActLeft8", "ActRight8"], "", "5/3 belüftet, Hand"),
        (val, "Non-return valve", &[], "", "Rückschlag"),
        (val, "Non-return valve", &["Spring"], "", "federbelastet"),
        (val, "One-way flow control valve", &[], "", "Drosselrückschl."),
        (val, "Shuttle valve", &[], "", "Wechselventil"),
    ]);
    row(&mut tx, eng, 10.0, 26.0, 445.0, "Fluidtechnik – Geräte und Ventilbaukasten: Quellen, Zylinder (Dämpfung, Magnetkolben), Pumpe/Motor, Aufbereitung, Messgeräte; Körper, Feld, Einsatz, Betätigungen", &[
        (equ, "Pressure source", &[], "", "Druckluft"),
        (equ, "Pressure source", &["Medium1"], "", "hydraulisch"),
        (equ, "Service unit", &[], "0Z1", "Wartungseinheit"),
        (equ, "Double-acting cylinder", &[], "1A1", "doppelt wirkend"),
        (equ, "Double-acting cylinder", &["Cushion2", "Magnet"], "", "Dämpf., Magnet"),
        (equ, "Single-acting cylinder", &[], "", "einfach wirkend"),
        (equ, "Pump or motor", &[], "", "Pumpe hydr."),
        (equ, "Pump or motor", &["Kind1", "Variable", "BothWays"], "", "Motor verstellbar"),
        (equ, "Filter", &[], "", "Filter"),
        (equ, "Silencer", &[], "", "Schalldämpfer"),
        (equ, "Pressure gauge", &[], "", "Manometer"),
        (equ, "Tank", &[], "", "Behälter"),
        (kit, "Valve body 2 positions", &[], "", "Ventilkörper"),
        (kit, "Insert 4 ports crossed", &[], "", "Einsatz gekreuzt"),
        (kit, "Spring", &[], "", "Feder"),
        (kit, "Solenoid", &[], "", "Magnet"),
    ]);
    row(&mut tx, eng, 10.0, 30.0, 345.0, "Normteile maßstäblich (Größe aus den Shape-Daten und im Kontextmenü): Schrauben, Mutter, Scheiben, Gewindestift; Lager, Feder, Zahnrad, Gewindebohrung", &[
        (scr, "Hexagon head screw", &[], "1", "M10x40"),
        (scr, "Hexagon head screw", &["Size7", "Full"], "", "M16x40 ISO 4017"),
        (scr, "Hexagon nut", &[], "", "Mutter M10"),
        (scr, "Hexagon head top view", &[], "", "Sechskant oben"),
        (scr, "Socket head cap screw", &["Size4"], "", "ISK M8x40"),
        (sc2, "Plain washer", &[], "", "Scheibe 10,5"),
        (sc2, "Plain washer top view", &[], "", "Scheibe oben"),
        (sc2, "Slotted set screw", &["Size3"], "", "Gewindestift M6"),
        (spr, "Deep groove ball bearing", &[], "", "6205 Schnitt"),
        (spr, "Deep groove ball bearing", &["View1"], "", "vereinfacht"),
        (spr, "Compression spring", &[], "", "Druckfeder"),
        (spr, "Compression spring", &["View1"], "", "vereinfacht"),
        (spr, "Spur gear", &[], "", "Stirnrad m1,5 z24"),
        (spr, "Tapped hole end view", &[], "", "Gewinde M10"),
    ]);
    row(&mut tx, eng, 10.0, 36.0, 272.0, "Form- und Lagetoleranzen und Schweißangaben: Werte und Bezüge aus den Shape-Daten, Hinweislinie und Pfeil am gelben Punkt", &[
        (tol, "Tolerance frame", &["Leader"], "", "Position Ø A B"),
        (tol, "Tolerance frame", &["Characteristic1", "Leader", "Diameter"], "", "Ebenheit"),
        (tol, "Tolerance frame", &["Characteristic6", "Leader", "Diameter", "Modifier1"], "", "Parallel. (M)"),
        (tol, "Tolerance frame", &["Characteristic13", "Leader", "Diameter"], "", "Gesamtlauf"),
        (tol, "Datum feature", &[], "", "Bezug A"),
        (tol, "Surface texture", &[], "", "Ra 3,2"),
        (tol, "Surface texture", &["Process2", "AllAround"], "", "ohne Abtrag"),
        (wel, "Welding symbol", &[], "", "Kehlnaht a5"),
        (wel, "Welding symbol", &["WeldType2", "Side1", "AllAround"], "", "V-Naht Gegenseite"),
        (wel, "Welding symbol", &["WeldType3", "Side2", "Field"], "", "HV beidseitig"),
        (wel, "Fillet weld", &[], "", "Kehlnaht"),
        (wel, "Single-V butt weld", &[], "", "V-Naht"),
        (wel, "Field weld", &[], "", "Baustelle"),
    ]);

    // ---- a small pneumatic circuit: source -> service unit -> 5/2 valve -> two one-way flow control
    // valves -> double-acting cylinder; silencers at the exhausts
    put(&mut tx, &st, page, "Text box", (200.0, 240.0), (380.0, 6.0), Some("Pneumatik-Schaltplan: Leitungen an den Anschlüssen geklebt, Wartungseinheit und Drosselrückschlagventile in die Leitungen gezogen"), &none);
    let src = mk(&mut marked, put(&mut tx, equ, page, "Pressure source", (40.0, 60.0), (0.0, 0.0), Some("0P1"), &none));
    let v = mk(&mut marked, put(&mut tx, val, page, "5/2-way valve", (170.0, 110.0), (0.0, 0.0), Some("1V1"), &none));
    let cyl = mk(&mut marked, put(&mut tx, equ, page, "Double-acting cylinder", (175.0, 200.0), (0.0, 0.0), Some("1A1"), &none));
    let s3 = mk(&mut marked, put(&mut tx, equ, page, "Silencer", (194.0, 76.0), (0.0, 0.0), None, &none));
    let s5 = mk(&mut marked, put(&mut tx, equ, page, "Silencer", (162.0, 76.0), (0.0, 0.0), None, &none));
    if let (Some(src), Some(v), Some(cyl), Some(s3), Some(s5)) = (src, v, cyl, s3, s5) {
        for s in [src, v, cyl, s3, s5] {
            recalc_shape(&mut tx, eng, s);
        }
        // the valve's points: 0 = port 1, 1 = 2, 2 = 3, 3 = 4, 4 = 5, 5/6 pilot; the cylinder's: 0 = A, 1 = B
        let supply = pipe(&mut tx, eng, kit, page, "Working line", (src, 0), (v, 0));
        let to_a = pipe(&mut tx, eng, kit, page, "Working line", (v, 3), (cyl, 0));
        let to_b = pipe(&mut tx, eng, kit, page, "Working line", (v, 1), (cyl, 1));
        let _ = pipe(&mut tx, eng, kit, page, "Working line", (v, 2), (s3, 0));
        let _ = pipe(&mut tx, eng, kit, page, "Working line", (v, 4), (s5, 0));
        if let Some(sp) = supply {
            let way = glue::path(tx.doc(), sp);
            // the service unit on the longest straight piece of the supply line
            let piece = way.windows(2).max_by(|a, b| {
                let la = (a[1][0] - a[0][0]).abs() + (a[1][1] - a[0][1]).abs();
                let lb = (b[1][0] - b[0][0]).abs() + (b[1][1] - b[0][1]).abs();
                la.partial_cmp(&lb).unwrap_or(core::cmp::Ordering::Equal)
            });
            if let Some(w) = piece {
                let at = ((w[0][0] + w[1][0]) * 0.5 / MM, (w[0][1] + w[1][1]) * 0.5 / MM);
                if let Some((s, _)) = drop_in(&mut tx, eng, equ, page, "Service unit", (at.0, at.1 + 1.0), Some("0Z1")) {
                    marked.push(s);
                }
            }
        }
        for line in [to_a, to_b].into_iter().flatten() {
            let way = glue::path(tx.doc(), line);
            let piece = way.windows(2).find(|w| (w[1][0] - w[0][0]).abs() < 1e-6 && (w[1][1] - w[0][1]).abs() > 22.0 * MM);
            if let Some(w) = piece {
                let at = (w[0][0] / MM + 1.0, (w[0][1] + w[1][1]) * 0.5 / MM);
                if let Some((s, _)) = drop_in(&mut tx, eng, val, page, "One-way flow control valve", at, None) {
                    marked.push(s);
                }
            }
        }
    }

    // ---- a part drawing: a base plate with a rib welded on, the rib's face toleranced against datum
    // A (the plate's lower face), its top face's texture, a socket head cap screw through the plate
    put(&mut tx, &st, page, "Text box", (640.0, 240.0), (380.0, 6.0), Some("Bauteil: Grundplatte mit angeschweißter Rippe, Toleranzrahmen zu Bezug A, Oberflächenangabe, Schweißangabe, Schraube M10"), &none);
    let plate = put(&mut tx, &st, page, "Rectangle", (640.0, 80.0), (220.0, 20.0), None, &none);
    let rib = put(&mut tx, &st, page, "Rectangle", (680.0, 140.0), (20.0, 100.0), None, &none);
    let frame = mk(&mut marked, put(&mut tx, tol, page, "Tolerance frame", (590.0, 160.0), (0.0, 0.0), None, &none));
    let datum = mk(&mut marked, put(&mut tx, tol, page, "Datum feature", (600.0, 40.0), (0.0, 0.0), None, &none));
    let surf = mk(&mut marked, put(&mut tx, tol, page, "Surface texture", (693.0, 196.0), (0.0, 0.0), None, &none));
    let weld = mk(&mut marked, put(&mut tx, wel, page, "Welding symbol", (750.0, 140.0), (0.0, 0.0), None, &none));
    let screw = mk(&mut marked, put(&mut tx, scr, page, "Socket head cap screw", (560.0, 120.0), (0.0, 0.0), None, &none));
    for s in [plate, rib, frame, datum, surf, weld, screw].into_iter().flatten() {
        recalc_shape(&mut tx, eng, s);
    }
    if let Some(f) = frame {
        // perpendicularity 0.1 to A, the arrow on the rib's left face
        act(&mut tx, eng, f, "Characteristic7");
        act(&mut tx, eng, f, "Diameter");
        data(&mut tx, eng, f, "Tolerance", "0,1");
        data(&mut tx, eng, f, "Datum2", "");
        handle(&mut tx, eng, f, "Leader", (670.0, 160.0));
    }
    if let Some(d) = datum {
        handle(&mut tx, eng, d, "Target", (600.0, 70.0));
    }
    if let Some(s) = surf {
        act(&mut tx, eng, s, "Process1");
        data(&mut tx, eng, s, "Requirement", "Ra 6,3");
    }
    if let Some(w) = weld {
        act(&mut tx, eng, w, "Side2");
        data(&mut tx, eng, w, "Size", "a4");
        data(&mut tx, eng, w, "Process", "135");
        handle(&mut tx, eng, w, "Arrow", (690.0, 90.0));
    }
    if let Some(s) = screw {
        set_single(&mut tx, SheetRef::Shape(s), "Angle", -core::f64::consts::FRAC_PI_2, Some(Unit::Degrees));
        recalc_shape(&mut tx, eng, s);
        let (px, py) = (num(tx.doc(), s, "PinX") / MM, num(tx.doc(), s, "PinY") / MM);
        // turned by -90 degrees the head is on top: its lower face (k = d = 10 mm below its top) on
        // the plate's top face at y 90, the shank down through the plate
        let w = num(tx.doc(), s, "Width") / MM;
        let d = [(560.0 - px) * MM, (90.0 + 10.0 - w * 0.5 - py) * MM];
        let along = diagram_core::structure::carried(tx.doc(), &[s]);
        let _ = ops::move_shapes(&mut tx, eng, &along, d);
    }
    let tops: Vec<ShapeRef> = tx.doc().top_shapes(Owner::Page(page)).collect();
    for s in tops {
        recalc_shape(&mut tx, eng, s);
    }
    let _ = tx.commit();
    Some((doc, page, marked))
}

// the page as PNG at `dpi`, computed with the fonts' metrics
fn render_page(doc: &mut Document, page: PageRef, path: &str, dpi: f64) -> bool {
    {
        let mut tx = doc.transaction("recalc");
        let sheets: Vec<SheetRef> = tx.doc().all_shapes(Owner::Page(page)).map(SheetRef::Shape).collect();
        let _ = metrics_engine().recalc(&mut tx, &sheets);
        let _ = tx.commit();
    }
    render_region(doc, page, path, dpi, None)
}

fn render_region(doc: &mut Document, page: PageRef, path: &str, dpi: f64, r: Option<[f64; 4]>) -> bool {
    let mut fonts = crate::render::fonts();
    let mut v = PageView::new(doc, page, &mut fonts, &Options::default());
    let ro = raster::RasterOptions { dpi, region: r.map(|r| r.map(|x| x * MM)), ..Default::default() };
    let Some(img) = raster::render(&mut v, &ro) else { return false };
    let ok = plat::write_file(path, &crate::render::png(&img));
    out(&format!("{} {path} ({} x {})\n", if ok { "wrote" } else { "error: cannot write" }, img.w, img.h));
    ok
}

// the parts of the sheet shown enlarged (mm, y up: x0, y0, x1, y1)
const REGIONS: [[f64; 4]; 6] = [[0.0, 505.0, 841.0, 580.0], [0.0, 425.0, 841.0, 505.0], [0.0, 325.0, 841.0, 432.0], [0.0, 252.0, 841.0, 330.0], [0.0, 0.0, 420.0, 250.0], [420.0, 0.0, 841.0, 250.0]];

/// diagramiotest --write-jd41-probe DIR
pub fn previews(dir: &str) -> i32 {
    let Ok(st) = crate::stencil_business::built("standard") else { return 1 };
    let Some((mut doc, page, marked)) = probe_doc() else { return 1 };
    let ok_vsdx = crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd41.vsdx"));
    let mut plain = doc.clone();
    let mut marks: Vec<([f64; 2], bool)> = Vec::new();
    for &s in &marked {
        marks.extend(ops::controls(&doc, s).into_iter().map(|c| (c.at, true)));
        marks.extend(glue::connection_points(&doc, s).into_iter().map(|p| (p.at, false)));
    }
    let mut tx = doc.transaction("markers");
    for (p, ctl) in marks {
        let (x, y) = (p[0] / MM, p[1] / MM);
        if ctl {
            put(&mut tx, &st, page, "Diamond", (x, y), (2.0, 2.0), None, &|tx, s| paint_marker(tx, s, "#FFD21F", Some("#6B5600")));
        } else {
            put(&mut tx, &st, page, "Ellipse", (x, y), (1.4, 1.4), None, &|tx, s| paint_marker(tx, s, "#2F7FD8", None));
        }
    }
    let _ = tx.commit();
    let mut ok = ok_vsdx && render_page(&mut doc, page, &format!("{dir}/probeblatt-jd41.png"), 150.0);
    for (k, r) in REGIONS.iter().enumerate() {
        ok &= render_region(&mut doc, page, &format!("{dir}/probeblatt-jd41-zeile{}.png", k + 1), 300.0, Some(*r));
    }
    ok &= render_page(&mut plain, page, &format!("{dir}/probeblatt-jd41-ohne-marken.png"), 150.0);
    for (id, file) in [(catalog::CONTOUR, "probeblatt-jd41-kontur.png"), (catalog::CONTRAST, "probeblatt-jd41-kontrast.png")] {
        let Some(d) = catalog::all().into_iter().find(|d| d.id == id) else { continue };
        let mut other = plain.clone();
        let mut tx = other.transaction("design");
        let mut eng = metrics_engine();
        if design_apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), Scope::All, 0).is_ok() {
            let _ = tx.commit();
            ok &= render_page(&mut other, page, &format!("{dir}/{file}"), 150.0);
        }
    }
    if ok { 0 } else { 1 }
}

// ---------------------------------------------------------------- overviews while drawing

/// diagramiotest --write-jd41-overview DIR [FOLDER]: for every JD41 stencil (or the one named)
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

fn variants_sheet(dir: &str, folder: &'static str) -> bool {
    let Ok(src) = built(folder) else {
        out(&format!("error: stencils/{folder} does not build\n"));
        return false;
    };
    let Ok(st) = crate::stencil_business::built("standard") else { return false };
    let masters: Vec<MasterRef> = src.masters().filter(|&m| !hidden(&src, m)).collect();
    let mut plan: Vec<(String, Vec<String>, f64, f64)> = Vec::new();
    for &m in &masters {
        let nu = MasterTexts::of(&src, m).name_u;
        let Some(ms) = master_shape(&src, m) else { continue };
        let (w, h) = (num(&src, ms, "Width") / MM, num(&src, ms, "Height") / MM);
        let rows = action_rows(&src, ms);
        plan.push((nu, rows, w, h));
    }
    // at most 12 columns: a master with more rows continues in the next line
    let cols = plan.iter().map(|p| p.1.len() + 1).max().unwrap_or(1).min(12);
    let cw = plan.iter().map(|p| if p.3 == 0.0 && p.2 == 0.0 { 40.0 } else { p.2 }).fold(20.0f64, f64::max).min(90.0) + 18.0;
    let pw = 60.0 + cw * cols as f64;
    let rh: Vec<f64> = plan.iter().map(|p| (p.3.max(10.0) + 26.0) * ((p.1.len() + 1).div_ceil(cols)) as f64).collect();
    let ph = 20.0 + rh.iter().sum::<f64>();
    let Some((mut doc, page)) = sheet_doc(pw, ph) else { return false };
    let mut tx = doc.transaction("variants");
    let mut eng = metrics_engine();
    let mut y = ph - 14.0;
    for ((nu, rows, w, h), dy) in plan.iter().zip(&rh) {
        let line_h = h.max(10.0) + 26.0;
        put(&mut tx, &st, page, "Text box", (28.0, y - line_h + 18.0 + h * 0.5), (52.0, 6.0), Some(nu), &none);
        for k in 0..=rows.len() {
            let (col, line) = (k % cols, k / cols);
            let base = y - line_h * (line + 1) as f64 + 18.0;
            let x = 60.0 + cw * (col as f64 + 0.5);
            let one_d = *w == 0.0 && *h == 0.0;
            let Some(s) = put(&mut tx, &src, page, nu, (x, base + h * 0.5), (0.0, 0.0), None, &none) else { continue };
            recalc_shape(&mut tx, &mut eng, s);
            if one_d {
                let _ = glue::glue(&mut tx, &mut eng, s, End::Begin, [(x - 18.0) * MM, (base + 5.0) * MM], Target::None);
                let _ = glue::glue(&mut tx, &mut eng, s, End::End, [(x + 18.0) * MM, (base + 5.0) * MM], Target::None);
                let _ = glue::update(&mut tx, &mut eng, &[s]);
            }
            let cap = if k == 0 {
                String::from("(abgelegt)")
            } else {
                act(&mut tx, &mut eng, s, &rows[k - 1]);
                rows[k - 1].clone()
            };
            put(&mut tx, &st, page, "Text box", (x, base - 12.0), (cw - 2.0, 5.0), Some(&cap), &crate::stencil_business::centred);
        }
        y -= dy;
    }
    let _ = tx.commit();
    render_page(&mut doc, page, &format!("{dir}/{folder}-varianten.png"), 110.0)
}

// ---------------------------------------------------------------- the Visio counter-check

/// diagramiotest --write-jd41-gegenprobe DIR: schablonen/ (the eight stencils, metric and US),
/// vorlagen/ (mech_parts and fluid_power, both measures, blank and with their starters), a drawing made
/// from each starter with a PNG, JD41-Probeblatt.vsdx, JD41-Alle-Shapes.vsdx (every master, a page
/// per stencil, each page also as PNG) and JD41-Alle-Varianten.vsdx (every master once per context
/// menu row, a page per stencil)
pub fn gegenprobe(dir: &str) -> i32 {
    let mut ok = true;
    let _ = plat::fs::mkdir_private(&format!("{dir}/schablonen"));
    for folder in FOLDERS {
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
            if folder != "mech_parts" && folder != "fluid_power" {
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
                let name = format!("JD41-{folder}-{starter}");
                ok &= crate::stencil_business::save(&doc, &format!("{dir}/{name}.vsdx"));
                ok &= render_page(&mut doc, page, &format!("{dir}/{name}.png"), 110.0);
            }
        }
    }
    match probe_doc() {
        Some((doc, _, _)) => ok &= crate::stencil_business::save(&doc, &format!("{dir}/JD41-Probeblatt.vsdx")),
        None => ok = false,
    }
    let docs = all_built();
    for (variants, name) in [(false, "JD41-Alle-Shapes"), (true, "JD41-Alle-Varianten")] {
        let Some((mut doc, good, tags)) = all_shapes_doc(&docs, variants) else { return 1 };
        ok &= good;
        ok &= crate::stencil_business::save(&doc, &format!("{dir}/{name}.vsdx"));
        if !variants {
            // a PNG per page, named after its stencil (a stencil of more than 64 masters: -2, -3 ...)
            let pages: Vec<PageRef> = doc.pages().collect();
            for (&p, tag) in pages.iter().zip(&tags) {
                ok &= render_page(&mut doc, p, &format!("{dir}/{name}-{tag}.png"), 150.0);
            }
        }
    }
    if ok { 0 } else { 1 }
}

// every shown master of the stencils, a page per stencil (594 x 420 mm), eight to a row 70 mm apart
// with its German name as text (1-D: a line 40 mm long); with `variants` each master once more per
// context menu row (run on it), the row's name as text; a page that is full continues on the next
fn all_shapes_doc(docs: &[(&str, Document)], variants: bool) -> Option<(Document, bool, Vec<String>)> {
    let mut ok = true;
    let st = crate::stencil_business::built("standard").ok()?;
    let (mut doc, first) = sheet_doc(594.0, 420.0)?;
    let mut tx = doc.transaction("Alle Shapes");
    let mut eng = metrics_engine();
    let mut page = first;
    let mut pages = 0usize;
    let mut tags: Vec<String> = Vec::new();
    for (folder, src) in docs.iter() {
        let title = String::from(diagram_core::instance::StencilTexts::of(src).name(0));
        let mut new_page = |tx: &mut Transaction, k: usize| -> Option<PageRef> {
            let t = if k == 0 { title.clone() } else { format!("{title} {}", k + 1) };
            let u = if k == 0 { String::from(*folder) } else { format!("{folder}-{}", k + 1) };
            tags.push(u.clone());
            if pages == 0 {
                let _ = tx.rename_page(first, &t, &u);
                pages += 1;
                Some(first)
            } else {
                pages += 1;
                tx.add_page_like(first, &t, &u, false, None).ok()
            }
        };
        let Some(p) = new_page(&mut tx, 0) else {
            ok = false;
            continue;
        };
        page = p;
        // what goes on the pages: (master, menu row or 0 for as dropped, its height in mm); eight to a
        // row, a row as high as its highest shape (the standard parts are real size)
        let mut items: Vec<(MasterRef, usize, f64)> = Vec::new();
        for m in src.masters().filter(|&m| !hidden(src, m)) {
            let Some(ms) = master_shape(src, m) else { continue };
            let n = if variants { action_rows(src, ms).len() } else { 0 };
            let h = if glue::is_one_d(src, ms) { 10.0 } else { num(src, ms, "Height") / MM };
            for k in 0..=n {
                if !(variants && k == 0 && n > 0) {
                    items.push((m, k, h.clamp(8.0, 120.0)));
                }
            }
        }
        let mut sheet = 0usize;
        let mut top = 405.0;
        for chunk in items.chunks(8) {
            let hmax = chunk.iter().map(|c| c.2).fold(8.0f64, f64::max);
            if top - hmax - 24.0 < 5.0 {
                sheet += 1;
                top = 405.0;
                match new_page(&mut tx, sheet) {
                    Some(p) => page = p,
                    None => {
                        ok = false;
                        continue;
                    }
                }
            }
            let y = top - hmax * 0.5;
            for (i, &(m, k, _)) in chunk.iter().enumerate() {
                let t = MasterTexts::of(src, m);
                let rows = if k > 0 { master_shape(src, m).map(|ms| action_rows(src, ms)).unwrap_or_default() } else { Vec::new() };
                let x = 37.0 + 70.0 * i as f64;
                let local = instance::import_master(&mut tx, src, m);
                let Ok(s) = local.and_then(|l| instance::place(&mut tx, page, l, x * MM, y * MM, 0)) else {
                    ok = false;
                    continue;
                };
                recalc_shape(&mut tx, &mut eng, s);
                if glue::is_one_d(tx.doc(), s) {
                    let _ = glue::glue(&mut tx, &mut eng, s, End::Begin, [(x - 20.0) * MM, y * MM], Target::None);
                    let _ = glue::glue(&mut tx, &mut eng, s, End::End, [(x + 20.0) * MM, y * MM], Target::None);
                    let _ = glue::update(&mut tx, &mut eng, &[s]);
                }
                if k > 0 {
                    act(&mut tx, &mut eng, s, &rows[k - 1]);
                }
                let cap = if k > 0 { format!("{} {}", t.names[0], rows[k - 1]) } else { t.names[0].clone() };
                put(&mut tx, &st, page, "Text box", (x, top - hmax - 8.0), (66.0, 5.0), Some(&cap), &crate::stencil_business::centred);
            }
            top -= hmax + 24.0;
        }
    }
    let _ = page;
    let _ = tx.commit();
    Some((doc, ok, tags))
}
