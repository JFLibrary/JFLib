// stencil_sw -- (JD42) the software stencils of Software und Datenbank › Software: SH-241 to SH-250,
// SH-259, SH-260 (data flow after Yourdon/DeMarco and Gane-Sarson, structure chart, COM and OLE,
// memory objects, enterprise application, Windows-like dialogs, controls and toolbars, icons and
// cursors); own sources only, written by JFDiagrammer/stencils/make_software.py
//
//   diagramiotest --write-jd42-overview DIR [--folder F]   <folder>-alle.png and -alle-kontrast.png of the
//                       stencils; JFD_SOURCES_DIR=apps/JFDiagrammer reads the sources from disk
//   diagramiotest --write-jd42-gegenprobe DIR  the stencils, the template dfd, a drawing from each starter,
//                       the probe sheet and every master on a page per stencil, for the check in Visio 16
//   diagramiotest --check --only stencils/sw   (run()): both measures build and read back, five languages,
//                       category sw, the engine keeps every value, NameU unique, every master dropped in
//                       French, every context menu row changes the drawing, fields, flows, bands, icons
//   diagramiotest --write-jd42-probe DIR      probeblatt-jd42.vsdx and a PNG per page: data flow (Yourdon
//                       and Gane-Sarson side by side), a Windows-like screen, the icons, structure chart,
//                       COM, memory and an enterprise application

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::glue::{self, End, Target};
use diagram_core::{structure, DocKind, Document, PageRef, ShapeRef, Transaction};
use diagram_io::stencil;
use diagram_io::vsdx::{self, Measure};

use crate::stencil_wireframe::{add_page, at, connect, find, label, netlab, prop_num, render_page, run_action};
use crate::templates::files_of;
use crate::{out, H};

const MM: f64 = 1.0 / 25.4;

/// the stencils of JD42 (folder names)
pub(crate) const FOLDERS: [&str; 12] = [
    "sw_symbols",
    "sw_com_ole",
    "sw_cursors",
    "sw_dfd",
    "sw_dialogs",
    "sw_gane_sarson",
    "sw_memory",
    "sw_structure",
    "sw_controls",
    "sw_toolbars",
    "sw_enterprise",
    "sw_media",
];

/// stencil `folder` built (metric)
pub(crate) fn built(folder: &'static str) -> Result<Document, String> {
    stencil::build(&files_of("stencils", folder), Measure::Metric).map(|b| b.doc).map_err(|e| format!("stencils/{folder}/{e}"))
}

/// diagramiotest --write-jd42-overview DIR [--folder F]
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
    if let Ok(d) = crate::stencil_business::built("connectors") {
        v.push(("connectors", d));
    }
    v
}

// a shape's number and name (shape data shown as fields)
fn number_name(tx: &mut Transaction, eng: &mut Engine, s: Option<ShapeRef>, number: &str, name: &str) -> Option<ShapeRef> {
    let s = s?;
    if !number.is_empty() {
        let _ = diagram_core::orgchart::set_field(tx, eng, s, "Number", number);
    }
    let _ = diagram_core::orgchart::set_field(tx, eng, s, "Name", name);
    crate::stencil_wireframe::recalc(tx, eng, s);
    Some(s)
}

// a flow of master nu from point a of shape a to point b of shape b
fn flow(tx: &mut Transaction, eng: &mut Engine, src: &Document, p: PageRef, nu: &str, a: Option<(ShapeRef, u32)>, b: Option<(ShapeRef, u32)>, t: &str) {
    if let (Some(a), Some(b)) = (a, b) {
        connect(tx, eng, src, p, nu, a, b, Some(t));
    }
}

// a connector of master nu from shape a to shape b, glued to the whole shapes (dynamic glue)
fn link(tx: &mut Transaction, eng: &mut Engine, src: &Document, p: PageRef, nu: &str, a: Option<ShapeRef>, b: Option<ShapeRef>) {
    let (Some(a), Some(b)) = (a, b) else { return };
    let centre = |tx: &Transaction, s: ShapeRef| {
        let bb = structure::shape_box(tx.doc(), s);
        [(bb[0] + bb[2]) * 0.5, (bb[1] + bb[3]) * 0.5]
    };
    let (pa, pb) = (centre(tx, a), centre(tx, b));
    let Some(w) = at(tx, eng, src, p, nu, ((pa[0] + pb[0]) * 0.5 / MM, (pa[1] + pb[1]) * 0.5 / MM), (0.0, 0.0), None) else { return };
    let _ = glue::glue(tx, eng, w, End::Begin, pa, Target::Shape(a));
    let _ = glue::glue(tx, eng, w, End::End, pb, Target::Shape(b));
    let _ = glue::update(tx, eng, &[w]);
    crate::stencil_wireframe::recalc(tx, eng, w);
}

fn pt(s: Option<ShapeRef>, row: u32) -> Option<(ShapeRef, u32)> {
    s.map(|s| (s, row))
}

// every master of a stencil in rows from (x0, y), names below
fn row_of(tx: &mut Transaction, eng: &mut Engine, src: &Document, p: PageRef, x0: f64, mut y: f64, step_y: f64, x_max: f64) -> f64 {
    let mut x = x0;
    let masters: Vec<_> = src.masters().collect();
    for m in masters {
        let texts = diagram_core::instance::MasterTexts::of(src, m);
        let nu = texts.name_u.clone();
        if x > x_max {
            x = x0;
            y -= step_y;
        }
        if let Some(s) = at(tx, eng, src, p, &nu, (x, y), (0.0, 0.0), None) {
            let bb = structure::shape_box(tx.doc(), s);
            let w = (bb[2] - bb[0]) / MM;
            // the shape's left edge at x: move it right by half its width
            let dx = w * 0.5;
            crate::stencil_structs::set_single(tx, diagram_core::SheetRef::Shape(s), "PinX", (x + dx) * MM, Some(diagram_core::Unit::Millimeters));
            crate::stencil_wireframe::recalc(tx, eng, s);
            x += w.max(8.0) + 10.0;
        }
    }
    y
}

// ---------------------------------------------------------------- the probe sheet

/// the probe drawing: 1 data flow; 2 a Windows-like screen; 3 icons and cursors; 4 structure
/// chart, COM, memory, enterprise application
fn probe_doc() -> Option<Document> {
    let docs = all_built();
    let st = crate::stencil_business::built("standard").ok()?;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let names = ["Datenfluss", "Oberfläche", "Symbole", "Struktur, COM, Speicher, Anwendung"];
    let mut pages = Vec::new();
    for (k, n) in names.iter().enumerate() {
        pages.push(add_page(&mut doc, k == 0, n, 420.0, 297.0)?);
    }
    netlab(&mut doc);
    let mut eng = crate::stencil_software::metrics_engine();
    let eng = &mut eng;
    let mut tx = doc.transaction("probe");
    page_dfd(&mut tx, eng, &docs, &st, pages[0]);
    page_screen(&mut tx, eng, &docs, &st, pages[1]);
    page_icons(&mut tx, eng, &docs, &st, pages[2]);
    page_parts(&mut tx, eng, &docs, &st, pages[3]);
    let _ = tx.commit();
    Some(doc)
}

fn page_dfd(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef) {
    label(tx, st, p, (210.0, 290.0), (400.0, 6.0), "JD42 Probeblatt 1: Datenfluss nach Yourdon/DeMarco (links) und Gane-Sarson (rechts), Design NetLab");
    if let Some(y) = find(docs, "sw_dfd") {
        label(tx, st, p, (100.0, 278.0), (180.0, 5.0), "Yourdon/DeMarco: Bestellung (gebogene Flüsse, Kreise mit Nummer und Name)");
        // points: process 0 bottom 1 right 2 top 3 left 4 lower right 5 upper right 6 upper left 7 lower left
        let kunde = at(tx, eng, y, p, "DFD external entity", (30.0, 230.0), (0.0, 0.0), Some("Kunde"));
        let p1 = at(tx, eng, y, p, "DFD process", (95.0, 230.0), (0.0, 0.0), None);
        let p1 = number_name(tx, eng, p1, "1", "Bestellung prüfen");
        let p2 = at(tx, eng, y, p, "DFD process", (95.0, 160.0), (0.0, 0.0), None);
        let p2 = number_name(tx, eng, p2, "2", "Rechnung erstellen");
        let p3 = at(tx, eng, y, p, "DFD multiple process", (165.0, 160.0), (0.0, 0.0), None);
        let p3 = number_name(tx, eng, p3, "3", "Ware versenden");
        let kunden = at(tx, eng, y, p, "DFD data store", (165.0, 255.0), (0.0, 0.0), Some("Kunden"));
        let bestellungen = at(tx, eng, y, p, "DFD data store", (165.0, 210.0), (0.0, 0.0), Some("Bestellungen"));
        let lager = at(tx, eng, y, p, "DFD object", (30.0, 160.0), (0.0, 0.0), Some("Lager"));
        flow(tx, eng, y, p, "DFD data flow", pt(kunde, 1), pt(p1, 3), "Bestellung");
        flow(tx, eng, y, p, "DFD data flow", pt(kunden, 3), pt(p1, 5), "Kundendaten");
        flow(tx, eng, y, p, "DFD data flow", pt(p1, 4), pt(bestellungen, 3), "geprüfte Bestellung");
        flow(tx, eng, y, p, "DFD data flow", pt(bestellungen, 0), pt(p2, 5), "offene Bestellung");
        flow(tx, eng, y, p, "DFD data flow", pt(p2, 1), pt(p3, 3), "Lieferschein");
        flow(tx, eng, y, p, "DFD dialog flow", pt(kunde, 0), pt(p2, 6), "Rechnung / Zahlung");
        flow(tx, eng, y, p, "DFD straight data flow", pt(lager, 1), pt(p2, 3), "Bestand");
        flow(tx, eng, y, p, "DFD loop", pt(p2, 4), pt(p2, 0), "Mahnung");
    }
    if let Some(g) = find(docs, "sw_gane_sarson") {
        label(tx, st, p, (310.0, 278.0), (180.0, 5.0), "Gane-Sarson: dieselbe Bestellung (rechte Winkel, Nummer im Kopfband, D1/D2)");
        let kunde = at(tx, eng, g, p, "Gane-Sarson external entity", (240.0, 230.0), (0.0, 0.0), Some("Kunde"));
        let p1 = at(tx, eng, g, p, "Gane-Sarson process", (305.0, 230.0), (0.0, 0.0), None);
        let p1 = number_name(tx, eng, p1, "1", "Bestellung prüfen");
        let p2 = at(tx, eng, g, p, "Gane-Sarson process", (305.0, 160.0), (0.0, 0.0), None);
        let p2 = number_name(tx, eng, p2, "2", "Rechnung erstellen");
        if let Some(s) = p2 {
            let _ = diagram_core::orgchart::set_field(tx, eng, s, "Location", "Buchhaltung");
            run_action(tx, eng, s, "ShowLocation");
        }
        let d1 = at(tx, eng, g, p, "Gane-Sarson data store", (380.0, 250.0), (0.0, 0.0), None);
        let d1 = number_name(tx, eng, d1, "D1", "Kunden");
        let d2 = at(tx, eng, g, p, "Gane-Sarson data store", (380.0, 200.0), (0.0, 0.0), None);
        let d2 = number_name(tx, eng, d2, "D2", "Bestellungen");
        let kunde2 = at(tx, eng, g, p, "Gane-Sarson external entity", (240.0, 160.0), (0.0, 0.0), Some("Kunde"));
        if let Some(k) = kunde2 {
            run_action(tx, eng, k, "Duplicate");
        }
        flow(tx, eng, g, p, "Gane-Sarson data flow", pt(kunde, 1), pt(p1, 3), "Bestellung");
        flow(tx, eng, g, p, "Gane-Sarson data flow", pt(d1, 3), pt(p1, 2), "Kundendaten");
        flow(tx, eng, g, p, "Gane-Sarson data flow", pt(p1, 1), pt(d2, 3), "geprüfte Bestellung");
        flow(tx, eng, g, p, "Gane-Sarson data flow", pt(d2, 0), pt(p2, 1), "offene Bestellung");
        flow(tx, eng, g, p, "Gane-Sarson data flow", pt(p2, 3), pt(kunde2, 1), "Rechnung");
    }
    // every master of both stencils
    let mut y = 108.0;
    for (folder, title) in [("sw_dfd", "Datenfluss (Yourdon/DeMarco), SH-244"), ("sw_gane_sarson", "Datenfluss (Gane-Sarson), SH-246")] {
        let Some(src) = find(docs, folder) else { continue };
        label(tx, st, p, (80.0, y + 22.0), (150.0, 5.0), title);
        y = row_of(tx, eng, src, p, 15.0, y, 36.0, 390.0) - 48.0;
    }
}

fn page_screen(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef) {
    label(tx, st, p, (210.0, 290.0), (400.0, 6.0), "JD42 Probeblatt 2: Oberfläche im Windows-Stil (klare Kanten, Graustufen fest, Akzent aus dem Design)");
    let (Some(d), Some(c), Some(t)) = (find(docs, "sw_dialogs"), find(docs, "sw_controls"), find(docs, "sw_toolbars")) else { return };
    // the application window: 640 x 400 px = 128 x 80 mm, x 21 .. 149, y 170 .. 250
    at(tx, eng, d, p, "Application form", (85.0, 210.0), (0.0, 0.0), Some("Kundenverwaltung"));
    if let Some(m) = at(tx, eng, t, p, "Menu bar", (21.0 + 42.0, 241.6), (0.0, 0.0), None) {
        let _ = m;
    }
    let mut x = 25.0;
    for nu in ["New command", "Open command", "Save command", "Print command", "Cut command", "Copy command", "Paste command", "Undo command", "Redo command"] {
        at(tx, eng, t, p, nu, (x, 235.5), (0.0, 0.0), None);
        x += 7.0;
    }
    at(tx, eng, c, p, "Label", (36.0, 226.0), (0.0, 0.0), Some("Name:"));
    if let Some(f) = at(tx, eng, c, p, "Windows text box", (73.0, 226.0), (0.0, 0.0), Some("Muster GmbH")) {
        run_action(tx, eng, f, "Placeholder");
    }
    at(tx, eng, c, p, "Label", (36.0, 219.0), (0.0, 0.0), Some("Ort:"));
    if let Some(dd) = at(tx, eng, c, p, "Windows drop-down", (73.0, 219.0), (0.0, 0.0), Some("Berlin")) {
        let _ = dd;
    }
    at(tx, eng, c, p, "Windows check box", (45.0, 210.0), (0.0, 0.0), Some("Stammkunde"));
    at(tx, eng, c, p, "Windows option button", (45.0, 204.0), (0.0, 0.0), Some("Privat"));
    if let Some(o) = at(tx, eng, c, p, "Windows option button", (45.0, 198.5), (0.0, 0.0), Some("Firma")) {
        run_action(tx, eng, o, "Selected");
    }
    at(tx, eng, c, p, "List box", (130.0, 222.0), (0.0, 0.0), None);
    at(tx, eng, c, p, "Track bar", (45.0, 188.0), (0.0, 0.0), None);
    at(tx, eng, c, p, "Windows progress bar", (95.0, 188.0), (0.0, 0.0), None);
    if let Some(b) = at(tx, eng, c, p, "Command button", (114.0, 178.0), (0.0, 0.0), Some("OK")) {
        run_action(tx, eng, b, "Look1");
    }
    at(tx, eng, c, p, "Command button", (136.0, 178.0), (0.0, 0.0), Some("Abbrechen"));
    at(tx, eng, d, p, "Windows status bar", (21.0 + 36.0, 172.4), (0.0, 0.0), None);
    // a dialog with tabs and a message
    at(tx, eng, d, p, "Dialog form", (225.0, 210.0), (0.0, 0.0), Some("Optionen"));
    at(tx, eng, d, p, "Tab bar", (186.0 + 27.0, 231.2), (0.0, 0.0), None);
    at(tx, eng, d, p, "Warning icon", (197.0, 215.0), (0.0, 0.0), None);
    label(tx, st, p, (235.0, 215.0), (55.0, 6.0), "Änderungen werden erst nach dem Neustart wirksam.");
    if let Some(b) = at(tx, eng, c, p, "Command button", (210.0, 188.0), (0.0, 0.0), Some("OK")) {
        run_action(tx, eng, b, "Look1");
    }
    at(tx, eng, c, p, "Command button", (232.0, 188.0), (0.0, 0.0), Some("Abbrechen"));
    if let Some(b) = at(tx, eng, c, p, "Command button", (254.0, 188.0), (0.0, 0.0), Some("Übernehmen")) {
        run_action(tx, eng, b, "Look2");
    }
    // an opened menu
    label(tx, st, p, (350.0, 255.0), (100.0, 5.0), "Menüleiste mit geöffnetem Menü");
    if let Some(m) = at(tx, eng, t, p, "Menu bar with item", (300.0 + 42.0, 245.0), (0.0, 0.0), None) {
        run_action(tx, eng, m, "Active1");
    }
    if let Some(dm) = at(tx, eng, t, p, "Drop-down menu", (300.0 + 18.0, 242.5), (0.0, 0.0), None) {
        let _ = dm;
    }
    // the message icons, the rest of the masters
    label(tx, st, p, (60.0, 158.0), (100.0, 5.0), "Meldungssymbole (SH-245)");
    let mut x = 20.0;
    for nu in ["Error icon", "Warning icon", "Information icon", "Question icon"] {
        at(tx, eng, d, p, nu, (x, 148.0), (0.0, 0.0), None);
        x += 14.0;
    }
    let mut y = 120.0;
    for (folder, title) in [("sw_controls", "Steuerelemente (SH-249)"), ("sw_toolbars", "Symbolleisten (SH-250)")] {
        let Some(src) = find(docs, folder) else { continue };
        label(tx, st, p, (60.0, y + 8.0), (100.0, 5.0), title);
        y = row_of(tx, eng, src, p, 15.0, y - 10.0, 44.0, 395.0) - 48.0;
    }
}

fn page_icons(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef) {
    label(tx, st, p, (210.0, 290.0), (400.0, 6.0), "JD42 Probeblatt 3: Symbole (JD39s Zeichnungen in der Designfarbe) und Cursor (wie JD39)");
    let mut y = 270.0;
    for (folder, title) in [("sw_symbols", "Allgemeine Symbole (Software), SH-241"), ("sw_media", "Web- und Mediensymbole (Software), SH-260"), ("sw_cursors", "Cursor, SH-243")] {
        let Some(src) = find(docs, folder) else { continue };
        label(tx, st, p, (80.0, y + 8.0), (150.0, 5.0), title);
        y = row_of(tx, eng, src, p, 15.0, y - 6.0, 22.0, 395.0) - 30.0;
    }
}

fn page_parts(tx: &mut Transaction, eng: &mut Engine, docs: &[(&str, Document)], st: &Document, p: PageRef) {
    label(tx, st, p, (210.0, 290.0), (400.0, 6.0), "JD42 Probeblatt 4: Strukturdiagramm, COM und OLE, Speicherobjekte, Unternehmensanwendung");
    if let Some(s) = find(docs, "sw_structure") {
        label(tx, st, p, (80.0, 278.0), (150.0, 5.0), "Strukturdiagramm (Yourdon/Constantine), SH-248");
        let main = at(tx, eng, s, p, "Module", (80.0, 262.0), (0.0, 0.0), Some("Bestellung bearbeiten"));
        let a = at(tx, eng, s, p, "Module", (35.0, 222.0), (0.0, 0.0), Some("Bestellung lesen"));
        let b = at(tx, eng, s, p, "Library module", (80.0, 222.0), (0.0, 0.0), Some("Datum prüfen"));
        let c = at(tx, eng, s, p, "Module", (125.0, 222.0), (0.0, 0.0), Some("Rechnung schreiben"));
        flow(tx, eng, s, p, "Call", pt(main, 0), pt(a, 2), "");
        flow(tx, eng, s, p, "Call", pt(main, 0), pt(b, 2), "");
        flow(tx, eng, s, p, "Conditional call", pt(main, 0), pt(c, 2), "");
        at(tx, eng, s, p, "Iteration", (80.0, 247.0), (0.0, 0.0), None);
        at(tx, eng, s, p, "Data couple", (45.0, 241.0), (0.0, 0.0), Some("Bestellung"));
        at(tx, eng, s, p, "Control couple", (115.0, 241.0), (0.0, 0.0), Some("gültig"));
        at(tx, eng, s, p, "Structure chart cloud", (160.0, 262.0), (0.0, 0.0), Some("Versand"));
    }
    if let Some(c) = find(docs, "sw_com_ole") {
        label(tx, st, p, (300.0, 278.0), (150.0, 5.0), "COM und OLE, SH-242");
        let o = at(tx, eng, c, p, "COM object", (260.0, 250.0), (0.0, 0.0), Some("Dokument"));
        let v = at(tx, eng, c, p, "V-table", (350.0, 255.0), (0.0, 0.0), None);
        if let (Some(o), Some(v)) = (o, v) {
            connect(tx, eng, c, p, "COM reference", (o, 1), (v, 3), None);
        }
        at(tx, eng, c, p, "COM interface", (230.0, 225.0), (0.0, 0.0), Some("IPersist"));
        if let Some(w) = at(tx, eng, c, p, "COM weak reference", (300.0, 225.0), (0.0, 0.0), None) {
            let _ = w;
        }
    }
    if let Some(m) = find(docs, "sw_memory") {
        label(tx, st, p, (80.0, 175.0), (150.0, 5.0), "Speicherobjekte, SH-247");
        at(tx, eng, m, p, "Stack", (30.0, 150.0), (0.0, 0.0), None);
        if let Some(a) = at(tx, eng, m, p, "Array", (110.0, 160.0), (0.0, 0.0), None) {
            prop_num(tx, eng, a, "Count", 6.0);
        }
        let n1 = at(tx, eng, m, p, "Singly linked list node", (90.0, 125.0), (0.0, 0.0), None);
        let n2 = at(tx, eng, m, p, "Doubly linked list node", (150.0, 125.0), (0.0, 0.0), None);
        let _ = (n1, n2);
        at(tx, eng, m, p, "Pointer arrow", (115.0, 105.0), (0.0, 0.0), Some("next"));
    }
    if let Some(e) = find(docs, "sw_enterprise") {
        label(tx, st, p, (300.0, 175.0), (150.0, 5.0), "Unternehmensanwendung, SH-259");
        at(tx, eng, e, p, "Application boundary", (330.0, 120.0), (0.0, 0.0), Some("Rechenzentrum"));
        let u = at(tx, eng, e, p, "Application user", (230.0, 150.0), (0.0, 0.0), Some("Sachbearbeiter"));
        let w = at(tx, eng, e, p, "Workstation computers", (230.0, 110.0), (0.0, 0.0), Some("Arbeitsplätze"));
        let s = at(tx, eng, e, p, "Enterprise servers", (305.0, 135.0), (0.0, 0.0), Some("Anwendungsserver"));
        let mf = at(tx, eng, e, p, "Mainframe computer", (360.0, 135.0), (0.0, 0.0), Some("Großrechner"));
        let db = at(tx, eng, e, p, "Application data store", (360.0, 100.0), (0.0, 0.0), Some("Bestand"));
        let cp = at(tx, eng, e, p, "Application component", (305.0, 100.0), (0.0, 0.0), Some("Abrechnung"));
        if let Some(conn) = find(docs, "connectors") {
            for (a, b) in [(u, w), (w, s), (s, mf), (mf, db), (s, cp)] {
                link(tx, eng, conn, p, "Dynamic connector", a, b);
            }
        }
        at(tx, eng, e, p, "Laptop computer", (230.0, 75.0), (0.0, 0.0), Some("Außendienst"));
    }
}

/// diagramiotest --write-jd42-probe DIR
pub fn probe(dir: &str) -> i32 {
    let Some(mut doc) = probe_doc() else { return 1 };
    let mut ok = crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd42.vsdx"));
    let pages: Vec<PageRef> = doc.pages().collect();
    for (k, &pg) in pages.iter().enumerate() {
        ok &= render_page(&mut doc, pg, &format!("{dir}/probeblatt-jd42-{}.png", k + 1), 150.0);
    }
    if ok { 0 } else { 1 }
}

// ---------------------------------------------------------------- the checks (stencils/sw)

/// diagramiotest --check --only stencils/sw
pub fn run(h: &mut H) {
    use diagram_core::instance::{MasterTexts, StencilTexts};
    for folder in FOLDERS {
        for m in [Measure::Metric, Measure::Us] {
            let tag = format!("stencils/sw/{folder}/{}", if m == Measure::Us { "us" } else { "metric" });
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
            h.check(&format!("{tag}/masters"), n > 0 && five && st.category == "sw" && st.names.iter().all(|x| !x.is_empty()), format!("{n} masters, five languages {five}, category {}", st.category));
            let (cells, written, bad) = crate::stencil_shapes::engine_state(&doc);
            let bad: Vec<String> = bad.into_iter().filter(|b| !crate::stencil_plans::env_dependent(b)).collect();
            h.check(&format!("{tag}/engine"), bad.is_empty() && written == 0, format!("{cells} formula cells, {written} changed, kept {bad:?}"));
        }
    }
    let docs = all_built();
    if docs.iter().filter(|(f, _)| FOLDERS.contains(f)).count() != FOLDERS.len() {
        return;
    }
    names(h, &docs);
    crate::stencil_wireframe::drop_all_of(h, &docs, &FOLDERS, "stencils/sw/drop");
    crate::stencil_wireframe::actions_of(h, &docs, &FOLDERS, "stencils/sw/actions", 30);
    behaviour(h, &docs);
}

// NameU: unique in the twelve stencils (a master in two of them is the same drawing: the user icon) and
// not the NameU of a master of any other stencil -- (JD43) unless that one is a copy of ours (bp_common.Copy:
// the same NameU, names and QuickInfos; the miscellaneous flowchart shapes copy the DFD symbols)
fn names(h: &mut H, docs: &[(&str, Document)]) {
    use alloc::collections::BTreeMap;
    let mut ours: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    let mut texts: BTreeMap<String, ([String; 5], [String; 5])> = BTreeMap::new();
    for (folder, src) in docs.iter().filter(|(f, _)| FOLDERS.contains(f)) {
        for m in src.masters() {
            let t = diagram_core::instance::MasterTexts::of(src, m);
            texts.insert(t.name_u.clone(), (t.names.clone(), t.prompts.clone()));
            ours.entry(t.name_u).or_default().push(folder);
        }
    }
    let twice: Vec<String> = ours.iter().filter(|(n, f)| f.len() > 1 && n.as_str() != "User symbol").map(|(n, f)| format!("{n} {f:?}")).collect();
    let mut clash = Vec::new();
    if let Ok(all) = crate::templates::stencils(Measure::Metric) {
        for b in all.iter().filter(|b| !FOLDERS.contains(&b.file.as_str())) {
            for m in b.doc.masters() {
                let t = diagram_core::instance::MasterTexts::of(&b.doc, m);
                let copy = texts.get(&t.name_u).is_some_and(|(n, p)| *n == t.names && *p == t.prompts);
                if ours.contains_key(&t.name_u) && !copy {
                    clash.push(format!("{} ({})", t.name_u, b.file));
                }
            }
        }
    }
    h.check("stencils/sw/names", twice.is_empty() && clash.is_empty(), format!("{} NameU, in two stencils {twice:?}, also elsewhere {clash:?}", ours.len()));
}

fn user_value(doc: &Document, s: ShapeRef, row: &str) -> String {
    match crate::stencils::cell(doc, diagram_core::SheetRef::Shape(s), Some(("User", 0)), crate::stencils::named(doc, row), "Value").map(|c| c.value) {
        Some(diagram_core::Value::Text(t)) => String::from(doc.str(t)),
        Some(diagram_core::Value::Num(x)) => format!("{x}"),
        _ => String::new(),
    }
}

// the mechanics: fields of number and name in five languages, the bands of a Gane-Sarson process,
// curved Yourdon flows glued at both ends, the icons in the design's colour, a list box that grows
fn behaviour(h: &mut H, docs: &[(&str, Document)]) {
    use crate::stencil_wireframe::{drop_lang, lang_of, num};
    let (Some(y), Some(g), Some(sy), Some(ctl)) = (find(docs, "sw_dfd"), find(docs, "sw_gane_sarson"), find(docs, "sw_symbols"), find(docs, "sw_controls")) else { return };
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(page) = add_page(&mut doc, true, "behaviour", 420.0, 297.0) else { return };
    let mut eng = Engine::new();
    let mut tx = doc.transaction("behaviour");
    let fr = lang_of("fr");
    // a process dropped in French: "1" over "Processus", the rows named for the app's write-back
    let p1 = drop_lang(&mut tx, &mut eng, y, page, "DFD process", (50.0, 200.0), fr);
    let p2 = drop_lang(&mut tx, &mut eng, y, page, "DFD process", (150.0, 200.0), 0);
    if let Some(p) = p1 {
        let shown = diagram_core::field::plain(tx.doc(), p);
        let props = user_value(tx.doc(), p, "JFD_TextProps");
        h.check("stencils/sw/fields", shown == "1\nProcessus" && props == "Number;Name", format!("shows {shown:?}, JFD_TextProps {props:?}"));
    }
    if let Some(p) = p2 {
        let _ = diagram_core::orgchart::set_field(&mut tx, &mut eng, p, "Name", "Bestellung prüfen");
        let _ = diagram_core::orgchart::set_field(&mut tx, &mut eng, p, "Number", "2.1");
        crate::stencil_wireframe::recalc(&mut tx, &mut eng, p);
        let shown = diagram_core::field::plain(tx.doc(), p);
        h.check("stencils/sw/fields/data", shown == "2.1\nBestellung prüfen", format!("after the shape data: {shown:?}"));
    }
    // a curved flow between the two, glued at both ends
    if let (Some(a), Some(b)) = (p1, p2) {
        if let Some(f) = connect(&mut tx, &mut eng, y, page, "DFD data flow", (a, 1), (b, 3), Some("Daten")) {
            let ends = glue::glued(tx.doc(), f);
            let both = ends.iter().all(|t| !matches!(t, Target::None));
            let st = glue::style(tx.doc(), f);
            h.check("stencils/sw/flow", both && st == glue::Style::Curved, format!("glued {both}, style {st:?} (want Curved)"));
        }
    }
    // Gane-Sarson: the number in the band, the location band only when shown
    if let Some(gp) = drop_lang(&mut tx, &mut eng, g, page, "Gane-Sarson process", (250.0, 200.0), 0) {
        let ch = crate::stencil_business::children(tx.doc(), gp);
        let id = ch.first().map(|&c| diagram_core::field::plain(tx.doc(), c)).unwrap_or_default();
        let hidden = |tx: &Transaction| ch.get(2).map_or(f64::NAN, |&c| num(tx.doc(), c, None, None, "HideText"));
        let before = hidden(&tx);
        run_action(&mut tx, &mut eng, gp, "ShowLocation");
        let after = hidden(&tx);
        let name = diagram_core::field::plain(tx.doc(), gp);
        h.check("stencils/sw/gane_sarson", id == "1" && before == 1.0 && after == 0.0 && name == "Prozess", format!("band {id:?}, location hidden {before} -> {after}, name {name:?}"));
    }
    if let Some(gs) = drop_lang(&mut tx, &mut eng, g, page, "Gane-Sarson data store", (300.0, 150.0), 0) {
        let ch = crate::stencil_business::children(tx.doc(), gs);
        let id = ch.first().map(|&c| diagram_core::field::plain(tx.doc(), c)).unwrap_or_default();
        let name = diagram_core::field::plain(tx.doc(), gs);
        h.check("stencils/sw/gane_sarson/store", id == "D1" && name == "Kunden", format!("id {id:?}, name {name:?}"));
    }
    // a software icon: its lines in the colour of the group, not JD39's grey
    if let Some(ic) = drop_lang(&mut tx, &mut eng, sy, page, "Back symbol", (50.0, 100.0), 0) {
        let fill = num(tx.doc(), ic, None, None, "FillForegnd");
        let lines: Vec<f64> = crate::stencil_wireframe::tree(tx.doc(), ic).into_iter().map(|c| num(tx.doc(), c, None, None, "LineColor")).collect();
        let ok = !lines.is_empty() && lines.iter().all(|l| l.is_nan() || *l == fill);
        h.check("stencils/sw/icons", ok, format!("fill {fill}, lines {lines:?}"));
    }
    // a list box of 7 items: 7 x 20 px + 4 px
    if let Some(lb) = drop_lang(&mut tx, &mut eng, ctl, page, "List box", (150.0, 100.0), 0) {
        prop_num(&mut tx, &mut eng, lb, "Count", 7.0);
        let ht = num(tx.doc(), lb, None, None, "Height") / MM / 0.2;
        h.check("stencils/sw/list_box", (ht - 144.0).abs() < 1e-6, format!("height {ht} px (want 144)"));
    }
    let _ = tx.commit();
}

// ---------------------------------------------------------------- the Visio counter-check

/// diagramiotest --write-jd42-gegenprobe DIR: the files for the Visio counter-check of JD42 --
/// schablonen/: the twelve stencils, metric and US; vorlagen/: the template dfd (both measures, blank
/// and with its starters) and a drawing made in German from each starter; JD42-Probeblatt.vsdx;
/// JD42-Alle-Shapes.vsdx (a page per stencil); each with <name>-erwartet.tsv and a PNG of every page
pub fn gegenprobe(dir: &str) -> i32 {
    const TEMPLATES: [&str; 1] = ["dfd"];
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
                ok &= save_all(&mut doc, &format!("JD42-{folder}-{starter}"));
            }
        }
    }
    match probe_doc() {
        Some(mut doc) => ok &= save_all(&mut doc, "JD42-Probeblatt"),
        None => ok = false,
    }
    let docs = all_built();
    match crate::stencil_wireframe::all_shapes_of(&docs, &FOLDERS) {
        Some((mut doc, good)) => {
            ok &= good;
            ok &= save_all(&mut doc, "JD42-Alle-Shapes");
        }
        None => ok = false,
    }
    if ok { 0 } else { 1 }
}
