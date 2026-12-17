// stencil_notations -- (JD43) the flowchart norms and the older software notations of P3: IDEF0
// (SH-017, FIPS 183), SDL (SH-020, ITU-T Z.100), miscellaneous flowchart shapes (SH-022), EXPRESS-G
// (SH-279, ISO 10303-11), Jackson (SH-280), ORM (SH-281), ROOM (SH-282); own sources only
// (stencils/make_notations.py)
//
//   diagramiotest --write-jd43-overview DIR   <folder>-alle.png and -alle-kontrast.png of the seven
//   diagramiotest --write-jd43-probe DIR      probeblatt-jd43.vsdx and a PNG per page: shapes of each
//                       stencil, a small IDEF0 diagram, a small SDL process, an ORM fact type
//   diagramiotest --write-jd43-gegenprobe DIR   the stencils, the templates, a drawing from each
//                       starter, the probe sheet and every master for the Visio counter-check
//   diagramiotest --check --only stencils/notations   (run()): both measures build and read back, five
//                       languages, the engine keeps every value, every master dropped in French, every
//                       row of every context menu run, the ICOM sides of IDEF0, roles of ORM fact types

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::design::apply::{self as design_apply, Scope};
use diagram_core::design::catalog;
use diagram_core::formula::Engine;
use diagram_core::glue::{self, End, Target};
use diagram_core::instance::{self, MasterTexts, StencilTexts};
use diagram_core::render::Options;
use diagram_core::{CellAddr, DocKind, Document, Owner, PageRef, RowKey, SecKey, ShapeRef, SheetRef, Transaction, Unit, Value};
use diagram_io::stencil;
use diagram_io::vsdx::{self, Measure};
use diagram_view::export::raster;
use diagram_view::PageView;

use crate::stencil_structs::{none, put, set_single};
use crate::templates::files_of;
use crate::{out, H};

mod probe;

const MM: f64 = 1.0 / 25.4;

/// the stencils of JD43 (folder names)
pub(crate) const FOLDERS: [&str; 7] = ["idef0", "sdl", "flowchart_misc", "express_g", "jackson", "orm", "room"];

/// the templates of JD43 (folder names)
pub(crate) const TEMPLATES: [&str; 2] = ["idef0", "sdl"];

fn category_of(folder: &str) -> &'static str {
    match folder {
        "idef0" | "sdl" | "flowchart_misc" => "flowchart",
        _ => "software",
    }
}

/// stencil `folder` built (metric)
pub(crate) fn built(folder: &'static str) -> Result<Document, String> {
    stencil::build(&files_of("stencils", folder), Measure::Metric).map(|b| b.doc).map_err(|e| format!("stencils/{folder}/{e}"))
}

fn exists(folder: &'static str) -> bool {
    files_of("stencils", folder)("stencil.txt").is_some()
}

/// diagramiotest --write-jd43-overview DIR
pub fn overview(dir: &str) -> i32 {
    let mut ok = true;
    for f in FOLDERS {
        if exists(f) {
            ok &= crate::stencil_overview::write(dir, f);
        }
    }
    if ok { 0 } else { 1 }
}

// ---------------------------------------------------------------- helpers

// a page of w x h mm at 1:1, named
fn add_page(doc: &mut Document, first: bool, name: &str, w: f64, h: f64) -> Option<PageRef> {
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
    set_single(&mut tx, sheet, "PageWidth", w * MM, Some(Unit::Millimeters));
    set_single(&mut tx, sheet, "PageHeight", h * MM, Some(Unit::Millimeters));
    set_single(&mut tx, sheet, "DrawingSizeType", 3.0, None);
    let _ = tx.rename_page(page, name, name);
    let _ = tx.commit();
    Some(page)
}

fn subtree(doc: &Document, s: ShapeRef) -> Vec<SheetRef> {
    let mut sheets = Vec::new();
    let mut stack = alloc::vec![s];
    while let Some(c) = stack.pop() {
        sheets.push(SheetRef::Shape(c));
        if let Some(sh) = doc.shape(c) {
            stack.extend(sh.children());
        }
    }
    sheets
}

fn recalc(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef) {
    let sheets = subtree(tx.doc(), s);
    let _ = eng.recalc(tx, &sheets);
}

// an instance of `nu` with its pin at p (mm), w x h mm (0: the master's), a text
fn at(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, p: (f64, f64), size: (f64, f64), text: Option<&str>) -> Option<ShapeRef> {
    let s = put(tx, src, page, nu, p, size, text, &none);
    if s.is_none() {
        out(&format!("error: no master {nu}\n"));
    }
    let s = s?;
    recalc(tx, eng, s);
    Some(s)
}

/// where an end of a connector goes: a connection point (row from 0) of a shape, a whole shape, or
/// free at a point of the page (mm)
#[derive(Clone, Copy)]
pub(crate) enum Spot {
    Point(ShapeRef, u32),
    Shape(ShapeRef),
    Free(f64, f64),
}

fn spot_at(tx: &Transaction, s: Spot) -> Option<([f64; 2], Target)> {
    Some(match s {
        Spot::Point(sh, row) => (glue::connection_points(tx.doc(), sh).into_iter().find(|c| c.row == row)?.at, Target::Point { shape: sh, row }),
        Spot::Shape(sh) => (diagram_core::ops::frame(tx.doc(), sh).centre(), Target::Shape(sh)),
        Spot::Free(x, y) => ([x * MM, y * MM], Target::None),
    })
}

// a connector of master `nu` from a to b, glued (or free) and routed
fn connect(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, a: Spot, b: Spot, text: Option<&str>) -> Option<ShapeRef> {
    let (pa, ta) = spot_at(tx, a)?;
    let (pb, tb) = spot_at(tx, b)?;
    let w = put(tx, src, page, nu, ((pa[0] + pb[0]) * 0.5 / MM, (pa[1] + pb[1]) * 0.5 / MM), (0.0, 0.0), text, &none);
    if w.is_none() {
        out(&format!("error: no master {nu}\n"));
    }
    let w = w?;
    recalc(tx, eng, w);
    glue::glue(tx, eng, w, End::Begin, pa, ta).ok()?;
    glue::glue(tx, eng, w, End::End, pb, tb).ok()?;
    glue::update(tx, eng, &[w]).ok()?;
    recalc(tx, eng, w);
    Some(w)
}

// a shape data value: a number or a string
fn prop(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, row: &str, v: Value) {
    let a = CellAddr::row(SecKey::one(tx.intern("Property")), RowKey::Named(tx.intern(row)), tx.intern("Value"));
    let _ = tx.set_constant(SheetRef::Shape(s), &a, v, None);
    let _ = eng.recalc_cells(tx, &[(SheetRef::Shape(s), a)]);
    recalc(tx, eng, s);
}

// a row of the shape's context menu, as a click does
fn run_action(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, row: &str) -> bool {
    let a = CellAddr::row(SecKey::one(tx.intern("Actions")), RowKey::Named(tx.intern(row)), tx.intern("Action"));
    let ok = eng.run_action(tx, SheetRef::Shape(s), &a).is_ok();
    recalc(tx, eng, s);
    ok
}

// a control handle moved to p (mm, the shape's local coordinates)
fn control(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, row: &str, p: (f64, f64)) {
    let sk = SecKey::one(tx.intern("Control"));
    let rk = RowKey::Named(tx.intern(row));
    let x = CellAddr::row(sk, rk, tx.intern("X"));
    let y = CellAddr::row(sk, rk, tx.intern("Y"));
    let _ = tx.set_constant(SheetRef::Shape(s), &x, Value::Num(p.0 * MM), Some(Unit::Millimeters));
    let _ = tx.set_constant(SheetRef::Shape(s), &y, Value::Num(p.1 * MM), Some(Unit::Millimeters));
    let _ = eng.recalc_cells(tx, &[(SheetRef::Shape(s), x), (SheetRef::Shape(s), y)]);
    recalc(tx, eng, s);
}

// the design NetLab on every page (Visio draws a page without a theme of its own in its default theme)
fn netlab(doc: &mut Document) {
    let Some(d) = catalog::all().into_iter().find(|d| d.id == catalog::NETLAB) else { return };
    let mut tx = doc.transaction("design");
    let mut eng = Engine::new();
    if design_apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), Scope::All, 0).is_ok() {
        let _ = tx.commit();
    }
}

// the page as PNG at `dpi`
fn render_page(doc: &mut Document, page: PageRef, path: &str, dpi: f64) -> bool {
    {
        let mut tx = doc.transaction("recalc");
        let sheets: Vec<SheetRef> = tx.doc().all_shapes(Owner::Page(page)).map(SheetRef::Shape).collect();
        let _ = crate::stencil_software::metrics_engine().recalc(&mut tx, &sheets);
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

fn find<'d>(docs: &'d [(&str, Document)], f: &str) -> Option<&'d Document> {
    docs.iter().find(|(n, _)| *n == f).map(|(_, d)| d)
}

fn all_built() -> Vec<(&'static str, Document)> {
    let mut v = Vec::new();
    for f in FOLDERS {
        if !exists(f) {
            continue;
        }
        match built(f) {
            Ok(d) => v.push((f, d)),
            Err(e) => out(&format!("error: {e}\n")),
        }
    }
    v
}

// ---------------------------------------------------------------- the probe sheet

/// diagramiotest --write-jd43-probe DIR
pub fn probe(dir: &str) -> i32 {
    let Some(mut doc) = probe::probe_doc() else { return 1 };
    let mut ok = crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd43.vsdx"));
    let pages: Vec<PageRef> = doc.pages().collect();
    for (k, &pg) in pages.iter().enumerate() {
        ok &= render_page(&mut doc, pg, &format!("{dir}/probeblatt-jd43-{}.png", k + 1), 150.0);
    }
    if ok { 0 } else { 1 }
}

// ---------------------------------------------------------------- the checks (stencils/notations)

/// diagramiotest --check --only stencils/notations
pub fn run(h: &mut H) {
    for folder in FOLDERS {
        if !exists(folder) {
            h.check(&format!("stencils/notations/{folder}"), false, String::from("no stencil.txt"));
            continue;
        }
        for m in [Measure::Metric, Measure::Us] {
            let tag = format!("stencils/notations/{folder}/{}", if m == Measure::Us { "us" } else { "metric" });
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
                t.names.iter().chain(t.prompts.iter()).chain(t.keywords.iter()).all(|x| !x.is_empty())
            });
            let st = StencilTexts::of(&doc);
            let want = category_of(folder);
            h.check(&format!("{tag}/masters"), n > 0 && five && st.category == want && st.names.iter().all(|x| !x.is_empty()), format!("{n} masters, five languages {five}, category {} (want {want})", st.category));
            let (cells, written, bad) = crate::stencil_shapes::engine_state(&doc);
            // the IDEF0 form shows the document's dates: no clock and no saved file here (JD31)
            let bad: Vec<String> = bad.into_iter().filter(|b| !crate::stencil_plans::env_dependent(b)).collect();
            h.check(&format!("{tag}/engine"), bad.is_empty() && written == 0, format!("{cells} formula cells, {written} changed, kept {bad:?}"));
        }
    }
    let docs = all_built();
    if docs.len() != FOLDERS.len() {
        return;
    }
    drop_all(h, &docs);
    actions(h, &docs);
    probe::checks(h, &docs);
}

// every master dropped in French and recalculated: no error values, nothing kept
fn drop_all(h: &mut H, docs: &[(&str, Document)]) {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = add_page(&mut doc, true, "drop", 420.0, 297.0) else { return };
    let fr = instance::lang_index("fr").unwrap_or(4);
    let mut tx = doc.transaction("drop");
    let mut eng = Engine::new();
    let (mut placed, mut kept, mut fail, mut want) = (0usize, 0usize, String::new(), 0usize);
    for (k, (_, src)) in docs.iter().enumerate() {
        want += src.masters().count();
        for (i, m) in src.masters().enumerate() {
            let nu = MasterTexts::of(src, m).name_u;
            let p = (10.0 + 7.0 * i as f64, 20.0 + 30.0 * k as f64);
            match instance::import_master(&mut tx, src, m).and_then(|local| instance::place(&mut tx, page, local, p.0 * MM, p.1 * MM, fr)) {
                Ok(s) => {
                    let sheets = subtree(tx.doc(), s);
                    kept += eng.recalc(&mut tx, &sheets).map_or(usize::MAX / 2, |r| r.kept.len());
                    placed += 1;
                }
                Err(e) => fail.push_str(&format!(" {nu}: {e:?}")),
            }
        }
    }
    let _ = tx.commit();
    let (_, _, bad) = crate::stencil_shapes::engine_state(&doc);
    let env = bad.iter().filter(|b| crate::stencil_plans::env_dependent(b)).count();
    let bad: Vec<String> = bad.into_iter().filter(|b| !crate::stencil_plans::env_dependent(b)).collect();
    let kept = kept.saturating_sub(env);
    h.check("stencils/notations/drop", fail.is_empty() && placed == want && kept == 0 && bad.is_empty(), format!("{placed} instances of {want}, recalc kept {kept}, errors {bad:?}{fail}"));
}

// the Actions rows of a shape: (name, FlyoutChild, Checked, Disabled)
fn action_rows(doc: &Document, s: ShapeRef) -> Vec<(String, bool, bool, bool)> {
    let Some(sec) = doc.sym("Actions") else { return Vec::new() };
    doc.section_rows(SheetRef::Shape(s), SecKey::one(sec))
        .into_iter()
        .filter_map(|r| match r.key() {
            RowKey::Named(n) => Some((String::from(doc.str(n)), r.flag("FlyoutChild"), r.flag("Checked"), r.flag("Disabled"))),
            RowKey::Index(_) => None,
        })
        .collect()
}

// a drawing with an instance of `nu` from `src` dropped in language `lang`
fn one(src: &Document, nu: &str, lang: usize) -> Option<(Document, ShapeRef)> {
    let m = src.masters().find(|&m| MasterTexts::of(src, m).name_u == nu)?;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let page = add_page(&mut doc, true, "one", 297.0, 210.0)?;
    let s = {
        let mut tx = doc.transaction("drop");
        let local = instance::import_master(&mut tx, src, m).ok()?;
        let s = instance::place(&mut tx, page, local, 100.0 * MM, 100.0 * MM, lang).ok()?;
        recalc(&mut tx, &mut Engine::new(), s);
        let _ = tx.commit();
        s
    };
    Some((doc, s))
}

// every row of every context menu run as a click: a list's entry ends ticked, the others of its list
// not; a switch row changes its tick; the engine keeps no value
fn actions(h: &mut H, docs: &[(&str, Document)]) {
    let (mut run, mut bad) = (0usize, Vec::new());
    for (folder, src) in docs {
        for m in src.masters() {
            let nu = MasterTexts::of(src, m).name_u;
            let Some((doc0, s0)) = one(src, &nu, 0) else {
                bad.push(format!("{folder}/{nu}: no drop"));
                continue;
            };
            let rows = action_rows(&doc0, s0);
            let mut parent = String::new();
            for (k, (name, child, checked0, disabled)) in rows.iter().enumerate() {
                let is_list = rows.get(k + 1).is_some_and(|r| r.1);
                if !child {
                    parent = name.clone();
                    if is_list {
                        continue;
                    }
                }
                if *disabled {
                    continue;
                }
                let mut doc = doc0.clone();
                let mut tx = doc.transaction("action");
                let mut eng = Engine::new();
                let ok = run_action(&mut tx, &mut eng, s0, name);
                let _ = tx.commit();
                run += 1;
                let after = action_rows(&doc, s0);
                let mut right = ok;
                if *child {
                    let mut list = false;
                    for (n2, c2, checked, _) in &after {
                        if !c2 {
                            list = *n2 == parent;
                            continue;
                        }
                        if list && (*checked != (n2 == name)) {
                            right = false;
                        }
                    }
                } else if after.iter().find(|r| r.0 == *name).is_some_and(|r| r.2 == *checked0) {
                    right = false;
                }
                let (_, _, kept) = crate::stencil_shapes::engine_state(&doc);
                let kept: Vec<String> = kept.into_iter().filter(|b| !crate::stencil_plans::env_dependent(b)).collect();
                if !right || !kept.is_empty() {
                    bad.push(format!("{folder}/{nu} {name} {kept:?}"));
                }
            }
        }
    }
    h.check("stencils/notations/actions", bad.is_empty() && run > 0, format!("{run} rows run {bad:?}"));
}

pub(crate) use probe::gegenprobe;
