// stencil_schedule -- (JD40) the schedule stencils of apps/JFDiagrammer/stencils/gantt, calendar and
// pert (SH-263, SH-264, SH-265, written by stencils/make_schedule.py) and diagram_core::gantt,
// calendar, pert; own sources only
//
//   diagramiotest --write-jd40-probe DIR   probeblatt-jd40.png (and .vsdx): a Gantt chart (five
//                       tasks under a summary, a milestone, links, progress, today), a month with
//                       appointments, an event, symbols and the holidays, a small PERT network with
//                       its critical path; -kontur.png and -kontrast.png the sheet in the two other
//                       designs; gantt-alle.png, calendar-alle.png, pert-alle.png every master

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::calendar;
use diagram_core::design::apply::{self as design_apply, Scope};
use diagram_core::design::catalog;
use diagram_core::formula::Engine;
use diagram_core::gantt::{self, TaskSpec};
use diagram_core::glue::{self, End, Target};
use diagram_core::pert;
use diagram_core::render::Options;
use diagram_core::{field, CellAddr, Document, Owner, PageRef, ShapeRef, SheetRef, Text, Transaction, Unit, Value};
use diagram_view::export::raster;
use diagram_view::PageView;

use crate::stencil_structs::{none, put, sheet_doc};
use crate::out;

const MM: f64 = 1.0 / 25.4;

fn d(y: i64, m: u32, day: u32) -> f64 {
    field::ole_days(y, m, day, 0, 0, 0)
}

// the clock of the drawings here: Saturday 5 December 2026, 10:00
fn clock() -> f64 {
    field::ole_days(2026, 12, 5, 10, 0, 0)
}

fn built(folder: &'static str) -> Option<Document> {
    match crate::stencil_orgchart::built(folder) {
        Ok(d) => Some(d),
        Err(e) => {
            out(&format!("error: {e}\n"));
            None
        }
    }
}

fn tree(doc: &Document, s: ShapeRef) -> Vec<SheetRef> {
    let mut out = Vec::new();
    let mut stack = alloc::vec![s];
    while let Some(c) = stack.pop() {
        out.push(SheetRef::Shape(c));
        if let Some(sh) = doc.shape(c) {
            stack.extend(sh.children());
        }
    }
    out
}

fn recalc_shape(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef) {
    let sh = tree(tx.doc(), s);
    let _ = eng.recalc(tx, &sh);
}

fn set_prop_text(tx: &mut Transaction, s: ShapeRef, name: &str, v: &str) {
    let a = tx.named("Property", name, "Value");
    let t = tx.intern(v);
    let _ = tx.set_constant(SheetRef::Shape(s), &a, Value::Text(t), Some(Unit::Str));
}

fn set_prop_num(tx: &mut Transaction, s: ShapeRef, name: &str, v: f64) {
    let a = tx.named("Property", name, "Value");
    let _ = tx.set_constant(SheetRef::Shape(s), &a, Value::Num(v), None);
}

// a group's top-left corner moved to (x, y) mm
fn top_left(tx: &mut Transaction, eng: &mut Engine, s: ShapeRef, x: f64, y: f64) {
    let sheet = SheetRef::Shape(s);
    let v = |tx: &Transaction, c: &str| tx.doc().strings().get(c).and_then(|c| tx.doc().resolve(sheet, &CellAddr::single(c)).num()).unwrap_or(0.0);
    let (w, h, lx, ly) = (v(tx, "Width"), v(tx, "Height"), v(tx, "LocPinX"), v(tx, "LocPinY"));
    for (c, val) in [("PinX", x * MM + lx), ("PinY", y * MM - h + ly)] {
        let cs = tx.intern(c);
        let _ = tx.set_constant(sheet, &CellAddr::single(cs), Value::Num(val), Some(Unit::Millimeters));
    }
    let _ = w;
    recalc_shape(tx, eng, s);
}

fn german(doc: &mut Document) {
    doc.fields.months = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
}

// the probe sheet's page (mm)
const PW: f64 = 420.0;
const PH: f64 = 297.0;

fn gantt_part(tx: &mut Transaction, eng: &mut Engine, gs: &Document, page: PageRef) -> Option<ShapeRef> {
    let chart = put(tx, gs, page, "Gantt chart", (150.0, 250.0), (0.0, 0.0), None, &none)?;
    recalc_shape(tx, eng, chart);
    let mut cfg = gantt::config(tx.doc(), chart)?;
    let (start, end, major, minor, day) = gantt::suggest(d(2026, 11, 9), d(2026, 12, 18), 190.0 * MM);
    cfg.start = start;
    cfg.end = end;
    cfg.major = major;
    cfg.minor = minor;
    cfg.day_width = day;
    cfg.widths[5] = 19.0 * MM;
    if let Err(e) = gantt::configure(tx, eng, chart, &cfg) {
        out(&format!("error: gantt configure {e:?}\n"));
        return None;
    }
    let t = |name: &str, start: f64, dur: f64, complete: f64, level: u32, res: &str, preds: &[usize]| TaskSpec {
        level,
        complete,
        resources: String::from(res),
        preds: preds.to_vec(),
        ..TaskSpec::task(name, start, dur)
    };
    let specs = [
        TaskSpec { level: 0, ..TaskSpec::task("Neue Website", d(2026, 11, 9), 1.0) },
        t("Konzept", d(2026, 11, 9), 8.0, 100.0, 1, "Anna, Ben", &[]),
        t("Design", d(2026, 11, 9), 6.0, 60.0, 1, "Clara", &[1]),
        t("Umsetzung", d(2026, 11, 9), 10.0, 20.0, 1, "Ben, David", &[2]),
        t("Schulung", d(2026, 11, 9), 3.0, 0.0, 1, "Anna", &[2]),
        t("Test", d(2026, 11, 9), 5.0, 0.0, 1, "Clara, David", &[3]),
        TaskSpec { level: 1, preds: alloc::vec![4, 5], ..TaskSpec::milestone("Livegang", d(2026, 11, 9)) },
    ];
    if let Err(e) = gantt::import(tx, eng, chart, &specs, 0) {
        out(&format!("error: gantt import {e:?}\n"));
        return None;
    }
    // the today line
    if let Some(today) = put(tx, gs, page, "Gantt today", (150.0, 250.0), (0.0, 0.0), None, &none) {
        let _ = gantt::attach_today(tx, eng, chart, today);
    }
    top_left(tx, eng, chart, 10.0, 278.0);
    gantt::follow(tx, eng, chart).ok()?;
    Some(chart)
}

fn calendar_part(tx: &mut Transaction, eng: &mut Engine, cs: &Document, page: PageRef) -> Option<ShapeRef> {
    let month = put(tx, cs, page, "Month", (97.5, 130.0), (0.0, 0.0), None, &none)?;
    recalc_shape(tx, eng, month);
    calendar::set_region(tx, eng, month, &calendar::region("de-DE", Some(1))).ok()?;
    calendar::set_month(tx, eng, month, 2026, 12).ok()?;
    top_left(tx, eng, month, 10.0, 203.0);
    calendar::follow(tx, eng, month).ok()?;
    let appt = |tx: &mut Transaction, eng: &mut Engine, day: f64, h: f64, len: f64, subject: &str| -> Option<ShapeRef> {
        let p = calendar::point_of(tx.doc(), month, day, None)?;
        let e = put(tx, cs, page, "Appointment", (p[0] / MM, p[1] / MM), (0.0, 0.0), None, &none)?;
        recalc_shape(tx, eng, e);
        set_prop_text(tx, e, "Subject", subject);
        calendar::attach(tx, eng, e, month, p).ok()?;
        calendar::set_entry_dates(tx, eng, e, day + h / 24.0, day + (h + len) / 24.0).ok()?;
        Some(e)
    };
    appt(tx, eng, d(2026, 12, 1), 9.5, 1.0, "Abstimmung Design")?;
    appt(tx, eng, d(2026, 12, 8), 14.0, 1.5, "Teamtreffen")?;
    appt(tx, eng, d(2026, 12, 8), 16.0, 0.5, "Rückruf Kunde")?;
    appt(tx, eng, d(2026, 12, 18), 10.0, 1.0, "Livegang")?;
    appt(tx, eng, d(2026, 12, 22), 15.0, 2.0, "Weihnachtsfeier")?;
    // the test week as an event over the days
    let p = calendar::point_of(tx.doc(), month, d(2026, 12, 11), None)?;
    let ev = put(tx, cs, page, "Multi-day event", (p[0] / MM, p[1] / MM), (0.0, 0.0), None, &none)?;
    recalc_shape(tx, eng, ev);
    set_prop_text(tx, ev, "Subject", "Test");
    calendar::attach(tx, eng, ev, month, p).ok()?;
    calendar::set_entry_dates(tx, eng, ev, d(2026, 12, 11), d(2026, 12, 17)).ok()?;
    // symbols on their days
    for (nu, day) in [("Idea", d(2026, 12, 2)), ("Birthday", d(2026, 12, 9)), ("Travel by train", d(2026, 12, 14)), ("Important", d(2026, 12, 18)), ("Sun", d(2026, 12, 27)), ("Clock", d(2026, 12, 8))] {
        let p = calendar::point_of(tx.doc(), month, day, None)?;
        let s = put(tx, cs, page, nu, (p[0] / MM, p[1] / MM), (0.0, 0.0), None, &none)?;
        recalc_shape(tx, eng, s);
        calendar::attach(tx, eng, s, month, p).ok()?;
    }
    calendar::arrange(tx, eng, month).ok()?;
    Some(month)
}

fn pert_part(tx: &mut Transaction, eng: &mut Engine, ps: &Document, page: PageRef) -> Option<()> {
    let node = |tx: &mut Transaction, eng: &mut Engine, nu: &str, at: (f64, f64), nr: &str, name: &str, dur: f64| -> Option<ShapeRef> {
        let s = put(tx, ps, page, nu, at, (0.0, 0.0), None, &none)?;
        recalc_shape(tx, eng, s);
        if nu == "PERT 1" {
            set_prop_text(tx, s, "Nr", nr);
            set_prop_num(tx, s, "Duration", dur);
            let _ = tx.set_text(s, Some(Text::plain(name)));
        }
        recalc_shape(tx, eng, s);
        Some(s)
    };
    let y1 = 172.0;
    let start = node(tx, eng, "PERT start", (210.0, y1), "", "", 0.0)?;
    let konzept = node(tx, eng, "PERT 1", (255.0, y1), "1", "Konzept", 8.0)?;
    let design = node(tx, eng, "PERT 1", (318.0, y1), "2", "Design", 6.0)?;
    let umsetzung = node(tx, eng, "PERT 1", (381.0, y1), "3", "Umsetzung", 10.0)?;
    let schulung = node(tx, eng, "PERT 1", (318.0, 128.0), "4", "Schulung", 3.0)?;
    let test = node(tx, eng, "PERT 1", (381.0, 128.0), "5", "Test", 5.0)?;
    let end = node(tx, eng, "PERT end", (381.0, 88.0), "", "", 0.0)?;
    let link = |tx: &mut Transaction, eng: &mut Engine, a: ShapeRef, ra: usize, b: ShapeRef, rb: usize| -> Option<()> {
        let pa = glue::connection_points(tx.doc(), a).get(ra).copied()?;
        let pb = glue::connection_points(tx.doc(), b).get(rb).copied()?;
        let c = put(tx, ps, page, "Dynamic connector", (pa.at[0] / MM, pa.at[1] / MM), (0.0, 0.0), None, &none)?;
        recalc_shape(tx, eng, c);
        glue::glue(tx, eng, c, End::Begin, pa.at, Target::Point { shape: a, row: pa.row }).ok()?;
        glue::glue(tx, eng, c, End::End, pb.at, Target::Point { shape: b, row: pb.row }).ok()?;
        Some(())
    };
    // rows: 0 bottom, 1 right, 2 top, 3 left
    link(tx, eng, start, 1, konzept, 3)?;
    link(tx, eng, konzept, 1, design, 3)?;
    link(tx, eng, design, 1, umsetzung, 3)?;
    link(tx, eng, design, 0, schulung, 2)?;
    link(tx, eng, umsetzung, 0, test, 2)?;
    link(tx, eng, test, 0, end, 2)?;
    link(tx, eng, schulung, 0, end, 3)?;
    if let Err(e) = pert::relink(tx, eng, Owner::Page(page)) {
        out(&format!("error: pert relink {e:?}\n"));
        return None;
    }
    let leg = put(tx, ps, page, "PERT legend 1", (226.0, 104.0), (0.0, 0.0), None, &none)?;
    recalc_shape(tx, eng, leg);
    Some(())
}

fn probe_doc() -> Option<(Document, PageRef)> {
    let gs = built("gantt")?;
    let cs = built("calendar")?;
    let ps = built("pert")?;
    let st = crate::stencil_business::built("standard").ok()?;
    let (mut doc, page) = sheet_doc(PW, PH)?;
    doc.fields.now = clock();
    german(&mut doc);
    let mut tx = doc.transaction("probe");
    let mut eng = crate::stencil_software::metrics_engine();
    let eng = &mut eng;
    let title = |tx: &mut Transaction, x: f64, y: f64, w: f64, t: &str| {
        put(tx, &st, page, "Text box", (x + w * 0.5, y), (w, 6.0), Some(t), &none);
    };
    title(&mut tx, 10.0, PH - 7.0, 400.0, "JD40 Probeblatt: Terminplan im NetLab-Stil (Design NetLab) – Gantt-Diagramm, Monatskalender, PERT-Netzplan; „heute“ ist Samstag, 5.12.2026");
    title(&mut tx, 10.0, PH - 14.0, 400.0, "Gantt: Sammelvorgang mit fünf Vorgängen und Meilenstein, Verknüpfungen Ende–Anfang (Arbeitstage Mo–Fr), Fortschritt als dunkles Band, Heute-Linie; Skala Monate/Wochen");
    gantt_part(&mut tx, eng, &gs, page)?;
    let leg = put(&mut tx, &gs, page, "Gantt legend", (370.0, 255.0), (0.0, 0.0), None, &none)?;
    recalc_shape(&mut tx, eng, leg);
    title(&mut tx, 10.0, 208.0, 190.0, "Kalender: Dezember 2026, Wochenbeginn Montag, Feiertage Deutschland; Termine, mehrtägiges Ereignis, Symbole");
    calendar_part(&mut tx, eng, &cs, page)?;
    title(&mut tx, 200.0, 208.0, 210.0, "PERT: Netzplan derselben Vorgänge (Dauer in Arbeitstagen), kritischer Weg rot");
    pert_part(&mut tx, eng, &ps, page)?;
    let sheets: Vec<SheetRef> = tx.doc().all_shapes(Owner::Page(page)).map(SheetRef::Shape).collect();
    let _ = eng.recalc(&mut tx, &sheets);
    let _ = tx.commit();
    Some((doc, page))
}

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

fn in_design(doc: &Document, id: u32) -> Option<Document> {
    let d = catalog::all().into_iter().find(|d| d.id == id)?;
    let mut other = doc.clone();
    let mut tx = other.transaction("design");
    let mut eng = crate::stencil_software::metrics_engine();
    design_apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), Scope::All, 0).ok()?;
    let _ = tx.commit();
    Some(other)
}

/// diagramiotest --write-jd40-probe DIR
pub fn previews(dir: &str) -> i32 {
    let mut ok = true;
    for f in ["gantt", "calendar", "pert"] {
        ok &= crate::stencil_overview::write(dir, f);
    }
    let Some((mut doc, page)) = probe_doc() else { return 1 };
    ok &= crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd40.vsdx"));
    ok &= render_page(&mut doc, page, &format!("{dir}/probeblatt-jd40.png"), 150.0);
    for (id, file) in [(catalog::CONTOUR, "probeblatt-jd40-kontur.png"), (catalog::CONTRAST, "probeblatt-jd40-kontrast.png")] {
        if let Some(mut other) = in_design(&doc, id) {
            ok &= render_page(&mut other, page, &format!("{dir}/{file}"), 110.0);
        }
    }
    if ok { 0 } else { 1 }
}
