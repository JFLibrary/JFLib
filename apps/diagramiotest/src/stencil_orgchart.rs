// stencil_orgchart -- (JD28) the organization chart stencil of apps/JFDiagrammer/stencils/orgchart
// (SH-049 cards with the helper shapes of SH-045); own sources only
//
//   diagramiotest --write-jd28-probe DIR   probeblatt-jd28.png (and .vsdx): every card in both
//                       card styles, with and without the photo slot, and a small organization
//                       chart (an executive with an assistant, managers, positions, a vacancy, a
//                       consultant on a dotted line); -kontur.png and -kontrast.png the sheet in
//                       the two other designs

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::design::apply::{self as design_apply, Scope};
use diagram_core::design::catalog;
use diagram_core::formula::Engine;
use diagram_core::glue::{self, End, Target};
use diagram_core::render::Options;
use diagram_core::{ops, CellAddr, Document, Owner, PageRef, RowKey, SecKey, ShapeRef, SheetRef, Transaction, Unit, Value};
use diagram_io::stencil;
use diagram_io::vsdx::Measure;
use diagram_view::export::raster;
use diagram_view::PageView;

use crate::stencil_structs::{none, put, sheet_doc};
use crate::templates::files_of;
use crate::out;

const MM: f64 = 1.0 / 25.4;

/// stencil `folder` built (metric)
pub(crate) fn built(folder: &'static str) -> Result<Document, String> {
    stencil::build(&files_of("stencils", folder), Measure::Metric).map(|b| b.doc).map_err(|e| format!("stencils/{folder}/{e}"))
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

// a Prop value (text) of an instance
fn set_prop(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, row: &str, v: &str) {
    let a = CellAddr::row(SecKey::one(tx.intern("Property")), RowKey::Named(tx.intern(row)), tx.intern("Value"));
    let t = tx.intern(v);
    let _ = tx.set_constant(SheetRef::Shape(s), &a, Value::Text(t), Some(Unit::Str));
    let _ = eng.recalc_cells(tx, &[(SheetRef::Shape(s), a)]);
}

// a User cell (number) of an instance
fn set_user(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, name: &str, v: f64) {
    let a = CellAddr::row(SecKey::one(tx.intern("User")), RowKey::Named(tx.intern(name)), tx.intern("Value"));
    let _ = tx.set_constant(SheetRef::Shape(s), &a, Value::Num(v), None);
    let _ = eng.recalc_cells(tx, &[(SheetRef::Shape(s), a)]);
}

// a card of master `nu` at (x, y) mm (its centre), card style `style`, the person `name` and `title`
#[allow(clippy::too_many_arguments)]
fn card(tx: &mut Transaction, eng: &mut Engine, oc: &Document, page: PageRef, nu: &str, at: (f64, f64), style: f64, person: Option<(&str, &str)>, photo: bool) -> Option<ShapeRef> {
    let s = put(tx, oc, page, nu, at, (0.0, 0.0), None, &none)?;
    recalc_shape(tx, eng, s);
    if style != 1.0 {
        set_user(tx, eng, s, "JFD_OrgStyle", style);
    }
    if photo {
        set_user(tx, eng, s, "JFD_ShowPhoto", 1.0);
    }
    if let Some((n, t)) = person {
        set_prop(tx, eng, s, "Name", n);
        set_prop(tx, eng, s, "Title", t);
    }
    recalc_shape(tx, eng, s);
    Some(s)
}

// a line of master `nu` from superior `a` to subordinate `b`, glued to the points `pa` and `pb`
// (Connection rows; None: the whole shape), routing style `route` (ShapeRouteStyle)
#[allow(clippy::too_many_arguments)]
fn report(tx: &mut Transaction, eng: &mut Engine, oc: &Document, page: PageRef, nu: &str, a: ShapeRef, pa: Option<u32>, b: ShapeRef, pb: Option<u32>, route: f64) -> Option<ShapeRef> {
    let (ca, cb) = (ops::frame(tx.doc(), a).centre(), ops::frame(tx.doc(), b).centre());
    let c = put(tx, oc, page, nu, ((ca[0] + cb[0]) * 0.5 / MM, (ca[1] + cb[1]) * 0.5 / MM), (0.0, 0.0), None, &none)?;
    recalc_shape(tx, eng, c);
    let a_ = tx.intern("ShapeRouteStyle");
    let _ = tx.set_constant(SheetRef::Shape(c), &CellAddr::single(a_), Value::Num(route), None);
    let ta = pa.map_or(Target::Shape(a), |row| Target::Point { shape: a, row });
    let tb = pb.map_or(Target::Shape(b), |row| Target::Point { shape: b, row });
    glue::glue(tx, eng, c, End::Begin, ca, ta).ok()?;
    glue::glue(tx, eng, c, End::End, cb, tb).ok()?;
    glue::update(tx, eng, &[c]).ok()?;
    Some(c)
}

// the probe sheet's page (mm)
const PW: f64 = 420.0;
const PH: f64 = 297.0;

const KINDS: [(&str, &str); 7] = [
    ("Executive", "Führung"),
    ("Manager", "Leitung"),
    ("Position", "Position"),
    ("Assistant", "Assistenz"),
    ("Consultant", "Beratung"),
    ("Vacancy", "Freie Stelle"),
    ("Staff", "Mitarbeitende"),
];

fn probe_doc() -> Option<(Document, PageRef)> {
    let oc = match built("orgchart") {
        Ok(d) => d,
        Err(e) => {
            out(&format!("error: {e}\n"));
            return None;
        }
    };
    let st = crate::stencil_business::built("standard").ok()?;
    let (mut doc, page) = sheet_doc(PW, PH)?;
    let mut tx = doc.transaction("probe");
    let mut eng = crate::stencil_software::metrics_engine();
    let eng = &mut eng;
    let label = |tx: &mut Transaction, x: f64, y: f64, w: f64, t: &str| {
        put(tx, &st, page, "Text box", (x, y), (w, 6.0), Some(t), &crate::stencil_business::centred);
    };
    let title = |tx: &mut Transaction, x: f64, y: f64, t: &str| {
        put(tx, &st, page, "Text box", (x + 120.0, y), (240.0, 6.0), Some(t), &none);
    };
    put(&mut tx, &st, page, "Text box", (210.0, PH - 6.0), (400.0, 8.0), Some("JD28 Probeblatt: Organigramm im NetLab-Stil (Design NetLab) – Karten, zwei Kartenformen, Foto-Platz, kleines Beispiel"), &none);

    // ---- the cards: form 1 (edge on the left) and form 2 (band at the top)
    for (row, (style, what)) in [(1.0, "Form 1: Leiste links"), (2.0, "Form 2: Band oben")].iter().enumerate() {
        let y = PH - 22.0 - row as f64 * 50.0;
        title(&mut tx, 10.0, y, &format!("Karten, {what} (Name fett aus Shape-Daten „Name“, darunter „Titel“)"));
        for (k, (nu, de)) in KINDS.iter().enumerate() {
            let x = 35.0 + k as f64 * 57.0;
            let cy = if *nu == "Staff" { y - 22.0 } else { y - 17.0 };
            card(&mut tx, eng, &oc, page, nu, (x, cy), *style, None, false);
            label(&mut tx, x, if *nu == "Staff" { y - 42.0 } else { y - 32.0 }, 54.0, de);
        }
    }
    // ---- the photo slot
    let y = PH - 126.0;
    title(&mut tx, 10.0, y, "Mit Foto-Platz (Organigramm › Bild einfügen setzt das Bild hinein)");
    card(&mut tx, eng, &oc, page, "Executive", (35.0, y - 17.0), 1.0, Some(("Dr. Anna Berger", "Geschäftsführerin")), true);
    card(&mut tx, eng, &oc, page, "Manager", (92.0, y - 17.0), 2.0, Some(("Jonas Weber", "Leitung Vertrieb")), true);
    card(&mut tx, eng, &oc, page, "Position", (149.0, y - 17.0), 1.0, Some(("Lea Schmidt", "Vertrieb Innendienst")), false);
    card(&mut tx, eng, &oc, page, "Position", (206.0, y - 17.0), 2.0, Some(("Mehmet Yilmaz", "Vertrieb Außendienst")), false);

    // ---- a small organization chart (laid out by hand here; the layout of JD28 does it later)
    let y0 = PH - 160.0;
    title(&mut tx, 10.0, y0, "Beispiel: Führung mit Assistenz, drei Leitungen, Positionen waagerecht und senkrecht, freie Stelle, fachliche Berichtslinie (gepunktet)");
    let cx = 185.0;
    let ex = card(&mut tx, eng, &oc, page, "Executive", (cx, y0 - 16.0), 1.0, Some(("Dr. Anna Berger", "Geschäftsführerin")), false)?;
    let asst = card(&mut tx, eng, &oc, page, "Assistant", (cx + 60.0, y0 - 40.0), 1.0, Some(("Paul Krüger", "Assistenz der Geschäftsführung")), false)?;
    let m1 = card(&mut tx, eng, &oc, page, "Manager", (cx - 110.0, y0 - 66.0), 1.0, Some(("Jonas Weber", "Leitung Vertrieb")), false)?;
    let m2 = card(&mut tx, eng, &oc, page, "Manager", (cx, y0 - 66.0), 1.0, Some(("Sara Novak", "Leitung Entwicklung")), false)?;
    let m3 = card(&mut tx, eng, &oc, page, "Manager", (cx + 110.0, y0 - 66.0), 1.0, Some(("Tom Fischer", "Leitung Verwaltung")), false)?;
    let mut lines: Vec<(ShapeRef, Option<u32>, ShapeRef, Option<u32>, &str, f64)> = Vec::new();
    lines.push((ex, Some(0), asst, Some(3), "Reporting line", 1.0));
    for m in [m1, m2, m3] {
        lines.push((ex, None, m, None, "Reporting line", 3.0));
    }
    // m1: two positions side by side under it
    let p11 = card(&mut tx, eng, &oc, page, "Position", (cx - 138.0, y0 - 96.0), 1.0, Some(("Lea Schmidt", "Innendienst")), false)?;
    let p12 = card(&mut tx, eng, &oc, page, "Position", (cx - 82.0, y0 - 96.0), 1.0, Some(("Mehmet Yilmaz", "Außendienst")), false)?;
    lines.push((m1, None, p11, None, "Reporting line", 3.0));
    lines.push((m1, None, p12, None, "Reporting line", 3.0));
    // m2: positions stacked below it, the line along their left side
    let ys = [y0 - 94.0, y0 - 118.0];
    let p21 = card(&mut tx, eng, &oc, page, "Position", (cx + 30.0, ys[0]), 1.0, Some(("Nina Hoffmann", "Softwareentwicklung")), false)?;
    let p22 = card(&mut tx, eng, &oc, page, "Vacancy", (cx + 30.0, ys[1]), 1.0, None, false)?;
    for p in [p21, p22] {
        lines.push((m2, Some(0), p, Some(3), "Reporting line", 1.0));
    }
    // m3: a staff card and a consultant on a dotted line
    let s3 = card(&mut tx, eng, &oc, page, "Staff", (cx + 110.0, y0 - 101.0), 1.0, None, false)?;
    lines.push((m3, None, s3, None, "Reporting line", 3.0));
    let cons = card(&mut tx, eng, &oc, page, "Consultant", (cx + 200.0, y0 - 16.0), 1.0, Some(("Clara Meier", "Datenschutzberatung")), false)?;
    lines.push((ex, Some(1), cons, Some(3), "Dotted-line report", 1.0));
    for (a, pa, b, pb, nu, route) in lines {
        report(&mut tx, eng, &oc, page, nu, a, pa, b, pb, route);
    }
    // every shape recalculated once: a 1-D shape keeps its PinX, Width ... in the file (Visio
    // does not recalculate on opening)
    let tops: Vec<ShapeRef> = tx.doc().top_shapes(Owner::Page(page)).collect();
    for s in tops {
        recalc_shape(&mut tx, eng, s);
    }
    let _ = tx.commit();
    Some((doc, page))
}

// the page as PNG at `dpi`, computed with the fonts' metrics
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

/// diagramiotest --write-jd28-probe DIR
pub fn previews(dir: &str) -> i32 {
    let Some((mut doc, page)) = probe_doc() else { return 1 };
    let mut ok = crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd28.vsdx"));
    ok &= render_page(&mut doc, page, &format!("{dir}/probeblatt-jd28.png"), 150.0);
    for (id, file) in [(catalog::CONTOUR, "probeblatt-jd28-kontur.png"), (catalog::CONTRAST, "probeblatt-jd28-kontrast.png")] {
        let Some(d) = catalog::all().into_iter().find(|d| d.id == id) else { continue };
        let mut other = doc.clone();
        let mut tx = other.transaction("design");
        let mut eng = crate::stencil_software::metrics_engine();
        if design_apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), Scope::All, 0).is_ok() {
            let _ = tx.commit();
            ok &= render_page(&mut other, page, &format!("{dir}/{file}"), 110.0);
        }
    }
    if ok { 0 } else { 1 }
}
