// stencil_orgchart -- (JD28) the organization chart stencil of apps/JFDiagrammer/stencils/orgchart
// (SH-049 cards with the helper shapes of SH-045) and the template VL-30 (templates/orgchart); own
// sources only
//
//   stencils/orgchart/<measure>   both measures build; write -> read is the same; names,
//                       QuickInfos and keywords in five languages, the category, the order of the
//                       masters, the six quick shapes; the engine keeps nothing (on the build
//                       clock: Titel/Datum's NOW())
//   stencils/orgchart/drop   every master dropped in French and recalculated: no error values
//   stencils/orgchart/text   a card shows its data ("Name\nGeschäftsführung", in French
//                       "Nom\nDirection générale"), new data at once; Titel/Datum the drawing's date
//   stencils/orgchart/style   JFD_OrgStyle 2: the edge a band at the top, the text block lower;
//                       JFD_ShowPhoto: the photo slot drawn, the text block right of it
//   stencils/orgchart/design/<design>   the edge part's fill is its variant colour (Kontrast too),
//                       the card's body another colour
//   stencils/orgchart/helpers   the team frame takes a card as its member; the markers carry
//                       JFD_OrgExpand and are no cards
//   stencils/orgchart/data   orgchart::data::build from a small table into a drawing with the
//                       stencil's masters: kinds, superiors, no two cards overlap, every reporting
//                       line glued to both cards; written and read back, the same tree
//   stencils/orgchart/template   templates/orgchart in both measures: the register, the page's
//                       routing style, the starter one tree as orgchart::relayout puts it
//                       (nothing left to move), no overlaps, the consultant on a dotted line; a
//                       new drawing in English with English titles
//
//   diagramiotest --write-jd28-probe DIR   probeblatt-jd28.png (and .vsdx): every card in both
//                       card styles, with and without the photo slot, the helper shapes, and a
//                       small organization chart (an executive with an assistant, managers,
//                       positions, a vacancy, a consultant on a dotted line); -kontur.png and
//                       -kontrast.png the sheet in the two other designs; orgchart-alle.png and
//                       -alle-kontrast.png every master (stencil_overview.rs)
//   diagramiotest --write-jd28-gegenprobe DIR   the files of the Visio counter-check (gegenprobe())

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::design::apply::{self as design_apply, Scope};
use diagram_core::design::catalog;
use diagram_core::formula::Engine;
use diagram_core::glue::{self, End, Target};
use diagram_core::instance::{self, MasterTexts};
use diagram_core::orgchart::{self, data, Kind};
use diagram_core::render::{ItemKind, Options};
use diagram_core::{field, ops, structure, CellAddr, Document, Owner, PageRef, RowKey, SecKey, ShapeRef, SheetRef, Transaction, Unit, Value};
use diagram_io::stencil;
use diagram_io::vsdx::{self, Limits, Measure, WriteOptions};
use diagram_view::export::raster;
use diagram_view::PageView;

use crate::stencil_structs::{none, put, sheet_doc};
use crate::templates::files_of;
use crate::{out, H};

const MM: f64 = 1.0 / 25.4;

/// the masters of the stencil in its order (NameU)
const MASTERS: [&str; 15] = [
    "Executive",
    "Manager",
    "Position",
    "Assistant",
    "Consultant",
    "Vacancy",
    "Staff",
    "Reporting line",
    "Dotted-line report",
    "Additional direct report",
    "Team frame",
    "Three positions",
    "Multiple shapes",
    "Title/Date",
    "Title",
];

// the clock of the drawings here (Titel/Datum shows its date): 24 December 2026, 10:00
pub(crate) fn clock() -> f64 {
    field::ole_days(2026, 12, 24, 10, 0, 0)
}

/// stencil `folder` built (metric)
pub(crate) fn built(folder: &'static str) -> Result<Document, String> {
    stencil::build(&files_of("stencils", folder), Measure::Metric).map(|b| b.doc).map_err(|e| format!("stencils/{folder}/{e}"))
}

// a shape and its subshapes
pub(crate) fn tree(doc: &Document, s: ShapeRef) -> Vec<ShapeRef> {
    let mut out = Vec::new();
    let mut stack = alloc::vec![s];
    while let Some(c) = stack.pop() {
        out.push(c);
        if let Some(sh) = doc.shape(c) {
            stack.extend(sh.children());
        }
    }
    out
}

pub(crate) fn recalc_shape(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef) {
    let sheets: Vec<SheetRef> = tree(tx.doc(), s).into_iter().map(SheetRef::Shape).collect();
    let _ = eng.recalc(tx, &sheets);
}

// a Prop value (text) of an instance
pub(crate) fn set_prop(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, row: &str, v: &str) {
    let a = CellAddr::row(SecKey::one(tx.intern("Property")), RowKey::Named(tx.intern(row)), tx.intern("Value"));
    let t = tx.intern(v);
    let _ = tx.set_constant(SheetRef::Shape(s), &a, Value::Text(t), Some(Unit::Str));
    let _ = eng.recalc_cells(tx, &[(SheetRef::Shape(s), a)]);
}

// a User cell (number) of an instance
pub(crate) fn set_user(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, name: &str, v: f64) {
    let a = CellAddr::row(SecKey::one(tx.intern("User")), RowKey::Named(tx.intern(name)), tx.intern("Value"));
    let _ = tx.set_constant(SheetRef::Shape(s), &a, Value::Num(v), None);
    let _ = eng.recalc_cells(tx, &[(SheetRef::Shape(s), a)]);
}

pub(crate) fn num(doc: &Document, s: ShapeRef, n: &str) -> f64 {
    crate::stencils::cell(doc, SheetRef::Shape(s), None, None, n).and_then(|c| c.value.num()).unwrap_or(f64::NAN)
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
const PH: f64 = 372.0;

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
    doc.fields.now = clock();
    let mut tx = doc.transaction("probe");
    let mut eng = crate::stencil_software::metrics_engine();
    let eng = &mut eng;
    let label = |tx: &mut Transaction, x: f64, y: f64, w: f64, t: &str| {
        put(tx, &st, page, "Text box", (x, y), (w, 6.0), Some(t), &crate::stencil_business::centred);
    };
    let title = |tx: &mut Transaction, x: f64, y: f64, t: &str| {
        put(tx, &st, page, "Text box", (x + 120.0, y), (240.0, 6.0), Some(t), &none);
    };
    put(&mut tx, &st, page, "Text box", (210.0, PH - 6.0), (400.0, 8.0), Some("JD28 Probeblatt: Organigramm im NetLab-Stil (Design NetLab) – Karten, zwei Kartenformen, Foto-Platz, kleines Beispiel, Hilfs-Shapes"), &none);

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

    // ---- a small organization chart (laid out by hand here; the starter of the template is laid
    // out by the library)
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

    // ---- (JD28 rest) the helper shapes
    let y = PH - 300.0;
    title(&mut tx, 10.0, y, "Hilfs-Shapes: Teamrahmen (Container) mit zwei Karten, Titel, Titel/Datum, Marken „Drei Positionen“ und „Mehrere Shapes“");
    let frame = put(&mut tx, &oc, page, "Team frame", (70.0, y - 30.0), (120.0, 45.0), Some("Vertrieb Innendienst"), &none);
    if let Some(f) = frame {
        recalc_shape(&mut tx, eng, f);
    }
    for (x, n, t) in [(40.0, "Lea Schmidt", "Angebote"), (98.0, "Kai Brandt", "Auftragsannahme")] {
        if let Some(s) = card(&mut tx, eng, &oc, page, "Position", (x, y - 35.0), 1.0, Some((n, t)), false) {
            let _ = structure::settle(&mut tx, eng, Owner::Page(page), &[s], true);
        }
    }
    label(&mut tx, 70.0, y - 58.0, 120.0, "Teamrahmen");
    if let Some(t) = put(&mut tx, &oc, page, "Title", (205.0, y - 14.0), (0.0, 0.0), Some("Organigramm Muster GmbH"), &none) {
        recalc_shape(&mut tx, eng, t);
    }
    if let Some(t) = put(&mut tx, &oc, page, "Title/Date", (205.0, y - 38.0), (0.0, 0.0), None, &none) {
        recalc_shape(&mut tx, eng, t);
    }
    label(&mut tx, 205.0, y - 58.0, 120.0, "Titel, Titel/Datum (Datum der Zeichnung: 24.12.2026)");
    for (x, nu, de) in [(300.0, "Three positions", "Drei Positionen"), (370.0, "Multiple shapes", "Mehrere Shapes")] {
        if let Some(s) = put(&mut tx, &oc, page, nu, (x, y - 30.0), (0.0, 0.0), None, &none) {
            recalc_shape(&mut tx, eng, s);
        }
        label(&mut tx, x, y - 58.0, 64.0, de);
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

// a copy of `doc` in design `id`
pub(crate) fn in_design(doc: &Document, id: u32) -> Option<Document> {
    let d = catalog::all().into_iter().find(|d| d.id == id)?;
    let mut other = doc.clone();
    let mut tx = other.transaction("design");
    let mut eng = crate::stencil_software::metrics_engine();
    design_apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), Scope::All, 0).ok()?;
    let _ = tx.commit();
    Some(other)
}

/// diagramiotest --write-jd28-probe DIR
pub fn previews(dir: &str) -> i32 {
    let Some((mut doc, page)) = probe_doc() else { return 1 };
    let mut ok = crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd28.vsdx"));
    ok &= render_page(&mut doc, page, &format!("{dir}/probeblatt-jd28.png"), 150.0);
    for (id, file) in [(catalog::CONTOUR, "probeblatt-jd28-kontur.png"), (catalog::CONTRAST, "probeblatt-jd28-kontrast.png")] {
        if let Some(mut other) = in_design(&doc, id) {
            ok &= render_page(&mut other, page, &format!("{dir}/{file}"), 110.0);
        }
    }
    ok &= crate::stencil_overview::write(dir, "orgchart");
    if ok { 0 } else { 1 }
}

// ---------------------------------------------------------------- the checks

// a drawing (with the clock) with an instance of `nu` at (100, 100) mm in language `lang`, computed
fn one(oc: &Document, nu: &str, lang: usize) -> Option<(Document, PageRef, ShapeRef)> {
    let m = oc.master_by_name_u(nu)?;
    let (mut doc, page) = sheet_doc(300.0, 200.0)?;
    doc.fields.now = clock();
    let s = {
        let mut tx = doc.transaction("drop");
        let local = instance::import_master(&mut tx, oc, m).ok()?;
        let s = instance::place(&mut tx, page, local, 100.0 * MM, 100.0 * MM, lang).ok()?;
        recalc_shape(&mut tx, &mut Engine::new(), s);
        let _ = tx.commit();
        s
    };
    Some((doc, page, s))
}

/// the group "stencils/orgchart"
pub fn run(h: &mut H) {
    let mut metric: Option<Document> = None;
    for m in [Measure::Metric, Measure::Us] {
        let tag = format!("stencils/orgchart/{}", if m == Measure::Us { "us" } else { "metric" });
        let bytes = match stencil::build_vssx(&files_of("stencils", "orgchart"), m) {
            Ok((_, b)) => b,
            Err(e) => {
                h.check(&tag, false, format!("{e}"));
                continue;
            }
        };
        let Some(mut doc) = crate::stencils::read_back(h, &format!("{tag}/roundtrip"), &bytes) else { continue };
        let names: Vec<String> = doc.masters().map(|mr| MasterTexts::of(&doc, mr).name_u).collect();
        let five = doc.masters().all(|mr| {
            let t = MasterTexts::of(&doc, mr);
            t.names.iter().chain(t.prompts.iter()).chain(t.keywords.iter()).all(|x| !x.is_empty())
        });
        let quick: Vec<bool> = doc.masters().map(|mr| MasterTexts::of(&doc, mr).quick).collect();
        let quick_ok = quick.iter().enumerate().all(|(k, &q)| q == (k < 6));
        let st = instance::StencilTexts::of(&doc);
        h.check(
            &format!("{tag}/masters"),
            names == MASTERS && five && quick_ok && st.category == "orgstyles" && st.names.iter().all(|x| !x.is_empty()),
            format!("{} masters, five languages {five}, the first six quick {quick_ok}, category {}", names.len(), st.category),
        );
        // the engine keeps nothing on the clock the stencil was built with (Titel/Datum: NOW())
        doc.fields.now = stencil::BUILD_CLOCK;
        let (cells, written, bad) = crate::stencil_shapes::engine_state(&doc);
        h.check(&format!("{tag}/engine"), bad.is_empty() && written == 0, format!("{cells} formula cells, {written} changed, kept {bad:?}"));
        if m == Measure::Metric {
            metric = Some(doc);
        }
    }
    let Some(oc) = metric else { return };
    drop_all(h, &oc);
    texts(h, &oc);
    styles(h, &oc);
    designs(h, &oc);
    helpers(h, &oc);
    data_check(h, &oc);
    template(h);
}

// every master dropped in French and recalculated: no error values, nothing kept
fn drop_all(h: &mut H, oc: &Document) {
    let Some((mut doc, page)) = sheet_doc(600.0, 400.0) else { return };
    doc.fields.now = clock();
    let fr = instance::lang_index("fr").unwrap_or(4);
    let mut tx = doc.transaction("drop");
    let mut eng = Engine::new();
    let (mut placed, mut kept, mut fail) = (0usize, 0usize, String::new());
    for (i, m) in oc.masters().enumerate() {
        let nu = MasterTexts::of(oc, m).name_u;
        match instance::import_master(&mut tx, oc, m).and_then(|l| instance::place(&mut tx, page, l, 1.5 + 3.0 * (i % 6) as f64, 1.5 + 2.5 * (i / 6) as f64, fr)) {
            Ok(s) => {
                let sheets: Vec<SheetRef> = tree(tx.doc(), s).into_iter().map(SheetRef::Shape).collect();
                kept += eng.recalc(&mut tx, &sheets).map_or(usize::MAX / 2, |r| r.kept.len());
                placed += 1;
            }
            Err(e) => fail.push_str(&format!(" {nu}: {e:?}")),
        }
    }
    let _ = tx.commit();
    let (_, _, bad) = crate::stencil_shapes::engine_state(&doc);
    h.check("stencils/orgchart/drop", fail.is_empty() && placed == MASTERS.len() && kept == 0 && bad.is_empty(), format!("{placed} instances of {}, recalc kept {kept}, errors {bad:?}{fail}", MASTERS.len()));
}

// a card's text shows its data, new data at once; Titel/Datum the date of the drawing's clock
fn texts(h: &mut H, oc: &Document) {
    let fr = instance::lang_index("fr").unwrap_or(4);
    let mut got: Vec<String> = Vec::new();
    for (nu, lang) in [("Executive", 0), ("Executive", fr), ("Vacancy", 0), ("Staff", 0), ("Title/Date", 0), ("Title/Date", fr)] {
        got.push(one(oc, nu, lang).map(|(doc, _, s)| field::plain(&doc, s)).unwrap_or_default());
    }
    let want = ["Name\nGeschäftsführung", "Nom\nDirection générale", "(unbesetzt)\nFreie Stelle", "Team\nName\nName\nName", "Titel\n12/24/2026", "Titre\n12/24/2026"];
    h.check("stencils/orgchart/text", got == want, format!("{got:?}"));
    // new data: the text follows
    if let Some((mut doc, _, s)) = one(oc, "Manager", 0) {
        let mut tx = doc.transaction("data");
        let mut eng = Engine::new();
        set_prop(&mut tx, &mut eng, s, "Name", "Jonas Weber");
        set_prop(&mut tx, &mut eng, s, "Title", "Leitung Vertrieb");
        let _ = tx.commit();
        let t = field::plain(&doc, s);
        let kind = orgchart::kind(&doc, s);
        h.check("stencils/orgchart/text/data", t == "Jonas Weber\nLeitung Vertrieb" && kind == Some(Kind::Manager), format!("{t:?}, kind {kind:?}"));
    }
}

// the boxes (paper inches) the fills of shape `s` draw
fn fills(doc: &mut Document, page: PageRef, s: ShapeRef) -> Vec<[f64; 4]> {
    let mut fonts = crate::render::fonts();
    let v = PageView::new(doc, page, &mut fonts, &Options::default());
    v.drawing().items.iter().filter(|i| i.shape == s && matches!(i.kind, ItemKind::Fill { .. })).map(|i| i.bbox).collect()
}

fn union(b: &[[f64; 4]]) -> [f64; 4] {
    b.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, x| [a[0].min(x[0]), a[1].min(x[1]), a[2].max(x[2]), a[3].max(x[3])])
}

// JFD_OrgStyle 2: the edge a band at the top, the text block lower; JFD_ShowPhoto: the photo slot
// drawn, the text block right of it
fn styles(h: &mut H, oc: &Document) {
    let Some((mut doc, page, s)) = one(oc, "Manager", 0) else { return };
    let parts: Vec<ShapeRef> = doc.shape(s).map(|x| x.children().collect()).unwrap_or_default();
    let (Some(&accent), Some(&photo)) = (parts.first(), parts.get(1)) else {
        h.check("stencils/orgchart/style", false, format!("{} parts", parts.len()));
        return;
    };
    let near = |a: f64, b: f64| (a - b).abs() < 0.05 * MM;
    let size = |b: [f64; 4]| [(b[2] - b[0]) / MM, (b[3] - b[1]) / MM];
    let e1 = size(union(&fills(&mut doc, page, accent)));
    let (ty1, th1) = (num(&doc, s, "TxtPinY"), num(&doc, s, "TxtHeight"));
    let set = |doc: &mut Document, name: &str, v: f64| {
        let mut tx = doc.transaction("style");
        let mut eng = Engine::new();
        set_user(&mut tx, &mut eng, s, name, v);
        recalc_shape(&mut tx, &mut eng, s);
        let _ = tx.commit();
    };
    set(&mut doc, "JFD_OrgStyle", 2.0);
    let e2 = size(union(&fills(&mut doc, page, accent)));
    let (ty2, th2) = (num(&doc, s, "TxtPinY"), num(&doc, s, "TxtHeight"));
    // form 1: a 3 mm edge the card's height; form 2: a 4 mm band the card's width, the text block 4 mm lower at the top
    let ok1 = near(e1[0] * MM, 3.0 * MM) && near(e1[1] * MM, 20.0 * MM) && near(e2[0] * MM, 50.0 * MM) && near(e2[1] * MM, 4.0 * MM);
    let ok2 = near(th1 - th2, 4.0 * MM) && near(ty1 - ty2, 2.0 * MM);
    h.check("stencils/orgchart/style/band", ok1 && ok2, format!("edge {e1:.1?} -> {e2:.1?} mm, text block height {:.1} -> {:.1} mm, middle {:.1} -> {:.1} mm", th1 / MM, th2 / MM, ty1 / MM, ty2 / MM));
    let tx1 = num(&doc, s, "TxtPinX");
    let p0 = fills(&mut doc, page, photo).len();
    set(&mut doc, "JFD_ShowPhoto", 1.0);
    let p1 = fills(&mut doc, page, photo).len();
    let tx2 = num(&doc, s, "TxtPinX");
    let ps = structure::user_num(&doc, s, "PS").unwrap_or(f64::NAN);
    let pad = structure::user_num(&doc, s, "Pad").unwrap_or(f64::NAN);
    // the placeholder (head and shoulders) filled; the text block's left edge moves by the
    // photo's side and a gap, its width shrinks the same
    let ok = p0 == 0 && p1 >= 1 && near((tx2 - tx1) * 2.0, ps + pad);
    h.check("stencils/orgchart/style/photo", ok, format!("photo fills {p0} -> {p1}, text block middle {:.1} -> {:.1} mm (photo {:.1} mm)", tx1 / MM, tx2 / MM, ps / MM));
    // a wide photo in the slot: the placeholder hides behind it (JFD_OrgHasPhoto), back when the
    // photo goes
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    png.extend(40u32.to_be_bytes());
    png.extend(20u32.to_be_bytes());
    png.extend([8, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    png.extend(b"IEND");
    let photo_op = |doc: &mut Document, on: bool| {
        let mut tx = doc.transaction("photo");
        let mut eng = Engine::new();
        let ok = if on { orgchart::set_photo(&mut tx, &mut eng, s, &png).is_ok() } else { orgchart::remove_photo(&mut tx, &mut eng, s).is_ok() };
        let _ = tx.commit();
        ok
    };
    let set_ok = photo_op(&mut doc, true);
    let p2 = fills(&mut doc, page, photo).len();
    let gone_ok = photo_op(&mut doc, false);
    set(&mut doc, "JFD_ShowPhoto", 1.0);
    let p3 = fills(&mut doc, page, photo).len();
    h.check("stencils/orgchart/style/photo-placeholder", set_ok && gone_ok && p2 == 0 && p3 == p1, format!("placeholder fills with a 40x20 photo {p2}, without it again {p3} (set {set_ok}, removed {gone_ok})"));
    // the photo stays in its slot with its 2 : 1, whatever the card does: the other card form, a
    // wider and a higher card; hidden with the frame and back
    let set_ok = photo_op(&mut doc, true);
    let Some(&pic) = orgchart::photos(&doc, s).first() else {
        h.check("stencils/orgchart/style/photo-slot", false, format!("no photo (set {set_ok})"));
        return;
    };
    let slot = |doc: &Document| {
        let u = |n: &str| structure::user_num(doc, s, n).unwrap_or(f64::NAN);
        let (w, ht) = (num(doc, pic, "Width"), num(doc, pic, "Height"));
        let (x, y) = (num(doc, pic, "PinX"), num(doc, pic, "PinY"));
        let ok = near(w, u("PS")) && near(ht, u("PS") * 0.5) && near(x, u("PL") + u("PS") * 0.5) && near(y, u("Pad") + u("PS") * 0.5);
        (ok, format!("{:.1} x {:.1} at {:.1}, {:.1} mm (slot {:.1} from {:.1})", w / MM, ht / MM, x / MM, y / MM, u("PS") / MM, u("PL") / MM))
    };
    let mut bad: Vec<String> = Vec::new();
    let look = |doc: &Document, what: &str, bad: &mut Vec<String>| {
        let (ok, t) = slot(doc);
        if !ok {
            bad.push(format!("{what}: {t}"));
        }
    };
    look(&doc, "band", &mut bad);
    set(&mut doc, "JFD_OrgStyle", 1.0);
    look(&doc, "edge", &mut bad);
    for (what, dw, dh) in [("wider", 0.5, 0.0), ("higher", 0.0, 0.3)] {
        let mut tx = doc.transaction("size");
        let mut eng = Engine::new();
        let _ = orgchart::resize(&mut tx, &mut eng, page, &[s], dw, dh);
        let _ = tx.commit();
        look(&doc, what, &mut bad);
    }
    set(&mut doc, "JFD_ShowPhoto", 0.0);
    if num(&doc, pic, "Width") > 1e-9 {
        bad.push(format!("hidden: still {:.1} mm wide", num(&doc, pic, "Width") / MM));
    }
    set(&mut doc, "JFD_ShowPhoto", 1.0);
    look(&doc, "shown again", &mut bad);
    // Positionstyp ändern while the photo is hidden: the new card shows it again in its slot
    set(&mut doc, "JFD_ShowPhoto", 0.0);
    let new = {
        let mut tx = doc.transaction("kind");
        let mut eng = Engine::new();
        let m = oc.masters().find(|&m| MasterTexts::of(oc, m).name_u == "Position").and_then(|m| instance::import_master(&mut tx, oc, m).ok());
        let new = m.and_then(|m| orgchart::set_kind(&mut tx, &mut eng, &[s], m, 0).ok()).and_then(|v| v.first().copied());
        if let Some(n) = new {
            set_user(&mut tx, &mut eng, n, "JFD_ShowPhoto", 1.0);
            recalc_shape(&mut tx, &mut eng, n);
        }
        let _ = tx.commit();
        new
    };
    match new.and_then(|n| orgchart::photos(&doc, n).first().map(|&p| (n, p))) {
        Some((n, p)) => {
            let ps = structure::user_num(&doc, n, "PS").unwrap_or(f64::NAN);
            let (w, ht) = (num(&doc, p, "Width"), num(&doc, p, "Height"));
            if !near(w, ps) || !near(ht, ps * 0.5) {
                bad.push(format!("another kind: {:.1} x {:.1} mm (slot {:.1})", w / MM, ht / MM, ps / MM));
            }
        }
        None => bad.push(String::from("another kind: no photo")),
    }
    h.check("stencils/orgchart/style/photo-slot", set_ok && bad.is_empty(), if bad.is_empty() { String::from("in both card forms, wider, higher, hidden and back, of another kind") } else { bad.join("; ") });
}

// in every design: the edge part's fill is the variant colour its QuickStyleFillColor names, the
// card's body another one
fn designs(h: &mut H, oc: &Document) {
    let Some((mut doc, page)) = sheet_doc(450.0, 100.0) else { return };
    let mut cards = Vec::new();
    {
        let mut tx = doc.transaction("cards");
        let mut eng = Engine::new();
        for (k, (nu, _)) in KINDS.iter().enumerate() {
            if let Some(s) = card(&mut tx, &mut eng, oc, page, nu, (35.0 + 60.0 * k as f64, 50.0), 1.0, None, false) {
                cards.push(s);
            }
        }
        let _ = tx.commit();
    }
    for d in catalog::all() {
        let Some(other) = in_design(&doc, d.id) else { continue };
        let mut bad = Vec::new();
        for &c in &cards {
            let Some(accent) = other.shape(c).and_then(|x| x.children().next()) else {
                bad.push(String::from("no edge part"));
                continue;
            };
            let n = num(&other, accent, "QuickStyleFillColor") as u32;
            let want = d.quick_color(n, 0);
            let got = crate::designs::themed_color(&other, accent, None, "FillForegnd");
            let body = crate::designs::themed_color(&other, c, None, "FillForegnd");
            if got.is_none() || got != want || body == got {
                bad.push(format!("{}: edge {got:06X?} want {want:06X?} (colour {n}), body {body:06X?}", orgchart::kind(&other, c).map_or("?", Kind::name_u)));
            }
        }
        h.check(&format!("stencils/orgchart/design/{}", d.name), cards.len() == 7 && bad.is_empty(), format!("{} cards, {bad:?}", cards.len()));
    }
    let _ = page;
}

// the team frame takes a card as its member; the markers carry JFD_OrgExpand and are no cards
fn helpers(h: &mut H, oc: &Document) {
    if let Some((mut doc, page)) = sheet_doc(300.0, 200.0) {
        let mut tx = doc.transaction("team");
        let mut eng = Engine::new();
        let frame = put(&mut tx, oc, page, "Team frame", (100.0, 100.0), (0.0, 0.0), None, &none);
        let c = frame.and_then(|f| {
            recalc_shape(&mut tx, &mut eng, f);
            card(&mut tx, &mut eng, oc, page, "Position", (100.0, 92.0), 1.0, Some(("Lea Schmidt", "Angebote")), false)
        });
        if let Some(c) = c {
            let _ = structure::settle(&mut tx, &mut eng, Owner::Page(page), &[c], true);
        }
        let _ = tx.commit();
        let member = frame.zip(c).is_some_and(|(f, c)| structure::is_container(&doc, f) && structure::members(&doc, f).contains(&c));
        let text = frame.and_then(|f| doc.shape(f).and_then(|x| x.text()).map(|t| t.chars())).unwrap_or_default();
        h.check("stencils/orgchart/helpers/team", member && text == "Team", format!("a container, the card its member {member}, heading {text:?}"));
    }
    for (nu, want) in [("Three positions", "Three"), ("Multiple shapes", "Multiple")] {
        let got = one(oc, nu, 0).map(|(doc, _, s)| (structure::user_text(&doc, s, "JFD_OrgExpand"), orgchart::is_card(&doc, s), doc.shape(s).map_or(0, |x| x.children().count())));
        let ok = got.as_ref().is_some_and(|(e, card, parts)| e.as_deref() == Some(want) && !card && *parts >= 2);
        h.check(&format!("stencils/orgchart/helpers/{want}"), ok, format!("{nu}: {got:?}"));
    }
}

// the persons of the data check: ID, Name, Title, Department, Reports to, Kind
const PEOPLE: [[&str; 6]; 9] = [
    ["1", "Dr. Anna Berger", "Geschäftsführerin", "Leitung", "", ""],
    ["2", "Paul Krüger", "Assistenz", "Leitung", "1", "Assistant"],
    ["3", "Jonas Weber", "Leitung Vertrieb", "Vertrieb", "1", ""],
    ["4", "Sara Novak", "Leitung Entwicklung", "Entwicklung", "1", ""],
    ["5", "Lea Schmidt", "Innendienst", "Vertrieb", "3", ""],
    ["6", "Mehmet Yilmaz", "Außendienst", "Vertrieb", "3", ""],
    ["7", "Nina Hoffmann", "Softwareentwicklung", "Entwicklung", "4", ""],
    ["8", "Ole Brandt", "Testmanagement", "Entwicklung", "4", ""],
    ["9", "Tom Fischer", "Leitung Verwaltung", "Verwaltung", "1", ""],
];

/// a drawing with the stencil's masters and a chart built from PEOPLE (orgchart::data::build) ->
/// the drawing, its page, the persons, their cards and how far the top left corner of the box of
/// cards and lines lay from `at` after the build (before the chart is fitted to the page)
fn data_doc(oc: &Document) -> Option<(Document, PageRef, Vec<data::Person>, Vec<ShapeRef>, f64)> {
    let columns: Vec<String> = ["ID", "Name", "Title", "Department", "Reports to", "Kind"].iter().map(|s| String::from(*s)).collect();
    let rows: Vec<Vec<String>> = PEOPLE.iter().map(|r| r.iter().map(|s| String::from(*s)).collect()).collect();
    let r = data::read(&columns, &rows, &data::Mapping::guess(&columns));
    if !r.ok() {
        out(&format!("error: the table: {:?}\n", r.problems));
        return None;
    }
    let (mut doc, page) = sheet_doc(420.0, 297.0)?;
    doc.fields.now = clock();
    let mut tx = doc.transaction("build");
    let mut eng = Engine::new();
    for m in oc.masters() {
        instance::import_master(&mut tx, oc, m).ok()?;
    }
    let masters = data::Masters::of(tx.doc());
    let at = [20.0 * MM, 277.0 * MM];
    let cards = data::build(&mut tx, &mut eng, page, &r.persons, &masters, at).ok()?;
    // the box of cards and lines starts at `at`; then the chart in the middle of the page
    let ch = orgchart::chart(tx.doc(), Owner::Page(page));
    let mut all = cards.clone();
    all.extend(ch.line.values().copied());
    let b = ops::bounds(tx.doc(), &all)?;
    let off = (b[0] - at[0]).abs().max((b[3] - at[1]).abs());
    orgchart::fit_to_page(&mut tx, &mut eng, page).ok()?;
    let _ = tx.commit();
    Some((doc, page, r.persons, cards, off))
}

// the shape a glued end is on
fn on(t: Target) -> Option<ShapeRef> {
    match t {
        Target::Shape(s) | Target::Point { shape: s, .. } => Some(s),
        Target::None => None,
    }
}

// card -> its superior, by the cards' names
fn tree_by_name(doc: &Document, owner: Owner) -> Vec<(String, String)> {
    let ch = orgchart::chart(doc, owner);
    let mut v: Vec<(String, String)> = ch.cards.iter().map(|&c| (orgchart::field(doc, c, "Name"), ch.superior.get(&c).map_or(String::new(), |&p| orgchart::field(doc, p, "Name")))).collect();
    v.sort();
    v
}

// pairs of shapes whose boxes overlap (their names)
pub(crate) fn overlaps(doc: &Document, shapes: &[ShapeRef]) -> Vec<(String, String)> {
    let mut v = Vec::new();
    for (i, &a) in shapes.iter().enumerate() {
        for &b in &shapes[i + 1..] {
            let (p, q) = (structure::shape_box(doc, a), structure::shape_box(doc, b));
            if p[0] < q[2] - 1e-6 && q[0] < p[2] - 1e-6 && p[1] < q[3] - 1e-6 && q[1] < p[3] - 1e-6 {
                let n = |s: ShapeRef| doc.shape(s).map_or(String::new(), |x| x.name());
                v.push((n(a), n(b)));
            }
        }
    }
    v
}

// every reporting line glued to its superior and its card
pub(crate) fn lines_glued(doc: &Document, ch: &orgchart::Chart) -> usize {
    ch.line.iter().filter(|&(c, &l)| {
        let g = glue::glued(doc, l);
        on(g[0]) == ch.superior.get(c).copied() && on(g[1]) == Some(*c)
    }).count()
}

// orgchart::data::build into a drawing with the stencil's masters; written and read back
fn data_check(h: &mut H, oc: &Document) {
    let Some((doc, page, persons, cards, off)) = data_doc(oc) else {
        h.check("stencils/orgchart/data", false, String::from("no chart"));
        return;
    };
    let owner = Owner::Page(page);
    let ch = orgchart::chart(&doc, owner);
    let kinds: Vec<Option<Kind>> = cards.iter().map(|&c| orgchart::kind(&doc, c)).collect();
    let want_kinds = [Kind::Executive, Kind::Assistant, Kind::Manager, Kind::Manager, Kind::Position, Kind::Position, Kind::Position, Kind::Position, Kind::Position];
    let kinds_ok = kinds.iter().zip(want_kinds).all(|(k, w)| *k == Some(w));
    let sup_ok = persons.iter().enumerate().all(|(i, p)| ch.superior.get(&cards[i]).copied() == p.superior.map(|j| cards[j]));
    let names_ok = persons.iter().zip(&cards).all(|(p, &c)| orgchart::field(&doc, c, "Name") == p.name && orgchart::shown(&doc, c).starts_with(&p.name));
    h.check("stencils/orgchart/data/at", off < 1e-6, format!("the box of cards and lines {off:.6} in from `at`"));
    h.check("stencils/orgchart/data/tree", kinds_ok && sup_ok && names_ok && ch.roots == [cards[0]], format!("{} cards, kinds {kinds_ok}, superiors {sup_ok}, names shown {names_ok}, roots {}", ch.cards.len(), ch.roots.len()));
    let o = overlaps(&doc, &ch.cards);
    let glued = lines_glued(&doc, &ch);
    let masters = ch.line.values().all(|&l| doc.shape(l).and_then(|x| x.header().master).and_then(|id| doc.master_by_id(id)).is_some_and(|m| MasterTexts::of(&doc, m).name_u == "Reporting line"));
    h.check("stencils/orgchart/data/layout", o.is_empty() && glued == persons.len() - 1 && masters, format!("overlaps {o:?}, {glued} of {} lines glued to both cards, the stencil's reporting line {masters}", persons.len() - 1));
    let before = tree_by_name(&doc, owner);
    let back = vsdx::write(&doc, &WriteOptions::DEFAULT).ok().and_then(|b| vsdx::read(&b, &Limits::VSDX).ok());
    let after = back.as_ref().and_then(|l| l.doc.pages().next().map(|p| tree_by_name(&l.doc, Owner::Page(p)))).unwrap_or_default();
    h.check("stencils/orgchart/data/roundtrip", !before.is_empty() && before == after, format!("{} cards, the same tree after writing and reading {}", after.len(), before == after));
}

// the template: the register, the page, the starter laid out
fn template(h: &mut H) {
    for m in [Measure::Metric, Measure::Us] {
        let tag = format!("stencils/orgchart/template/{}", if m == Measure::Us { "us" } else { "metric" });
        // (JD49) only the stencils the template and its starters name, built when asked for (not
        // every stencil and template: the group stays fast)
        let lookup = |stem: &str| -> Option<Document> {
            let f = crate::templates::folders("stencils").into_iter().find(|f| *f == stem)?;
            stencil::build(&files_of("stencils", f), m).ok().map(|b| b.doc)
        };
        let forms = match diagram_io::template::build_vstx(&files_of("templates", "orgchart"), m, &lookup) {
            Ok(f) => f,
            Err(e) => {
                h.check(&tag, false, format!("templates/orgchart/{e}"));
                continue;
            }
        };
        let blank = &forms[0].0.doc;
        let reg = diagram_io::template::registers(blank);
        let p0 = blank.pages().next();
        let route = p0.and_then(|p| blank.sym("RouteStyle").and_then(|c| blank.resolve(SheetRef::Page(p), &CellAddr::single(c)).num()));
        h.check(&format!("{tag}/page"), reg == ["orgchart"] && route == Some(3.0) && forms.len() == 6, format!("registers {reg:?}, RouteStyle {route:?}, {} forms", forms.len()));
        let Some((b, bytes)) = forms.iter().find(|f| f.0.starter.as_deref() == Some("sample")) else {
            h.check(&format!("{tag}/starter"), false, String::from("no starter sample"));
            continue;
        };
        let doc = &b.doc;
        let Some(page) = doc.pages().next() else { continue };
        let owner = Owner::Page(page);
        let ch = orgchart::chart(doc, owner);
        let by = |n: &str| ch.cards.iter().copied().find(|&c| orgchart::field(doc, c, "Name") == n);
        let (ceo, cons) = (by("Dr. Anna Berger"), by("Clara Meier"));
        let one_tree = ceo.is_some_and(|c| ch.subtree(c).len() == ch.cards.len() - 1) && ch.cards.len() == 11;
        let dotted = ch.others.len() == 1 && ch.others.first().is_some_and(|o| Some(o.from) == ceo && Some(o.to) == cons && o.kind == orgchart::LineKind::Dotted);
        let roots_ok = ch.roots.len() == 2 && ceo == ch.roots.first().copied() && cons == ch.roots.get(1).copied();
        let opts = orgchart::Opts::from_page(doc, page);
        let moves = orgchart::plan(doc, owner, &ch.roots, &opts);
        // nothing overlaps: the cards, the title, the tip
        let tops: Vec<ShapeRef> = doc.top_shapes(owner).filter(|&s| !glue::is_one_d(doc, s)).collect();
        let o = overlaps(doc, &tops);
        let glued = lines_glued(doc, &ch);
        let mut at: Vec<String> = Vec::new();
        for &c in &ch.cards {
            let p = ops::frame(doc, c).centre();
            let k = if m == Measure::Us { 1.0 } else { 25.4 };
            at.push(format!("{} {:.2},{:.2}", orgchart::field(doc, c, "Name"), p[0] * k, p[1] * k));
        }
        h.check(
            &format!("{tag}/starter"),
            one_tree && dotted && roots_ok && moves.is_empty() && o.is_empty() && glued == 9,
            format!("{} cards in one tree {one_tree}, roots {roots_ok}, dotted line {dotted}, moves {}, overlaps {o:?}, {glued} lines glued; at {}", ch.cards.len(), moves.len(), at.join("; ")),
        );
        // a new drawing in English: the titles in English, the translations gone
        let Ok(l) = vsdx::read(bytes, &Limits::VSDX) else { continue };
        let mut d = l.doc;
        diagram_io::template::to_drawing(&mut d, 1);
        let Some(p) = d.pages().next() else { continue };
        let ch2 = orgchart::chart(&d, Owner::Page(p));
        let ceo2 = ch2.cards.iter().copied().find(|&c| orgchart::field(&d, c, "Name") == "Dr. Anna Berger");
        let title = ceo2.map(|c| (orgchart::field(&d, c, "Title"), orgchart::shown(&d, c)));
        let left = d.all_shapes(Owner::Page(p)).filter(|&s| structure::user_text(&d, s, "JFD_Tr1").is_some()).count();
        let vacancy = ch2.cards.iter().copied().find(|&c| orgchart::kind(&d, c) == Some(Kind::Vacancy)).map(|c| orgchart::shown(&d, c));
        h.check(
            &format!("{tag}/drawing"),
            title.as_ref().is_some_and(|(t, s)| t == "Chief executive officer" && s == "Dr. Anna Berger\nChief executive officer") && left == 0 && vacancy.as_deref() == Some("(unfilled)\nTest management"),
            format!("{title:?}, vacancy {vacancy:?}, {left} shapes with JFD_Tr1"),
        );
    }
}

// ---------------------------------------------------------------- the Visio counter-check

// every master of the stencil on a page (420 x 297 mm), the cards in both forms and with the
// photo slot; in design `design` (None: NetLab)
fn all_masters_doc(oc: &Document, design: Option<u32>) -> Option<Document> {
    let (mut doc, page) = sheet_doc(420.0, 297.0)?;
    doc.fields.now = clock();
    let st = crate::stencil_business::built("standard").ok()?;
    let mut tx = doc.transaction("Alle Shapes");
    let mut eng = crate::stencil_software::metrics_engine();
    let eng = &mut eng;
    let label = |tx: &mut Transaction, x: f64, y: f64, t: &str| {
        put(tx, &st, page, "Text box", (x, y), (54.0, 6.0), Some(t), &crate::stencil_business::centred);
    };
    for (row, (style, photo)) in [(1.0, false), (2.0, false), (1.0, true)].iter().enumerate() {
        let y = 270.0 - row as f64 * 50.0;
        for (k, (nu, de)) in KINDS.iter().enumerate() {
            let x = 35.0 + k as f64 * 57.0;
            let staff = *nu == "Staff";
            card(&mut tx, eng, oc, page, nu, (x, if staff { y - 5.0 } else { y }), *style, None, *photo);
            label(&mut tx, x, if staff { y - 27.0 } else { y - 22.0 }, de);
        }
    }
    // the lines, from left to right
    for (k, (nu, de)) in [("Reporting line", "Berichtslinie"), ("Dotted-line report", "Fachliche Berichtslinie"), ("Additional direct report", "Zusätzliche Berichtslinie")].iter().enumerate() {
        let x = 20.0 + k as f64 * 57.0;
        if let Some(l) = crate::stencil_business::put_1d(&mut tx, oc, page, nu, (x, 120.0), (x + 30.0, 100.0)) {
            recalc_shape(&mut tx, eng, l);
        }
        label(&mut tx, x + 15.0, 92.0, de);
    }
    if let Some(f) = put(&mut tx, oc, page, "Team frame", (260.0, 110.0), (0.0, 0.0), None, &none) {
        recalc_shape(&mut tx, eng, f);
    }
    label(&mut tx, 260.0, 80.0, "Teamrahmen");
    for (k, (nu, de)) in [("Three positions", "Drei Positionen"), ("Multiple shapes", "Mehrere Shapes")].iter().enumerate() {
        let x = 50.0 + k as f64 * 80.0;
        if let Some(s) = put(&mut tx, oc, page, nu, (x, 45.0), (0.0, 0.0), None, &none) {
            recalc_shape(&mut tx, eng, s);
        }
        label(&mut tx, x, 20.0, de);
    }
    for (k, nu) in ["Title/Date", "Title"].iter().enumerate() {
        if let Some(s) = put(&mut tx, oc, page, nu, (300.0, 52.0 - k as f64 * 25.0), (0.0, 0.0), None, &none) {
            recalc_shape(&mut tx, eng, s);
        }
    }
    let _ = tx.commit();
    match design {
        Some(id) => in_design(&doc, id),
        None => Some(doc),
    }
}

/// diagramiotest --write-orgchart-visio-like FILE: tests/orgchart_visio.vsdx of JFDiagrammer -- a
/// small chart from left to right whose cards carry the cells Visio's add-on marks its own with
/// (User.Solsh, User.ShapeType) on plain rectangles of ours, no content of Visio's
pub fn visio_like(file: &str) -> i32 {
    let Some((mut doc, page)) = sheet_doc(297.0, 210.0) else { return 1 };
    let owner = Owner::Page(page);
    let mut tx = doc.transaction("build");
    let mut eng = Engine::new();
    // (ShapeType, name, title, centre in mm, superior)
    let rows: [(f64, &str, &str, (f64, f64), Option<usize>); 6] = [
        (0.0, "Anna Berger", "Geschäftsführerin", (50.0, 110.0), None),
        (1.0, "Jonas Weber", "Leitung Vertrieb", (130.0, 150.0), Some(0)),
        (1.0, "Sara Novak", "Leitung Entwicklung", (130.0, 60.0), Some(0)),
        (2.0, "Lea Schmidt", "Innendienst", (210.0, 165.0), Some(1)),
        (2.0, "Mehmet Yilmaz", "Außendienst", (210.0, 135.0), Some(1)),
        (4.0, "", "Freie Stelle", (210.0, 60.0), Some(2)),
    ];
    let mut cards: Vec<ShapeRef> = Vec::new();
    for (t, name, title, (x, y), sup) in rows {
        let (a, b) = ([(x - 25.0) * MM, (y - 10.0) * MM], [(x + 25.0) * MM, (y + 10.0) * MM]);
        let Ok(s) = ops::new_shape(&mut tx, &mut eng, owner, ops::Basic::Rectangle, a, b) else { return 1 };
        let sh = SheetRef::Shape(s);
        let (c, n, ti) = (tx.intern(orgchart::VISIO_CARD), tx.intern(name), tx.intern(title));
        let r = tx
            .set_user(sh, "Solsh", Value::Text(c), Some(Unit::Str))
            .and_then(|()| tx.set_user(sh, "ShapeType", Value::Num(t), None))
            .and_then(|()| tx.set_shape_data(sh, "Name", "Name", Value::Text(n)))
            .and_then(|()| tx.set_shape_data(sh, "Title", "Titel", Value::Text(ti)))
            .and_then(|()| ops::set_text(&mut tx, &mut eng, s, field::marked(if name.is_empty() { title } else { name })));
        if r.is_err() {
            return 1;
        }
        if let Some(p) = sup {
            let (at, from) = ([x * MM, y * MM], cards[p]);
            let o = ops::frame(tx.doc(), from).centre();
            if glue::new_connector(&mut tx, &mut eng, owner, (o, Target::Shape(from)), (at, Target::Shape(s))).is_err() {
                return 1;
            }
        }
        cards.push(s);
    }
    let _ = tx.commit();
    let ch = orgchart::chart(&doc, owner);
    out(&format!("{} cards, {} lines, {} root\n", ch.cards.len(), ch.line.len(), ch.roots.len()));
    i32::from(!(crate::stencil_business::save(&doc, file) && ch.cards.len() == 6 && ch.line.len() == 5 && ch.roots.len() == 1))
}

// one command on a fresh copy of a drawing (visio_ops)
type VisioOp = fn(&mut Transaction, &mut Engine, PageRef, &orgchart::Chart) -> Result<(), diagram_core::EditError>;

// the first superior that has a superior itself, else the first one
fn middle(ch: &orgchart::Chart) -> Option<ShapeRef> {
    ch.cards.iter().copied().find(|c| ch.superior.contains_key(c) && !ch.subs(*c).is_empty()).or_else(|| ch.cards.iter().copied().find(|c| !ch.subs(*c).is_empty()))
}

/// diagramiotest --orgchart-visio FILE DIR: the commands of the register Organigramm on an
/// organization chart Visio made (a drawing of its own, not in the repository): the tree as
/// orgchart::chart reads it, then each command on a fresh copy -> DIR/<command>.vsdx and .png for
/// a look and a counter-check in Visio
pub fn visio_ops(file: &str, dir: &str) -> i32 {
    let Some(src) = plat::read_file(file).and_then(|b| vsdx::read(&b, &Limits::VSDX).ok()).map(|l| l.doc) else {
        out(&format!("error: cannot read {file}\n"));
        return 1;
    };
    let _ = plat::fs::mkdir_private(dir);
    let Some(page) = src.pages().next() else { return 1 };
    let owner = Owner::Page(page);
    let list = |doc: &Document, what: &str| {
        let ch = orgchart::chart(doc, owner);
        out(&format!("{what}: {} cards, {} reporting lines, {} others, {} roots\n", ch.cards.len(), ch.line.len(), ch.others.len(), ch.roots.len()));
        for &c in &ch.cards {
            let b = ops::bounds(doc, &[c]).unwrap_or([f64::NAN; 4]);
            let sup = ch.superior.get(&c).map_or(String::from("-"), |&s| orgchart::field(doc, s, "Title"));
            out(&format!("  {:?} own {} \"{}\" / \"{}\" at {:.1},{:.1} {:.1} x {:.1} mm under {sup}\n", orgchart::kind(doc, c), orgchart::is_own_card(doc, c), orgchart::field(doc, c, "Name"), orgchart::field(doc, c, "Title"), (b[0] + b[2]) / 2.0 / MM, (b[1] + b[3]) / 2.0 / MM, (b[2] - b[0]) / MM, (b[3] - b[1]) / MM));
        }
    };
    list(&src, "as read");
    let list_ops: [(&str, VisioOp); 7] = [
        ("relayout", |tx, eng, page, _| orgchart::relayout(tx, eng, Owner::Page(page), &[], &orgchart::Opts::from_page(tx.doc(), page)).map(|_| ())),
        ("vertical", |tx, eng, page, ch| orgchart::set_arrangement(tx, eng, Owner::Page(page), &middle(ch).into_iter().collect::<Vec<_>>(), orgchart::Arrange::VerticalRight).map(|_| ())),
        ("order", |tx, eng, page, ch| match middle(ch).and_then(|m| ch.subs(m).first().copied()) {
            Some(c) => orgchart::move_in_order(tx, eng, Owner::Page(page), c, 1).map(|_| ()),
            None => Err(diagram_core::EditError::Invalid),
        }),
        ("spacing", |tx, eng, page, _| orgchart::set_spacing(tx, eng, page, 0.5).map(|_| ())),
        ("wider", |tx, eng, page, ch| orgchart::resize(tx, eng, page, &middle(ch).into_iter().collect::<Vec<_>>(), 0.5, 0.2).map(|_| ())),
        ("team", |tx, eng, page, ch| {
            // Drei Positionen with our masters on the middle card
            let oc = built("orgchart").map_err(|_| diagram_core::EditError::Invalid)?;
            for m in oc.masters() {
                instance::import_master(tx, &oc, m)?;
            }
            let ms = data::Masters::of(tx.doc());
            let (m, o) = (|k: Kind| ms.cards.get(&k).copied(), middle(ch));
            let pos = m(Kind::Position).ok_or(diagram_core::EditError::Invalid)?;
            let line = ms.line.map_or(orgchart::LineFrom::Plain, orgchart::LineFrom::Local);
            let at = o.map_or([4.0, 4.0], |o| ops::frame(tx.doc(), o).centre());
            orgchart::add_team(tx, eng, page, at, o, m(Kind::Manager), pos, 3, line, 0).map(|_| ())
        }),
        ("drop", |tx, eng, page, ch| {
            // the last root dropped on the middle card
            let m = middle(ch).ok_or(diagram_core::EditError::Invalid)?;
            let r = ch.roots.iter().rev().copied().find(|&r| r != ch.root_of(m)).ok_or(diagram_core::EditError::Invalid)?;
            let (a, b) = (ops::frame(tx.doc(), m).centre(), ops::frame(tx.doc(), r).centre());
            ops::move_shapes(tx, eng, &[r], [a[0] - b[0], a[1] - b[1]])?;
            let line = orgchart::line_master(tx.doc()).map_or(orgchart::LineFrom::Plain, orgchart::LineFrom::Local);
            orgchart::dropped(tx, eng, Owner::Page(page), r, line).map(|_| ())
        }),
    ];
    let mut ok = true;
    for (name, op) in list_ops {
        let mut doc = src.clone();
        let r = {
            let mut tx = doc.transaction("op");
            let mut eng = Engine::new();
            let ch = orgchart::chart(tx.doc(), owner);
            let r = op(&mut tx, &mut eng, page, &ch);
            let _ = tx.commit();
            r
        };
        if let Err(e) = r {
            out(&format!("{name}: refused {e:?}\n"));
            continue;
        }
        list(&doc, name);
        ok &= crate::stencil_business::save(&doc, &format!("{dir}/{name}.vsdx"));
        ok &= render_page(&mut doc, page, &format!("{dir}/{name}.png"), 80.0);
    }
    // the assistant's masters beside Visio's: ours, not the ones of the same name
    if let Ok(oc) = built("orgchart") {
        let mut doc = src.clone();
        let mut tx = doc.transaction("masters");
        let all = oc.masters().all(|m| instance::import_master(&mut tx, &oc, m).is_ok());
        let m = data::Masters::of(tx.doc());
        out(&format!("our masters taken in {all}: {} kinds found, line {}\n", m.cards.len(), m.line.is_some()));
        ok &= all && m.cards.len() == 7 && m.line.is_some();
    }
    if ok { 0 } else { 1 }
}

/// diagramiotest --write-jd28-gegenprobe DIR: the files for the Visio counter-check of JD28 --
/// schablonen/: the stencil orgchart as .vssx (metric and US); vorlagen/: the template orgchart
/// (both measures, blank and with its starter); JD28-orgchart-sample.vsdx (and .png): a drawing
/// made in German from the starter (template::to_drawing); JD28-Probeblatt.vsdx; JD28-Alle-Shapes
/// .vsdx and -Kontrast.vsdx (every master, the cards in both forms and with the photo slot), a PNG
/// beside each; JD28-Daten.vsdx (and .png): a chart orgchart::data::build made from a table, the
/// table as a recordset with every card linked to its row, photos in two cards (run from the
/// repository's folder: the pictures of apps/JFDiagrammer/tests/orgchart_fotos)
pub fn gegenprobe(dir: &str) -> i32 {
    let mut ok = true;
    let _ = plat::fs::mkdir_private(&format!("{dir}/schablonen"));
    let _ = plat::fs::mkdir_private(&format!("{dir}/vorlagen"));
    for m in [Measure::Metric, Measure::Us] {
        match stencil::build_vssx(&files_of("stencils", "orgchart"), m) {
            Ok((b, bytes)) => ok &= plat::write_file(&format!("{dir}/schablonen/{}", b.vssx_name()), &bytes),
            Err(e) => {
                out(&format!("error: stencils/orgchart/{e}\n"));
                ok = false;
            }
        }
    }
    for m in [Measure::Metric, Measure::Us] {
        let Ok(st) = crate::templates::stencils(m) else {
            out("error: the stencils do not build\n");
            return 1;
        };
        for (folder, r) in crate::templates::build_all(m, &st) {
            if folder != "orgchart" && folder != "orgchart_wizard" {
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
                let Ok(l) = vsdx::read(&bytes, &Limits::VSDX) else {
                    ok = false;
                    continue;
                };
                let mut doc = l.doc;
                diagram_io::template::to_drawing(&mut doc, 0);
                let Some(page) = doc.pages().next() else { continue };
                let name = format!("JD28-{folder}-{starter}");
                ok &= crate::stencil_business::save(&doc, &format!("{dir}/{name}.vsdx"));
                ok &= render_page(&mut doc, page, &format!("{dir}/{name}.png"), 110.0);
            }
        }
    }
    match probe_doc() {
        Some((doc, _)) => ok &= crate::stencil_business::save(&doc, &format!("{dir}/JD28-Probeblatt.vsdx")),
        None => ok = false,
    }
    let Ok(oc) = built("orgchart") else { return 1 };
    for (design, name) in [(None, "JD28-Alle-Shapes"), (Some(catalog::CONTOUR), "JD28-Alle-Shapes-Kontur"), (Some(catalog::CONTRAST), "JD28-Alle-Shapes-Kontrast")] {
        let Some(mut doc) = all_masters_doc(&oc, design) else { return 1 };
        ok &= crate::stencil_business::save(&doc, &format!("{dir}/{name}.vsdx"));
        let first = doc.pages().next();
        if let Some(p) = first {
            ok &= render_page(&mut doc, p, &format!("{dir}/{name}.png"), 110.0);
        }
    }
    match data_doc(&oc) {
        Some((mut doc, page, persons, cards, _)) => {
            // as the assistant leaves it: the table as a recordset (no connection), every card
            // linked to its row; photos in the first two cards (the test pictures of JFDiagrammer)
            let columns: Vec<String> = ["ID", "Name", "Title", "Department", "Reports to", "Kind"].iter().map(|s| String::from(*s)).collect();
            let rows: Vec<Vec<diagram_core::data::DataValue>> = PEOPLE.iter().map(|r| r.iter().map(|s| diagram_core::data::DataValue::Text(String::from(*s))).collect()).collect();
            let map = data::Mapping::guess(&columns);
            let mut tx = doc.transaction("data");
            let mut eng = Engine::new();
            let rs = data::recordset("Organigramm", &columns, &rows, &map, &persons);
            let linked = diagram_core::data::add_recordset(&mut tx, None, rs).and_then(|id| {
                let pairs: Vec<(ShapeRef, usize)> = cards.iter().copied().zip(0..persons.len()).collect();
                data::link_cards(&mut tx, &mut eng, id, &pairs, &columns, &map)
            });
            ok &= linked.is_ok();
            for (c, f) in cards.iter().zip(["anna.png", "EMPFANG.PNG"]) {
                match plat::read_file(&format!("apps/JFDiagrammer/tests/orgchart_fotos/{f}")) {
                    Some(b) => ok &= orgchart::set_photo(&mut tx, &mut eng, *c, &b).is_ok(),
                    None => ok = false,
                }
            }
            let _ = tx.commit();
            ok &= crate::stencil_business::save(&doc, &format!("{dir}/JD28-Daten.vsdx"));
            ok &= render_page(&mut doc, page, &format!("{dir}/JD28-Daten.png"), 110.0);
        }
        None => ok = false,
    }
    if ok { 0 } else { 1 }
}
