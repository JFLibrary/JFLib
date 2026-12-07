// stencil_furnishing -- (JD46) the furnishing stencils of Pläne und Grundrisse › Einrichtung: SH-188 Innen,
// SH-169 Büroausstattung, SH-173 Bürozubehör, SH-182 Haushaltsgeräte, SH-207 Schränke, SH-161
// Arbeitsbereiche, SH-165 Bad- und Küchenplan; own sources only, written by
// JFDiagrammer/stencils/make_furnishing.py
//
//   diagramiotest --write-jd46-probe DIR      probeblatt-jd46.vsdx and a PNG per page: shapes of every
//                       stencil at 1:20 beside P2 furniture, an office and a kitchen at 1:50
//   diagramiotest --write-jd46-overview DIR [--folder F]   <folder>-alle.png and -alle-kontrast.png of the
//                       stencils; JFD_SOURCES_DIR=apps/JFDiagrammer reads the sources from disk
//   diagramiotest --write-jd46-gegenprobe DIR  the stencils, the probe sheet, every master on a page per
//                       stencil and a drawing for the sizes, for the check in Visio 16
//   diagramiotest --check --only stencils/furnishing   (run()): both measures build and read back, five
//                       languages, category furnishing, the engine keeps every value, every master dropped
//                       in French on a page of 1:50, the copies of P2 masters unchanged and the same master
//                       alike in every stencil, their own NameU in no other stencil, the size in the shape
//                       data both ways (SETATREF)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::{Engine, Input};
use diagram_core::glue::{self, End};
use diagram_core::instance::{MasterTexts, StencilTexts};
use diagram_core::{plan, CellAddr, DocKind, Document, Owner, PageRef, RowKey, SecKey, ShapeRef, SheetRef, Transaction, Unit, Value};
use diagram_io::stencil;
use diagram_io::vsdx::{self, Measure};

use crate::stencil_plans::{add_page, at, glue_near, label, line, recalc, render_page, turn};
use crate::templates::files_of;
use crate::{out, H};

const MM: f64 = 1.0 / 25.4;

/// the stencils of JD46 (folder names)
pub(crate) const FOLDERS: [&str; 7] = ["interior", "office_equipment", "office_accessories", "appliances", "cabinets", "workspaces", "bath_kitchen"];

/// stencil `folder` built (metric)
pub(crate) fn built(folder: &'static str) -> Result<Document, String> {
    stencil::build(&files_of("stencils", folder), Measure::Metric).map(|b| b.doc).map_err(|e| format!("stencils/{folder}/{e}"))
}

/// diagramiotest --write-jd46-overview DIR [--folder F]
pub fn overview(dir: &str, only: Option<&str>) -> i32 {
    let mut ok = true;
    for f in FOLDERS {
        if only.is_some_and(|o| o != f) {
            continue;
        }
        ok &= crate::stencil_overview::write(dir, f);
    }
    if ok { 0 } else { 1 }
}

fn all_built() -> Vec<(&'static str, Document)> {
    let mut v = Vec::new();
    for f in FOLDERS.iter().copied().chain(["walls", "office_furniture", "furniture"]) {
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

// ---------------------------------------------------------------- the probe sheet

// a row of masters of stencil f from x0 along y (drawing mm): each at its own size, gap between
fn row(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], page: PageRef, f: &str, names: &[&str], x0: f64, y: f64, gap: f64) -> f64 {
    let Some(src) = find(docs, f) else { return x0 };
    let mut x = x0;
    for nu in names {
        let Some(m) = src.masters().find(|&m| diagram_core::instance::MasterTexts::of(src, m).name_u == *nu) else {
            out(&format!("error: no master {nu} in {f}\n"));
            continue;
        };
        let (w, _) = crate::stencil_business::master_size(src, m);
        let w = w / MM;
        at(tx, eng, src, page, nu, (x + w * 0.5, y), (0.0, 0.0), None);
        x += w + gap;
    }
    x
}

fn probe_doc() -> Option<Document> {
    let docs = all_built();
    let st = crate::stencil_business::built("standard").ok()?;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let p1 = add_page(&mut doc, true, "Büro 1:20", 420.0, 297.0, 20.0)?;
    let p2 = add_page(&mut doc, false, "Küche und Bad 1:20", 420.0, 297.0, 20.0)?;
    let p3 = add_page(&mut doc, false, "Raumplan 1:50", 420.0, 297.0, 50.0)?;
    let mut eng = crate::stencil_software::metrics_engine();
    let eng = &mut eng;
    let mut tx = doc.transaction("probe");
    // labels on a page of 1:20: drawing mm = 20 x paper mm
    let lab = |tx: &mut Transaction, page: PageRef, x: f64, y: f64, t: &str| label(tx, &st, page, (x, y), 6000.0, t);

    // ---- page 1: office equipment, accessories, workspaces; P2 office furniture for comparison
    lab(&mut tx, p1, 3300.0, 5750.0, "JD46 Probeblatt: Einrichtung (Design NetLab), Seite 1:20 – Büro");
    lab(&mut tx, p1, 3300.0, 5450.0, "Büroausstattung (SH-169)                                                            zum Vergleich: Büromöbel P2 (SH-171)");
    let x = row(&mut tx, eng, &docs, p1, "office_equipment", &["Desktop computer", "Flat-screen monitor", "Keyboard", "Mouse", "Laser printer", "Office copier", "Notebook", "Desk telephone"], 250.0, 4850.0, 160.0);
    row(&mut tx, eng, &docs, p1, "office_furniture", &["Desk", "Office chair", "Drawer unit"], x + 250.0, 4850.0, 200.0);
    lab(&mut tx, p1, 3300.0, 4250.0, "Bürozubehör (SH-173)");
    row(&mut tx, eng, &docs, p1, "office_accessories", &["Working man", "Walking woman", "Pool table", "Foosball table", "Round waste bin", "Desk lamp"], 250.0, 3300.0, 300.0);
    lab(&mut tx, p1, 3300.0, 2350.0, "Arbeitsbereiche (SH-161)");
    row(&mut tx, eng, &docs, p1, "workspaces", &["L-shaped workstation", "Cubicle", "Panel", "Lateral file"], 250.0, 1150.0, 350.0);

    // ---- page 2: appliances, cabinets, interior; P2 furniture for comparison
    lab(&mut tx, p2, 3300.0, 5750.0, "JD46 Probeblatt: Einrichtung (Design NetLab), Seite 1:20 – Küche und Bad");
    lab(&mut tx, p2, 3300.0, 5450.0, "Haushaltsgeräte (SH-182)                                                            zum Vergleich: Möbel P2 (SH-192)");
    let x = row(&mut tx, eng, &docs, p2, "appliances", &["Refrigerator", "Range", "Dishwasher", "Washer and dryer", "Microwave"], 250.0, 4900.0, 250.0);
    row(&mut tx, eng, &docs, p2, "furniture", &["Dresser", "Nightstand", "Television"], x + 300.0, 4900.0, 250.0);
    lab(&mut tx, p2, 3300.0, 4300.0, "Schränke (SH-207) – Wandschränke gestrichelt (über der Schnittebene)");
    row(&mut tx, eng, &docs, p2, "cabinets", &["Base cabinet 1", "Base cabinet 2", "Corner base cabinet", "Wall cabinet 2", "Wall cabinet 1", "Locker"], 250.0, 3500.0, 300.0);
    lab(&mut tx, p2, 3300.0, 2600.0, "Innen (SH-188): Sanitär, Spüle, Lampe – Bad- und Küchenplan (SH-165) entsteht aus Innen, Schränken und Geräten");
    row(&mut tx, eng, &docs, p2, "interior", &["Bathtub", "Toilet", "Vanity unit", "Kitchen sink 2", "Floor lamp"], 250.0, 1700.0, 300.0);

    // ---- page 3: an office and a kitchen at 1:50
    if let Some(w) = find(&docs, "walls") {
        room_plan(&mut tx, eng, &docs, w, p3);
        label(&mut tx, &st, p3, (10500.0, 12000.0), 18000.0, "JD46 Probeblatt: Büro und Küche 1:50 – Einrichtung JD46 mit Büromöbeln und Möbeln P2");
        label(&mut tx, &st, p3, ((X0 + XI) * 0.5, Y0 - 700.0), 4000.0, "Büro");
        label(&mut tx, &st, p3, ((XI + X1) * 0.5, Y0 - 700.0), 4000.0, "Küche");
    }
    let _ = tx.commit();
    Some(doc)
}

// the axes of the two rooms (drawing mm): office X0..XI, kitchen XI..X1, Y0..Y1; walls 24 and 11.5 cm
const X0: f64 = 6100.0;
const XI: f64 = 11100.0;
const X1: f64 = 14877.0;
const Y0: f64 = 4700.0;
const Y1: f64 = 9200.0;

fn room_plan(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], w: &Document, page: PageRef) {
    let owner = Owner::Page(page);
    let walls: Vec<ShapeRef> = [((X0, Y0), (X1, Y0)), ((X1, Y0), (X1, Y1)), ((X1, Y1), (X0, Y1)), ((X0, Y1), (X0, Y0))]
        .iter()
        .filter_map(|&(b, e)| line(tx, eng, w, page, "Wall", b, e))
        .collect();
    for i in 0..walls.len() {
        let next = walls[(i + 1) % walls.len()];
        if let Some(p) = glue::ends(tx.doc(), walls[i]).map(|(_, e)| (e[0] / MM, e[1] / MM)) {
            glue_near(tx, eng, walls[i], End::End, next, p);
        }
    }
    if let Some(inner) = line(tx, eng, w, page, "Wall", (XI, Y0), (XI, Y1)) {
        crate::stencil_business::set_prop(tx, inner, "Thickness", 115.0 * MM);
        recalc(tx, eng, inner);
        let _ = plan::join(tx, eng, owner, inner, 10.0 * MM);
    }
    for (nu, b, e) in [
        ("Door", (X0 + 2600.0, Y0), (X0 + 3610.0, Y0)),
        ("Door", (XI, Y0 + 400.0), (XI, Y0 + 1285.0)),
        ("Window", (X0 + 2300.0, Y1), (X0 + 3560.0, Y1)),
        ("Window", (X1, Y0 + 900.0), (X1, Y0 + 2160.0)),
    ] {
        if let Some(o) = line(tx, eng, w, page, nu, b, e) {
            let _ = plan::dock(tx, eng, owner, o, 50.0 * MM);
            recalc(tx, eng, o);
        }
    }
    // the inner faces: outer walls 24 cm (half 120), the inner wall 11.5 cm
    let (l, r, b, t) = (X0 + 120.0, XI - 57.5, Y0 + 120.0, Y1 - 120.0);
    let (kl, kr) = (XI + 57.5, X1 - 120.0);
    let put = |tx: &mut Transaction, eng: &mut Engine, f: &str, nu: &str, p: (f64, f64), deg: f64| -> Option<ShapeRef> {
        let src = find(docs, f)?;
        let s = at(tx, eng, src, page, nu, p, (0.0, 0.0), None)?;
        if deg != 0.0 {
            turn(tx, eng, s, deg);
        }
        Some(s)
    };
    // office: the workstation in the corner behind on the left, the chair (P2) turned to the desk, devices
    // on the desk, the lateral file on the left wall, the sideboard (P2) with the printer on the inner wall,
    // the copier in the front corner, a palm (P2)
    put(tx, eng, "workspaces", "L-shaped workstation", (l + 850.0, t - 800.0), 0.0);
    put(tx, eng, "office_furniture", "Office chair", (l + 1250.0, t - 1350.0), 180.0);
    put(tx, eng, "office_equipment", "Flat-screen monitor", (l + 1250.0, t - 200.0), 0.0);
    put(tx, eng, "office_equipment", "Keyboard", (l + 1250.0, t - 560.0), 0.0);
    put(tx, eng, "office_equipment", "Mouse", (l + 1560.0, t - 560.0), 0.0);
    put(tx, eng, "office_equipment", "Desktop computer", (l + 500.0, t - 330.0), 0.0);
    put(tx, eng, "workspaces", "Lateral file", (l + 250.0, b + 1700.0), 90.0);
    put(tx, eng, "office_furniture", "Sideboard", (r - 225.0, b + 2600.0), -90.0);
    put(tx, eng, "office_equipment", "Laser printer", (r - 225.0, b + 2900.0), -90.0);
    put(tx, eng, "office_equipment", "Office copier", (l + 1300.0, b + 350.0), 180.0);
    put(tx, eng, "furniture", "Palm", (l + 350.0, b + 350.0), 0.0);
    // kitchen: the line along the back wall (fridge, base cabinet with sink, dishwasher, range, corner),
    // a base cabinet with the microwave on the right wall, wall cabinets above, a dining table (P2)
    put(tx, eng, "appliances", "Refrigerator", (kl + 300.0, t - 325.0), 0.0);
    put(tx, eng, "cabinets", "Base cabinet 2", (kl + 1000.0, t - 300.0), 0.0);
    put(tx, eng, "interior", "Kitchen sink 2", (kl + 1000.0, t - 270.0), 0.0);
    put(tx, eng, "appliances", "Dishwasher", (kl + 1700.0, t - 300.0), 0.0);
    put(tx, eng, "appliances", "Range", (kl + 2300.0, t - 300.0), 0.0);
    put(tx, eng, "cabinets", "L-shaped base cabinet", (kr - 500.0, t - 500.0), -90.0);
    put(tx, eng, "cabinets", "Base cabinet 1", (kr - 300.0, t - 1300.0), -90.0);
    put(tx, eng, "appliances", "Microwave", (kr - 230.0, t - 1300.0), -90.0);
    put(tx, eng, "cabinets", "Wall cabinet 2", (kl + 1000.0, t - 175.0), 0.0);
    put(tx, eng, "cabinets", "Wall cabinet 2", (kl + 1800.0, t - 175.0), 0.0);
    put(tx, eng, "cabinets", "Wall cabinet 1", (kr - 175.0, t - 1300.0), -90.0);
    put(tx, eng, "furniture", "Rectangular dining table", ((kl + kr) * 0.5 - 200.0, b + 1500.0), 0.0);
}

/// diagramiotest --write-jd46-probe DIR
pub fn probe(dir: &str) -> i32 {
    let Some(mut doc) = probe_doc() else { return 1 };
    let mut ok = crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd46.vsdx"));
    let pages: Vec<PageRef> = doc.pages().collect();
    for (k, &p) in pages.iter().enumerate() {
        ok &= render_page(&mut doc, p, &format!("{dir}/probeblatt-jd46-{}.png", k + 1), 150.0);
    }
    if ok { 0 } else { 1 }
}

// ---------------------------------------------------------------- the checks (stencils/furnishing)

/// the P2 folders whose masters the furnishing stencils copy
const P2: [&str; 7] = ["walls", "furniture", "office_furniture", "annotations", "dimensions", "title_blocks", "electrical_install"];

/// diagramiotest --check --only stencils/furnishing
pub fn run(h: &mut H) {
    let mut docs: Vec<(&'static str, Document)> = Vec::new();
    for folder in FOLDERS {
        for m in [Measure::Metric, Measure::Us] {
            let tag = format!("stencils/furnishing/{folder}/{}", if m == Measure::Us { "us" } else { "metric" });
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
            let st = StencilTexts::of(&doc);
            h.check(&format!("{tag}/masters"), n > 0 && five && st.category == "furnishing" && st.names.iter().all(|x| !x.is_empty()), format!("{n} masters, five languages {five}, category {}", st.category));
            let (cells, written, bad) = crate::stencil_shapes::engine_state(&doc);
            let bad: Vec<String> = bad.into_iter().filter(|b| !crate::stencil_plans::env_dependent(b)).collect();
            h.check(&format!("{tag}/engine"), bad.is_empty() && written == 0, format!("{cells} formula cells, {written} changed, kept {bad:?}"));
            if m == Measure::Metric {
                docs.push((folder, doc));
            }
        }
    }
    if docs.len() != FOLDERS.len() {
        return;
    }
    drop_all(h, &docs);
    copies(h);
    names(h);
    sizes(h, &docs);
}

// the NameU of the furnishing stencils' own masters (not the copies of P2 masters) appear in no other
// stencil: a drawing with masters of several stencils keeps them apart
fn names(h: &mut H) {
    use alloc::collections::BTreeSet;
    let mut ours: BTreeSet<String> = BTreeSet::new();
    for folder in FOLDERS {
        let src = files_of("stencils", folder);
        for m in masters_of(folder) {
            let Some(t) = src(&format!("{m}.master")) else { continue };
            if t.lines().next().is_some_and(|l| l.contains("Kopie von stencils/")) {
                continue;
            }
            if let Some(nu) = t.lines().find_map(|l| l.strip_prefix("master:")) {
                ours.insert(String::from(nu.trim()));
            }
        }
    }
    // the other stencils' masters from their sources (the "master:" line), without building them
    let mut clash = Vec::new();
    for &(kind, folder, name, text) in crate::templates::SOURCES {
        if kind != "stencils" || !name.ends_with(".master") || FOLDERS.contains(&folder) {
            continue;
        }
        if let Some(nu) = text.lines().find_map(|l| l.strip_prefix("master:")) {
            if ours.contains(nu.trim()) {
                clash.push(format!("{} ({folder})", nu.trim()));
            }
        }
    }
    h.check("stencils/furnishing/names", !ours.is_empty() && clash.is_empty(), format!("{} own NameU, also elsewhere {clash:?}", ours.len()));
}

// every master dropped in French on a page of 1:50 and recalculated: no error values
fn drop_all(h: &mut H, docs: &[(&str, Document)]) {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = add_page(&mut doc, true, "1:50", 420.0, 297.0, 50.0) else { return };
    let fr = diagram_core::instance::lang_index("fr").unwrap_or(0);
    let mut tx = doc.transaction("drop");
    let mut eng = Engine::new();
    let (mut placed, mut kept, mut fail) = (0usize, 0usize, String::new());
    for (k, (_, src)) in docs.iter().enumerate() {
        for (i, m) in src.masters().enumerate() {
            let nu = MasterTexts::of(src, m).name_u;
            match diagram_core::instance::import_master(&mut tx, src, m).and_then(|local| diagram_core::instance::place(&mut tx, page, local, (1000.0 + 1500.0 * i as f64) * MM, (1000.0 + 2000.0 * k as f64) * MM, fr)) {
                Ok(s) => {
                    let mut sheets = alloc::vec![SheetRef::Shape(s)];
                    let mut stack = alloc::vec![s];
                    while let Some(c) = stack.pop() {
                        if let Some(sh) = tx.doc().shape(c) {
                            for x in sh.children() {
                                sheets.push(SheetRef::Shape(x));
                                stack.push(x);
                            }
                        }
                    }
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
    let want: usize = docs.iter().map(|(_, d)| d.masters().count()).sum();
    h.check("stencils/furnishing/drop", fail.is_empty() && placed == want && kept == 0 && bad.is_empty(), format!("{placed} instances of {want}, recalc kept {kept}, errors {bad:?}{fail}"));
}

// the masters of a folder's stencil.txt (file stems)
fn masters_of(folder: &'static str) -> Vec<String> {
    let src = files_of("stencils", folder);
    let Some(t) = src("stencil.txt") else { return Vec::new() };
    t.lines().find_map(|l| l.strip_prefix("masters:")).map(|m| m.split(',').map(|x| String::from(x.trim())).collect()).unwrap_or_default()
}

// the text of a master source without its first line (the generator's note)
fn body(text: &str) -> &str {
    text.split_once('\n').map_or("", |x| x.1)
}

// the copies of P2 masters are their sources unchanged (make_furnishing.py was run after the last change
// there); a master in several furnishing stencils is the same file in each
fn copies(h: &mut H) {
    let (mut n, mut bad) = (0usize, String::new());
    let mut seen: Vec<(String, String, &str)> = Vec::new();
    for folder in FOLDERS {
        let src = files_of("stencils", folder);
        for m in masters_of(folder) {
            let Some(t) = src(&format!("{m}.master")) else {
                bad.push_str(&format!(" {folder}/{m}: fehlt"));
                continue;
            };
            let t = t.replace("\r\n", "\n");
            let first = t.lines().next().unwrap_or("");
            if let Some(rest) = first.split_once("Kopie von stencils/") {
                let path = rest.1.split(".master").next().unwrap_or("");
                let Some((pf, pm)) = path.split_once('/') else { continue };
                let Some(&pf) = P2.iter().find(|x| **x == pf) else {
                    bad.push_str(&format!(" {folder}/{m}: Kopie aus {pf}"));
                    continue;
                };
                let orig = files_of("stencils", pf)(&format!("{pm}.master")).map(|x| x.replace("\r\n", "\n"));
                n += 1;
                if orig.as_deref().map(body) != Some(body(&t)) {
                    bad.push_str(&format!(" {folder}/{m} != {pf}/{pm}"));
                }
            } else if let Some((_, other, ofolder)) = seen.iter().find(|(f, _, _)| *f == m) {
                n += 1;
                if *other != t {
                    bad.push_str(&format!(" {folder}/{m} != {ofolder}/{m}"));
                }
            } else {
                seen.push((m.clone(), t.clone(), folder));
            }
        }
    }
    h.check("stencils/furnishing/copies", n > 0 && bad.is_empty(), format!("{n} copies{bad}"));
}

// a cell of a shape (internal units)
fn num(doc: &Document, s: ShapeRef, a: &CellAddr) -> f64 {
    doc.resolve(SheetRef::Shape(s), a).num().unwrap_or(f64::NAN)
}

fn prop(tx: &mut Transaction, row: &str) -> CellAddr {
    CellAddr::row(SecKey::one(tx.intern("Property")), RowKey::Named(tx.intern(row)), tx.intern("Value"))
}

// the size in the shape data both ways: Prop.Width 450 mm makes the base cabinet 450 mm wide, a width of
// 900 mm set as the user does (through SETATREF) writes 900 mm into Prop.Width; the depth likewise
fn sizes(h: &mut H, docs: &[(&str, Document)]) {
    let Some(src) = find(docs, "cabinets") else { return };
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = add_page(&mut doc, true, "1:50", 420.0, 297.0, 50.0) else { return };
    let mut eng = Engine::new();
    let mut tx = doc.transaction("sizes");
    let Some(s) = at(&mut tx, &mut eng, src, page, "Base cabinet 1", (5000.0, 5000.0), (0.0, 0.0), None) else {
        h.check("stencils/furnishing/sizes", false, String::from("no Base cabinet 1"));
        return;
    };
    let (pw, pd) = (prop(&mut tx, "Width"), prop(&mut tx, "Depth"));
    let (w, hh) = (tx.single("Width"), tx.single("Height"));
    let w0 = num(tx.doc(), s, &w) / MM;
    let _ = eng.user_set(&mut tx, SheetRef::Shape(s), &pw, Input::Value(Value::Num(450.0 * MM), Some(Unit::Millimeters)));
    recalc(&mut tx, &mut eng, s);
    let w1 = num(tx.doc(), s, &w) / MM;
    let _ = eng.user_set(&mut tx, SheetRef::Shape(s), &w, Input::Value(Value::Num(900.0 * MM), Some(Unit::Millimeters)));
    let _ = eng.user_set(&mut tx, SheetRef::Shape(s), &hh, Input::Value(Value::Num(650.0 * MM), Some(Unit::Millimeters)));
    recalc(&mut tx, &mut eng, s);
    let (w2, p2, d2) = (num(tx.doc(), s, &w) / MM, num(tx.doc(), s, &pw) / MM, num(tx.doc(), s, &pd) / MM);
    // the width written back keeps its unit (Visio counter-check: a plain SETATREF wrote bare inches)
    let unit = tx.doc().resolve(SheetRef::Shape(s), &pw).unit();
    let formula = tx.doc().sheet(SheetRef::Shape(s)).map(|_| crate::stencil_plans::formula_of(tx.doc(), s, "Width")).unwrap_or_default();
    let _ = tx.commit();
    let near = |a: f64, b: f64| (a - b).abs() < 0.01;
    h.check(
        "stencils/furnishing/sizes",
        near(w0, 600.0) && near(w1, 450.0) && near(w2, 900.0) && near(p2, 900.0) && near(d2, 650.0) && formula.contains("SETATREF") && unit == Some(Unit::Millimeters),
        format!("width {w0} -> data 450: {w1} -> width 900: {w2}, data {p2} {unit:?}, depth data {d2}, formula {formula:?}"),
    );
}

// ---------------------------------------------------------------- the Visio counter-check

/// diagramiotest --write-jd46-gegenprobe DIR: schablonen/ the seven stencils, metric and US;
/// JD46-Probeblatt.vsdx; JD46-Alle-Shapes.vsdx (a page per stencil at 1:50); JD46-Groessen.vsdx (base
/// cabinets for the size check); each with <name>-erwartet.tsv and a PNG of every page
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
    let save_all = |doc: &mut Document, name: &str| -> bool {
        let mut ok = crate::stencil_business::save(doc, &format!("{dir}/{name}.vsdx"));
        ok &= plat::write_file(&format!("{dir}/{name}-erwartet.tsv"), crate::stencil_plans::expected(doc).as_bytes());
        let pages: Vec<PageRef> = doc.pages().collect();
        for (k, &p) in pages.iter().enumerate() {
            ok &= render_page(doc, p, &format!("{dir}/{name}-{}.png", k + 1), 110.0);
        }
        ok
    };
    match probe_doc() {
        Some(mut doc) => ok &= save_all(&mut doc, "JD46-Probeblatt"),
        None => ok = false,
    }
    let docs: Vec<(&'static str, Document)> = FOLDERS.iter().filter_map(|&f| built(f).ok().map(|d| (f, d))).collect();
    ok &= docs.len() == FOLDERS.len();
    match crate::stencil_plans::all_shapes_doc(&docs) {
        Some((mut doc, good)) => {
            ok &= good;
            ok &= save_all(&mut doc, "JD46-Alle-Shapes");
        }
        None => ok = false,
    }
    match sizes_doc(&docs) {
        Some(mut doc) => ok &= save_all(&mut doc, "JD46-Groessen"),
        None => ok = false,
    }
    if ok { 0 } else { 1 }
}

// three base cabinets on a page of 1:50 (the script changes their shape data and widths in Visio), a
// wall cabinet, a workstation and the refrigerator
fn sizes_doc(docs: &[(&str, Document)]) -> Option<Document> {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let page = add_page(&mut doc, true, "Größen 1:50", 297.0, 210.0, 50.0)?;
    let mut eng = Engine::new();
    let mut tx = doc.transaction("sizes");
    let c = find(docs, "cabinets")?;
    for (k, nu) in ["Base cabinet 1", "Base cabinet 2", "Wall cabinet 2"].iter().enumerate() {
        at(&mut tx, &mut eng, c, page, nu, (2000.0 + 1500.0 * k as f64, 7000.0), (0.0, 0.0), None)?;
    }
    at(&mut tx, &mut eng, find(docs, "workspaces")?, page, "L-shaped workstation", (3000.0, 3000.0), (0.0, 0.0), None)?;
    at(&mut tx, &mut eng, find(docs, "appliances")?, page, "Refrigerator", (7000.0, 3000.0), (0.0, 0.0), None)?;
    let _ = tx.commit();
    Some(doc)
}
