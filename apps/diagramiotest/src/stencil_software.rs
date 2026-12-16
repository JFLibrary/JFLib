// stencil_software -- (JD29) the software and database stencils of apps/JFDiagrammer/stencils:
// UML (SH-251 to SH-258: uml_activity, uml_use_case, uml_class, uml_communication, uml_component,
// uml_sequence, uml_state, uml_deployment) and database notations (SH-222 to SH-227: db_chen,
// db_crows_foot, db_entity_relationship, db_idef1x, db_object_relational, db_uml); own sources only
//
//   stencils/software/<folder>/<measure>   both measures build; write -> read is the same;
//                       names and QuickInfos in five languages, the category; the engine keeps
//                       nothing
//   stencils/software/drop   every master dropped in French and recalculated: no error values
//   stencils/software/lists/<folder>/<master>   a list's starting rows (msvSDListItemMaster1..N)
//                       stacked under its heading part, the list around them; one more row and a
//                       wrapping text make it grow; a row moved to the front
//   stencils/software/composite   a composition brings its line end master and draws the filled
//                       diamond on the line at its start
//   stencils/software/actions   the context menus: crow's foot cardinalities, a UML
//                       relationship's kind
//   stencils/software/contrast   lines on a filled list are white in Contrast
//
//   diagramiotest --write-jd29-gegenprobe DIR   the files of the Visio counter-check (gegenprobe())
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
use crate::{out, H};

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
const PH: f64 = 660.0;

fn find<'d>(docs: &'d [(&str, Document)], f: &str) -> Option<&'d Document> {
    docs.iter().find(|(n, _)| *n == f).map(|(_, d)| d)
}

// a shape that lies in a container joins it (as a drop does)
fn join(tx: &mut Transaction, eng: &mut Engine, page: PageRef, s: Option<ShapeRef>) -> Option<ShapeRef> {
    let s = s?;
    // its size as set (put writes constants): a box still at the master's size may straddle an edge
    recalc_shape(tx, eng, s);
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
    // every shape recalculated once: a 1-D shape whose ends were set keeps its PinX, Width ...
    // in the file (Visio does not recalculate on opening, it would draw the master's place)
    let tops: Vec<ShapeRef> = tx.doc().top_shapes(Owner::Page(page)).collect();
    for s in tops {
        recalc_shape(&mut tx, eng, s);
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

// ---------------------------------------------------------------- the checks

fn kids(doc: &Document, s: ShapeRef) -> Vec<ShapeRef> {
    let mut out = Vec::new();
    let mut stack = alloc::vec![s];
    while let Some(c) = stack.pop() {
        if let Some(sh) = doc.shape(c) {
            for k in sh.children() {
                out.push(k);
                stack.push(k);
            }
        }
    }
    out
}

fn master_of<'d>(docs: &'d [(&str, Document)], folder: &str, nu: &str) -> Option<(&'d Document, diagram_core::MasterRef)> {
    let d = find(docs, folder)?;
    d.masters().find(|&m| MasterTexts::of(d, m).name_u == nu).map(|m| (d, m))
}

// a drawing with an instance of folder/nu at (100, 100) mm, computed
fn one(docs: &[(&str, Document)], folder: &str, nu: &str) -> Option<(Document, PageRef, ShapeRef)> {
    let (src, m) = master_of(docs, folder, nu)?;
    let (mut doc, page) = sheet_doc(300.0, 200.0)?;
    let s = {
        let mut tx = doc.transaction("drop");
        let local = instance::import_master(&mut tx, src, m).ok()?;
        let s = instance::place(&mut tx, page, local, 100.0 * MM, 100.0 * MM, 0).ok()?;
        let mut eng = Engine::new();
        recalc_shape(&mut tx, &mut eng, s);
        let _ = tx.commit();
        s
    };
    Some((doc, page, s))
}

fn num(doc: &Document, s: ShapeRef, n: &str) -> f64 {
    crate::stencils::cell(doc, SheetRef::Shape(s), None, None, n).and_then(|c| c.value.num()).unwrap_or(f64::NAN)
}

/// the group "stencils/software"
pub fn run(h: &mut H) {
    // every stencil in both measures: built, written and read back, five languages, the
    // category, nothing the engine keeps
    let mut docs: Vec<(&'static str, Document)> = Vec::new();
    for folder in FOLDERS {
        for m in [Measure::Metric, Measure::Us] {
            let tag = format!("stencils/software/{folder}/{}", if m == Measure::Us { "us" } else { "metric" });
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
            let st = diagram_core::instance::StencilTexts::of(&doc);
            h.check(&format!("{tag}/masters"), n > 0 && five && st.category == "software" && st.names.iter().all(|x| !x.is_empty()), format!("{n} masters, five languages {five}, category {}", st.category));
            let (cells, written, bad) = crate::stencil_shapes::engine_state(&doc);
            h.check(&format!("{tag}/engine"), bad.is_empty() && written == 0, format!("{cells} formula cells, {written} changed, kept {bad:?}"));
            if m == Measure::Metric {
                docs.push((folder, doc));
            }
        }
    }
    if docs.len() != FOLDERS.len() {
        return;
    }
    drop_all(h, &docs);
    lists(h, &docs);
    composite(h, &docs);
    actions(h, &docs);
    contrast(h, &docs);
}

// every master dropped in French and recalculated: no error values, nothing kept
fn drop_all(h: &mut H, docs: &[(&str, Document)]) {
    let Some((mut doc, page)) = sheet_doc(600.0, 600.0) else { return };
    let fr = instance::lang_index("fr").unwrap_or(4);
    let mut tx = doc.transaction("drop");
    let mut eng = Engine::new();
    let (mut placed, mut kept, mut fail) = (0usize, 0usize, String::new());
    for (k, (_, src)) in docs.iter().enumerate() {
        for (i, m) in src.masters().enumerate() {
            let nu = MasterTexts::of(src, m).name_u;
            match instance::import_master(&mut tx, src, m).and_then(|local| instance::place(&mut tx, page, local, 1.0 + 0.8 * i as f64, 1.0 + 1.5 * k as f64, fr)) {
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
    let want: usize = docs.iter().map(|(_, d)| d.masters().count()).sum();
    h.check("stencils/software/drop", fail.is_empty() && placed == want && kept == 0 && bad.is_empty(), format!("{placed} instances of {want}, recalc kept {kept}, errors {bad:?}{fail}"));
}

// every list master: its starting rows (Visio's msvSDListItemMaster1..N) dropped with it, stacked
// without gaps under the heading part, the list around them; one more row and a row whose text
// wraps make it grow; a row moved to the front
fn lists(h: &mut H, docs: &[(&str, Document)]) {
    let mut n_lists = 0;
    for (folder, src) in docs {
        for m in src.masters() {
            let nu = MasterTexts::of(src, m).name_u;
            let Some((mut doc, page, l)) = one(docs, folder, &nu) else { continue };
            let names = structure::start_items(&doc, l);
            if names.is_empty() {
                continue;
            }
            n_lists += 1;
            let tag = format!("stencils/software/lists/{folder}/{nu}");
            let mut tx = doc.transaction("rows");
            let mut eng = Engine::new();
            let items = structure::add_start_items(&mut tx, &mut eng, l, src, 0).unwrap_or_default();
            let _ = tx.commit();
            let heading = kids(&doc, l).into_iter().any(|k| structure::user_text(&doc, k, "msvStructureType").is_some_and(|t| t == "Heading"));
            let boxes: Vec<[f64; 4]> = items.iter().map(|&s| structure::shape_box(&doc, s)).collect();
            let stacked = boxes.windows(2).all(|w| (w[0][1] - w[1][3]).abs() < 1e-6);
            let lb = structure::shape_box(&doc, l);
            let inner = structure::inner_box(&doc, l);
            let fits = boxes.first().is_some_and(|b| (b[3] - inner[3]).abs() < 1e-6) && boxes.last().is_some_and(|b| (b[1] - lb[1]).abs() < 1e-6) && inner[3] < lb[3] - 1e-6;
            let wide = boxes.iter().all(|b| (b[0] - lb[0]).abs() < 1e-6 && (b[2] - lb[2]).abs() < 1e-6);
            h.check(&format!("{tag}/start"), items.len() == names.len() && heading && stacked && fits && wide, format!("{} of {names:?}, heading part {heading}, stacked {stacked}, fitted {fits}, as wide as the list {wide}", items.len()));
            // one more row of the list's item master: the list grows by its height
            let Some(item_nu) = structure::item_master(&doc, l) else {
                h.check(&format!("{tag}/insert"), false, String::from("no msvSDListItemMaster"));
                continue;
            };
            let h0 = lb[3] - lb[1];
            let mut tx = doc.transaction("insert");
            let mut eng = Engine::new();
            let local = src.master_by_name_u(&item_nu).and_then(|mm| instance::import_master(&mut tx, src, mm).ok());
            let added = local.and_then(|lm| structure::place_item(&mut tx, &mut eng, page, lm, [lb[0], lb[1]], 0).ok());
            if let Some(s) = added {
                let _ = structure::add_members(&mut tx, &mut eng, l, &[s], Some(0));
                let _ = structure::settle(&mut tx, &mut eng, Owner::Page(page), &[l], false);
            }
            let _ = tx.commit();
            let lb1 = structure::shape_box(&doc, l);
            let row_h = added.map(|s| {
                let b = structure::shape_box(&doc, s);
                b[3] - b[1]
            });
            let first = structure::items(&doc, l).first().copied();
            h.check(&format!("{tag}/insert"), row_h.is_some_and(|rh| ((lb1[3] - lb1[1]) - (h0 + rh)).abs() < 1e-6) && first == added, format!("{item_nu} at the top: height {:.2} -> {:.2} mm", h0 / MM, (lb1[3] - lb1[1]) / MM));
            // a long text wraps: the row grows, the list with it, the rows stay stacked (rows whose
            // height follows their text; an interaction operand keeps its height)
            let follows = |s: ShapeRef| {
                crate::stencils::cell(&doc, SheetRef::Shape(s), None, None, "Height").is_some_and(|c| matches!(c.formula, diagram_core::Formula::Expr(f) if doc.str(f).contains("TEXTHEIGHT")))
            };
            if let Some(s) = added.filter(|&s| follows(s)) {
                let before = structure::shape_box(&doc, s);
                let mut tx = doc.transaction("text");
                let mut eng = Engine::new();
                let long = "ein sehr langer Name, der in dieser Zeile nicht auf eine Zeile passt und deshalb umbricht";
                let _ = ops::set_text(&mut tx, &mut eng, s, Text::plain(long));
                let _ = structure::settle(&mut tx, &mut eng, Owner::Page(page), &[s], false);
                let _ = tx.commit();
                let after = structure::shape_box(&doc, s);
                let lb2 = structure::shape_box(&doc, l);
                let boxes: Vec<[f64; 4]> = structure::items(&doc, l).iter().map(|&x| structure::shape_box(&doc, x)).collect();
                let stacked = boxes.windows(2).all(|w| (w[0][1] - w[1][3]).abs() < 1e-6);
                let grew = (after[3] - after[1]) > (before[3] - before[1]) + 1e-6;
                h.check(&format!("{tag}/wrap"), grew && stacked && ((lb2[3] - lb2[1]) - (lb1[3] - lb1[1]) - ((after[3] - after[1]) - (before[3] - before[1]))).abs() < 1e-6, format!("row {:.2} -> {:.2} mm, list {:.2} mm, stacked {stacked}", (before[3] - before[1]) / MM, (after[3] - after[1]) / MM, (lb2[3] - lb2[1]) / MM));
            }
            // the last row moved to the front
            let order: Vec<ShapeRef> = structure::items(&doc, l);
            if let Some(&last) = order.last() {
                let mut tx = doc.transaction("move");
                let mut eng = Engine::new();
                let _ = structure::move_in_list(&mut tx, &mut eng, l, last, 0);
                let _ = tx.commit();
                let now = structure::items(&doc, l);
                let top = structure::shape_box(&doc, last);
                let inner = structure::inner_box(&doc, l);
                h.check(&format!("{tag}/reorder"), now.first() == Some(&last) && (top[3] - inner[3]).abs() < 1e-6, format!("the last row first: {}", now.first() == Some(&last)));
            }
        }
    }
    h.check("stencils/software/lists", n_lists >= 9, format!("{n_lists} masters with starting rows"));
}

// a composition brings its line end master (USE("Composite")) along and draws a filled diamond at
// its start
fn composite(h: &mut H, docs: &[(&str, Document)]) {
    for folder in ["uml_class", "uml_component"] {
        let tag = format!("stencils/software/composite/{folder}");
        let Some((mut doc, page, c)) = one(docs, folder, "Composition") else {
            h.check(&tag, folder == "uml_component", String::from("no Composition"));
            continue;
        };
        let pf = doc.sym("PatternFlags");
        let le = doc.master_by_name_u("Composite").and_then(|m| doc.master(m)).and_then(|m| pf.and_then(|s| diagram_core::attr(&m.header.attrs, s))).map(|v| String::from(doc.str(v)));
        // ends 60 mm apart, left to right
        {
            let mut tx = doc.transaction("ends");
            for (n, v) in [("BeginX", 50.0), ("BeginY", 100.0), ("EndX", 110.0), ("EndY", 100.0)] {
                crate::stencil_structs::set_single(&mut tx, SheetRef::Shape(c), n, v * MM, Some(diagram_core::Unit::Millimeters));
            }
            let mut eng = Engine::new();
            recalc_shape(&mut tx, &mut eng, c);
            let _ = tx.commit();
        }
        let mut fonts = crate::render::fonts();
        let v = PageView::new(&mut doc, page, &mut fonts, &Options::default());
        let ends: Vec<[f64; 4]> = v.drawing().items.iter().filter(|i| i.role == diagram_core::render::Role::Arrow && i.shape == c && matches!(i.kind, diagram_core::render::ItemKind::Fill { .. })).map(|i| i.bbox).collect();
        // the diamond 5 mm long on the line from the start inwards
        let ok = ends.len() == 1 && (ends[0][0] - 50.0 * MM).abs() < 0.3 * MM && (ends[0][2] - 55.0 * MM).abs() < 0.3 * MM;
        h.check(&tag, le.as_deref() == Some("1026") && ok, format!("Composite master PatternFlags {le:?}, filled end {:?} mm", ends.iter().map(|b| [b[0] / MM, b[2] / MM]).collect::<Vec<_>>()));
    }
    // an association brings the line end its menu's Komposition names (USE(""Composite"") in the
    // action's SETF), in every stencil whose relationships offer it
    for folder in ["uml_class", "uml_component", "uml_deployment"] {
        let has = one(docs, folder, "Association").is_some_and(|(doc, _, _)| doc.master_by_name_u("Composite").is_some());
        h.check(&format!("stencils/software/composite/{folder}/association"), has, format!("Composite in the drawing: {has}"));
    }
}

// the context menus: a crow's foot cardinality, identifying, a UML relationship's kind
fn actions(h: &mut H, docs: &[(&str, Document)]) {
    let run = |doc: &mut Document, s: ShapeRef, row: &str| -> bool {
        let mut tx = doc.transaction("action");
        let a = CellAddr::row(SecKey::one(tx.intern("Actions")), RowKey::Named(tx.intern(row)), tx.intern("Action"));
        let ok = Engine::new().run_action(&mut tx, SheetRef::Shape(s), &a).is_ok();
        let _ = tx.commit();
        ok
    };
    if let Some((mut doc, _, s)) = one(docs, "db_crows_foot", "Relationship") {
        let before = (num(&doc, s, "BeginArrow"), num(&doc, s, "EndArrow"));
        let ok = run(&mut doc, s, "BeginOneMany") && run(&mut doc, s, "EndZeroOne") && run(&mut doc, s, "Identifying");
        let after = (num(&doc, s, "BeginArrow"), num(&doc, s, "EndArrow"), num(&doc, s, "LinePattern"));
        h.check("stencils/software/actions/crows-foot", ok && before == (29.0, 25.0) && after == (28.0, 30.0, 2.0), format!("{before:?} -> {after:?}"));
    }
    if let Some((mut doc, _, s)) = one(docs, "uml_class", "Association") {
        let ok = run(&mut doc, s, "Composition");
        let comp = (num(&doc, s, "BeginArrow"), num(&doc, s, "EndArrow"));
        let ok2 = run(&mut doc, s, "Realization");
        let real = (num(&doc, s, "BeginArrow"), num(&doc, s, "EndArrow"), num(&doc, s, "LinePattern"));
        h.check("stencils/software/actions/uml-kind", ok && ok2 && comp.0 > 45.0 && comp.1 == 0.0 && real == (0.0, 14.0, 2.0), format!("composition {comp:?}, realization {real:?}"));
    }
}

// lines on a filled list (separators) are the connector list's: white in Contrast
// (embellishment 3), the variant's colour 1 in NetLab
fn contrast(h: &mut H, docs: &[(&str, Document)]) {
    let Some((mut doc, _, s)) = one(docs, "uml_class", "Separator") else { return };
    let netlab = num(&doc, s, "QuickStyleLineColor");
    let Some(d) = catalog::all().into_iter().find(|d| d.id == catalog::CONTRAST) else { return };
    let mut tx = doc.transaction("design");
    let mut eng = Engine::new();
    let applied = design_apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), Scope::All, 0).is_ok();
    let _ = tx.commit();
    let contrast = num(&doc, s, "QuickStyleLineColor");
    h.check("stencils/software/contrast", applied && netlab == 100.0 && contrast == 1.0, format!("separator line colour NetLab {netlab}, Contrast {contrast}"));
}

// ---------------------------------------------------------------- the Visio counter-check

/// diagramiotest --write-jd29-gegenprobe DIR: the files for the Visio counter-check of JD29 --
/// schablonen/: the fourteen stencils as .vssx (metric and US); vorlagen/: the templates uml and
/// database (both measures, blank and with their starters); a drawing made in German from each
/// starter (template::to_drawing) with a PNG beside it; JD29-Probeblatt.vsdx; JD29-Alle-Shapes.vsdx
/// (every shown master, a page per stencil, lists with their starting rows) and the same in the
/// design Kontrast, each page also as PNG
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
    for m in [Measure::Metric, Measure::Us] {
        let Ok(st) = crate::templates::stencils(m) else {
            out("error: the stencils do not build\n");
            return 1;
        };
        for (folder, r) in crate::templates::build_all(m, &st) {
            if !matches!(folder, "uml" | "database") {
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
                let name = format!("JD29-{folder}-{starter}");
                ok &= crate::stencil_business::save(&doc, &format!("{dir}/{name}.vsdx"));
                ok &= render_page(&mut doc, page, &format!("{dir}/{name}.png"), 110.0);
            }
        }
    }
    match probe_doc() {
        Some((doc, _, _)) => ok &= crate::stencil_business::save(&doc, &format!("{dir}/JD29-Probeblatt.vsdx")),
        None => ok = false,
    }
    let docs = all_built();
    for (design, name) in [(None, "JD29-Alle-Shapes"), (Some(catalog::CONTRAST), "JD29-Alle-Shapes-Kontrast")] {
        let Some((mut doc, good)) = all_shapes_doc(&docs, design) else { return 1 };
        ok &= good;
        ok &= crate::stencil_business::save(&doc, &format!("{dir}/{name}.vsdx"));
        let pages: Vec<PageRef> = doc.pages().collect();
        for (k, &p) in pages.iter().enumerate() {
            if let Some((f, _)) = docs.get(k) {
                ok &= render_page(&mut doc, p, &format!("{dir}/{name}-{f}.png"), 110.0);
            }
        }
    }
    if ok { 0 } else { 1 }
}

// a master's size in inches
fn master_size(doc: &Document, m: diagram_core::MasterRef) -> (f64, f64) {
    let Some(slot) = doc.master(m).and_then(|x| x.master_shape()) else { return (1.0, 1.0) };
    let sheet = SheetRef::Shape(ShapeRef { owner: Owner::Master(m), slot });
    let n = |c: &str| doc.sym(c).and_then(|s| doc.resolve(sheet, &CellAddr::single(s)).num()).unwrap_or(1.0).abs();
    (n("Width"), n("Height").max(0.2))
}

// every shown master of the stencils, a page per stencil (420 x 600 mm), in rows; lists with
// their starting rows; a design applied to the empty drawing first
fn all_shapes_doc(docs: &[(&str, Document)], design: Option<u32>) -> Option<(Document, bool)> {
    let mut ok = true;
    let (mut doc, first) = sheet_doc(420.0, 600.0)?;
    if let Some(id) = design {
        let d = catalog::all().into_iter().find(|d| d.id == id)?;
        let mut tx = doc.transaction("design");
        let mut eng = Engine::new();
        design_apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), Scope::All, 0).ok()?;
        let _ = tx.commit();
    }
    let mut tx = doc.transaction("Alle Shapes");
    let mut eng = metrics_engine();
    let mut page = first;
    for (k, (folder, src)) in docs.iter().enumerate() {
        let title = String::from(diagram_core::instance::StencilTexts::of(src).name(0));
        if k == 0 {
            let _ = tx.rename_page(page, &title, folder);
        } else {
            match tx.add_page_like(first, &title, folder, false, None) {
                Ok(p) => page = p,
                Err(_) => {
                    ok = false;
                    continue;
                }
            }
        }
        let hidden = src.sym("Hidden");
        let (mut x, mut y, mut row_h) = (10.0 * MM, 590.0 * MM, 0.0f64);
        for m in src.masters() {
            let shown = !src.master(m).and_then(|x| hidden.and_then(|s| diagram_core::attr(&x.header.attrs, s))).is_some_and(|v| src.str(v) == "1");
            if !shown {
                continue;
            }
            let (w, h) = master_size(src, m);
            let (w, h) = (w.max(0.5), h + 0.6);
            if x + w > 410.0 * MM && x > 10.0 * MM {
                x = 10.0 * MM;
                y -= row_h + 14.0 * MM;
                row_h = 0.0;
            }
            let local = instance::import_master(&mut tx, src, m);
            match local.and_then(|l| instance::place(&mut tx, page, l, x + w * 0.5, y - h * 0.5, 0)) {
                Ok(s) => {
                    recalc_shape(&mut tx, &mut eng, s);
                    let rows = structure::add_start_items(&mut tx, &mut eng, s, src, 0).unwrap_or_default();
                    if !rows.is_empty() {
                        // the list's top where the master's was
                        let b = structure::shape_box(tx.doc(), s);
                        let along = structure::carried(tx.doc(), &[s]);
                        let _ = ops::move_shapes(&mut tx, &mut eng, &along, [0.0, y - b[3]]);
                        let b = structure::shape_box(tx.doc(), s);
                        row_h = row_h.max(b[3] - b[1]);
                    }
                }
                Err(_) => ok = false,
            }
            x += w + 12.0 * MM;
            row_h = row_h.max(h);
        }
    }
    let _ = tx.commit();
    Some((doc, ok))
}
