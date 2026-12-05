// stencil_bp::probe_pages -- (JD36) the pages of the probe sheet and the Visio counter-check of the
// business process stencils, and the checks of their behaviour (stencils/bp/...)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::{Document, PageRef, ShapeRef, SheetRef, Text, Transaction};

use super::{at, connect, find, label, line, prop_num, run_action, MM};
use crate::H;

pub(crate) struct Ctx<'a, 'b> {
    pub tx: &'a mut Transaction<'b>,
    pub eng: &'a mut Engine,
    pub docs: &'a [(&'static str, Document)],
    pub st: &'a Document,
}

impl Ctx<'_, '_> {
    fn at(&mut self, folder: &str, page: PageRef, nu: &str, p: (f64, f64), text: Option<&str>) -> Option<ShapeRef> {
        let src = find(self.docs, folder)?;
        at(self.tx, self.eng, src, page, nu, p, (0.0, 0.0), text)
    }

    fn sized(&mut self, folder: &str, page: PageRef, nu: &str, p: (f64, f64), size: (f64, f64), text: Option<&str>) -> Option<ShapeRef> {
        let src = find(self.docs, folder)?;
        at(self.tx, self.eng, src, page, nu, p, size, text)
    }

    fn label(&mut self, page: PageRef, p: (f64, f64), w: f64, t: &str) {
        label(self.tx, self.st, page, p, (w, 6.0), t);
    }

    // a connector of master `nu` of `folder` between connection points (rows from 0)
    fn connect(&mut self, folder: &str, page: PageRef, nu: &str, a: Option<ShapeRef>, ra: u32, b: Option<ShapeRef>, rb: u32) -> Option<ShapeRef> {
        let src = find(self.docs, folder)?;
        connect(self.tx, self.eng, src, page, nu, (a?, ra), (b?, rb))
    }

    // the dynamic connector of the standard set between connection points
    fn flow(&mut self, page: PageRef, a: Option<ShapeRef>, ra: u32, b: Option<ShapeRef>, rb: u32) -> Option<ShapeRef> {
        let src = crate::stencil_business::built("connectors").ok()?;
        connect(self.tx, self.eng, &src, page, "Dynamic connector", (a?, ra), (b?, rb))
    }

    fn line(&mut self, folder: &str, page: PageRef, nu: &str, b: (f64, f64), e: (f64, f64)) -> Option<ShapeRef> {
        let src = find(self.docs, folder)?;
        line(self.tx, self.eng, src, page, nu, b, e)
    }

    fn act(&mut self, s: Option<ShapeRef>, row: &str) {
        if let Some(s) = s {
            run_action(self.tx, self.eng, s, row);
        }
    }

    // the text of the k-th part (from 0) of a group
    fn part_text(&mut self, s: Option<ShapeRef>, k: usize, t: &str) {
        let Some(s) = s else { return };
        if let Some(&c) = crate::stencil_business::children(self.tx.doc(), s).get(k) {
            let _ = self.tx.set_text(c, Some(Text::plain(t)));
        }
    }

    fn num(&mut self, s: Option<ShapeRef>, row: &str, v: f64) {
        if let Some(s) = s {
            prop_num(self.tx, self.eng, s, row, v);
        }
    }

    // the masters `nus` of `folder` in a row from x at y, `dx` apart
    fn row(&mut self, folder: &str, page: PageRef, nus: &[&str], x: f64, y: f64, dx: f64) {
        for (i, nu) in nus.iter().enumerate() {
            self.at(folder, page, nu, (x + dx * i as f64, y), None);
        }
    }
}

// ---------------------------------------------------------------- page 1: shapes of every stencil

pub(crate) fn shapes(c: &mut Ctx, p: PageRef) {
    c.label(p, (210.0, 290.0), 400.0, "JD36 Probeblatt: Geschäftsprozess (Design NetLab) – einige Shapes jeder Schablone");
    c.label(p, (110.0, 280.0), 200.0, "Auditdiagramm (SH-035, ISO 5807, Prüfmarken im Kontextmenü)");
    c.row("audit", p, &["Marked process", "Decision", "Marked document", "Input/output", "Manual operation", "Terminator"], 26.0, 262.0, 40.0);
    let ab = c.at("audit", p, "Process", (266.0, 262.0), None);
    c.act(ab, "Mark2");
    let ab = c.at("audit", p, "Document", (306.0, 262.0), None);
    c.act(ab, "Mark3");
    c.row("audit", p, &["Multiple documents", "Divided process", "Display", "File", "Database", "Magnetic tape", "Stored data"], 26.0, 232.0, 40.0);
    c.row("audit", p, &["Audit check 1", "Audit check 2", "Comparison 1", "Comparison 2", "Floppy disk 1", "Floppy disk 2"], 14.0, 206.0, 20.0);
    c.row("audit", p, &["Event", "Divided event", "Cross-reference"], 150.0, 206.0, 42.0);
    c.at("audit", p, "Note", (290.0, 206.0), None);
    c.label(p, (110.0, 190.0), 200.0, "Fehlerbaum (SH-037, IEC 61025)");
    c.row("fault_tree", p, &["AND gate", "OR gate", "Exclusive OR gate", "Priority AND gate", "Voting gate", "Inhibit gate"], 14.0, 174.0, 20.0);
    let g = c.at("fault_tree", p, "AND gate", (134.0, 174.0), None);
    c.act(g, "Form1");
    let g = c.at("fault_tree", p, "OR gate", (154.0, 174.0), None);
    c.act(g, "Form1");
    let g = c.at("fault_tree", p, "Voting gate", (174.0, 174.0), None);
    c.act(g, "Form1");
    c.row("fault_tree", p, &["Basic event", "Undeveloped event", "House event", "Transfer in", "Transfer out"], 196.0, 174.0, 26.0);
    c.at("fault_tree", p, "Conditional event", (330.0, 174.0), None);
    c.at("fault_tree", p, "Event", (380.0, 174.0), None);
    c.label(p, (110.0, 150.0), 200.0, "TQM (SH-043) und Wertstrom (SH-044)");
    c.row("tqm", p, &["Operation", "Inspection", "Transport", "Delay", "Storage", "Operation/inspection", "Manufacturing", "Move"], 14.0, 134.0, 22.0);
    c.row("value_stream", p, &["Process", "Inventory", "Customer/supplier", "Truck shipment", "Production kanban", "Supermarket", "Kaizen burst"], 200.0, 134.0, 30.0);
    c.label(p, (110.0, 108.0), 200.0, "House of Quality (SH-042) und Six Sigma (SH-040, Kopien des Standardflussdiagramms)");
    c.row("house_of_quality", p, &["Rating", "Correlation", "Value"], 14.0, 92.0, 16.0);
    let r = c.at("house_of_quality", p, "Rating", (62.0, 92.0), None);
    c.act(r, "Rating1");
    let r = c.at("house_of_quality", p, "Rating", (78.0, 92.0), None);
    c.act(r, "Rating2");
    let k = c.at("house_of_quality", p, "Correlation", (94.0, 92.0), None);
    c.act(k, "Correlation3");
    c.row("six_sigma_flow", p, &["Process", "Decision", "Start/End", "Document"], 130.0, 92.0, 40.0);
    c.label(p, (110.0, 68.0), 200.0, "Symbole: Arbeitsfluss (SH-034), ITIL (SH-038), Kompatibilität (SH-039)");
    c.row("workflow_diagram", p, &["Accounting", "Distribution", "Mail room 2", "Person 2", "Staff", "Warehouse"], 18.0, 50.0, 30.0);
    c.row("itil", p, &["Incident", "Service request", "Change request", "Configuration management database", "Knowledge base", "Committee"], 200.0, 50.0, 30.0);
    c.row("compliance", p, &["Risk", "Control", "Input", "Output", "Assertion", "Role"], 18.0, 20.0, 30.0);
}

// ---------------------------------------------------------------- page 2: an audit flow

pub(crate) fn audit(c: &mut Ctx, p: PageRef) {
    let a = "audit";
    c.sized(a, p, "Title block", (245.0, 185.0), (80.0, 30.0), None);
    c.label(p, (110.0, 200.0), 200.0, "Auditdiagramm: Prüfung der Eingangsrechnungen");
    let ev = c.at(a, p, "Event", (40.0, 170.0), Some("Rechnung geht ein"));
    let s1 = c.at(a, p, "Marked document", (40.0, 135.0), Some("Rechnung erfassen"));
    let d1 = c.at(a, p, "Decision", (40.0, 95.0), Some("Bestellung vorhanden?"));
    let s2 = c.at(a, p, "Marked process", (100.0, 95.0), Some("Mit Bestellung abgleichen"));
    let cmp = c.at(a, p, "Comparison 1", (125.0, 128.0), Some("Abgleich"));
    let s3 = c.at(a, p, "Process", (160.0, 95.0), Some("Zahlung freigeben"));
    c.act(s3, "Mark2");
    let db = c.at(a, p, "Database", (160.0, 55.0), Some("ERP"));
    let f = c.at(a, p, "File", (220.0, 95.0), Some("Ablage"));
    let ck = c.at(a, p, "Audit check 1", (40.0, 55.0), Some("Klärung"));
    let end = c.at(a, p, "Terminator", (220.0, 55.0), Some("Ende"));
    let xr = c.at(a, p, "Cross-reference", (90.0, 55.0), Some("B-12"));
    c.sized(a, p, "Note", (245.0, 140.0), (70.0, 28.0), Some("Stichprobe: jede zehnte Rechnung über 5 000 €"));
    c.flow(p, ev, 0, s1, 2);
    c.flow(p, s1, 0, d1, 2);
    c.flow(p, d1, 1, s2, 3);
    c.flow(p, s2, 1, s3, 3);
    c.flow(p, s3, 1, f, 3);
    c.flow(p, d1, 0, ck, 2);
    c.flow(p, s3, 0, db, 2);
    c.flow(p, f, 0, end, 2);
    c.flow(p, s2, 2, cmp, 3);
    c.flow(p, ck, 1, xr, 3);
}

// ---------------------------------------------------------------- page 3: a fault tree

pub(crate) fn fault_tree(c: &mut Ctx, p: PageRef) {
    let f = "fault_tree";
    c.label(p, (110.0, 200.0), 200.0, "Fehlerbaum: Pumpe fördert nicht (IEC 61025)");
    let top = c.at(f, p, "Event", (148.0, 180.0), Some("Pumpe fördert nicht"));
    let g1 = c.at(f, p, "OR gate", (148.0, 158.0), Some("G1"));
    let e1 = c.at(f, p, "Event", (80.0, 130.0), Some("Keine Energie"));
    let e2 = c.at(f, p, "Event", (148.0, 130.0), Some("Pumpe defekt"));
    let t1 = c.at(f, p, "Transfer in", (216.0, 132.0), Some("T1"));
    let g2 = c.at(f, p, "AND gate", (80.0, 108.0), Some("G2"));
    let g3 = c.at(f, p, "Voting gate", (148.0, 108.0), Some("G3"));
    let b1 = c.at(f, p, "Basic event", (60.0, 78.0), Some("Netz fällt aus"));
    let b2 = c.at(f, p, "House event", (100.0, 78.0), Some("Notstrom in Wartung"));
    let b3 = c.at(f, p, "Basic event", (128.0, 78.0), Some("Lager 1"));
    let b4 = c.at(f, p, "Basic event", (148.0, 78.0), Some("Lager 2"));
    let b5 = c.at(f, p, "Undeveloped event", (170.0, 78.0), Some("Dichtung"));
    let gi = c.at(f, p, "Inhibit gate", (230.0, 78.0), Some("G4"));
    let ce = c.at(f, p, "Conditional event", (268.0, 78.0), Some("Trockenlauf > 5 min"));
    let b6 = c.at(f, p, "Basic event", (230.0, 48.0), Some("Ventil zu"));
    let gx = c.at(f, p, "Exclusive OR gate", (40.0, 40.0), Some("G5"));
    c.act(gx, "Form1");
    c.at(f, p, "Priority AND gate", (70.0, 40.0), Some("G6"));
    c.connect(f, p, "Fault tree link", top, 1, g1, 0);
    for e in [e1, e2, t1] {
        c.connect(f, p, "Fault tree link", g1, 1, e, 0);
    }
    c.connect(f, p, "Fault tree link", e1, 1, g2, 0);
    c.connect(f, p, "Fault tree link", e2, 1, g3, 0);
    for b in [b1, b2] {
        c.connect(f, p, "Fault tree link", g2, 1, b, 0);
    }
    for b in [b3, b4, b5] {
        c.connect(f, p, "Fault tree link", g3, 1, b, 0);
    }
    c.connect(f, p, "Fault tree link", gi, 2, ce, 3);
    c.connect(f, p, "Fault tree link", gi, 1, b6, 0);
    c.num(g3, "K", 2.0);
    c.num(g3, "N", 3.0);
    c.num(b1, "Probability", 0.0001);
}

// ---------------------------------------------------------------- page 4: a value stream

pub(crate) fn value_stream(c: &mut Ctx, p: PageRef) {
    let v = "value_stream";
    c.label(p, (210.0, 290.0), 400.0, "Wertstrom: Fertigung von Gehäusen (Ist-Zustand)");
    c.at(v, p, "Customer/supplier", (40.0, 245.0), Some("Stahlwerk"));
    c.at(v, p, "Production control", (200.0, 255.0), Some("Produktionsplanung"));
    c.at(v, p, "Customer/supplier", (385.0, 245.0), Some("Kunde"));
    c.line(v, p, "Electronic information", (178.0, 255.0), (58.0, 255.0));
    c.line(v, p, "Electronic information", (368.0, 255.0), (222.0, 255.0));
    c.line(v, p, "Shipment arrow", (40.0, 233.0), (40.0, 180.0));
    c.line(v, p, "Shipment arrow", (385.0, 180.0), (385.0, 233.0));
    c.at(v, p, "Truck shipment", (64.0, 208.0), Some("2 × Woche"));
    c.at(v, p, "Truck shipment", (361.0, 208.0), Some("1 × täglich"));
    let names = ["Stanzen", "Schweißen", "Montage"];
    let data = [(39.0, 60.0, 85.0), (46.0, 10.0, 100.0), (62.0, 0.0, 100.0)];
    for (i, n) in names.iter().enumerate() {
        let x = 95.0 + 100.0 * i as f64;
        let pr = c.at(v, p, "Process", (x, 160.0), Some(n));
        c.num(pr, "Operators", (i + 1) as f64);
        let dt = c.at(v, p, "Data box", (x, 112.0), None);
        let (ct, co, up) = data[i];
        c.num(dt, "CycleTime", ct);
        c.num(dt, "ChangeoverTime", co);
        c.num(dt, "Uptime", up);
        c.num(dt, "Shifts", 2.0);
        c.line(v, p, "Manual information", (200.0, 246.0), (x, 174.0));
        let next = if i < 2 { x + 82.0 } else { 336.0 };
        c.line(v, p, "Push arrow", (x + 18.0, 140.0), (next, 140.0));
    }
    for (i, q) in [4600.0, 1100.0, 1600.0, 2700.0].iter().enumerate() {
        let inv = c.at(v, p, "Inventory", (45.0 + 100.0 * i as f64, 166.0), None);
        c.num(inv, "Quantity", *q);
    }
    c.at(v, p, "Kaizen burst", (50.0, 122.0), Some("Rüstzeit"));
    c.at(v, p, "Production kanban", (325.0, 205.0), None);
    for (i, (wait, work)) in [(5.0, 39.0), (7.6, 46.0), (1.8, 62.0), (2.7, 0.0)].iter().enumerate() {
        let seg = c.sized(v, p, "Timeline segment", (70.0 + 100.0 * i as f64, 62.0), (100.0, 14.0), None);
        c.num(seg, "WaitTime", *wait);
        c.num(seg, "ProcessTime", *work);
    }
    let tot = c.at(v, p, "Timeline total", (380.0, 38.0), None);
    c.num(tot, "LeadTime", 17.1);
    c.num(tot, "ProcessTime", 147.0);
}

// ---------------------------------------------------------------- page 5: a House of Quality

pub(crate) fn house_of_quality(c: &mut Ctx, p: PageRef) {
    let q = "house_of_quality";
    c.label(p, (148.0, 203.0), 260.0, "House of Quality: Akkuschrauber");
    // 6 requirements, 5 features; cells 12 x 9 mm: 40 + 10 + 5 x 12 wide, 2 x 8 + 6 x 9 + 28 + 30 high
    let (cx, cy, w, h) = (148.0, 100.0, 110.0, 128.0);
    let hq = c.sized(q, p, "House of Quality", (cx, cy), (w, h), None);
    c.num(hq, "Rows", 6.0);
    c.num(hq, "Columns", 5.0);
    let reqs = ["Lange Laufzeit", "Geringes Gewicht", "Hohes Drehmoment", "Liegt gut in der Hand", "Schnelles Laden", "Robust"];
    let weights = ["5", "4", "4", "3", "3", "2"];
    let feats = ["Akkukapazität (Ah)", "Gewicht (g)", "Drehmoment (Nm)", "Ladezeit (min)", "Griffumfang (mm)"];
    let targets = ["4,0", "1200", "60", "30", "130"];
    let importance = ["70", "47", "36", "27", "27"];
    // the parts in their order: Back, Roof, R1..R10, W1..W10, WH, C1..C10, T1 I1 .. T10 I10, TH, IH, Lines
    for (k, t) in reqs.iter().enumerate() {
        c.part_text(hq, 2 + k, t);
        c.part_text(hq, 12 + k, weights[k]);
    }
    for (k, t) in feats.iter().enumerate() {
        c.part_text(hq, 23 + k, t);
        c.part_text(hq, 33 + 2 * k, targets[k]);
        c.part_text(hq, 34 + 2 * k, importance[k]);
    }
    if let Some(s) = hq {
        super::recalc(c.tx, c.eng, s);
    }
    // the cells: column j, row i (from 1) of the matrix, in page mm
    let (x0, cw, rh, hb, hc) = (cx - w / 2.0 + 50.0, 12.0, 9.0, 8.0, 28.0);
    let ym = cy - h / 2.0 + 2.0 * hb + 6.0 * rh;
    let cell = |i: f64, j: f64| (x0 + (j - 0.5) * cw, ym - (i - 0.5) * rh);
    for (i, j, kind) in [(1, 1, 0), (2, 2, 0), (2, 1, 1), (3, 3, 0), (3, 1, 2), (4, 5, 0), (4, 2, 1), (5, 4, 0), (5, 1, 1), (6, 2, 2)] {
        let r = c.at(q, p, "Rating", cell(i as f64, j as f64), None);
        c.act(r, &format!("Rating{kind}"));
    }
    // the roof: the diamond of columns a < b
    let yb = ym + hc;
    for (a, b, kind) in [(1, 2, 2), (1, 3, 1), (1, 4, 2), (2, 3, 3), (3, 4, 1)] {
        let (a, b) = (a as f64, b as f64);
        let k = c.at(q, p, "Correlation", (x0 + (a + b - 1.0) * 0.5 * cw, yb + (b - a) * 0.5 * cw), None);
        c.act(k, &format!("Correlation{kind}"));
    }
}

// ---------------------------------------------------------------- checks

fn num(doc: &Document, s: ShapeRef, sec: Option<(&str, u32)>, row: Option<&str>, n: &str) -> f64 {
    let row = row.and_then(|r| crate::stencils::named(doc, r));
    crate::stencils::cell(doc, SheetRef::Shape(s), sec, row, n).and_then(|c| c.value.num()).unwrap_or(f64::NAN)
}

fn user(doc: &Document, s: ShapeRef, n: &str) -> f64 {
    num(doc, s, Some(("User", 0)), Some(n), "Value")
}

fn single(doc: &Document, s: ShapeRef, n: &str) -> f64 {
    num(doc, s, None, None, n)
}

// a section without the cell NoShow is shown
fn noshow(doc: &Document, s: ShapeRef, ix: u32) -> bool {
    let v = num(doc, s, Some(("Geometry", ix)), None, "NoShow");
    v.is_finite() && v != 0.0
}

fn shown_text(doc: &Document, s: ShapeRef) -> String {
    diagram_core::field::plain(doc, s)
}

// a drawing with one instance of `nu` (folder) dropped in language `lang` at (100, 100) mm
fn one(docs: &[(&'static str, Document)], folder: &str, nu: &str, lang: usize) -> Option<(Document, ShapeRef)> {
    super::one(find(docs, folder)?, nu, lang)
}

fn edit(doc: &mut Document, s: ShapeRef, f: impl FnOnce(&mut Transaction, &mut Engine)) {
    let mut tx = doc.transaction("edit");
    let mut eng = Engine::new();
    f(&mut tx, &mut eng);
    super::recalc(&mut tx, &mut eng, s);
    let _ = tx.commit();
}

pub(crate) fn checks(h: &mut H, docs: &[(&'static str, Document)]) {
    let de = diagram_core::instance::lang_index("de").unwrap_or(0);
    let en = diagram_core::instance::lang_index("en").unwrap_or(1);
    // House of Quality: 8 rows and 7 columns from the shape data; the cells follow the size, the texts
    // above the counts are hidden, the roof's lattice lies in the roof
    if let Some((mut doc, s)) = one(docs, "house_of_quality", "House of Quality", de) {
        edit(&mut doc, s, |tx, eng| {
            prop_num(tx, eng, s, "Rows", 8.0);
            prop_num(tx, eng, s, "Columns", 7.0);
        });
        let parts = crate::stencil_business::children(&doc, s);
        let hidden = |k: usize| parts.get(k).is_some_and(|&p| single(&doc, p, "HideText") != 0.0);
        let (w, hh) = (single(&doc, s, "Width") / MM, single(&doc, s, "Height") / MM);
        let (n, m, c, r) = (user(&doc, s, "N"), user(&doc, s, "M"), user(&doc, s, "C") / MM, user(&doc, s, "R") / MM);
        // R1..R10 are parts 2..11, C1..C10 parts 23..32
        let ok = n == 8.0 && m == 7.0 && (c - (w - 50.0) / 7.0).abs() < 1e-6
            && (r - (hh - 16.0 - 28.0 - (w - 50.0) / 2.0) / 8.0).abs() < 1e-6
            && !hidden(9) && hidden(10) && !hidden(29) && hidden(30) && parts.len() == 56;
        h.check("stencils/bp/hoq/counts", ok, format!("N {n} M {m}, cell {c:.3} x {r:.3} mm in {w} x {hh} mm, R8 shown {}, R9 hidden {}, C7 shown {}, C8 hidden {}, {} parts",
            !hidden(9), hidden(10), !hidden(29), hidden(30), parts.len()));
    }
    // the roof: Columns 3 puts the lines of the borders 3 .. 19 onto the roof's edges
    if let Some((mut doc, s)) = one(docs, "house_of_quality", "Correlation roof", de) {
        edit(&mut doc, s, |tx, eng| prop_num(tx, eng, s, "Columns", 3.0));
        let roof = crate::stencil_business::children(&doc, s).first().copied();
        let ok = roof.is_some_and(|p| {
            let (cw, w) = (user(&doc, s, "C"), single(&doc, s, "Width"));
            (cw * 3.0 - w).abs() < 1e-9 && !noshow(&doc, p, 0)
        });
        h.check("stencils/bp/hoq/roof", ok, format!("roof of 3 columns: cell {} of {}", user(&doc, s, "C") / MM, single(&doc, s, "Width") / MM));
    }
    // fields: the data box and the inventory show their shape data in the language dropped in
    for (lang, want) in [(de, "ZZ = 39 s"), (en, "C/T = 39 s")] {
        if let Some((mut doc, s)) = one(docs, "value_stream", "Data box", lang) {
            edit(&mut doc, s, |tx, eng| prop_num(tx, eng, s, "CycleTime", 39.0));
            let t = shown_text(&doc, s);
            h.check("stencils/bp/fields/data_box", t.starts_with(want), format!("„{t}“, want „{want} …“"));
        }
    }
    if let Some((mut doc, s)) = one(docs, "value_stream", "Inventory", de) {
        edit(&mut doc, s, |tx, eng| prop_num(tx, eng, s, "Quantity", 1234.0));
        let t = shown_text(&doc, s);
        h.check("stencils/bp/fields/inventory", t == "1234 Stück", format!("„{t}“"));
    }
    // the timeline: the waiting time above, the processing time below, none shown at 0
    if let Some((mut doc, s)) = one(docs, "value_stream", "Timeline segment", de) {
        edit(&mut doc, s, |tx, eng| {
            prop_num(tx, eng, s, "WaitTime", 2.5);
            prop_num(tx, eng, s, "ProcessTime", 0.0);
        });
        let parts = crate::stencil_business::children(&doc, s);
        let wait = parts.first().map(|&p| shown_text(&doc, p)).unwrap_or_default();
        let work_hidden = parts.get(1).is_some_and(|&p| single(&doc, p, "HideText") != 0.0);
        h.check("stencils/bp/fields/timeline", wait == "2.5 Tage" && work_hidden, format!("wait „{wait}“, work hidden {work_hidden}"));
    }
    // the push arrow: stripes of about 2 mm, their number from the length
    if let Some((mut doc, s)) = one(docs, "value_stream", "Push arrow", de) {
        edit(&mut doc, s, |tx, _| {
            crate::stencil_structs::set_single(tx, SheetRef::Shape(s), "EndX", (single(tx.doc(), s, "BeginX") / MM + 64.0) * MM, Some(diagram_core::Unit::Millimeters));
        });
        let (k, st, len) = (user(&doc, s, "K"), user(&doc, s, "S") / MM, single(&doc, s, "Width") / MM);
        let shown = (0..31).filter(|&ix| !noshow(&doc, s, ix)).count();
        h.check("stencils/bp/push_arrow", k == 14.0 && (st - 1.9586).abs() < 1e-3 && shown == 15, format!("length {len} mm: {k} stripes of {st:.4} mm, {shown} sections shown"));
    }
    // the audit mark: dropped checked; the row "Exception" shows the cross only
    if let Some((mut doc, s)) = one(docs, "audit", "Marked process", de) {
        let before = crate::stencil_business::children(&doc, s).last().map(|&ink| (0..4).map(|ix| !noshow(&doc, ink, ix)).collect::<Vec<_>>());
        edit(&mut doc, s, |tx, eng| {
            run_action(tx, eng, s, "Mark2");
        });
        let after = crate::stencil_business::children(&doc, s).last().map(|&ink| (0..4).map(|ix| !noshow(&doc, ink, ix)).collect::<Vec<_>>());
        let ok = before.as_deref() == Some(&[true, false, false, false][..]) && after.as_deref() == Some(&[false, true, false, false][..]);
        h.check("stencils/bp/audit_mark", ok, format!("marks shown before {before:?}, after Mark2 {after:?}"));
    }
    // the voting gate: k/n from the shape data, ≥k in the IEC 60617-12 form
    if let Some((mut doc, s)) = one(docs, "fault_tree", "Voting gate", de) {
        edit(&mut doc, s, |tx, eng| {
            prop_num(tx, eng, s, "K", 3.0);
            prop_num(tx, eng, s, "N", 4.0);
        });
        let parts = crate::stencil_business::children(&doc, s);
        let ratio = parts.get(1).map(|&p| shown_text(&doc, p)).unwrap_or_default();
        edit(&mut doc, s, |tx, eng| {
            run_action(tx, eng, s, "Form1");
        });
        let q = parts.last().map(|&p| shown_text(&doc, p)).unwrap_or_default();
        let classic_hidden = parts.first().is_some_and(|&b| noshow(&doc, b, 0));
        let box_shown = parts.first().is_some_and(|&b| !noshow(&doc, b, 1));
        h.check("stencils/bp/voting_gate", ratio == "3/4" && q == "≥3" && classic_hidden && box_shown,
            format!("ratio „{ratio}“, IEC „{q}“, classic hidden {classic_hidden}, box shown {box_shown}"));
    }
    // the magnetic tape: circle and tangent in one outline, the tangent leaves the circle at the right
    if let Some((doc, s)) = one(docs, "audit", "Magnetic tape", de) {
        let b = crate::stencil_business::children(&doc, s).first().copied().unwrap_or(s);
        let xc = user(&doc, s, "XC") / MM;
        h.check("stencils/bp/tape", (xc - 17.230679).abs() < 1e-4 && doc.geometry(SheetRef::Shape(b)).len() == 1,
            format!("tangent leaves at {xc:.3} mm, {} sections", doc.geometry(SheetRef::Shape(b)).len()));
    }
}

// ---------------------------------------------------------------- the Visio counter-check

// every master of the nine stencils, a page per stencil (A3 at 1:1): the shapes in rows by the size each
// instance really has
fn all_shapes_doc(docs: &[(&'static str, Document)]) -> Option<(Document, bool)> {
    let mut ok = true;
    let mut doc = diagram_io::vsdx::new_document(diagram_core::DocKind::Drawing, diagram_io::vsdx::Measure::Metric);
    let mut eng = Engine::new();
    let mut pages = Vec::new();
    for (k, (folder, src)) in docs.iter().enumerate() {
        let title = String::from(diagram_core::instance::StencilTexts::of(src).name(0));
        pages.push((super::add_page(&mut doc, k == 0, &title, 420.0, 297.0)?, title, *folder));
    }
    super::netlab(&mut doc);
    for ((_, src), (page, title, folder)) in docs.iter().zip(pages) {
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
            super::recalc(&mut tx, &mut eng, s);
            let bb = diagram_core::structure::shape_box(tx.doc(), s);
            let (w, hh) = ((bb[2] - bb[0]) / MM, (bb[3] - bb[1]) / MM);
            if x + w > 410.0 && x > 10.0 {
                x = 10.0;
                y -= row_h + 14.0;
                row_h = 0.0;
            }
            let d = [(x - bb[0] / MM) * MM, (y - hh - bb[1] / MM) * MM];
            let _ = diagram_core::ops::move_shapes(&mut tx, &mut eng, &[s], d);
            super::recalc(&mut tx, &mut eng, s);
            x += w + 10.0;
            row_h = row_h.max(hh);
        }
        let _ = tx.commit();
    }
    Some((doc, ok))
}

/// diagramiotest --write-jd36-gegenprobe DIR: the files for the Visio counter-check of JD36 --
/// schablonen/: the nine stencils, metric and US; vorlagen/: the six templates (both measures, blank and
/// with their starters) and a drawing made in German from each starter; JD36-Probeblatt.vsdx;
/// JD36-Alle-Shapes.vsdx (a page per stencil) and JD36-Alle-Shapes-Kontrast.vsdx; each with
/// <name>-erwartet.tsv (the texts JFDiagrammer shows) and a PNG of every page
pub(crate) fn gegenprobe(dir: &str) -> i32 {
    use diagram_io::stencil;
    use diagram_io::vsdx::{self, Measure};
    let mut ok = true;
    let _ = plat::fs::mkdir_private(&format!("{dir}/schablonen"));
    let _ = plat::fs::mkdir_private(&format!("{dir}/vorlagen"));
    for folder in super::FOLDERS {
        for m in [Measure::Metric, Measure::Us] {
            match stencil::build_vssx(&crate::templates::files_of("stencils", folder), m) {
                Ok((b, bytes)) => ok &= plat::write_file(&format!("{dir}/schablonen/{}", b.vssx_name()), &bytes),
                Err(e) => {
                    crate::out(&format!("error: stencils/{folder}/{e}\n"));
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
            ok &= super::render_page(doc, p, &format!("{dir}/{name}-{}.png", k + 1), 110.0);
        }
        ok
    };
    const TEMPLATES: [&str; 6] = ["audit", "fault_tree", "itil", "six_sigma", "tqm", "value_stream"];
    for m in [Measure::Metric, Measure::Us] {
        let Ok(st) = crate::templates::stencils(m) else {
            crate::out("error: the stencils do not build\n");
            return 1;
        };
        for (folder, r) in crate::templates::build_all(m, &st) {
            if !TEMPLATES.contains(&folder) {
                continue;
            }
            let Ok(forms) = r else {
                crate::out(&format!("error: templates/{folder}\n"));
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
                ok &= save_all(&mut doc, &format!("JD36-{folder}-{starter}"));
            }
        }
    }
    match super::probe_doc() {
        Some(mut doc) => ok &= save_all(&mut doc, "JD36-Probeblatt"),
        None => ok = false,
    }
    let docs = super::all_built();
    match all_shapes_doc(&docs) {
        Some((mut doc, good)) => {
            ok &= good;
            ok &= save_all(&mut doc, "JD36-Alle-Shapes");
            // the same in the design Kontrast (no shape lines, solid fills)
            if let Some(d) = diagram_core::design::catalog::all().into_iter().find(|d| d.id == diagram_core::design::catalog::CONTRAST) {
                let mut tx = doc.transaction("design");
                let mut eng = Engine::new();
                if diagram_core::design::apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), diagram_core::design::apply::Scope::All, 0).is_ok() {
                    let _ = tx.commit();
                    ok &= save_all(&mut doc, "JD36-Alle-Shapes-Kontrast");
                }
            }
        }
        None => ok = false,
    }
    if ok { 0 } else { 1 }
}
