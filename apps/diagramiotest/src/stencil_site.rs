// stencil_site -- (JD47) the outdoor stencils of Pläne und Grundrisse › Außenanlagen: SH-164 Außen, SH-168
// Bewässerung, SH-176 Fahrzeuge, SH-178 Gartenzubehör, SH-194 Parkplätze und Straßen, SH-196 Pflanzen, SH-209
// Sport- und Freizeitanlagen, SH-214 Öffentliche Plätze; own sources only, written by
// JFDiagrammer/stencils/make_site.py
//
//   diagramiotest --write-jd47-probe DIR      probeblatt-jd47.vsdx and a PNG per page: shapes of every
//                       stencil at 1:100, roads, parking and sports at 1:200 and a small site plan at 1:200
//                       with P2 and JD46 furniture for comparison
//   diagramiotest --write-jd47-overview DIR [--folder F]   <folder>-alle.png and -alle-kontrast.png of the
//                       stencils; JFD_SOURCES_DIR=apps/JFDiagrammer reads the sources from disk
//   diagramiotest --write-jd47-gegenprobe DIR   the stencils (both measures), the site plan and the reflected
//                       ceiling plan of VL-63, the probe sheet, every master and the sizes for the Visio counter-check
//   diagramiotest --check --only stencils/outdoor   (run()): both measures build and read back, five languages,
//                       category outdoor, the engine keeps every value, every master dropped in French on a page
//                       of 1:200, copies equal to their source, own NameU in no other stencil, sizes in the shape
//                       data both ways (crown, parking spaces), docking (gate, zebra crossing), joining (paths,
//                       not hedge to fence), a sprinkler sitting in its line

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::design::apply::{self, Scope};
use diagram_core::design::catalog;
use diagram_core::formula::{Engine, Input};
use diagram_core::glue::{self, End};
use diagram_core::instance::{MasterTexts, StencilTexts};
use diagram_core::{autoconn, plan, CellAddr, DocKind, Document, Owner, PageRef, RowKey, SecKey, ShapeRef, SheetRef, Transaction, Unit, Value};
use diagram_io::stencil;
use diagram_io::vsdx::{self, Measure};

use crate::stencil_plans::{add_page, at, glue_near, label, line, recalc, render_page, turn};
use crate::templates::files_of;
use crate::{out, H};

const MM: f64 = 1.0 / 25.4;

/// the stencils of JD47 (folder names)
pub(crate) const FOLDERS: [&str; 8] = ["site_exterior", "site_irrigation", "site_vehicles", "site_garden", "site_parking", "site_plants", "site_sports", "site_public"];

/// stencil `folder` built (metric)
pub(crate) fn built(folder: &'static str) -> Result<Document, String> {
    stencil::build(&files_of("stencils", folder), Measure::Metric).map(|b| b.doc).map_err(|e| format!("stencils/{folder}/{e}"))
}

/// diagramiotest --write-jd47-overview DIR [--folder F]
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
    for f in FOLDERS.iter().copied().chain(["walls", "furniture", "interior", "bld_structure", "annotations"]) {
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

fn put(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], page: PageRef, f: &str, nu: &str, p: (f64, f64), deg: f64) -> Option<ShapeRef> {
    let src = find(docs, f)?;
    let s = at(tx, eng, src, page, nu, p, (0.0, 0.0), None);
    if s.is_none() {
        out(&format!("error: no master {nu} in {f}\n"));
    }
    let s = s?;
    if deg != 0.0 {
        turn(tx, eng, s, deg);
    }
    Some(s)
}

fn strip(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], page: PageRef, f: &str, nu: &str, b: (f64, f64), e: (f64, f64)) -> Option<ShapeRef> {
    let src = find(docs, f)?;
    let s = line(tx, eng, src, page, nu, b, e);
    if s.is_none() {
        out(&format!("error: no master {nu} in {f}\n"));
    }
    s
}

// a chain of strips through the points, each end joined to the next (plan::join)
fn chain(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], page: PageRef, f: &str, nu: &str, pts: &[(f64, f64)]) -> Vec<ShapeRef> {
    let mut v = Vec::new();
    for w in pts.windows(2) {
        if let Some(s) = strip(tx, eng, docs, page, f, nu, w[0], w[1]) {
            let _ = plan::join(tx, eng, Owner::Page(page), s, 10.0 * MM);
            recalc(tx, eng, s);
            v.push(s);
        }
    }
    v
}

// an opening (gate, crossing) on the strip under it
fn dock(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], page: PageRef, f: &str, nu: &str, b: (f64, f64), e: (f64, f64)) {
    if let Some(o) = strip(tx, eng, docs, page, f, nu, b, e) {
        if !matches!(plan::dock(tx, eng, Owner::Page(page), o, 200.0 * MM), Ok(Some(_))) {
            out(&format!("error: {nu} did not dock\n"));
        }
        recalc(tx, eng, o);
    }
}

// a line (a dynamic connector) from b to e, routed
fn pipe(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, b: (f64, f64), e: (f64, f64)) -> Option<ShapeRef> {
    let c = crate::stencil_business::put_1d(tx, src, page, nu, b, e)?;
    recalc(tx, eng, c);
    let _ = glue::update(tx, eng, &[c]);
    recalc(tx, eng, c);
    Some(c)
}

// a shape dropped onto a line sits in it (autoconn::insert_inline)
fn inline(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], page: PageRef, f: &str, nu: &str, p: (f64, f64), c: ShapeRef) -> Option<ShapeRef> {
    let s = put(tx, eng, docs, page, f, nu, p, 0.0)?;
    match autoconn::insert_inline(tx, eng, Owner::Page(page), s, c) {
        Ok(ins) => Some(ins.connector),
        Err(e) => {
            out(&format!("error: {nu} not inline: {e:?}\n"));
            None
        }
    }
}

fn probe_doc() -> Option<Document> {
    let docs = all_built();
    let st = crate::stencil_business::built("standard").ok()?;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let p1 = add_page(&mut doc, true, "Schablonen 1:100", 594.0, 420.0, 100.0)?;
    let p2 = add_page(&mut doc, false, "Straßen und Sport 1:200", 420.0, 297.0, 200.0)?;
    let p3 = add_page(&mut doc, false, "Lageplan 1:200", 420.0, 297.0, 200.0)?;
    let mut eng = crate::stencil_software::metrics_engine();
    let eng = &mut eng;
    // the design on every page, as the app gives a new page the drawing's design
    let nl = catalog::netlab();
    let mut tx = doc.transaction("Design");
    apply::apply(&mut tx, eng, nl.id, &nl.theme_xml(), Scope::All, 0).ok()?;
    let _ = tx.commit();
    let mut tx = doc.transaction("probe");

    // ---- page 1 (1:100, A2): drawing mm = 100 x paper mm
    let lab = |tx: &mut Transaction, page: PageRef, x: f64, y: f64, w: f64, t: &str| label(tx, &st, page, (x, y), w, t);
    lab(&mut tx, p1, 29700.0, 41000.0, 57000.0, "JD47 Probeblatt: Außenanlagen (Design NetLab), Seite 1:100 – echte Größe");
    lab(&mut tx, p1, 29700.0, 40000.0, 57000.0, "Fahrzeuge (SH-176) und Außen (SH-164): von oben, Fahrtrichtung rechts; Polizeiwagen auch von der Seite");
    let x = row(&mut tx, eng, &docs, p1, "site_vehicles", &["Compact car", "Midsize car", "Small delivery van", "Truck", "Bicycle top view"], 1500.0, 37500.0, 900.0);
    row(&mut tx, eng, &docs, p1, "site_exterior", &["Police car", "Police car side view"], x + 600.0, 37500.0, 900.0);
    lab(&mut tx, p1, 29700.0, 34700.0, 57000.0, "Pflanzen (SH-196): Krone in den Shape-Daten · Gartenzubehör (SH-178): Beläge, Rasen · zum Vergleich P2-Esstisch und Stuhl, JD46-Liege");
    let x = row(&mut tx, eng, &docs, p1, "site_plants", &["Deciduous tree A", "Conifer A", "Deciduous shrub A", "Potted plant 1"], 1500.0, 29200.0, 900.0);
    let x = row(&mut tx, eng, &docs, p1, "site_garden", &["Concrete slabs", "Brick paving 1", "Lawn"], x + 600.0, 29200.0, 900.0);
    let x = row(&mut tx, eng, &docs, p1, "furniture", &["Rectangular dining table", "Chair"], x + 600.0, 29200.0, 400.0);
    row(&mut tx, eng, &docs, p1, "interior", &["Lounger"], x + 300.0, 29200.0, 300.0);
    lab(&mut tx, p1, 29700.0, 24200.0, 57000.0, "Streifen auf der Achse: Laubhecke, Holzzaun mit Tor (rastet ein), Maschendrahtzaun, Einfahrt, Gartenweg · Öffentliche Plätze (SH-214)");
    chain(&mut tx, eng, &docs, p1, "site_plants", "Broadleaf hedge", &[(1500.0, 22500.0), (11500.0, 22500.0)]);
    let fence = chain(&mut tx, eng, &docs, p1, "site_garden", "Wooden fence", &[(13500.0, 22500.0), (23500.0, 22500.0), (23500.0, 17500.0)]);
    if !fence.is_empty() {
        dock(&mut tx, eng, &docs, p1, "site_garden", "Wooden fence gate", (17500.0, 22500.0), (18500.0, 22500.0));
    }
    chain(&mut tx, eng, &docs, p1, "site_garden", "Chain-link fence", &[(26000.0, 22500.0), (36000.0, 22500.0)]);
    chain(&mut tx, eng, &docs, p1, "site_garden", "Driveway", &[(1500.0, 18500.0), (11500.0, 18500.0)]);
    chain(&mut tx, eng, &docs, p1, "site_garden", "Garden path", &[(13500.0, 15500.0), (18500.0, 15500.0), (21000.0, 13500.0)]);
    row(&mut tx, eng, &docs, p1, "site_public", &["Park bench", "Street light", "Litter bin", "Picnic table", "Pond 1"], 26000.0, 18000.0, 900.0);
    lab(&mut tx, p1, 29700.0, 12300.0, 57000.0, "Bewässerung (SH-168): Leitungen, Ventil und Steuergerät in Papiergröße, der Regner in echter Größe (Wurfweite 6 m) sitzt in der Leitung");
    if let Some(src) = find(&docs, "site_irrigation") {
        if let Some(c) = pipe(&mut tx, eng, src, p1, "Lateral line", (1500.0, 6200.0), (26000.0, 6200.0)) {
            if let Some(c2) = inline(&mut tx, eng, &docs, p1, "site_irrigation", "Irrigation valve", (4000.0, 6200.0), c) {
                inline(&mut tx, eng, &docs, p1, "site_irrigation", "Rotary sprinkler", (14000.0, 6200.0), c2);
            }
        }
        put(&mut tx, eng, &docs, p1, "site_irrigation", "Irrigation controller", (30000.0, 6200.0), 0.0);
        pipe(&mut tx, eng, src, p1, "Irrigation main line", (34000.0, 6200.0), (44000.0, 6200.0));
    }

    // ---- page 2 (1:200): roads, parking, sports
    lab(&mut tx, p2, 42000.0, 57400.0, 80000.0, "JD47 Probeblatt: Parkplätze und Straßen (SH-194), Sport- und Freizeitanlagen (SH-209), Seite 1:200");
    if strip(&mut tx, eng, &docs, p2, "site_parking", "Straight road", (2000.0, 46000.0), (60000.0, 46000.0)).is_some() {
        dock(&mut tx, eng, &docs, p2, "site_parking", "Zebra crossing", (30000.0, 46000.0), (34000.0, 46000.0));
    }
    put(&mut tx, eng, &docs, p2, "site_parking", "Junction area", (63250.0, 46000.0), 0.0);
    chain(&mut tx, eng, &docs, p2, "site_parking", "Straight road", &[(66500.0, 46000.0), (82000.0, 46000.0)]);
    put(&mut tx, eng, &docs, p2, "site_parking", "Parking row 1", (14000.0, 36000.0), 0.0);
    put(&mut tx, eng, &docs, p2, "site_parking", "Parking space 1", (24000.0, 36000.0), 0.0);
    put(&mut tx, eng, &docs, p2, "site_vehicles", "Midsize car", (10250.0, 36000.0), 90.0);
    put(&mut tx, eng, &docs, p2, "site_vehicles", "Compact car", (15250.0, 36000.0), 90.0);
    put(&mut tx, eng, &docs, p2, "site_vehicles", "Truck", (36000.0, 36000.0), 0.0);
    put(&mut tx, eng, &docs, p2, "site_vehicles", "Turning circle small", (55000.0, 34000.0), 0.0);
    put(&mut tx, eng, &docs, p2, "site_sports", "Tennis court", (22000.0, 15000.0), 0.0);
    put(&mut tx, eng, &docs, p2, "site_sports", "Rectangular pool", (52000.0, 18000.0), 0.0);
    put(&mut tx, eng, &docs, p2, "site_sports", "Swings", (66000.0, 18000.0), 0.0);
    put(&mut tx, eng, &docs, p2, "site_sports", "Play equipment", (74000.0, 18000.0), 0.0);

    // ---- page 3 (1:200): a small site plan
    site_plan(&mut tx, eng, &docs, p3);
    lab(&mut tx, p3, 42000.0, 57400.0, 80000.0, "JD47 Probeblatt: Lageplan 1:200 – Haus, Zufahrt, Parkplatz, Weg, Hecke, Zaun, Bäume, Terrasse mit P2-Tisch und JD46-Liege, Regner");
    let _ = tx.commit();
    Some(doc)
}

fn site_plan(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], page: PageRef) {
    let owner = Owner::Page(page);
    // the street at the bottom, the plot above it
    strip(tx, eng, docs, page, "site_parking", "Straight road", (0.0, 7000.0), (84000.0, 7000.0));
    // the house: 14 x 10 m, outer walls 36.5 cm (bld_structure), a door to the south and to the garden
    let (x0, y0, x1, y1) = (30000.0, 26000.0, 44000.0, 36000.0);
    if let Some(w) = find(docs, "bld_structure") {
        let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
        let mut walls = Vec::new();
        for i in 0..4 {
            if let Some(s) = line(tx, eng, w, page, "Wall (structure)", corners[i], corners[(i + 1) % 4]) {
                crate::stencil_business::set_prop(tx, s, "Thickness", 365.0 * MM);
                recalc(tx, eng, s);
                walls.push(s);
            }
        }
        for i in 0..walls.len() {
            let next = walls[(i + 1) % walls.len()];
            if let Some(p) = glue::ends(tx.doc(), walls[i]).map(|(_, e)| (e[0] / MM, e[1] / MM)) {
                glue_near(tx, eng, walls[i], End::End, next, p);
            }
        }
        for (b, e) in [((x0 + 2000.0, y0), (x0 + 3010.0, y0)), ((x1 - 4010.0, y1), (x1 - 3000.0, y1))] {
            if let Some(o) = line(tx, eng, w, page, "Door (structure)", b, e) {
                let _ = plan::dock(tx, eng, owner, o, 50.0 * MM);
                recalc(tx, eng, o);
            }
        }
    }
    // driveway from the street to the east of the house, parking with three spaces and two cars beside it
    chain(tx, eng, docs, page, "site_garden", "Driveway", &[(47500.0, 10250.0), (47500.0, 34000.0)]);
    if let Some(p) = put(tx, eng, docs, page, "site_parking", "Parking row 1", (54750.0, 15500.0), 0.0) {
        crate::stencil_business::set_prop(tx, p, "Count", 3.0);
        recalc(tx, eng, p);
    }
    put(tx, eng, docs, page, "site_vehicles", "Midsize car", (52250.0, 15600.0), 90.0);
    put(tx, eng, docs, page, "site_vehicles", "Compact car", (57250.0, 15500.0), 90.0);
    // the path from the front door to the street
    chain(tx, eng, docs, page, "site_garden", "Garden path", &[(x0 + 2500.0, y0 - 300.0), (x0 + 2500.0, 18000.0), (40000.0, 12000.0), (46000.0, 12000.0)]);
    // hedge on the west and north boundary, a wooden fence with a gate on the east
    chain(tx, eng, docs, page, "site_plants", "Broadleaf hedge", &[(8000.0, 11000.0), (8000.0, 52000.0), (62000.0, 52000.0)]);
    let fence = chain(tx, eng, docs, page, "site_garden", "Wooden fence", &[(62000.0, 52000.0), (62000.0, 11000.0)]);
    if !fence.is_empty() {
        dock(tx, eng, docs, page, "site_garden", "Wooden fence gate", (62000.0, 41000.0), (62000.0, 40000.0));
    }
    // the garden behind the house: lawn, terrace with a P2 table and chairs and a JD46 lounger, trees, play
    if let Some(l) = put(tx, eng, docs, page, "site_garden", "Lawn", (33000.0, 44000.0), 0.0) {
        crate::stencil_business::set_prop(tx, l, "Length", 40000.0 * MM);
        crate::stencil_business::set_prop(tx, l, "Width", 12000.0 * MM);
        recalc(tx, eng, l);
    }
    if let Some(t) = put(tx, eng, docs, page, "site_garden", "Concrete slabs", (36000.0, 38500.0), 0.0) {
        crate::stencil_business::set_prop(tx, t, "Length", 6000.0 * MM);
        crate::stencil_business::set_prop(tx, t, "Width", 4000.0 * MM);
        recalc(tx, eng, t);
    }
    put(tx, eng, docs, page, "furniture", "Rectangular dining table", (35000.0, 38500.0), 0.0);
    put(tx, eng, docs, page, "interior", "Lounger", (38500.0, 38600.0), 0.0);
    put(tx, eng, docs, page, "site_plants", "Deciduous tree A", (16000.0, 44000.0), 0.0);
    put(tx, eng, docs, page, "site_plants", "Deciduous tree A", (54000.0, 45000.0), 0.0);
    put(tx, eng, docs, page, "site_plants", "Conifer A", (14000.0, 20000.0), 0.0);
    put(tx, eng, docs, page, "site_plants", "Conifer A", (20000.0, 16000.0), 0.0);
    put(tx, eng, docs, page, "site_plants", "Deciduous shrub A", (27000.0, 48500.0), 0.0);
    put(tx, eng, docs, page, "site_public", "Park bench", (22000.0, 48800.0), 180.0);
    put(tx, eng, docs, page, "site_sports", "Swings", (46000.0, 47000.0), 0.0);
    // irrigation: a lateral line through the lawn with a valve and two sprinklers
    if let Some(src) = find(docs, "site_irrigation") {
        if let Some(c) = pipe(tx, eng, src, page, "Lateral line", (24000.0, 41500.0), (50000.0, 41500.0)) {
            if let Some(c2) = inline(tx, eng, docs, page, "site_irrigation", "Irrigation valve", (26000.0, 41500.0), c) {
                if let Some(c3) = inline(tx, eng, docs, page, "site_irrigation", "Rotary sprinkler", (32000.0, 41500.0), c2) {
                    inline(tx, eng, docs, page, "site_irrigation", "Rotary sprinkler", (44000.0, 41500.0), c3);
                }
            }
        }
    }
    put(tx, eng, docs, page, "annotations", "North arrow 1", (76000.0, 50000.0), 0.0);
    put(tx, eng, docs, page, "annotations", "Drawing scale", (74000.0, 16000.0), 0.0);
    put(tx, eng, docs, page, "site_public", "Street light", (26000.0, 11400.0), 0.0);
    put(tx, eng, docs, page, "site_public", "Litter bin", (44000.0, 11300.0), 0.0);
}

/// diagramiotest --write-jd47-probe DIR
pub fn probe(dir: &str) -> i32 {
    let Some(mut doc) = probe_doc() else { return 1 };
    let mut ok = crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd47.vsdx"));
    let pages: Vec<PageRef> = doc.pages().collect();
    for (k, &p) in pages.iter().enumerate() {
        ok &= render_page(&mut doc, p, &format!("{dir}/probeblatt-jd47-{}.png", k + 1), 150.0);
    }
    if ok { 0 } else { 1 }
}

// ---------------------------------------------------------------- the Visio counter-check

/// the templates of VL-63 JD47 changed
const TEMPLATES: [&str; 2] = ["site_plan", "ceiling_plan"];

/// diagramiotest --write-jd47-gegenprobe DIR: the eight stencils in both measures (schablonen/), the site plan
/// and the reflected ceiling plan of VL-63 (vorlagen/, their samples as drawings), the probe sheet, every master
/// (JD47-Alle-Shapes, a page per stencil) and the sizes for the script (JD47-Groessen); each drawing with the
/// texts JFDiagrammer expects (-erwartet.tsv) and a PNG per page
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
                let Ok(l) = vsdx::read(&bytes, &vsdx::Limits::VSDX) else {
                    ok = false;
                    continue;
                };
                let mut doc = l.doc;
                diagram_io::template::to_drawing(&mut doc, 0);
                ok &= save_all(&mut doc, &format!("JD47-{folder}-{starter}"));
            }
        }
    }
    match probe_doc() {
        Some(mut doc) => ok &= save_all(&mut doc, "JD47-Probeblatt"),
        None => ok = false,
    }
    let docs: Vec<(&'static str, Document)> = FOLDERS.iter().filter_map(|&f| built(f).ok().map(|d| (f, d))).collect();
    ok &= docs.len() == FOLDERS.len();
    match all_shapes_doc(&docs) {
        Some((mut doc, good)) => {
            ok &= good;
            ok &= save_all(&mut doc, "JD47-Alle-Shapes");
        }
        None => ok = false,
    }
    match sizes_doc() {
        Some(mut doc) => ok &= save_all(&mut doc, "JD47-Groessen"),
        None => ok = false,
    }
    if ok { 0 } else { 1 }
}

// every master of the eight stencils, a page per stencil in rows at the size it has on that page: A1 at 1:200,
// Sport- und Freizeitanlagen A0 at 1:500 (real size for the masters of 1:100 and 1:200 alike)
fn all_shapes_doc(docs: &[(&'static str, Document)]) -> Option<(Document, bool)> {
    let mut ok = true;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let mut eng = Engine::new();
    for (k, (folder, src)) in docs.iter().enumerate() {
        let title = String::from(StencilTexts::of(src).name(0));
        let (pw, ph, scale) = if *folder == "site_sports" { (1189.0, 841.0, 500.0) } else { (841.0, 594.0, 200.0) };
        let page = add_page(&mut doc, k == 0, &title, pw, ph, scale)?;
        let mut tx = doc.transaction("Alle Shapes");
        let _ = tx.rename_page(page, &title, folder);
        let (wa, ha) = (tx.single("Width"), tx.single("Height"));
        // each master's size on this page: dropped once far off, measured, deleted
        let mut sizes = Vec::new();
        for m in src.masters() {
            let size = diagram_core::instance::import_master(&mut tx, src, m)
                .and_then(|local| diagram_core::instance::place(&mut tx, page, local, -1.0e5, -1.0e5, 0))
                .ok()
                .map(|s| {
                    recalc(&mut tx, &mut eng, s);
                    let wh = (num(tx.doc(), s, &wa).abs() / MM, num(tx.doc(), s, &ha).abs() / MM);
                    let _ = tx.delete_shape(s);
                    wh
                });
            sizes.push(size);
        }
        let gap = 6.0 * scale;
        let (mut x, mut y, mut row_h) = (gap, ph * scale - gap, 0.0f64);
        for (m, size) in src.masters().zip(sizes) {
            let nu = MasterTexts::of(src, m).name_u;
            let Some((w, hh)) = size.filter(|(w, hh)| w.is_finite() && hh.is_finite()) else {
                out(&format!("error: {folder}/{nu} does not drop\n"));
                ok = false;
                continue;
            };
            if x + w > pw * scale - gap && x > gap {
                x = gap;
                y -= row_h + gap;
                row_h = 0.0;
            }
            let placed = diagram_core::instance::import_master(&mut tx, src, m)
                .and_then(|local| diagram_core::instance::place(&mut tx, page, local, (x + w * 0.5) * MM, (y - hh * 0.5) * MM, 0));
            match placed {
                Ok(s) => recalc(&mut tx, &mut eng, s),
                Err(e) => {
                    out(&format!("error: {folder}/{nu}: {e:?}\n"));
                    ok = false;
                }
            }
            x += w + gap;
            row_h = row_h.max(hh);
        }
        if y - row_h < 0.0 {
            out(&format!("error: {folder}: the masters do not fit on the page\n"));
            ok = false;
        }
        let _ = tx.commit();
    }
    // the design on every page, as the app gives a new page the drawing's design
    let nl = catalog::netlab();
    let mut tx = doc.transaction("Design");
    ok &= apply::apply(&mut tx, &mut eng, nl.id, &nl.theme_xml(), Scope::All, 0).is_ok();
    let _ = tx.commit();
    Some((doc, ok))
}

// for the script: on a page of 1:200 a lawn, a tree and a parking row (their shape data changed in Visio), a fence
// with its gate and a road with its zebra crossing (the fence's and the road's width changed), a lateral line with
// a sprinkler set into it (its throw changed)
fn sizes_doc() -> Option<Document> {
    let docs = all_built();
    let (ga, pa, pl, ir) = (find(&docs, "site_garden")?, find(&docs, "site_parking")?, find(&docs, "site_plants")?, find(&docs, "site_irrigation")?);
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let page = add_page(&mut doc, true, "Größen 1:200", 420.0, 297.0, 200.0)?;
    let owner = Owner::Page(page);
    let mut eng = Engine::new();
    let mut tx = doc.transaction("sizes");
    at(&mut tx, &mut eng, ga, page, "Lawn", (12000.0, 47000.0), (0.0, 0.0), None)?;
    at(&mut tx, &mut eng, pl, page, "Deciduous tree A", (40000.0, 47000.0), (0.0, 0.0), None)?;
    at(&mut tx, &mut eng, pa, page, "Parking row 1", (65000.0, 47000.0), (0.0, 0.0), None)?;
    line(&mut tx, &mut eng, ga, page, "Wooden fence", (5000.0, 32000.0), (35000.0, 32000.0))?;
    let g = line(&mut tx, &mut eng, ga, page, "Wooden fence gate", (15000.0, 32000.0), (16000.0, 32000.0))?;
    plan::dock(&mut tx, &mut eng, owner, g, 200.0 * MM).ok().flatten()?;
    recalc(&mut tx, &mut eng, g);
    line(&mut tx, &mut eng, pa, page, "Straight road", (42000.0, 32000.0), (82000.0, 32000.0))?;
    let z = line(&mut tx, &mut eng, pa, page, "Zebra crossing", (58000.0, 32000.0), (62000.0, 32000.0))?;
    plan::dock(&mut tx, &mut eng, owner, z, 200.0 * MM).ok().flatten()?;
    recalc(&mut tx, &mut eng, z);
    let c = pipe(&mut tx, &mut eng, ir, page, "Lateral line", (10000.0, 14000.0), (70000.0, 14000.0))?;
    let s = at(&mut tx, &mut eng, ir, page, "Rotary sprinkler", (40000.0, 14000.0), (0.0, 0.0), None)?;
    autoconn::insert_inline(&mut tx, &mut eng, owner, s, c).ok()?;
    let _ = tx.commit();
    Some(doc)
}

// ---------------------------------------------------------------- the checks (stencils/outdoor)

/// diagramiotest --check --only stencils/outdoor
pub fn run(h: &mut H) {
    let mut docs: Vec<(&'static str, Document)> = Vec::new();
    for folder in FOLDERS {
        for m in [Measure::Metric, Measure::Us] {
            let tag = format!("stencils/outdoor/{folder}/{}", if m == Measure::Us { "us" } else { "metric" });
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
            h.check(&format!("{tag}/masters"), n > 0 && five && st.category == "outdoor" && st.names.iter().all(|x| !x.is_empty()), format!("{n} masters, five languages {five}, category {}", st.category));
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
    mechanics(h, &docs);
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

// every master dropped in French on a page of 1:200 and recalculated: no error values
fn drop_all(h: &mut H, docs: &[(&str, Document)]) {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = add_page(&mut doc, true, "1:200", 420.0, 297.0, 200.0) else { return };
    let fr = diagram_core::instance::lang_index("fr").unwrap_or(0);
    let mut tx = doc.transaction("drop");
    let mut eng = Engine::new();
    let (mut placed, mut kept, mut fail) = (0usize, 0usize, String::new());
    for (k, (_, src)) in docs.iter().enumerate() {
        for (i, m) in src.masters().enumerate() {
            let nu = MasterTexts::of(src, m).name_u;
            match diagram_core::instance::import_master(&mut tx, src, m).and_then(|local| diagram_core::instance::place(&mut tx, page, local, (2000.0 + 2500.0 * i as f64) * MM, (2000.0 + 6000.0 * k as f64) * MM, fr)) {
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
    h.check("stencils/outdoor/drop", fail.is_empty() && placed == want && kept == 0 && bad.is_empty(), format!("{placed} instances of {want}, recalc kept {kept}, errors {bad:?}{fail}"));
}

// copies of other generators' masters are their sources unchanged (make_site.py was run after the last change
// there); a master in several outdoor stencils is the same file in each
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
                // the source folder's name as the table of sources has it (files_of wants it for good)
                let Some(pf) = crate::templates::SOURCES.iter().find(|x| x.0 == "stencils" && x.1 == pf).map(|x| x.1) else {
                    bad.push_str(&format!(" {folder}/{m}: Quelle {pf} fehlt"));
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
    h.check("stencils/outdoor/copies", n > 0 && bad.is_empty(), format!("{n} copies{bad}"));
}

// the NameU of the outdoor stencils' own masters (not the copies) appear in no other stencil: a drawing
// with masters of several stencils keeps them apart (Visio replaces a master of the same NameU)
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
    h.check("stencils/outdoor/names", !ours.is_empty() && clash.is_empty(), format!("{} own NameU, also elsewhere {clash:?}", ours.len()));
}

// a cell of a shape (internal units)
fn num(doc: &Document, s: ShapeRef, a: &CellAddr) -> f64 {
    doc.resolve(SheetRef::Shape(s), a).num().unwrap_or(f64::NAN)
}

fn prop(tx: &mut Transaction, row: &str) -> CellAddr {
    CellAddr::row(SecKey::one(tx.intern("Property")), RowKey::Named(tx.intern(row)), tx.intern("Value"))
}

// sizes in the shape data both ways: a tree's crown (Prop.Diameter in m), a parking row's number of spaces
// (dragging its width sets the count, rounded)
fn sizes(h: &mut H, docs: &[(&str, Document)]) {
    let (Some(pl), Some(pa)) = (find(docs, "site_plants"), find(docs, "site_parking")) else { return };
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = add_page(&mut doc, true, "1:200", 420.0, 297.0, 200.0) else { return };
    let mut eng = Engine::new();
    let mut tx = doc.transaction("sizes");
    let (Some(t), Some(p)) = (at(&mut tx, &mut eng, pl, page, "Deciduous tree A", (20000.0, 20000.0), (0.0, 0.0), None), at(&mut tx, &mut eng, pa, page, "Parking row 1", (50000.0, 20000.0), (0.0, 0.0), None)) else {
        h.check("stencils/outdoor/sizes", false, String::from("no tree or parking row"));
        return;
    };
    let (pd, pc) = (prop(&mut tx, "Diameter"), prop(&mut tx, "Count"));
    let (w, hh) = (tx.single("Width"), tx.single("Height"));
    let w0 = num(tx.doc(), t, &w) / MM;
    let _ = eng.user_set(&mut tx, SheetRef::Shape(t), &pd, Input::Value(Value::Num(6000.0 * MM), Some(Unit::Meters)));
    recalc(&mut tx, &mut eng, t);
    let (w1, h1) = (num(tx.doc(), t, &w) / MM, num(tx.doc(), t, &hh) / MM);
    let _ = eng.user_set(&mut tx, SheetRef::Shape(t), &w, Input::Value(Value::Num(10000.0 * MM), Some(Unit::Millimeters)));
    recalc(&mut tx, &mut eng, t);
    let (d2, unit) = (num(tx.doc(), t, &pd) / MM, tx.doc().resolve(SheetRef::Shape(t), &pd).unit());
    let r0 = num(tx.doc(), p, &w) / MM;
    let _ = eng.user_set(&mut tx, SheetRef::Shape(p), &w, Input::Value(Value::Num(12000.0 * MM), Some(Unit::Millimeters)));
    recalc(&mut tx, &mut eng, p);
    let (r1, c1) = (num(tx.doc(), p, &w) / MM, num(tx.doc(), p, &pc));
    let _ = tx.commit();
    let near = |a: f64, b: f64| (a - b).abs() < 0.01;
    h.check(
        "stencils/outdoor/sizes",
        near(w0, 8000.0) && near(w1, 6000.0) && near(h1, 6000.0) && near(d2, 10000.0) && unit == Some(Unit::Meters) && near(r0, 10000.0) && near(c1, 5.0) && near(r1, 12500.0),
        format!("tree {w0} -> data 6 m: {w1} x {h1} -> width 10 m: data {d2} {unit:?}; parking row {r0} -> width 12 m: {c1} spaces, {r1}"),
    );
}

// strips and what sits in them: a gate docks into a fence and takes its thickness, a zebra crossing into a road
// (its width), paths join end to end, a hedge does not join a fence, a sprinkler sits in a lateral line
fn mechanics(h: &mut H, docs: &[(&str, Document)]) {
    let (Some(ga), Some(pa), Some(pl), Some(ir)) = (find(docs, "site_garden"), find(docs, "site_parking"), find(docs, "site_plants"), find(docs, "site_irrigation")) else { return };
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = add_page(&mut doc, true, "1:200", 420.0, 297.0, 200.0) else { return };
    let owner = Owner::Page(page);
    let mut eng = Engine::new();
    let eng = &mut eng;
    let mut tx = doc.transaction("mechanics");
    let mut out = String::new();
    let mut ok = true;
    // the gate in the fence
    let fence = line(&mut tx, eng, ga, page, "Wooden fence", (5000.0, 50000.0), (25000.0, 50000.0));
    let gate = line(&mut tx, eng, ga, page, "Wooden fence gate", (10000.0, 50000.0), (11000.0, 50000.0));
    if let (Some(f), Some(g)) = (fence, gate) {
        let d = plan::dock(&mut tx, eng, owner, g, 200.0 * MM).ok().flatten();
        let hf = crate::stencil_plans::formula_of(tx.doc(), g, "Height");
        let fid = tx.doc().shape(f).map(|x| x.id()).unwrap_or(0);
        let good = d.is_some_and(|x| x.wall == f) && hf.contains(&format!("Sheet.{fid}!"));
        ok &= good;
        out.push_str(&format!("gate docked {good} ({hf}); "));
    } else {
        ok = false;
        out.push_str("no fence/gate; ");
    }
    // the zebra crossing in the road takes the road's width
    let road = line(&mut tx, eng, pa, page, "Straight road", (5000.0, 30000.0), (45000.0, 30000.0));
    let zebra = line(&mut tx, eng, pa, page, "Zebra crossing", (20000.0, 30000.0), (24000.0, 30000.0));
    if let (Some(r), Some(z)) = (road, zebra) {
        let d = plan::dock(&mut tx, eng, owner, z, 200.0 * MM).ok().flatten();
        recalc(&mut tx, eng, z);
        let ha = tx.single("Height");
        let hz = num(tx.doc(), z, &ha) / MM;
        let good = d.is_some_and(|x| x.wall == r) && (hz - 6500.0).abs() < 0.5;
        ok &= good;
        out.push_str(&format!("zebra docked {good} (height {hz}); "));
    } else {
        ok = false;
        out.push_str("no road/zebra; ");
    }
    // two paths end to end; a hedge ending on the fence does not join it
    let p1 = line(&mut tx, eng, ga, page, "Garden path", (5000.0, 10000.0), (15000.0, 10000.0));
    let p2 = line(&mut tx, eng, ga, page, "Garden path", (15000.0, 10000.0), (20000.0, 15000.0));
    let hedge = line(&mut tx, eng, pl, page, "Broadleaf hedge", (25000.0, 40000.0), (25000.0, 50000.0));
    if let (Some(_), Some(b), Some(hd)) = (p1, p2, hedge) {
        let j = plan::join(&mut tx, eng, owner, b, 10.0 * MM).unwrap_or(0);
        let jh = plan::join(&mut tx, eng, owner, hd, 10.0 * MM).unwrap_or(9);
        let good = j == 1 && jh == 0;
        ok &= good;
        out.push_str(&format!("path joins {j}, hedge on fence {jh}; "));
    } else {
        ok = false;
        out.push_str("no paths/hedge; ");
    }
    // the sprinkler in the lateral line: two connectors glued to it
    if let Some(c) = pipe(&mut tx, eng, ir, page, "Lateral line", (30000.0, 10000.0), (60000.0, 10000.0)) {
        let s = at(&mut tx, eng, ir, page, "Rotary sprinkler", (45000.0, 10000.0), (0.0, 0.0), None);
        let r = s.map(|s| (s, autoconn::insert_inline(&mut tx, eng, owner, s, c)));
        let good = match r {
            Some((s, Ok(ins))) => {
                let g1 = glue::glued(tx.doc(), c)[1];
                let g2 = glue::glued(tx.doc(), ins.connector)[0];
                matches!(g1, glue::Target::Point { shape, .. } if shape == s) && matches!(g2, glue::Target::Point { shape, .. } if shape == s)
            }
            _ => false,
        };
        ok &= good;
        out.push_str(&format!("sprinkler inline {good}"));
    } else {
        ok = false;
        out.push_str("no lateral line");
    }
    let _ = tx.commit();
    h.check("stencils/outdoor/mechanics", ok, out);
}
