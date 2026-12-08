// stencil_directions -- (JD48) the map stencils of Pläne und Grundrisse › Karte: SH-216 Freizeitanlagen, SH-217 Markante
// Gebäude, SH-218 Stadtbahn, SH-219 Straßen, SH-220 Verkehr, SH-221 Wegbeschreibung 3D; own sources only, written by
// JFDiagrammer/stencils/make_directions.py
//
//   diagramiotest --write-jd48-probe DIR      probeblatt-jd48.vsdx and a PNG per page: shapes of every stencil, a
//                       small directions map (junction, T-junction, curve, metro line with stations, signs, landmarks,
//                       destination) and the same part of town as a directions map 3-D
//   diagramiotest --write-jd48-overview DIR [--folder F]   <folder>-alle.png and -alle-kontrast.png of the stencils;
//                       JFD_SOURCES_DIR=apps/JFDiagrammer reads the sources from disk
//   diagramiotest --check --only stencils/directions   (run()): both measures build and read back, five languages,
//                       category directions, the engine keeps every value, every master dropped in French, NameU in no
//                       other stencil, roads join (end to end, onto an axis, at a junction's arm) and stations dock

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::glue::{self, End};
use diagram_core::instance::{MasterTexts, StencilTexts};
use diagram_core::{plan, DocKind, Document, Owner, PageRef, ShapeRef, Transaction};
use diagram_io::stencil;
use diagram_io::vsdx::{self, Measure};

use crate::stencil_plans::{add_page, at, label, line, recalc, render_page, turn};
use crate::templates::files_of;
use crate::{out, H};

const MM: f64 = 1.0 / 25.4;

/// the stencils of JD48 (folder names)
pub(crate) const FOLDERS: [&str; 6] = ["map_recreation", "map_landmarks", "map_metro", "map_roads", "map_transport", "map_directions_3d"];

/// stencil `folder` built (metric)
pub(crate) fn built(folder: &'static str) -> Result<Document, String> {
    stencil::build(&files_of("stencils", folder), Measure::Metric).map(|b| b.doc).map_err(|e| format!("stencils/{folder}/{e}"))
}

/// diagramiotest --write-jd48-overview DIR [--folder F]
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

// the design NetLab on every page (Visio colours a page without a theme of its own with its default theme)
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

// whether a master is 1-D (its master shape has BeginX)
fn one_d(src: &Document, nu: &str) -> Option<f64> {
    let m = src.masters().find(|&m| MasterTexts::of(src, m).name_u == nu)?;
    let (w, _) = crate::stencil_business::master_size(src, m);
    let master = src.master(m)?;
    let slot = master.master_shape()?;
    let s = ShapeRef { owner: Owner::Master(m), slot };
    glue::is_one_d(src, s).then_some(w / MM)
}

// a row of masters of stencil f from x0 along y (drawing mm): each at its own size (1-D masters along x), gap between
fn row(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], page: PageRef, f: &str, names: &[&str], x0: f64, y: f64, gap: f64) -> f64 {
    let Some(src) = find(docs, f) else { return x0 };
    let mut x = x0;
    for nu in names {
        let Some(m) = src.masters().find(|&m| MasterTexts::of(src, m).name_u == *nu) else {
            out(&format!("error: no master {nu} in {f}\n"));
            continue;
        };
        if let Some(len) = one_d(src, nu) {
            line(tx, eng, src, page, nu, (x, y), (x + len, y));
            x += len + gap;
            continue;
        }
        let (w, _) = crate::stencil_business::master_size(src, m);
        let w = w / MM;
        at(tx, eng, src, page, nu, (x + w * 0.5, y), (0.0, 0.0), None);
        x += w + gap;
    }
    x
}

// move shape s so that its connection point nearest to `from` (drawing mm) lies on `to`
fn snap(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, from: (f64, f64), to: (f64, f64)) {
    let q = [from.0 * MM, from.1 * MM];
    let best = glue::connection_points(tx.doc(), s).into_iter().min_by(|a, b| {
        let d = |p: [f64; 2]| (p[0] - q[0]) * (p[0] - q[0]) + (p[1] - q[1]) * (p[1] - q[1]);
        d(a.at).total_cmp(&d(b.at))
    });
    if let Some(c) = best {
        let _ = diagram_core::ops::move_shapes(tx, eng, &[s], [to.0 * MM - c.at[0], to.1 * MM - c.at[1]]);
        recalc(tx, eng, s);
    }
}

// a connection point of s nearest to p (drawing mm), in drawing mm
fn point_near(doc: &Document, s: ShapeRef, p: (f64, f64)) -> Option<(f64, f64)> {
    let q = [p.0 * MM, p.1 * MM];
    glue::connection_points(doc, s)
        .into_iter()
        .min_by(|a, b| {
            let d = |p: [f64; 2]| (p[0] - q[0]) * (p[0] - q[0]) + (p[1] - q[1]) * (p[1] - q[1]);
            d(a.at).total_cmp(&d(b.at))
        })
        .map(|c| (c.at[0] / MM, c.at[1] / MM))
}

fn text(tx: &mut Transaction, s: Option<ShapeRef>, t: &str) {
    if let Some(s) = s {
        let _ = tx.set_text(s, Some(diagram_core::Text::plain(t)));
    }
}

/// the probe drawing: page 1 shapes of every stencil, page 2 a directions map, page 3 the same as a directions map 3-D
fn probe_doc() -> Option<Document> {
    let docs = all_built();
    if docs.len() != FOLDERS.len() {
        return None;
    }
    let st = crate::stencil_business::built("standard").ok()?;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let p1 = add_page(&mut doc, true, "Shapes", 420.0, 297.0, 1.0)?;
    let p2 = add_page(&mut doc, false, "Wegbeschreibung", 297.0, 210.0, 1.0)?;
    let p3 = add_page(&mut doc, false, "Wegbeschreibung 3D", 297.0, 210.0, 1.0)?;
    let mut eng = crate::stencil_software::metrics_engine();
    let eng = &mut eng;
    let mut tx = doc.transaction("probe");
    let lab = |tx: &mut Transaction, page: PageRef, x: f64, y: f64, w: f64, t: &str| label(tx, &st, page, (x, y), w, t);

    // ---- page 1: shapes of every stencil
    lab(&mut tx, p1, 210.0, 287.0, 400.0, "JD48 Probeblatt: Karte und Wegbeschreibung (Design NetLab), Seite 1:1");
    lab(&mut tx, p1, 210.0, 272.0, 400.0, "Freizeitanlagen (SH-216)                          Markante Gebäude (SH-217)");
    let x = row(&mut tx, eng, &docs, p1, "map_recreation", &["Map campground", "Map campfire", "Map hiking", "Map swimming"], 20.0, 255.0, 8.0);
    row(&mut tx, eng, &docs, p1, "map_landmarks", &["Map train station", "Map town hall", "Map petrol station", "Map deciduous tree", "Map destination", "Map north arrow"], x + 30.0, 255.0, 12.0);
    lab(&mut tx, p1, 210.0, 232.0, 400.0, "Stadtbahn (SH-218): Linie, abgerundet, flexibel, Kurve; Station rastet in die Linie ein");
    let x = row(&mut tx, eng, &docs, p1, "map_metro", &["Metro line", "Rounded metro line", "Flexible metro line", "Metro curve 1"], 20.0, 212.0, 12.0);
    if let Some(src) = find(&docs, "map_metro") {
        let l = line(&mut tx, eng, src, p1, "Metro line", (x + 10.0, 212.0), (x + 70.0, 212.0));
        let s = line(&mut tx, eng, src, p1, "Metro station", (x + 38.0, 212.0), (x + 42.0, 212.0));
        text(&mut tx, s, "Station");
        if let (Some(l), Some(s)) = (l, s) {
            let _ = plan::docked(&mut tx, eng, Owner::Page(p1), &[s, l], 2.0 * MM);
            recalc(&mut tx, eng, s);
        }
    }
    lab(&mut tx, p1, 210.0, 185.0, 400.0, "Straßen (SH-219): eckig, abgerundet, flexibel, Kurve, Ecke, 4-Weg, 3-Weg, Kreisverkehr");
    row(&mut tx, eng, &docs, p1, "map_roads", &["Map road", "Map rounded road", "Map flexible road", "Map curve 1", "Map corner", "Map 4-way junction", "Map 3-way junction", "Map roundabout"], 20.0, 160.0, 12.0);
    lab(&mut tx, p1, 210.0, 130.0, 400.0, "Verkehr (SH-220): Verkehrszeichen nach dem Wiener Übereinkommen, Ampel, Gleis, Ortspunkt");
    row(&mut tx, eng, &docs, p1, "map_transport", &["Stop sign", "Give way sign", "No entry sign", "No vehicles sign", "Parking sign", "Danger sign", "Traffic light", "Map railway", "Town dot"], 20.0, 112.0, 12.0);
    lab(&mut tx, p1, 210.0, 88.0, 400.0, "Wegbeschreibung 3D (SH-221): isometrische Kacheln 20 × 10 mm, Gebäude, Baum, Auto");
    if let Some(src) = find(&docs, "map_directions_3d") {
        let mut x = 30.0;
        for nu in ["3-D straight road 1", "3-D straight road 2", "3-D crossroads", "3-D three roads", "3-D corner 1", "3-D block 1", "3-D petrol station 1", "3-D tree", "3-D car 1"] {
            at(&mut tx, eng, src, p1, nu, (x, 55.0), (0.0, 0.0), None);
            x += 32.0;
        }
    }

    // ---- page 2: a small directions map
    directions_map(&mut tx, eng, &docs, p2);
    lab(&mut tx, p2, 148.0, 203.0, 280.0, "JD48 Probeblatt: Wegbeschreibung – Kreuzung, Einmündung, Kurve, Stadtbahn mit Stationen, Zeichen, Gebäude, Ziel");
    // ---- page 3: the same part of town in 3-D
    directions_3d(&mut tx, eng, &docs, p3);
    lab(&mut tx, p3, 148.0, 203.0, 280.0, "JD48 Probeblatt: derselbe Ausschnitt als Wegbeschreibung 3D (isometrische Kacheln)");
    let _ = tx.commit();
    netlab(&mut doc);
    Some(doc)
}

// the directions map of page 2 (A4 landscape 1:1, mm)
fn directions_map(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], page: PageRef) {
    let owner = Owner::Page(page);
    let (Some(r), Some(t), Some(m), Some(l)) = (find(docs, "map_roads"), find(docs, "map_transport"), find(docs, "map_metro"), find(docs, "map_landmarks")) else { return };
    let mut all: Vec<ShapeRef> = Vec::new();
    let mut put_line = |tx: &mut Transaction, eng: &mut Engine, src: &Document, nu: &str, b: (f64, f64), e: (f64, f64), name: &str| -> Option<ShapeRef> {
        let s = line(tx, eng, src, page, nu, b, e)?;
        if !name.is_empty() {
            text(tx, Some(s), name);
        }
        all.push(s);
        Some(s)
    };
    // the main road with a junction at (120, 105), the cross road up and down from it
    let j = at(tx, eng, r, page, "Map 4-way junction", (120.0, 105.0), (0.0, 0.0), None);
    put_line(tx, eng, r, "Map road", (20.0, 105.0), (110.0, 105.0), "Hauptstraße");
    let main_b = put_line(tx, eng, r, "Map road", (130.0, 105.0), (230.0, 105.0), "Hauptstraße");
    put_line(tx, eng, r, "Map road", (120.0, 115.0), (120.0, 192.0), "Bahnhofstraße");
    put_line(tx, eng, r, "Map rounded road", (120.0, 95.0), (120.0, 30.0), "Am Park");
    // a T-junction: the side road ends on the main road's axis
    put_line(tx, eng, r, "Map road", (205.0, 40.0), (205.0, 105.0), "Schulweg");
    // a curve at the main road's end, turned to go up, and a flexible road from it to the destination
    let c = at(tx, eng, r, page, "Map curve 1", (240.0, 112.5), (0.0, 0.0), None);
    if let Some(c) = c {
        turn(tx, eng, c, -90.0);
        snap(tx, eng, c, (230.0, 105.0), (230.0, 105.0));
        if let Some(top) = point_near(tx.doc(), c, (245.0, 125.0)) {
            if let Some(f) = put_line(tx, eng, r, "Map flexible road", top, (top.0 + 12.0, 175.0), "Am Ziel") {
                crate::stencil_business::set_ctl(tx, f, "Bulge", None, Some(9.0));
                recalc(tx, eng, f);
            }
        }
    }
    let _ = main_b;
    // a metro line with two stations
    let u = put_line(tx, eng, m, "Metro line", (25.0, 165.0), (205.0, 165.0), "U2");
    for (x, name) in [(70.0, "Bahnhof"), (165.0, "Rathaus")] {
        if let Some(s) = line(tx, eng, m, page, "Metro station", (x - 2.0, 165.0), (x + 2.0, 165.0)) {
            text(tx, Some(s), name);
            all.push(s);
        }
    }
    // join and dock as the app does after a drop: roads onto roads and the junction, stations into the line
    let _ = plan::docked(tx, eng, owner, &all, 3.0 * MM);
    for &s in &all {
        recalc(tx, eng, s);
    }
    let _ = (j, u);
    // signs and landmarks
    at(tx, eng, t, page, "Stop sign", (212.0, 93.0), (0.0, 0.0), None);
    at(tx, eng, t, page, "Give way sign", (128.0, 120.0), (0.0, 0.0), None);
    at(tx, eng, t, page, "Parking sign", (232.0, 168.0), (0.0, 0.0), None);
    at(tx, eng, t, page, "Traffic light", (110.0, 117.0), (0.0, 0.0), None);
    at(tx, eng, l, page, "Map train station", (45.0, 188.0), (0.0, 0.0), None);
    at(tx, eng, l, page, "Map town hall", (165.0, 135.0), (0.0, 0.0), None);
    at(tx, eng, l, page, "Map petrol station", (228.0, 85.0), (0.0, 0.0), None);
    at(tx, eng, l, page, "Map deciduous tree", (60.0, 80.0), (0.0, 0.0), None);
    at(tx, eng, l, page, "Map deciduous tree", (80.0, 78.0), (0.0, 0.0), None);
    at(tx, eng, l, page, "Map destination", (262.0, 182.0), (0.0, 0.0), None);
    at(tx, eng, l, page, "Map north arrow", (275.0, 30.0), (0.0, 0.0), None);
    line(tx, eng, t, page, "Map railway", (20.0, 18.0), (280.0, 18.0));
}

// the directions map 3-D of page 3: cells (u, v) of 20 x 10 mm around an origin
fn directions_3d(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], page: PageRef) {
    let Some(src) = find(docs, "map_directions_3d") else { return };
    let (ox, oy) = (150.0, 150.0);
    let cell = |u: f64, v: f64| (ox + (u - v) * 10.0, oy - (u + v) * 5.0);
    let mut ground: Vec<(f64, f64, &str)> = Vec::new();
    for u in 0..9 {
        let nu = match u {
            3 => "3-D crossroads",
            6 => "3-D three roads",
            _ => "3-D straight road 1",
        };
        ground.push((u as f64, 3.0, nu));
    }
    ground.push((9.0, 3.0, "3-D corner 1"));
    for v in [0, 1, 2, 4, 5, 6] {
        ground.push((3.0, v as f64, "3-D straight road 2"));
    }
    for v in [4, 5] {
        ground.push((6.0, v as f64, "3-D straight road 2"));
        ground.push((9.0, v as f64, "3-D straight road 2"));
    }
    ground.sort_by(|a, b| (a.0 + a.1).total_cmp(&(b.0 + b.1)));
    for (u, v, nu) in &ground {
        let (x, y) = cell(u + 0.5, v + 0.5);
        at(tx, eng, src, page, nu, (x, y), (0.0, 0.0), None);
    }
    let mut things: Vec<(f64, f64, &str)> = alloc::vec![
        (1.0, 1.0, "3-D block 1"), (4.0, 1.0, "3-D block 1"), (5.0, 2.0, "3-D petrol station 1"), (10.0, 2.0, "3-D block 1"),
        (1.0, 5.0, "3-D tree"), (2.0, 5.0, "3-D tree"), (4.0, 5.0, "3-D tree"), (5.0, 3.0, "3-D car 1"), (8.0, 1.0, "3-D block 1"),
    ];
    things.sort_by(|a, b| (a.0 + a.1).total_cmp(&(b.0 + b.1)));
    for (u, v, nu) in things {
        let (x, y) = cell(u + 0.5, v + 0.5);
        at(tx, eng, src, page, nu, (x, y), (0.0, 0.0), None);
    }
    if let Some(l) = find(docs, "map_landmarks") {
        let (x, y) = cell(9.5, 5.5);
        at(tx, eng, l, page, "Map destination", (x, y + 4.0), (0.0, 0.0), None);
    }
}

/// diagramiotest --write-jd48-probe DIR
pub fn probe(dir: &str) -> i32 {
    let Some(mut doc) = probe_doc() else { return 1 };
    let mut ok = crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd48.vsdx"));
    let pages: Vec<PageRef> = doc.pages().collect();
    for (k, &p) in pages.iter().enumerate() {
        ok &= render_page(&mut doc, p, &format!("{dir}/probeblatt-jd48-{}.png", k + 1), 150.0);
    }
    if ok { 0 } else { 1 }
}

/// the templates of VL-64 (JD48)
pub(crate) const TEMPLATES: [&str; 2] = ["directional_map", "directional_map_3d"];

/// the templates of VL-64 built for measure m with only the stencils they need (the map stencils and the callouts of
/// the starters' tip): fast enough for the check group
fn vl64(m: Measure) -> Vec<(&'static str, Result<Vec<(diagram_io::template::BuiltTemplate, Vec<u8>)>, String>)> {
    let mut st = Vec::new();
    for f in FOLDERS.iter().copied().chain(["callouts"]) {
        match stencil::build(&files_of("stencils", f), m) {
            Ok(b) => st.push(b),
            Err(e) => return TEMPLATES.iter().map(|&t| (t, Err(format!("stencils/{f}/{e}")))).collect(),
        }
    }
    let lookup = |stem: &str| st.iter().find(|b| b.file == stem).map(|b| b.doc.clone());
    TEMPLATES
        .iter()
        .map(|&f| (f, diagram_io::template::build_vstx(&files_of("templates", f), m, &lookup).map_err(|e| format!("templates/{f}/{e}"))))
        .collect()
}

/// every visible master of the map stencils, a page per stencil (two when it does not fit), each at its own size with
/// its German name under it; returns the document and a tag per page
fn all_shapes_doc(docs: &[(&str, Document)]) -> Option<(Document, Vec<String>)> {
    use diagram_core::MasterRef;
    let st = crate::stencil_business::built("standard").ok()?;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let mut eng = crate::stencil_software::metrics_engine();
    let eng = &mut eng;
    let mut tags = Vec::new();
    let mut pages = Vec::new();
    // lay out first (sizes in mm), then place
    for (folder, src) in docs {
        let hidden = src.sym("Hidden");
        let is_hidden = |m: MasterRef| src.master(m).and_then(|x| hidden.and_then(|s| diagram_core::attr(&x.header.attrs, s))).is_some_and(|v| src.str(v) == "1");
        let masters: Vec<MasterRef> = src.masters().filter(|&m| !is_hidden(m)).collect();
        let (mut x, mut y, mut row_h, mut part) = (15.0, 270.0, 0.0f64, 1);
        let mut items: Vec<(usize, MasterRef, f64, f64, f64, f64)> = Vec::new();
        for m in masters {
            let nu = MasterTexts::of(src, m).name_u;
            let (w, h) = crate::stencil_business::master_size(src, m);
            let (w, h) = match one_d(src, &nu) {
                Some(len) => (len, 8.0),
                None => (w / MM, h / MM),
            };
            // a smart junction's arm reaches 15 mm beyond its box
            let h = if nu.starts_with("Smart junction") { 42.0 } else { h };
            let cw = w.max(34.0) + 8.0;
            if x + cw > 410.0 {
                x = 15.0;
                y -= row_h + 14.0;
                row_h = 0.0;
            }
            if y - h < 12.0 {
                part += 1;
                x = 15.0;
                y = 270.0;
                row_h = 0.0;
            }
            items.push((part, m, x, y, w, h));
            x += cw;
            row_h = row_h.max(h);
        }
        for p in 1..=part {
            let tag = if part > 1 { format!("{folder}-{p}") } else { String::from(*folder) };
            let page = add_page(&mut doc, pages.is_empty(), &tag, 420.0, 297.0, 1.0)?;
            pages.push((page, *folder, p, items.iter().filter(|i| i.0 == p).cloned().collect::<Vec<_>>()));
            tags.push(tag);
        }
    }
    let mut tx = doc.transaction("all shapes");
    for (page, folder, p, items) in &pages {
        let Some(src) = find(docs, folder) else { continue };
        label(&mut tx, &st, *page, (210.0, 287.0), 400.0, &format!("JD48 alle Shapes: {folder} ({p}), Design NetLab, 1:1"));
        for &(_, m, x, y, w, h) in items {
            let t = MasterTexts::of(src, m);
            let nu = t.name_u.as_str();
            if let Some(len) = one_d(src, nu) {
                let yy = if nu.starts_with("Smart junction") { y - 20.0 } else { y - 4.0 };
                let _ = line(&mut tx, eng, src, *page, nu, (x, yy), (x + len, yy));
            } else {
                at(&mut tx, eng, src, *page, nu, (x + w * 0.5, y - h * 0.5), (0.0, 0.0), None);
            }
            label(&mut tx, &st, *page, (x + w.max(34.0) * 0.5, y - h - 5.0), w.max(34.0) + 6.0, &t.names[0]);
        }
    }
    let _ = tx.commit();
    netlab(&mut doc);
    Some((doc, tags))
}

/// the glue for Visio (JD48-Kleben.vsdx): a road onto the axis of a smart road, a road at the arm of a smart junction, a
/// bridge and a road break docked into a road, a metro line with two stations, a transfer station between them and a
/// second line, a stop callout glued to a station; Visio moves what is glued when jd48_check.vbs moves the roads
fn glue_doc(docs: &[(&str, Document)]) -> Option<Document> {
    let (r, t, m) = (find(docs, "map_roads")?, find(docs, "map_transport")?, find(docs, "map_metro")?);
    let st = crate::stencil_business::built("standard").ok()?;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let page = add_page(&mut doc, true, "Kleben", 297.0, 210.0, 1.0)?;
    let owner = Owner::Page(page);
    let mut eng = crate::stencil_software::metrics_engine();
    let eng = &mut eng;
    let mut tx = doc.transaction("glue");
    label(&mut tx, &st, page, (148.0, 203.0), 280.0, "JD48 Kleben: Einmündung auf intelligente Straße, Arm der Kreuzung, Brücke, Unterbrechung, Stationen");
    let mut made = Vec::new();
    let mut put = |tx: &mut Transaction, src: &Document, nu: &str, b: (f64, f64), e: (f64, f64), txt: Option<&str>| {
        let s = line(tx, eng, src, page, nu, b, e);
        text(tx, s, txt.unwrap_or(""));
        if let Some(s) = s {
            made.push(s);
        }
    };
    put(&mut tx, t, "Smart road 1", (20.0, 170.0), (150.0, 170.0), Some("B 27"));
    put(&mut tx, r, "Map road", (60.0, 130.0), (60.0, 170.0), Some("Einmündung"));
    put(&mut tx, t, "Smart junction 1", (170.0, 140.0), (270.0, 140.0), Some("Kreuzung"));
    put(&mut tx, r, "Map road", (220.0, 155.5), (220.0, 195.0), Some("Arm"));
    put(&mut tx, r, "Map road", (20.0, 100.0), (150.0, 100.0), Some("Brückenstraße"));
    put(&mut tx, r, "Map bridge", (50.0, 100.5), (60.0, 100.5), None);
    put(&mut tx, r, "Map road break", (100.0, 100.5), (104.0, 100.5), None);
    put(&mut tx, m, "Metro line", (20.0, 50.0), (150.0, 50.0), Some("U1"));
    put(&mut tx, m, "Metro line", (20.0, 30.0), (150.0, 30.0), Some("U2"));
    put(&mut tx, m, "Metro station", (78.0, 50.5), (82.0, 50.5), Some("Markt"));
    put(&mut tx, m, "Metro station", (78.0, 30.5), (82.0, 30.5), Some("Markt Süd"));
    let _ = plan::docked(&mut tx, eng, owner, &made, 2.0 * MM);
    for &s in &made {
        recalc(&mut tx, eng, s);
    }
    // the transfer station and the callout glued to the stations' middles
    let stations: Vec<ShapeRef> = made.iter().copied().filter(|&s| plan::opening_kind(tx.doc(), s).is_some() && plan::dock_kind(tx.doc(), s) == 3.0).collect();
    if let [a, b] = stations[..] {
        if let (Some(pa), Some(pb)) = (point_near(tx.doc(), a, (80.0, 50.0)), point_near(tx.doc(), b, (80.0, 30.0))) {
            let ts = line(&mut tx, eng, m, page, "Metro transfer station", pa, pb);
            let co = line(&mut tx, eng, m, page, "Metro stop callout", pa, (110.0, 65.0));
            text(&mut tx, co, "Markt");
            for (s, end, at, on) in [(ts, End::Begin, pa, a), (ts, End::End, pb, b), (co, End::Begin, pa, a)] {
                if let Some(s) = s {
                    if let Some(c) = glue::connection_points(tx.doc(), on).into_iter().find(|c| (c.at[0] / MM - at.0).abs() < 0.01 && (c.at[1] / MM - at.1).abs() < 0.01) {
                        let _ = glue::glue(&mut tx, eng, s, end, c.at, glue::Target::Point { shape: on, row: c.row });
                    }
                }
            }
        }
    }
    let _ = tx.commit();
    netlab(&mut doc);
    Some(doc)
}

/// diagramiotest --write-jd48-gegenprobe DIR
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
        for (folder, r) in vl64(m) {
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
                let Some(page) = doc.pages().next() else { continue };
                let name = format!("JD48-{folder}-{starter}");
                ok &= crate::stencil_business::save(&doc, &format!("{dir}/{name}.vsdx"));
                ok &= render_page(&mut doc, page, &format!("{dir}/{name}.png"), 110.0);
            }
        }
    }
    match probe_doc() {
        Some(doc) => ok &= crate::stencil_business::save(&doc, &format!("{dir}/JD48-Probeblatt.vsdx")),
        None => ok = false,
    }
    let docs = all_built();
    match glue_doc(&docs) {
        Some(mut doc) => {
            ok &= crate::stencil_business::save(&doc, &format!("{dir}/JD48-Kleben.vsdx"));
            let first = doc.pages().next();
            if let Some(p) = first {
                ok &= render_page(&mut doc, p, &format!("{dir}/JD48-Kleben.png"), 110.0);
            }
        }
        None => ok = false,
    }
    let Some((mut doc, tags)) = all_shapes_doc(&docs) else { return 1 };
    ok &= crate::stencil_business::save(&doc, &format!("{dir}/JD48-Alle-Shapes.vsdx"));
    let pages: Vec<PageRef> = doc.pages().collect();
    for (&p, tag) in pages.iter().zip(&tags) {
        ok &= render_page(&mut doc, p, &format!("{dir}/JD48-Alle-Shapes-{tag}.png"), 110.0);
    }
    if ok { 0 } else { 1 }
}

// ---------------------------------------------------------------- the checks (stencils/directions)

/// diagramiotest --check --only stencils/directions
pub fn run(h: &mut H) {
    let mut docs: Vec<(&'static str, Document)> = Vec::new();
    for folder in FOLDERS {
        for m in [Measure::Metric, Measure::Us] {
            let tag = format!("stencils/directions/{folder}/{}", if m == Measure::Us { "us" } else { "metric" });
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
            h.check(&format!("{tag}/masters"), n > 0 && five && st.category == "directions" && st.names.iter().all(|x| !x.is_empty()), format!("{n} masters, five languages {five}, category {}", st.category));
            let (cells, written, bad) = crate::stencil_shapes::engine_state(&doc);
            let bad: Vec<String> = bad.into_iter().filter(|b| !crate::stencil_plans::env_dependent(b)).collect();
            h.check(&format!("{tag}/engine"), bad.is_empty() && written == 0, format!("{cells} formula cells, {written} changed, kept {bad:?}"));
            if m == Measure::Metric {
                docs.push((folder, doc));
            }
        }
    }
    names(h);
    if docs.len() == FOLDERS.len() {
        joins(h, &docs);
    }
    starters(h);
}

// the starters of VL-64 as new drawings: the roads of the directions map joined to each other and to the junction and
// curve, the stations docked into the metro line; the 3-D starter has its tiles
fn starters(h: &mut H) {
    let mut seen = 0;
    for (folder, r) in vl64(Measure::Metric) {
        let Ok(forms) = r else {
            h.check(&format!("stencils/directions/starters/{folder}"), false, String::from("does not build"));
            continue;
        };
        for (b, bytes) in forms {
            if b.starter.is_none() {
                continue;
            }
            let Ok(l) = vsdx::read(&bytes, &vsdx::Limits::VSDX) else { continue };
            let mut doc = l.doc;
            diagram_io::template::to_drawing(&mut doc, 0);
            let Some(page) = doc.pages().next() else { continue };
            seen += 1;
            let shapes: Vec<ShapeRef> = doc.top_shapes(Owner::Page(page)).collect();
            let walls = shapes.iter().filter(|&&s| plan::axis_section(&doc, s).is_some() && glue::is_one_d(&doc, s)).count();
            let glued_ends: usize = shapes
                .iter()
                .filter(|&&s| plan::axis_section(&doc, s).is_some() && glue::is_one_d(&doc, s))
                .map(|&s| [End::Begin, End::End].iter().filter(|&&e| glued_to(&doc, s, e).is_some()).count())
                .sum();
            let openings: Vec<ShapeRef> = shapes.iter().copied().filter(|&s| plan::opening_kind(&doc, s).is_some()).collect();
            let docked = openings.iter().filter(|&&s| glued_to(&doc, s, End::Begin).is_some() && glued_to(&doc, s, End::End).is_some()).count();
            let tag = format!("stencils/directions/starters/{folder}");
            if folder == "directional_map" {
                // main road twice at the junction, the station road and the park road at it, the school lane onto the main
                // road, the goal road at the curve (begin) = at least 7 ends; two stations
                h.check(&tag, walls >= 7 && glued_ends >= 7 && openings.len() == 2 && docked == 2, format!("{} shapes, {walls} roads and lines with {glued_ends} glued ends, stations docked {docked} of {}", shapes.len(), openings.len()));
            } else {
                h.check(&tag, shapes.len() >= 30, format!("{} shapes", shapes.len()));
            }
        }
    }
    h.check("stencils/directions/starters", seen == 2, format!("{seen} starters of VL-64"));
}

// the end of 1-D shape s (drawing mm)
fn end_of(doc: &Document, s: ShapeRef, which: End) -> (f64, f64) {
    let (b, e) = glue::ends(doc, s).unwrap_or(([0.0; 2], [0.0; 2]));
    let p = if which == End::Begin { b } else { e };
    (p[0] / MM, p[1] / MM)
}

fn glued_to(doc: &Document, s: ShapeRef, which: End) -> Option<ShapeRef> {
    match glue::glued(doc, s)[if which == End::Begin { 0 } else { 1 }] {
        glue::Target::Point { shape, .. } => Some(shape),
        _ => None,
    }
}

// roads and metro lines join as the app does after a drop (plan::docked): a road's end on another road's axis glues
// there (a T-junction) and follows the road; road ends at a junction's arms glue to them and follow the junction; a
// station on a metro line docks into it (both ends glued, Height its width)
fn joins(h: &mut H, docs: &[(&str, Document)]) {
    let (Some(r), Some(m)) = (find(docs, "map_roads"), find(docs, "map_metro")) else { return };
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = add_page(&mut doc, true, "1:1", 297.0, 210.0, 1.0) else { return };
    let owner = Owner::Page(page);
    let mut eng = Engine::new();
    let mut tx = doc.transaction("joins");
    let (Some(a), Some(b)) = (line(&mut tx, &mut eng, r, page, "Map road", (20.0, 50.0), (120.0, 50.0)), line(&mut tx, &mut eng, r, page, "Map road", (70.0, 10.0), (70.0, 50.0))) else {
        h.check("stencils/directions/join", false, String::from("no road"));
        return;
    };
    let _ = plan::docked(&mut tx, &mut eng, owner, &[b], 2.0 * MM);
    let t_glued = glued_to(tx.doc(), b, End::End) == Some(a);
    let _ = diagram_core::ops::move_shapes(&mut tx, &mut eng, &[a], [0.0, 10.0 * MM]);
    recalc(&mut tx, &mut eng, a);
    recalc(&mut tx, &mut eng, b);
    let t_end = end_of(tx.doc(), b, End::End);
    // a junction and two roads at its arms
    let j = at(&mut tx, &mut eng, r, page, "Map 4-way junction", (200.0, 120.0), (0.0, 0.0), None);
    let c = line(&mut tx, &mut eng, r, page, "Map road", (140.0, 120.0), (190.5, 120.0));
    let d = line(&mut tx, &mut eng, r, page, "Map rounded road", (200.0, 129.5), (200.0, 190.0));
    let (mut j_ok, mut j_end) = (false, (0.0, 0.0));
    if let (Some(j), Some(c), Some(d)) = (j, c, d) {
        let _ = plan::docked(&mut tx, &mut eng, owner, &[c, d], 2.0 * MM);
        j_ok = glued_to(tx.doc(), c, End::End) == Some(j) && glued_to(tx.doc(), d, End::Begin) == Some(j);
        let _ = diagram_core::ops::move_shapes(&mut tx, &mut eng, &[j], [5.0 * MM, 0.0]);
        recalc(&mut tx, &mut eng, j);
        recalc(&mut tx, &mut eng, c);
        recalc(&mut tx, &mut eng, d);
        j_end = end_of(tx.doc(), c, End::End);
    }
    // a station on a metro line
    let l = line(&mut tx, &mut eng, m, page, "Metro line", (20.0, 170.0), (120.0, 170.0));
    let st = line(&mut tx, &mut eng, m, page, "Metro station", (58.0, 171.0), (62.0, 171.0));
    let mut st_ok = false;
    if let (Some(l), Some(st)) = (l, st) {
        let _ = plan::docked(&mut tx, &mut eng, owner, &[st], 2.0 * MM);
        recalc(&mut tx, &mut eng, st);
        let hf = crate::stencil_plans::formula_of(tx.doc(), st, "Height");
        st_ok = glued_to(tx.doc(), st, End::Begin) == Some(l) && glued_to(tx.doc(), st, End::End) == Some(l) && hf.contains("JFD_WallThickness");
    }
    // a road onto the axis of a smart road (a group, its axis a polyline through the bend point) and a road at the arm
    // of a smart junction; a bridge docked into a road
    let (mut s_ok, mut s_end, mut sj_ok, mut sj_end, mut br_ok) = (false, (0.0, 0.0), false, (0.0, 0.0), false);
    if let Some(t) = find(docs, "map_transport") {
        let s = line(&mut tx, &mut eng, t, page, "Smart road 1", (150.0, 30.0), (280.0, 30.0));
        let e = line(&mut tx, &mut eng, r, page, "Map road", (190.0, 5.0), (190.0, 30.0));
        if let (Some(s), Some(e)) = (s, e) {
            let _ = plan::docked(&mut tx, &mut eng, owner, &[e], 2.0 * MM);
            s_ok = glued_to(tx.doc(), e, End::End) == Some(s);
            let _ = diagram_core::ops::move_shapes(&mut tx, &mut eng, &[s], [0.0, 5.0 * MM]);
            recalc(&mut tx, &mut eng, s);
            recalc(&mut tx, &mut eng, e);
            s_end = end_of(tx.doc(), e, End::End);
        }
        let sj = line(&mut tx, &mut eng, t, page, "Smart junction 1", (150.0, 140.0), (230.0, 140.0));
        let f = line(&mut tx, &mut eng, r, page, "Map road", (190.0, 155.5), (190.0, 200.0));
        if let (Some(sj), Some(f)) = (sj, f) {
            let _ = plan::docked(&mut tx, &mut eng, owner, &[f], 2.0 * MM);
            sj_ok = glued_to(tx.doc(), f, End::Begin) == Some(sj);
            let _ = diagram_core::ops::move_shapes(&mut tx, &mut eng, &[sj], [5.0 * MM, 0.0]);
            recalc(&mut tx, &mut eng, sj);
            recalc(&mut tx, &mut eng, f);
            sj_end = end_of(tx.doc(), f, End::Begin);
        }
    }
    let g = line(&mut tx, &mut eng, r, page, "Map road", (150.0, 80.0), (280.0, 80.0));
    let br = line(&mut tx, &mut eng, r, page, "Map bridge", (200.0, 80.5), (210.0, 80.5));
    if let (Some(g), Some(br)) = (g, br) {
        let _ = plan::docked(&mut tx, &mut eng, owner, &[br], 2.0 * MM);
        recalc(&mut tx, &mut eng, br);
        let hf = crate::stencil_plans::formula_of(tx.doc(), br, "Height");
        br_ok = glued_to(tx.doc(), br, End::Begin) == Some(g) && glued_to(tx.doc(), br, End::End) == Some(g) && hf.contains("JFD_WallThickness");
    }
    let _ = tx.commit();
    let near = |p: (f64, f64), q: (f64, f64)| (p.0 - q.0).abs() < 0.01 && (p.1 - q.1).abs() < 0.01;
    h.check("stencils/directions/smart", s_ok && near(s_end, (190.0, 35.0)), format!("road onto the smart road's axis {s_ok}, its end after the smart road moved up 5 mm {s_end:?}"));
    h.check("stencils/directions/smartjunction", sj_ok && near(sj_end, (195.0, 155.0)), format!("road at the arm {sj_ok}, its begin after the junction moved 5 mm {sj_end:?}"));
    h.check("stencils/directions/bridge", br_ok, format!("bridge docked into the road {br_ok}"));
    h.check("stencils/directions/join", t_glued && near(t_end, (70.0, 60.0)), format!("T-junction glued {t_glued}, its end after the road moved up 10 mm {t_end:?}"));
    h.check("stencils/directions/junction", j_ok && near(j_end, (195.0, 120.0)), format!("roads at the arms {j_ok}, the west road's end after the junction moved 5 mm {j_end:?}"));
    h.check("stencils/directions/station", st_ok, format!("station docked into the line {st_ok}"));
}

// the NameU of the map stencils appear in no other stencil (a drawing with masters of several stencils keeps them
// apart; Visio puts a master of the same NameU in place of another): read from the sources ("master:"), without
// building; a master in two of the map stencils is the same in both (a copy)
fn names(h: &mut H) {
    use alloc::collections::BTreeMap;
    let mut ours: BTreeMap<String, Vec<(&str, String)>> = BTreeMap::new();
    for folder in FOLDERS {
        let src = files_of("stencils", folder);
        let Some(st) = src("stencil.txt") else { continue };
        let list: Vec<String> = st.lines().find_map(|l| l.strip_prefix("masters:")).map(|m| m.split(',').map(|x| String::from(x.trim())).collect()).unwrap_or_default();
        for m in list {
            let Some(t) = src(&format!("{m}.master")) else { continue };
            if let Some(nu) = t.lines().find_map(|l| l.strip_prefix("master:")) {
                let body: String = t.lines().filter(|l| l.starts_with("name.") || l.starts_with("prompt.")).collect::<Vec<_>>().join("\n");
                ours.entry(String::from(nu.trim())).or_default().push((folder, body));
            }
        }
    }
    let twice: Vec<String> = ours.iter().filter(|(_, v)| v.iter().any(|(_, b)| *b != v[0].1)).map(|(n, v)| format!("{n} {:?}", v.iter().map(|x| x.0).collect::<Vec<_>>())).collect();
    let mut clash = Vec::new();
    for &(kind, folder, name, text) in crate::templates::SOURCES {
        if kind != "stencils" || !name.ends_with(".master") || FOLDERS.contains(&folder) {
            continue;
        }
        if let Some(nu) = text.lines().find_map(|l| l.strip_prefix("master:")) {
            if ours.contains_key(nu.trim()) {
                clash.push(format!("{} ({folder})", nu.trim()));
            }
        }
    }
    h.check("stencils/directions/names", !ours.is_empty() && twice.is_empty() && clash.is_empty(), format!("{} NameU, differing copies {twice:?}, also elsewhere {clash:?}", ours.len()));
}
