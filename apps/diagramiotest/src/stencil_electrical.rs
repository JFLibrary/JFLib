// stencil_electrical -- (JD30) the electrical stencils of apps/JFDiagrammer/stencils: "Grundlegende
// Elemente (Elektro)" (elec_basic, SH-061) and "Halbleiter" (elec_semi, SH-063), IEC 60617 in its
// DIN EN form, written by stencils/make_electrical.py; own sources only
//
//   stencils/electrical/<folder>/<measure>   both measures build; write -> read is the same;
//                       names and QuickInfos in five languages, the category engineering; the
//                       engine keeps nothing
//   stencils/electrical/grid   every symbol's box a multiple of 10 mm (0.4 in), every terminal on
//                       the 5 mm (0.2 in) grid of the box
//   stencils/electrical/drop   every master dropped in French and recalculated: no error values
//   stencils/electrical/variants/<master>/<row>   every context menu row run on a fresh instance:
//                       no error values, the drawing changes (a toggle twice: back as it was)
//   stencils/electrical/pins   the wiper of a potentiometer and the gate of a thyristor move their
//                       connection point with the variant
//   stencils/electrical/upright   a turned symbol keeps its text upright and beside it
//   stencils/electrical/wire   a wire glued to two terminals: both ends glued, no line ends
//
//   diagramiotest --write-jd30-probe DIR   probeblatt-jd30.png (and .vsdx): symbols of both
//                       stencils with their variants and a small circuit glued with wires;
//                       control points as yellow diamonds, connection points as blue dots;
//                       -zeileN.png enlarged, -kontur.png and -kontrast.png in the other designs
//   diagramiotest --write-jd30-gegenprobe DIR   the files of the Visio counter-check

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::design::apply::{self as design_apply, Scope};
use diagram_core::design::catalog;
use diagram_core::formula::Engine;
use diagram_core::glue::{self, End, Target};
use diagram_core::instance::{self, MasterTexts};
use diagram_core::render::Options;
use diagram_core::{ops, CellAddr, Document, MasterRef, Owner, PageRef, RowKey, SecKey, ShapeRef, SheetRef, Text, Transaction, Unit};
use diagram_io::stencil;
use diagram_io::vsdx::Measure;
use diagram_view::export::raster;
use diagram_view::PageView;

use crate::stencil_business::paint as paint_marker;
use crate::stencil_structs::{none, put, set_single, sheet_doc};
use crate::stencil_software::metrics_engine;
use crate::templates::files_of;
use crate::{out, H};

const MM: f64 = 1.0 / 25.4;

// x rounded to the nearest whole number (no_std)
fn rnd(x: f64) -> f64 {
    if x >= 0.0 { (x + 0.5) as i64 as f64 } else { (x - 0.5) as i64 as f64 }
}

/// the stencils of JD30 and (JD35) the P3 electrical stencils (folder names); a folder without a
/// stencil.txt yet is left out (present)
pub(crate) const FOLDERS: [&str; 15] = [
    "elec_basic", "elec_semi", "elec_logic", "elec_assemblies", "elec_qualifying", "elec_ic", "elec_maps", "elec_rotating",
    "elec_switches", "elec_connectors", "elec_telecom", "elec_transformers", "elec_rf", "elec_maintenance", "elec_paths",
];

/// (JD35) the folders of FOLDERS that have a stencil
pub(crate) fn present() -> Vec<&'static str> {
    FOLDERS.iter().copied().filter(|f| files_of("stencils", f)("stencil.txt").is_some()).collect()
}

fn built(folder: &'static str) -> Result<Document, String> {
    stencil::build(&files_of("stencils", folder), Measure::Metric).map(|b| b.doc).map_err(|e| format!("stencils/{folder}/{e}"))
}

pub(crate) fn all_built() -> Vec<(&'static str, Document)> {
    let mut v = Vec::new();
    for f in present() {
        match built(f) {
            Ok(d) => v.push((f, d)),
            Err(e) => out(&format!("error: {e}\n")),
        }
    }
    v
}

pub(crate) fn find<'d>(docs: &'d [(&str, Document)], f: &str) -> Option<&'d Document> {
    docs.iter().find(|(n, _)| *n == f).map(|(_, d)| d)
}

pub(crate) fn recalc_shape(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef) {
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

pub(crate) fn num(doc: &Document, s: ShapeRef, n: &str) -> f64 {
    crate::stencils::cell(doc, SheetRef::Shape(s), None, None, n).and_then(|c| c.value.num()).unwrap_or(f64::NAN)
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
pub(crate) fn one(docs: &[(&str, Document)], folder: &str, nu: &str) -> Option<(Document, PageRef, ShapeRef)> {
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

pub(crate) fn run_action(doc: &mut Document, s: ShapeRef, row: &str) -> bool {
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

fn master_shape(doc: &Document, m: MasterRef) -> Option<ShapeRef> {
    doc.master(m).and_then(|x| x.master_shape()).map(|slot| ShapeRef { owner: Owner::Master(m), slot })
}

/// the group "stencils/electrical"
pub fn run(h: &mut H) {
    let mut docs: Vec<(&'static str, Document)> = Vec::new();
    let folders = present();
    for &folder in &folders {
        for m in [Measure::Metric, Measure::Us] {
            let tag = format!("stencils/electrical/{folder}/{}", if m == Measure::Us { "us" } else { "metric" });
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
            h.check(&format!("{tag}/masters"), n > 0 && five && st.category == "electrical" && st.names.iter().all(|x| !x.is_empty()), format!("{n} masters, five languages {five}, category {}", st.category));
            let (cells, written, bad) = crate::stencil_shapes::engine_state(&doc);
            h.check(&format!("{tag}/engine"), bad.is_empty() && written == 0, format!("{cells} formula cells, {written} changed, kept {bad:?}"));
            grid(h, &doc, &format!("{tag}/grid"), if m == Measure::Us { 0.2 } else { 5.0 * MM });
            if m == Measure::Metric {
                docs.push((folder, doc));
            }
        }
    }
    if docs.len() != folders.len() {
        return;
    }
    drop_all(h, &docs);
    variants(h, &docs);
    pins(h, &docs);
    upright(h, &docs);
    wire(h, &docs);
    // (JD35) the P3 stencils: growing symbols, straight lines, the forms of VL-40
    crate::stencil_electrical2::run(h, &docs);
}

// every symbol's box a multiple of two grid steps, every connection point on the grid of the box
fn grid(h: &mut H, doc: &Document, tag: &str, step: f64) {
    let mut bad = Vec::new();
    for m in doc.masters() {
        let nu = MasterTexts::of(doc, m).name_u;
        let Some(s) = master_shape(doc, m) else { continue };
        if diagram_core::glue::is_one_d(doc, s) {
            continue;
        }
        let (w, hh) = (num(doc, s, "Width"), num(doc, s, "Height"));
        let on = |v: f64, k: f64| ((v / (step * k)) - rnd(v / (step * k))).abs() < 1e-6;
        if !on(w, 2.0) || !on(hh, 2.0) {
            bad.push(format!("{nu}: box {:.2} x {:.2}", w / step, hh / step));
            continue;
        }
        // the points in the master's own coordinates (its page is the master page, pin at the box's middle)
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
    h.check("stencils/electrical/drop", fail.is_empty() && placed == want && kept == 0 && bad.is_empty(), format!("{placed} instances of {want}, recalc kept {kept}, errors {bad:?}{fail}"));
}

// every context menu row on a fresh instance: no error values and the drawing changes
fn variants(h: &mut H, docs: &[(&str, Document)]) {
    let mut n = 0;
    for (folder, src) in docs {
        for m in src.masters() {
            let nu = MasterTexts::of(src, m).name_u;
            let Some((doc0, page, s)) = one(docs, folder, &nu) else { continue };
            let rows = action_rows(&doc0, s);
            for row in rows {
                n += 1;
                let mut doc = doc0.clone();
                let before = drawn(&mut doc, page, s);
                let ok = run_action(&mut doc, s, &row);
                let after = drawn(&mut doc, page, s);
                let (_, _, bad) = crate::stencil_shapes::engine_state(&doc);
                // a list's row that is already checked (the default) draws the same, any other
                // row changes the drawing; a toggle (NOT) always changes it
                let (Some(sec), Some(r), Some(c), Some(ac)) = (doc0.sym("Actions"), doc0.sym(&row), doc0.sym("Checked"), doc0.sym("Action")) else { continue };
                let checked = doc0.resolve(SheetRef::Shape(s), &CellAddr::row(SecKey::one(sec), RowKey::Named(r), c)).num() == Some(1.0);
                let toggle = doc0.resolve(SheetRef::Shape(s), &CellAddr::row(SecKey::one(sec), RowKey::Named(r), ac)).cell.is_some_and(|c| matches!(c.formula, diagram_core::Formula::Expr(f) if doc0.str(f).contains("NOT(")));
                let changed = before != after;
                h.check(&format!("stencils/electrical/variants/{nu}/{row}"), ok && bad.is_empty() && changed == (toggle || !checked), format!("ran {ok}, errors {bad:?}, toggle {toggle}, checked before {checked}, drawing changed {changed}"));
            }
        }
    }
    h.check("stencils/electrical/variants", n >= 8, format!("{n} context menu rows"));
}

// the potentiometer's wiper point and the thyristor's gate point follow the variant
fn pins(h: &mut H, docs: &[(&str, Document)]) {
    let pt = |doc: &Document, s: ShapeRef, row: u32| glue::connection_points(doc, s).into_iter().find(|p| p.row == row).map(|p| [rnd(p.at[0] / MM * 10.0) / 10.0, rnd(p.at[1] / MM * 10.0) / 10.0]);
    if let Some((mut doc, _, s)) = one(docs, "elec_basic", "Resistor") {
        let a = pt(&doc, s, 2);
        let ok = run_action(&mut doc, s, "Type2");
        let b = pt(&doc, s, 2);
        // the box 20 x 10 mm centred on (100, 100): left terminal (90, 100), wiper (100, 105)
        h.check("stencils/electrical/pins/potentiometer", ok && a == Some([90.0, 100.0]) && b == Some([100.0, 105.0]), format!("wiper point {a:?} -> {b:?}"));
    }
    if let Some((mut doc, _, s)) = one(docs, "elec_semi", "Thyristor") {
        let a = pt(&doc, s, 2);
        let ok = run_action(&mut doc, s, "Gate2");
        let b = pt(&doc, s, 2);
        h.check("stencils/electrical/pins/thyristor", ok && a == Some([105.0, 90.0]) && b == Some([95.0, 90.0]), format!("gate point {a:?} -> {b:?}"));
    }
}

// turned by 90 degrees: TxtAngle -90 degrees (upright on the page), the text block beside the box
fn upright(h: &mut H, docs: &[(&str, Document)]) {
    let Some((mut doc, _, s)) = one(docs, "elec_basic", "Resistor") else { return };
    let mut tx = doc.transaction("turn");
    let _ = tx.set_text(s, Some(Text::plain("R1")));
    set_single(&mut tx, SheetRef::Shape(s), "Angle", core::f64::consts::FRAC_PI_2, Some(Unit::Degrees));
    let mut eng = metrics_engine();
    recalc_shape(&mut tx, &mut eng, s);
    let _ = tx.commit();
    let ta = num(&doc, s, "TxtAngle").to_degrees();
    let (ty, tw, hh) = (num(&doc, s, "TxtPinY"), num(&doc, s, "TxtWidth"), num(&doc, s, "Height"));
    // the box's local top is the page's left: the text's middle half its width beyond it
    let ok = (ta + 90.0).abs() < 1e-6 && (ty - (hh + 1.0 * MM + tw * 0.5)).abs() < 1e-6;
    h.check("stencils/electrical/upright", ok, format!("TxtAngle {ta:.1} deg, TxtPinY {:.2} mm (height {:.1}, text width {:.2})", ty / MM, hh / MM, tw / MM));
}

// a wire between two resistors' terminals: glued at both ends, no line ends
fn wire(h: &mut H, docs: &[(&str, Document)]) {
    let Some(src) = find(docs, "elec_basic") else { return };
    let Some((mut doc, page)) = sheet_doc(200.0, 150.0) else { return };
    let mut tx = doc.transaction("wire");
    let mut eng = Engine::new();
    let a = put(&mut tx, src, page, "Resistor", (50.0, 50.0), (0.0, 0.0), None, &none);
    let b = put(&mut tx, src, page, "Resistor", (110.0, 80.0), (0.0, 0.0), None, &none);
    let (Some(a), Some(b)) = (a, b) else { return };
    recalc_shape(&mut tx, &mut eng, a);
    recalc_shape(&mut tx, &mut eng, b);
    let w = connect(&mut tx, &mut eng, src, page, (a, 1), (b, 0));
    let _ = tx.commit();
    let Some(w) = w else {
        h.check("stencils/electrical/wire", false, String::from("no wire"));
        return;
    };
    let g = glue::glued(&doc, w);
    let both = matches!(g[0], Target::Point { shape, row: 1 } if shape == a) && matches!(g[1], Target::Point { shape, row: 0 } if shape == b);
    let ends = (num(&doc, w, "BeginArrow"), num(&doc, w, "EndArrow"));
    h.check("stencils/electrical/wire", both && ends == (0.0, 0.0), format!("glued {g:?}, line ends {ends:?}"));
}

/// a wire (the master "Wire" of `src`) from connection point a.1 of shape a.0 to b.1 of b.0,
/// glued at both ends and routed
pub(crate) fn connect(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, a: (ShapeRef, u32), b: (ShapeRef, u32)) -> Option<ShapeRef> {
    let p = |tx: &Transaction, s: ShapeRef, row: u32| glue::connection_points(tx.doc(), s).into_iter().find(|c| c.row == row).map(|c| c.at);
    let (pa, pb) = (p(tx, a.0, a.1)?, p(tx, b.0, b.1)?);
    let w = put(tx, src, page, "Wire", ((pa[0] + pb[0]) * 0.5 / MM, (pa[1] + pb[1]) * 0.5 / MM), (0.0, 0.0), None, &none)?;
    recalc_shape(tx, eng, w);
    glue::glue(tx, eng, w, End::Begin, pa, Target::Point { shape: a.0, row: a.1 }).ok()?;
    glue::glue(tx, eng, w, End::End, pb, Target::Point { shape: b.0, row: b.1 }).ok()?;
    glue::update(tx, eng, &[w]).ok()?;
    Some(w)
}

// ---------------------------------------------------------------- the probe sheet

const PW: f64 = 420.0;
const PH: f64 = 297.0;

// a User cell or a shape data value of an instance by running its menu row (as a click does)
pub(crate) fn act(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, row: &str) {
    let a = CellAddr::row(SecKey::one(tx.intern("Actions")), RowKey::Named(tx.intern(row)), tx.intern("Action"));
    let _ = eng.run_action(tx, SheetRef::Shape(s), &a);
    recalc_shape(tx, eng, s);
}

pub(crate) fn turn(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, deg: f64) {
    set_single(tx, SheetRef::Shape(s), "Angle", deg.to_radians(), Some(Unit::Degrees));
    recalc_shape(tx, eng, s);
}

/// the probe sheet as a drawing: the page and the shapes to mark
fn probe_doc() -> Option<(Document, PageRef, Vec<ShapeRef>)> {
    let docs = all_built();
    let basic = find(&docs, "elec_basic")?;
    let semi = find(&docs, "elec_semi")?;
    let st = crate::stencil_business::built("standard").ok()?;
    let (mut doc, page) = sheet_doc(PW, PH)?;
    let mut marked: Vec<ShapeRef> = Vec::new();
    let mut tx = doc.transaction("probe");
    let mut eng = metrics_engine();
    let eng = &mut eng;
    let label = |tx: &mut Transaction, x: f64, y: f64, w: f64, t: &str| {
        put(tx, &st, page, "Text box", (x, y), (w, 5.0), Some(t), &crate::stencil_business::centred);
    };
    put(&mut tx, &st, page, "Text box", (210.0, PH - 8.0), (400.0, 8.0), Some("JD30 Probeblatt: Elektrotechnik nach IEC 60617 (DIN EN) im NetLab-Stil – gelbe Raute = Steuerpunkt (Beschriftung), blauer Punkt = Verbindungspunkt (Anschluss)"), &none);

    // one row of symbols: (stencil, NameU, menu rows to run, text, caption)
    type Cell<'a> = (&'a Document, &'a str, &'a [&'a str], &'a str, &'a str);
    let mut row = |tx: &mut Transaction, eng: &mut Engine, y: f64, title: &str, cells: &[Cell]| {
        put(tx, &st, page, "Text box", (215.0, y + 22.0), (400.0, 6.0), Some(title), &none);
        for (k, (src, nu, rows, text, cap)) in cells.iter().enumerate() {
            let x = 30.0 + 34.0 * k as f64;
            let Some(s) = put(tx, src, page, nu, (x, y), (0.0, 0.0), if text.is_empty() { None } else { Some(text) }, &none) else {
                out(&format!("error: no master {nu}\n"));
                continue;
            };
            recalc_shape(tx, eng, s);
            for r in rows.iter() {
                act(tx, eng, s, r);
            }
            marked.push(s);
            label(tx, x, y - 16.0, 32.0, cap);
        }
    };
    row(&mut tx, eng, 250.0, "Grundlegende Elemente: Widerstand, Kondensator und Spule mit ihren Varianten (Kontextmenü)", &[
        (basic, "Resistor", &[], "R1", "Festwiderstand"),
        (basic, "Resistor", &["Type1"], "R2", "einstellbar"),
        (basic, "Resistor", &["Type2"], "R3", "Potentiometer"),
        (basic, "Resistor", &["Type3"], "R4", "Trimmer"),
        (basic, "Capacitor", &[], "C1", "Kondensator"),
        (basic, "Capacitor", &["Type1"], "C2", "gepolt"),
        (basic, "Capacitor", &["Type2"], "C3", "einstellbar"),
        (basic, "Inductor", &[], "L1", "Spule"),
        (basic, "Inductor", &["Core1"], "L2", "mit Magnetkern"),
        (basic, "Inductor", &["Core2"], "L3", "Kern mit Luftspalt"),
        (basic, "Fuse", &[], "F1", "Sicherung"),
    ]);
    row(&mut tx, eng, 200.0, "Quellen, Zelle, Lampe, Erde, Antenne, Verbindungsstelle", &[
        (basic, "AC source", &[], "G1", "Wechselspannung"),
        (basic, "DC source", &[], "G2", "Gleichspannung"),
        (basic, "Ideal source", &[], "U1", "ideale Spannungsquelle"),
        (basic, "Ideal source", &["Type1"], "I1", "ideale Stromquelle"),
        (basic, "Accumulator", &[], "GB1", "Akkumulator"),
        (basic, "Accumulator", &["Polarity"], "GB2", "mit Polarität"),
        (basic, "Lamp", &[], "H1", "Lampe"),
        (basic, "Ground", &[], "", "Erde"),
        (basic, "Antenna", &[], "W1", "Antenne"),
        (basic, "Junction", &[], "", "Verbindungsstelle"),
    ]);
    row(&mut tx, eng, 145.0, "Halbleiter: Dioden, Thyristor, Transistoren (Typ, Gate und Gehäuse im Kontextmenü)", &[
        (semi, "Diode", &[], "V1", "Diode"),
        (semi, "Zener diode", &[], "V2", "Z-Diode"),
        (semi, "Photodiode", &[], "V3", "Fotodiode"),
        (semi, "Photodiode", &["Light1"], "V4", "Leuchtdiode"),
        (semi, "Thyristor", &[], "V5", "Thyristor P-Gate"),
        (semi, "Thyristor", &["Gate2"], "V6", "Thyristor N-Gate"),
        (semi, "Bipolar transistor", &[], "Q1", "NPN"),
        (semi, "Bipolar transistor", &["Type1"], "Q2", "PNP"),
        (semi, "Bipolar transistor", &["Envelope"], "Q3", "NPN ohne Gehäuse"),
        (semi, "MOSFET N-channel", &[], "Q4", "MOSFET Anreicherung"),
        (semi, "MOSFET N-channel", &["Mode1"], "Q5", "MOSFET Verarmung"),
    ]);

    // ---- a small circuit: a transistor switching a lamp, wired with "Wire"
    put(&mut tx, &st, page, "Text box", (110.0, 117.0), (200.0, 6.0), Some("Kleine Schaltung: Transistor schaltet eine Lampe (Leitungen an den Anschlüssen geklebt)"), &none);
    let mut m = |s: Option<ShapeRef>| -> Option<ShapeRef> {
        marked.extend(s);
        s
    };
    let v1 = m(put(&mut tx, basic, page, "DC source", (40.0, 70.0), (0.0, 0.0), Some("G1\n12 V"), &none));
    let g1 = m(put(&mut tx, basic, page, "Ground", (40.0, 45.0), (0.0, 0.0), None, &none));
    let j1 = m(put(&mut tx, basic, page, "Junction", (85.0, 100.0), (0.0, 0.0), None, &none));
    let r1 = m(put(&mut tx, basic, page, "Resistor", (100.0, 60.0), (0.0, 0.0), Some("R1\n10 kΩ"), &none));
    let h1 = m(put(&mut tx, basic, page, "Lamp", (140.0, 85.0), (0.0, 0.0), Some("H1\n12 V 2 W"), &none));
    let q1 = m(put(&mut tx, semi, page, "Bipolar transistor", (135.0, 60.0), (0.0, 0.0), Some("Q1"), &none));
    let g2 = m(put(&mut tx, basic, page, "Ground", (140.0, 35.0), (0.0, 0.0), None, &none));
    if let (Some(v1), Some(g1), Some(j1), Some(r1), Some(h1), Some(q1), Some(g2)) = (v1, g1, j1, r1, h1, q1, g2) {
        for s in [v1, g1, j1, r1, h1, q1, g2] {
            recalc_shape(&mut tx, eng, s);
        }
        turn(&mut tx, eng, v1, -90.0);
        turn(&mut tx, eng, h1, 90.0);
        for (a, b) in [((v1, 1), (g1, 0)), ((v1, 0), (j1, 0)), ((j1, 0), (h1, 1)), ((j1, 0), (r1, 0)), ((r1, 1), (q1, 0)), ((h1, 0), (q1, 1)), ((q1, 2), (g2, 0))] {
            if connect(&mut tx, eng, basic, page, a, b).is_none() {
                out("error: a wire of the circuit did not glue\n");
            }
        }
    }
    let tops: Vec<ShapeRef> = tx.doc().top_shapes(Owner::Page(page)).collect();
    for s in tops {
        recalc_shape(&mut tx, eng, s);
    }
    let _ = tx.commit();
    Some((doc, page, marked))
}

// the page as PNG at `dpi`, computed with the fonts' metrics
pub(crate) fn render_page(doc: &mut Document, page: PageRef, path: &str, dpi: f64) -> bool {
    {
        let mut tx = doc.transaction("recalc");
        let sheets: Vec<SheetRef> = tx.doc().all_shapes(Owner::Page(page)).map(SheetRef::Shape).collect();
        let _ = metrics_engine().recalc(&mut tx, &sheets);
        let _ = tx.commit();
    }
    render_region(doc, page, path, dpi, None)
}

pub(crate) fn render_region(doc: &mut Document, page: PageRef, path: &str, dpi: f64, r: Option<[f64; 4]>) -> bool {
    let mut fonts = crate::render::fonts();
    let mut v = PageView::new(doc, page, &mut fonts, &Options::default());
    let ro = raster::RasterOptions { dpi, region: r.map(|r| r.map(|x| x * MM)), ..Default::default() };
    let Some(img) = raster::render(&mut v, &ro) else { return false };
    let ok = plat::write_file(path, &crate::render::png(&img));
    out(&format!("{} {path} ({} x {})\n", if ok { "wrote" } else { "error: cannot write" }, img.w, img.h));
    ok
}

// the parts of the sheet shown enlarged (mm, y up: x0, y0, x1, y1)
const REGIONS: [[f64; 4]; 4] = [[0.0, 225.0, 420.0, 285.0], [0.0, 175.0, 420.0, 230.0], [0.0, 120.0, 420.0, 178.0], [0.0, 20.0, 210.0, 122.0]];

/// diagramiotest --write-jd30-probe DIR
pub fn previews(dir: &str) -> i32 {
    let Ok(st) = crate::stencil_business::built("standard") else { return 1 };
    let Some((mut doc, page, marked)) = probe_doc() else { return 1 };
    let ok_vsdx = crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd30.vsdx"));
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
    let mut ok = ok_vsdx && render_page(&mut doc, page, &format!("{dir}/probeblatt-jd30.png"), 150.0);
    for (k, r) in REGIONS.iter().enumerate() {
        ok &= render_region(&mut doc, page, &format!("{dir}/probeblatt-jd30-zeile{}.png", k + 1), 300.0, Some(*r));
    }
    ok &= render_page(&mut plain, page, &format!("{dir}/probeblatt-jd30-ohne-marken.png"), 150.0);
    for (id, file) in [(catalog::CONTOUR, "probeblatt-jd30-kontur.png"), (catalog::CONTRAST, "probeblatt-jd30-kontrast.png")] {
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

// ---------------------------------------------------------------- the Visio counter-check

/// diagramiotest --write-jd30-gegenprobe DIR: schablonen/ (both stencils, metric and US),
/// vorlagen/ (the template electrical, both measures, blank and with its starter), a drawing made
/// from the starter with a PNG, JD30-Probeblatt.vsdx, JD30-Alle-Shapes.vsdx (every master, a page per stencil) and the same
/// in the design Kontrast, each page also as PNG
pub fn gegenprobe(dir: &str) -> i32 {
    gegenprobe_with(dir, "JD30", &["electrical"])
}

/// (JD35) the counter-check files of the electrical stencils with the given templates; drawings and
/// the all-shapes files named <tag>-…
pub(crate) fn gegenprobe_with(dir: &str, tag: &str, templates: &[&str]) -> i32 {
    let mut ok = true;
    let _ = plat::fs::mkdir_private(&format!("{dir}/schablonen"));
    for folder in present() {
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
    // the template electrical in both measures, blank and with its starter; a drawing made in German
    // from the starter (template::to_drawing) with a PNG beside it
    let _ = plat::fs::mkdir_private(&format!("{dir}/vorlagen"));
    for m in [Measure::Metric, Measure::Us] {
        let Ok(st) = crate::templates::stencils(m) else {
            out("error: the stencils do not build\n");
            return 1;
        };
        for (folder, r) in crate::templates::build_all(m, &st) {
            if !templates.contains(&folder) {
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
                let name = format!("{tag}-{folder}-{starter}");
                ok &= crate::stencil_business::save(&doc, &format!("{dir}/{name}.vsdx"));
                ok &= render_page(&mut doc, page, &format!("{dir}/{name}.png"), 110.0);
            }
        }
    }
    match probe_doc() {
        Some((doc, _, _)) => ok &= crate::stencil_business::save(&doc, &format!("{dir}/JD30-Probeblatt.vsdx")),
        None => ok = false,
    }
    let docs = all_built();
    for (design, name) in [(None, format!("{tag}-Alle-Shapes")), (Some(catalog::CONTRAST), format!("{tag}-Alle-Shapes-Kontrast"))] {
        let Some((mut doc, good)) = all_shapes_doc(&docs, design) else { return 1 };
        ok &= good;
        ok &= crate::stencil_business::save(&doc, &format!("{dir}/{name}.vsdx"));
        let pages: Vec<PageRef> = doc.pages().collect();
        for (k, &p) in pages.iter().enumerate() {
            if let Some((f, _)) = docs.get(k) {
                ok &= render_page(&mut doc, p, &format!("{dir}/{name}-{f}.png"), 150.0);
            }
        }
    }
    if ok { 0 } else { 1 }
}

// every shown master of the stencils, a page per stencil (420 x 297 mm), eleven to a row 36 mm
// apart, each with its German name as text
fn all_shapes_doc(docs: &[(&str, Document)], design: Option<u32>) -> Option<(Document, bool)> {
    let mut ok = true;
    let (mut doc, first) = sheet_doc(420.0, 297.0)?;
    if let Some(id) = design {
        let d = catalog::all().into_iter().find(|d| d.id == id)?;
        let mut tx = doc.transaction("design");
        let mut eng = Engine::new();
        design_apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), Scope::All, 0).ok()?;
        let _ = tx.commit();
    }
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
        for (i, m) in src.masters().enumerate() {
            let t = MasterTexts::of(src, m);
            let (x, y) = (25.0 + 36.0 * (i % 11) as f64, 270.0 - 32.0 * (i / 11) as f64);
            let local = instance::import_master(&mut tx, src, m);
            match local.and_then(|l| instance::place(&mut tx, page, l, x * MM, y * MM, 0)) {
                Ok(s) => {
                    if MasterTexts::of(src, m).name_u == "Wire" {
                        set_single(&mut tx, SheetRef::Shape(s), "PinX", x * MM, Some(Unit::Millimeters));
                    } else {
                        let _ = tx.set_text(s, Some(Text::plain(&t.names[0])));
                    }
                    recalc_shape(&mut tx, &mut eng, s);
                }
                Err(_) => ok = false,
            }
        }
    }
    let _ = tx.commit();
    Some((doc, ok))
}
