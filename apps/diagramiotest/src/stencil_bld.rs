// stencil_bld -- (JD45) the building, security and factory stencils of apps/JFDiagrammer/stencils (Weitere
// Shapes › Pläne und Grundrisse › Gebäude und Sicherheit, category building; SH-160, SH-163, SH-167, SH-180,
// SH-189, SH-191, SH-198, SH-199, SH-200, SH-211, SH-212), written by stencils/make_building.py; own
// sources only
//
//   stencils/bld/<folder>/<measure>   both measures build; write -> read is the same; names and QuickInfos
//                       in five languages, the category building; the engine keeps nothing
//   stencils/bld/drop   every master dropped in French at 1:50 and recalculated: no error values
//   stencils/bld/names  every NameU once over the eleven stencils and in no other stencil
//   stencils/bld/actions every context menu row run on a fresh instance: no error values
//   stencils/bld/paper  a paper symbol keeps its size on paper on a plan of 1:100, a real thing its real size
//   stencils/bld/camera the camera's box is its field of view (range, angle) and only the camera without it
//   stencils/bld/stairs the straight stair's text gives its risers and going from the shape data
//   stencils/bld/dock   a door of SH-212 dropped on a wall snaps into it
//
//   diagramiotest --write-jd45-gegenprobe DIR   the files of the Visio counter-check: the stencils, the templates of
//                       VL-63 and their starters, the probe sheet, every master (a page per stencil at 1:50)
//
//   diagramiotest --write-jd45-probe DIR      probeblatt-jd45.vsdx and a PNG per page: structure and building
//                       core at 1:50, warehouse and plant at 1:50, a crime scene at 1:20, the plan symbols, a
//                       floor plan at 1:100 with walls, stairs, a lift, detectors, a camera with its field of
//                       view, an access reader and a row of pins
//   diagramiotest --write-jd45-overview DIR [--folder F]   <folder>-alle.png and -alle-kontrast.png

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::glue::{self, End, Target};
use diagram_core::instance::{self, MasterTexts};
use diagram_core::render::Options;
use diagram_core::{plan, CellAddr, DocKind, Document, Owner, PageRef, RowKey, SecKey, ShapeRef, SheetRef, Transaction, Unit, Value};
use diagram_io::stencil;
use diagram_io::vsdx::{self, Measure};
use diagram_view::export::raster;
use diagram_view::PageView;

use crate::stencil_structs::{none, put, set_single, sheet_doc};
use crate::templates::files_of;
use crate::{out, H};

const MM: f64 = 1.0 / 25.4;

/// the stencils of JD45 (folder names)
pub(crate) const FOLDERS: [&str; 11] = [
    "bld_structure", "bld_core", "bld_access", "bld_fire", "bld_video", "bld_evidence", "bld_warehouse", "bld_logistics", "bld_machines", "bld_resources",
    "bld_poi",
];

pub(crate) fn built(folder: &'static str) -> Result<Document, String> {
    stencil::build(&files_of("stencils", folder), Measure::Metric).map(|b| b.doc).map_err(|e| format!("stencils/{folder}/{e}"))
}

fn all_built() -> Vec<(&'static str, Document)> {
    let mut v = Vec::new();
    for f in FOLDERS {
        match built(f) {
            Ok(d) => v.push((f, d)),
            Err(e) => out(&format!("error: {e}\n")),
        }
    }
    match crate::stencil_plans::built("walls") {
        Ok(d) => v.push(("walls", d)),
        Err(e) => out(&format!("error: {e}\n")),
    }
    v
}

fn find<'d>(docs: &'d [(&str, Document)], f: &str) -> Option<&'d Document> {
    docs.iter().find(|(n, _)| *n == f).map(|(_, d)| d)
}

// ---------------------------------------------------------------- helpers

// a page of w x h paper mm at 1:scale, named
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

// a single cell's value (inches for lengths)
fn single(doc: &Document, s: ShapeRef, n: &str) -> f64 {
    doc.sym(n).and_then(|y| doc.resolve(SheetRef::Shape(s), &CellAddr::single(y)).num()).unwrap_or(0.0)
}

fn kids(doc: &Document, s: ShapeRef) -> Vec<ShapeRef> {
    crate::stencil_business::children(doc, s)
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
    let s = crate::stencil_business::put_1d(tx, src, page, nu, b, e);
    if s.is_none() {
        out(&format!("error: no master {nu}\n"));
    }
    let s = s?;
    recalc(tx, eng, s);
    Some(s)
}

fn turn(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, deg: f64) {
    set_single(tx, SheetRef::Shape(s), "Angle", deg * core::f64::consts::PI / 180.0, Some(Unit::Degrees));
    recalc(tx, eng, s);
}

fn prop_addr(tx: &mut Transaction, row: &str) -> CellAddr {
    CellAddr::row(SecKey::one(tx.intern("Property")), RowKey::Named(tx.intern(row)), tx.intern("Value"))
}

// a shape data value: a text
fn prop_text(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, row: &str, v: &str) {
    let a = prop_addr(tx, row);
    let t = tx.intern(v);
    let _ = tx.set_constant(SheetRef::Shape(s), &a, Value::Text(t), Some(Unit::Str));
    let _ = eng.recalc_cells(tx, &[(SheetRef::Shape(s), a)]);
    recalc(tx, eng, s);
}

// a shape data value: a number (with a unit)
fn prop_num(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, row: &str, v: f64, u: Option<Unit>) {
    let a = prop_addr(tx, row);
    let _ = tx.set_constant(SheetRef::Shape(s), &a, Value::Num(v), u);
    let _ = eng.recalc_cells(tx, &[(SheetRef::Shape(s), a)]);
    recalc(tx, eng, s);
}

fn label(tx: &mut Transaction, st: &Document, page: PageRef, p: (f64, f64), size: (f64, f64), t: &str) -> Option<ShapeRef> {
    put(tx, st, page, "Text box", p, size, Some(t), &none)
}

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

// walls with their ends glued round a closed polygon (drawing mm), thickness t mm
fn ring(tx: &mut Transaction, eng: &mut Engine, w: &Document, page: PageRef, pts: &[(f64, f64)], t: f64) -> Vec<ShapeRef> {
    let mut walls = Vec::new();
    for i in 0..pts.len() {
        if let Some(s) = line(tx, eng, w, page, "Wall", pts[i], pts[(i + 1) % pts.len()]) {
            crate::stencil_business::set_prop(tx, s, "Thickness", t * MM);
            recalc(tx, eng, s);
            walls.push(s);
        }
    }
    for i in 0..walls.len() {
        let next = walls[(i + 1) % walls.len()];
        if let Some((_, e)) = glue::ends(tx.doc(), walls[i]) {
            glue_near(tx, eng, walls[i], End::End, next, (e[0] / MM, e[1] / MM));
        }
    }
    walls
}

// an inner wall from b to e, thickness t, its ends joined to the walls it touches
fn inner(tx: &mut Transaction, eng: &mut Engine, w: &Document, page: PageRef, b: (f64, f64), e: (f64, f64), t: f64) -> Option<ShapeRef> {
    let s = line(tx, eng, w, page, "Wall", b, e)?;
    crate::stencil_business::set_prop(tx, s, "Thickness", t * MM);
    recalc(tx, eng, s);
    let _ = plan::join(tx, eng, Owner::Page(page), s, 20.0 * MM);
    Some(s)
}

// an opening (door, window) of `src` across b..e, snapped into the wall there
fn opening(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, b: (f64, f64), e: (f64, f64)) -> Option<ShapeRef> {
    let o = line(tx, eng, src, page, nu, b, e)?;
    let _ = plan::dock(tx, eng, Owner::Page(page), o, 50.0 * MM);
    recalc(tx, eng, o);
    Some(o)
}

// ---------------------------------------------------------------- the probe sheet

/// the probe drawing: 1 structure and building core at 1:50, 2 warehouse and plant at 1:50, 3 a crime
/// scene at 1:20, 4 plan symbols at 1:50, 5 a floor plan at 1:100
fn probe_doc() -> Option<Document> {
    let docs = all_built();
    let st = crate::stencil_business::built("standard").ok()?;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let p1 = add_page(&mut doc, true, "Rohbau und Kern 1:50", 420.0, 297.0, 50.0)?;
    let p2 = add_page(&mut doc, false, "Lager und Fabrik 1:50", 420.0, 297.0, 50.0)?;
    let p3 = add_page(&mut doc, false, "Tatort 1:20", 420.0, 297.0, 20.0)?;
    let p4 = add_page(&mut doc, false, "Plansymbole 1:50", 420.0, 297.0, 50.0)?;
    let p5 = add_page(&mut doc, false, "Grundriss 1:100", 420.0, 297.0, 100.0)?;
    netlab(&mut doc);
    let mut eng = crate::stencil_software::metrics_engine();
    let eng = &mut eng;
    let mut tx = doc.transaction("probe");
    page_build(&mut tx, eng, &docs, &st, p1);
    page_factory(&mut tx, eng, &docs, &st, p2);
    page_scene(&mut tx, eng, &docs, &st, p3);
    page_symbols(&mut tx, eng, &docs, &st, p4);
    page_plan(&mut tx, eng, &docs, &st, p5);
    let _ = tx.commit();
    Some(doc)
}

// a row of masters of one stencil from x0 along y (drawing mm), gap between their boxes; their pins on y
fn row(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, names: &[&str], x0: f64, y: f64, gap: f64) -> Vec<ShapeRef> {
    let mut x = x0;
    let mut out_ = Vec::new();
    for nu in names {
        let Some(s) = at(tx, eng, src, page, nu, (x, y), (0.0, 0.0), None) else { continue };
        let w = single(tx.doc(), s, "Width");
        let lx = single(tx.doc(), s, "LocPinX");
        set_single(tx, SheetRef::Shape(s), "PinX", x * MM + lx, Some(Unit::Millimeters));
        recalc(tx, eng, s);
        x += w / MM + gap;
        out_.push(s);
    }
    out_
}

fn page_build(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef) {
    // 1:50: the page is 21 000 x 14 850 drawing mm
    label(tx, st, p, (10500.0, 14500.0), (20000.0, 300.0), "JD45 Probeblatt 1: Rohbau und Gebäudekern in echter Größe, 1:50 (Design NetLab)");
    // ---- SH-212: a wall with the doors and windows in it, columns, a beam and a grid line
    if let Some(sx) = find(docs, "bld_structure") {
        label(tx, st, p, (10500.0, 13900.0), (20000.0, 300.0), "Wände, Rohbau und Tragwerk (SH-212): Außenwand mit Tür, Karusselltür, Schiebetür, Falttür, Fenster (eingerastet); Stützen, Unterzug, Rasterachse");
        line(tx, eng, sx, p, "Exterior wall", (700.0, 12300.0), (14000.0, 12300.0));
        let y = 12300.0;
        for (nu, x0, wd) in [("Door (structure)", 1200.0, 885.0), ("Revolving door", 3000.0, 2000.0), ("Sliding door", 6200.0, 1010.0), ("Folding door", 8300.0, 1010.0), ("Window (structure)", 10300.0, 1760.0)] {
            opening(tx, eng, sx, p, nu, (x0, y), (x0 + wd, y));
        }
        at(tx, eng, sx, p, "Rectangular column", (15000.0, 12300.0), (0.0, 0.0), None);
        at(tx, eng, sx, p, "Round column", (16200.0, 12300.0), (0.0, 0.0), None);
        line(tx, eng, sx, p, "Wall (structure)", (17000.0, 12300.0), (20400.0, 12300.0));
        line(tx, eng, sx, p, "Beam", (14600.0, 11300.0), (20400.0, 11300.0));
        line(tx, eng, sx, p, "Grid line", (15000.0, 10600.0), (20400.0, 10600.0));
    }
    // ---- SH-180: stairs, lift, ramp, landing, shaft, sanitary objects
    if let Some(c) = find(docs, "bld_core") {
        label(tx, st, p, (10500.0, 9900.0), (20000.0, 300.0), "Gebäudekern (SH-180): Treppen nach DIN 1356 (Steigungen aus den Shape-Daten: 16 und 10), Aufzug, Rampe, Podest, Schacht, Sanitärobjekte (DIN 18022)");
        row(tx, eng, c, p, &["Straight stair", "Spiral stair", "Passenger lift", "Landing", "Service shaft", "Water closet", "Hand basin", "Wall urinal"], 700.0, 7000.0, 700.0);
        at(tx, eng, c, p, "Ramp", (18500.0, 7000.0), (1200.0, 4000.0), None);
        // a second straight stair with 10 risers, turned to run to the right
        if let Some(s) = at(tx, eng, c, p, "Straight stair", (4000.0, 2200.0), (1100.0, 2800.0), None) {
            prop_num(tx, eng, s, "Steps", 10.0, None);
            turn(tx, eng, s, -90.0);
        }
    }
}

fn page_factory(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef) {
    label(tx, st, p, (10500.0, 14500.0), (20000.0, 300.0), "JD45 Probeblatt 2: Lager (SH-191), Fabrik – Lager und Verteilung (SH-198), Fabrik – Maschinen (SH-199), echte Größe 1:50");
    if let Some(wh) = find(docs, "bld_warehouse") {
        label(tx, st, p, (10500.0, 13900.0), (20000.0, 300.0), "Lager – Versand und Warenannahme (SH-191): Ladebucht, Container, Öltank, Rolltor (in die Wand eingerastet)");
        row(tx, eng, wh, p, &["Loading bay", "Shipping container 20 ft", "Oil tank"], 700.0, 11300.0, 700.0);
        if let Some(sx) = find(docs, "bld_structure") {
            line(tx, eng, sx, p, "Wall (structure)", (14600.0, 11300.0), (20400.0, 11300.0));
        }
        opening(tx, eng, wh, p, "Roller shutter door", (16000.0, 11300.0), (19000.0, 11300.0));
    }
    if let Some(lg) = find(docs, "bld_logistics") {
        label(tx, st, p, (10500.0, 8900.0), (20000.0, 300.0), "Fabrik – Lager und Verteilung (SH-198): Gabelstapler, Europalette, Palettenregal, Rollenbahn, Brückenkran");
        row(tx, eng, lg, p, &["Electric forklift", "Euro pallet", "Pallet rack", "Roller conveyor"], 700.0, 7600.0, 600.0);
        at(tx, eng, lg, p, "Bridge crane", (16600.0, 6400.0), (8000.0, 4600.0), None);
    }
    if let Some(mc) = find(docs, "bld_machines") {
        label(tx, st, p, (6000.0, 3900.0), (11000.0, 300.0), "Fabrik – Maschinen und Einrichtungen (SH-199)");
        row(tx, eng, mc, p, &["CNC lathe", "Pillar drill", "Workbench", "Air compressor", "Operator"], 700.0, 2200.0, 600.0);
    }
}

fn page_scene(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef) {
    // 1:20: the page is 8 400 x 5 940 drawing mm
    label(tx, st, p, (4200.0, 5750.0), (8000.0, 120.0), "JD45 Probeblatt 3: Beweismittel (SH-167) – eine Tatortskizze 1:20: Gegenstände in echter Größe, Spurenmarken und Kamerastandort in Papiergröße");
    let (Some(ev), Some(w), Some(sx)) = (find(docs, "bld_evidence"), find(docs, "walls"), find(docs, "bld_structure")) else { return };
    // a corner of a room: two walls and a door
    let _ = ring(tx, eng, w, p, &[(600.0, 600.0), (7800.0, 600.0), (7800.0, 5300.0), (600.0, 5300.0)], 240.0);
    opening(tx, eng, sx, p, "Door (structure)", (6200.0, 600.0), (7085.0, 600.0));
    if let Some(b) = at(tx, eng, ev, p, "Body outline", (3600.0, 3000.0), (0.0, 0.0), None) {
        turn(tx, eng, b, 15.0);
    }
    at(tx, eng, ev, p, "Blood pool", (4700.0, 3500.0), (0.0, 0.0), None);
    at(tx, eng, ev, p, "Pistol", (2200.0, 1900.0), (0.0, 0.0), None);
    if let Some(k) = at(tx, eng, ev, p, "Knife", (5600.0, 2200.0), (0.0, 0.0), None) {
        turn(tx, eng, k, 30.0);
    }
    at(tx, eng, ev, p, "Footprints", (6500.0, 1500.0), (0.0, 0.0), None);
    for (n, x, y) in [("1", 2200.0, 1650.0), ("2", 5600.0, 1950.0), ("3", 6500.0, 1050.0), ("4", 4700.0, 3850.0)] {
        if let Some(m) = at(tx, eng, ev, p, "Evidence marker", (x, y), (0.0, 0.0), None) {
            prop_text(tx, eng, m, "Number", n);
        }
    }
    if let Some(c) = at(tx, eng, ev, p, "Camera position", (1300.0, 4600.0), (0.0, 0.0), None) {
        turn(tx, eng, c, -35.0);
    }
}

fn page_symbols(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef) {
    label(tx, st, p, (10500.0, 14500.0), (20000.0, 300.0), "JD45 Probeblatt 4: Plansymbole in Papiergröße (1:50), Design NetLab; der Name unter dem Symbol aus den Shape-Daten");
    let rows: [(&str, &str, &[&str], f64); 6] = [
        ("bld_access", "Alarm und Zutrittskontrolle (SH-160), eigene Plansymbole", &["Card reader", "Keypad", "Biometric access reader", "Electric lock", "Exit button", "Turnstile", "Barrier"], 13300.0),
        ("bld_video", "Videoüberwachung (SH-211): Melder und Technik; rechts Kamera und Schwenkkamera mit Blickfeld in echter Größe", &["Intruder motion detector", "Glass break detector", "Video monitor", "Video recorder"], 11600.0),
        ("bld_fire", "Brandmelder und Feuerwehr (SH-163), rot nach der Art von DIN 14034-6 (Deutung); Einbauort: Raum, Zwischendecke, Doppelboden", &["Point smoke detector", "Heat detector", "Flame detector", "Manual fire alarm button", "Fire alarm panel", "Sounder"], 9900.0),
        ("bld_evidence", "Beweismittel (SH-167): Spurenmarke und Kamerastandort", &["Evidence marker", "Camera position"], 8200.0),
        ("bld_resources", "Ressourcen (SH-200): Posten, Person, Raumbericht; unten Räume mit Daten in einer Grenze (echte Größe)", &["Asset", "Occupant", "Room report"], 6500.0),
        ("bld_poi", "Interessante Punkte (SH-189): Pins mit eigenen Piktogrammen (aus SH-274 und SH-E08)", &[], 4700.0),
    ];
    let mut report = None;
    for (f, title, names, y) in rows {
        let Some(src) = find(docs, f) else { continue };
        label(tx, st, p, (10500.0, y + 700.0), (20000.0, 300.0), title);
        let names: Vec<String> = if names.is_empty() { src.masters().map(|m| MasterTexts::of(src, m).name_u).collect() } else { names.iter().map(|s| String::from(*s)).collect() };
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let v = row(tx, eng, src, p, &refs, 700.0, y, 600.0);
        if f == "bld_resources" {
            report = v.last().copied();
        }
        if f == "bld_fire" {
            // the detectors' places: room, false ceiling, raised floor
            if let Some(&s) = v.get(1) {
                act(tx, eng, s, "Place1");
            }
            if let Some(&s) = v.get(2) {
                act(tx, eng, s, "Place2");
            }
        }
    }
    // a camera and a pan camera with their fields at 1:50, rooms with data in a boundary
    if let Some(vd) = find(docs, "bld_video") {
        if let Some(k) = at(tx, eng, vd, p, "Surveillance camera", (12600.0, 11600.0), (0.0, 0.0), None) {
            prop_num(tx, eng, k, "Range", 3500.0 * MM, Some(Unit::Meters));
        }
        if let Some(k) = at(tx, eng, vd, p, "PTZ camera", (18800.0, 11000.0), (0.0, 0.0), None) {
            prop_num(tx, eng, k, "Range", 1800.0 * MM, Some(Unit::Meters));
            prop_text(tx, eng, k, "Name", "K2");
        }
    }
    if let Some(rs) = find(docs, "bld_resources") {
        at(tx, eng, rs, p, "Boundary", (5000.0, 1900.0), (8600.0, 3000.0), Some("Abteilung Vertrieb"));
        for (x, name, no) in [(2900.0, "Büro", "1.01"), (7000.0, "Besprechung", "1.02")] {
            if let Some(r) = at(tx, eng, rs, p, "Space", (x, 1800.0), (3800.0, 2200.0), None) {
                prop_text(tx, eng, r, "Name", name);
                prop_text(tx, eng, r, "Number", no);
            }
        }
    }
    // the text the app writes into the report (legend.rs, lists): its name, a line per room
    if let Some(r) = report {
        let _ = tx.set_text(r, Some(diagram_core::Text::plain("Raumbericht\nBesprechung 1.02 8,36 m² – Raum\nBüro 1.01 8,36 m² – Raum")));
    }
}

fn act(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, row: &str) {
    let a = CellAddr::row(SecKey::one(tx.intern("Actions")), RowKey::Named(tx.intern(row)), tx.intern("Action"));
    let _ = eng.run_action(tx, SheetRef::Shape(s), &a);
    recalc(tx, eng, s);
}

// the floor plan (drawing mm at 1:100): an office floor 20 x 12 m with a corridor and a stair core
fn page_plan(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef) {
    label(tx, st, p, (21000.0, 28500.0), (40000.0, 600.0), "JD45 Probeblatt 5: Grundriss 1:100 – Wände (JD31), Treppe und Aufzug (SH-180), Melder (SH-163), Kamera mit Blickfeld (SH-211), Zutritt (SH-160), Pins (SH-189)");
    let (Some(w), Some(sx), Some(core), Some(fire), Some(video), Some(acc), Some(poi)) =
        (find(docs, "walls"), find(docs, "bld_structure"), find(docs, "bld_core"), find(docs, "bld_fire"), find(docs, "bld_video"), find(docs, "bld_access"), find(docs, "bld_poi"))
    else {
        return;
    };
    let (x0, y0, x1, y1) = (11000.0, 9000.0, 31000.0, 21000.0);
    let (cy0, cy1) = (14000.0, 16000.0);
    let _ = ring(tx, eng, w, p, &[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], 365.0);
    // corridor walls, the stair core (left, below the corridor), rooms
    inner(tx, eng, w, p, (x0, cy0), (x1, cy0), 240.0);
    inner(tx, eng, w, p, (x0, cy1), (x1, cy1), 240.0);
    inner(tx, eng, w, p, (x0 + 5000.0, y0), (x0 + 5000.0, cy0), 240.0);
    inner(tx, eng, w, p, (x0 + 11000.0, y0), (x0 + 11000.0, cy0), 115.0);
    inner(tx, eng, w, p, (x0 + 7000.0, cy1), (x0 + 7000.0, y1), 115.0);
    inner(tx, eng, w, p, (x0 + 14000.0, cy1), (x0 + 14000.0, y1), 115.0);
    // doors: the entrance at the left end of the corridor, room doors
    opening(tx, eng, sx, p, "Door (structure)", (x0, cy0 + 500.0), (x0, cy0 + 1500.0));
    for (bx, by, ex) in [(2000.0, cy0, 3010.0), (7000.0, cy0, 8010.0), (13000.0, cy0, 14010.0), (4000.0, cy1, 5010.0), (10000.0, cy1, 11010.0), (16000.0, cy1, 17010.0)] {
        opening(tx, eng, sx, p, "Door (structure)", (x0 + bx, by), (x0 + ex, by));
    }
    for (a, b) in [(1500.0, 3500.0), (8000.0, 10000.0), (15000.0, 18000.0)] {
        opening(tx, eng, sx, p, "Window (structure)", (x0 + a, y1), (x0 + b, y1));
        opening(tx, eng, sx, p, "Window (structure)", (x0 + a + 500.0, y0), (x0 + b + 500.0, y0));
    }
    // the stair core: a straight stair, the lift and a shaft
    at(tx, eng, core, p, "Straight stair", (x0 + 1000.0, y0 + 2300.0), (1000.0, 4200.0), None);
    at(tx, eng, core, p, "Passenger lift", (x0 + 3300.0, y0 + 1300.0), (0.0, 0.0), None);
    at(tx, eng, core, p, "Service shaft", (x0 + 4400.0, y0 + 3600.0), (0.0, 0.0), None);
    // three detectors in rooms, a manual call point at the entrance, the fire alarm panel
    for (x, y, n) in [(x0 + 8000.0, y0 + 2500.0, "1/1"), (x0 + 10500.0, y1 - 2500.0, "1/2"), (x0 + 3000.0, y1 - 2500.0, "1/3")] {
        if let Some(d) = at(tx, eng, fire, p, "Point smoke detector", (x, y), (0.0, 0.0), None) {
            prop_text(tx, eng, d, "Name", n);
        }
    }
    at(tx, eng, fire, p, "Manual fire alarm button", (x0 + 1300.0, cy0 + 520.0), (0.0, 0.0), None);
    at(tx, eng, fire, p, "Fire alarm panel", (x0 + 1200.0, cy1 + 900.0), (0.0, 0.0), None);
    // the camera at the entrance, looking along the corridor
    if let Some(k) = at(tx, eng, video, p, "Surveillance camera", (x0 + 600.0, cy0 + 1000.0), (0.0, 0.0), None) {
        prop_num(tx, eng, k, "Range", 12000.0 * MM, Some(Unit::Meters));
        prop_num(tx, eng, k, "ViewAngle", 50.0, None);
    }
    // the access reader beside the door of the room at the right
    if let Some(r) = at(tx, eng, acc, p, "Card reader", (x0 + 14600.0, cy0 + 520.0), (0.0, 0.0), None) {
        prop_text(tx, eng, r, "Name", "Z1");
    }
    // pins in front of the building
    let mut x = x0;
    for nu in ["You are here pin", "Toilets pin", "Accessible pin", "Escape route pin", "First aid pin", "Fire extinguisher pin", "Information pin", "Restaurant pin", "Coffee pin", "Parking pin"] {
        at(tx, eng, poi, p, nu, (x, 5500.0), (0.0, 0.0), None);
        x += 2200.0;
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

/// diagramiotest --write-jd45-probe DIR
pub fn probe(dir: &str) -> i32 {
    let Some(mut doc) = probe_doc() else { return 1 };
    let mut ok = crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd45.vsdx"));
    let pages: Vec<PageRef> = doc.pages().collect();
    for (k, &pg) in pages.iter().enumerate() {
        ok &= render_page(&mut doc, pg, &format!("{dir}/probeblatt-jd45-{}.png", k + 1), 150.0);
    }
    if ok { 0 } else { 1 }
}

/// diagramiotest --write-jd45-overview DIR [--folder F]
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

// ---------------------------------------------------------------- the checks (stencils/bld)

/// diagramiotest --check --only stencils/bld
pub fn run(h: &mut H) {
    use diagram_core::instance::StencilTexts;
    for folder in FOLDERS {
        for m in [Measure::Metric, Measure::Us] {
            let tag = format!("stencils/bld/{folder}/{}", if m == Measure::Us { "us" } else { "metric" });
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
            h.check(&format!("{tag}/masters"), n > 0 && five && st.category == "building" && st.names.iter().all(|x| !x.is_empty()), format!("{n} masters, five languages {five}, category {}", st.category));
            let (cells, written, bad) = crate::stencil_shapes::engine_state(&doc);
            let bad: Vec<String> = bad.into_iter().filter(|b| !crate::stencil_plans::env_dependent(b)).collect();
            h.check(&format!("{tag}/engine"), bad.is_empty() && written == 0, format!("{cells} formula cells, {written} changed, kept {bad:?}"));
        }
    }
    let docs = all_built();
    if docs.len() != FOLDERS.len() + 1 {
        return;
    }
    drop_all(h, &docs);
    names(h, &docs);
    actions(h, &docs);
    paper_real(h, &docs);
    camera(h, &docs);
    stairs(h, &docs);
    dock(h, &docs);
}

// ---------------------------------------------------------------- behaviour

fn master_shape(doc: &Document, m: diagram_core::MasterRef) -> Option<ShapeRef> {
    doc.master(m).and_then(|x| x.master_shape()).map(|slot| ShapeRef { owner: Owner::Master(m), slot })
}

// the rows of a shape's Actions section that do something (not a list's parent row with Action 0)
fn action_rows(doc: &Document, s: ShapeRef) -> Vec<String> {
    let mut out = Vec::new();
    let (Some(sec), Some(act)) = (doc.sym("Actions"), doc.sym("Action")) else { return out };
    for r in doc.rows(SheetRef::Shape(s), SecKey::one(sec)) {
        let RowKey::Named(n) = r.key else { continue };
        let a = CellAddr::row(SecKey::one(sec), r.key, act);
        let r = doc.resolve(SheetRef::Shape(s), &a);
        if !r.cell.is_some_and(|c| matches!(c.formula, diagram_core::Formula::Expr(f) if doc.str(f).contains("SETF"))) {
            continue;
        }
        out.push(String::from(doc.str(n)));
    }
    out
}

fn user_num(doc: &Document, s: ShapeRef, n: &str) -> Option<f64> {
    let (sec, row, val) = (doc.sym("User")?, doc.sym(n)?, doc.sym("Value")?);
    doc.resolve(SheetRef::Shape(s), &CellAddr::row(SecKey::one(sec), RowKey::Named(row), val)).num()
}

// a page at 1:scale (A3) with one instance of `nu` from `src` at (x, y) drawing mm
fn one_at(src: &Document, nu: &str, scale: f64) -> Option<(Document, PageRef, ShapeRef)> {
    let (mut doc, page) = sheet_doc(420.0 * scale, 297.0 * scale)?;
    {
        let mut tx = doc.transaction("scale");
        set_single(&mut tx, SheetRef::Page(page), "DrawingScale", scale * MM, Some(Unit::Millimeters));
        set_single(&mut tx, SheetRef::Page(page), "DrawingScaleType", if scale == 1.0 { 0.0 } else { 4.0 }, None);
        let _ = tx.commit();
    }
    let mut tx = doc.transaction("one");
    let mut eng = crate::stencil_software::metrics_engine();
    let s = at(&mut tx, &mut eng, src, page, nu, (210.0 * scale, 148.0 * scale), (0.0, 0.0), None)?;
    let _ = tx.commit();
    Some((doc, page, s))
}

// every context menu row on a fresh instance: no error values
fn actions(h: &mut H, docs: &[(&str, Document)]) {
    let mut n = 0;
    let mut bad_rows = Vec::new();
    for (folder, src) in docs {
        if !FOLDERS.contains(folder) {
            continue;
        }
        for m in src.masters() {
            let nu = MasterTexts::of(src, m).name_u;
            let Some(ms) = master_shape(src, m) else { continue };
            let rows = action_rows(src, ms);
            if rows.is_empty() {
                continue;
            }
            let Some((doc0, _, s)) = one_at(src, &nu, 50.0) else { continue };
            for row in rows {
                n += 1;
                let mut doc = doc0.clone();
                let mut tx = doc.transaction("act");
                let mut eng = crate::stencil_software::metrics_engine();
                act(&mut tx, &mut eng, s, &row);
                let _ = tx.commit();
                let (_, _, bad) = crate::stencil_shapes::engine_state(&doc);
                let bad: Vec<String> = bad.into_iter().filter(|b| !crate::stencil_plans::env_dependent(b)).collect();
                if !bad.is_empty() {
                    bad_rows.push(format!("{nu}/{row}: {bad:?}"));
                }
            }
        }
    }
    h.check("stencils/bld/actions", bad_rows.is_empty() && n >= 10, format!("{n} context menu rows, errors {bad_rows:?}"));
}

// a paper symbol keeps its size on paper at 1:100, a real thing its real size
fn paper_real(h: &mut H, docs: &[(&str, Document)]) {
    let (Some(fire), Some(core)) = (find(docs, "bld_fire"), find(docs, "bld_core")) else { return };
    let w_sym = one_at(fire, "Point smoke detector", 100.0).map(|(d, _, s)| single(&d, s, "Width") / MM).unwrap_or(0.0);
    let w_lift = one_at(core, "Passenger lift", 100.0).map(|(d, _, s)| single(&d, s, "Width") / MM).unwrap_or(0.0);
    h.check("stencils/bld/paper", (w_sym - 800.0).abs() < 1.0 && (w_lift - 1600.0).abs() < 1.0, format!("smoke detector {w_sym:.0} mm (want 800 = 8 mm on paper), lift {w_lift:.0} mm (want 1600)"));
}

// the camera's box is its field of view; without it only the camera
fn camera(h: &mut H, docs: &[(&str, Document)]) {
    let Some(v) = find(docs, "bld_video") else { return };
    let Some((mut doc, _, s)) = one_at(v, "Surveillance camera", 100.0) else {
        h.check("stencils/bld/camera", false, String::from("no camera"));
        return;
    };
    let mut tx = doc.transaction("camera");
    let mut eng = crate::stencil_software::metrics_engine();
    prop_num(&mut tx, &mut eng, s, "Range", 12000.0 * MM, Some(Unit::Meters));
    prop_num(&mut tx, &mut eng, s, "ViewAngle", 60.0, None);
    let (w1, h1) = (single(tx.doc(), s, "Width") / MM, single(tx.doc(), s, "Height") / MM);
    act(&mut tx, &mut eng, s, "ShowView");
    let (w2, h2) = (single(tx.doc(), s, "Width") / MM, single(tx.doc(), s, "Height") / MM);
    let _ = tx.commit();
    // 7 mm and 4 mm of camera on paper at 1:100; the field 12 m long and 2 x 12 m x sin 30° = 12 m wide
    let ok = (w1 - 12700.0).abs() < 2.0 && (h1 - 12000.0).abs() < 2.0 && (w2 - 700.0).abs() < 2.0 && (h2 - 400.0).abs() < 2.0;
    h.check("stencils/bld/camera", ok, format!("with the field {w1:.0} x {h1:.0} mm (want 12700 x 12000), without {w2:.0} x {h2:.0} mm (want 700 x 400)"));
}

// the straight stair's text gives its risers, riser and going
fn stairs(h: &mut H, docs: &[(&str, Document)]) {
    let Some(c) = find(docs, "bld_core") else { return };
    let Some((mut doc, _, s)) = one_at(c, "Straight stair", 50.0) else { return };
    let mut tx = doc.transaction("stairs");
    let mut eng = crate::stencil_software::metrics_engine();
    prop_num(&mut tx, &mut eng, s, "Steps", 12.0, None);
    let t = diagram_core::field::plain(tx.doc(), s);
    let n = user_num(tx.doc(), s, "N").unwrap_or(0.0);
    let _ = tx.commit();
    // 4.20 m / 12 = 35 cm going
    h.check("stencils/bld/stairs", n == 12.0 && t.contains("12") && t.contains("17") && t.contains("35"), format!("N {n}, text {t:?}"));
}

// a door of SH-212 dropped on a wall snaps into it and takes its thickness
fn dock(h: &mut H, docs: &[(&str, Document)]) {
    let Some(sx) = find(docs, "bld_structure") else { return };
    let Some((mut doc, page)) = sheet_doc(420.0 * 50.0, 297.0 * 50.0) else { return };
    {
        let mut tx = doc.transaction("scale");
        set_single(&mut tx, SheetRef::Page(page), "DrawingScale", 50.0 * MM, Some(Unit::Millimeters));
        set_single(&mut tx, SheetRef::Page(page), "DrawingScaleType", 4.0, None);
        let _ = tx.commit();
    }
    let mut tx = doc.transaction("dock");
    let mut eng = crate::stencil_software::metrics_engine();
    let mut fails = Vec::new();
    let Some(wall) = line(&mut tx, &mut eng, sx, page, "Exterior wall", (1000.0, 5000.0), (25000.0, 5000.0)) else { return };
    let mut x = 1500.0;
    let names: Vec<String> = sx
        .masters()
        .filter_map(|m| {
            let ms = master_shape(sx, m)?;
            user_num(sx, ms, "JFD_Opening").map(|_| MasterTexts::of(sx, m).name_u)
        })
        .collect();
    for nu in &names {
        let Some(o) = line(&mut tx, &mut eng, sx, page, nu, (x, 5000.0), (x + 1000.0, 5000.0)) else {
            fails.push(format!("{nu}: no drop"));
            continue;
        };
        let fit = plan::dock(&mut tx, &mut eng, Owner::Page(page), o, 50.0 * MM);
        recalc(&mut tx, &mut eng, o);
        let thick = single(tx.doc(), o, "Height") / MM;
        if !matches!(fit, Ok(Some(_))) || (thick - 365.0).abs() > 0.5 {
            fails.push(format!("{nu}: docked {:?}, height {thick:.1}", fit.map(|f| f.is_some())));
        }
        x += 1100.0;
    }
    let _ = wall;
    let _ = tx.commit();
    h.check("stencils/bld/dock", fails.is_empty() && names.len() >= 15, format!("{} openings, failed {fails:?}", names.len()));
}

// ---------------------------------------------------------------- the Visio counter-check

/// every master of the stencils at 1:50 (A2 landscape), a page per stencil and further pages where one is full; a
/// door or window in a short wall
fn all_shapes_doc(docs: &[(&'static str, Document)]) -> Option<(Document, bool, Vec<String>)> {
    let mut ok = true;
    let st = crate::stencil_business::built("standard").ok()?;
    let sx = find(docs, "bld_structure")?;
    // the layout first (paper mm): per master its page (of its stencil), the middle of its box and its size
    struct Item {
        folder: &'static str,
        sheet: usize,
        m: diagram_core::MasterRef,
        c: (f64, f64),
        w: f64,
        hh: f64,
        top: f64,
    }
    let (left, right, top0) = (12.0, 582.0, 405.0);
    let mut items: Vec<Item> = Vec::new();
    let mut sheets: Vec<(&'static str, usize)> = Vec::new();
    for (folder, src) in docs.iter() {
        if !FOLDERS.contains(folder) {
            continue;
        }
        let (mut x, mut top, mut row_h, mut sheet) = (left, top0, 0.0f64, 0usize);
        sheets.push((*folder, 0));
        for m in src.masters() {
            let Some(ms) = master_shape(src, m) else { continue };
            let one_d = glue::is_one_d(src, ms);
            let scale = 1.0 / master_scale(src, m);
            let (w, hh) = if one_d { (60.0, 12.0) } else { (single(src, ms, "Width") / MM * scale, single(src, ms, "Height") / MM * scale) };
            let (w, hh) = (w.clamp(12.0, 220.0), hh.clamp(8.0, 140.0));
            if x + w > right {
                x = left;
                top -= row_h + 16.0;
                row_h = 0.0;
            }
            if top - hh - 8.0 < 5.0 {
                sheet += 1;
                sheets.push((*folder, sheet));
                x = left;
                top = top0;
                row_h = 0.0;
            }
            items.push(Item { folder, sheet, m, c: (x + w * 0.5, top - hh * 0.5), w, hh, top });
            x += w.max(40.0) + 10.0;
            row_h = row_h.max(hh);
        }
    }
    // the pages
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let mut tags = Vec::new();
    let mut pages: Vec<((&'static str, usize), PageRef)> = Vec::new();
    for (k, &(folder, sheet)) in sheets.iter().enumerate() {
        let Some(src) = find(docs, folder) else { continue };
        let title = String::from(diagram_core::instance::StencilTexts::of(src).name(0));
        let (name, tag) = if sheet == 0 { (title, String::from(folder)) } else { (format!("{title} {}", sheet + 1), format!("{folder}-{}", sheet + 1)) };
        let Some(p) = add_page(&mut doc, k == 0, &name, 594.0, 420.0, 50.0) else {
            ok = false;
            continue;
        };
        tags.push(tag);
        pages.push(((folder, sheet), p));
    }
    netlab(&mut doc);
    let mut tx = doc.transaction("Alle Shapes");
    let mut eng = crate::stencil_software::metrics_engine();
    for it in &items {
        let Some(src) = find(docs, it.folder) else { continue };
        let Some(&(_, page)) = pages.iter().find(|(k, _)| *k == (it.folder, it.sheet)) else { continue };
        let Some(ms) = master_shape(src, it.m) else { continue };
        let t = MasterTexts::of(src, it.m);
        let one_d = glue::is_one_d(src, ms);
        let opening = user_num(src, ms, "JFD_Opening").is_some();
        let (cx, cy) = it.c;
        let s = if one_d {
            if opening {
                line(&mut tx, &mut eng, sx, page, "Wall (structure)", ((cx - 30.0) * 50.0, cy * 50.0), ((cx + 30.0) * 50.0, cy * 50.0));
            }
            line(&mut tx, &mut eng, src, page, &t.name_u, ((cx - 20.0) * 50.0, cy * 50.0), ((cx + 20.0) * 50.0, cy * 50.0))
        } else {
            at(&mut tx, &mut eng, src, page, &t.name_u, (cx * 50.0, cy * 50.0), (0.0, 0.0), None)
        };
        let Some(s) = s else {
            ok = false;
            continue;
        };
        if opening {
            let _ = plan::dock(&mut tx, &mut eng, Owner::Page(page), s, 50.0 * MM);
            recalc(&mut tx, &mut eng, s);
        }
        put(&mut tx, &st, page, "Text box", (cx * 50.0, (it.top - it.hh - 5.0) * 50.0), (it.w.max(40.0) * 50.0, 250.0), Some(&t.names[0]), &crate::stencil_business::centred);
    }
    let _ = tx.commit();
    Some((doc, ok, tags))
}

// the master's scale for the layout: real things (wider than 100 mm, master pages at 1:50) or paper symbols
fn master_scale(src: &Document, m: diagram_core::MasterRef) -> f64 {
    let w = master_shape(src, m).map(|s| single(src, s, "Width") / MM).unwrap_or(0.0);
    if w > 100.0 { 50.0 } else { 1.0 }
}

/// diagramiotest --write-jd45-gegenprobe DIR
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
                let Ok(l) = diagram_io::vsdx::read(&bytes, &diagram_io::vsdx::Limits::VSDX) else {
                    ok = false;
                    continue;
                };
                let mut doc = l.doc;
                diagram_io::template::to_drawing(&mut doc, 0);
                let Some(page) = doc.pages().next() else { continue };
                let name = format!("JD45-{folder}-{starter}");
                ok &= crate::stencil_business::save(&doc, &format!("{dir}/{name}.vsdx"));
                ok &= render_page(&mut doc, page, &format!("{dir}/{name}.png"), 110.0);
            }
        }
    }
    match probe_doc() {
        Some(doc) => ok &= crate::stencil_business::save(&doc, &format!("{dir}/JD45-Probeblatt.vsdx")),
        None => ok = false,
    }
    let docs = all_built();
    let Some((mut doc, good, tags)) = all_shapes_doc(&docs) else { return 1 };
    ok &= good;
    ok &= crate::stencil_business::save(&doc, &format!("{dir}/JD45-Alle-Shapes.vsdx"));
    let pages: Vec<PageRef> = doc.pages().collect();
    for (&p, tag) in pages.iter().zip(&tags) {
        ok &= render_page(&mut doc, p, &format!("{dir}/JD45-Alle-Shapes-{tag}.png"), 110.0);
    }
    if ok { 0 } else { 1 }
}

/// the templates of VL-63 (JD45)
pub(crate) const TEMPLATES: [&str; 5] = ["ceiling_plan", "site_plan", "space_plan", "plant_layout", "security_plan"];

// every NameU of the JD45 stencils once, and in no other stencil (a drawing may hold masters of several stencils);
// (JD47) a true copy of a building master in another stencil (the outdoor stencils' compass and reference point)
// keeps its NameU: it is the same master (copy_of_ours); a copy that differs in anything still clashes
fn names(h: &mut H, docs: &[(&str, Document)]) {
    use alloc::collections::BTreeMap;
    let mut ours: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for (folder, src) in docs.iter().filter(|(f, _)| FOLDERS.contains(f)) {
        for m in src.masters() {
            ours.entry(MasterTexts::of(src, m).name_u).or_default().push(folder);
        }
    }
    let twice: Vec<String> = ours.iter().filter(|(_, f)| f.len() > 1).map(|(n, f)| format!("{n} {f:?}")).collect();
    let mut clash = Vec::new();
    if let Ok(all) = crate::templates::stencils(Measure::Metric) {
        for b in all.iter().filter(|b| !FOLDERS.contains(&b.file.as_str())) {
            for m in b.doc.masters() {
                let nu = MasterTexts::of(&b.doc, m).name_u;
                if ours.contains_key(&nu) && !copy_of_ours(&b.file, &nu) {
                    clash.push(format!("{nu} ({})", b.file));
                }
            }
        }
    }
    h.check("stencils/bld/names", twice.is_empty() && clash.is_empty(), format!("{} NameU, in two stencils {twice:?}, also elsewhere {clash:?}", ours.len()));
}

// (JD47) stencil `file` has the master `nu` as a true copy of a building master: its source's first line names
// "Kopie von stencils/<a JD45 folder>/<file>.master" and the rest of it (NameU, names, QuickInfos, cells, geometry:
// everything but that comment line) is byte for byte the source of that original
fn copy_of_ours(file: &str, nu: &str) -> bool {
    fn body(t: &str) -> &str {
        t.split_once('\n').map_or("", |x| x.1)
    }
    let Some(f) = crate::templates::SOURCES.iter().find(|x| x.0 == "stencils" && x.1 == file).map(|x| x.1) else { return false };
    let src = files_of("stencils", f);
    let Some(list) = src("stencil.txt") else { return false };
    let masters = list.lines().find_map(|l| l.strip_prefix("masters:")).unwrap_or("");
    let want = format!("master: {nu}");
    masters.split(',').map(str::trim).filter(|m| !m.is_empty()).any(|m| {
        let Some(t) = src(&format!("{m}.master")).map(|t| t.replace("\r\n", "\n")) else { return false };
        if !t.lines().any(|l| l.trim_end() == want) {
            return false;
        }
        let first = t.lines().next().unwrap_or("");
        let Some(path) = first.split_once("Kopie von stencils/").and_then(|x| x.1.split_once(".master")).map(|x| x.0) else { return false };
        let Some((bf, bm)) = path.split_once('/') else { return false };
        let Some(&bf) = FOLDERS.iter().find(|&&x| x == bf) else { return false };
        files_of("stencils", bf)(&format!("{bm}.master")).map(|o| o.replace("\r\n", "\n")).is_some_and(|o| body(&o) == body(&t))
    })
}

// every master dropped in French at 1:50 and recalculated: no error values, nothing kept
fn drop_all(h: &mut H, docs: &[(&str, Document)]) {
    let Some((mut doc, page)) = sheet_doc(30000.0, 30000.0) else { return };
    {
        let mut tx = doc.transaction("scale");
        set_single(&mut tx, SheetRef::Page(page), "DrawingScale", 50.0 * MM, Some(Unit::Millimeters));
        set_single(&mut tx, SheetRef::Page(page), "DrawingScaleType", 4.0, None);
        let _ = tx.commit();
    }
    let fr = instance::lang_index("fr").unwrap_or(4);
    let mut tx = doc.transaction("drop");
    let mut eng = Engine::new();
    let (mut placed, mut kept, mut fail, mut want) = (0usize, 0usize, String::new(), 0usize);
    for (k, (f, src)) in docs.iter().enumerate() {
        if !FOLDERS.contains(f) {
            continue;
        }
        for (i, m) in src.masters().enumerate() {
            want += 1;
            let nu = MasterTexts::of(src, m).name_u;
            match instance::import_master(&mut tx, src, m).and_then(|local| instance::place(&mut tx, page, local, 50.0 * (1.0 + 1.0 * (i % 20) as f64), 50.0 * (1.0 + 1.5 * (k * 4 + i / 20) as f64), fr)) {
                Ok(s) => {
                    let sheets: Vec<SheetRef> = core::iter::once(s).chain(kids(tx.doc(), s)).map(SheetRef::Shape).collect();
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
    h.check("stencils/bld/drop", fail.is_empty() && placed == want && kept == 0 && bad.is_empty(), format!("{placed} instances of {want}, recalc kept {kept}, errors {bad:?}{fail}"));
}
