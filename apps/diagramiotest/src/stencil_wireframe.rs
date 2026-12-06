// stencil_wireframe -- (JD39) the wireframe stencils (SH-228 to SH-240: icons, pointers and
// gestures, mobile and web containers, media, navigation, controls, text) and the website stencils
// (SH-261 conceptual web site, SH-262 site map); own sources only, written by
// JFDiagrammer/stencils/make_wireframe.py
//
//   diagramiotest --write-jd39-overview DIR   <folder>-alle.png and -alle-kontrast.png of the stencils
//   diagramiotest --write-jd39-probe DIR      probeblatt-jd39.vsdx and a PNG per page: controls, containers
//                       and media, icons with the website shapes, a web wireframe, a mobile wireframe, a
//                       site map
//   diagramiotest --write-jd39-gegenprobe DIR  the stencils, the four templates, a drawing from each starter,
//                       the probe sheet and every master on a page per stencil, for the check in Visio 16
//   diagramiotest --check --only stencils/wireframe   (run()): both measures build and read back, five
//                       languages, the engine keeps every value, every master dropped in French, copies in
//                       mobile and web stencils alike, every context menu row changes the drawing, bars,
//                       frames, slider, accordion, membership

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::render::Options;
use diagram_core::glue::{self, End, Target};
use diagram_core::{structure, CellAddr, DocKind, Document, Owner, PageRef, RowKey, SecKey, ShapeRef, SheetRef, Text, Transaction, Unit, Value};
use diagram_io::stencil;
use diagram_io::vsdx::{self, Measure};
use diagram_view::export::raster;
use diagram_view::PageView;

use crate::stencil_structs::{none, put, set_single};
use crate::templates::files_of;
use crate::{out, H};

const MM: f64 = 1.0 / 25.4;
/// one pixel of the wireframes (mm)
const PX: f64 = 0.2;

/// the stencils of JD39 (folder names)
pub(crate) const FOLDERS: [&str; 15] = [
    "wf_icons",
    "wf_pointers",
    "wf_mobile_containers",
    "wf_mobile_media",
    "wf_mobile_nav",
    "wf_mobile_controls",
    "wf_mobile_text",
    "wf_media_icons",
    "wf_web_nav",
    "wf_web_containers",
    "wf_web_media",
    "wf_web_controls",
    "wf_web_text",
    "web_concept",
    "web_sitemap",
];

/// stencil `folder` built (metric)
pub(crate) fn built(folder: &'static str) -> Result<Document, String> {
    stencil::build(&files_of("stencils", folder), Measure::Metric).map(|b| b.doc).map_err(|e| format!("stencils/{folder}/{e}"))
}

/// diagramiotest --write-jd39-overview DIR
pub fn overview(dir: &str) -> i32 {
    let mut ok = true;
    for f in FOLDERS {
        ok &= crate::stencil_overview::write(dir, f);
    }
    if ok { 0 } else { 1 }
}

// ---------------------------------------------------------------- helpers

// a page of w x h mm at 1:1, named
pub(crate) fn add_page(doc: &mut Document, first: bool, name: &str, w: f64, h: f64) -> Option<PageRef> {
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

// an instance of `nu` with its pin at p (mm), w x h mm (0: the master's), the text t (None: the master's)
pub(crate) fn at(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, p: (f64, f64), size: (f64, f64), text: Option<&str>) -> Option<ShapeRef> {
    let s = put(tx, src, page, nu, p, size, text, &none);
    if s.is_none() {
        out(&format!("error: no master {nu}\n"));
    }
    let s = s?;
    recalc(tx, eng, s);
    Some(s)
}

pub(crate) fn prop_num(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, row: &str, v: f64) {
    let a = CellAddr::row(SecKey::one(tx.intern("Property")), RowKey::Named(tx.intern(row)), tx.intern("Value"));
    let _ = tx.set_constant(SheetRef::Shape(s), &a, Value::Num(v), None);
    recalc(tx, eng, s);
}

pub(crate) fn run_action(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, row: &str) {
    let a = CellAddr::row(SecKey::one(tx.intern("Actions")), RowKey::Named(tx.intern(row)), tx.intern("Action"));
    let _ = eng.run_action(tx, SheetRef::Shape(s), &a);
    recalc(tx, eng, s);
}

// the text of part k of a group
pub(crate) fn part_text(tx: &mut Transaction, s: ShapeRef, k: usize, t: &str) {
    if let Some(&c) = crate::stencil_business::children(tx.doc(), s).get(k) {
        let _ = tx.set_text(c, Some(Text::plain(t)));
    }
}

// a connector of master `nu` from connection point ra of a to rb of b, glued and routed
pub(crate) fn connect(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, a: (ShapeRef, u32), b: (ShapeRef, u32), text: Option<&str>) -> Option<ShapeRef> {
    let pt = |tx: &Transaction, s: ShapeRef, row: u32| glue::connection_points(tx.doc(), s).into_iter().find(|c| c.row == row).map(|c| c.at);
    let (pa, pb) = (pt(tx, a.0, a.1)?, pt(tx, b.0, b.1)?);
    let w = put(tx, src, page, nu, ((pa[0] + pb[0]) * 0.5 / MM, (pa[1] + pb[1]) * 0.5 / MM), (0.0, 0.0), text, &none)?;
    recalc(tx, eng, w);
    glue::glue(tx, eng, w, End::Begin, pa, Target::Point { shape: a.0, row: a.1 }).ok()?;
    glue::glue(tx, eng, w, End::End, pb, Target::Point { shape: b.0, row: b.1 }).ok()?;
    glue::update(tx, eng, &[w]).ok()?;
    recalc(tx, eng, w);
    Some(w)
}

pub(crate) fn label(tx: &mut Transaction, st: &Document, page: PageRef, p: (f64, f64), size: (f64, f64), t: &str) -> Option<ShapeRef> {
    put(tx, st, page, "Text box", p, size, Some(t), &none)
}

// the design NetLab on every page (the wireframe greys are fixed; the font is the design's)
pub(crate) fn netlab(doc: &mut Document) {
    use diagram_core::design::apply::{self as design_apply, Scope};
    use diagram_core::design::catalog;
    let Some(d) = catalog::all().into_iter().find(|d| d.id == catalog::NETLAB) else { return };
    let mut tx = doc.transaction("design");
    let mut eng = Engine::new();
    if design_apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), Scope::All, 0).is_ok() {
        let _ = tx.commit();
    }
}

pub(crate) fn find<'d>(docs: &'d [(&str, Document)], f: &str) -> Option<&'d Document> {
    docs.iter().find(|(n, _)| *n == f).map(|(_, d)| d)
}

fn all_built() -> Vec<(&'static str, Document)> {
    let mut v = Vec::new();
    for f in FOLDERS {
        match built(f) {
            Ok(d) => v.push((f, d)),
            Err(e) => out(&format!("error: {e}\n")),
        }
    }
    if let Ok(d) = crate::stencil_business::built("connectors") {
        v.push(("connectors", d));
    }
    v
}

// a wireframe position: x0, y0 the top left corner of a frame's inside (mm); px from there
fn wp(o: (f64, f64), x: f64, y: f64) -> (f64, f64) {
    (o.0 + x * PX, o.1 - y * PX)
}

// ---------------------------------------------------------------- the probe sheet

/// the probe drawing: 1 controls, text and navigation; 2 containers and media; 3 icons, website
/// shapes; 4 a web wireframe; 5 a mobile wireframe; 6 a site map
fn probe_doc() -> Option<Document> {
    let docs = all_built();
    let st = crate::stencil_business::built("standard").ok()?;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let names = ["Steuerelemente", "Container und Medien", "Symbole", "Web", "Mobil", "Websiteübersicht"];
    let mut pages = Vec::new();
    for (k, n) in names.iter().enumerate() {
        pages.push(add_page(&mut doc, k == 0, n, 420.0, 297.0)?);
    }
    netlab(&mut doc);
    let mut eng = crate::stencil_software::metrics_engine();
    let eng = &mut eng;
    let mut tx = doc.transaction("probe");
    page_controls(&mut tx, eng, &docs, &st, pages[0]);
    page_containers(&mut tx, eng, &docs, &st, pages[1]);
    page_icons(&mut tx, eng, &docs, &st, pages[2]);
    page_web(&mut tx, eng, &docs, &st, pages[3]);
    page_mobile(&mut tx, eng, &docs, &st, pages[4]);
    page_sitemap(&mut tx, eng, &docs, &st, pages[5]);
    let _ = tx.commit();
    Some(doc)
}

fn page_controls(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef) {
    label(tx, st, p, (210.0, 290.0), (400.0, 6.0), "JD39 Probeblatt 1: Steuerelemente, Text und Navigation (Look „Handstrich“, Graustufen, Schrift aus dem Design NetLab)");
    let Some(c) = find(docs, "wf_web_controls") else { return };
    label(tx, st, p, (60.0, 275.0), (100.0, 5.0), "Steuerelemente (SH-233, SH-239)");
    at(tx, eng, c, p, "Button", (30.0, 262.0), (0.0, 0.0), None);
    if let Some(b) = at(tx, eng, c, p, "Button", (60.0, 262.0), (0.0, 0.0), Some("Primär")) {
        run_action(tx, eng, b, "Look1");
    }
    if let Some(b) = at(tx, eng, c, p, "Button", (90.0, 262.0), (0.0, 0.0), Some("Deaktiviert")) {
        run_action(tx, eng, b, "Look2");
    }
    at(tx, eng, c, p, "Check box", (35.0, 248.0), (0.0, 0.0), Some("Aktiviert"));
    if let Some(b) = at(tx, eng, c, p, "Check box", (35.0, 242.0), (0.0, 0.0), Some("Nicht aktiviert")) {
        run_action(tx, eng, b, "State0");
    }
    if let Some(b) = at(tx, eng, c, p, "Check box", (35.0, 236.0), (0.0, 0.0), Some("Teilweise")) {
        run_action(tx, eng, b, "State2");
    }
    if let Some(r) = at(tx, eng, c, p, "Option button group", (85.0, 250.0), (0.0, 0.0), None) {
        run_action(tx, eng, r, "Active2");
    }
    at(tx, eng, c, p, "Toggle switch", (130.0, 252.0), (0.0, 0.0), Some("Ein"));
    if let Some(t) = at(tx, eng, c, p, "Toggle switch", (130.0, 244.0), (0.0, 0.0), Some("Aus")) {
        run_action(tx, eng, t, "On");
    }
    at(tx, eng, c, p, "Slider", (185.0, 262.0), (0.0, 0.0), None);
    at(tx, eng, c, p, "Search bar", (185.0, 248.0), (0.0, 0.0), None);
    at(tx, eng, c, p, "Combo box", (240.0, 262.0), (0.0, 0.0), None);
    if let Some(cb) = at(tx, eng, c, p, "Combo box", (290.0, 262.0), (0.0, 0.0), Some("Aufgeklappt")) {
        run_action(tx, eng, cb, "Open");
    }
    // text
    if let Some(t) = find(docs, "wf_web_text") {
        label(tx, st, p, (60.0, 218.0), (100.0, 5.0), "Text und Anmerkungen (SH-234, SH-240)");
        at(tx, eng, t, p, "Title", (50.0, 205.0), (0.0, 0.0), None);
        at(tx, eng, t, p, "Paragraph", (50.0, 188.0), (0.0, 0.0), None);
        at(tx, eng, t, p, "Text field", (110.0, 205.0), (0.0, 0.0), None);
        if let Some(f) = at(tx, eng, t, p, "Text field", (110.0, 194.0), (0.0, 0.0), Some("Max Mustermann")) {
            run_action(tx, eng, f, "Placeholder");
            run_action(tx, eng, f, "Field1");
        }
        if let Some(f) = at(tx, eng, t, p, "Text field", (110.0, 183.0), (0.0, 0.0), Some("Deaktiviert")) {
            run_action(tx, eng, f, "Field2");
        }
        at(tx, eng, t, p, "Form field", (165.0, 200.0), (0.0, 0.0), None);
        at(tx, eng, t, p, "Text link", (160.0, 185.0), (0.0, 0.0), None);
        at(tx, eng, t, p, "Logo", (210.0, 200.0), (0.0, 0.0), None);
        at(tx, eng, t, p, "Rating", (210.0, 186.0), (0.0, 0.0), None);
    }
    // navigation
    if let Some(n) = find(docs, "wf_web_nav") {
        label(tx, st, p, (60.0, 160.0), (100.0, 5.0), "Navigation (SH-232, SH-236)");
        at(tx, eng, n, p, "Tabs", (60.0, 148.0), (0.0, 0.0), None);
        if let Some(h) = at(tx, eng, n, p, "Horizontal navigation", (75.0, 132.0), (0.0, 0.0), None) {
            run_action(tx, eng, h, "Active3");
        }
        at(tx, eng, n, p, "Breadcrumb", (60.0, 118.0), (0.0, 0.0), None);
        at(tx, eng, n, p, "Pagination", (60.0, 106.0), (0.0, 0.0), None);
        at(tx, eng, n, p, "Vertical navigation", (170.0, 152.0), (0.0, 0.0), None);
    }
    if let Some(m) = find(docs, "wf_mobile_nav") {
        at(tx, eng, m, p, "Status bar", (270.0, 152.0), (0.0, 0.0), None);
        at(tx, eng, m, p, "Top app bar", (270.0, 140.0), (0.0, 0.0), None);
        at(tx, eng, m, p, "Bottom navigation", (270.0, 124.0), (0.0, 0.0), None);
    }
}

fn page_containers(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef) {
    label(tx, st, p, (210.0, 290.0), (400.0, 6.0), "JD39 Probeblatt 2: Container, Karten und Medien (SH-230, SH-231, SH-237, SH-238)");
    if let Some(c) = find(docs, "wf_web_containers") {
        at(tx, eng, c, p, "Wireframe container", (50.0, 250.0), (0.0, 0.0), None);
        at(tx, eng, c, p, "Wireframe window", (140.0, 250.0), (0.0, 0.0), None);
        at(tx, eng, c, p, "Dialog box", (235.0, 250.0), (0.0, 0.0), None);
        at(tx, eng, c, p, "Footer", (150.0, 195.0), (0.0, 0.0), None);
    }
    if let Some(m) = find(docs, "wf_mobile_containers") {
        at(tx, eng, m, p, "Image and text card", (330.0, 250.0), (0.0, 0.0), None);
        at(tx, eng, m, p, "List item with icon", (330.0, 210.0), (0.0, 0.0), None);
        at(tx, eng, m, p, "List item with icon", (330.0, 198.8), (0.0, 0.0), None);
    }
    if let Some(m) = find(docs, "wf_mobile_media") {
        at(tx, eng, m, p, "Image placeholder", (40.0, 160.0), (0.0, 0.0), None);
        at(tx, eng, m, p, "Carousel", (110.0, 160.0), (0.0, 0.0), None);
        at(tx, eng, m, p, "Video player", (190.0, 160.0), (0.0, 0.0), None);
        at(tx, eng, m, p, "Mobile phone", (330.0, 110.0), (0.0, 0.0), None);
    }
    if let Some(m) = find(docs, "wf_mobile_containers") {
        if let Some(s) = at(tx, eng, m, p, "Mobile screen", (60.0, 70.0), (0.0, 0.0), Some("320 × 480")) {
            run_action(tx, eng, s, "Size0");
        }
        if let Some(s) = at(tx, eng, m, p, "Mobile screen", (180.0, 80.0), (0.0, 0.0), Some("360 × 640 quer")) {
            run_action(tx, eng, s, "Landscape");
        }
    }
}

fn page_icons(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef) {
    label(tx, st, p, (210.0, 290.0), (400.0, 6.0), "JD39 Probeblatt 3: Symbole (eigene Zeichnungen) und Website-Shapes");
    let mut y = 270.0;
    for (folder, title) in [("wf_icons", "UI-Symbole (SH-228)"), ("wf_media_icons", "Mediensymbole (SH-235)"), ("wf_pointers", "Zeiger und Gesten (SH-229)"), ("web_sitemap", "Websiteübersicht (SH-262)")] {
        let Some(src) = find(docs, folder) else { continue };
        label(tx, st, p, (60.0, y + 8.0), (100.0, 5.0), title);
        let mut x = 20.0;
        let masters: Vec<_> = src.masters().collect();
        for m in masters {
            let texts = diagram_core::instance::MasterTexts::of(src, m);
            let name = String::from(texts.name(0));
            let nu = texts.name_u.clone();
            // a row is full: the next one 30 mm lower
            if x > 400.0 {
                x = 20.0;
                y -= 30.0;
            }
            if let Some(s) = at(tx, eng, src, p, &nu, (x, y - 6.0), (0.0, 0.0), Some(&name)) {
                let bb = structure::shape_box(tx.doc(), s);
                x += ((bb[2] - bb[0]) / MM).max(8.0) + 16.0;
            }
        }
        y -= 38.0;
    }
    if let Some(c) = find(docs, "web_concept") {
        label(tx, st, p, (60.0, 118.0), (100.0, 5.0), "Konzeptionelle Website (SH-261)");
        let a = at(tx, eng, c, p, "Home page", (30.0, 100.0), (0.0, 0.0), None);
        let b = at(tx, eng, c, p, "Site page", (80.0, 100.0), (0.0, 0.0), None);
        let g = at(tx, eng, c, p, "Page group", (130.0, 100.0), (0.0, 0.0), None);
        let f = at(tx, eng, c, p, "Form page", (180.0, 100.0), (0.0, 0.0), None);
        if let (Some(a), Some(b), Some(g), Some(f)) = (a, b, g, f) {
            crate::stencil_software::link(tx, eng, c, p, "One-way data flow", a, b, None);
            crate::stencil_software::link(tx, eng, c, p, "Two-way data flow", g, f, None);
        }
    }
}

fn page_web(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef) {
    label(tx, st, p, (210.0, 290.0), (400.0, 6.0), "JD39 Probeblatt 4: ein kleines Web-Drahtmodell (Browser 1280 × 800 px, Navigation, Formular)");
    let (Some(wc), Some(nav), Some(ctl), Some(txt), Some(mc)) = (find(docs, "wf_web_containers"), find(docs, "wf_web_nav"), find(docs, "wf_web_controls"), find(docs, "wf_web_text"), find(docs, "wf_mobile_containers")) else { return };
    let Some(br) = at(tx, eng, wc, p, "Web browser", (210.0, 150.0), (0.0, 0.0), None) else { return };
    // the inside: below the browser's bar (76 px)
    let o = (210.0 - 128.0, 230.0 - 76.0 * PX);
    let mut m = Vec::new();
    m.extend(at(tx, eng, txt, p, "Logo", wp(o, 84.0, 40.0), (0.0, 0.0), Some("Muster")));
    if let Some(h) = at(tx, eng, nav, p, "Horizontal navigation", wp(o, 960.0, 40.0), (0.0, 0.0), None) {
        run_action(tx, eng, h, "Active5");
        m.push(h);
    }
    m.extend(at(tx, eng, nav, p, "Breadcrumb", wp(o, 264.0, 100.0), (0.0, 0.0), None));
    m.extend(at(tx, eng, nav, p, "Vertical navigation", wp(o, 124.0, 128.0), (0.0, 0.0), None));
    m.extend(at(tx, eng, txt, p, "Title", wp(o, 416.0, 144.0), (0.0, 0.0), Some("Kontakt")));
    m.extend(at(tx, eng, txt, p, "Paragraph", wp(o, 416.0, 208.0), (0.0, 0.0), Some("Schreiben Sie uns. Wir antworten in der Regel innerhalb eines Werktags.")));
    for (y, lab, t) in [(288.0, "Name", "Ihr Name"), (360.0, "E-Mail", "name@beispiel.de")] {
        if let Some(f) = at(tx, eng, txt, p, "Form field", wp(o, 376.0, y), (0.0, 0.0), Some(t)) {
            part_text(tx, f, 0, lab);
            m.push(f);
        }
    }
    if let Some(r) = at(tx, eng, ctl, p, "Option button group", wp(o, 336.0, 400.0), (0.0, 0.0), None) {
        prop_num(tx, eng, r, "Count", 2.0);
        m.push(r);
    }
    m.extend(at(tx, eng, ctl, p, "Check box", wp(o, 416.0, 476.0), (320.0 * PX, 24.0 * PX), Some("Ich stimme der Datenschutzerklärung zu")));
    if let Some(b) = at(tx, eng, ctl, p, "Button", wp(o, 316.0, 524.0), (0.0, 0.0), Some("Senden")) {
        run_action(tx, eng, b, "Look1");
        m.push(b);
    }
    m.extend(at(tx, eng, mc, p, "Image and text card", wp(o, 920.0, 290.0), (0.0, 0.0), None));
    m.extend(at(tx, eng, wc, p, "Footer", wp(o, 640.0, 664.0), (0.0, 0.0), None));
    let _ = structure::add_members(tx, eng, br, &m, None);
}

fn page_mobile(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef) {
    label(tx, st, p, (210.0, 290.0), (400.0, 6.0), "JD39 Probeblatt 5: ein kleines Mobil-Drahtmodell (Bildschirm 360 × 640 px)");
    let (Some(mc), Some(nav), Some(ctl), Some(txt), Some(mm)) = (find(docs, "wf_mobile_containers"), find(docs, "wf_mobile_nav"), find(docs, "wf_mobile_controls"), find(docs, "wf_mobile_text"), find(docs, "wf_mobile_media")) else { return };
    // screen 1: a list
    if let Some(sc) = at(tx, eng, mc, p, "Mobile screen", (120.0, 160.0), (0.0, 0.0), Some("Einkaufsliste")) {
        let o = (84.0, 224.0);
        let mut m = Vec::new();
        m.extend(at(tx, eng, nav, p, "Status bar", wp(o, 180.0, 12.0), (0.0, 0.0), None));
        m.extend(at(tx, eng, nav, p, "Top app bar", wp(o, 180.0, 52.0), (0.0, 0.0), Some("Einkauf")));
        m.extend(at(tx, eng, ctl, p, "Search bar", wp(o, 180.0, 108.0), (328.0 * PX, 40.0 * PX), None));
        for k in 0..4 {
            m.extend(at(tx, eng, mc, p, "List item with icon", wp(o, 180.0, 164.0 + 56.0 * k as f64), (0.0, 0.0), None));
        }
        m.extend(at(tx, eng, nav, p, "Bottom navigation", wp(o, 180.0, 612.0), (72.0, 56.0 * PX), None));
        let _ = structure::add_members(tx, eng, sc, &m, None);
    }
    // screen 2: a form
    if let Some(sc) = at(tx, eng, mc, p, "Mobile screen", (230.0, 160.0), (0.0, 0.0), Some("Anmelden")) {
        let o = (194.0, 224.0);
        let mut m = Vec::new();
        m.extend(at(tx, eng, nav, p, "Status bar", wp(o, 180.0, 12.0), (0.0, 0.0), None));
        m.extend(at(tx, eng, txt, p, "Title", wp(o, 180.0, 72.0), (0.0, 0.0), Some("Anmelden")));
        for (y, lab, t) in [(140.0, "E-Mail", "name@beispiel.de"), (220.0, "Kennwort", "••••••••")] {
            if let Some(f) = at(tx, eng, txt, p, "Form field", wp(o, 180.0, y), (320.0 * PX, 64.0 * PX), Some(t)) {
                part_text(tx, f, 0, lab);
                m.push(f);
            }
        }
        m.extend(at(tx, eng, ctl, p, "Toggle switch", wp(o, 42.0, 280.0), (0.0, 0.0), Some("Angemeldet bleiben")));
        if let Some(b) = at(tx, eng, ctl, p, "Button", wp(o, 180.0, 340.0), (320.0 * PX, 44.0 * PX), Some("Anmelden")) {
            run_action(tx, eng, b, "Look1");
            m.push(b);
        }
        m.extend(at(tx, eng, txt, p, "Text link", wp(o, 180.0, 392.0), (320.0 * PX, 20.0 * PX), Some("Kennwort vergessen?")));
        m.extend(at(tx, eng, nav, p, "Bottom navigation", wp(o, 180.0, 612.0), (72.0, 56.0 * PX), None));
        let _ = structure::add_members(tx, eng, sc, &m, None);
    }
    // a phone with a product
    if let Some(ph) = at(tx, eng, mm, p, "Mobile phone", (340.0, 150.0), (0.0, 0.0), Some("Produkt")) {
        let o = (340.0 - 36.0, 150.0 + 78.0 - 14.0);
        let mut m = Vec::new();
        m.extend(at(tx, eng, nav, p, "Status bar", wp(o, 180.0, 12.0), (0.0, 0.0), None));
        if let Some(t) = at(tx, eng, nav, p, "Tabs", wp(o, 180.0, 44.0), (0.0, 0.0), None) {
            prop_num(tx, eng, t, "Count", 3.0);
            m.push(t);
        }
        m.extend(at(tx, eng, mm, p, "Carousel", wp(o, 180.0, 172.0), (0.0, 0.0), None));
        m.extend(at(tx, eng, txt, p, "Title", wp(o, 180.0, 300.0), (320.0 * PX, 32.0 * PX), Some("Wanderschuh")));
        m.extend(at(tx, eng, txt, p, "Rating", wp(o, 80.0, 336.0), (0.0, 0.0), None));
        m.extend(at(tx, eng, txt, p, "Paragraph", wp(o, 180.0, 400.0), (320.0 * PX, 80.0 * PX), None));
        if let Some(b) = at(tx, eng, ctl, p, "Button", wp(o, 180.0, 480.0), (320.0 * PX, 44.0 * PX), Some("In den Warenkorb")) {
            run_action(tx, eng, b, "Look1");
            m.push(b);
        }
        let _ = structure::add_members(tx, eng, ph, &m, None);
    }
}

fn page_sitemap(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef) {
    label(tx, st, p, (210.0, 290.0), (400.0, 6.0), "JD39 Probeblatt 6: eine kleine Websiteübersicht (SH-261 und SH-262)");
    let (Some(c), Some(sm), Some(conn)) = (find(docs, "web_concept"), find(docs, "web_sitemap"), find(docs, "connectors")) else { return };
    // connection points: 0 bottom, 1 right, 2 top, 3 left
    let home = at(tx, eng, c, p, "Home page", (210.0, 250.0), (0.0, 0.0), None);
    let kids = [("Page group", "Produkte", 90.0), ("Site page", "Service", 170.0), ("Site page", "Über uns", 250.0), ("Form page", "Kontakt", 330.0)];
    let mut level2 = Vec::new();
    for (nu, t, x) in kids {
        level2.push(at(tx, eng, c, p, nu, (x, 195.0), (0.0, 0.0), Some(t)));
    }
    if let Some(h) = home {
        for k in level2.iter().flatten() {
            connect(tx, eng, conn, p, "Dynamic connector", (h, 0), (*k, 2), None);
        }
    }
    if let Some(Some(svc)) = level2.get(1) {
        for (t, x) in [("FAQ", 150.0), ("Downloads", 190.0)] {
            if let Some(k) = at(tx, eng, c, p, "Site page", (x, 140.0), (0.0, 0.0), Some(t)) {
                connect(tx, eng, conn, p, "Dynamic connector", (*svc, 0), (k, 2), None);
            }
        }
    }
    if let (Some(Some(form)), Some(db)) = (level2.get(3), at(tx, eng, sm, p, "Database", (330.0, 140.0), (0.0, 0.0), Some("Kunden"))) {
        connect(tx, eng, c, p, "Two-way data flow", (*form, 0), (db, 2), None);
    }
    if let (Some(Some(prod)), Some(db)) = (level2.first(), at(tx, eng, sm, p, "Database", (90.0, 140.0), (0.0, 0.0), Some("Produkte"))) {
        connect(tx, eng, c, p, "One-way data flow", (db, 2), (*prod, 0), Some("Katalog"));
    }
    let mut x = 40.0;
    for (nu, t) in [("HTML page", "index.html"), ("Bitmap graphic", "logo.png"), ("Style sheet", "style.css"), ("Web site", "www.beispiel.de"), ("Search page", "suche")] {
        at(tx, eng, sm, p, nu, (x, 70.0), (0.0, 0.0), Some(t));
        x += 30.0;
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

/// diagramiotest --write-jd39-probe DIR
pub fn probe(dir: &str) -> i32 {
    let Some(mut doc) = probe_doc() else { return 1 };
    let mut ok = crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd39.vsdx"));
    let pages: Vec<PageRef> = doc.pages().collect();
    for (k, &pg) in pages.iter().enumerate() {
        ok &= render_page(&mut doc, pg, &format!("{dir}/probeblatt-jd39-{}.png", k + 1), 150.0);
    }
    if ok { 0 } else { 1 }
}

// ---------------------------------------------------------------- the checks (stencils/wireframe)

/// diagramiotest --check --only stencils/wireframe
pub fn run(h: &mut H) {
    use diagram_core::instance::{MasterTexts, StencilTexts};
    for folder in FOLDERS {
        for m in [Measure::Metric, Measure::Us] {
            let tag = format!("stencils/wireframe/{folder}/{}", if m == Measure::Us { "us" } else { "metric" });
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
            let want = if folder.starts_with("web_") { "website" } else { "wireframe" };
            h.check(&format!("{tag}/masters"), n > 0 && five && st.category == want && st.names.iter().all(|x| !x.is_empty()), format!("{n} masters, five languages {five}, category {} (want {want})", st.category));
            let (cells, written, bad) = crate::stencil_shapes::engine_state(&doc);
            let bad: Vec<String> = bad.into_iter().filter(|b| !crate::stencil_plans::env_dependent(b)).collect();
            h.check(&format!("{tag}/engine"), bad.is_empty() && written == 0, format!("{cells} formula cells, {written} changed, kept {bad:?}"));
        }
    }
    let docs = all_built();
    if docs.iter().filter(|(f, _)| FOLDERS.contains(f)).count() != FOLDERS.len() {
        return;
    }
    drop_all(h, &docs);
    copies(h, &docs);
    actions(h, &docs);
    behaviour(h, &docs);
}

// ---------------------------------------------------------------- behaviour

pub(crate) fn lang_of(code: &str) -> usize {
    diagram_core::instance::lang_index(code).unwrap_or(0)
}

// an instance of `nu` dropped in language `lang` at p (mm)
pub(crate) fn drop_lang(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, p: (f64, f64), lang: usize) -> Option<ShapeRef> {
    let m = src.masters().find(|&m| diagram_core::instance::MasterTexts::of(src, m).name_u == nu)?;
    let local = diagram_core::instance::import_master(tx, src, m).ok()?;
    let s = diagram_core::instance::place(tx, page, local, p.0 * MM, p.1 * MM, lang).ok()?;
    recalc(tx, eng, s);
    Some(s)
}

// the shape and every shape inside it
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

fn value(doc: &Document, sheet: SheetRef, sec: Option<(&str, u32)>, row: Option<RowKey>, n: &str) -> String {
    match crate::stencils::cell(doc, sheet, sec, row, n).map(|c| c.value) {
        Some(Value::Num(x)) => format!("{x:.6}"),
        Some(Value::Text(t)) => String::from(doc.str(t)),
        _ => String::new(),
    }
}

pub(crate) fn num(doc: &Document, s: ShapeRef, sec: Option<(&str, u32)>, row: Option<RowKey>, n: &str) -> f64 {
    match crate::stencils::cell(doc, SheetRef::Shape(s), sec, row, n).map(|c| c.value) {
        Some(Value::Num(x)) => x,
        _ => f64::NAN,
    }
}

// what the shape shows: size, place, colours, lines, text style and every geometry section's switches of
// the shape and its parts (not its shape data: an action that only writes data changes nothing seen)
pub(crate) fn fingerprint(doc: &Document, s: ShapeRef) -> String {
    let mut out = String::new();
    for c in tree(doc, s) {
        let sheet = SheetRef::Shape(c);
        for n in ["Width", "Height", "PinX", "PinY", "FillForegnd", "LineColor", "LineWeight", "LinePattern", "FillPattern", "HideText", "TxtPinX", "TxtPinY"] {
            out.push_str(&value(doc, sheet, None, None, n));
            out.push('|');
        }
        for n in ["Color", "Style", "Size"] {
            out.push_str(&value(doc, sheet, Some(("Character", 0)), Some(RowKey::Index(0)), n));
            out.push('|');
        }
        for sk in doc.geometry(sheet) {
            for n in ["NoShow", "NoFill", "NoLine"] {
                out.push_str(&value(doc, sheet, Some(("Geometry", sk.index)), None, n));
                out.push('|');
            }
        }
        out.push_str(&diagram_core::field::plain(doc, c));
        out.push('#');
    }
    out
}

// the Actions rows of a shape: (name, FlyoutChild, Checked, Disabled)
pub(crate) fn action_rows(doc: &Document, s: ShapeRef) -> Vec<(String, bool, bool, bool)> {
    let Some(sec) = doc.sym("Actions") else { return Vec::new() };
    doc.section_rows(SheetRef::Shape(s), SecKey::one(sec))
        .into_iter()
        .filter_map(|r| match r.key() {
            RowKey::Named(n) => Some((String::from(doc.str(n)), r.flag("FlyoutChild"), r.flag("Checked"), r.flag("Disabled"))),
            RowKey::Index(_) => None,
        })
        .collect()
}

// a master that is in a mobile and a web stencil is a copy: dropped, it shows the same and has the same
// names (the build tool gives every stencil's masters UniqueIDs of their own)
fn copies(h: &mut H, docs: &[(&str, Document)]) {
    use alloc::collections::BTreeMap;
    let shown = |src: &Document, nu: &str| -> Option<String> {
        let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
        let page = add_page(&mut doc, true, "copy", 420.0, 297.0)?;
        let mut tx = doc.transaction("drop");
        let mut eng = Engine::new();
        let s = drop_lang(&mut tx, &mut eng, src, page, nu, (200.0, 150.0), 0)?;
        let _ = tx.commit();
        let m = src.masters().find(|&m| diagram_core::instance::MasterTexts::of(src, m).name_u == nu)?;
        let t = diagram_core::instance::MasterTexts::of(src, m);
        Some(format!("{}{:?}{:?}", fingerprint(&doc, s), t.names, t.prompts))
    };
    let mut seen: BTreeMap<String, (String, &str)> = BTreeMap::new();
    let (mut shared, mut bad) = (0usize, Vec::new());
    for (folder, src) in docs.iter().filter(|(f, _)| FOLDERS.contains(f)) {
        for m in src.masters() {
            let nu = diagram_core::instance::MasterTexts::of(src, m).name_u;
            let Some(print) = shown(src, &nu) else {
                bad.push(format!("{nu}: no drop"));
                continue;
            };
            match seen.get(&nu) {
                Some((p, f)) if *p != print => bad.push(format!("{nu} in {f} and {folder}")),
                Some(_) => shared += 1,
                None => {
                    seen.insert(nu, (print, folder));
                }
            }
        }
    }
    h.check("stencils/wireframe/copies", bad.is_empty() && shared > 0, format!("{} NameU, {shared} copies alike, differing {bad:?}", seen.len()));
}

// every Actions row that is not a list's parent, not disabled and not already checked changes what the
// shape shows (run as the context menu does; each on a fresh drop)
fn actions(h: &mut H, docs: &[(&str, Document)]) {
    actions_of(h, docs, &FOLDERS, "stencils/wireframe/actions", 100);
}

/// (JD42) the same for the stencils `folders`: every Actions row changes what the shape shows; at least
/// `least` rows run
pub(crate) fn actions_of(h: &mut H, docs: &[(&str, Document)], folders: &[&str], tag: &str, least: usize) {
    let (mut run, mut bad) = (0usize, Vec::new());
    for (folder, src) in docs.iter().filter(|(f, _)| folders.contains(f)) {
        for m in src.masters() {
            let nu = diagram_core::instance::MasterTexts::of(src, m).name_u;
            let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
            let Some(page) = add_page(&mut doc, true, "actions", 420.0, 297.0) else { return };
            let s = {
                let mut tx = doc.transaction("drop");
                let mut eng = Engine::new();
                let s = drop_lang(&mut tx, &mut eng, src, page, &nu, (200.0, 150.0), 0);
                let _ = tx.commit();
                s
            };
            let Some(s) = s else {
                bad.push(format!("{folder}/{nu}: no drop"));
                continue;
            };
            let rows = action_rows(&doc, s);
            let before = fingerprint(&doc, s);
            for (k, (name, child, checked, disabled)) in rows.iter().enumerate() {
                let parent = !child && rows.get(k + 1).is_some_and(|r| r.1);
                if parent || *disabled || (*child && *checked) {
                    continue;
                }
                let mut d = doc.clone();
                let mut tx = d.transaction("action");
                let mut eng = Engine::new();
                run_action(&mut tx, &mut eng, s, name);
                let sheets: Vec<SheetRef> = tree(tx.doc(), s).into_iter().map(SheetRef::Shape).collect();
                let _ = eng.recalc(&mut tx, &sheets);
                let _ = tx.commit();
                run += 1;
                if fingerprint(&d, s) == before {
                    bad.push(format!("{folder}/{nu}/{name}"));
                }
            }
        }
    }
    h.check(tag, bad.is_empty() && run > least, format!("{run} rows run, without a visible change {bad:?}"));
}

// the mechanics: bars grow with their count, frames take the usual sizes and turn, sliders and the
// accordion follow their values, containers hold their members
fn behaviour(h: &mut H, docs: &[(&str, Document)]) {
    let (Some(nav), Some(mc), Some(ctl), Some(wc)) = (find(docs, "wf_web_nav"), find(docs, "wf_mobile_containers"), find(docs, "wf_web_controls"), find(docs, "wf_web_containers")) else { return };
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = add_page(&mut doc, true, "behaviour", 841.0, 594.0) else { return };
    let mut eng = Engine::new();
    let mut tx = doc.transaction("behaviour");
    let fr = lang_of("fr");
    // tabs: 6 of 100 px, the sixth shown, the seventh not; the labels in French
    if let Some(t) = drop_lang(&mut tx, &mut eng, nav, page, "Tabs", (200.0, 500.0), fr) {
        prop_num(&mut tx, &mut eng, t, "Count", 6.0);
        let ch = crate::stencil_business::children(tx.doc(), t);
        let w = num(tx.doc(), t, None, None, "Width") / MM / PX;
        let shown = |k: usize| ch.get(k).is_some_and(|&c| num(tx.doc(), c, None, None, "HideText") == 0.0);
        let first = ch.first().map(|&c| diagram_core::field::plain(tx.doc(), c)).unwrap_or_default();
        h.check("stencils/wireframe/bars", (w - 600.0).abs() < 1e-6 && shown(5) && !shown(6) && first == "Aperçu", format!("width {w} px (want 600), tab 6 shown {}, tab 7 shown {}, tab 1 {first:?}", shown(5), shown(6)));
    }
    // a phone screen: 320 x 480, then landscape; a container of a fixed size
    if let Some(sc) = drop_lang(&mut tx, &mut eng, mc, page, "Mobile screen", (100.0, 300.0), 0) {
        let px = |tx: &Transaction, n: &str| num(tx.doc(), sc, None, None, n) / MM / PX;
        let near = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6;
        let start = (px(&tx, "Width"), px(&tx, "Height"));
        run_action(&mut tx, &mut eng, sc, "Size0");
        let small = (px(&tx, "Width"), px(&tx, "Height"));
        run_action(&mut tx, &mut eng, sc, "Landscape");
        let turned = (px(&tx, "Width"), px(&tx, "Height"));
        let checked = action_rows(tx.doc(), sc).iter().any(|r| r.0 == "Size0" && r.2);
        let resize = num(tx.doc(), sc, Some(("User", 0)), crate::stencils::named(tx.doc(), "msvSDContainerResize"), "Value");
        h.check(
            "stencils/wireframe/frames",
            near(start, (360.0, 640.0)) && near(small, (320.0, 480.0)) && near(turned, (480.0, 320.0)) && checked && resize == 0.0 && structure::kind(tx.doc(), sc) == Some(structure::Kind::Container),
            format!("{start:?} -> Size0 {small:?} -> landscape {turned:?}, Size0 still checked {checked}, resize {resize}"),
        );
        // a button dropped on the screen becomes its member (as dropping in the app does)
        if let Some(b) = drop_lang(&mut tx, &mut eng, ctl, page, "Button", (100.0, 300.0), 0) {
            let _ = structure::settle(&mut tx, &mut eng, Owner::Page(page), &[b], true);
            let member = structure::members(tx.doc(), sc).contains(&b);
            h.check("stencils/wireframe/frames/member", member, format!("button a member of the screen: {member}"));
        }
    }
    // the browser: its bar is the container's heading
    if let Some(b) = drop_lang(&mut tx, &mut eng, wc, page, "Web browser", (500.0, 400.0), 0) {
        let head = num(tx.doc(), b, Some(("User", 0)), crate::stencils::named(tx.doc(), "JFD_HeadingSize"), "Value") / MM / PX;
        h.check("stencils/wireframe/browser", (head - 76.0).abs() < 1e-6 && structure::kind(tx.doc(), b) == Some(structure::Kind::Container), format!("heading {head} px (want 76)"));
    }
    // a slider at 25: the knob a quarter along the track
    if let Some(s) = drop_lang(&mut tx, &mut eng, ctl, page, "Slider", (300.0, 100.0), 0) {
        prop_num(&mut tx, &mut eng, s, "Value", 25.0);
        let x = num(tx.doc(), s, Some(("User", 0)), crate::stencils::named(tx.doc(), "X"), "Value") / MM / PX;
        h.check("stencils/wireframe/slider", (x - (8.0 + 224.0 * 0.25)).abs() < 1e-6, format!("knob at {x} px (want 64)"));
    }
    // the accordion with section 2 open: 4 x 40 px + 96 px, section 3 below the content
    if let Some(a) = drop_lang(&mut tx, &mut eng, nav, page, "Accordion", (600.0, 200.0), 0) {
        run_action(&mut tx, &mut eng, a, "Open2");
        let ht = num(tx.doc(), a, None, None, "Height") / MM / PX;
        let ch = crate::stencil_business::children(tx.doc(), a);
        let y3 = ch.get(2).map_or(f64::NAN, |&c| num(tx.doc(), c, None, None, "PinY") / MM / PX);
        h.check("stencils/wireframe/accordion", (ht - 256.0).abs() < 1e-6 && (y3 - (256.0 - 2.0 * 40.0 - 96.0 - 20.0)).abs() < 1e-6, format!("height {ht} px (want 256), section 3 at {y3} px (want 60)"));
    }
    let _ = tx.commit();
}

// every master dropped in French on a page and recalculated: no error values, nothing kept
fn drop_all(h: &mut H, docs: &[(&str, Document)]) {
    drop_all_of(h, docs, &FOLDERS, "stencils/wireframe/drop");
}

/// (JD42) every master of the stencils `folders` dropped in French on one page: placed, recalculated
/// without kept formulas, no error values
pub(crate) fn drop_all_of(h: &mut H, docs: &[(&str, Document)], folders: &[&str], tag: &str) {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = add_page(&mut doc, true, "drop", 841.0, 594.0) else { return };
    let fr = diagram_core::instance::lang_index("fr").unwrap_or(0);
    let mut tx = doc.transaction("drop");
    let mut eng = Engine::new();
    let (mut placed, mut kept, mut fail, mut want) = (0usize, 0usize, String::new(), 0usize);
    for (k, (_, src)) in docs.iter().enumerate().filter(|(_, (f, _))| folders.contains(f)) {
        want += src.masters().count();
        for (i, m) in src.masters().enumerate() {
            let nu = diagram_core::instance::MasterTexts::of(src, m).name_u;
            let p = (20.0 + 30.0 * (i % 25) as f64, 20.0 + 36.0 * k as f64);
            match diagram_core::instance::import_master(&mut tx, src, m).and_then(|local| diagram_core::instance::place(&mut tx, page, local, p.0 * MM, p.1 * MM, fr)) {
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
    let bad: Vec<String> = bad.into_iter().filter(|b| !crate::stencil_plans::env_dependent(b)).collect();
    h.check(tag, fail.is_empty() && placed == want && kept == 0 && bad.is_empty(), format!("{placed} instances of {want}, recalc kept {kept}, errors {bad:?}{fail}"));
}

// ---------------------------------------------------------------- the Visio counter-check

// every master of the fifteen stencils, a page per stencil (A3 landscape at 1:1): the shapes in rows by
// the size each instance really has
fn all_shapes_doc(docs: &[(&'static str, Document)]) -> Option<(Document, bool)> {
    all_shapes_of(docs, &FOLDERS)
}

/// (JD42) every master of the stencils `folders`, a page per stencil
pub(crate) fn all_shapes_of(docs: &[(&'static str, Document)], folders: &[&str]) -> Option<(Document, bool)> {
    let mut ok = true;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let mut eng = Engine::new();
    let mut pages = Vec::new();
    for (k, (folder, src)) in docs.iter().filter(|(f, _)| folders.contains(f)).enumerate() {
        let title = String::from(diagram_core::instance::StencilTexts::of(src).name(0));
        pages.push((add_page(&mut doc, k == 0, &title, 420.0, 297.0)?, title, *folder));
    }
    netlab(&mut doc);
    for ((_, src), (page, title, folder)) in docs.iter().filter(|(f, _)| folders.contains(f)).zip(pages) {
        let mut tx = doc.transaction("Alle Shapes");
        let _ = tx.rename_page(page, &title, folder);
        let (mut x, mut y, mut row_h) = (10.0, 287.0, 0.0f64);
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
            let bb = structure::shape_box(tx.doc(), s);
            let (w, h) = ((bb[2] - bb[0]) / MM, (bb[3] - bb[1]) / MM);
            if x + w > 410.0 && x > 10.0 {
                x = 10.0;
                y -= row_h + 12.0;
                row_h = 0.0;
            }
            let d = [(x - bb[0] / MM) * MM, (y - h - bb[1] / MM) * MM];
            let _ = diagram_core::ops::move_shapes(&mut tx, &mut eng, &[s], d);
            recalc(&mut tx, &mut eng, s);
            x += w + 10.0;
            row_h = row_h.max(h);
        }
        let _ = tx.commit();
    }
    Some((doc, ok))
}

/// diagramiotest --write-jd39-gegenprobe DIR: the files for the Visio counter-check of JD39 --
/// schablonen/: the fifteen stencils, metric and US; vorlagen/: the four templates (both measures,
/// blank and with their starters) and a drawing made in German from each starter;
/// JD39-Probeblatt.vsdx; JD39-Alle-Shapes.vsdx (a page per stencil); each with <name>-erwartet.tsv
/// (the texts JFDiagrammer shows) and a PNG of every page
pub fn gegenprobe(dir: &str) -> i32 {
    const TEMPLATES: [&str; 4] = ["wireframe_web", "wireframe_mobile", "website_map", "website_concept"];
    let mut ok = true;
    let _ = plat::fs::mkdir_private(&format!("{dir}/schablonen"));
    let _ = plat::fs::mkdir_private(&format!("{dir}/vorlagen"));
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
                ok &= save_all(&mut doc, &format!("JD39-{folder}-{starter}"));
            }
        }
    }
    match probe_doc() {
        Some(mut doc) => ok &= save_all(&mut doc, "JD39-Probeblatt"),
        None => ok = false,
    }
    let docs = all_built();
    match all_shapes_doc(&docs) {
        Some((mut doc, good)) => {
            ok &= good;
            ok &= save_all(&mut doc, "JD39-Alle-Shapes");
        }
        None => ok = false,
    }
    if ok { 0 } else { 1 }
}
