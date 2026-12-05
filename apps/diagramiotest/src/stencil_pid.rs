// stencil_pid -- (JD38) the process engineering stencils of apps/JFDiagrammer/stencils (Weitere
// Shapes › Konstruktion › Verfahrenstechnik, SH-085 to SH-092): equipment, valves and pipes after
// ISO 10628-2, instruments after ISA 5.1 and IEC 62424, written by stencils/make_pid.py; own sources
// only
//
//   stencils/pid/<folder>/<measure>   both measures build; write -> read is the same; names and
//                       QuickInfos in five languages, the category engineering; the engine keeps
//                       nothing
//   stencils/pid/grid   every symbol's box a multiple of 10 mm (0.4 in), every connection point on
//                       the 5 mm (0.2 in) grid of the box
//   stencils/pid/drop   every master dropped in French and recalculated: no error values
//   stencils/pid/variants/<master>/<row>   every context menu row run on a fresh instance: no error
//                       values, the drawing changes
//   stencils/pid/inline a valve dropped onto a pipe sits in it: the pipe split, both halves glued
//                       to the valve's ends, the valve on the pipe's line; on a rising piece turned
//                       by 90 degrees; nothing else moved
//   stencils/pid/fields an instrument shows its letters and number from the shape data
//   stencils/pid/pattern a signal line draws its pattern master's marks along its way
//
//   diagramiotest --write-jd38-probe DIR   probeblatt-jd38.png (and .vsdx): symbols of every
//                       stencil with their variants and a small P&ID; control points as yellow
//                       diamonds, connection points as blue dots; -zeileN.png enlarged, -kontur.png
//                       and -kontrast.png in the other designs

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
use diagram_core::{field, ops, orgchart, CellAddr, Document, MasterRef, Owner, PageRef, RowKey, SecKey, ShapeRef, SheetRef, Transaction};
use diagram_io::stencil;
use diagram_io::vsdx::Measure;
use diagram_view::export::raster;
use diagram_view::PageView;

use crate::stencil_business::paint as paint_marker;
use crate::stencil_software::metrics_engine;
use crate::stencil_structs::{none, put, sheet_doc};
use crate::templates::files_of;
use crate::{out, H};

const MM: f64 = 1.0 / 25.4;

// x rounded to the nearest whole number (no_std)
fn rnd(x: f64) -> f64 {
    if x >= 0.0 { (x + 0.5) as i64 as f64 } else { (x - 0.5) as i64 as f64 }
}

/// the stencils of JD38 (folder names)
pub(crate) const FOLDERS: [&str; 8] = ["pid_vessels", "pid_pumps", "pid_heat", "pid_instruments", "pid_annotations", "pid_pipes", "pid_valves", "pid_equipment"];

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

/// the group "stencils/pid"
pub fn run(h: &mut H) {
    let mut docs: Vec<(&'static str, Document)> = Vec::new();
    for folder in FOLDERS {
        for m in [Measure::Metric, Measure::Us] {
            let tag = format!("stencils/pid/{folder}/{}", if m == Measure::Us { "us" } else { "metric" });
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
            h.check(&format!("{tag}/masters"), n > 0 && five && st.category == "engineering" && st.names.iter().all(|x| !x.is_empty()), format!("{n} masters, five languages {five}, category {}", st.category));
            let (cells, written, bad) = crate::stencil_shapes::engine_state(&doc);
            h.check(&format!("{tag}/engine"), bad.is_empty() && written == 0, format!("{cells} formula cells, {written} changed, kept {bad:?}"));
            grid(h, &doc, &format!("{tag}/grid"), if m == Measure::Us { 0.2 } else { 5.0 * MM });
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
    fields(h, &docs);
    pattern(h, &docs);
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
    h.check("stencils/pid/drop", fail.is_empty() && placed == want && kept == 0 && bad.is_empty(), format!("{placed} instances of {want}, recalc kept {kept}, errors {bad:?}{fail}"));
}

// every context menu row on a fresh instance: no error values and the drawing changes (a list's
// row that is checked already draws the same); pipes and signal lines change their line ends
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
                let changed = before != after;
                h.check(&format!("stencils/pid/variants/{nu}/{row}"), ok && bad.is_empty() && changed == !checked, format!("ran {ok}, errors {bad:?}, checked before {checked}, drawing changed {changed}"));
            }
        }
    }
    h.check("stencils/pid/variants", n >= 20, format!("{n} context menu rows"));
}

/// a pipe (`nu` of pid_pipes) from connection point a.1 of a.0 to b.1 of b.0, glued and routed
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

/// a valve `nu` of `src` dropped at (x, y) mm onto the pipe there, as the app does it
/// (autoconn::split_target, autoconn::insert) -> the valve and the new half of the pipe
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

// a valve dropped onto a pipe between two pumps sits in it; on a rising piece it turns
fn inline(h: &mut H, docs: &[(&str, Document)]) {
    let (Some(pumps), Some(pipes), Some(valves)) = (find(docs, "pid_pumps"), find(docs, "pid_pipes"), find(docs, "pid_valves")) else { return };
    let Some((mut doc, page)) = sheet_doc(300.0, 200.0) else { return };
    let owner = Owner::Page(page);
    let mut tx = doc.transaction("inline");
    let mut eng = metrics_engine();
    let a = put(&mut tx, pumps, page, "Pump", (40.0, 50.0), (0.0, 0.0), None, &none);
    let b = put(&mut tx, pumps, page, "Pump", (160.0, 50.0), (0.0, 0.0), None, &none);
    let c = put(&mut tx, pumps, page, "Pump", (160.0, 150.0), (0.0, 0.0), None, &none);
    let (Some(a), Some(b), Some(c)) = (a, b, c) else { return };
    for s in [a, b, c] {
        recalc_shape(&mut tx, &mut eng, s);
    }
    // a straight pipe a -> b, a pipe b (outlet) -> c (inlet) that rises
    let p1 = pipe(&mut tx, &mut eng, pipes, page, "Major pipeline", (a, 1), (b, 0));
    let p2 = pipe(&mut tx, &mut eng, pipes, page, "Major pipeline", (b, 1), (c, 0));
    let (Some(p1), Some(_p2)) = (p1, p2) else { return };
    let before: Vec<[f64; 2]> = [a, b, c].iter().map(|&s| ops::frame(tx.doc(), s).centre()).collect();
    let v1 = drop_in(&mut tx, &mut eng, valves, page, "Gate valve", (100.0, 53.0), Some("V1"));
    // the pipe from b's outlet (170, 50) rises to c: drop the valve near its rising piece
    let way: Vec<[f64; 2]> = glue::path(tx.doc(), _p2);
    let rise = way.windows(2).find(|w| (w[1][0] - w[0][0]).abs() < 1e-6 && (w[1][1] - w[0][1]).abs() > 30.0 * MM).map(|w| [w[0][0] / MM, (w[0][1] + w[1][1]) * 0.5 / MM]);
    let v2 = rise.and_then(|r| drop_in(&mut tx, &mut eng, valves, page, "Globe valve", (r[0] + 2.0, r[1]), Some("V2")));
    let _ = tx.commit();
    let after: Vec<[f64; 2]> = [a, b, c].iter().map(|&s| ops::frame(&doc, s).centre()).collect();
    let (Some((v1, n1)), Some((v2, _))) = (v1, v2) else {
        h.check("stencils/pid/inline", false, format!("valves not inserted: v1 {}, rising piece {rise:?}, v2 {}", v1.is_some(), v2.is_some()));
        return;
    };
    let pts = glue::connection_points(&doc, v1);
    let g1 = glue::glued(&doc, p1);
    let gn = glue::glued(&doc, n1);
    let glued = matches!(g1[1], Target::Point { shape, row } if shape == v1 && row == pts[0].row)
        && matches!(gn[0], Target::Point { shape, row } if shape == v1 && row == pts[1].row)
        && matches!(gn[1], Target::Point { shape, row: 0 } if shape == b);
    // on the line: the valve's ends at the pipe's height 50 mm
    let on = pts.iter().take(2).all(|p| (p.at[1] / MM - 50.0).abs() < 1e-6);
    let still = before.iter().zip(&after).all(|(x, y)| (x[0] - y[0]).abs() < 1e-9 && (x[1] - y[1]).abs() < 1e-9);
    let ang = num(&doc, v2, "Angle").to_degrees();
    let p2s = glue::connection_points(&doc, v2);
    let upright = (ang.abs() - 90.0).abs() < 1e-6 && (p2s[0].at[0] - p2s[1].at[0]).abs() < 1e-9;
    h.check("stencils/pid/inline", glued && on && still && upright, format!("glued {glued} ({g1:?} / {gn:?}), on the line {on}, others still {still}, rising valve at {ang:.1} deg, ends one above the other {upright}"));
    let _ = owner;
    // every other inline master (the inline pump, the flow element, the angle valve ...) goes into a
    // straight pipe: both halves glued to its first two points, the inlet on the pipe's line
    let (Some(instr), Some(heat)) = (find(docs, "pid_instruments"), find(docs, "pid_heat")) else { return };
    let mut bad: Vec<String> = Vec::new();
    let mut n = 0;
    for src in [pumps, valves, instr, heat] {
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
            let (Some(a), Some(b)) = (put(&mut tx, pumps, page, "Pump", (40.0, 50.0), (0.0, 0.0), None, &none), put(&mut tx, pumps, page, "Pump", (200.0, 50.0), (0.0, 0.0), None, &none)) else { return };
            recalc_shape(&mut tx, &mut eng, a);
            recalc_shape(&mut tx, &mut eng, b);
            let Some(p) = pipe(&mut tx, &mut eng, pipes, page, "Major pipeline", (a, 1), (b, 0)) else { return };
            let got = drop_in(&mut tx, &mut eng, src, page, &nu, (120.0, 52.0), None);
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
            let on = (pts[0].at[1] / MM - 50.0).abs() < 1e-6;
            if !glued || !on {
                bad.push(format!("{nu}: glued {glued}, inlet at {:.2} mm", pts[0].at[1] / MM));
            }
        }
    }
    h.check("stencils/pid/inline/all", bad.is_empty() && n >= 20, format!("{n} inline masters, {bad:?}"));
}

// an instrument's text is its letters over its number, from the shape data
fn fields(h: &mut H, docs: &[(&str, Document)]) {
    let Some((mut doc, _, s)) = one(docs, "pid_instruments", "Instrument") else { return };
    let first = field::plain(&doc, s);
    let mut tx = doc.transaction("data");
    let mut eng = Engine::new();
    let ok = orgchart::set_field(&mut tx, &mut eng, s, "Letters", "LIC").is_ok() && orgchart::set_field(&mut tx, &mut eng, s, "Number", "4711").is_ok();
    recalc_shape(&mut tx, &mut eng, s);
    let _ = tx.commit();
    let then = field::plain(&doc, s);
    h.check("stencils/pid/fields", ok && first.replace('\r', "") == "TIC\n101" && then.replace('\r', "") == "LIC\n4711", format!("text {first:?} -> {then:?}"));
    // the double instrument: its right circle (the part Right) shows Letters2 over Number
    let Some((doc, _, s)) = one(docs, "pid_instruments", "Double instrument") else { return };
    let parts: Vec<String> = kids(&doc, s).into_iter().map(|k| field::plain(&doc, k)).collect();
    let main = field::plain(&doc, s);
    h.check("stencils/pid/fields/double", main.replace('\r', "") == "TIC\n101" && parts.iter().any(|t| t.replace('\r', "") == "TSH\n101"), format!("text {main:?}, parts {parts:?}"));
}

// a pneumatic signal line draws more than its plain way: the strokes of its pattern
fn pattern(h: &mut H, docs: &[(&str, Document)]) {
    let Some(src) = find(docs, "pid_instruments") else { return };
    let mut counts = Vec::new();
    for nu in ["Signal line", "Pneumatic signal"] {
        let Some((mut doc, page, s)) = one(docs, "pid_instruments", nu) else { return };
        let _ = src;
        let items = drawn(&mut doc, page, s);
        let strokes: usize = items.iter().map(|i| i.matches("Line(").count()).sum();
        let named = doc.masters().any(|m| MasterTexts::of(&doc, m).name_u == "PID pattern pneumatic");
        counts.push((nu, strokes, named));
    }
    let ok = counts.len() == 2 && counts[1].1 > counts[0].1 + 4 && counts[1].2;
    h.check("stencils/pid/pattern", ok, format!("line pieces drawn, pattern master along: {counts:?}"));
}

// ---------------------------------------------------------------- the probe sheet

const PW: f64 = 594.0;
const PH: f64 = 420.0;

// a menu row run on an instance (as a click does)
fn act(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, row: &str) {
    let a = CellAddr::row(SecKey::one(tx.intern("Actions")), RowKey::Named(tx.intern(row)), tx.intern("Action"));
    let _ = eng.run_action(tx, SheetRef::Shape(s), &a);
    recalc_shape(tx, eng, s);
}

/// the probe sheet as a drawing: the page and the shapes to mark
fn probe_doc() -> Option<(Document, PageRef, Vec<ShapeRef>)> {
    let docs = all_built();
    let ves = find(&docs, "pid_vessels")?;
    let pum = find(&docs, "pid_pumps")?;
    let hea = find(&docs, "pid_heat")?;
    let ins = find(&docs, "pid_instruments")?;
    let ann = find(&docs, "pid_annotations")?;
    let pip = find(&docs, "pid_pipes")?;
    let val = find(&docs, "pid_valves")?;
    let equ = find(&docs, "pid_equipment")?;
    let st = crate::stencil_business::built("standard").ok()?;
    let (mut doc, page) = sheet_doc(PW, PH)?;
    let mut marked: Vec<ShapeRef> = Vec::new();
    let mut tx = doc.transaction("probe");
    let mut eng = metrics_engine();
    let eng = &mut eng;
    let label = |tx: &mut Transaction, x: f64, y: f64, w: f64, t: &str| {
        put(tx, &st, page, "Text box", (x, y), (w, 5.0), Some(t), &crate::stencil_business::centred);
    };
    put(&mut tx, &st, page, "Text box", (210.0, PH - 7.0), (400.0, 8.0), Some("JD38 Probeblatt: Verfahrenstechnik nach ISO 10628-2 und ISA 5.1 im NetLab-Stil – gelbe Raute = Steuerpunkt (Beschriftung), blauer Punkt = Verbindungspunkt (Stutzen)"), &none);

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
            let hh = master_shape(src, m).map_or(10.0 * MM, |ms| num(src, ms, "Height")) / MM;
            let ww = master_shape(src, m).map_or(10.0 * MM, |ms| num(src, ms, "Width")) / MM;
            let step = dx.max(ww + 16.0);
            top = top.max(hh);
            x += step * 0.5;
            let Some(s) = put(tx, src, page, nu, (x, y + hh * 0.5), (0.0, 0.0), if text.is_empty() { None } else { Some(text) }, &none) else { continue };
            recalc_shape(tx, eng, s);
            for r in rows.iter() {
                act(tx, eng, s, r);
            }
            marked.push(s);
            label(tx, x, y - 13.0, step - 2.0, cap);
            x += step * 0.5;
        }
        put(tx, &st, page, "Text box", (x0 + 280.0, y + top + 12.0), (560.0, 6.0), Some(title), &none);
    };
    row(&mut tx, eng, 10.0, 36.0, 320.0, "Geräte – Behälter: Behälter mit Einbauten, Kolonne, Tank, Kugelbehälter (Varianten im Kontextmenü)", &[
        (ves, "Vessel", &[], "B1", "Behälter"),
        (ves, "Vessel", &["Inside1"], "B2", "mit Rührwerk"),
        (ves, "Vessel", &["Inside2"], "B3", "mit Füllkörpern"),
        (ves, "Vessel", &["Inside3"], "B4", "mit Heizmantel"),
        (ves, "Column", &[], "K1", "Kolonne, Böden"),
        (ves, "Column", &["Trays1"], "K2", "Böden gestrichelt"),
        (ves, "Column", &["Trays2"], "K3", "Füllkörper"),
        (ves, "Tank", &[], "T1", "Tank, Kegeldach"),
        (ves, "Tank", &["Roof2"], "T2", "Schwimmdach"),
        (ves, "Tank", &["Roof3"], "T3", "offen"),
        (ves, "Sphere", &[], "T4", "Kugelbehälter"),
        (equ, "Cyclone", &[], "A1", "Zyklon"),
    ]);
    row(&mut tx, eng, 10.0, 34.0, 245.0, "Geräte – Pumpen, Verdichter, Wärmeübertrager; Maschinen", &[
        (pum, "Pump", &[], "P1", "Kreiselpumpe"),
        (pum, "Pump", &["Kind1"], "P2", "Verdrängerpumpe"),
        (pum, "Pump", &["Kind2"], "P3", "Zahnradpumpe"),
        (pum, "Pump", &["Kind4"], "P4", "Membranpumpe"),
        (pum, "Compressor", &[], "V1", "Verdichter"),
        (pum, "Compressor", &["Kind1"], "M1", "Turbine"),
        (pum, "Fan", &[], "V2", "Ventilator"),
        (pum, "Ejector", &[], "P5", "Strahlpumpe"),
        (hea, "Heat exchanger", &[], "W1", "Wärmeübertrager"),
        (hea, "Shell and tube heat exchanger", &[], "W2", "Rohrbündel"),
        (hea, "Plate heat exchanger", &[], "W3", "Platten-WÜ"),
        (hea, "Cooling tower", &[], "W4", "Kühlturm"),
        (equ, "Centrifuge", &[], "Z1", "Zentrifuge"),
    ]);
    row(&mut tx, eng, 10.0, 34.0, 170.0, "Armaturen und Rohrleitungsteile (setzen sich in Leitungen); Stellventil mit Antrieben", &[
        (val, "Valve", &[], "", "allgemein"),
        (val, "Gate valve", &[], "", "Schieber"),
        (val, "Globe valve", &[], "", "Ventil"),
        (val, "Ball valve", &[], "", "Kugelhahn"),
        (val, "Check valve", &[], "", "Rückschlag"),
        (val, "Butterfly valve", &[], "", "Klappe"),
        (val, "Three-way valve", &[], "", "Dreiwege"),
        (val, "Safety valve", &[], "", "Sicherheitsv."),
        (val, "Control valve", &[], "", "Membran"),
        (val, "Control valve", &["Actuator1", "Body0"], "", "Motor, Ventil"),
        (val, "Control valve", &["Actuator2", "Body2"], "", "Magnet, Kugel"),
        (val, "Control valve", &["Actuator3", "Body3"], "", "Kolben, Klappe"),
        (val, "Control valve", &["Actuator4"], "", "Hand"),
        (val, "Flanged joint", &[], "", "Flansch"),
        (val, "Reducer", &[], "", "Reduzierung"),
        (equ, "Motor", &[], "", "Motor"),
        (equ, "Agitator", &["Impeller1"], "", "Rührwerk"),
    ]);
    row(&mut tx, eng, 10.0, 30.0, 105.0, "Instrumente (EMSR) nach ISA 5.1: Ausführung und Ort im Kontextmenü, Text aus den Shape-Daten; EMSR-Stelle nach IEC 62424", &[
        (ins, "Instrument", &[], "", "Gerät, Feld"),
        (ins, "Instrument", &["Place1"], "", "Leitwarte"),
        (ins, "Instrument", &["Place2"], "", "örtl. Tafel"),
        (ins, "Instrument", &["Place3"], "", "verdeckt"),
        (ins, "Instrument", &["Kind1", "Place1"], "", "Leitsystem"),
        (ins, "Instrument", &["Kind2", "Place1"], "", "Rechner"),
        (ins, "Instrument", &["Kind3", "Place1"], "", "SPS"),
        (ins, "PCE request", &[], "", "IEC 62424"),
    ]);
    // signal lines and pipes as short samples, 40 mm long, each with its name
    let mut y = 66.0;
    for (src, nu, cap) in [
        (pip, "Major pipeline", "Hauptleitung (Pfeil am Ende)"),
        (pip, "Minor pipeline", "Nebenleitung"),
        (ins, "Signal line", "Wirkungslinie"),
        (ins, "Pneumatic signal", "pneumatisch"),
        (ins, "Electric signal", "elektrisch"),
        (ins, "Data link", "Daten"),
        (ins, "Capillary tube", "Kapillarrohr"),
        (ins, "Hydraulic signal", "hydraulisch"),
    ] {
        if let Some(s) = put(&mut tx, src, page, nu, (40.0, y), (0.0, 0.0), None, &none) {
            recalc_shape(&mut tx, eng, s);
            let _ = glue::glue(&mut tx, eng, s, End::Begin, [20.0 * MM, y * MM], Target::None);
            let _ = glue::glue(&mut tx, eng, s, End::End, [65.0 * MM, y * MM], Target::None);
            let _ = glue::update(&mut tx, eng, &[s]);
            label(&mut tx, 95.0, y, 50.0, cap);
        }
        y -= 6.0;
    }
    // annotations
    if let Some(s) = put(&mut tx, ann, page, "Interface", (170.0, 60.0), (0.0, 0.0), Some("zu Blatt 2"), &none) {
        recalc_shape(&mut tx, eng, s);
        marked.push(s);
        label(&mut tx, 210.0, 60.0, 30.0, "Übergabestelle");
    }

    // ---- a small P&ID: a vessel feeds a pump, the pump through a gate valve and a control valve
    // into a heat exchanger and on into a tank; LIC 101 holds the vessel's level with the control
    // valve, TI 102 shows the tank's temperature; the valves were dropped onto the pipe
    put(&mut tx, &st, page, "Text box", (460.0, 148.0), (250.0, 6.0), Some("Kleines R&I-Fließbild: Leitungen an den Stutzen geklebt, Armaturen auf die Leitung gezogen"), &none);
    let mut m = |s: Option<ShapeRef>| -> Option<ShapeRef> {
        marked.extend(s);
        s
    };
    let b1 = m(put(&mut tx, ves, page, "Vessel", (360.0, 100.0), (0.0, 0.0), Some("B 101"), &none));
    let p1 = m(put(&mut tx, pum, page, "Pump", (385.0, 45.0), (0.0, 0.0), Some("P 101"), &none));
    let w1 = m(put(&mut tx, hea, page, "Heat exchanger", (480.0, 45.0), (0.0, 0.0), Some("W 101"), &none));
    let t1 = m(put(&mut tx, ves, page, "Tank", (540.0, 100.0), (0.0, 0.0), Some("T 101"), &none));
    let lic = m(put(&mut tx, ins, page, "Instrument", (400.0, 130.0), (0.0, 0.0), None, &none));
    let ti = m(put(&mut tx, ins, page, "Instrument", (580.0, 120.0), (0.0, 0.0), None, &none));
    if let (Some(b1), Some(p1), Some(w1), Some(t1), Some(lic), Some(ti)) = (b1, p1, w1, t1, lic, ti) {
        for s in [b1, p1, w1, t1, lic, ti] {
            recalc_shape(&mut tx, eng, s);
        }
        let _ = orgchart::set_field(&mut tx, eng, lic, "Letters", "LIC");
        let _ = orgchart::set_field(&mut tx, eng, lic, "Number", "101");
        let _ = orgchart::set_field(&mut tx, eng, ti, "Letters", "TI");
        let _ = orgchart::set_field(&mut tx, eng, ti, "Number", "102");
        act(&mut tx, eng, lic, "Kind1");
        act(&mut tx, eng, lic, "Place1");
        // pipes: vessel bottom -> pump suction, pump discharge -> heat exchanger, exchanger -> tank
        let _ = pipe(&mut tx, eng, pip, page, "Major pipeline", (b1, 1), (p1, 0));
        let main = pipe(&mut tx, eng, pip, page, "Major pipeline", (p1, 1), (w1, 0));
        let _ = pipe(&mut tx, eng, pip, page, "Major pipeline", (w1, 1), (t1, 2));
        // the valves dropped onto the pipe pump -> exchanger (at its height, 45 mm)
        let mut cv = None;
        if main.is_some() {
            // the halves that end at a valve without a flow arrow (context menu: Fließrichtung)
            let half = drop_in(&mut tx, eng, val, page, "Gate valve", (415.0, 46.0), Some("V 101")).map(|(s, n)| {
                marked.push(s);
                n
            });
            if let Some(main) = main {
                act(&mut tx, eng, main, "Flow0");
            }
            cv = drop_in(&mut tx, eng, val, page, "Control valve", (445.0, 50.0), Some("LV 101")).map(|(s, _)| {
                marked.push(s);
                s
            });
            if let Some(h) = half {
                act(&mut tx, eng, h, "Flow0");
                let _ = glue::update(&mut tx, eng, &[h]);
            }
        }
        // the signal lines: the vessel's side nozzle to LIC (process connection), LIC to the valve's
        // actuator (electric), the tank to TI
        let sig = |tx: &mut Transaction, eng: &mut Engine, nu: &str, a: (ShapeRef, u32), b: (ShapeRef, u32)| pipe(tx, eng, ins, page, nu, a, b);
        let _ = sig(&mut tx, eng, "Signal line", (b1, 7), (lic, 3));
        if let Some(cv) = cv {
            let _ = sig(&mut tx, eng, "Electric signal", (lic, 1), (cv, 2));
        }
        let _ = sig(&mut tx, eng, "Signal line", (t1, 5), (ti, 3));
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
const REGIONS: [[f64; 4]; 5] = [[0.0, 300.0, 594.0, 400.0], [0.0, 225.0, 594.0, 322.0], [0.0, 150.0, 594.0, 247.0], [0.0, 8.0, 330.0, 182.0], [320.0, 8.0, 594.0, 168.0]];

/// diagramiotest --write-jd38-probe DIR
pub fn previews(dir: &str) -> i32 {
    let Ok(st) = crate::stencil_business::built("standard") else { return 1 };
    let Some((mut doc, page, marked)) = probe_doc() else { return 1 };
    let ok_vsdx = crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd38.vsdx"));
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
    let mut ok = ok_vsdx && render_page(&mut doc, page, &format!("{dir}/probeblatt-jd38.png"), 150.0);
    for (k, r) in REGIONS.iter().enumerate() {
        ok &= render_region(&mut doc, page, &format!("{dir}/probeblatt-jd38-zeile{}.png", k + 1), 300.0, Some(*r));
    }
    ok &= render_page(&mut plain, page, &format!("{dir}/probeblatt-jd38-ohne-marken.png"), 150.0);
    for (id, file) in [(catalog::CONTOUR, "probeblatt-jd38-kontur.png"), (catalog::CONTRAST, "probeblatt-jd38-kontrast.png")] {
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

/// diagramiotest --write-jd38-overview DIR [FOLDER]: for every JD38 stencil (or the one named)
/// DIR/<folder>-alle.png, -alle-kontrast.png (stencil_overview.rs) and <folder>-varianten.png: each
/// master in a row, first as dropped, then once per context menu row run on a fresh instance (its
/// row name under it).  With JFD_SOURCES_DIR the tables as they are on disk (templates::files_of)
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
    // the rows of each master: none (as dropped) and every menu row
    let mut plan: Vec<(String, Vec<String>, f64, f64)> = Vec::new();
    for &m in &masters {
        let nu = MasterTexts::of(&src, m).name_u;
        let Some(ms) = master_shape(&src, m) else { continue };
        let (w, h) = (num(&src, ms, "Width") / MM, num(&src, ms, "Height") / MM);
        let rows = action_rows(&src, ms);
        plan.push((nu, rows, w, h));
    }
    let cols = plan.iter().map(|p| p.1.len() + 1).max().unwrap_or(1);
    let cw = plan.iter().map(|p| if p.3 == 0.0 && p.2 == 0.0 { 40.0 } else { p.2 }).fold(20.0f64, f64::max) + 18.0;
    let pw = 60.0 + cw * cols as f64;
    let rh: Vec<f64> = plan.iter().map(|p| p.3.max(10.0) + 22.0).collect();
    let ph = 20.0 + rh.iter().sum::<f64>();
    let Some((mut doc, page)) = sheet_doc(pw, ph) else { return false };
    let mut tx = doc.transaction("variants");
    let mut eng = metrics_engine();
    let mut y = ph - 14.0;
    for ((nu, rows, w, h), dy) in plan.iter().zip(&rh) {
        let base = y - dy + 16.0;
        put(&mut tx, &st, page, "Text box", (28.0, base + h * 0.5), (52.0, 6.0), Some(nu), &none);
        for k in 0..=rows.len() {
            let x = 60.0 + cw * (k as f64 + 0.5);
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
            put(&mut tx, &st, page, "Text box", (x, base - 9.0), (cw - 2.0, 5.0), Some(&cap), &crate::stencil_business::centred);
        }
        y -= dy;
    }
    let _ = tx.commit();
    render_page(&mut doc, page, &format!("{dir}/{folder}-varianten.png"), 110.0)
}

// ---------------------------------------------------------------- the Visio counter-check

/// diagramiotest --write-jd38-gegenprobe DIR: schablonen/ (the eight stencils, metric and US),
/// vorlagen/ (pid and process_flow, both measures, blank and with their starters), a drawing made
/// from each starter with a PNG, JD38-Probeblatt.vsdx, JD38-Alle-Shapes.vsdx (every master, a page
/// per stencil, each page also as PNG) and JD38-Alle-Varianten.vsdx (every master once per context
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
            if folder != "pid" && folder != "process_flow" {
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
                let name = format!("JD38-{folder}-{starter}");
                ok &= crate::stencil_business::save(&doc, &format!("{dir}/{name}.vsdx"));
                ok &= render_page(&mut doc, page, &format!("{dir}/{name}.png"), 110.0);
            }
        }
    }
    match probe_doc() {
        Some((doc, _, _)) => ok &= crate::stencil_business::save(&doc, &format!("{dir}/JD38-Probeblatt.vsdx")),
        None => ok = false,
    }
    let docs = all_built();
    for (variants, name) in [(false, "JD38-Alle-Shapes"), (true, "JD38-Alle-Varianten")] {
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

// every shown master of the stencils, a page per stencil (594 x 420 mm), ten to a row 50 mm apart
// with its German name as text (1-D: a line 40 mm long); with `variants` each master once more per
// context menu row (run on it), the row's name as text
fn all_shapes_doc(docs: &[(&str, Document)], variants: bool) -> Option<(Document, bool)> {
    let mut ok = true;
    let st = crate::stencil_business::built("standard").ok()?;
    let (mut doc, first) = sheet_doc(594.0, 420.0)?;
    let mut tx = doc.transaction("Alle Shapes");
    let mut eng = metrics_engine();
    let mut page = first;
    for (k, (folder, src)) in docs.iter().enumerate() {
        let title = String::from(diagram_core::instance::StencilTexts::of(src).name(0));
        if k == 0 {
            let _ = tx.rename_page(page, &title, folder);
        } else {
            match tx.add_page_like(first, &title, folder, false, None) {
                Ok(p) => page = p,
                Err(_) => {
                    ok = false;
                    continue;
                }
            }
        }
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
                put(&mut tx, &st, page, "Text box", (x, y - 18.0), (52.0, 5.0), Some(&cap), &crate::stencil_business::centred);
            }
        }
    }
    let _ = tx.commit();
    Some((doc, ok))
}
