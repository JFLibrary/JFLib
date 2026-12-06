// stencil_bld -- (JD45) the building, security and factory stencils of apps/JFDiagrammer/stencils (Weitere
// Shapes › Pläne und Grundrisse › Gebäude und Sicherheit, category building; SH-160, SH-163, SH-167, SH-180,
// SH-189, SH-191, SH-198, SH-199, SH-200, SH-211, SH-212), written by stencils/make_building.py; own
// sources only
//
//   stencils/bld/<folder>/<measure>   both measures build; write -> read is the same; names and QuickInfos
//                       in five languages, the category building; the engine keeps nothing
//   stencils/bld/drop   every master dropped in French at 1:50 and recalculated: no error values
//   stencils/bld/actions every context menu row run on a fresh instance: no error values
//   stencils/bld/paper  a paper symbol keeps its size on paper on a plan of 1:100, a real thing its real size
//   stencils/bld/camera the camera's box is its field of view (range, angle) and only the camera without it
//   stencils/bld/stairs the straight stair's text gives its risers and going from the shape data
//   stencils/bld/dock   a door of SH-212 dropped on a wall snaps into it
//   stencils/bld/report the room report lists the rooms of the page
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
        for (nu, x0, wd) in [("Door", 1200.0, 885.0), ("Revolving door", 3000.0, 2000.0), ("Sliding door", 6200.0, 1010.0), ("Folding door", 8300.0, 1010.0), ("Window", 10300.0, 1760.0)] {
            opening(tx, eng, sx, p, nu, (x0, y), (x0 + wd, y));
        }
        at(tx, eng, sx, p, "Rectangular column", (15000.0, 12300.0), (0.0, 0.0), None);
        at(tx, eng, sx, p, "Round column", (16200.0, 12300.0), (0.0, 0.0), None);
        line(tx, eng, sx, p, "Wall", (17000.0, 12300.0), (20400.0, 12300.0));
        line(tx, eng, sx, p, "Beam", (14600.0, 11300.0), (20400.0, 11300.0));
        line(tx, eng, sx, p, "Grid line", (15000.0, 10600.0), (20400.0, 10600.0));
    }
    // ---- SH-180: stairs, lift, ramp, landing, shaft, sanitary objects
    if let Some(c) = find(docs, "bld_core") {
        label(tx, st, p, (10500.0, 9900.0), (20000.0, 300.0), "Gebäudekern (SH-180): Treppen nach DIN 1356 (Steigungen aus den Shape-Daten: 16 und 10), Aufzug, Rampe, Podest, Schacht, Sanitärobjekte (DIN 18022)");
        row(tx, eng, c, p, &["Straight stair", "Spiral stair", "Lift", "Landing", "Shaft", "Toilet", "Washbasin", "Urinal"], 700.0, 7000.0, 700.0);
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
            line(tx, eng, sx, p, "Wall", (14600.0, 11300.0), (20400.0, 11300.0));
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
        row(tx, eng, mc, p, &["CNC lathe", "Pillar drill", "Workbench", "Compressor", "Operator"], 700.0, 2200.0, 600.0);
    }
}

fn page_scene(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef) {
    // 1:20: the page is 8 400 x 5 940 drawing mm
    label(tx, st, p, (4200.0, 5750.0), (8000.0, 120.0), "JD45 Probeblatt 3: Beweismittel (SH-167) – eine Tatortskizze 1:20: Gegenstände in echter Größe, Spurenmarken und Kamerastandort in Papiergröße");
    let (Some(ev), Some(w), Some(sx)) = (find(docs, "bld_evidence"), find(docs, "walls"), find(docs, "bld_structure")) else { return };
    // a corner of a room: two walls and a door
    let _ = ring(tx, eng, w, p, &[(600.0, 600.0), (7800.0, 600.0), (7800.0, 5300.0), (600.0, 5300.0)], 240.0);
    opening(tx, eng, sx, p, "Door", (6200.0, 600.0), (7085.0, 600.0));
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
        ("bld_access", "Alarm und Zutrittskontrolle (SH-160), eigene Plansymbole", &["Card reader", "Keypad", "Biometric reader", "Electric lock", "Exit button", "Turnstile", "Barrier"], 13300.0),
        ("bld_video", "Videoüberwachung (SH-211): Melder und Technik; rechts Kamera und Schwenkkamera mit Blickfeld in echter Größe", &["Motion detector", "Glass break detector", "Monitor", "Video recorder"], 11600.0),
        ("bld_fire", "Brandmelder und Feuerwehr (SH-163), rot nach der Art von DIN 14034-6 (Deutung); Einbauort: Raum, Zwischendecke, Doppelboden", &["Smoke detector", "Heat detector", "Flame detector", "Manual call point", "Fire alarm panel", "Sounder"], 9900.0),
        ("bld_evidence", "Beweismittel (SH-167): Spurenmarke und Kamerastandort", &["Evidence marker", "Camera position"], 8200.0),
        ("bld_resources", "Ressourcen (SH-200): Posten, Person, Raumbericht; unten Räume mit Daten in einer Grenze (echte Größe)", &["Asset", "Person", "Room report"], 6500.0),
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
        if let Some(k) = at(tx, eng, vd, p, "Camera", (12600.0, 11600.0), (0.0, 0.0), None) {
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
    opening(tx, eng, sx, p, "Door", (x0, cy0 + 500.0), (x0, cy0 + 1500.0));
    for (bx, by, ex) in [(2000.0, cy0, 3010.0), (7000.0, cy0, 8010.0), (13000.0, cy0, 14010.0), (4000.0, cy1, 5010.0), (10000.0, cy1, 11010.0), (16000.0, cy1, 17010.0)] {
        opening(tx, eng, sx, p, "Door", (x0 + bx, by), (x0 + ex, by));
    }
    for (a, b) in [(1500.0, 3500.0), (8000.0, 10000.0), (15000.0, 18000.0)] {
        opening(tx, eng, sx, p, "Window", (x0 + a, y1), (x0 + b, y1));
        opening(tx, eng, sx, p, "Window", (x0 + a + 500.0, y0), (x0 + b + 500.0, y0));
    }
    // the stair core: a straight stair, the lift and a shaft
    at(tx, eng, core, p, "Straight stair", (x0 + 1000.0, y0 + 2300.0), (1000.0, 4200.0), None);
    at(tx, eng, core, p, "Lift", (x0 + 3300.0, y0 + 1300.0), (0.0, 0.0), None);
    at(tx, eng, core, p, "Shaft", (x0 + 4400.0, y0 + 3600.0), (0.0, 0.0), None);
    // three detectors in rooms, a manual call point at the entrance, the fire alarm panel
    for (x, y, n) in [(x0 + 8000.0, y0 + 2500.0, "1/1"), (x0 + 10500.0, y1 - 2500.0, "1/2"), (x0 + 3000.0, y1 - 2500.0, "1/3")] {
        if let Some(d) = at(tx, eng, fire, p, "Smoke detector", (x, y), (0.0, 0.0), None) {
            prop_text(tx, eng, d, "Name", n);
        }
    }
    at(tx, eng, fire, p, "Manual call point", (x0 + 1300.0, cy0 + 520.0), (0.0, 0.0), None);
    at(tx, eng, fire, p, "Fire alarm panel", (x0 + 1200.0, cy1 + 900.0), (0.0, 0.0), None);
    // the camera at the entrance, looking along the corridor
    if let Some(k) = at(tx, eng, video, p, "Camera", (x0 + 600.0, cy0 + 1000.0), (0.0, 0.0), None) {
        prop_num(tx, eng, k, "Range", 12000.0 * MM, Some(Unit::Meters));
        prop_num(tx, eng, k, "ViewAngle", 50.0, None);
    }
    // the access reader beside the door of the room at the right
    if let Some(r) = at(tx, eng, acc, p, "Card reader", (x0 + 14600.0, cy0 + 520.0), (0.0, 0.0), None) {
        prop_text(tx, eng, r, "Name", "Z1");
    }
    // pins in front of the building
    let mut x = x0;
    for nu in ["You are here", "Toilets", "Accessible", "Escape route", "First aid", "Fire extinguisher", "Information", "Restaurant", "Coffee", "Parking"] {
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
