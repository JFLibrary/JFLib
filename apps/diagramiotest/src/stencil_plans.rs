// stencil_plans -- (JD31) the plan stencils of apps/JFDiagrammer/stencils: walls, doors and windows
// (SH-213), office furniture (SH-171), furniture (SH-192), annotations (SH-267), dimensioning (SH-268),
// symbols (SH-274), title blocks (SH-276) and the electrical house installation (SH-E03); own sources only
//
//   diagramiotest --write-jd31-overview DIR   <folder>-alle.png and -alle-kontrast.png of the eight
//   diagramiotest --write-jd31-probe DIR      probeblatt-jd31.vsdx and a PNG per page: the shapes, a
//                       small floor plan at 1:50 with walls, doors, windows, furniture, dimensions and a
//                       title block, the same plan's electrical installation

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
    for f in FOLDERS {
        ok &= crate::stencil_overview::write(dir, f);
    }
    if ok { 0 } else { 1 }
}

// ---------------------------------------------------------------- the probe sheet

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

fn recalc(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef) {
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
fn line(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, b: (f64, f64), e: (f64, f64)) -> Option<ShapeRef> {
    let s = crate::stencil_business::put_1d(tx, src, page, nu, b, e)?;
    recalc(tx, eng, s);
    Some(s)
}

// an instance of `nu` with its pin at (x, y) drawing mm, the size w x h drawing mm (0: the master's)
fn at(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, p: (f64, f64), size: (f64, f64), text: Option<&str>) -> Option<ShapeRef> {
    let s = put(tx, src, page, nu, p, size, text, &none)?;
    recalc(tx, eng, s);
    Some(s)
}

fn turn(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, deg: f64) {
    set_single(tx, SheetRef::Shape(s), "Angle", deg * core::f64::consts::PI / 180.0, Some(Unit::Degrees));
    recalc(tx, eng, s);
}

// glue end `end` of `s` to the connection point of `t` nearest to page point p (drawing mm)
fn glue_near(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, end: End, t: ShapeRef, p: (f64, f64)) -> bool {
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

fn label(tx: &mut Transaction, st: &Document, page: PageRef, p: (f64, f64), w: f64, t: &str) {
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
        if let Some(a) = line(&mut tx, eng, d, p1, "Angle", (385.0, y - 12.0), (410.0, y - 12.0)) {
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
const Y0: f64 = 3000.0;
const X1: f64 = 11500.0;
const Y1: f64 = 9500.0;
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
        at(tx, eng, a, page, "North arrow 1", (X1 + 5500.0, Y1), (0.0, 0.0), None);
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
