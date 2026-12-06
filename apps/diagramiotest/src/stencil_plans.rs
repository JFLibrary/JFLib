// stencil_plans -- (JD31) the plan stencils of apps/JFDiagrammer/stencils: walls, doors and windows
// (SH-213), office furniture (SH-171), furniture (SH-192), annotations (SH-267), dimensioning (SH-268),
// symbols (SH-274), title blocks (SH-276) and the electrical house installation (SH-E03); own sources only
//
//   diagramiotest --write-jd31-overview DIR   <folder>-alle.png and -alle-kontrast.png of the eight
//   diagramiotest --write-jd31-probe DIR      probeblatt-jd31.vsdx and a PNG per page: the shapes, a
//                       small floor plan at 1:50 with walls, doors, windows, furniture, dimensions and a
//                       title block, the same plan's electrical installation
//   diagramiotest --write-jd31-gegenprobe DIR the files of the Visio counter-check (gegenprobe())
//   diagramiotest --check --only stencils/plans   (run()): both measures build and read back, every
//                       master dropped in French, a door into a wall and along with it, walls joined,
//                       the values of a dimension, a room, the drawing scale and a title block

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::glue::{self, End, Target};
use diagram_core::instance::MasterTexts;
use diagram_core::render::Options;
use diagram_core::{plan, DocKind, Document, Owner, PageRef, ShapeRef, SheetRef, Transaction, Unit};
use diagram_io::stencil;
use diagram_io::vsdx::{self, Measure};
use diagram_view::export::raster;
use diagram_view::PageView;

use crate::stencil_structs::{none, put, set_single};
use crate::templates::files_of;
use crate::out;

const MM: f64 = 1.0 / 25.4;

/// the stencils of JD31 (folder names)
pub(crate) const FOLDERS: [&str; 8] = ["walls", "office_furniture", "furniture", "annotations", "dimensions", "signs", "title_blocks", "electrical_install"];

/// stencil `folder` built (metric)
pub(crate) fn built(folder: &'static str) -> Result<Document, String> {
    stencil::build(&files_of("stencils", folder), Measure::Metric).map(|b| b.doc).map_err(|e| format!("stencils/{folder}/{e}"))
}

fn all_built() -> Vec<(&'static str, Document)> {
    let mut v = Vec::new();
    for f in FOLDERS {
        match built(f) {
            Ok(d) => v.push((f, d)),
            Err(e) if e.contains("stencil.txt fehlt") => {}
            Err(e) => out(&format!("error: {e}\n")),
        }
    }
    v
}

fn find<'d>(docs: &'d [(&str, Document)], f: &str) -> Option<&'d Document> {
    docs.iter().find(|(n, _)| *n == f).map(|(_, d)| d)
}

/// diagramiotest --write-jd31-overview DIR
pub fn overview(dir: &str) -> i32 {
    let mut ok = true;
    // (JD31) and the callouts: their three configurable ones are JD31's
    for f in FOLDERS.iter().copied().chain(["callouts"]) {
        ok &= crate::stencil_overview::write(dir, f);
    }
    if ok { 0 } else { 1 }
}

// ---------------------------------------------------------------- the probe sheet

// a page of w x h mm at 1:scale (drawing mm per paper mm), named
pub(crate) fn add_page(doc: &mut Document, first: bool, name: &str, w: f64, h: f64, scale: f64) -> Option<PageRef> {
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

pub(crate) fn recalc(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef) {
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

// a 1-D instance of master `nu` with its ends at b and e (drawing mm)
pub(crate) fn line(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, b: (f64, f64), e: (f64, f64)) -> Option<ShapeRef> {
    let s = crate::stencil_business::put_1d(tx, src, page, nu, b, e)?;
    recalc(tx, eng, s);
    Some(s)
}

// an instance of `nu` with its pin at (x, y) drawing mm, the size w x h drawing mm (0: the master's)
pub(crate) fn at(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, p: (f64, f64), size: (f64, f64), text: Option<&str>) -> Option<ShapeRef> {
    let s = put(tx, src, page, nu, p, size, text, &none)?;
    recalc(tx, eng, s);
    Some(s)
}

pub(crate) fn turn(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, deg: f64) {
    set_single(tx, SheetRef::Shape(s), "Angle", deg * core::f64::consts::PI / 180.0, Some(Unit::Degrees));
    recalc(tx, eng, s);
}

// glue end `end` of `s` to the connection point of `t` nearest to page point p (drawing mm)
pub(crate) fn glue_near(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, end: End, t: ShapeRef, p: (f64, f64)) -> bool {
    let q = [p.0 * MM, p.1 * MM];
    let best = glue::connection_points(tx.doc(), t).into_iter().min_by(|a, b| {
        let sq = |v: f64| v * v;
        let da = sq(a.at[0] - q[0]) + sq(a.at[1] - q[1]);
        let db = sq(b.at[0] - q[0]) + sq(b.at[1] - q[1]);
        da.total_cmp(&db)
    });
    let Some(c) = best else { return false };
    let ok = glue::glue(tx, eng, s, end, c.at, Target::Point { shape: t, row: c.row }).is_ok();
    recalc(tx, eng, s);
    ok
}

pub(crate) fn label(tx: &mut Transaction, st: &Document, page: PageRef, p: (f64, f64), w: f64, t: &str) {
    put(tx, st, page, "Text box", p, (w, 6.0), Some(t), &none);
}

/// the probe drawing: page 1 the shapes at 1:1, page 2 a floor plan at 1:50, page 3 its electrical plan
fn probe_doc() -> Option<Document> {
    let docs = all_built();
    let st = crate::stencil_business::built("standard").ok()?;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let p1 = add_page(&mut doc, true, "Shapes", 420.0, 297.0, 1.0)?;
    let p2 = add_page(&mut doc, false, "Grundriss 1:50", 420.0, 297.0, 50.0)?;
    let p3 = add_page(&mut doc, false, "Elektroplan 1:50", 420.0, 297.0, 50.0)?;
    let mut eng = crate::stencil_software::metrics_engine();
    let eng = &mut eng;
    let mut tx = doc.transaction("probe");

    // ---- page 1: shapes of every stencil at 1:1 (maßstäbliche Master verkleinert wie in Visio)
    label(&mut tx, &st, p1, (210.0, 290.0), 400.0, "JD31 Probeblatt: Pläne, Bemaßung, Titelblöcke (Design NetLab) – maßstäbliche Shapes auf einer Seite 1:1 im Papiermaß");
    // rows: label at y, contents below
    if let Some(w) = find(&docs, "walls") {
        label(&mut tx, &st, p1, (110.0, 280.0), 200.0, "Wände, Türen und Fenster (SH-213), Master 1:50");
        let y = 258.0;
        if line(&mut tx, eng, w, p1, "Wall", (15.0, y), (90.0, y)).is_some() {
            for (nu, x) in [("Door", 25.0), ("Window", 58.0)] {
                if let Some(o) = line(&mut tx, eng, w, p1, nu, (x, y), (x + 18.0, y)) {
                    let _ = plan::dock(&mut tx, eng, Owner::Page(p1), o, 2.0 * MM);
                    recalc(&mut tx, eng, o);
                }
            }
        }
        at(&mut tx, eng, w, p1, "Room", (135.0, 245.0), (60.0, 45.0), None);
        at(&mut tx, eng, w, p1, "Pillar", (185.0, 258.0), (0.0, 0.0), None);
        at(&mut tx, eng, w, p1, "Area", (52.0, 222.0), (40.0, 22.0), None);
    }
    if let Some(d) = find(&docs, "dimensions") {
        label(&mut tx, &st, p1, (310.0, 280.0), 200.0, "Bemaßung – Technik (SH-268)");
        let y = 240.0;
        if at(&mut tx, eng, &st, p1, "Rectangle", (250.0, y), (40.0, 20.0), None).is_some() {
            if let Some(h) = line(&mut tx, eng, d, p1, "Horizontal", (230.0, y + 10.0), (270.0, y + 10.0)) {
                crate::stencil_business::set_ctl(&mut tx, h, "Line", None, Some(8.0));
                recalc(&mut tx, eng, h);
            }
            if let Some(v) = line(&mut tx, eng, d, p1, "Vertical", (270.0, y - 10.0), (270.0, y + 10.0)) {
                crate::stencil_business::set_ctl(&mut tx, v, "Line", Some(8.0), None);
                recalc(&mut tx, eng, v);
            }
        }
        at(&mut tx, eng, &st, p1, "Ellipse", (310.0, y), (30.0, 30.0), None);
        line(&mut tx, eng, d, p1, "Radius", (310.0, y), (320.6, y + 10.6));
        if let Some(a) = line(&mut tx, eng, d, p1, "Aligned", (340.0, y - 12.0), (380.0, y + 10.0)) {
            crate::stencil_business::set_ctl(&mut tx, a, "Line", None, Some(8.0));
            recalc(&mut tx, eng, a);
        }
        if let Some(a) = line(&mut tx, eng, d, p1, "Angle uneven", (385.0, y - 12.0), (410.0, y - 12.0)) {
            crate::stencil_business::set_ctl(&mut tx, a, "Leg", Some(12.0), Some(20.0));
            crate::stencil_business::set_ctl(&mut tx, a, "Radius", Some(14.0), None);
            recalc(&mut tx, eng, a);
        }
    }
    for (k, (folder, title, list)) in [
        ("office_furniture", "Büromöbel (SH-171), Master 1:50", &["Desk", "Office chair", "Rectangular conference table", "Round table"][..]),
        ("furniture", "Möbel (SH-192), Master 1:50", &["Sofa", "Double bed", "Rectangular dining table", "Palm"][..]),
    ]
    .into_iter()
    .enumerate()
    {
        let Some(f) = find(&docs, folder) else { continue };
        let x0 = 15.0 + 205.0 * k as f64;
        label(&mut tx, &st, p1, (x0 + 95.0, 200.0), 200.0, title);
        for (i, nu) in list.iter().enumerate() {
            at(&mut tx, eng, f, p1, nu, (x0 + 22.0 + 48.0 * i as f64, 170.0), (0.0, 0.0), None);
        }
    }
    if let Some(a) = find(&docs, "annotations") {
        label(&mut tx, &st, p1, (110.0, 140.0), 200.0, "Anmerkungen (SH-267)");
        let y = 118.0;
        if let Some(c) = at(&mut tx, eng, a, p1, "Callout straight line", (40.0, y + 8.0), (0.0, 0.0), Some("Fenster nach Süden")) {
            crate::stencil_business::set_ctl(&mut tx, c, "Association", Some(-12.0), Some(-14.0));
            recalc(&mut tx, eng, c);
        }
        at(&mut tx, eng, a, p1, "North arrow 1", (80.0, y), (0.0, 0.0), None);
        at(&mut tx, eng, a, p1, "Section 1", (105.0, y), (0.0, 0.0), None);
        at(&mut tx, eng, a, p1, "Level", (135.0, y), (0.0, 0.0), None);
        at(&mut tx, eng, a, p1, "Reference circle", (165.0, y), (0.0, 0.0), None);
        at(&mut tx, eng, a, p1, "Drawing scale", (40.0, y - 20.0), (0.0, 0.0), None);
    }
    if let Some(t) = find(&docs, "title_blocks") {
        label(&mut tx, &st, p1, (310.0, 140.0), 200.0, "Titelblöcke (SH-276)");
        at(&mut tx, eng, t, p1, "Title block small", (310.0, 118.0), (0.0, 0.0), None);
        at(&mut tx, eng, t, p1, "Projection method", (240.0, 92.0), (0.0, 0.0), None);
        at(&mut tx, eng, t, p1, "Scale", (290.0, 92.0), (0.0, 0.0), None);
    }
    if let Some(e) = find(&docs, "electrical_install") {
        label(&mut tx, &st, p1, (110.0, 78.0), 200.0, "Elektro-Hausinstallation (SH-E03, DIN EN 60617-11), doppelt vergrößert");
        let names = ["Socket outlet", "Double socket outlet", "Switch", "Two-way switch", "Light outlet", "Distribution board", "Electricity meter"];
        for (i, nu) in names.iter().enumerate() {
            let x = 22.0 + 27.0 * i as f64;
            if let Some(m) = e.masters().find(|&m| MasterTexts::of(e, m).name_u == *nu) {
                let (w, h) = crate::stencil_business::master_size(e, m);
                at(&mut tx, eng, e, p1, nu, (x, 58.0), (w / MM * 2.0, h / MM * 2.0), None);
                let name = String::from(MasterTexts::of(e, m).name(0));
                label(&mut tx, &st, p1, (x, 38.0), 26.0, &name);
            }
        }
    }
    if let Some(s) = find(&docs, "signs") {
        label(&mut tx, &st, p1, (310.0, 78.0), 200.0, "Symbole (SH-274) – nur Formen ohne ISO-Piktogramme");
        for (i, nu) in ["Prohibition sign", "Warning sign", "Sun", "Rain"].iter().enumerate() {
            at(&mut tx, eng, s, p1, nu, (240.0 + 32.0 * i as f64, 56.0), (0.0, 0.0), None);
        }
    }

    // ---- page 2: a floor plan at 1:50 (drawing mm)
    if let (Some(w), Some(d)) = (find(&docs, "walls"), find(&docs, "dimensions")) {
        floor_plan(&mut tx, eng, &docs, w, d, p2, false);
        floor_plan(&mut tx, eng, &docs, w, d, p3, true);
    }
    let _ = tx.commit();
    Some(doc)
}

// the corners of the flat's axis (drawing mm): 9.0 x 6.5 m, the inner wall at x = 6.0 m
const X0: f64 = 2500.0;
const Y0: f64 = 3700.0;
const X1: f64 = 11500.0;
const Y1: f64 = 10200.0;
const XI: f64 = 8000.0;

fn floor_plan(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], w: &Document, d: &Document, page: PageRef, electrical: bool) {
    let owner = Owner::Page(page);
    let walls: Vec<ShapeRef> = [((X0, Y0), (X1, Y0)), ((X1, Y0), (X1, Y1)), ((X1, Y1), (X0, Y1)), ((X0, Y1), (X0, Y0))]
        .iter()
        .filter_map(|&(b, e)| line(tx, eng, w, page, "Wall", b, e))
        .collect();
    // the outer walls 36.5 cm
    for &s in &walls {
        crate::stencil_business::set_prop(tx, s, "Thickness", 365.0 * MM);
        recalc(tx, eng, s);
    }
    // corners: each wall's end on the next wall's begin
    for i in 0..walls.len() {
        let next = walls[(i + 1) % walls.len()];
        let p = glue::ends(tx.doc(), walls[i]).map(|(_, e)| (e[0] / MM, e[1] / MM));
        if let Some(p) = p {
            glue_near(tx, eng, walls[i], End::End, next, p);
        }
    }
    // the inner wall, 11.5 cm, its ends joined onto the outer walls (points on their axis)
    if let Some(inner) = line(tx, eng, w, page, "Wall", (XI, Y0), (XI, Y1)) {
        crate::stencil_business::set_prop(tx, inner, "Thickness", 115.0 * MM);
        recalc(tx, eng, inner);
        let _ = plan::join(tx, eng, owner, inner, 10.0 * MM);
    }
    for (nu, b, e) in [
        ("Door", (X0 + 1500.0, Y0), (X0 + 2510.0, Y0)),
        ("Door", (XI, Y0 + 3600.0), (XI, Y0 + 4485.0)),
        ("Window", (X0 + 1500.0, Y1), (X0 + 3510.0, Y1)),
        ("Window", (XI + 1000.0, Y1), (XI + 2260.0, Y1)),
        ("Window", (X0, Y0 + 2500.0), (X0, Y0 + 4260.0)),
        ("Double door", (X1, Y0 + 3500.0), (X1, Y0 + 5010.0)),
    ] {
        if let Some(o) = line(tx, eng, w, page, nu, b, e) {
            if nu == "Double door" {
                crate::stencil_business::set_prop(tx, o, "OtherSide", 1.0);
            }
            let _ = plan::dock(tx, eng, owner, o, 50.0 * MM);
            recalc(tx, eng, o);
        }
    }
    // a store room as a Room shape beside the flat
    if at(tx, eng, w, page, "Room", (X1 + 2500.0, Y1 - 1500.0), (3000.0, 3000.0), None).is_some() {
        if let Some(o) = line(tx, eng, w, page, "Door", (X1 + 2385.0, Y1 - 3000.0), (X1 + 1500.0, Y1 - 3000.0)) {
            let _ = plan::dock(tx, eng, owner, o, 200.0 * MM);
            recalc(tx, eng, o);
        }
    }
    let Some(a) = docs.iter().find(|(f, _)| *f == "annotations").map(|(_, d)| d) else { return };
    if electrical {
        let Some(e) = docs.iter().find(|(f, _)| *f == "electrical_install").map(|(_, d)| d) else { return };
        // sockets on the inner faces (paper size: kept by the range of eight)
        for (nu, p, ang) in [
            ("Socket outlet", (X0 + 4000.0, Y0 + 183.0 + 150.0), 0.0),
            ("Double socket outlet", (X0 + 1000.0, Y1 - 183.0 - 150.0), 180.0),
            ("Double socket outlet", (XI + 2500.0, Y1 - 183.0 - 150.0), 180.0),
            ("Socket outlet", (X1 - 183.0 - 150.0, Y0 + 4500.0), 90.0),
            ("Switch", (X0 + 2900.0, Y0 + 183.0 + 150.0), 0.0),
            ("Two-way switch", (XI - 58.0 - 150.0, Y0 + 4800.0), -90.0),
            ("Light outlet", ((X0 + XI) * 0.5, (Y0 + Y1) * 0.5), 0.0),
            ("Light outlet", ((XI + X1) * 0.5, (Y0 + Y1) * 0.5), 0.0),
            ("Distribution board", (X0 + 900.0, Y0 + 183.0 + 150.0), 0.0),
            ("Electricity meter", (X1 + 1500.0, Y1 - 600.0), 0.0),
        ] {
            if let Some(s) = at(tx, eng, e, page, nu, p, (0.0, 0.0), None) {
                if ang != 0.0 {
                    turn(tx, eng, s, ang);
                }
            }
        }
    } else {
        // furniture
        if let Some(f) = docs.iter().find(|(f, _)| *f == "furniture").map(|(_, d)| d) {
            if let Some(s) = at(tx, eng, f, page, "Sofa", (X0 + 2500.0, Y1 - 700.0), (0.0, 0.0), None) {
                turn(tx, eng, s, 180.0);
            }
            at(tx, eng, f, page, "Rectangular dining table", (X0 + 2700.0, Y0 + 2200.0), (0.0, 0.0), None);
            at(tx, eng, f, page, "Palm", (X0 + 650.0, Y1 - 650.0), (0.0, 0.0), None);
        }
        if let Some(o) = docs.iter().find(|(f, _)| *f == "office_furniture").map(|(_, d)| d) {
            at(tx, eng, o, page, "Desk", (XI + 1500.0, Y1 - 650.0), (0.0, 0.0), None);
            if let Some(c) = at(tx, eng, o, page, "Office chair", (XI + 1500.0, Y1 - 1450.0), (0.0, 0.0), None) {
                turn(tx, eng, c, 180.0);
            }
            if let Some(s) = at(tx, eng, o, page, "Rectangular conference table", (XI + 1630.0, Y0 + 1700.0), (0.0, 0.0), None) {
                crate::stencil_business::set_prop(tx, s, "Chairs", 6.0);
                recalc(tx, eng, s);
            }
        }
        // dimensions on the outer faces below and on the left
        let ext = 182.5;
        let y = Y0 - ext;
        if let Some(h) = line(tx, eng, d, page, "Horizontal", (X0 - ext, y), (X1 + ext, y)) {
            crate::stencil_business::set_ctl(tx, h, "Line", None, Some(-1400.0));
            glue_near(tx, eng, h, End::Begin, walls[0], (X0 - ext, y));
            glue_near(tx, eng, h, End::End, walls[0], (X1 + ext, y));
        }
        for (b, e) in [((X0 - ext, y), (XI, y)), ((XI, y), (X1 + ext, y))] {
            if let Some(h) = line(tx, eng, d, page, "Horizontal", b, e) {
                crate::stencil_business::set_ctl(tx, h, "Line", None, Some(-700.0));
                recalc(tx, eng, h);
            }
        }
        if let Some(v) = line(tx, eng, d, page, "Vertical", (X0 - ext, Y0 - ext), (X0 - ext, Y1 + ext)) {
            crate::stencil_business::set_ctl(tx, v, "Line", Some(-1000.0), None);
            glue_near(tx, eng, v, End::Begin, walls[3], (X0 - ext, Y0 - ext));
            glue_near(tx, eng, v, End::End, walls[3], (X0 - ext, Y1 + ext));
        }
        at(tx, eng, a, page, "North arrow 1", (X1 + 5500.0, Y1 - 400.0), (0.0, 0.0), None);
        at(tx, eng, a, page, "Level", (X0 + 4200.0, Y0 + 700.0), (0.0, 0.0), None);
        at(tx, eng, a, page, "Section 1", (X0 + 4500.0, Y1 + 1200.0), (0.0, 0.0), None);
        if let Some(c) = at(tx, eng, a, page, "Callout straight line", (X0 + 2600.0, Y1 + 1600.0), (0.0, 0.0), Some("Fenster 2,01 m")) {
            crate::stencil_business::set_ctl(tx, c, "Association", Some(900.0), Some(-1220.0));
            recalc(tx, eng, c);
        }
        at(tx, eng, a, page, "Scale bar", (X1 + 3500.0, Y0 + 800.0), (0.0, 0.0), None);
    }
    if let Some(t) = docs.iter().find(|(f, _)| *f == "title_blocks").map(|(_, d)| d) {
        at(tx, eng, t, page, "Frame", (0.0, 0.0), (0.0, 0.0), None);
        at(tx, eng, t, page, "Title block small", (21000.0 - 500.0 - 4500.0, 500.0 + 675.0), (0.0, 0.0), None);
    }
    // texts of the rooms
    let st = crate::stencil_business::built("standard").ok();
    if let Some(st) = st {
        put(tx, &st, page, "Text box", ((X0 + XI) * 0.5, (Y0 + Y1) * 0.5), (3000.0, 400.0), Some("Wohnen"), &none);
        put(tx, &st, page, "Text box", ((XI + X1) * 0.5, Y0 + 4600.0), (3000.0, 400.0), Some("Büro"), &none);
    }
}

// the page as PNG at `dpi`
pub(crate) fn render_page(doc: &mut Document, page: PageRef, path: &str, dpi: f64) -> bool {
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

/// diagramiotest --write-jd31-probe DIR
pub fn probe(dir: &str) -> i32 {
    let Some(mut doc) = probe_doc() else { return 1 };
    // the title block's fields read the document's properties
    let mut props = diagram_io::props::read(&doc);
    props.title = String::from("Wohnung Musterstraße 1, Erdgeschoss");
    props.subject = String::from("JD31-001");
    props.creator = String::from("JFDiagrammer");
    diagram_io::props::write(&mut doc, &props);
    {
        let mut tx = doc.transaction("fields");
        let cells = diagram_core::field::document_fields(tx.doc());
        let _ = crate::stencil_software::metrics_engine().recalc_cells(&mut tx, &cells);
        let _ = tx.commit();
    }
    let mut ok = crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd31.vsdx"));
    let pages: Vec<PageRef> = doc.pages().collect();
    for (k, &p) in pages.iter().enumerate() {
        ok &= render_page(&mut doc, p, &format!("{dir}/probeblatt-jd31-{}.png", k + 1), 150.0);
    }
    if ok { 0 } else { 1 }
}

// ---------------------------------------------------------------- the checks (stencils/plans)

/// the categories the stencils carry
fn category_of(folder: &str) -> &'static str {
    match folder {
        "annotations" | "dimensions" | "signs" | "title_blocks" => "extras",
        _ => "maps",
    }
}

/// diagramiotest --check --only stencils/plans
pub fn run(h: &mut crate::H) {
    use diagram_core::instance::StencilTexts;
    let mut docs: Vec<(&'static str, Document)> = Vec::new();
    for folder in FOLDERS {
        for m in [Measure::Metric, Measure::Us] {
            let tag = format!("stencils/plans/{folder}/{}", if m == Measure::Us { "us" } else { "metric" });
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
            let want = category_of(folder);
            h.check(&format!("{tag}/masters"), n > 0 && five && st.category == want && st.names.iter().all(|x| !x.is_empty()), format!("{n} masters, five languages {five}, category {} (want {want})", st.category));
            let (cells, written, bad) = crate::stencil_shapes::engine_state(&doc);
            let bad: Vec<String> = bad.into_iter().filter(|b| !env_dependent(b)).collect();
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
    dock_check(h, &docs);
    join_check(h, &docs);
    values_check(h, &docs);
}

// every master dropped in French on a page of 1:50 and recalculated: no error values
fn drop_all(h: &mut crate::H, docs: &[(&str, Document)]) {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = add_page(&mut doc, true, "1:50", 420.0, 297.0, 50.0) else { return };
    let fr = instance_lang("fr");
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
    let env = bad.iter().filter(|b| env_dependent(b)).count();
    let bad: Vec<String> = bad.into_iter().filter(|b| !env_dependent(b)).collect();
    let kept = kept.saturating_sub(env);
    let want: usize = docs.iter().map(|(_, d)| d.masters().count()).sum();
    h.check("stencils/plans/drop", fail.is_empty() && placed == want && kept == 0 && bad.is_empty(), format!("{placed} instances of {want}, recalc kept {kept}, errors {bad:?}{fail}"));
}

// a value the engine keeps because the test has no clock and no saved file (the title blocks'
// DOCLASTSAVE(); the app and the stencil build tool have them)
pub(crate) fn env_dependent(b: &str) -> bool {
    ["DOCLASTSAVE", "DOCCREATION", "NOW", "DOCLASTEDIT"].iter().any(|f| b.contains(&format!("NotComputed(\"{f}\")")))
}

fn instance_lang(code: &str) -> usize {
    diagram_core::instance::lang_index(code).unwrap_or(0)
}

// a page of A3 at 1:50 with the walls stencil, for the plan checks
fn plan_page() -> Option<(Document, PageRef)> {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let page = add_page(&mut doc, true, "1:50", 420.0, 297.0, 50.0)?;
    Some((doc, page))
}

fn near(a: [f64; 2], b: (f64, f64)) -> bool {
    (a[0] / MM - b.0).abs() < 0.5 && (a[1] / MM - b.1).abs() < 0.5
}

fn num_of(doc: &Document, s: ShapeRef, cell: &str) -> f64 {
    doc.sym(cell).and_then(|c| doc.resolve(SheetRef::Shape(s), &diagram_core::CellAddr::single(c)).num()).unwrap_or(f64::NAN)
}

pub(crate) fn formula_of(doc: &Document, s: ShapeRef, cell: &str) -> String {
    let Some(c) = doc.sym(cell) else { return String::new() };
    match doc.resolve(SheetRef::Shape(s), &diagram_core::CellAddr::single(c)).cell.map(|c| c.formula) {
        Some(diagram_core::Formula::Expr(f)) => String::from(doc.str(f)),
        _ => String::new(),
    }
}

// a door dropped beside a wall's axis goes into the wall (both ends glued to points on the axis,
// its width kept, Height from the wall); the door follows when the wall moves and when it gets
// thicker; when the wall is deleted the door keeps its thickness as a constant
fn dock_check(h: &mut crate::H, docs: &[(&str, Document)]) {
    let Some(w) = find(docs, "walls") else { return };
    let Some((mut doc, page)) = plan_page() else { return };
    let owner = Owner::Page(page);
    let mut eng = Engine::new();
    let mut tx = doc.transaction("dock");
    let (Some(wall), Some(door)) = (line(&mut tx, &mut eng, w, page, "Wall", (2000.0, 3000.0), (6000.0, 3000.0)), line(&mut tx, &mut eng, w, page, "Door", (3000.0, 3080.0), (3885.0, 3080.0))) else {
        h.check("stencils/plans/dock", false, String::from("wall or door does not drop"));
        return;
    };
    let fit = plan::dock(&mut tx, &mut eng, owner, door, 100.0 * MM).ok().flatten();
    let g = glue::glued(tx.doc(), door);
    let ends = glue::ends(tx.doc(), door);
    let ok = fit.is_some_and(|f| f.wall == wall)
        && matches!(g, [Target::Point { shape: a, .. }, Target::Point { shape: b, .. }] if a == wall && b == wall)
        && ends.is_some_and(|(b, e)| near(b, (3000.0, 3000.0)) && near(e, (3885.0, 3000.0)))
        && formula_of(tx.doc(), door, "Height").contains("User.JFD_WallThickness")
        && (num_of(tx.doc(), door, "Height") / MM - 240.0).abs() < 0.01;
    h.check("stencils/plans/dock/into", ok, format!("fit {fit:?}, glue {g:?}, ends {ends:?}, Height {} = {}", formula_of(tx.doc(), door, "Height"), num_of(tx.doc(), door, "Height") / MM));
    // the wall moves up 1 m and gets 365 mm thick: the door goes along
    let _ = diagram_core::ops::move_shapes(&mut tx, &mut eng, &[wall], [0.0, 1000.0 * MM]);
    let deps = glue::dependents(tx.doc(), owner, &[wall]);
    let _ = glue::update(&mut tx, &mut eng, &deps);
    crate::stencil_business::set_prop(&mut tx, wall, "Thickness", 365.0 * MM);
    recalc(&mut tx, &mut eng, wall);
    let _ = eng.recalc(&mut tx, &[SheetRef::Shape(door)]);
    let ends = glue::ends(tx.doc(), door);
    let hh = num_of(tx.doc(), door, "Height") / MM;
    h.check("stencils/plans/dock/follows", ends.is_some_and(|(b, e)| near(b, (3000.0, 4000.0)) && near(e, (3885.0, 4000.0))) && (hh - 365.0).abs() < 0.01, format!("ends {ends:?}, Height {hh}"));
    // the door dragged off the wall lets go of it; the wall keeps no points nothing uses
    let points_before = glue::connection_points(tx.doc(), wall).len();
    let loose = plan::loosen(&mut tx, &mut eng, &[door]);
    let moved = diagram_core::ops::move_shapes(&mut tx, &mut eng, &[door], [0.0, 3000.0 * MM]);
    let at = glue::ends(tx.doc(), door);
    let docked = plan::dock(&mut tx, &mut eng, owner, door, 100.0 * MM);
    let f = formula_of(tx.doc(), door, "Height");
    let points_after = glue::connection_points(tx.doc(), wall).len();
    h.check("stencils/plans/dock/off", f.is_empty() && points_after + 2 == points_before && points_after == 6, format!("Height formula {f:?}, points {points_before} -> {points_after}, loosen {loose:?}, move {moved:?}, ends {at:?}, dock {docked:?}"));
    // in again, then the wall deleted: the door's Height becomes a constant
    let _ = plan::loosen(&mut tx, &mut eng, &[door]);
    let _ = diagram_core::ops::move_shapes(&mut tx, &mut eng, &[door], [0.0, -3000.0 * MM]);
    let _ = plan::dock(&mut tx, &mut eng, owner, door, 100.0 * MM);
    let _ = glue::detach(&mut tx, &mut eng, owner, &[wall]);
    let _ = tx.delete_shapes(&[wall]);
    let f = formula_of(tx.doc(), door, "Height");
    let hh = num_of(tx.doc(), door, "Height") / MM;
    h.check("stencils/plans/dock/delete", f.is_empty() && (hh - 365.0).abs() < 0.01 && glue::glued(tx.doc(), door) == [Target::None, Target::None], format!("Height {f:?} = {hh}"));
    let _ = tx.commit();
}

// a wall whose begin lies on another wall's axis is glued there (T joint) and follows it; a wall
// whose begin lies on another's end point is glued to that point (corner); no glue in a circle
fn join_check(h: &mut crate::H, docs: &[(&str, Document)]) {
    let Some(w) = find(docs, "walls") else { return };
    let Some((mut doc, page)) = plan_page() else { return };
    let owner = Owner::Page(page);
    let mut eng = Engine::new();
    let mut tx = doc.transaction("join");
    let a = line(&mut tx, &mut eng, w, page, "Wall", (2000.0, 3000.0), (6000.0, 3000.0));
    let t = line(&mut tx, &mut eng, w, page, "Wall", (3500.0, 3050.0), (3500.0, 6000.0));
    let c = line(&mut tx, &mut eng, w, page, "Wall", (6000.0, 3000.0), (6000.0, 6000.0));
    let (Some(a), Some(t), Some(c)) = (a, t, c) else {
        h.check("stencils/plans/join", false, String::from("walls do not drop"));
        return;
    };
    let nt = plan::join(&mut tx, &mut eng, owner, t, 100.0 * MM).unwrap_or(0);
    let nc = plan::join(&mut tx, &mut eng, owner, c, 100.0 * MM).unwrap_or(0);
    let na = plan::join(&mut tx, &mut eng, owner, a, 100.0 * MM).unwrap_or(0);
    let gt = glue::glued(tx.doc(), t);
    let gc = glue::glued(tx.doc(), c);
    let ok = nt == 1 && nc == 1 && na == 0 && matches!(gt[0], Target::Point { shape, .. } if shape == a) && gc[0] == Target::Point { shape: a, row: 1 } && glue::ends(tx.doc(), t).is_some_and(|(b, _)| near(b, (3500.0, 3000.0)));
    h.check("stencils/plans/join/glue", ok, format!("joined {nt} {nc} {na}, T {gt:?}, corner {gc:?}"));
    let _ = diagram_core::ops::move_shapes(&mut tx, &mut eng, &[a], [0.0, -500.0 * MM]);
    let deps = glue::dependents(tx.doc(), owner, &[a]);
    let _ = glue::update(&mut tx, &mut eng, &deps);
    let tb = glue::ends(tx.doc(), t).map(|(b, _)| b);
    let cb = glue::ends(tx.doc(), c).map(|(b, _)| b);
    h.check("stencils/plans/join/follows", tb.is_some_and(|b| near(b, (3500.0, 2500.0))) && cb.is_some_and(|b| near(b, (6000.0, 2500.0))), format!("T begin {tb:?}, corner begin {cb:?}"));
    let _ = tx.commit();
}

// the values the shapes show: a horizontal dimension over 3.65 m in mm and in m with two
// decimals, a room's floor area, the drawing scale, a title block's title from the properties
fn values_check(h: &mut crate::H, docs: &[(&str, Document)]) {
    let (Some(w), Some(d), Some(a), Some(tb)) = (find(docs, "walls"), find(docs, "dimensions"), find(docs, "annotations"), find(docs, "title_blocks")) else { return };
    let Some((mut doc, page)) = plan_page() else { return };
    let mut props = diagram_io::props::read(&doc);
    props.title = String::from("Grundriss EG");
    diagram_io::props::write(&mut doc, &props);
    let mut eng = Engine::new();
    let mut tx = doc.transaction("values");
    let shown = |tx: &Transaction, s: ShapeRef| -> String { diagram_core::field::plain(tx.doc(), s) };
    if let Some(dim) = line(&mut tx, &mut eng, d, page, "Horizontal", (1000.0, 1000.0), (4650.0, 1000.0)) {
        let mm = shown(&tx, dim);
        let a = diagram_core::CellAddr::row(diagram_core::SecKey::one(tx.intern("Property")), diagram_core::RowKey::Named(tx.intern("Unit")), tx.intern("Value"));
        let m = tx.intern("m");
        let _ = tx.set_constant(SheetRef::Shape(dim), &a, diagram_core::Value::Text(m), Some(Unit::Str));
        let p = diagram_core::CellAddr::row(diagram_core::SecKey::one(tx.intern("Property")), diagram_core::RowKey::Named(tx.intern("Precision")), tx.intern("Value"));
        let two = tx.intern("2");
        let _ = tx.set_constant(SheetRef::Shape(dim), &p, diagram_core::Value::Text(two), Some(Unit::Str));
        crate::stencil_business::set_prop(&mut tx, dim, "ShowUnit", 1.0);
        recalc(&mut tx, &mut eng, dim);
        let m = shown(&tx, dim);
        h.check("stencils/plans/values/dimension", mm == "3650" && m == "3.65\u{a0}m", format!("mm {mm:?}, m {m:?}"));
    }
    if let Some(room) = at(&mut tx, &mut eng, w, page, "Room", (8000.0, 8000.0), (4000.0, 3000.0), None) {
        let t = shown(&tx, room);
        h.check("stencils/plans/values/room", t.ends_with("10.38 m²"), format!("{t:?}"));
    }
    if let Some(s) = at(&mut tx, &mut eng, a, page, "Drawing scale", (8000.0, 2000.0), (0.0, 0.0), None) {
        let t = shown(&tx, s);
        h.check("stencils/plans/values/scale", t == "Maßstab 1:50", format!("{t:?}"));
    }
    if let Some(s) = at(&mut tx, &mut eng, tb, page, "Title block small", (14000.0, 2000.0), (0.0, 0.0), None) {
        let cells = diagram_core::field::document_fields(tx.doc());
        let _ = eng.recalc_cells(&mut tx, &cells);
        let texts: Vec<String> = tx.doc().shape(s).map(|x| x.children().collect::<Vec<_>>()).unwrap_or_default().into_iter().map(|c| shown(&tx, c)).collect();
        let ok = texts.iter().any(|t| t == "Titel\nGrundriss EG") && texts.iter().any(|t| t == "Maßstab\n1:50") && texts.iter().any(|t| t == "Blatt\n1/1");
        h.check("stencils/plans/values/title_block", ok, format!("{texts:?}"));
    }
    let _ = tx.commit();
}

// ---------------------------------------------------------------- the Visio counter-check

// every page's shapes and their texts as JFDiagrammer shows them (the field texts with the
// engine's decimal point): page \t NameU \t text, LFs as |
pub(crate) fn expected(doc: &Document) -> String {
    let mut s = String::new();
    for p in doc.pages() {
        let pname = doc.page(p).and_then(|x| x.header.name_u.or(x.header.name)).map(|n| String::from(doc.str(n))).unwrap_or_default();
        for sh in doc.all_shapes(Owner::Page(p)) {
            let nu = doc.shape(sh).map(|x| x.name_u()).unwrap_or_default();
            let t = diagram_core::field::plain(doc, sh).replace('\n', "|");
            if !t.trim().is_empty() {
                s.push_str(&format!("{pname}\t{nu}\t{t}\n"));
            }
        }
    }
    s
}

// every master of the eight stencils, a page per stencil at 1:50 (A3 on paper): the shapes in
// rows by the size each instance really has (paper-size masters keep their size on paper)
pub(crate) fn all_shapes_doc(docs: &[(&'static str, Document)]) -> Option<(Document, bool)> {
    let mut ok = true;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let mut eng = Engine::new();
    for (k, (folder, src)) in docs.iter().enumerate() {
        let title = String::from(diagram_core::instance::StencilTexts::of(src).name(0));
        let page = add_page(&mut doc, k == 0, &title, 420.0, 297.0, 50.0)?;
        let mut tx = doc.transaction("Alle Shapes");
        let _ = tx.rename_page(page, &title, folder);
        let (mut x, mut y, mut row_h) = (500.0, 14350.0, 0.0f64);
        for m in src.masters() {
            let Ok(local) = diagram_core::instance::import_master(&mut tx, src, m) else {
                ok = false;
                continue;
            };
            let Ok(s) = diagram_core::instance::place(&mut tx, page, local, 0.0, 0.0, 0) else {
                ok = false;
                continue;
            };
            recalc(&mut tx, &mut eng, s);
            let bb = diagram_core::structure::shape_box(tx.doc(), s);
            let (w, h) = ((bb[2] - bb[0]) / MM, (bb[3] - bb[1]) / MM);
            if x + w > 20500.0 && x > 500.0 {
                x = 500.0;
                y -= row_h + 900.0;
                row_h = 0.0;
            }
            let d = [(x - bb[0] / MM) * MM, (y - h - bb[1] / MM) * MM];
            let _ = diagram_core::ops::move_shapes(&mut tx, &mut eng, &[s], d);
            recalc(&mut tx, &mut eng, s);
            x += w + 700.0;
            row_h = row_h.max(h);
        }
        let _ = tx.commit();
    }
    Some((doc, ok))
}

/// diagramiotest --write-jd31-gegenprobe DIR: the files for the Visio counter-check of JD31 --
// (SH-146, the open point "Bemaßung der Rack-Schablone") the rack stencil's two dimensions, built in
// JD15 and not seen by Visio before: an empty rack on A4 landscape at 1:20 with its width measured
// above it and its height to its left (texts "560 mm" and the rack's height)
fn rack_dimension_doc() -> Option<Document> {
    let rk = stencil::build(&files_of("stencils", "rack_equipment"), Measure::Metric).ok()?.doc;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let page = add_page(&mut doc, true, "Rack 1:20", 297.0, 210.0, 20.0)?;
    let mut eng = Engine::new();
    let mut tx = doc.transaction("Rack");
    let rack = at(&mut tx, &mut eng, &rk, page, "Rack", (2600.0, 2000.0), (0.0, 0.0), None)?;
    let v = |c: &str| num_of(tx.doc(), rack, c) / MM;
    let (x0, y0) = (v("PinX") - v("LocPinX"), v("PinY") - v("LocPinY"));
    let (x1, y1) = (x0 + v("Width"), y0 + v("Height"));
    line(&mut tx, &mut eng, &rk, page, "Dimension - horizontal", (x0, y1), (x1, y1))?;
    // at the left edge: its dimension line lies 6 mm (paper) to the left of its ends
    line(&mut tx, &mut eng, &rk, page, "Dimension - vertical", (x0, y0), (x0, y1))?;
    let _ = tx.commit();
    Some(doc)
}

/// schablonen/: the eight stencils and callouts (SH-272: Benutzerdefinierte Beschriftung 1-3), metric
/// and US; vorlagen/: floor_plan, home_plan, office_plan, electrical_plan (both measures, blank and
/// with their starters) and a drawing made in German from each starter; JD31-Probeblatt.vsdx;
/// JD31-Rack-Bemassung.vsdx (SH-146); JD31-Alle-Shapes.vsdx (a page per stencil); each with
/// <name>-erwartet.tsv (the texts JFDiagrammer shows); plan_page.vsdx (an empty A3 page at 1:50, the
/// app's tests); a PNG of every page
pub fn gegenprobe(dir: &str) -> i32 {
    let mut ok = true;
    let _ = plat::fs::mkdir_private(&format!("{dir}/schablonen"));
    let _ = plat::fs::mkdir_private(&format!("{dir}/vorlagen"));
    for folder in FOLDERS.iter().chain(&["callouts"]) {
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
        ok &= plat::write_file(&format!("{dir}/{name}-erwartet.tsv"), expected(doc).as_bytes());
        let pages: Vec<PageRef> = doc.pages().collect();
        for (k, &p) in pages.iter().enumerate() {
            ok &= render_page(doc, p, &format!("{dir}/{name}-{}.png", k + 1), 110.0);
        }
        ok
    };
    for m in [Measure::Metric, Measure::Us] {
        let Ok(st) = crate::templates::stencils(m) else {
            out("error: the stencils do not build\n");
            return 1;
        };
        for (folder, r) in crate::templates::build_all(m, &st) {
            if !matches!(folder, "floor_plan" | "home_plan" | "office_plan" | "electrical_plan") {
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
                ok &= save_all(&mut doc, &format!("JD31-{folder}-{starter}"));
            }
        }
    }
    match probe_doc() {
        Some(mut doc) => ok &= save_all(&mut doc, "JD31-Probeblatt"),
        None => ok = false,
    }
    match rack_dimension_doc() {
        Some(mut doc) => ok &= save_all(&mut doc, "JD31-Rack-Bemassung"),
        None => ok = false,
    }
    let docs = all_built();
    match all_shapes_doc(&docs) {
        Some((mut doc, good)) => {
            ok &= good;
            ok &= save_all(&mut doc, "JD31-Alle-Shapes");
        }
        None => ok = false,
    }
    let mut empty = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    if add_page(&mut empty, true, "Seite-1", 420.0, 297.0, 50.0).is_some() {
        ok &= crate::stencil_business::save(&empty, &format!("{dir}/plan_page.vsdx"));
    }
    if ok { 0 } else { 1 }
}
