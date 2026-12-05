// stencil_3d -- (JD37) the 3-D and perspective stencils: 3-D blocks (SH-001), perspective blocks with
// their vanishing point (SH-005), the 3-D department, workflow and network symbols; own sources only
//
//   diagramiotest --write-jd37-overview DIR   <folder>-alle.png and -alle-kontrast.png of each
//   diagramiotest --write-jd37-probe DIR      probeblatt-jd37.vsdx and a PNG per page: blocks with a
//                       changed depth and direction, perspective blocks on a vanishing point that is
//                       moved, department and workflow symbols, 3-D network devices, a small network;
//                       the same in NetLab and Kontrast

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::glue::{self, End, Target};
use diagram_core::render::Options;
use diagram_core::{pointglue, CellAddr, DocKind, Document, Owner, PageRef, RowKey, SecKey, ShapeRef, SheetRef, Transaction, Unit, Value};
use diagram_io::stencil;
use diagram_io::vsdx::{self, Measure};
use diagram_view::export::raster;
use diagram_view::PageView;

use crate::stencil_structs::{none, put, set_single};
use crate::templates::files_of;
use crate::{out, H};

const MM: f64 = 1.0 / 25.4;

/// the stencils of JD37 (folder names)
pub(crate) const FOLDERS: [&str; 12] = [
    "blocks_3d",
    "blocks_perspective",
    "departments_3d",
    "workflow_objects_3d",
    "workflow_steps_3d",
    "net_peripherals_3d",
    "net_symbols_3d",
    "net_computers_3d",
    "net_detailed_3d",
    "net_locations_3d",
    "net_servers_3d",
    "rack_servers_3d",
];

/// stencil `folder` built (metric)
pub(crate) fn built(folder: &'static str) -> Result<Document, String> {
    stencil::build(&files_of("stencils", folder), Measure::Metric).map(|b| b.doc).map_err(|e| format!("stencils/{folder}/{e}"))
}

/// diagramiotest --write-jd37-overview DIR
pub fn overview(dir: &str) -> i32 {
    let mut ok = true;
    for f in FOLDERS {
        if files_of("stencils", f)("stencil.txt").is_some() {
            ok &= crate::stencil_overview::write(dir, f);
        }
    }
    if ok { 0 } else { 1 }
}

// ---------------------------------------------------------------- helpers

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

// an instance of `nu` with its pin at p (mm), w x h mm (0: the master's)
fn at(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, p: (f64, f64), size: (f64, f64), text: Option<&str>) -> Option<ShapeRef> {
    let s = put(tx, src, page, nu, p, size, text, &none);
    if s.is_none() {
        out(&format!("error: no master {nu}\n"));
    }
    let s = s?;
    recalc(tx, eng, s);
    Some(s)
}

fn label(tx: &mut Transaction, st: &Document, page: PageRef, p: (f64, f64), size: (f64, f64), t: &str) -> Option<ShapeRef> {
    put(tx, st, page, "Text box", p, size, Some(t), &none)
}

// a control point of `s` moved to a page point (mm) as a drag does
fn drag_control(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, row: &str, p: (f64, f64)) {
    let rk = RowKey::Named(tx.intern(row));
    let _ = diagram_core::ops::set_control(tx, eng, s, rk, [p.0 * MM, p.1 * MM]);
    recalc(tx, eng, s);
}

// the shape's control point `row` glued to connection point 1 of `to`
fn glue_control(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, row: &str, to: ShapeRef) -> bool {
    let rk = RowKey::Named(tx.intern(row));
    let Some(p) = glue::connection_points(tx.doc(), to).into_iter().find(|c| c.row == 0).map(|c| c.at) else { return false };
    let ok = pointglue::glue_control(tx, eng, s, rk, p, Target::Point { shape: to, row: 0 }).is_ok();
    recalc(tx, eng, s);
    ok
}

// the shape moved to a pin (mm), with everything that follows it
fn move_to(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, p: (f64, f64)) {
    set_single(tx, SheetRef::Shape(s), "PinX", p.0 * MM, Some(Unit::Millimeters));
    set_single(tx, SheetRef::Shape(s), "PinY", p.1 * MM, Some(Unit::Millimeters));
    let _ = eng.recalc(tx, &[SheetRef::Shape(s)]);
    let page = s.owner;
    let followers = pointglue::followers(tx.doc(), page, &[s]);
    for f in followers {
        recalc(tx, eng, f);
    }
}

fn prop_num(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, row: &str, v: f64) {
    let a = CellAddr::row(SecKey::one(tx.intern("Property")), RowKey::Named(tx.intern(row)), tx.intern("Value"));
    let _ = tx.set_constant(SheetRef::Shape(s), &a, Value::Num(v), None);
    recalc(tx, eng, s);
}

// a connector of master `nu` between two shapes, glued to the whole shapes and routed
fn link(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, a: ShapeRef, b: ShapeRef) -> Option<ShapeRef> {
    let pin = |doc: &Document, s: ShapeRef| -> [f64; 2] {
        let n = |c: &str| doc.sym(c).and_then(|y| doc.resolve(SheetRef::Shape(s), &CellAddr::single(y)).num()).unwrap_or(0.0);
        [n("PinX"), n("PinY")]
    };
    let (pa, pb) = (pin(tx.doc(), a), pin(tx.doc(), b));
    let w = put(tx, src, page, nu, ((pa[0] + pb[0]) * 0.5 / MM, (pa[1] + pb[1]) * 0.5 / MM), (0.0, 0.0), None, &none)?;
    recalc(tx, eng, w);
    glue::glue(tx, eng, w, End::Begin, pa, Target::Shape(a)).ok()?;
    glue::glue(tx, eng, w, End::End, pb, Target::Shape(b)).ok()?;
    glue::update(tx, eng, &[w]).ok()?;
    recalc(tx, eng, w);
    Some(w)
}

// a design on every page (Visio colours a page without a theme of its own with its default theme)
fn design(doc: &mut Document, id: u32, variant: u32) {
    use diagram_core::design::apply::{self as design_apply, Scope};
    use diagram_core::design::catalog;
    let Some(d) = catalog::all().into_iter().find(|d| d.id == id) else { return };
    let mut tx = doc.transaction("design");
    let mut eng = Engine::new();
    if design_apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), Scope::All, variant).is_ok() {
        let _ = tx.commit();
    }
}

fn find<'d>(docs: &'d [(&str, Document)], f: &str) -> Option<&'d Document> {
    docs.iter().find(|(n, _)| *n == f).map(|(_, d)| d)
}

fn all_built() -> Vec<(&'static str, Document)> {
    let mut v = Vec::new();
    for f in FOLDERS {
        if files_of("stencils", f)("stencil.txt").is_none() {
            continue;
        }
        match built(f) {
            Ok(d) => v.push((f, d)),
            Err(e) => out(&format!("error: {e}\n")),
        }
    }
    for f in ["blocks", "connectors", "net_symbols", "net_peripherals", "net_computers", "net_locations"] {
        match crate::stencil_business::built(f) {
            Ok(d) => v.push((f, d)),
            Err(e) => out(&format!("error: {e}\n")),
        }
    }
    v
}

// ---------------------------------------------------------------- the probe sheet

// page 1: 3-D blocks; their depth and direction changed at the control point
fn page_blocks(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef, title: &str) {
    label(tx, st, p, (148.0, 203.0), (280.0, 6.0), title);
    let Some(b) = find(docs, "blocks_3d") else { return };
    label(tx, st, p, (148.0, 193.0), (280.0, 5.0), "3D-Blöcke (SH-001): Tiefe und Richtung am gelben Steuerpunkt (Mitte der hinteren Fläche)");
    // the masters as they come, then the same with other depths and directions
    let row1 = ["Square block", "Circle", "Arrow right", "Arrow up", "Double arrow left/right", "90 degree 1", "Frame"];
    for (i, nu) in row1.iter().enumerate() {
        at(tx, eng, b, p, nu, (24.0 + 40.0 * i as f64, 165.0), (0.0, 0.0), None);
    }
    // (dx, dy) of the depth vector in mm: down-left, up-left, down-right, long up-right
    let turns: [(f64, f64); 7] = [(-8.0, -6.0), (-6.0, 8.0), (8.0, -6.0), (-7.0, 7.0), (5.0, 10.0), (-8.0, -8.0), (10.0, 4.0)];
    for (i, nu) in row1.iter().enumerate() {
        let c = (24.0 + 40.0 * i as f64, 120.0);
        if let Some(s) = at(tx, eng, b, p, nu, c, (0.0, 0.0), None) {
            let d = turns[i];
            drag_control(tx, eng, s, "Depth", (c.0 + d.0 * 0.5, c.1 + d.1 * 0.5));
        }
    }
    label(tx, st, p, (148.0, 96.0), (280.0, 5.0), "oben: wie abgelegt; Mitte: Tiefe und Richtung gezogen; unten: eine Blockgrafik");
    // a small block graphic: three blocks with open arrows between them
    let ys = 62.0;
    if let Some(s) = at(tx, eng, b, p, "Square block", (40.0, ys), (36.0, 30.0), Some("Planen")) {
        let _ = s;
    }
    at(tx, eng, b, p, "Arrow right, open", (78.0, ys - 2.0), (30.0, 18.0), None);
    at(tx, eng, b, p, "Square block", (116.0, ys), (36.0, 30.0), Some("Bauen"));
    at(tx, eng, b, p, "Arrow right, open", (154.0, ys - 2.0), (30.0, 18.0), None);
    at(tx, eng, b, p, "Square block", (192.0, ys), (36.0, 30.0), Some("Prüfen"));
    at(tx, eng, b, p, "Horizontal bar", (116.0, 30.0), (190.0, 14.0), Some("Gemeinsame Basis"));
    at(tx, eng, b, p, "Vertical bar", (245.0, 48.0), (14.0, 60.0), None);
}

// page 2: perspective blocks glued to one vanishing point; the point moved, a depth changed
fn page_perspective(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef, title: &str) {
    label(tx, st, p, (148.0, 203.0), (280.0, 6.0), title);
    let Some(b) = find(docs, "blocks_perspective") else { return };
    label(tx, st, p, (148.0, 193.0), (280.0, 5.0), "Perspektivische Blöcke (SH-005): alle kleben am Fluchtpunkt (Kreuz, wird nicht gedruckt); links wie abgelegt, rechts der Fluchtpunkt nach rechts unten verschoben und die Tiefe des Zylinders auf 45 %");
    for (side, moved) in [(0.0, None), (148.0, Some((148.0 + 128.0, 22.0)))] {
        let Some(v) = at(tx, eng, b, p, "Vanishing point", (side + 74.0, 176.0), (0.0, 0.0), None) else { continue };
        let items: [(&str, (f64, f64), (f64, f64), Option<&str>); 7] = [
            ("Block", (24.0, 138.0), (30.0, 18.0), Some("Ziel")),
            ("Arrow right", (66.0, 138.0), (26.0, 14.0), None),
            ("Block", (108.0, 138.0), (30.0, 18.0), Some("Weg")),
            ("Circle", (30.0, 94.0), (20.0, 20.0), None),
            ("Hole", (74.0, 94.0), (26.0, 16.0), None),
            ("Wireframe block 2", (118.0, 94.0), (26.0, 16.0), None),
            ("Flat block", (74.0, 40.0), (120.0, 6.0), Some("Plattform")),
        ];
        for (nu, c, sz, t) in items {
            if let Some(s) = at(tx, eng, b, p, nu, (side + c.0, c.1), sz, t) {
                glue_control(tx, eng, s, "VanishingPoint", v);
                if nu == "Circle" && moved.is_some() {
                    prop_num(tx, eng, s, "Depth", 45.0);
                }
            }
        }
        if let Some(m) = moved {
            move_to(tx, eng, v, m);
        }
    }
}

// page 3: 3-D symbols: departments, workflow objects and steps, network devices
fn page_symbols(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef, title: &str) {
    label(tx, st, p, (148.0, 203.0), (280.0, 6.0), title);
    let rows: [(&str, &str, &[&str]); 3] = [
        ("Abteilungen 3D (SH-010) · Arbeitsfluss-Objekte 3D (SH-024) · Arbeitsfluss-Schritte 3D (SH-026): je Schablone eine Variantenfarbe", "", &[]),
        ("Netzwerkgeräte 3D (SH-152, SH-157, SH-141, SH-154): Kategorien wie die 2D-Symbole (Netzwerk, Server, Sicherheit, Endgeräte, Standorte)", "", &[]),
        ("", "", &[]),
    ];
    label(tx, st, p, (148.0, 190.0), (280.0, 5.0), rows[0].0);
    let wf: [(&str, &str); 8] = [
        ("departments_3d", "Accounting 3-D"),
        ("departments_3d", "Data center 3-D"),
        ("departments_3d", "Shipping 3-D"),
        ("workflow_objects_3d", "Person 3-D"),
        ("workflow_objects_3d", "Document 3-D"),
        ("workflow_objects_3d", "Box 3-D"),
        ("workflow_steps_3d", "Meeting 3-D"),
        ("workflow_steps_3d", "Phone call 3-D"),
    ];
    for (i, (f, nu)) in wf.iter().enumerate() {
        if let Some(d) = find(docs, f) {
            at(tx, eng, d, p, nu, (22.0 + 36.0 * i as f64, 162.0), (30.0, 22.5), None);
        }
    }
    label(tx, st, p, (148.0, 125.0), (280.0, 5.0), rows[1].0);
    let net: [(&str, &str, &str); 7] = [
        ("net_symbols_3d", "Router 3-D", "Router"),
        ("net_peripherals_3d", "Switch 3-D", "Switch"),
        ("net_peripherals_3d", "Firewall 3-D", "Firewall"),
        ("net_peripherals_3d", "Server 3-D", "Server"),
        ("net_computers_3d", "PC 3-D", "PC"),
        ("net_computers_3d", "Laptop 3-D", "Laptop"),
        ("net_locations_3d", "Cloud 3-D", "Internet"),
    ];
    for (i, (f, nu, t)) in net.iter().enumerate() {
        if let Some(d) = find(docs, f) {
            at(tx, eng, d, p, nu, (24.0 + 41.0 * i as f64, 98.0), (32.0, 24.0), Some(t));
        }
    }
    // the same devices as the 2-D symbols, for comparison
    label(tx, st, p, (148.0, 66.0), (280.0, 5.0), "zum Vergleich die 2D-Symbole (JD13) derselben Geräte, gleiche Shape-Daten");
    let flat: [(&str, &str); 7] = [
        ("net_symbols", "Router"),
        ("net_peripherals", "Switch"),
        ("net_peripherals", "Firewall"),
        ("net_peripherals", "Server"),
        ("net_computers", "PC"),
        ("net_computers", "Laptop"),
        ("net_locations", "Cloud"),
    ];
    for (i, (f, nu)) in flat.iter().enumerate() {
        if let Some(d) = find(docs, f) {
            at(tx, eng, d, p, nu, (24.0 + 41.0 * i as f64, 40.0), (32.0, 24.0), None);
        }
    }
}

// page 4: a small 3-D network: internet, firewall, router, switch, servers and clients
fn page_network(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef, title: &str) {
    label(tx, st, p, (148.0, 203.0), (280.0, 6.0), title);
    let Some(conn) = find(docs, "connectors") else { return };
    let put3 = |tx: &mut Transaction, eng: &mut Engine, f: &str, nu: &str, c: (f64, f64), t: &str| -> Option<ShapeRef> {
        let d = find(docs, f)?;
        at(tx, eng, d, p, nu, c, (32.0, 24.0), Some(t))
    };
    let cloud = put3(tx, eng, "net_locations_3d", "Cloud 3-D", (148.0, 172.0), "Internet");
    let fw = put3(tx, eng, "net_peripherals_3d", "Firewall 3-D", (148.0, 135.0), "Firewall");
    let rt = put3(tx, eng, "net_symbols_3d", "Router 3-D", (148.0, 100.0), "Router");
    let sw = put3(tx, eng, "net_peripherals_3d", "Switch 3-D", (148.0, 66.0), "Switch");
    let s1 = put3(tx, eng, "net_peripherals_3d", "Server 3-D", (60.0, 100.0), "Webserver");
    let s2 = put3(tx, eng, "net_peripherals_3d", "Server 3-D", (60.0, 50.0), "Dateiserver");
    let c1 = put3(tx, eng, "net_computers_3d", "PC 3-D", (110.0, 24.0), "PC-01");
    let c2 = put3(tx, eng, "net_computers_3d", "PC 3-D", (160.0, 24.0), "PC-02");
    let c3 = put3(tx, eng, "net_computers_3d", "Laptop 3-D", (210.0, 24.0), "Laptop-03");
    let pairs = [(cloud, fw), (fw, rt), (rt, sw), (rt, s1), (sw, s2), (sw, c1), (sw, c2), (sw, c3)];
    for (a, b) in pairs {
        if let (Some(a), Some(b)) = (a, b) {
            link(tx, eng, conn, p, "Dynamic connector", a, b);
        }
    }
    label(tx, st, p, (240.0, 120.0), (90.0, 30.0), "Kleines 3D-Netzwerk: Geräte aus den 3D-Schablonen, dynamische Verbinder, Namen unter den Symbolen");
}

/// the probe drawing: blocks, perspective, symbols, network; each in NetLab and in Kontrast
fn probe_doc() -> Option<Document> {
    use diagram_core::design::catalog;
    let docs = all_built();
    let st = crate::stencil_business::built("standard").ok()?;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let names = [
        "3D-Blöcke NetLab",
        "Perspektive NetLab",
        "Symbole NetLab",
        "Netzwerk NetLab",
        "3D-Blöcke Kontrast",
        "Perspektive Kontrast",
        "Symbole Kontrast",
        "Netzwerk Kontrast",
    ];
    let mut pages = Vec::new();
    for (k, name) in names.iter().enumerate() {
        let page = if k == 0 {
            doc.pages().next()?
        } else {
            let mut tx = doc.transaction("page");
            let p = tx.add_page(name, name, false, None).ok()?;
            let _ = tx.commit();
            p
        };
        let mut tx = doc.transaction("page");
        set_single(&mut tx, SheetRef::Page(page), "PageWidth", 297.0 * MM, Some(Unit::Millimeters));
        set_single(&mut tx, SheetRef::Page(page), "PageHeight", 210.0 * MM, Some(Unit::Millimeters));
        let _ = tx.rename_page(page, name, name);
        let _ = tx.commit();
        pages.push(page);
    }
    design(&mut doc, catalog::NETLAB, 0);
    let mut eng = crate::stencil_software::metrics_engine();
    let eng = &mut eng;
    {
        let mut tx = doc.transaction("probe");
        for (half, design_name) in [(0usize, "NetLab"), (4usize, "Kontrast")] {
            page_blocks(&mut tx, eng, &docs, &st, pages[half], &format!("JD37 Probeblatt 1: 3D-Blöcke (Design {design_name})"));
            page_perspective(&mut tx, eng, &docs, &st, pages[half + 1], &format!("JD37 Probeblatt 2: Perspektivische Blöcke (Design {design_name})"));
            page_symbols(&mut tx, eng, &docs, &st, pages[half + 2], &format!("JD37 Probeblatt 3: 3D-Symbole (Design {design_name})"));
            page_network(&mut tx, eng, &docs, &st, pages[half + 3], &format!("JD37 Probeblatt 4: Kleines 3D-Netzwerk (Design {design_name})"));
        }
        let _ = tx.commit();
    }
    // Kontrast on the second half, page by page
    {
        use diagram_core::design::apply::{self as design_apply, Scope};
        if let Some(d) = catalog::all().into_iter().find(|d| d.id == catalog::CONTRAST) {
            for &pg in &pages[4..] {
                let mut tx = doc.transaction("design");
                let mut e = Engine::new();
                if design_apply::apply(&mut tx, &mut e, d.id, &d.theme_xml(), Scope::Page(pg), 0).is_ok() {
                    let _ = tx.commit();
                }
            }
        }
    }
    Some(doc)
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

/// diagramiotest --write-jd37-probe DIR
pub fn probe(dir: &str) -> i32 {
    let Some(mut doc) = probe_doc() else { return 1 };
    let mut ok = crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd37.vsdx"));
    let pages: Vec<PageRef> = doc.pages().collect();
    for (k, &pg) in pages.iter().enumerate() {
        ok &= render_page(&mut doc, pg, &format!("{dir}/probeblatt-jd37-{}.png", k + 1), 130.0);
    }
    if ok { 0 } else { 1 }
}

// ---------------------------------------------------------------- the checks (stencils/3d)

fn category_of(folder: &str) -> &'static str {
    match folder {
        "blocks_3d" | "blocks_perspective" => "general",
        "departments_3d" | "workflow_objects_3d" | "workflow_steps_3d" => "flowchart",
        _ => "network",
    }
}

/// the folders of FOLDERS that are there, and net_room
fn present() -> Vec<&'static str> {
    FOLDERS.iter().copied().chain(core::iter::once("net_room")).filter(|f| files_of("stencils", f)("stencil.txt").is_some()).collect()
}

/// diagramiotest --check --only stencils/3d
pub fn run(h: &mut H) {
    use diagram_core::instance::{MasterTexts, StencilTexts};
    for folder in present() {
        for m in [Measure::Metric, Measure::Us] {
            let tag = format!("stencils/3d/{folder}/{}", if m == Measure::Us { "us" } else { "metric" });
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
            h.check(&format!("{tag}/engine"), bad.is_empty() && written == 0, format!("{cells} formula cells, {written} changed, kept {bad:?}"));
        }
    }
    let mut docs = Vec::new();
    for f in present() {
        match stencil::build(&files_of("stencils", f), Measure::Metric) {
            Ok(b) => docs.push((f, b.doc)),
            Err(e) => h.check(&format!("stencils/3d/{f}"), false, format!("{e}")),
        }
    }
    drop_all(h, &docs);
    if let Some(b) = find(&docs, "blocks_3d") {
        oblique_check(h, b);
    }
    if let Some(b) = find(&docs, "blocks_perspective") {
        perspective_check(h, b);
    }
    tones_check(h, &docs);
    same_data_check(h, &docs);
}

// every master dropped in French and recalculated: no error values, nothing kept
fn drop_all(h: &mut H, docs: &[(&str, Document)]) {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = doc.pages().next() else { return };
    let fr = diagram_core::instance::lang_index("fr").unwrap_or(0);
    let mut tx = doc.transaction("drop");
    let mut eng = Engine::new();
    let (mut placed, mut want, mut kept, mut fail) = (0usize, 0usize, 0usize, String::new());
    for (k, (_, src)) in docs.iter().enumerate() {
        want += src.masters().count();
        for (i, m) in src.masters().enumerate() {
            let nu = diagram_core::instance::MasterTexts::of(src, m).name_u;
            let at = (10.0 + 20.0 * (i % 15) as f64, 20.0 + 30.0 * (k * 3 + i / 15) as f64);
            match diagram_core::instance::import_master(&mut tx, src, m).and_then(|local| diagram_core::instance::place(&mut tx, page, local, at.0 * MM, at.1 * MM, fr)) {
                Ok(s) => {
                    let mut sheets = Vec::new();
                    let mut stack = alloc::vec![s];
                    while let Some(c) = stack.pop() {
                        sheets.push(SheetRef::Shape(c));
                        if let Some(sh) = tx.doc().shape(c) {
                            stack.extend(sh.children());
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
    h.check("stencils/3d/drop", fail.is_empty() && placed == want && kept == 0 && bad.is_empty(), format!("{placed} instances of {want}, recalc kept {kept}, errors {bad:?}{fail}"));
}

fn user(doc: &Document, s: ShapeRef, n: &str) -> f64 {
    match crate::stencils::cell(doc, SheetRef::Shape(s), Some(("User", 0)), crate::stencils::named(doc, n), "Value").map(|c| c.value) {
        Some(Value::Num(x)) => x,
        _ => f64::NAN,
    }
}

// the parts of a group whose first Geometry section shows
fn shown_parts(doc: &Document, s: ShapeRef) -> Vec<usize> {
    let kids: Vec<ShapeRef> = doc.shape(s).map(|x| x.children().collect()).unwrap_or_default();
    kids.iter()
        .enumerate()
        .filter(|&(_, &k)| !matches!(crate::stencils::cell(doc, SheetRef::Shape(k), Some(("Geometry", 0)), None, "NoShow").map(|c| c.value), Some(Value::Num(x)) if x != 0.0))
        .map(|(i, _)| i)
        .collect()
}

fn pin_of(doc: &Document, s: ShapeRef) -> (f64, f64) {
    let n = |c: &str| doc.sym(c).and_then(|y| doc.resolve(SheetRef::Shape(s), &CellAddr::single(y)).num()).unwrap_or(0.0);
    (n("PinX") / MM, n("PinY") / MM)
}

// 3-D blocks: the control point sets depth and direction; the side faces that show follow it
fn oblique_check(h: &mut H, b: &Document) {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = doc.pages().next() else { return };
    let mut eng = Engine::new();
    let mut tx = doc.transaction("3d");
    let Some(s) = put(&mut tx, b, page, "Square block", (100.0, 100.0), (0.0, 0.0), None, &none) else {
        h.check("stencils/3d/oblique", false, String::from("no Square block"));
        return;
    };
    recalc(&mut tx, &mut eng, s);
    // as dropped: 6 mm up and to the right, the top (part 3) and the right face (part 2) show
    let first = (user(tx.doc(), s, "DX") / MM, user(tx.doc(), s, "DY") / MM, shown_parts(tx.doc(), s));
    // dragged down and to the left of the middle: the bottom (part 1) and the left face (part 4)
    drag_control(&mut tx, &mut eng, s, "Depth", (100.0 - 4.0, 100.0 - 3.0));
    let second = (user(tx.doc(), s, "DX") / MM, user(tx.doc(), s, "DY") / MM, shown_parts(tx.doc(), s));
    // far away: limited to 60 % of the size
    drag_control(&mut tx, &mut eng, s, "Depth", (100.0 + 40.0, 100.0));
    let third = user(tx.doc(), s, "DX") / MM;
    let ok = (first.0 - 6.0).abs() < 0.01 && (first.1 - 6.0).abs() < 0.01 && first.2 == [1, 2, 4]
        && (second.0 + 8.0).abs() < 0.01 && (second.1 + 6.0).abs() < 0.01 && second.2 == [0, 3, 4]
        && (third - 18.0).abs() < 0.01;
    h.check("stencils/3d/oblique", ok, format!("dropped {first:?}, dragged {second:?}, far {third}"));
}

// perspective blocks: glued to the vanishing point they follow it; the depth handle writes Prop.Depth
// through SETATREF; a hole shows the walls on the far side of the vanishing point
fn perspective_check(h: &mut H, b: &Document) {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = doc.pages().next() else { return };
    let mut eng = Engine::new();
    let mut tx = doc.transaction("persp");
    let (Some(vp), Some(blk), Some(hole), Some(cyl)) = (
        put(&mut tx, b, page, "Vanishing point", (150.0, 180.0), (0.0, 0.0), None, &none),
        put(&mut tx, b, page, "Block", (60.0, 100.0), (0.0, 0.0), None, &none),
        put(&mut tx, b, page, "Hole", (200.0, 100.0), (0.0, 0.0), None, &none),
        put(&mut tx, b, page, "Circle", (150.0, 100.0), (0.0, 0.0), None, &none),
    ) else {
        h.check("stencils/3d/perspective", false, String::from("masters missing"));
        return;
    };
    for s in [vp, blk, hole, cyl] {
        recalc(&mut tx, &mut eng, s);
    }
    let glued = [blk, hole, cyl].iter().all(|&s| glue_control(&mut tx, &mut eng, s, "VanishingPoint", vp));
    let f = {
        let d = tx.doc();
        let a = CellAddr::row(SecKey::one(d.sym("Control").unwrap()), RowKey::Named(d.sym("VanishingPoint").unwrap()), d.sym("X").unwrap());
        match d.resolve(SheetRef::Shape(blk), &a).formula() {
            diagram_core::Formula::Expr(x) => String::from(d.str(x)),
            _ => String::new(),
        }
    };
    // the block at (60, 100), 40 x 25 mm (its box from x 40): the point up and to the right, its
    // right face (part 2) and top (part 3) show
    let vx0 = user(tx.doc(), blk, "VX") / MM;
    let before = (user(tx.doc(), blk, "B0X") / MM, shown_parts(tx.doc(), blk));
    // the hole at (200, 100): the point up and to its left: inside, the walls of the bottom and the
    // right edge show (parts 2, 3; part 1 the bottom, 6 the opening)
    let hole_before = shown_parts(tx.doc(), hole);
    move_to(&mut tx, &mut eng, vp, (20.0, 20.0));
    let after = (user(tx.doc(), blk, "B0X") / MM, shown_parts(tx.doc(), blk));
    let vx1 = user(tx.doc(), blk, "VX") / MM;
    // the depth handle dragged along the line: Prop.Depth follows (20 -> about 40)
    let (bx, by) = pin_of(tx.doc(), blk);
    let (cx, cy) = (bx, by);
    let (vx, vy) = (20.0, 20.0);
    drag_control(&mut tx, &mut eng, blk, "Depth", (cx + (vx - cx) * 0.4, cy + (vy - cy) * 0.4));
    let depth = match crate::stencils::cell(tx.doc(), SheetRef::Shape(blk), Some(("Property", 0)), crate::stencils::named(tx.doc(), "Depth"), "Value").map(|c| c.value) {
        Some(Value::Num(x)) => x,
        _ => f64::NAN,
    };
    // the point in the middle of the cylinder: no hull
    let cp = pin_of(tx.doc(), cyl);
    move_to(&mut tx, &mut eng, vp, cp);
    let hide = user(tx.doc(), cyl, "HIDE");
    let _ = tx.commit();
    let ok = glued
        && f.starts_with("LOC(PNT(")
        && (vx0 - 110.0).abs() < 0.5
        && before.1 == [1, 2, 4]
        && hole_before == [0, 1, 2, 5]
        && after.0 < before.0
        && (vx1 - (20.0 - 40.0)).abs() < 0.5
        && after.1 == [0, 3, 4]
        && (depth - 40.0).abs() <= 1.0
        && hide != 0.0;
    h.check("stencils/3d/perspective", ok, format!("glued {glued} ({f}), VX {vx0} -> {vx1}, block {before:?} -> {after:?}, hole {hole_before:?}, depth {depth}, cylinder hidden {hide}"));
}

// the 3-D symbols: the group's fill is the quick style's variant colour, the parts' fills are tones of
// it (HSL), and nothing else is a fixed colour but the outline and the status light
fn tones_check(h: &mut H, docs: &[(&str, Document)]) {
    for (folder, doc) in docs.iter().filter(|(f, _)| !matches!(*f, "blocks_3d" | "blocks_perspective" | "net_room")) {
        let (mut icons, mut toned, mut wrong) = (0usize, 0usize, Vec::new());
        for m in doc.masters() {
            let Some(slot) = doc.master(m).and_then(|x| x.master_shape()) else { continue };
            let g = ShapeRef { owner: Owner::Master(m), slot };
            let kids: Vec<ShapeRef> = doc.shape(g).map(|x| x.children().collect()).unwrap_or_default();
            if kids.is_empty() {
                continue; // a copied master (dynamic connector, Ethernet ...)
            }
            icons += 1;
            let nu = diagram_core::instance::MasterTexts::of(doc, m).name_u;
            let formula = |s: ShapeRef, c: &str| -> (String, String) {
                let r = doc.resolve(SheetRef::Shape(s), &CellAddr::single(doc.sym(c).unwrap()));
                let f = match r.formula() {
                    diagram_core::Formula::Expr(x) => String::from(doc.str(x)),
                    _ => String::new(),
                };
                let v = match r.value() {
                    Value::Text(t) => String::from(doc.str(t)),
                    _ => String::new(),
                };
                (f, v)
            };
            if !formula(g, "FillForegnd").0.starts_with("THEMEGUARD(THEMEVAL(QuickStyleFillColor,") {
                wrong.push(format!("{nu}: group fill"));
            }
            let mut any = false;
            for k in kids {
                for c in ["FillForegnd", "LineColor"] {
                    let (f, v) = formula(k, c);
                    if f.contains("HSL(HUE(Sheet.") {
                        any = true;
                    } else if f.is_empty() && v.starts_with('#') && !matches!(v.to_ascii_uppercase().as_str(), "#2E343B" | "#3C9A5F") {
                        wrong.push(format!("{nu}: {c} {v}"));
                    }
                }
            }
            toned += usize::from(any);
        }
        h.check(&format!("stencils/3d/{folder}/tones"), icons > 0 && toned == icons && wrong.is_empty(), format!("{toned} of {icons} drawings in tones, other colours {wrong:?}"));
    }
}

// a 3-D symbol taken `from:` a 2-D master has the same shape data rows (the reports count both)
fn same_data_check(h: &mut H, docs: &[(&str, Document)]) {
    let rows = |doc: &Document, nu: &str| -> Option<Vec<String>> {
        let m = doc.masters().find(|&m| diagram_core::instance::MasterTexts::of(doc, m).name_u == nu)?;
        let slot = doc.master(m)?.master_shape()?;
        let sheet = SheetRef::Shape(ShapeRef { owner: Owner::Master(m), slot });
        let sk = SecKey::one(doc.sym("Property")?);
        let mut v: Vec<String> = doc.rows(sheet, sk).iter().filter_map(|r| match r.key {
            RowKey::Named(n) => Some(String::from(doc.str(n))),
            _ => None,
        }).collect();
        v.sort();
        Some(v)
    };
    let mut cache: Vec<(String, Option<Document>)> = Vec::new();
    for (folder, doc) in docs {
        let Some(table) = folder_static(folder).and_then(|fs| files_of("stencils", fs)("symbols3d.txt")) else { continue };
        let (mut n, mut bad) = (0usize, Vec::new());
        let mut nu = String::new();
        for line in table.lines().map(str::trim) {
            if let Some(rest) = line.strip_prefix('[') {
                nu = rest.split_once(']').map(|(_, b)| String::from(b.trim())).unwrap_or_default();
                continue;
            }
            let Some(from) = line.strip_prefix("from:").map(str::trim) else { continue };
            let Some((f2, file)) = from.split_once('/') else { continue };
            if !cache.iter().any(|(k, _)| k == f2) {
                let d = folder_static(f2).and_then(|fs| stencil::build(&files_of("stencils", fs), Measure::Metric).ok().map(|b| b.doc));
                cache.push((String::from(f2), d));
            }
            let Some(src) = cache.iter().find(|(k, _)| k == f2).and_then(|(_, d)| d.as_ref()) else { continue };
            let nu2 = folder_static(f2)
                .and_then(|fs| files_of("stencils", fs)(&format!("{file}.master")))
                .and_then(|t| t.lines().find_map(|l| l.strip_prefix("master:").map(|x| String::from(x.trim()))))
                .unwrap_or_default();
            n += 1;
            if rows(doc, &nu) != rows(src, &nu2) {
                bad.push(format!("{nu} vs {f2}/{nu2}"));
            }
        }
        if n > 0 {
            h.check(&format!("stencils/3d/{folder}/shape-data"), bad.is_empty(), format!("{n} masters from 2-D ones, different shape data {bad:?}"));
        }
    }
}

// a stencil folder's name as the table of sources has it (files_of wants it for good)
fn folder_static(f: &str) -> Option<&'static str> {
    crate::templates::SOURCES.iter().find(|s| s.0 == "stencils" && s.1 == f).map(|s| s.1)
}

// ---------------------------------------------------------------- the Visio counter-check

const TEMPLATES: [&str; 5] = ["block_perspective", "block_3d", "workflow_3d", "network_detailed_3d", "network_detailed"];

// every master of the 3-D stencils, a page per stencil (A3 landscape), the shapes in rows by the size
// each instance really has; `contrast`: the design Kontrast instead of NetLab
fn all_shapes_doc(docs: &[(&'static str, Document)], contrast: bool) -> Option<(Document, bool)> {
    use diagram_core::design::catalog;
    let mut ok = true;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let mut pages = Vec::new();
    for (k, (folder, src)) in docs.iter().enumerate() {
        let title = String::from(diagram_core::instance::StencilTexts::of(src).name(0));
        let page = if k == 0 {
            doc.pages().next()?
        } else {
            let mut tx = doc.transaction("page");
            let p = tx.add_page(&title, folder, false, None).ok()?;
            let _ = tx.commit();
            p
        };
        let mut tx = doc.transaction("page");
        set_single(&mut tx, SheetRef::Page(page), "PageWidth", 420.0 * MM, Some(Unit::Millimeters));
        set_single(&mut tx, SheetRef::Page(page), "PageHeight", 297.0 * MM, Some(Unit::Millimeters));
        let _ = tx.rename_page(page, &title, folder);
        let _ = tx.commit();
        pages.push(page);
    }
    design(&mut doc, if contrast { catalog::CONTRAST } else { catalog::NETLAB }, 0);
    let mut eng = Engine::new();
    for ((_, src), page) in docs.iter().zip(pages) {
        let mut tx = doc.transaction("Alle Shapes");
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
            let bb = diagram_core::structure::shape_box(tx.doc(), s);
            let (w, h) = ((bb[2] - bb[0]) / MM, (bb[3] - bb[1]) / MM);
            if x + w > 410.0 && x > 10.0 {
                x = 10.0;
                y -= row_h + 14.0;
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

/// diagramiotest --write-jd37-gegenprobe DIR: the files for the Visio counter-check of JD37 --
/// schablonen/: the 3-D stencils, metric and US; vorlagen/: the 3-D templates and Detailliertes
/// Netzwerk (both measures, blank and with their starters) and a drawing made in German from each
/// starter; JD37-Probeblatt.vsdx; JD37-Alle-Shapes.vsdx and -Kontrast.vsdx (a page per stencil); each
/// with <name>-erwartet.tsv (the texts JFDiagrammer shows) and a PNG of every page
pub fn gegenprobe(dir: &str) -> i32 {
    let mut ok = true;
    let _ = plat::fs::mkdir_private(&format!("{dir}/schablonen"));
    let _ = plat::fs::mkdir_private(&format!("{dir}/vorlagen"));
    let folders = present();
    for folder in &folders {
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
                ok &= save_all(&mut doc, &format!("JD37-{folder}-{starter}"));
            }
        }
    }
    match probe_doc() {
        Some(mut doc) => ok &= save_all(&mut doc, "JD37-Probeblatt"),
        None => ok = false,
    }
    let mut docs = Vec::new();
    for f in folders {
        match stencil::build(&files_of("stencils", f), Measure::Metric) {
            Ok(b) => docs.push((f, b.doc)),
            Err(e) => {
                out(&format!("error: stencils/{f}/{e}\n"));
                ok = false;
            }
        }
    }
    for (contrast, name) in [(false, "JD37-Alle-Shapes"), (true, "JD37-Alle-Shapes-Kontrast")] {
        match all_shapes_doc(&docs, contrast) {
            Some((mut doc, good)) => {
                ok &= good;
                ok &= save_all(&mut doc, name);
            }
            None => ok = false,
        }
    }
    if ok { 0 } else { 1 }
}
