// stencil_furnishing -- (JD46) the furnishing stencils of Pläne und Grundrisse › Einrichtung: SH-188 Innen,
// SH-169 Büroausstattung, SH-173 Bürozubehör, SH-182 Haushaltsgeräte, SH-207 Schränke, SH-161
// Arbeitsbereiche, SH-165 Bad- und Küchenplan; own sources only, written by
// JFDiagrammer/stencils/make_furnishing.py
//
//   diagramiotest --write-jd46-probe DIR      probeblatt-jd46.vsdx and a PNG per page: shapes of every
//                       stencil at 1:20 beside P2 furniture, an office and a kitchen at 1:50
//   diagramiotest --write-jd46-overview DIR [--folder F]   <folder>-alle.png and -alle-kontrast.png of the
//                       stencils; JFD_SOURCES_DIR=apps/JFDiagrammer reads the sources from disk

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::glue::{self, End};
use diagram_core::{plan, DocKind, Document, Owner, PageRef, ShapeRef, Transaction};
use diagram_io::stencil;
use diagram_io::vsdx::{self, Measure};

use crate::stencil_plans::{add_page, at, glue_near, label, line, recalc, render_page, turn};
use crate::templates::files_of;
use crate::out;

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
    let x = row(&mut tx, eng, &docs, p1, "office_equipment", &["PC", "Monitor", "Keyboard", "Mouse", "Printer", "Copier", "Notebook", "Telephone"], 250.0, 4850.0, 160.0);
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
    put(tx, eng, "office_equipment", "Monitor", (l + 1250.0, t - 200.0), 0.0);
    put(tx, eng, "office_equipment", "Keyboard", (l + 1250.0, t - 560.0), 0.0);
    put(tx, eng, "office_equipment", "Mouse", (l + 1560.0, t - 560.0), 0.0);
    put(tx, eng, "office_equipment", "PC", (l + 500.0, t - 330.0), 0.0);
    put(tx, eng, "workspaces", "Lateral file", (l + 250.0, b + 1700.0), 90.0);
    put(tx, eng, "office_furniture", "Sideboard", (r - 225.0, b + 2600.0), -90.0);
    put(tx, eng, "office_equipment", "Printer", (r - 225.0, b + 2900.0), -90.0);
    put(tx, eng, "office_equipment", "Copier", (l + 1300.0, b + 350.0), 180.0);
    put(tx, eng, "furniture", "Palm", (l + 350.0, b + 350.0), 0.0);
    // kitchen: the line along the back wall (fridge, base cabinet with sink, dishwasher, range, corner),
    // a base cabinet with the microwave on the right wall, wall cabinets above, a dining table (P2)
    put(tx, eng, "appliances", "Refrigerator", (kl + 300.0, t - 325.0), 0.0);
    put(tx, eng, "cabinets", "Base cabinet 2", (kl + 1000.0, t - 300.0), 0.0);
    put(tx, eng, "interior", "Kitchen sink 2", (kl + 1000.0, t - 270.0), 0.0);
    put(tx, eng, "appliances", "Dishwasher", (kl + 1700.0, t - 300.0), 0.0);
    put(tx, eng, "appliances", "Range", (kl + 2300.0, t - 300.0), 0.0);
    put(tx, eng, "cabinets", "Corner base cabinet", (kr - 500.0, t - 500.0), -90.0);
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
