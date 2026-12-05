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

// ---------------------------------------------------------------- the checks

//   stencils/schedule/<folder>/<measure>   gantt, calendar, pert in both measures: build, write ->
//                       read the same, the masters (names in five languages, category schedule,
//                       the hidden ones), every formula stable after a full recalculation
//   stencils/schedule/gantt   rows from specs: dates on working days, links push the successors,
//                       a summary over its children, a finish typed in Visio's way sets the
//                       duration, indent, delete and repair, the scale's ticks, relink unchanged
//   stencils/schedule/calendar   December 2026: the first day shown, the holidays (by formula, also
//                       Easter), another region, an appointment on its day, hidden in another month,
//                       an event over two weeks, the slots of a day
//   stencils/schedule/pert   the network's formulas equal pert::schedule, a duration changed
//   stencils/schedule/roundtrip   the probe drawing written and read back: charts, rows, links,
//                       sheets, entries, nodes

const MASTERS_GANTT: usize = 15;
const MASTERS_CALENDAR: usize = 40;
const MASTERS_PERT: usize = 9;

fn num_of(doc: &Document, s: ShapeRef, name: &str) -> f64 {
    diagram_core::structure::user_num(doc, s, name).unwrap_or(f64::NAN)
}

pub fn run(h: &mut crate::H) {
    use diagram_core::instance::MasterTexts;
    use diagram_io::stencil;
    use diagram_io::vsdx::Measure;
    for (folder, count) in [("gantt", MASTERS_GANTT), ("calendar", MASTERS_CALENDAR), ("pert", MASTERS_PERT)] {
        for m in [Measure::Metric, Measure::Us] {
            let tag = format!("stencils/schedule/{folder}/{}", if m == Measure::Us { "us" } else { "metric" });
            if !h.on(&tag) {
                continue;
            }
            let bytes = match stencil::build_vssx(&crate::templates::files_of("stencils", folder), m) {
                Ok((_, b)) => b,
                Err(e) => {
                    h.check(&tag, false, format!("{e}"));
                    continue;
                }
            };
            let Some(mut doc) = crate::stencils::read_back(h, &format!("{tag}/roundtrip"), &bytes) else { continue };
            let n = doc.masters().count();
            let five = doc.masters().all(|mr| {
                let t = MasterTexts::of(&doc, mr);
                t.names.iter().chain(t.prompts.iter()).all(|x| !x.is_empty())
            });
            let st = diagram_core::instance::StencilTexts::of(&doc);
            h.check(&format!("{tag}/masters"), n == count && five && st.category == "schedule", format!("{n} masters (want {count}), five languages {five}, category {}", st.category));
            doc.fields.now = stencil::BUILD_CLOCK;
            let (cells, written, bad) = crate::stencil_shapes::engine_state(&doc);
            h.check(&format!("{tag}/engine"), bad.is_empty() && written == 0, format!("{cells} formula cells, {written} changed, kept {bad:?}"));
        }
    }
    if h.on("stencils/schedule/gantt") {
        gantt_checks(h);
    }
    if h.on("stencils/schedule/calendar") {
        calendar_checks(h);
    }
    if h.on("stencils/schedule/pert") {
        pert_checks(h);
    }
    if h.on("stencils/schedule/roundtrip") {
        roundtrip(h);
    }
}

// a drawing with a Gantt chart of `specs` (A3, the scale Monday 5 Jan .. 2 Mar 2026, weeks)
fn chart_doc(specs: &[TaskSpec]) -> Option<(Document, PageRef, ShapeRef, Engine)> {
    let gs = built("gantt")?;
    let (mut doc, page) = sheet_doc(420.0, 297.0)?;
    doc.fields.now = clock();
    let mut eng = crate::stencil_software::metrics_engine();
    let mut tx = doc.transaction("chart");
    let chart = put(&mut tx, &gs, page, "Gantt chart", (20.0, 280.0), (0.0, 0.0), None, &none)?;
    recalc_shape(&mut tx, &mut eng, chart);
    let mut cfg = gantt::config(tx.doc(), chart)?;
    cfg.start = d(2026, 1, 5);
    cfg.end = d(2026, 3, 2);
    cfg.major = diagram_core::timeline::Scale::Months;
    cfg.minor = diagram_core::timeline::Scale::Weeks;
    gantt::configure(&mut tx, &mut eng, chart, &cfg).ok()?;
    gantt::import(&mut tx, &mut eng, chart, specs, 0).ok()?;
    let _ = tx.commit();
    Some((doc, page, chart, eng))
}

fn gantt_checks(h: &mut crate::H) {
    let name = "stencils/schedule/gantt";
    let t = |n: &str, start: f64, dur: f64, level: u32, preds: &[usize]| TaskSpec { level, preds: preds.to_vec(), ..TaskSpec::task(n, start, dur) };
    let specs = alloc::vec![
        TaskSpec { level: 0, ..TaskSpec::task("Projekt", d(2026, 1, 5), 1.0) },
        // starts on a Saturday: moved onto Monday 12 January
        t("A", d(2026, 1, 10), 5.0, 1, &[]),
        t("B", d(2026, 1, 5), 3.0, 1, &[1]),
        TaskSpec { level: 1, preds: alloc::vec![2], ..TaskSpec::milestone("M", d(2026, 1, 5)) },
    ];
    let Some((mut doc, _page, chart, mut eng)) = chart_doc(&specs) else {
        h.check(name, false, String::from("no chart"));
        return;
    };
    let w = gantt::Week::MON_FRI;
    let ts = gantt::tasks(&doc, chart);
    h.check(name, ts.len() == 4 && ts.iter().enumerate().all(|(i, x)| x.index as usize == i + 1), format!("four rows numbered: {:?}", ts.iter().map(|x| x.index).collect::<Vec<_>>()));
    let a = &ts[1];
    h.check(name, a.start == d(2026, 1, 12) && a.finish == d(2026, 1, 16) && a.duration == 5.0, format!("A from Monday 12 to Friday 16: {} .. {} ({} days)", a.start, a.finish, a.duration));
    let b = &ts[2];
    h.check(name, b.start == w.next_after(a.finish) && b.finish == d(2026, 1, 21), format!("B after A, three days: {} .. {}", b.start, b.finish));
    let m = &ts[3];
    h.check(name, m.kind == gantt::TaskKind::Milestone && m.start == d(2026, 1, 22) && m.finish == m.start, format!("the milestone after B: {}", m.start));
    let s = &ts[0];
    h.check(name, s.kind == gantt::TaskKind::Summary && s.start == a.start && s.finish == m.start && s.duration == w.working_days(a.start, m.start), format!("the summary over its children: {} .. {} ({})", s.start, s.finish, s.duration));
    let links = gantt::links(&doc, chart);
    h.check(name, links.len() == 2, format!("two links glued: {}", links.len()));
    // the ticks: months Jan, Feb, Mar and the weeks from 5 January
    let ticks = doc.shape(chart).map(|x| x.children().filter(|&c| diagram_core::structure::user_num(&doc, c, gantt::TICK_BAND).is_some()).count()).unwrap_or(0);
    let want = gantt::periods(d(2026, 1, 5), d(2026, 3, 2), diagram_core::timeline::Scale::Months, 1).len() + gantt::periods(d(2026, 1, 5), d(2026, 3, 2), diagram_core::timeline::Scale::Weeks, 1).len();
    h.check(name, ticks == want, format!("ticks {ticks} want {want}"));
    // the months' names in a date field (Visio formats them in its own language), the first January
    let first = doc.shape(chart).and_then(|x| x.children().find(|&c| diagram_core::structure::user_num(&doc, c, gantt::TICK_BAND) == Some(0.0)));
    let (pic, shown) = first.map(|c| (String::from(field::picture(&doc, SheetRef::Shape(c), 0)), field::shown(&doc, SheetRef::Shape(c), 0))).unwrap_or_default();
    let jan = format!("{} 2026", doc.fields.months[0]);
    h.check(name, pic == "{{MMMM yyyy}}" && shown == jan, format!("the first month tick: {shown:?} in {pic:?}, want {jan:?}"));
    // A two days longer (the duration, as the Shape Data window sets it): B and M move on
    let mut tx = doc.transaction("longer");
    let r = gantt::set_task(&mut tx, &mut eng, a.row, &gantt::TaskEdit { duration: Some(7.0), ..gantt::TaskEdit::default() });
    let _ = tx.commit();
    let ts2 = gantt::tasks(&doc, chart);
    h.check(name, r.is_ok() && ts2[1].finish == d(2026, 1, 20) && ts2[2].start == d(2026, 1, 21) && ts2[3].start == d(2026, 1, 26), format!("A 7 days: B {} M {}", ts2[2].start, ts2[3].start));
    // a finish typed into Prop.Finish (SETATREF): the duration follows
    let mut tx = doc.transaction("finish");
    let fa = tx.named("Property", "Finish", "Value");
    let r = eng.user_set(&mut tx, SheetRef::Shape(a.row), &fa, diagram_core::formula::Input::Value(Value::Num(d(2026, 1, 23)), Some(Unit::Date)));
    let _ = tx.commit();
    let a3 = gantt::task(&doc, a.row);
    h.check(name, r.is_ok() && a3.as_ref().is_some_and(|x| x.duration == 10.0 && x.finish == d(2026, 1, 23)), format!("finish typed: {:?}", a3.map(|x| (x.duration, x.finish))));
    // relink again changes nothing
    let sig = gantt::signature(&doc, chart);
    let mut tx = doc.transaction("relink");
    let r = gantt::repair(&mut tx, &mut eng, chart);
    let _ = tx.commit();
    h.check(name, r == Ok(false) && gantt::signature(&doc, chart) == sig, format!("repair without change: {r:?}"));
    // outdent B: no longer under the summary (but M still is)
    let mut tx = doc.transaction("level");
    let r = gantt::set_level(&mut tx, &mut eng, b.row, 0);
    let _ = tx.commit();
    let s2 = gantt::task(&doc, s.row).map(|x| x.finish);
    h.check(name, r.is_ok() && gantt::task(&doc, b.row).is_some_and(|x| x.level == 0), format!("B outdented, the summary ends {s2:?}"));
    // the user deletes A's row: renumbered, its links gone, B starts on its plan
    let mut tx = doc.transaction("delete");
    let _ = tx.delete_shapes(&[a.row]);
    let r = gantt::repair(&mut tx, &mut eng, chart);
    let _ = tx.commit();
    let ts4 = gantt::tasks(&doc, chart);
    h.check(name, r == Ok(true) && ts4.len() == 3 && ts4.iter().enumerate().all(|(i, x)| x.index as usize == i + 1) && gantt::links(&doc, chart).len() == 1, format!("after a delete: {} rows, {} links", ts4.len(), gantt::links(&doc, chart).len()));
    // a link that would close a circle is refused
    let rows = gantt::rows(&doc, chart);
    let mut tx = doc.transaction("circle");
    let r = gantt::link(&mut tx, &mut eng, rows[2], rows[1]);
    tx.rollback();
    h.check(name, r.is_err(), String::from("a circle refused"));
}

fn calendar_checks(h: &mut crate::H) {
    let name = "stencils/schedule/calendar";
    let Some(cs) = built("calendar") else {
        h.check(name, false, String::from("no stencil"));
        return;
    };
    let Some((mut doc, page)) = sheet_doc(297.0, 210.0) else { return };
    doc.fields.now = clock();
    let mut eng = crate::stencil_software::metrics_engine();
    let mut tx = doc.transaction("month");
    let Some(month) = put(&mut tx, &cs, page, "Month", (110.0, 105.0), (0.0, 0.0), None, &none) else {
        h.check(name, false, String::from("no month"));
        return;
    };
    recalc_shape(&mut tx, &mut eng, month);
    let _ = calendar::set_region(&mut tx, &mut eng, month, &calendar::region("de-DE", Some(1)));
    let r = calendar::set_month(&mut tx, &mut eng, month, 2026, 12);
    let _ = tx.commit();
    h.check(name, r.is_ok() && num_of(&doc, month, "JFD_CFirst") == d(2026, 11, 30), format!("December 2026 from Monday 30 November: {}", num_of(&doc, month, "JFD_CFirst")));
    let hol = |doc: &Document, day: f64| -> f64 {
        doc.shape(month).map(|x| x.children().find(|&c| num_of(doc, c, "D") == day).map_or(f64::NAN, |c| num_of(doc, c, "Hol"))).unwrap_or(f64::NAN)
    };
    h.check(name, hol(&doc, d(2026, 12, 25)) == 8.0 && hol(&doc, d(2026, 12, 26)) == 9.0 && hol(&doc, d(2026, 12, 24)) == 0.0, String::from("25 and 26 December are holidays 8 and 9, the 24th none"));
    h.check(name, num_of(&doc, month, "JFD_CEaster") == calendar::easter(2026), format!("Easter by formula: {}", num_of(&doc, month, "JFD_CEaster")));
    // April 2027 in the US, weeks from Sunday: Good Friday is no US holiday
    let mut tx = doc.transaction("us");
    let _ = calendar::set_region(&mut tx, &mut eng, month, &calendar::region("en-US", None));
    let _ = calendar::set_month(&mut tx, &mut eng, month, 2026, 11);
    let _ = tx.commit();
    h.check(name, num_of(&doc, month, "JFD_CFirst") == d(2026, 11, 1) && hol(&doc, d(2026, 11, 26)) > 0.0 && hol(&doc, d(2026, 11, 11)) > 0.0, format!("November 2026 in the US: first {} (Sunday), Thanksgiving and Veterans Day", num_of(&doc, month, "JFD_CFirst")));
    let mut tx = doc.transaction("back");
    let _ = calendar::set_region(&mut tx, &mut eng, month, &calendar::region("de-DE", Some(1)));
    let _ = calendar::set_month(&mut tx, &mut eng, month, 2026, 12);
    let _ = tx.commit();
    // an appointment on 8 December, a second one, an event 11 .. 17 December
    let mut tx = doc.transaction("entries");
    let mut made = Vec::new();
    for (nu, day) in [("Appointment", d(2026, 12, 8)), ("Appointment", d(2026, 12, 8)), ("Multi-day event", d(2026, 12, 11)), ("Clock", d(2026, 12, 9))] {
        let Some(p) = calendar::point_of(tx.doc(), month, day, None) else { continue };
        if let Some(e) = put(&mut tx, &cs, page, nu, (p[0] / MM, p[1] / MM), (0.0, 0.0), None, &none) {
            recalc_shape(&mut tx, &mut eng, e);
            if calendar::attach(&mut tx, &mut eng, e, month, p).is_ok() {
                made.push(e);
            }
        }
    }
    if let Some(&ev) = made.get(2) {
        let _ = calendar::set_entry_dates(&mut tx, &mut eng, ev, d(2026, 12, 11), d(2026, 12, 17));
    }
    let _ = tx.commit();
    h.check(name, made.len() == 4 && made.iter().all(|&e| calendar::sheet_of(&doc, e) == Some(month)), format!("four entries set onto the sheet: {}", made.len()));
    // every geometry of a shape and its parts hidden (Some(true)), all shown (Some(false)), mixed (None)
    let hidden = |doc: &Document, e: ShapeRef| -> Option<bool> {
        let st = doc.strings();
        let ns = st.get("NoShow")?;
        let mut shapes = alloc::vec![e];
        let mut i = 0;
        while i < shapes.len() {
            let kids: Vec<ShapeRef> = doc.shape(shapes[i]).map(|s| s.children().collect()).unwrap_or_default();
            shapes.extend(kids);
            i += 1;
        }
        let flags: Vec<bool> = shapes.iter().flat_map(|&s| doc.geometry(SheetRef::Shape(s)).into_iter().map(move |sec| (s, sec))).map(|(s, sec)| doc.resolve(SheetRef::Shape(s), &CellAddr { section: Some(sec), row: None, cell: ns }).num() == Some(1.0)).collect();
        if flags.is_empty() {
            None
        } else if flags.iter().all(|&f| f) {
            Some(true)
        } else if flags.iter().all(|&f| !f) {
            Some(false)
        } else {
            None
        }
    };
    if made.len() == 4 {
        let (a, b) = (made[0], made[1]);
        let pa = diagram_core::ops::frame(&doc, a).centre();
        let cell = calendar::point_of(&doc, month, d(2026, 12, 8), None).unwrap_or([0.0; 2]);
        let cw = num_of(&doc, month, "JFD_CCellW");
        h.check(name, (pa[0] - cell[0]).abs() < cw * 0.5 && num_of(&doc, a, "JFD_CShown") == 1.0, format!("the appointment in its day's column: {pa:?} cell {cell:?}"));
        let pb = diagram_core::ops::frame(&doc, b).centre();
        h.check(name, pb[1] < pa[1] - 1.0 * MM, format!("the second one below the first: {} < {}", pb[1], pa[1]));
        // January 2027: the December entries hide
        let mut tx = doc.transaction("jan");
        let _ = calendar::set_month(&mut tx, &mut eng, month, 2027, 1);
        let _ = tx.commit();
        h.check(name, num_of(&doc, a, "JFD_CShown") == 0.0, String::from("in January the appointment hides"));
        // a symbol (an SVG drawing without NoShow of its own) hides with it, every part of it
        h.check(name, hidden(&doc, made[3]) == Some(true), format!("in January the symbol hides: {:?}", hidden(&doc, made[3])));
        let mut tx = doc.transaction("dec");
        let _ = calendar::set_month(&mut tx, &mut eng, month, 2026, 12);
        let _ = tx.commit();
        h.check(name, hidden(&doc, made[3]) == Some(false), format!("in December the symbol shows: {:?}", hidden(&doc, made[3])));
        // the event: two segments (the weeks of 7 and 14 December)
        let shown = (0..6).filter(|&r| {
            let ev = made[2];
            let st = doc.strings();
            let (Some(g), Some(ns)) = (st.get("Geometry"), st.get("NoShow")) else { return false };
            doc.resolve(SheetRef::Shape(ev), &CellAddr { section: Some(diagram_core::SecKey { name: g, index: r }), row: None, cell: ns }).num() == Some(0.0)
        }).count();
        h.check(name, shown == 2, format!("the event over two weeks: {shown} segments"));
    }
}

fn pert_checks(h: &mut crate::H) {
    let name = "stencils/schedule/pert";
    let Some(ps) = built("pert") else {
        h.check(name, false, String::from("no stencil"));
        return;
    };
    let Some((mut doc, page)) = sheet_doc(297.0, 210.0) else { return };
    let mut eng = crate::stencil_software::metrics_engine();
    let mut tx = doc.transaction("net");
    let durs = [3.0, 2.0, 5.0, 4.0];
    let mut ns = Vec::new();
    for (i, &du) in durs.iter().enumerate() {
        let at = (40.0 + 70.0 * i as f64, if i == 1 { 60.0 } else { 140.0 });
        if let Some(s) = put(&mut tx, &ps, page, "PERT 1", at, (0.0, 0.0), None, &none) {
            recalc_shape(&mut tx, &mut eng, s);
            set_prop_num(&mut tx, s, "Duration", du);
            ns.push(s);
        }
    }
    let edges = [(0usize, 1usize), (0, 2), (1, 3), (2, 3)];
    for &(a, b) in &edges {
        let (Some(&sa), Some(&sb)) = (ns.get(a), ns.get(b)) else { continue };
        let pa = glue::connection_points(tx.doc(), sa).get(1).copied();
        let pb = glue::connection_points(tx.doc(), sb).get(3).copied();
        if let (Some(pa), Some(pb)) = (pa, pb) {
            let _ = glue::new_connector(&mut tx, &mut eng, Owner::Page(page), (pa.at, Target::Point { shape: sa, row: pa.row }), (pb.at, Target::Point { shape: sb, row: pb.row }));
        }
    }
    let r = pert::relink(&mut tx, &mut eng, Owner::Page(page));
    let _ = tx.commit();
    let want = pert::schedule(&durs, &edges).unwrap_or_default();
    let got: Vec<Option<pert::Times>> = ns.iter().map(|&s| pert::times(&doc, s)).collect();
    let same = got.len() == want.len() && got.iter().zip(&want).all(|(g, w)| g.as_ref() == Some(w));
    h.check(name, r.is_ok() && same, format!("the network's formulas: {got:?}"));
    h.check(name, ns.len() == 4 && num_of(&doc, ns[1], "JFD_PCrit") == 0.0 && num_of(&doc, ns[2], "JFD_PCrit") == 1.0, String::from("B has float, C is critical"));
    // B 6 instead of 2: by the formulas alone, B becomes critical
    let mut tx = doc.transaction("dur");
    set_prop_num(&mut tx, ns[1], "Duration", 6.0);
    let all: Vec<SheetRef> = tx.doc().all_shapes(Owner::Page(page)).map(SheetRef::Shape).collect();
    let _ = eng.recalc(&mut tx, &all);
    let _ = eng.recalc(&mut tx, &all);
    let _ = tx.commit();
    let want = pert::schedule(&[3.0, 6.0, 5.0, 4.0], &edges).unwrap_or_default();
    let got: Vec<Option<pert::Times>> = ns.iter().map(|&s| pert::times(&doc, s)).collect();
    h.check(name, got.iter().zip(&want).all(|(g, w)| g.as_ref() == Some(w)), format!("a longer B: {got:?}"));
    // relink again writes nothing
    let mut tx = doc.transaction("again");
    let _ = pert::relink(&mut tx, &mut eng, Owner::Page(page));
    let c = tx.commit();
    let steps = c.map_or(0, |c| c.steps());
    h.check(name, steps == 0, format!("relink again: {steps} steps"));
}

fn roundtrip(h: &mut crate::H) {
    let name = "stencils/schedule/roundtrip";
    let Some((doc, page)) = probe_doc() else {
        h.check(name, false, String::from("no probe drawing"));
        return;
    };
    let count = |d: &Document, p: PageRef| -> (usize, usize, usize, usize, usize, usize) {
        let o = Owner::Page(p);
        let charts: Vec<ShapeRef> = d.top_shapes(o).filter(|&s| gantt::is_chart(d, s)).collect();
        let rows: usize = charts.iter().map(|&c| gantt::rows(d, c).len()).sum();
        let links: usize = charts.iter().map(|&c| gantt::links(d, c).len()).sum();
        let sheets: Vec<ShapeRef> = d.top_shapes(o).filter(|&s| calendar::sheet_kind(d, s).is_some()).collect();
        let entries: usize = sheets.iter().map(|&s| calendar::entries(d, s).len()).sum();
        (charts.len(), rows, links, sheets.len(), entries, pert::edges(d, o).len())
    };
    let before = count(&doc, page);
    h.check(name, before == (1, 7, 6, 1, 12, 7), format!("charts, rows, links, sheets, entries, PERT links: {before:?}"));
    match diagram_io::vsdx::write(&doc, &diagram_io::vsdx::WriteOptions::DEFAULT).ok().and_then(|b| diagram_io::vsdx::read(&b, &diagram_io::vsdx::Limits::VSDX).ok()) {
        Some(back) => {
            let back = back.doc;
            let p = back.pages().next();
            let after = p.map(|p| count(&back, p)).unwrap_or_default();
            h.check(name, after == before, format!("read back: {after:?} want {before:?}"));
        }
        None => h.check(name, false, String::from("write/read failed")),
    }
}

/// diagramiotest --write-jd40-gegenprobe DIR: the files of the Visio counter-check of JD40 -- the
/// three stencils in both measures, the probe sheet and its copy in the design Kontrast;
/// vorlagen/: the templates timeline, calendar and gantt (both measures, blank and with each
/// starter); JD40-<folder>-<starter>.vsdx (and .png): a drawing made in German from each starter
pub fn gegenprobe(dir: &str) -> i32 {
    use diagram_io::stencil;
    use diagram_io::vsdx::{self, Limits, Measure};
    let mut ok = true;
    let _ = plat::fs::mkdir_private(&format!("{dir}/vorlagen"));
    for m in [Measure::Metric, Measure::Us] {
        let Ok(st) = crate::templates::stencils(m) else {
            out("error: the stencils do not build\n");
            return 1;
        };
        for (folder, r) in crate::templates::build_all(m, &st) {
            if !["timeline", "calendar", "gantt"].contains(&folder) {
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
                let Ok(l) = vsdx::read(&bytes, &Limits::VSDX) else {
                    ok = false;
                    continue;
                };
                let mut doc = l.doc;
                diagram_io::template::to_drawing(&mut doc, 0);
                let Some(page) = doc.pages().next() else { continue };
                let name = format!("JD40-{folder}-{starter}");
                ok &= crate::stencil_business::save(&doc, &format!("{dir}/{name}.vsdx"));
                ok &= render_page(&mut doc, page, &format!("{dir}/{name}.png"), 110.0);
            }
        }
    }
    for folder in ["gantt", "calendar", "pert"] {
        for m in [Measure::Metric, Measure::Us] {
            match stencil::build_vssx(&crate::templates::files_of("stencils", folder), m) {
                Ok((_, bytes)) => {
                    let path = format!("{dir}/{}", stencil::file_name(folder, m));
                    let w = plat::write_file(&path, &bytes);
                    out(&format!("{} {path}\n", if w { "wrote" } else { "error: cannot write" }));
                    ok &= w;
                }
                Err(e) => {
                    out(&format!("error: {e}\n"));
                    ok = false;
                }
            }
        }
    }
    let Some((doc, _)) = probe_doc() else { return 1 };
    ok &= crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd40.vsdx"));
    if let Some(k) = in_design(&doc, catalog::CONTRAST) {
        ok &= crate::stencil_business::save(&k, &format!("{dir}/probeblatt-jd40-kontrast.vsdx"));
    }
    if ok { 0 } else { 1 }
}
