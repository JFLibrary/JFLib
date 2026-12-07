// stencil_notations::probe -- (JD43) the pages of the probe sheet and the Visio counter-check of the
// flowchart norms and older software notations, and the checks of their behaviour
// (stencils/notations/...)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::glue::{self, End, Target};
use diagram_core::{DocKind, Document, PageRef, ShapeRef, SheetRef, Transaction, Value};
use diagram_io::vsdx::{self, Measure};

use super::{add_page, all_built, at, connect, control, find, netlab, prop, recalc, render_page, run_action, Spot, MM};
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
        crate::stencil_structs::put(self.tx, self.st, page, "Text box", p, (w, 6.0), Some(t), &crate::stencil_structs::none);
    }

    // a connector of master `nu` of `folder` from a to b
    fn link(&mut self, folder: &str, page: PageRef, nu: &str, a: Option<Spot>, b: Option<Spot>, text: Option<&str>) -> Option<ShapeRef> {
        let src = find(self.docs, folder)?;
        connect(self.tx, self.eng, src, page, nu, a?, b?, text)
    }

    fn act(&mut self, s: Option<ShapeRef>, row: &str) {
        if let Some(s) = s {
            run_action(self.tx, self.eng, s, row);
        }
    }

    fn text_prop(&mut self, s: Option<ShapeRef>, row: &str, v: &str) {
        if let Some(s) = s {
            let _ = diagram_core::orgchart::set_field(self.tx, self.eng, s, row, v);
            recalc(self.tx, self.eng, s);
        }
    }

    // the masters `nus` of `folder` in a row from x at y, `dx` apart
    fn row(&mut self, folder: &str, page: PageRef, nus: &[&str], x: f64, y: f64, dx: f64) {
        for (i, nu) in nus.iter().enumerate() {
            self.at(folder, page, nu, (x + dx * i as f64, y), None);
        }
    }

    // a connection point (row from 0) of a shape, as an end
    fn pt(s: Option<ShapeRef>, row: u32) -> Option<Spot> {
        s.map(|s| Spot::Point(s, row))
    }
}

fn free(x: f64, y: f64) -> Option<Spot> {
    Some(Spot::Free(x, y))
}

// ---------------------------------------------------------------- page 1: shapes of every stencil

fn shapes(c: &mut Ctx, p: PageRef) {
    c.label(p, (210.0, 290.0), 400.0, "JD43 Probeblatt: Flussdiagramm-Normen und ältere Notationen (Design NetLab) – einige Shapes jeder Schablone");
    c.label(p, (110.0, 280.0), 200.0, "IDEF0 (SH-017, FIPS 183)");
    c.at("idef0", p, "Activity", (30.0, 262.0), None);
    c.at("idef0", p, "Branch point", (64.0, 262.0), None);
    let l = c.at("idef0", p, "Arrow label", (90.0, 266.0), None);
    if let Some(l) = l {
        control(c.tx, c.eng, l, "Tip", (30.0, -8.0));
    }
    c.sized("idef0", p, "IDEF0 title block", (250.0, 262.0), (180.0, 12.0), None);
    c.label(p, (110.0, 240.0), 200.0, "SDL (SH-020, ITU-T Z.100)");
    c.row("sdl", p, &["SDL start", "SDL state", "SDL input", "SDL output", "SDL task", "SDL decision", "SDL save", "Procedure call", "Create request"], 24.0, 222.0, 44.0);
    c.row("sdl", p, &["Procedure start", "Connector", "Return", "Stop"], 24.0, 198.0, 44.0);
    c.at("sdl", p, "SDL text", (215.0, 198.0), None);
    let cm = c.at("sdl", p, "SDL comment", (290.0, 198.0), None);
    if let Some(cm) = cm {
        control(c.tx, c.eng, cm, "Tip", (-12.0, 6.0));
    }
    c.label(p, (110.0, 178.0), 200.0, "Verschiedene Flussdiagramm-Shapes (SH-022, ISO 5807, ANSI X3.5)");
    c.row("flowchart_misc", p, &["Marked process", "Magnetic tape", "Delay", "Sort operation", "Collate", "Merge", "Extract", "Offline storage", "Card deck"], 24.0, 160.0, 42.0);
    c.row("flowchart_misc", p, &["Summing junction", "Or"], 385.0, 160.0, 22.0);
    c.label(p, (110.0, 140.0), 200.0, "EXPRESS-G (SH-279, ISO 10303-11)");
    c.row("express_g", p, &["EXPRESS-G entity", "Simple type", "Defined type", "Select type", "Enumeration type", "Page reference"], 24.0, 126.0, 36.0);
    c.label(p, (330.0, 140.0), 160.0, "Jackson (SH-280, JSP/JSD)");
    c.row("jackson", p, &["JSP component", "JSP iteration", "JSP selection"], 260.0, 126.0, 42.0);
    c.label(p, (110.0, 104.0), 200.0, "ORM (SH-281, ORM 2)");
    c.row("orm", p, &["Entity type", "Value type", "Binary fact type", "Uniqueness constraint", "Exclusion constraint"], 24.0, 88.0, 32.0);
    c.label(p, (300.0, 104.0), 200.0, "ROOM (SH-282)");
    c.row("room", p, &["Actor reference", "Replicated actor reference"], 200.0, 84.0, 50.0);
    c.row("room", p, &["ROOM port", "Conjugated port", "End port", "Relay port"], 290.0, 84.0, 10.0);
    c.row("room", p, &["ROOM state", "Initial point", "Choice point"], 350.0, 84.0, 25.0);
}

// ---------------------------------------------------------------- page 2: an IDEF0 diagram

// connection points of an activity (rows from 0): I1-I3 left, C1-C3 top, O1-O3 right, M1-M3 below
const I1: u32 = 0;
const I2: u32 = 1;
const C2: u32 = 4;
const C3: u32 = 5;
const O1: u32 = 6;
const O2: u32 = 7;
const M2: u32 = 10;

fn idef0(c: &mut Ctx, p: PageRef) {
    let f = "idef0";
    c.label(p, (110.0, 200.0), 200.0, "IDEF0: Auftrag abwickeln (A0)");
    let a1 = c.sized(f, p, "Activity", (95.0, 125.0), (45.0, 28.0), Some("Bestellung prüfen"));
    let a2 = c.sized(f, p, "Activity", (175.0, 85.0), (45.0, 28.0), Some("Ware versenden"));
    c.text_prop(a2, "Number", "2");
    c.text_prop(a2, "Detail", "A2");
    // inputs, controls, mechanisms from the boundary; outputs to it
    c.link(f, p, "IDEF0 arrow", free(25.0, 125.0), Ctx::pt(a1, I2), Some("Bestellung"));
    c.link(f, p, "IDEF0 arrow", free(95.0, 175.0), Ctx::pt(a1, C2), Some("Preisliste"));
    c.link(f, p, "IDEF0 arrow", free(95.0, 40.0), Ctx::pt(a1, M2), Some("Vertrieb"));
    c.link(f, p, "IDEF0 arrow", Ctx::pt(a1, O2), Ctx::pt(a2, I2), Some("Auftrag"));
    c.link(f, p, "IDEF0 arrow", free(175.0, 175.0), Ctx::pt(a2, C2), Some("Versandregeln"));
    c.link(f, p, "IDEF0 arrow", free(175.0, 25.0), Ctx::pt(a2, M2), Some("Lager"));
    c.link(f, p, "IDEF0 arrow", Ctx::pt(a2, O2), free(270.0, 85.0), Some("Lieferung"));
    // feedback: an output of A2 to a control of A1 (glued to the top, wherever A2 lies)
    let fb = c.link(f, p, "IDEF0 arrow", Ctx::pt(a2, O1), Ctx::pt(a1, C3), None);
    let lb = c.at(f, p, "Arrow label", (228.0, 135.0), Some("Rückfrage"));
    if let (Some(lb), Some(fb)) = (lb, fb) {
        // the tip on the vertical piece of the feedback arrow, 10 mm below the label
        let x = glue::path(c.tx.doc(), fb).iter().map(|q| q[0]).fold(f64::MIN, f64::max) / MM;
        control(c.tx, c.eng, lb, "Tip", (x - (228.0 - 12.5), -10.0));
    }
    // a branch: customer data to A1 (input) and A2 (input)
    let bp = c.at(f, p, "Branch point", (55.0, 55.0), None);
    c.link(f, p, "IDEF0 arrow segment", free(25.0, 55.0), Ctx::pt(bp, 0), Some("Kundendaten"));
    c.link(f, p, "IDEF0 arrow", Ctx::pt(bp, 0), Ctx::pt(a1, I1 + 2), None);
    c.link(f, p, "IDEF0 arrow", Ctx::pt(bp, 0), Ctx::pt(a2, I1 + 2), None);
    let tb = c.sized(f, p, "IDEF0 title block", (148.5, 10.0), (277.0, 12.0), None);
    c.text_prop(tb, "Title", "Auftrag abwickeln");
    c.text_prop(tb, "Number", "JD43-01");
}

// ---------------------------------------------------------------- page 3: an SDL process

fn sdl(c: &mut Ctx, p: PageRef) {
    let f = "sdl";
    c.label(p, (105.0, 290.0), 190.0, "SDL: Prozess Zähler (ITU-T Z.100)");
    let x = 70.0;
    let s0 = c.at(f, p, "SDL start", (x, 265.0), None);
    let st = c.at(f, p, "SDL state", (x, 240.0), Some("Bereit"));
    let sv = c.at(f, p, "SDL save", (x + 45.0, 215.0), Some("Stopp"));
    let i1 = c.at(f, p, "SDL input", (x, 215.0), Some("Zählen"));
    let t1 = c.at(f, p, "SDL task", (x, 190.0), Some("n := n + 1"));
    let d1 = c.at(f, p, "SDL decision", (x, 162.0), Some("n > 9"));
    let o1 = c.at(f, p, "SDL output", (x, 130.0), Some("Voll"));
    let pc = c.at(f, p, "Procedure call", (x + 60.0, 130.0), Some("Melden"));
    let n1 = c.at(f, p, "SDL state", (x, 105.0), Some("Bereit"));
    let n2 = c.at(f, p, "SDL state", (x + 60.0, 105.0), Some("Bereit"));
    for (a, b) in [(s0, st), (st, i1), (st, sv), (i1, t1), (t1, d1), (o1, n1), (pc, n2)] {
        c.link(f, p, "Flow line", a.map(Spot::Shape), b.map(Spot::Shape), None);
    }
    c.link(f, p, "Flow line", d1.map(Spot::Shape), o1.map(Spot::Shape), Some("(true)"));
    c.link(f, p, "Flow line", d1.map(Spot::Shape), pc.map(Spot::Shape), Some("(false)"));
    let tx = c.at(f, p, "SDL text", (x + 75.0, 260.0), Some("DCL n Integer := 0;"));
    let _ = tx;
}

// ---------------------------------------------------------------- page 4: an ORM fact type

fn orm(c: &mut Ctx, p: PageRef) {
    let f = "orm";
    c.label(p, (110.0, 200.0), 200.0, "ORM: Person hat Name");
    let person = c.at(f, p, "Entity type", (80.0, 120.0), None);
    let name = c.at(f, p, "Value type", (200.0, 120.0), None);
    let ft = c.at(f, p, "Binary fact type", (140.0, 120.0), Some("… hat …"));
    c.at(f, p, "Uniqueness constraint", (137.0, 123.5), None);
    // role 1 (left end, point 0) to Person, mandatory (the dot at the role); role 2 (right end, point 1) to Name
    let r1 = c.link(f, p, "Role connector", ft.map(|s| Spot::Point(s, 0)), person.map(Spot::Shape), None);
    c.act(r1, "Mandatory");
    c.link(f, p, "Role connector", ft.map(|s| Spot::Point(s, 1)), name.map(Spot::Shape), None);
    c.label(p, (140.0, 90.0), 200.0, "Jede Person hat höchstens einen Namen (Strich über Rolle 1) und mindestens einen (Punkt).");
    // a ternary (Rollen › 3 in the context menu) and a vertical binary
    let t3 = c.at(f, p, "Binary fact type", (120.0, 60.0), Some("… liefert … an …"));
    c.act(t3, "Roles3");
    let v = c.at(f, p, "Binary fact type", (220.0, 60.0), Some("… leitet …"));
    c.act(v, "Dir1");
}

/// the probe drawing: 1 shapes of every stencil, 2 an IDEF0 diagram, 3 an SDL process, 4 an ORM fact type
pub(crate) fn probe_doc() -> Option<Document> {
    let docs = all_built();
    let st = crate::stencil_business::built("standard").ok()?;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let pages = [
        add_page(&mut doc, true, "Shapes", 420.0, 297.0)?,
        add_page(&mut doc, false, "IDEF0", 297.0, 210.0)?,
        add_page(&mut doc, false, "SDL", 210.0, 297.0)?,
        add_page(&mut doc, false, "ORM", 297.0, 210.0)?,
    ];
    netlab(&mut doc);
    let mut eng = crate::stencil_software::metrics_engine();
    let mut tx = doc.transaction("probe");
    let mut c = Ctx { tx: &mut tx, eng: &mut eng, docs: &docs, st: &st };
    shapes(&mut c, pages[0]);
    idef0(&mut c, pages[1]);
    sdl(&mut c, pages[2]);
    orm(&mut c, pages[3]);
    let _ = tx.commit();
    Some(doc)
}

// ---------------------------------------------------------------- checks

fn user(doc: &Document, s: ShapeRef, n: &str) -> f64 {
    let row = crate::stencils::named(doc, n);
    crate::stencils::cell(doc, SheetRef::Shape(s), Some(("User", 0)), row, "Value").and_then(|c| c.value.num()).unwrap_or(f64::NAN)
}

pub(crate) fn checks(h: &mut H, docs: &[(&'static str, Document)]) {
    // IDEF0: twelve points, three per side, each facing into the box
    if let Some((doc, s)) = super::one(find(docs, "idef0").unwrap_or(&docs[0].1), "Activity", 0) {
        let pts = glue::connection_points(&doc, s);
        let fr = diagram_core::ops::frame(&doc, s);
        let (lo, hi) = (fr.at([0.0, 0.0]), fr.at([fr.w, fr.h]));
        let (x0, y0, x1, y1) = (lo[0], lo[1], hi[0], hi[1]);
        let side = |k: usize| match k / 3 {
            0 => (x0, f64::NAN, [1.0, 0.0]),
            1 => (f64::NAN, y1, [0.0, -1.0]),
            2 => (x1, f64::NAN, [-1.0, 0.0]),
            _ => (f64::NAN, y0, [0.0, 1.0]),
        };
        let good = pts.len() == 12
            && pts.iter().enumerate().all(|(k, p)| {
                let (x, y, d) = side(k);
                (x.is_nan() || (p.at[0] - x).abs() < 1e-6) && (y.is_nan() || (p.at[1] - y).abs() < 1e-6) && p.dir.is_some_and(|q| (q[0] - d[0]).abs() < 1e-6 && (q[1] - d[1]).abs() < 1e-6)
            });
        h.check("stencils/notations/idef0/icom", good, format!("{} points {:?}", pts.len(), pts.iter().map(|p| (p.at, p.dir)).collect::<Vec<_>>()));
    }
    // ORM: the number of roles from the shape data, clamped to 1 .. 8
    if let Some((mut doc, s)) = super::one(find(docs, "orm").unwrap_or(&docs[0].1), "Binary fact type", 0) {
        let mut seen = Vec::new();
        for v in [3.0, 0.0, 12.0] {
            let mut tx = doc.transaction("roles");
            let mut eng = Engine::new();
            prop(&mut tx, &mut eng, s, "Roles", Value::Num(v));
            let _ = tx.commit();
            seen.push(user(&doc, s, "N"));
        }
        h.check("stencils/notations/orm/roles", seen == [3.0, 1.0, 8.0], format!("N {seen:?} (want 3, 1, 8)"));
    }
    let _ = (Target::None, End::Begin, MM, recalc as fn(&mut Transaction, &mut Engine, ShapeRef));
}

// ---------------------------------------------------------------- the Visio counter-check

fn all_shapes_doc(docs: &[(&'static str, Document)]) -> Option<(Document, bool)> {
    let mut ok = true;
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let mut eng = Engine::new();
    let mut pages = Vec::new();
    for (k, (folder, src)) in docs.iter().enumerate() {
        let title = String::from(diagram_core::instance::StencilTexts::of(src).name(0));
        pages.push((add_page(&mut doc, k == 0, &title, 420.0, 297.0)?, title, *folder));
    }
    netlab(&mut doc);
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
            recalc(&mut tx, &mut eng, s);
            let bb = diagram_core::structure::shape_box(tx.doc(), s);
            let (w, hh) = ((bb[2] - bb[0]) / MM, (bb[3] - bb[1]) / MM);
            if x + w > 410.0 && x > 10.0 {
                x = 10.0;
                y -= row_h + 14.0;
                row_h = 0.0;
            }
            let d = [(x - bb[0] / MM) * MM, (y - hh - bb[1] / MM) * MM];
            let _ = diagram_core::ops::move_shapes(&mut tx, &mut eng, &[s], d);
            recalc(&mut tx, &mut eng, s);
            x += w + 10.0;
            row_h = row_h.max(hh);
        }
        let _ = tx.commit();
    }
    Some((doc, ok))
}

/// diagramiotest --write-jd43-gegenprobe DIR: the files for the Visio counter-check of JD43 --
/// schablonen/: the seven stencils, metric and US; vorlagen/: the templates (both measures, blank and
/// with their starters) and a drawing made in German from each starter; JD43-Probeblatt.vsdx;
/// JD43-Alle-Shapes.vsdx (a page per stencil) and JD43-Alle-Shapes-Kontrast.vsdx; each with
/// <name>-erwartet.tsv (the texts JFDiagrammer shows) and a PNG of every page
pub(crate) fn gegenprobe(dir: &str) -> i32 {
    use diagram_io::stencil;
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
            ok &= render_page(doc, p, &format!("{dir}/{name}-{}.png", k + 1), 110.0);
        }
        ok
    };
    for m in [Measure::Metric, Measure::Us] {
        let Ok(st) = crate::templates::stencils(m) else {
            crate::out("error: the stencils do not build\n");
            return 1;
        };
        for (folder, r) in crate::templates::build_all(m, &st) {
            if !super::TEMPLATES.contains(&folder) {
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
                ok &= save_all(&mut doc, &format!("JD43-{folder}-{starter}"));
            }
        }
    }
    match probe_doc() {
        Some(mut doc) => ok &= save_all(&mut doc, "JD43-Probeblatt"),
        None => ok = false,
    }
    let docs = all_built();
    match all_shapes_doc(&docs) {
        Some((mut doc, good)) => {
            ok &= good;
            ok &= save_all(&mut doc, "JD43-Alle-Shapes");
            if let Some(d) = diagram_core::design::catalog::all().into_iter().find(|d| d.id == diagram_core::design::catalog::CONTRAST) {
                let mut tx = doc.transaction("design");
                let mut eng = Engine::new();
                if diagram_core::design::apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), diagram_core::design::apply::Scope::All, 0).is_ok() {
                    let _ = tx.commit();
                    ok &= save_all(&mut doc, "JD43-Alle-Shapes-Kontrast");
                }
            }
        }
        None => ok = false,
    }
    if ok { 0 } else { 1 }
}
