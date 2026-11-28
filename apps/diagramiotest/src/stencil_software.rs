// stencil_software -- (JD29) the software and database stencils of apps/JFDiagrammer/stencils:
// UML (SH-251 to SH-258: uml_activity, uml_use_case, uml_class, uml_communication, uml_component,
// uml_sequence, uml_state, uml_deployment) and database notations (SH-222 to SH-227: db_chen,
// db_crows_foot, db_entity_relationship, db_idef1x, db_object_relational, db_uml); own sources only
//
//   diagramiotest --write-jd29-probe DIR   probeblatt-jd29.png (and .vsdx): sample masters of
//                       every stencil, lists with their starting rows, relationships glued between
//                       shapes, control points as yellow diamonds, connection points as blue dots;
//                       probeblatt-jd29-zeileN.png each row enlarged, -kontur.png and
//                       -kontrast.png the sheet in the two other designs

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::design::apply::{self as design_apply, Scope};
use diagram_core::design::catalog;
use diagram_core::formula::Engine;
use diagram_core::glue::{self, End, Target};
use diagram_core::instance::{self, MasterTexts};
use diagram_core::render::Options;
use diagram_core::structure;
use diagram_core::{ops, CellAddr, Document, Owner, PageRef, RowKey, SecKey, ShapeRef, SheetRef, Text, Transaction, Value};
use diagram_io::stencil;
use diagram_io::vsdx::Measure;
use diagram_view::export::raster;
use diagram_view::PageView;

use crate::stencil_business::paint as paint_marker;
use crate::stencil_structs::{none, put, sheet_doc};
use crate::templates::files_of;
use crate::out;

const MM: f64 = 1.0 / 25.4;

/// the stencils of JD29 (folder names)
pub(crate) const FOLDERS: [&str; 14] = [
    "uml_class",
    "uml_use_case",
    "uml_activity",
    "uml_sequence",
    "uml_state",
    "uml_component",
    "uml_deployment",
    "uml_communication",
    "db_crows_foot",
    "db_chen",
    "db_idef1x",
    "db_uml",
    "db_entity_relationship",
    "db_object_relational",
];

/// stencil `folder` built (metric)
pub(crate) fn built(folder: &'static str) -> Result<Document, String> {
    stencil::build(&files_of("stencils", folder), Measure::Metric).map(|b| b.doc).map_err(|e| format!("stencils/{folder}/{e}"))
}

// the stencils that build (a missing folder is left out: the probe sheet grows with the work)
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

/// a list master at (x, y) mm (its top edge at y), its starting rows from the same stencil, the
/// heading `text` and the rows' texts `rows` (in order; fewer leave the master's)
pub(crate) fn put_list(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, at: (f64, f64), text: Option<&str>, rows: &[&str]) -> Option<ShapeRef> {
    let l = put(tx, src, page, nu, at, (0.0, 0.0), text, &none)?;
    recalc_shape(tx, eng, l);
    let items = structure::add_start_items(tx, eng, l, src, 0).ok()?;
    for (&s, t) in items.iter().zip(rows) {
        if !t.is_empty() {
            let _ = ops::set_text(tx, eng, s, Text::plain(t));
        }
    }
    let _ = structure::settle(tx, eng, Owner::Page(page), &[l], false);
    // the top edge where asked
    let b = structure::shape_box(tx.doc(), l);
    let d = [0.0, at.1 * MM - b[3]];
    let along = structure::carried(tx.doc(), &[l]);
    let _ = ops::move_shapes(tx, eng, &along, d);
    Some(l)
}

/// an item of master `nu` added to list `l` at its end, with `text`
pub(crate) fn add_row(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, l: ShapeRef, nu: &str, text: &str) -> Option<ShapeRef> {
    let m = src.masters().find(|&m| MasterTexts::of(src, m).name_u == nu)?;
    let local = instance::import_master(tx, src, m).ok()?;
    let b = structure::shape_box(tx.doc(), l);
    let s = structure::place_item(tx, eng, page, local, [(b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5], 0).ok()?;
    if !text.is_empty() {
        let _ = ops::set_text(tx, eng, s, Text::plain(text));
    }
    structure::add_members(tx, eng, l, &[s], None).ok()?;
    let _ = structure::settle(tx, eng, Owner::Page(page), &[l], false);
    Some(s)
}

/// a connector master `nu` from shape `a` to shape `b`, both ends glued to the shapes (dynamic),
/// routed; `text` its label
pub(crate) fn link(tx: &mut Transaction, eng: &mut Engine, src: &Document, page: PageRef, nu: &str, a: ShapeRef, b: ShapeRef, text: Option<&str>) -> Option<ShapeRef> {
    let (pa, pb) = (ops::frame(tx.doc(), a).centre(), ops::frame(tx.doc(), b).centre());
    let c = put(tx, src, page, nu, ((pa[0] + pb[0]) * 0.5 / MM, (pa[1] + pb[1]) * 0.5 / MM), (0.0, 0.0), text, &none)?;
    recalc_shape(tx, eng, c);
    glue::glue(tx, eng, c, End::Begin, pa, Target::Shape(a)).ok()?;
    glue::glue(tx, eng, c, End::End, pb, Target::Shape(b)).ok()?;
    glue::update(tx, eng, &[c]).ok()?;
    Some(c)
}

// the probe sheet's page (mm)
const PW: f64 = 420.0;
const PH: f64 = 640.0;

fn find<'d>(docs: &'d [(&str, Document)], f: &str) -> Option<&'d Document> {
    docs.iter().find(|(n, _)| *n == f).map(|(_, d)| d)
}

// a shape that lies in a container joins it (as a drop does)
fn join(tx: &mut Transaction, eng: &mut Engine, page: PageRef, s: Option<ShapeRef>) -> Option<ShapeRef> {
    let s = s?;
    let _ = structure::settle(tx, eng, Owner::Page(page), &[s], true);
    Some(s)
}

// a User cell of an instance
fn set_user(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, name: &str, v: f64) {
    let a = CellAddr::row(SecKey::one(tx.intern("User")), RowKey::Named(tx.intern(name)), tx.intern("Value"));
    let _ = tx.set_constant(SheetRef::Shape(s), &a, Value::Num(v), None);
    let _ = eng.recalc_cells(tx, &[(SheetRef::Shape(s), a)]);
}

// the text of the first subshape of a group (the key column of a database row)
fn part_text(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, t: &str) {
    let Some(k) = tx.doc().shape(s).and_then(|x| x.children().next()) else { return };
    let _ = ops::set_text(tx, eng, k, Text::plain(t));
}

// a section title at the top left of a block
fn title(tx: &mut Transaction, st: &Document, page: PageRef, x: f64, y: f64, t: &str) {
    put(tx, st, page, "Text box", (x + 95.0, y), (190.0, 6.0), Some(t), &none);
}

/// the probe sheet as a drawing: the page and the shapes to mark
fn probe_doc() -> Option<(Document, PageRef, Vec<ShapeRef>)> {
    let docs = all_built();
    let st = crate::stencil_business::built("standard").ok()?;
    let (mut doc, page) = sheet_doc(PW, PH)?;
    let mut marked: Vec<ShapeRef> = Vec::new();
    let mut tx = doc.transaction("probe");
    let mut eng = metrics_engine();
    let eng = &mut eng;
    let label = |tx: &mut Transaction, x: f64, y: f64, w: f64, t: &str| {
        put(tx, &st, page, "Text box", (x, y), (w, 6.0), Some(t), &crate::stencil_business::centred);
    };
    put(&mut tx, &st, page, "Text box", (210.0, PH - 5.0), (400.0, 8.0), Some("JD29 Probeblatt: Software und Datenbank im NetLab-Stil (Design NetLab) – gelbe Raute = Steuerpunkt, blauer Punkt = Verbindungspunkt"), &none);
    let mut m = |s: Option<ShapeRef>| -> Option<ShapeRef> {
        marked.extend(s);
        s
    };

    // ---- UML-Klasse (links oben)
    if let Some(cl) = find(&docs, "uml_class") {
        let y = PH - 18.0;
        title(&mut tx, &st, page, 10.0, y, "UML-Klasse (uml_class): Klassen mit Zeilen, Schnittstelle, Beziehungen, Paket, Notiz");
        let base = m(put_list(&mut tx, eng, cl, page, "Class", (40.0, y - 8.0), Some("Konto"), &["- nummer : String", "", "+ einzahlen(betrag : Decimal)"]));
        if let Some(b) = base {
            add_row(&mut tx, eng, cl, page, b, "Member", "+ saldo() : Decimal");
        }
        let ifc = m(put_list(&mut tx, eng, cl, page, "Interface", (150.0, y - 8.0), Some("«interface»\nBuchbar"), &["", "", "+ buchen(b : Buchung)"]));
        if let Some(i) = ifc {
            // an interface without attributes: its first row and separator go
            let rows = structure::items(tx.doc(), i);
            if rows.len() >= 2 {
                let gone = alloc::vec![rows[0], rows[1]];
                let _ = structure::forget(&mut tx, eng, &gone);
                let _ = tx.delete_shapes(&gone);
                let _ = structure::settle(&mut tx, eng, Owner::Page(page), &[i], false);
            }
        }
        let sub = m(put_list(&mut tx, eng, cl, page, "Class", (40.0, y - 80.0), Some("Girokonto"), &["- dispo : Decimal", "", "+ ueberziehen() : Boolean"]));
        let own = m(put_list(&mut tx, eng, cl, page, "Class", (150.0, y - 80.0), Some("Kunde"), &["- name : String", "", "+ konten() : Liste"]));
        if let (Some(b), Some(s)) = (base, sub) {
            m(link(&mut tx, eng, cl, page, "Inheritance", s, b, None));
        }
        if let (Some(b), Some(i)) = (base, ifc) {
            m(link(&mut tx, eng, cl, page, "Interface Realization", b, i, None));
        }
        if let (Some(o), Some(s)) = (own, sub) {
            m(link(&mut tx, eng, cl, page, "Composition", o, s, Some("hat")));
        }
        if let (Some(o), Some(i)) = (own, ifc) {
            m(link(&mut tx, eng, cl, page, "Dependency", o, i, None));
        }
        let note = m(put(&mut tx, cl, page, "Note", (100.0, y - 60.0), (34.0, 15.0), Some("nie löschen"), &none));
        if let (Some(n), Some(b)) = (note, base) {
            let bb = structure::shape_box(tx.doc(), b);
            let _ = structure::set_target(&mut tx, eng, n, Some(b));
            let _ = structure::set_anchor(&mut tx, n, [bb[2], (bb[1] + bb[3]) * 0.5]);
            let _ = structure::aim_callouts(&mut tx, eng, &[n]);
        }
        m(put(&mut tx, cl, page, "Package (collapsed)", (100.0, y - 130.0), (0.0, 0.0), Some("bank.konten"), &none));
        label(&mut tx, 100.0, y - 150.0, 190.0, "Vererbung, Realisierung (gestrichelt), Komposition (gefüllte Raute), Abhängigkeit");
    }

    // ---- UML-Anwendungsfall (rechts oben)
    if let Some(uc) = find(&docs, "uml_use_case") {
        let y = PH - 18.0;
        title(&mut tx, &st, page, 220.0, y, "UML-Anwendungsfall (uml_use_case): Akteur, Teilsystem mit Fällen, «include»");
        let sys = m(put(&mut tx, uc, page, "Subsystem", (340.0, y - 70.0), (90.0, 120.0), Some("Onlinebank"), &none));
        let a = put(&mut tx, uc, page, "Use Case", (340.0, y - 32.0), (0.0, 0.0), Some("Konto eröffnen"), &none);
        let a = m(join(&mut tx, eng, page, a));
        let b = put(&mut tx, uc, page, "Use Case", (340.0, y - 62.0), (0.0, 0.0), Some("Überweisen"), &none);
        let b = m(join(&mut tx, eng, page, b));
        let c = put(&mut tx, uc, page, "Use Case", (340.0, y - 108.0), (0.0, 0.0), Some("Anmelden"), &none);
        let c = m(join(&mut tx, eng, page, c));
        let actor = m(put(&mut tx, uc, page, "Actor", (250.0, y - 62.0), (0.0, 0.0), Some("Kunde"), &none));
        let _ = sys;
        if let (Some(p), Some(a), Some(b)) = (actor, a, b) {
            m(link(&mut tx, eng, uc, page, "Association", p, a, None));
            m(link(&mut tx, eng, uc, page, "Association", p, b, None));
        }
        if let (Some(b), Some(c)) = (b, c) {
            m(link(&mut tx, eng, uc, page, "Include", b, c, None));
        }
    }

    // ---- UML-Aktivität (links)
    if let Some(ac) = find(&docs, "uml_activity") {
        let y = PH - 180.0;
        title(&mut tx, &st, page, 10.0, y, "UML-Aktivität (uml_activity): Knoten, Aktionen, Entscheidung, Verzweigung, Flüsse");
        let yc = y - 30.0;
        let i = m(put(&mut tx, ac, page, "Initial node", (20.0, yc), (0.0, 0.0), None, &none));
        let a1 = m(put(&mut tx, ac, page, "Action", (55.0, yc), (0.0, 0.0), Some("Antrag prüfen"), &none));
        let d = m(put(&mut tx, ac, page, "Decision", (95.0, yc), (0.0, 0.0), None, &none));
        let a2 = m(put(&mut tx, ac, page, "Action", (140.0, yc + 15.0), (0.0, 0.0), Some("Genehmigen"), &none));
        let a3 = m(put(&mut tx, ac, page, "Action", (140.0, yc - 15.0), (0.0, 0.0), Some("Ablehnen"), &none));
        let f = m(put(&mut tx, ac, page, "Final node", (190.0, yc), (0.0, 0.0), None, &none));
        for (s, e, t) in [(i, a1, None), (a1, d, None), (d, a2, Some("[ok]")), (d, a3, Some("[sonst]")), (a2, f, None), (a3, f, None)] {
            if let (Some(s), Some(e)) = (s, e) {
                m(link(&mut tx, eng, ac, page, "Control flow", s, e, t));
            }
        }
        m(put(&mut tx, ac, page, "Fork node", (55.0, yc - 32.0), (0.0, 0.0), None, &none));
        label(&mut tx, 55.0, yc - 40.0, 60.0, "Verzweigungsknoten");
    }

    // ---- UML-Zustandsautomat (rechts)
    if let Some(sm) = find(&docs, "uml_state") {
        let y = PH - 180.0;
        title(&mut tx, &st, page, 220.0, y, "UML-Zustandsautomat (uml_state): Zustände, zusammengesetzter Zustand, Transitionen");
        let yc = y - 32.0;
        let i = m(put(&mut tx, sm, page, "Initial state", (228.0, yc), (0.0, 0.0), None, &none));
        let s1 = m(put(&mut tx, sm, page, "State", (262.0, yc), (0.0, 0.0), Some("Offen"), &none));
        let comp = m(put(&mut tx, sm, page, "Composite state", (345.0, yc), (85.0, 45.0), Some("In Bearbeitung"), &none));
        let s2 = put(&mut tx, sm, page, "State", (322.0, yc - 5.0), (28.0, 15.0), Some("Prüfen"), &none);
        let s2 = m(join(&mut tx, eng, page, s2));
        let s3 = put(&mut tx, sm, page, "State", (370.0, yc - 5.0), (28.0, 15.0), Some("Freigeben"), &none);
        let s3 = m(join(&mut tx, eng, page, s3));
        let f = m(put(&mut tx, sm, page, "Final state", (405.0, yc - 40.0), (0.0, 0.0), None, &none));
        for (s, e, t) in [(i, s1, None), (s1, comp, Some("annehmen")), (s2, s3, None), (s3, f, Some("fertig"))] {
            if let (Some(s), Some(e)) = (s, e) {
                m(link(&mut tx, eng, sm, page, "Transition", s, e, t));
            }
        }
    }

    // ---- UML-Sequenz (links)
    if let Some(sq) = find(&docs, "uml_sequence") {
        let y = PH - 270.0;
        title(&mut tx, &st, page, 10.0, y, "UML-Sequenz (uml_sequence): Lebenslinien, Aktivierung, Nachrichten, Schleife");
        let l1 = m(put(&mut tx, sq, page, "Object lifeline", (40.0, y - 48.0), (30.0, 80.0), Some(":Kasse"), &none));
        let l2 = m(put(&mut tx, sq, page, "Object lifeline", (140.0, y - 48.0), (30.0, 80.0), Some(":Lager"), &none));
        recalc_page(&mut tx, eng, page);
        if let (Some(l1), Some(l2)) = (l1, l2) {
            let p = |tx: &Transaction, s: ShapeRef, row: u32| glue::connection_points(tx.doc(), s).into_iter().find(|c| c.row == row).map(|c| (c.at[0] / MM, c.at[1] / MM));
            if let (Some(b), Some(e)) = (p(&tx, l2, 1), p(&tx, l2, 8)) {
                if let Some(act) = m(crate::stencil_business::put_1d(&mut tx, sq, page, "Activation", b, e)) {
                    recalc_shape(&mut tx, eng, act);
                    crate::stencil_business::glue_to(&mut tx, eng, act, End::Begin, l2, 1);
                    crate::stencil_business::glue_to(&mut tx, eng, act, End::End, l2, 8);
                    recalc_shape(&mut tx, eng, act);
                    let q = |tx: &Transaction, row: u32| glue::connection_points(tx.doc(), act).into_iter().find(|c| c.row == row).map(|c| (c.at[0] / MM, c.at[1] / MM));
                    // the activation's side towards :Kasse (left)
                    let (top, bottom) = match (q(&tx, 0), q(&tx, 9)) {
                        (Some(a), Some(b)) if a.0 < b.0 => (0, 8),
                        _ => (9, 17),
                    };
                    if let (Some(s), Some(e)) = (p(&tx, l1, 1), q(&tx, top)) {
                        if let Some(msg) = m(crate::stencil_business::put_1d(&mut tx, sq, page, "Message", s, e)) {
                            let _ = tx.set_text(msg, Some(Text::plain("reservieren(artikel)")));
                            crate::stencil_business::glue_to(&mut tx, eng, msg, End::Begin, l1, 1);
                            crate::stencil_business::glue_to(&mut tx, eng, msg, End::End, act, top);
                        }
                    }
                    if let (Some(s), Some(e)) = (q(&tx, bottom), p(&tx, l1, 8)) {
                        if let Some(msg) = m(crate::stencil_business::put_1d(&mut tx, sq, page, "Return Message", s, e)) {
                            let _ = tx.set_text(msg, Some(Text::plain("bestätigt")));
                            crate::stencil_business::glue_to(&mut tx, eng, msg, End::Begin, act, bottom);
                            crate::stencil_business::glue_to(&mut tx, eng, msg, End::End, l1, 8);
                        }
                    }
                }
            }
        }
        m(put(&mut tx, sq, page, "Loop fragment", (90.0, y - 50.0), (150.0, 40.0), Some("loop [noch Artikel]"), &none));
    }

    // ---- UML-Komponente und -Verteilung (rechts)
    if let (Some(co), Some(de)) = (find(&docs, "uml_component"), find(&docs, "uml_deployment")) {
        let y = PH - 270.0;
        title(&mut tx, &st, page, 220.0, y, "UML-Komponente (uml_component) · UML-Verteilung (uml_deployment)");
        let c = m(put(&mut tx, co, page, "Component", (265.0, y - 30.0), (50.0, 25.0), Some("Bestellung"), &none));
        if c.is_some() {
            m(crate::stencil_business::put_1d(&mut tx, co, page, "Provided Interface", (290.0, y - 30.0), (310.0, y - 30.0)));
            m(crate::stencil_business::put_1d(&mut tx, co, page, "Required Interface", (240.0, y - 30.0), (220.0, y - 30.0)));
        }
        let n = m(put(&mut tx, de, page, "Node", (365.0, y - 38.0), (75.0, 50.0), Some("«device»\nAnwendungsserver"), &none));
        let a = put(&mut tx, de, page, "Artifact", (360.0, y - 50.0), (0.0, 0.0), None, &none);
        let a = m(join(&mut tx, eng, page, a));
        let _ = (n, a);
    }

    // ---- UML-Kommunikation (links)
    if let Some(cm) = find(&docs, "uml_communication") {
        let y = PH - 370.0;
        title(&mut tx, &st, page, 10.0, y, "UML-Kommunikation (uml_communication): Lebenslinien, Verknüpfung, Nachricht");
        let a = m(put(&mut tx, cm, page, "Lifeline", (40.0, y - 25.0), (0.0, 0.0), Some(":Kasse"), &none));
        let b = m(put(&mut tx, cm, page, "Lifeline", (150.0, y - 25.0), (0.0, 0.0), Some(":Lager"), &none));
        if let (Some(a), Some(b)) = (a, b) {
            m(link(&mut tx, eng, cm, page, "Link", a, b, None));
        }
        m(crate::stencil_business::put_1d(&mut tx, cm, page, "Message", (82.0, y - 19.0), (108.0, y - 19.0)));
        m(put(&mut tx, cm, page, "Actor", (40.0, y - 55.0), (0.0, 0.0), Some("Kunde"), &none));
    }

    // ---- Krähenfuß (rechts)
    if let Some(cf) = find(&docs, "db_crows_foot") {
        let y = PH - 370.0;
        title(&mut tx, &st, page, 220.0, y, "Krähenfuß-Datenbanknotation (db_crows_foot): Entitäten mit Spalten, Beziehung");
        let k = m(put_list(&mut tx, eng, cf, page, "Entity With Attributes", (255.0, y - 8.0), Some("Kunde"), &["kunden_id : INTEGER", "", "name : VARCHAR(80)", "email : VARCHAR(120)"]));
        let b = m(put_list(&mut tx, eng, cf, page, "Entity With Attributes", (370.0, y - 8.0), Some("Bestellung"), &["bestell_id : INTEGER", "", "kunden_id : INTEGER", "datum : DATE"]));
        if let Some(b) = b {
            if let Some(&fk) = structure::items(tx.doc(), b).get(2) {
                part_text(&mut tx, eng, fk, "FK");
            }
        }
        if let (Some(k), Some(b)) = (k, b) {
            m(link(&mut tx, eng, cf, page, "Relationship", b, k, None));
        }
        label(&mut tx, 315.0, y - 62.0, 150.0, "Anfang null oder viele, Ende genau eins (im Kontextmenü wählbar)");
    }

    // ---- Chen (links unten)
    if let Some(ch) = find(&docs, "db_chen") {
        let y = PH - 460.0;
        title(&mut tx, &st, page, 10.0, y, "Chen-Datenbanknotation (db_chen): Entitäten, Beziehung, Attribute");
        let e1 = m(put(&mut tx, ch, page, "Entity", (35.0, y - 25.0), (0.0, 0.0), Some("Kunde"), &none));
        let r = m(put(&mut tx, ch, page, "Relationship", (100.0, y - 25.0), (0.0, 0.0), Some("bestellt"), &none));
        let e2 = m(put(&mut tx, ch, page, "Weak Entity", (165.0, y - 25.0), (0.0, 0.0), Some("Position"), &none));
        let k = m(put(&mut tx, ch, page, "Primary Key Attribute", (20.0, y - 55.0), (0.0, 0.0), Some("Kd-Nr"), &none));
        let n = m(put(&mut tx, ch, page, "Attribute", (60.0, y - 55.0), (0.0, 0.0), Some("Name"), &none));
        for (s, e, t) in [(e1, r, Some("1")), (r, e2, Some("N")), (e1, k, None), (e1, n, None)] {
            if let (Some(s), Some(e)) = (s, e) {
                m(link(&mut tx, eng, ch, page, "Relationship connector", s, e, t));
            }
        }
    }

    // ---- IDEF1X und UML-Datenbank (rechts unten)
    if let Some(id) = find(&docs, "db_idef1x") {
        let y = PH - 460.0;
        title(&mut tx, &st, page, 220.0, y, "IDEF1X (db_idef1x): Name über dem Kasten, abhängig gerundet");
        let k = m(put_list(&mut tx, eng, id, page, "Entity", (250.0, y - 8.0), Some("Kunde"), &["kunden_id", "", "name", "email"]));
        let b = m(put_list(&mut tx, eng, id, page, "Entity", (350.0, y - 8.0), Some("Bestellung"), &["bestell_id", "", "kunden_id (FK)", "datum"]));
        if let Some(b) = b {
            set_user(&mut tx, eng, b, "Dependent", 1.0);
        }
        if let (Some(k), Some(b)) = (k, b) {
            m(link(&mut tx, eng, id, page, "Relationship", b, k, None));
        }
    }

    // ---- UML-Datenbank, Entitätsbeziehung, objektrelational (unten)
    let y = PH - 545.0;
    if let Some(ud) = find(&docs, "db_uml") {
        title(&mut tx, &st, page, 10.0, y, "UML-Datenbank (db_uml) · Entitätsbeziehung (db_entity_relationship) · Objektrelational");
        m(put_list(&mut tx, eng, ud, page, "Entity", (45.0, y - 8.0), Some("«table»\nArtikel"), &["artikel_id : INTEGER", "", "bezeichnung : VARCHAR(80)", "preis : DECIMAL(10,2)"]));
    }
    if let Some(er) = find(&docs, "db_entity_relationship") {
        let p = m(put_list(&mut tx, eng, er, page, "Entity", (140.0, y - 8.0), Some("Person"), &["person_id : INTEGER", "", "name : VARCHAR(80)", "geboren : DATE"]));
        let c = m(put(&mut tx, er, page, "Category", (140.0, y - 60.0), (0.0, 0.0), Some("Art"), &none));
        let k = m(put_list(&mut tx, eng, er, page, "Entity", (105.0, y - 72.0), Some("Kunde"), &["person_id : INTEGER", "", "rabatt : DECIMAL"]));
        let l = m(put_list(&mut tx, eng, er, page, "Entity", (185.0, y - 72.0), Some("Lieferant"), &["person_id : INTEGER", "", "ustid : VARCHAR(20)"]));
        for (s, e, nu) in [(p, c, "Parent to category"), (c, k, "Category to child"), (c, l, "Category to child")] {
            if let (Some(s), Some(e)) = (s, e) {
                m(link(&mut tx, eng, er, page, nu, s, e, None));
            }
        }
    }
    if let Some(or) = find(&docs, "db_object_relational") {
        let t = m(put_list(&mut tx, eng, or, page, "Type", (300.0, y - 8.0), None, &["strasse : VARCHAR(80)", "ort : VARCHAR(60)"]));
        let t2 = m(put_list(&mut tx, eng, or, page, "Type", (380.0, y - 8.0), Some("«type»\nLieferadresse"), &["zusatz : VARCHAR(40)", "hinweis : VARCHAR(80)"]));
        if let (Some(a), Some(b)) = (t2, t) {
            m(link(&mut tx, eng, or, page, "Table inheritance", a, b, None));
        }
    }
    let _ = tx.commit();
    Some((doc, page, marked))
}

// the formula engine with the fonts the renderer draws with (TEXTHEIGHT of rows that wrap)
pub(crate) fn metrics_engine() -> Engine {
    let fonts = crate::render::fonts();
    Engine::with_metrics(alloc::rc::Rc::new(diagram_view::Metrics::new(&fonts)))
}

// the page as PNG at `dpi`, computed with the fonts' metrics
fn render_page(doc: &mut Document, page: PageRef, path: &str, dpi: f64) -> bool {
    {
        let mut tx = doc.transaction("recalc");
        let sheets: Vec<SheetRef> = tx.doc().all_shapes(Owner::Page(page)).map(SheetRef::Shape).collect();
        let _ = metrics_engine().recalc(&mut tx, &sheets);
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

fn recalc_page(tx: &mut Transaction, eng: &mut Engine, page: PageRef) {
    let all: Vec<SheetRef> = tx.doc().all_shapes(Owner::Page(page)).map(SheetRef::Shape).collect();
    let _ = eng.recalc(tx, &all);
}

/// diagramiotest --write-jd29-probe DIR
pub fn previews(dir: &str) -> i32 {
    let Ok(st) = crate::stencil_business::built("standard") else { return 1 };
    let Some((mut doc, page, marked)) = probe_doc() else { return 1 };
    {
        let all: Vec<SheetRef> = doc.all_shapes(Owner::Page(page)).map(SheetRef::Shape).collect();
        let mut tx = doc.transaction("recalc");
        let _ = metrics_engine().recalc(&mut tx, &all);
        let _ = tx.commit();
    }
    let ok_vsdx = crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd29.vsdx"));
    let mut marks: Vec<([f64; 2], bool)> = Vec::new();
    for &s in &marked {
        marks.extend(ops::controls(&doc, s).into_iter().map(|c| (c.at, true)));
        marks.extend(glue::connection_points(&doc, s).into_iter().map(|p| (p.at, false)));
    }
    let mut tx = doc.transaction("markers");
    for (p, ctl) in marks {
        let (x, y) = (p[0] / MM, p[1] / MM);
        if ctl {
            put(&mut tx, &st, page, "Diamond", (x, y), (2.6, 2.6), None, &|tx, s| paint_marker(tx, s, "#FFD21F", Some("#6B5600")));
        } else {
            put(&mut tx, &st, page, "Ellipse", (x, y), (1.6, 1.6), None, &|tx, s| paint_marker(tx, s, "#2F7FD8", None));
        }
    }
    let _ = tx.commit();
    let mut ok = ok_vsdx && render_page(&mut doc, page, &format!("{dir}/probeblatt-jd29.png"), 150.0);
    for (k, r) in REGIONS.iter().enumerate() {
        ok &= render_region(&mut doc, page, &format!("{dir}/probeblatt-jd29-zeile{}.png", k + 1), 220.0, *r);
    }
    for (id, file) in [(catalog::CONTOUR, "probeblatt-jd29-kontur.png"), (catalog::CONTRAST, "probeblatt-jd29-kontrast.png")] {
        let Some(d) = catalog::all().into_iter().find(|d| d.id == id) else { continue };
        let mut other = doc.clone();
        let mut tx = other.transaction("design");
        let mut eng = metrics_engine();
        if design_apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), Scope::All, 0).is_ok() {
            let _ = tx.commit();
            ok &= render_page(&mut other, page, &format!("{dir}/{file}"), 110.0);
        }
    }
    if ok { 0 } else { 1 }
}

// the parts of the sheet shown enlarged (mm, y up: x0, y0, x1, y1)
const REGIONS: [[f64; 4]; 6] = [
    [0.0, 465.0, 420.0, 640.0],
    [0.0, 375.0, 420.0, 465.0],
    [0.0, 275.0, 420.0, 375.0],
    [0.0, 185.0, 420.0, 275.0],
    [0.0, 95.0, 420.0, 185.0],
    [0.0, 0.0, 420.0, 100.0],
];

// a part of the page (mm, y up: x0, y0, x1, y1) as PNG at `dpi`
fn render_region(doc: &mut Document, page: PageRef, path: &str, dpi: f64, r: [f64; 4]) -> bool {
    let mut fonts = crate::render::fonts();
    let mut v = PageView::new(doc, page, &mut fonts, &Options::default());
    let ro = raster::RasterOptions { dpi, region: Some(r.map(|x| x * MM)), ..Default::default() };
    let Some(img) = raster::render(&mut v, &ro) else { return false };
    let ok = plat::write_file(path, &crate::render::png(&img));
    out(&format!("{} {path} ({} x {})\n", if ok { "wrote" } else { "error: cannot write" }, img.w, img.h));
    ok
}
