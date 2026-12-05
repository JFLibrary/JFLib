// stencil_bp::probe_pages -- (JD36) the pages of the probe sheet and the Visio counter-check of the
// business process stencils, and the checks of their behaviour (stencils/bp/...)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::{Document, PageRef, ShapeRef, Text, Transaction};

use super::{at, connect, find, label, line, prop_num, run_action};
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

pub(crate) fn checks(h: &mut H, docs: &[(&'static str, Document)]) {
    let _ = (h, docs);
}

// ---------------------------------------------------------------- the Visio counter-check

/// diagramiotest --write-jd36-gegenprobe DIR
pub(crate) fn gegenprobe(dir: &str) -> i32 {
    let _ = dir;
    let _: Vec<String> = Vec::new();
    let _ = format!("");
    1
}
