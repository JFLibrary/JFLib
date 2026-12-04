// stencil_building -- (JD34) the stencils of the building and network part of JD34: smart home and
// building automation (SH-E05), escape and evacuation plans (SH-E08, after the system of DIN ISO
// 23601) and the network documentation in JFNetworker's style (SH-E13); own sources only
//
//   diagramiotest --write-jd34-overview DIR   <folder>-alle.png and -alle-kontrast.png of the three
//   diagramiotest --write-jd34-probe DIR      probeblatt-jd34.vsdx and a PNG per page: some shapes of
//                       each stencil, an escape plan at 1:100 on a floor plan of JD31's walls, a patch
//                       panel over a switch with patch cables and port data, WLAN coverage at 1:100
//   diagramiotest --check --only stencils/building   (run()): both measures build and read back, five
//                       languages, the engine keeps every value

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::glue::{self, End, Target};
use diagram_core::render::Options;
use diagram_core::{plan, structure, CellAddr, DocKind, Document, Owner, PageRef, RowKey, SecKey, ShapeRef, SheetRef, Transaction, Unit, Value};
use diagram_io::stencil;
use diagram_io::vsdx::{self, Measure};
use diagram_view::export::raster;
use diagram_view::PageView;

use crate::stencil_structs::{none, put, set_single};
use crate::templates::files_of;
use crate::{out, H};

const MM: f64 = 1.0 / 25.4;

/// the stencils of JD34 (building and network part; folder names)
pub(crate) const FOLDERS: [&str; 3] = ["smart_home", "escape_plan", "net_docs"];

/// stencil `folder` built (metric)
pub(crate) fn built(folder: &'static str) -> Result<Document, String> {
    stencil::build(&files_of("stencils", folder), Measure::Metric).map(|b| b.doc).map_err(|e| format!("stencils/{folder}/{e}"))
}

/// diagramiotest --write-jd34-overview DIR
pub fn overview(dir: &str) -> i32 {
    let mut ok = true;
    for f in FOLDERS {
        ok &= crate::stencil_overview::write(dir, f);
    }
    if ok { 0 } else { 1 }
}

// ---------------------------------------------------------------- helpers

// a page of w x h mm at 1:scale, named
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

// an instance of `nu` with its pin at p (drawing mm), w x h drawing mm (0: the master's)
fn at(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, p: (f64, f64), size: (f64, f64), text: Option<&str>) -> Option<ShapeRef> {
    let s = put(tx, src, page, nu, p, size, text, &none);
    if s.is_none() {
        out(&format!("error: no master {nu}\n"));
    }
    let s = s?;
    recalc(tx, eng, s);
    Some(s)
}

// a 1-D instance of `nu` with its ends at b and e (drawing mm)
fn line(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, b: (f64, f64), e: (f64, f64)) -> Option<ShapeRef> {
    let s = crate::stencil_business::put_1d(tx, src, page, nu, b, e)?;
    recalc(tx, eng, s);
    Some(s)
}

fn turn(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, deg: f64) {
    set_single(tx, SheetRef::Shape(s), "Angle", deg * core::f64::consts::PI / 180.0, Some(Unit::Degrees));
    recalc(tx, eng, s);
}

// a shape data value: a text
fn prop_text(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, row: &str, v: &str) {
    let a = CellAddr::row(SecKey::one(tx.intern("Property")), RowKey::Named(tx.intern(row)), tx.intern("Value"));
    let t = tx.intern(v);
    let _ = tx.set_constant(SheetRef::Shape(s), &a, Value::Text(t), Some(Unit::Str));
    let _ = eng.recalc_cells(tx, &[(SheetRef::Shape(s), a)]);
}

// a shape data value: a number (with a unit)
fn prop_num(tx: &mut Transaction, s: ShapeRef, row: &str, v: f64, u: Option<Unit>) {
    let a = CellAddr::row(SecKey::one(tx.intern("Property")), RowKey::Named(tx.intern(row)), tx.intern("Value"));
    let _ = tx.set_constant(SheetRef::Shape(s), &a, Value::Num(v), u);
}

fn label(tx: &mut Transaction, st: &Document, page: PageRef, p: (f64, f64), size: (f64, f64), t: &str) -> Option<ShapeRef> {
    put(tx, st, page, "Text box", p, size, Some(t), &none)
}

// a connector of master `nu` from connection point a.1 of a.0 to b.1 of b.0, glued and routed
fn connect(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, a: (ShapeRef, u32), b: (ShapeRef, u32)) -> Option<ShapeRef> {
    let p = |tx: &Transaction, s: ShapeRef, row: u32| glue::connection_points(tx.doc(), s).into_iter().find(|c| c.row == row).map(|c| c.at);
    let (pa, pb) = (p(tx, a.0, a.1)?, p(tx, b.0, b.1)?);
    let w = put(tx, src, page, nu, ((pa[0] + pb[0]) * 0.5 / MM, (pa[1] + pb[1]) * 0.5 / MM), (0.0, 0.0), None, &none)?;
    recalc(tx, eng, w);
    glue::glue(tx, eng, w, End::Begin, pa, Target::Point { shape: a.0, row: a.1 }).ok()?;
    glue::glue(tx, eng, w, End::End, pb, Target::Point { shape: b.0, row: b.1 }).ok()?;
    glue::update(tx, eng, &[w]).ok()?;
    recalc(tx, eng, w);
    Some(w)
}

// the pin of a shape (inches)
fn pin(doc: &Document, s: ShapeRef) -> [f64; 2] {
    let n = |c: &str| doc.sym(c).and_then(|y| doc.resolve(SheetRef::Shape(s), &CellAddr::single(y)).num()).unwrap_or(0.0);
    [n("PinX"), n("PinY")]
}

// a connector of master `nu` between two shapes, glued to the whole shapes (dynamic glue) and routed
fn link(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, a: ShapeRef, b: ShapeRef) -> Option<ShapeRef> {
    let (pa, pb) = (pin(tx.doc(), a), pin(tx.doc(), b));
    let w = put(tx, src, page, nu, ((pa[0] + pb[0]) * 0.5 / MM, (pa[1] + pb[1]) * 0.5 / MM), (0.0, 0.0), None, &none)?;
    recalc(tx, eng, w);
    glue::glue(tx, eng, w, End::Begin, pa, Target::Shape(a)).ok()?;
    glue::glue(tx, eng, w, End::End, pb, Target::Shape(b)).ok()?;
    glue::update(tx, eng, &[w]).ok()?;
    recalc(tx, eng, w);
    Some(w)
}

// the shapes become members of the containers they lie in (as dropping does in the app)
fn settle(tx: &mut Transaction, eng: &mut Engine, page: PageRef, shapes: &[ShapeRef]) {
    let _ = structure::settle(tx, eng, Owner::Page(page), shapes, true);
}

fn children(doc: &Document, s: ShapeRef) -> Vec<ShapeRef> {
    crate::stencil_business::children(doc, s)
}

// the design NetLab on every page (Visio colours a page without a theme of its own with its default
// theme: the variant colours of the areas came out red, green and teal there)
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

// ---------------------------------------------------------------- the probe sheet

fn find<'d>(docs: &'d [(&str, Document)], f: &str) -> Option<&'d Document> {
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
    for f in ["walls", "annotations"] {
        match crate::stencil_plans::built(f) {
            Ok(d) => v.push((f, d)),
            Err(e) => out(&format!("error: {e}\n")),
        }
    }
    for f in ["net_peripherals", "net_symbols", "net_computers"] {
        match crate::stencil_business::built(f) {
            Ok(d) => v.push((f, d)),
            Err(e) => out(&format!("error: {e}\n")),
        }
    }
    v
}

/// the probe drawing: 1 shapes at 1:1, 2 an escape plan at 1:100, 3 a patch panel over a switch, 4 WLAN at 1:100
fn probe_doc() -> Option<Document> {
    let docs = all_built();
    let st = crate::stencil_business::built("standard").ok()?;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let p1 = add_page(&mut doc, true, "Shapes", 420.0, 297.0, 1.0)?;
    let p2 = add_page(&mut doc, false, "Fluchtplan 1:100", 420.0, 297.0, 100.0)?;
    let p3 = add_page(&mut doc, false, "Patchfeld", 420.0, 297.0, 1.0)?;
    let p4 = add_page(&mut doc, false, "WLAN 1:100", 420.0, 297.0, 100.0)?;
    netlab(&mut doc);
    let mut eng = crate::stencil_software::metrics_engine();
    let eng = &mut eng;
    let mut tx = doc.transaction("probe");
    page_shapes(&mut tx, eng, &docs, &st, p1);
    page_escape(&mut tx, eng, &docs, &st, p2);
    page_patch(&mut tx, eng, &docs, &st, p3);
    page_wlan(&mut tx, eng, &docs, &st, p4);
    let _ = tx.commit();
    Some(doc)
}

fn page_shapes(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef) {
    label(tx, st, p, (210.0, 290.0), (400.0, 6.0), "JD34 Probeblatt: Gebäude und Netz (Design NetLab) – Smart Home (SH-E05), Flucht- und Rettungspläne (SH-E08), Netzwerk-Dokumentation (SH-E13)");
    // ---- smart home: an area with a line and its devices on the bus; Thread and Zigbee beside it
    if let Some(sh) = find(docs, "smart_home") {
        label(tx, st, p, (105.0, 282.0), (200.0, 5.0), "Smart Home und Gebäudeautomation (SH-E05)");
        let area = at(tx, eng, sh, p, "Bus area", (105.0, 236.0), (190.0, 84.0), None);
        let line_c = at(tx, eng, sh, p, "Bus line area", (105.0, 228.0), (178.0, 58.0), None);
        let mut devs = Vec::new();
        for (i, (nu, addr)) in [("Bus power supply", ""), ("Line coupler", "1.1.0"), ("Push-button sensor", "1.1.5"), ("Presence detector", "1.1.6"), ("Switch actuator", "1.1.7")].iter().enumerate() {
            if let Some(d) = at(tx, eng, sh, p, nu, (32.0 + 36.0 * i as f64, 228.0), (0.0, 0.0), None) {
                if !addr.is_empty() {
                    prop_text(tx, eng, d, "Address", addr);
                }
                devs.push(d);
            }
        }
        for w in devs.windows(2) {
            link(tx, eng, sh, p, "Bus line", w[0], w[1]);
        }
        // the devices in the line, the line in the area (as dropping them there does)
        if let Some(l) = line_c {
            let _ = structure::add_members(tx, eng, l, &devs, None);
            if let Some(a) = area {
                let _ = structure::add_members(tx, eng, a, &[l], None);
            }
        }
        // radio: a Thread border router with a detector, a Zigbee coordinator with a button
        let br = at(tx, eng, sh, p, "Thread border router", (230.0, 262.0), (0.0, 0.0), None);
        let zc = at(tx, eng, sh, p, "Zigbee coordinator", (230.0, 214.0), (0.0, 0.0), None);
        let d1 = at(tx, eng, sh, p, "Presence detector", (285.0, 262.0), (0.0, 0.0), Some("Präsenzmelder\nFlur"));
        let d2 = at(tx, eng, sh, p, "Push-button sensor", (285.0, 214.0), (0.0, 0.0), Some("Taster\nKüche"));
        if let (Some(br), Some(d1)) = (br, d1) {
            link(tx, eng, sh, p, "Radio link", br, d1);
        }
        if let (Some(zc), Some(d2)) = (zc, d2) {
            if let Some(r) = link(tx, eng, sh, p, "Radio link", zc, d2) {
                let a = CellAddr::row(SecKey::one(tx.intern("Actions")), RowKey::Named(tx.intern("Protocol1")), tx.intern("Action"));
                let _ = eng.run_action(tx, SheetRef::Shape(r), &a);
                recalc(tx, eng, r);
            }
        }
        if let Some(s) = at(tx, eng, sh, p, "Scene", (365.0, 240.0), (0.0, 0.0), None) {
            prop_text(tx, eng, s, "SceneName", "Fernsehen");
            prop_num(tx, s, "SceneNo", 3.0, None);
            recalc(tx, eng, s);
        }
        if let Some(r) = at(tx, eng, sh, p, "Bus/IP router", (365.0, 205.0), (0.0, 0.0), None) {
            prop_text(tx, eng, r, "Address", "1.0.1");
        }
    }
    // ---- escape plan shapes
    if let Some(ep) = find(docs, "escape_plan") {
        label(tx, st, p, (105.0, 182.0), (200.0, 5.0), "Flucht- und Rettungspläne (SH-E08) – eigene Piktogramme, Formen und Farben nach ISO 3864-1");
        for (i, nu) in ["Emergency exit", "First aid", "Assembly point", "Fire extinguisher", "Fire alarm call point"].iter().enumerate() {
            at(tx, eng, ep, p, nu, (16.0 + 18.0 * i as f64, 166.0), (0.0, 0.0), None);
        }
        at(tx, eng, ep, p, "Escape direction", (114.0, 166.0), (0.0, 0.0), None);
        at(tx, eng, ep, p, "You are here", (134.0, 166.0), (0.0, 0.0), None);
        at(tx, eng, ep, p, "Escape plan header", (105.0, 146.0), (190.0, 13.0), None);
        at(tx, eng, ep, p, "Fire safety notice", (262.0, 154.0), (0.0, 0.0), None);
        at(tx, eng, ep, p, "Emergency safety notice", (362.0, 154.0), (0.0, 0.0), None);
    }
    // ---- network documentation
    if let Some(nd) = find(docs, "net_docs") {
        label(tx, st, p, (105.0, 118.0), (200.0, 5.0), "Netzwerk-Dokumentation (SH-E13)");
        if let Some(pp) = at(tx, eng, nd, p, "Patch panel", (90.0, 88.0), (0.0, 0.0), Some("Patchfeld B")) {
            prop_num(tx, pp, "Ports", 12.0, None);
            recalc(tx, eng, pp);
            let parts = children(tx.doc(), pp);
            for (k, (t, stt)) in [("2.01", "Belegt"), ("2.02", "Belegt"), ("2.03", "Reserviert"), ("2.04", ""), ("2.05", "Belegt"), ("2.06", "Defekt")].iter().enumerate() {
                if let Some(&pk) = parts.get(2 * k + 1) {
                    prop_text(tx, eng, pk, "Target", t);
                    if !stt.is_empty() {
                        prop_text(tx, eng, pk, "Status", stt);
                    }
                }
            }
            recalc(tx, eng, pp);
        }
        let v = at(tx, eng, nd, p, "VLAN", (240.0, 76.0), (110.0, 60.0), None);
        let mut inside = Vec::new();
        if let Some(c) = find(docs, "net_computers") {
            inside.extend(at(tx, eng, c, p, "PC", (215.0, 70.0), (0.0, 0.0), Some("PC-12")));
        }
        if let Some(c) = find(docs, "net_peripherals") {
            inside.extend(at(tx, eng, c, p, "Printer", (265.0, 70.0), (0.0, 0.0), Some("Drucker 2")));
        }
        if let Some(v) = v {
            let _ = structure::add_members(tx, eng, v, &inside, None);
        }
        for (i, nu) in ["Copper cable", "Fibre cable single-mode", "DAC cable"].iter().enumerate() {
            let y = 96.0 - 16.0 * i as f64;
            if let Some(c) = line(tx, eng, nd, p, nu, (310.0, y), (400.0, y)) {
                prop_text(tx, eng, c, "CableId", &format!("K-10{}", i + 1));
                recalc(tx, eng, c);
            }
        }
    }
}

// the floor of the office building (drawing mm): 24 x 13 m, a corridor of 2 m along x
const BX0: f64 = 2500.0;
const BY0: f64 = 7000.0;
const BX1: f64 = 26500.0;
const BY1: f64 = 20000.0;
const CY0: f64 = 12500.0;
const CY1: f64 = 14500.0;

fn glue_near(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, end: End, t: ShapeRef, p: (f64, f64)) -> bool {
    let q = [p.0 * MM, p.1 * MM];
    let best = glue::connection_points(tx.doc(), t).into_iter().min_by(|a, b| {
        let sq = |v: f64| v * v;
        (sq(a.at[0] - q[0]) + sq(a.at[1] - q[1])).total_cmp(&(sq(b.at[0] - q[0]) + sq(b.at[1] - q[1])))
    });
    let Some(c) = best else { return false };
    let ok = glue::glue(tx, eng, s, end, c.at, Target::Point { shape: t, row: c.row }).is_ok();
    recalc(tx, eng, s);
    ok
}

/// the building's walls, inner walls and doors on `page` -> the exits' middles
fn building(tx: &mut Transaction, eng: &mut Engine, w: &Document, page: PageRef) {
    let owner = Owner::Page(page);
    let outer: Vec<ShapeRef> = [((BX0, BY0), (BX1, BY0)), ((BX1, BY0), (BX1, BY1)), ((BX1, BY1), (BX0, BY1)), ((BX0, BY1), (BX0, BY0))]
        .iter()
        .filter_map(|&(b, e)| line(tx, eng, w, page, "Wall", b, e))
        .collect();
    for &s in &outer {
        crate::stencil_business::set_prop(tx, s, "Thickness", 365.0 * MM);
        recalc(tx, eng, s);
    }
    for i in 0..outer.len() {
        let next = outer[(i + 1) % outer.len()];
        if let Some((_, e)) = glue::ends(tx.doc(), outer[i]) {
            glue_near(tx, eng, outer[i], End::End, next, (e[0] / MM, e[1] / MM));
        }
    }
    let mut inner = Vec::new();
    for (b, e, t) in [
        ((BX0, CY0), (BX1, CY0), 240.0),
        ((BX0, CY1), (BX1, CY1), 240.0),
        ((8500.0, CY1), (8500.0, BY1), 115.0),
        ((14500.0, CY1), (14500.0, BY1), 115.0),
        ((20500.0, CY1), (20500.0, BY1), 115.0),
        ((6500.0, BY0), (6500.0, CY0), 240.0),
        ((12500.0, BY0), (12500.0, CY0), 115.0),
        ((18500.0, BY0), (18500.0, CY0), 115.0),
    ] {
        if let Some(s) = line(tx, eng, w, page, "Wall", b, e) {
            crate::stencil_business::set_prop(tx, s, "Thickness", t * MM);
            recalc(tx, eng, s);
            inner.push(s);
        }
    }
    for &s in &inner {
        let _ = plan::join(tx, eng, owner, s, 20.0 * MM);
    }
    let mut doors: Vec<((f64, f64), (f64, f64))> = Vec::new();
    for x in [3500.0, 9500.0, 15500.0, 21500.0] {
        doors.push(((x, CY1), (x + 1010.0, CY1)));
    }
    for x in [3500.0, 8500.0, 14500.0, 20500.0] {
        doors.push(((x + 1010.0, CY0), (x, CY0)));
    }
    for (b, e) in doors {
        if let Some(o) = line(tx, eng, w, page, "Door", b, e) {
            let _ = plan::dock(tx, eng, owner, o, 50.0 * MM);
            recalc(tx, eng, o);
        }
    }
    // the exits at both ends of the corridor
    for (b, e) in [((BX0, CY0 + 400.0), (BX0, CY1 - 400.0)), ((BX1, CY1 - 400.0), (BX1, CY0 + 400.0))] {
        if let Some(o) = line(tx, eng, w, page, "Door", b, e) {
            let _ = plan::dock(tx, eng, owner, o, 50.0 * MM);
            recalc(tx, eng, o);
        }
    }
    for (x0, x1) in [(3500.0, 5500.0), (10000.0, 12000.0), (16000.0, 18000.0), (22000.0, 24500.0)] {
        if let Some(o) = line(tx, eng, w, page, "Window", (x0, BY1), (x1, BY1)) {
            let _ = plan::dock(tx, eng, owner, o, 50.0 * MM);
            recalc(tx, eng, o);
        }
    }
}

fn page_escape(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef) {
    let (Some(ep), Some(w)) = (find(docs, "escape_plan"), find(docs, "walls")) else { return };
    // routes first (under the walls): the corridor, the stair room as the second route
    at(tx, eng, ep, p, "Escape route", ((BX0 + BX1) * 0.5, (CY0 + CY1) * 0.5), (BX1 - BX0, CY1 - CY0), None);
    if let Some(r) = at(tx, eng, ep, p, "Escape route", ((BX0 + 6500.0) * 0.5, (BY0 + CY0) * 0.5), (6500.0 - BX0, CY0 - BY0), None) {
        let a = CellAddr::row(SecKey::one(tx.intern("Actions")), RowKey::Named(tx.intern("Kind1")), tx.intern("Action"));
        let _ = eng.run_action(tx, SheetRef::Shape(r), &a);
        recalc(tx, eng, r);
    }
    building(tx, eng, w, p);
    at(tx, eng, ep, p, "Stairs", (4500.0, 9400.0), (0.0, 0.0), None);
    // direction arrows to the nearer exit (paper 12 x 9 mm)
    for (x, deg) in [(6000.0, 180.0), (10500.0, 180.0), (18500.0, 0.0), (23000.0, 0.0)] {
        if let Some(a) = at(tx, eng, ep, p, "Escape direction", (x, (CY0 + CY1) * 0.5), (1200.0, 900.0), None) {
            if deg != 0.0 {
                turn(tx, eng, a, deg);
            }
        }
    }
    if let Some(a) = at(tx, eng, ep, p, "Escape direction", (5800.0, 11300.0), (1200.0, 900.0), None) {
        turn(tx, eng, a, 90.0);
    }
    // signs (paper 10 mm) where they hang
    for (nu, x, y) in [
        ("Emergency exit", BX0 + 700.0, CY1 - 500.0),
        ("Emergency exit", BX1 - 700.0, CY1 - 500.0),
        ("Fire extinguisher", 12000.0, CY1 - 600.0),
        ("Fire alarm call point", 13200.0, CY1 - 600.0),
        ("First aid", 16800.0, CY1 - 600.0),
        ("Fire extinguisher", 24300.0, CY0 + 600.0),
    ] {
        at(tx, eng, ep, p, nu, (x, y), (1000.0, 1000.0), None);
    }
    at(tx, eng, ep, p, "You are here", (14400.0, CY0 + 500.0), (1000.0, 1000.0), None);
    // room names
    for (t, x, y) in [
        ("Büro 1", 5500.0, 17500.0),
        ("Büro 2", 11500.0, 17500.0),
        ("Besprechung", 17500.0, 17500.0),
        ("Büro 3", 23500.0, 17500.0),
        ("Treppenhaus", 4500.0, 7350.0),
        ("Teeküche", 9500.0, 10000.0),
        ("Lager", 15500.0, 10000.0),
        ("Technik", 22500.0, 10000.0),
    ] {
        label(tx, st, p, (x, y), (3000.0, 500.0), t);
    }
    // header and the right column (paper x 302 .. 398)
    at(tx, eng, ep, p, "Escape plan header", (21000.0, 27650.0), (40000.0, 2100.0), None);
    let cx = 35000.0;
    legend(tx, eng, ep, st, p, cx, 25300.0);
    at(tx, eng, ep, p, "Fire safety notice", (cx, 14900.0), (9500.0, 5200.0), None);
    at(tx, eng, ep, p, "Emergency safety notice", (cx, 10500.0), (9500.0, 3400.0), None);
    if let Some(o) = at(tx, eng, ep, p, "Overview plan", (cx, 6050.0), (9500.0, 4500.0), None) {
        let mut inner = Vec::new();
        inner.extend(at(tx, eng, st, p, "Rectangle", (cx - 1400.0, 5700.0), (4200.0, 2200.0), None));
        inner.extend(label(tx, st, p, (cx - 1400.0, 5700.0), (4000.0, 400.0), "Bürohaus"));
        inner.extend(at(tx, eng, ep, p, "Assembly point", (cx + 2900.0, 5300.0), (1000.0, 1000.0), None));
        inner.extend(label(tx, st, p, (cx + 2900.0, 4500.0), (2600.0, 400.0), "Sammelstelle Parkplatz"));
        inner.push(o);
        settle(tx, eng, p, &inner);
    }
    if let Some(i) = at(tx, eng, ep, p, "Plan information", (cx, 2200.0), (9500.0, 2800.0), None) {
        prop_text(tx, eng, i, "PlanNo", "FRP-EG-01");
        prop_text(tx, eng, i, "Revision", "1");
        recalc(tx, eng, i);
    }
    if let Some(a) = find(docs, "annotations") {
        at(tx, eng, a, p, "North arrow 1", (27500.0, 22000.0), (0.0, 0.0), None);
        at(tx, eng, a, p, "Drawing scale", (5500.0, 2400.0), (0.0, 0.0), None);
    }
}

// the legend: a frame with the signs used and their meaning (paper size, drawing mm at 1:100)
fn legend(tx: &mut Transaction, eng: &mut Engine, ep: &Document, st: &Document, p: PageRef, cx: f64, top: f64) {
    let h = 7400.0;
    if let Some(f) = at(tx, eng, st, p, "Rectangle", (cx, top - h * 0.5), (9500.0, h), None) {
        crate::stencil_business::paint(tx, f, "#FFFFFF", Some("#1E1E1E"));
    }
    label(tx, st, p, (cx - 2950.0, top - 400.0), (3200.0, 500.0), "Legende");
    let rows: [(&str, &str); 9] = [
        ("Emergency exit", "Notausgang"),
        ("First aid", "Erste Hilfe"),
        ("Fire extinguisher", "Feuerlöscher"),
        ("Fire alarm call point", "Brandmelder"),
        ("Assembly point", "Sammelstelle"),
        ("You are here", "Standort"),
        ("Escape direction", "Fluchtrichtung"),
        ("Escape route", "Erster Rettungsweg"),
        ("Escape route", "Zweiter Rettungsweg"),
    ];
    for (i, (nu, text)) in rows.iter().enumerate() {
        let col = i / 5;
        let row = i % 5;
        let x = cx - 4000.0 + 4800.0 * col as f64;
        let y = top - 1500.0 - 1250.0 * row as f64;
        let size = match *nu {
            "Escape direction" => (1000.0, 750.0),
            "Escape route" => (1000.0, 700.0),
            _ => (900.0, 900.0),
        };
        if let Some(s) = at(tx, eng, ep, p, nu, (x, y), size, None) {
            if *nu == "You are here" {
                let _ = tx.set_text(s, Some(diagram_core::Text::plain("")));
            }
            if i == 8 {
                let a = CellAddr::row(SecKey::one(tx.intern("Actions")), RowKey::Named(tx.intern("Kind1")), tx.intern("Action"));
                let _ = eng.run_action(tx, SheetRef::Shape(s), &a);
                recalc(tx, eng, s);
            }
        }
        if let Some(t) = label(tx, st, p, (x + 600.0 + 1700.0, y), (3400.0, 500.0), text) {
            let sk = SecKey::one(tx.intern("Paragraph"));
            let a = CellAddr::row(sk, RowKey::Index(0), tx.intern("HorzAlign"));
            let _ = tx.set_constant(SheetRef::Shape(t), &a, Value::Num(0.0), None);
        }
    }
}

fn page_patch(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef) {
    let Some(nd) = find(docs, "net_docs") else { return };
    label(tx, st, p, (210.0, 288.0), (400.0, 6.0), "Patchfeld über dem Switch: Ports auf gleicher Teilung, Beschriftung über bzw. unter der Front, Patchkabel geklebt (Kupfer Cat6A)");
    let x0 = 50.0;
    let pp = at(tx, eng, nd, p, "Patch panel", (x0 + 267.0 * 0.5, 200.0), (0.0, 0.0), Some("Patchfeld A · Schrank 1, HE 40"));
    let sw = at(tx, eng, nd, p, "Access switch", (x0 + 313.0 * 0.5, 120.0), (0.0, 0.0), None);
    let (Some(pp), Some(sw)) = (pp, sw) else { return };
    let outlets = ["1.01", "1.02", "1.03", "1.04", "1.05", "1.06", "1.07", "1.08", "AP Flur", "AP Büro 2", "", "", "2.01", "2.02", "2.03", "2.04", "Drucker 2", "", "", "", "Kamera Hof", "", "", ""];
    let pparts = children(tx.doc(), pp);
    let sparts = children(tx.doc(), sw);
    for (k, t) in outlets.iter().enumerate() {
        if t.is_empty() {
            continue;
        }
        if let Some(&pk) = pparts.get(2 * k + 1) {
            prop_text(tx, eng, pk, "Target", t);
            prop_text(tx, eng, pk, "Room", if k < 8 { "1.0x" } else { "" });
            prop_text(tx, eng, pk, "Status", if k == 16 { "Reserviert" } else { "Belegt" });
        }
        if let Some(&sk) = sparts.get(2 * k + 1) {
            prop_text(tx, eng, sk, "Target", &format!("PP-A {}", k + 1));
            prop_text(tx, eng, sk, "VLAN", if t.starts_with("AP") { "Trunk" } else if t.starts_with("Kamera") { "30" } else { "10" });
            if t.starts_with("AP") || t.starts_with("Kamera") || k < 2 {
                prop_text(tx, eng, sk, "PoE", if t.starts_with("AP") { "PoE+ (30 W)" } else { "PoE (15 W)" });
            }
            prop_text(tx, eng, sk, "Status", "Belegt");
        }
        connect(tx, eng, nd, p, "Copper cable", (pp, k as u32), (sw, k as u32));
    }
    if let Some(&sk) = pparts.get(2 * 22 + 1) {
        prop_text(tx, eng, sk, "Status", "Defekt");
        prop_text(tx, eng, sk, "Target", "1.12 (Dose defekt)");
    }
    // uplinks: DAC to the core switch, single-mode fibre to the building's router
    for (k, t) in [(24usize, "Core-Switch 1/0/1"), (25, "Router Haus B")] {
        if let Some(&sk) = sparts.get(2 * k + 1) {
            prop_text(tx, eng, sk, "Target", t);
            prop_text(tx, eng, sk, "VLAN", "Trunk");
            prop_text(tx, eng, sk, "Status", "Belegt");
        }
    }
    recalc(tx, eng, pp);
    recalc(tx, eng, sw);
    if let Some(sy) = find(docs, "net_symbols") {
        if let Some(core) = at(tx, eng, sy, p, "Workgroup switch", (395.0, 165.0), (0.0, 0.0), Some("Core-Switch")) {
            if let Some(c) = connect(tx, eng, nd, p, "DAC cable", (sw, 24), (core, 0)) {
                prop_text(tx, eng, c, "CableId", "DAC-1");
                prop_num(tx, c, "Length", 3.0 * 1000.0 * MM, Some(Unit::Meters));
                recalc(tx, eng, c);
            }
        }
        if let Some(r) = at(tx, eng, sy, p, "Router", (395.0, 70.0), (0.0, 0.0), Some("Router Haus B")) {
            if let Some(c) = connect(tx, eng, nd, p, "Fibre cable single-mode", (sw, 25), (r, 0)) {
                prop_text(tx, eng, c, "CableId", "LWL-07");
                recalc(tx, eng, c);
            }
        }
    }
    label(tx, st, p, (170.0, 40.0), (300.0, 12.0), "Zweiter Klick auf einen Port zeigt seine Shape-Daten (Ziel, Raum, Kabel, Status bzw. Ziel, VLAN, PoE, Status). Der Balken an der Beschriftung zeigt den Status: blau belegt, ocker reserviert, rot defekt. Der Blitz zeigt PoE; der Switch summiert die PoE-Leistung.");
}

fn page_wlan(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef) {
    let (Some(nd), Some(w)) = (find(docs, "net_docs"), find(docs, "walls")) else { return };
    label(tx, st, p, (21000.0, 28700.0), (40000.0, 600.0), "WLAN-Ausleuchtung 1:100 auf dem Grundriss: Radius aus den Shape-Daten, drei Ringe (stark, gut, schwach)");
    // the coverage under the walls
    for (x, y, r, name) in [(8000.0, 16500.0, 8.0, "AP-01"), (20000.0, 11000.0, 7.0, "AP-02")] {
        if let Some(c) = at(tx, eng, nd, p, "WLAN coverage", (x, y), (0.0, 0.0), None) {
            prop_num(tx, c, "Radius", r * 1000.0 * MM, Some(Unit::Meters));
            prop_text(tx, eng, c, "Name", name);
            recalc(tx, eng, c);
        }
    }
    building(tx, eng, w, p);
    let _ = st;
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

/// diagramiotest --write-jd34-probe DIR
pub fn probe(dir: &str) -> i32 {
    let Some(mut doc) = probe_doc() else { return 1 };
    let mut props = diagram_io::props::read(&doc);
    props.title = String::from("Bürohaus Musterweg 3");
    props.creator = String::from("JFDiagrammer");
    diagram_io::props::write(&mut doc, &props);
    {
        let mut tx = doc.transaction("fields");
        let cells = diagram_core::field::document_fields(tx.doc());
        let _ = crate::stencil_software::metrics_engine().recalc_cells(&mut tx, &cells);
        let _ = tx.commit();
    }
    let mut ok = crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd34.vsdx"));
    let pages: Vec<PageRef> = doc.pages().collect();
    for (k, &pg) in pages.iter().enumerate() {
        ok &= render_page(&mut doc, pg, &format!("{dir}/probeblatt-jd34-{}.png", k + 1), 150.0);
    }
    if ok { 0 } else { 1 }
}

// ---------------------------------------------------------------- the checks (stencils/building)

fn category_of(folder: &str) -> &'static str {
    match folder {
        "escape_plan" => "maps",
        _ => "network",
    }
}

/// diagramiotest --check --only stencils/building
pub fn run(h: &mut H) {
    use diagram_core::instance::{MasterTexts, StencilTexts};
    for folder in FOLDERS {
        for m in [Measure::Metric, Measure::Us] {
            let tag = format!("stencils/building/{folder}/{}", if m == Measure::Us { "us" } else { "metric" });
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
            let bad: Vec<String> = bad.into_iter().filter(|b| !crate::stencil_plans::env_dependent(b)).collect();
            h.check(&format!("{tag}/engine"), bad.is_empty() && written == 0, format!("{cells} formula cells, {written} changed, kept {bad:?}"));
        }
    }
    let docs = all_built();
    if docs.iter().filter(|(f, _)| FOLDERS.contains(f)).count() != FOLDERS.len() {
        return;
    }
    drop_all(h, &docs);
    if let Some(nd) = find(&docs, "net_docs") {
        port_check(h, nd);
        switch_cable_check(h, nd);
    }
    band_check(h, &docs);
    paper_check(h, &docs);
}

// ---------------------------------------------------------------- behaviour

fn lang_of(code: &str) -> usize {
    diagram_core::instance::lang_index(code).unwrap_or(0)
}

// a cell of a shape (sec: a section by name and index; row: a row by name or index) as a number
fn num(doc: &Document, s: ShapeRef, sec: Option<(&str, u32)>, row: Option<RowKey>, n: &str) -> f64 {
    match crate::stencils::cell(doc, SheetRef::Shape(s), sec, row, n).map(|c| c.value) {
        Some(Value::Num(x)) => x,
        _ => f64::NAN,
    }
}

fn single(doc: &Document, s: ShapeRef, n: &str) -> f64 {
    num(doc, s, None, None, n)
}

fn user_num(doc: &Document, s: ShapeRef, n: &str) -> f64 {
    num(doc, s, Some(("User", 0)), crate::stencils::named(doc, n), "Value")
}

// a shape data row's cell (Value, Label ...) as text
fn prop_cell(doc: &Document, s: ShapeRef, row: &str, cell: &str) -> String {
    match crate::stencils::cell(doc, SheetRef::Shape(s), Some(("Property", 0)), crate::stencils::named(doc, row), cell).map(|c| c.value) {
        Some(Value::Text(t)) => String::from(doc.str(t)),
        Some(Value::Num(x)) => format!("{x}"),
        _ => String::new(),
    }
}

fn noshow(doc: &Document, s: ShapeRef, ix: u32) -> bool {
    num(doc, s, Some(("Geometry", ix)), None, "NoShow") != 0.0
}

fn shown(doc: &Document, s: ShapeRef) -> String {
    diagram_core::field::plain(doc, s)
}

// an instance of `nu` dropped in language `lang` at p (drawing mm)
fn drop_lang(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, p: (f64, f64), lang: usize) -> Option<ShapeRef> {
    let m = src.masters().find(|&m| diagram_core::instance::MasterTexts::of(src, m).name_u == nu)?;
    let local = diagram_core::instance::import_master(tx, src, m).ok()?;
    let s = diagram_core::instance::place(tx, page, local, p.0 * MM, p.1 * MM, lang).ok()?;
    recalc(tx, eng, s);
    Some(s)
}

fn run_action(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, row: &str) {
    let a = CellAddr::row(SecKey::one(tx.intern("Actions")), RowKey::Named(tx.intern(row)), tx.intern("Action"));
    let _ = eng.run_action(tx, SheetRef::Shape(s), &a);
    recalc(tx, eng, s);
}

// every master of the three stencils dropped in French on a page at 1:1 and on a page at 1:100
// and recalculated: no error values, nothing kept
fn drop_all(h: &mut H, docs: &[(&str, Document)]) {
    for scale in [1.0, 100.0] {
        let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
        let Some(page) = add_page(&mut doc, true, "drop", 420.0, 297.0, scale) else { return };
        let fr = lang_of("fr");
        let mut tx = doc.transaction("drop");
        let mut eng = Engine::new();
        let (mut placed, mut kept, mut fail) = (0usize, 0usize, String::new());
        let mut want = 0usize;
        for (k, (_, src)) in docs.iter().enumerate().filter(|(_, (f, _))| FOLDERS.contains(f)) {
            want += src.masters().count();
            for (i, m) in src.masters().enumerate() {
                let nu = diagram_core::instance::MasterTexts::of(src, m).name_u;
                let at = ((10.0 + 12.0 * i as f64) * scale, (20.0 + 60.0 * k as f64) * scale);
                match diagram_core::instance::import_master(&mut tx, src, m).and_then(|local| diagram_core::instance::place(&mut tx, page, local, at.0 * MM, at.1 * MM, fr)) {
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
        h.check(&format!("stencils/building/drop/1:{scale}"), fail.is_empty() && placed == want && kept == 0 && bad.is_empty(), format!("{placed} instances of {want}, recalc kept {kept}, errors {bad:?}{fail}"));
    }
}

// the patch panel dropped in French: the ports' shape data labelled in French, the label shows the
// destination, the status bar in any language's word, fewer ports narrow it, labels below
fn port_check(h: &mut H, nd: &Document) {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = add_page(&mut doc, true, "ports", 420.0, 297.0, 1.0) else { return };
    let mut eng = Engine::new();
    let mut tx = doc.transaction("ports");
    let Some(pp) = drop_lang(&mut tx, &mut eng, nd, page, "Patch panel", (200.0, 150.0), lang_of("fr")) else {
        h.check("stencils/building/ports", false, String::from("no patch panel"));
        return;
    };
    let ch = children(tx.doc(), pp);
    let (p1, l1, p13) = (ch[1], ch[2], ch[25]);
    let label = prop_cell(tx.doc(), p1, "Target", "Label");
    prop_text(&mut tx, &mut eng, p1, "Target", "Bureau 2.14");
    recalc(&mut tx, &mut eng, pp);
    let text = shown(tx.doc(), l1);
    let bar_free = noshow(tx.doc(), l1, 0);
    prop_text(&mut tx, &mut eng, p1, "Status", "Occupé");
    recalc(&mut tx, &mut eng, pp);
    let bar_fr = !noshow(tx.doc(), l1, 0);
    prop_text(&mut tx, &mut eng, p1, "Status", "Belegt");
    recalc(&mut tx, &mut eng, pp);
    let bar_de = !noshow(tx.doc(), l1, 0);
    h.check(
        "stencils/building/ports/data",
        label == "Destination" && text == "Bureau 2.14" && bar_free && bar_fr && bar_de && shown(tx.doc(), p1) == "1",
        format!("label {label:?}, shown {text:?}, bar hidden when free {bar_free}, shown for Occupé {bar_fr} and Belegt {bar_de}, number {:?}", shown(tx.doc(), p1)),
    );
    let w24 = single(tx.doc(), pp, "Width") / MM;
    crate::stencil_business::set_prop(&mut tx, pp, "Ports", 12.0);
    recalc(&mut tx, &mut eng, pp);
    let w12 = single(tx.doc(), pp, "Width") / MM;
    let hidden = noshow(tx.doc(), p13, 0) && !noshow(tx.doc(), ch[23], 0);
    let pts = glue::connection_points(tx.doc(), pp);
    let at = |row: u32| pts.iter().find(|c| c.row == row).map(|c| c.at[0]).unwrap_or(f64::NAN);
    let folded = (at(12) - at(11)).abs() < 1e-9 && at(11) > at(10);
    h.check("stencils/building/ports/count", (w24 - 267.0).abs() < 1e-6 && (w12 - 141.0).abs() < 1e-6 && hidden && folded, format!("24 ports {w24} mm, 12 ports {w12} mm, port 13 hidden {hidden}, its point on port 12 {folded}"));
    let up = user_num(tx.doc(), pp, "F0") / MM;
    let side = prop_cell(tx.doc(), pp, "Labels", "Format");
    let below = String::from(side.split(';').nth(1).unwrap_or(""));
    prop_text(&mut tx, &mut eng, pp, "Labels", &below);
    recalc(&mut tx, &mut eng, pp);
    let down = user_num(tx.doc(), pp, "F0") / MM;
    h.check("stencils/building/ports/labels", up.abs() < 1e-9 && (down - 30.0).abs() < 1e-6, format!("face at {up} mm with labels above, at {down} mm with labels {below:?}"));
    let _ = tx.commit();
}

// the switch adds up the PoE of its ports; a cable's kind sets colour and pattern, its text is the number and category
fn switch_cable_check(h: &mut H, nd: &Document) {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = add_page(&mut doc, true, "switch", 420.0, 297.0, 1.0) else { return };
    let mut eng = Engine::new();
    let mut tx = doc.transaction("switch");
    if let Some(sw) = drop_lang(&mut tx, &mut eng, nd, page, "Access switch", (200.0, 200.0), 0) {
        let ch = children(tx.doc(), sw);
        prop_text(&mut tx, &mut eng, ch[1], "PoE", "PoE+ (30 W)");
        prop_text(&mut tx, &mut eng, ch[3], "PoE", "PoE (15 W)");
        recalc(&mut tx, &mut eng, sw);
        let used = user_num(tx.doc(), sw, "PoEUsed");
        let t = shown(tx.doc(), sw);
        let bolt = !noshow(tx.doc(), ch[1], 1) && noshow(tx.doc(), ch[5], 1);
        h.check("stencils/building/switch/poe", (used - 45.4).abs() < 1e-9 && t == "Switch\nPoE 45 W / 370 W" && bolt, format!("PoE {used} W, text {t:?}, bolt on port 1 only {bolt}"));
    }
    if let Some(c) = line(&mut tx, &mut eng, nd, page, "Copper cable", (50.0, 50.0), (150.0, 50.0)) {
        let empty = shown(tx.doc(), c);
        prop_text(&mut tx, &mut eng, c, "CableId", "K-1");
        recalc(&mut tx, &mut eng, c);
        let t = shown(tx.doc(), c);
        let before = (single(tx.doc(), c, "LinePattern"), single(tx.doc(), c, "LineColor"));
        run_action(&mut tx, &mut eng, c, "Kind3");
        let after = (single(tx.doc(), c, "LinePattern"), prop_cell(tx.doc(), c, "Kind", "Value"));
        h.check("stencils/building/cable", empty.is_empty() && t == "K-1 · Cat6A" && before.0 == 1.0 && after.0 == 4.0 && after.1 == "Glasfaser Singlemode", format!("empty {empty:?}, text {t:?}, pattern {before:?} -> {after:?}"));
    }
    let _ = tx.commit();
}

// the bands of the areas show the shape data in the language of the drop
fn band_check(h: &mut H, docs: &[(&str, Document)]) {
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = add_page(&mut doc, true, "bands", 420.0, 297.0, 1.0) else { return };
    let mut eng = Engine::new();
    let mut tx = doc.transaction("bands");
    let fr = lang_of("fr");
    let mut got = Vec::new();
    for (folder, nu) in [("net_docs", "VLAN"), ("smart_home", "Bus area"), ("smart_home", "Bus line area")] {
        let Some(src) = find(docs, folder) else { continue };
        if let Some(s) = drop_lang(&mut tx, &mut eng, src, page, nu, (200.0, 150.0), fr) {
            got.push(children(tx.doc(), s).first().map(|&b| shown(tx.doc(), b)).unwrap_or_default());
        }
    }
    let want = ["VLAN 10 · Bureau · 10.0.10.0/24", "Zone 1 · Rez-de-chaussée", "Ligne 1.1"];
    h.check("stencils/building/bands", got == want, format!("{got:?}"));
    if let Some(sh) = find(docs, "smart_home") {
        if let Some(d) = drop_lang(&mut tx, &mut eng, sh, page, "Push-button sensor", (50.0, 50.0), fr) {
            prop_text(&mut tx, &mut eng, d, "Address", "1.1.5");
            recalc(&mut tx, &mut eng, d);
            let t = shown(tx.doc(), d);
            h.check("stencils/building/device/address", t == "Bouton-poussoir\n1.1.5", format!("{t:?}"));
        }
    }
    let _ = tx.commit();
}

// paper-size masters on an escape plan at 1:100: a sign 10 mm on paper, the header's lettering from its height on paper
fn paper_check(h: &mut H, docs: &[(&str, Document)]) {
    let (Some(ep), Some(nd)) = (find(docs, "escape_plan"), find(docs, "net_docs")) else { return };
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = add_page(&mut doc, true, "1:100", 420.0, 297.0, 100.0) else { return };
    let mut eng = Engine::new();
    let mut tx = doc.transaction("paper");
    let sign = drop_lang(&mut tx, &mut eng, ep, page, "Emergency exit", (5000.0, 5000.0), 0).map(|s| single(tx.doc(), s, "Width") / MM);
    let head = at(&mut tx, &mut eng, ep, page, "Escape plan header", (21000.0, 27000.0), (40000.0, 2100.0), None)
        .map(|s| num(tx.doc(), s, Some(("Character", 0)), Some(RowKey::Index(0)), "Size") / MM);
    let cov = drop_lang(&mut tx, &mut eng, nd, page, "WLAN coverage", (20000.0, 15000.0), 0).map(|s| (single(tx.doc(), s, "Width") / MM, children(tx.doc(), s)));
    let mark = cov.as_ref().and_then(|(_, ch)| ch.iter().rev().nth(1).map(|&m| single(tx.doc(), m, "Width") / MM));
    let ok = sign.is_some_and(|w| (w - 1000.0).abs() < 1e-6)
        && head.is_some_and(|z| (z - 21.0 * 0.86).abs() < 1e-6)
        && cov.as_ref().is_some_and(|(w, _)| (w - 16000.0).abs() < 1e-6)
        && mark.is_some_and(|w| (w - 500.0).abs() < 1e-6);
    h.check("stencils/building/paper", ok, format!("sign {sign:?} mm (want 1000), header lettering {head:?} mm (want 18.06), coverage {:?} mm (want 16000), mark {mark:?} mm (want 500)", cov.as_ref().map(|c| c.0)));
    let _ = tx.commit();
}

// ---------------------------------------------------------------- the Visio counter-check

// every master of the three stencils, a page per stencil (smart home and network documentation at
// 1:1 on A3, the escape plan at 1:100): the shapes in rows by the size each instance really has
fn all_shapes_doc(docs: &[(&'static str, Document)]) -> Option<(Document, bool)> {
    let mut ok = true;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let mut eng = Engine::new();
    let mut pages = Vec::new();
    for (k, (folder, src)) in docs.iter().filter(|(f, _)| FOLDERS.contains(f)).enumerate() {
        let scale = if *folder == "escape_plan" { 100.0 } else { 1.0 };
        let title = String::from(diagram_core::instance::StencilTexts::of(src).name(0));
        pages.push((add_page(&mut doc, k == 0, &title, 420.0, 297.0, scale)?, title, scale));
    }
    netlab(&mut doc);
    for ((folder, src), (page, title, scale)) in docs.iter().filter(|(f, _)| FOLDERS.contains(f)).zip(pages) {
        let mut tx = doc.transaction("Alle Shapes");
        let _ = tx.rename_page(page, &title, folder);
        let (mut x, mut y, mut row_h) = (10.0 * scale, 287.0 * scale, 0.0f64);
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
            if x + w > 410.0 * scale && x > 10.0 * scale {
                x = 10.0 * scale;
                y -= row_h + 14.0 * scale;
                row_h = 0.0;
            }
            let d = [(x - bb[0] / MM) * MM, (y - h - bb[1] / MM) * MM];
            let _ = diagram_core::ops::move_shapes(&mut tx, &mut eng, &[s], d);
            recalc(&mut tx, &mut eng, s);
            x += w + 10.0 * scale;
            row_h = row_h.max(h);
        }
        let _ = tx.commit();
    }
    Some((doc, ok))
}

/// diagramiotest --write-jd34-gegenprobe DIR: the files for the Visio counter-check of JD34b --
/// schablonen/: the three stencils, metric and US; vorlagen/: escape_plan, smart_home and net_docs
/// (both measures, blank and with their starters) and a drawing made in German from each starter;
/// JD34-Probeblatt.vsdx; JD34-Alle-Shapes.vsdx (a page per stencil); each with <name>-erwartet.tsv
/// (the texts JFDiagrammer shows) and a PNG of every page
pub fn gegenprobe(dir: &str) -> i32 {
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
            if !FOLDERS.contains(&folder) {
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
                ok &= save_all(&mut doc, &format!("JD34-{folder}-{starter}"));
            }
        }
    }
    match probe_doc() {
        Some(mut doc) => ok &= save_all(&mut doc, "JD34-Probeblatt"),
        None => ok = false,
    }
    let docs = all_built();
    match all_shapes_doc(&docs) {
        Some((mut doc, good)) => {
            ok &= good;
            ok &= save_all(&mut doc, "JD34-Alle-Shapes");
        }
        None => ok = false,
    }
    if ok { 0 } else { 1 }
}
