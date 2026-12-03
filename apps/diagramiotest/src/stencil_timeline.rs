// stencil_timeline -- (JD33) the timeline stencil of apps/JFDiagrammer/stencils/timeline (SH-266,
// written by stencils/make_timeline.py) and diagram_core::timeline; own sources only
//
//   stencils/timeline/<measure>   both measures build; write -> read is the same; the order of the
//                       masters, names in five languages, the tick master hidden and named by the
//                       timelines (USE), Visio's cells (visTimeline, solsh, visShapeType)
//   stencils/timeline/attach   a milestone, an interval, today and the elapsed time dropped onto a
//                       block timeline: set onto it with the dates of their places; the place
//                       follows a changed date, changed timeline dates and a moved timeline (the
//                       formulas alone, recalculated); a moved milestone takes the date of its new
//                       place, one moved away is loose again
//   stencils/timeline/ticks   configure(): months -> 5 ticks with their dates, weeks, the ticks follow
//                       the timeline's dates by formula and hide outside
//   stencils/timeline/expand   an expanded timeline shows a part of another, a synchronized
//                       milestone follows its source
//   stencils/timeline/roundtrip   the probe drawing written and read back: kinds, links and dates
//
//   diagramiotest --write-jd33-probe DIR   probeblatt-jd33.png (and .vsdx): the three timelines, the
//                       eight milestone forms, the intervals, today, the elapsed time, a small project
//                       timeline with an expanded part; -kontur.png and -kontrast.png the sheet in the
//                       two other designs; timeline-alle.png every master (stencil_overview.rs)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::design::apply::{self as design_apply, Scope};
use diagram_core::design::catalog;
use diagram_core::formula::Engine;
use diagram_core::render::Options;
use diagram_core::timeline::{self, Config, Kind, Scale};
use diagram_core::{field, ops, CellAddr, Document, Owner, PageRef, ShapeRef, SheetRef, Transaction, Unit, Value};
use diagram_core::instance::{self, MasterTexts};
use diagram_core::structure::user_num;
use diagram_io::stencil;
use diagram_io::vsdx::{self, Limits, Measure};
use diagram_view::export::raster;
use diagram_view::PageView;

use crate::stencil_structs::{none, put, sheet_doc};
use crate::templates::files_of;
use crate::{out, H};

const MM: f64 = 1.0 / 25.4;

fn d(y: i64, m: u32, day: u32) -> f64 {
    field::ole_days(y, m, day, 0, 0, 0)
}

// the clock of the drawings here: 15 June 2026 (today in the middle of the example)
fn clock() -> f64 {
    field::ole_days(2026, 6, 15, 10, 0, 0)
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

fn recalc_all(tx: &mut Transaction, eng: &mut Engine, page: PageRef) {
    let sheets: Vec<SheetRef> = tx.doc().all_shapes(Owner::Page(page)).map(SheetRef::Shape).collect();
    let _ = eng.recalc(tx, &sheets);
}

fn set_cell(tx: &mut Transaction, s: ShapeRef, cell: &str, v: f64, unit: Option<Unit>) {
    let c = tx.intern(cell);
    let _ = tx.set_constant(SheetRef::Shape(s), &CellAddr::single(c), Value::Num(v), unit);
}

/// a timeline of master `nu` from (x0, y) to (x1, y) mm, configured
#[allow(clippy::too_many_arguments)]
fn timeline_at(tx: &mut Transaction, eng: &mut Engine, tl: &Document, page: PageRef, nu: &str, x0: f64, x1: f64, y: f64, cfg: &Config) -> Option<ShapeRef> {
    let s = put(tx, tl, page, nu, ((x0 + x1) * 0.5, y), (0.0, 0.0), None, &none)?;
    for (c, v) in [("BeginX", x0), ("BeginY", y), ("EndX", x1), ("EndY", y)] {
        set_cell(tx, s, c, v * MM, Some(Unit::Millimeters));
    }
    { let sh = tree(tx.doc(), s); let _ = eng.recalc(tx, &sh); }
    timeline::configure(tx, eng, s, cfg).ok()?;
    Some(s)
}

fn cfg(begin: f64, end: f64, scale: Scale) -> Config {
    Config {
        begin,
        end,
        scale,
        be_mask: String::from("{{d.M.yyyy}}"),
        tick_mask: String::from(scale.default_mask(0)),
        show_be: true,
        show_ticks: true,
        show_tick_dates: true,
        week_start: 1,
    }
}

/// a marker of master `nu` dropped onto `on` at `date` (an interval: begin .. end)
#[allow(clippy::too_many_arguments)]
fn marker(tx: &mut Transaction, eng: &mut Engine, tl: &Document, page: PageRef, nu: &str, on: ShapeRef, begin: f64, end: f64, text: Option<&str>) -> Option<ShapeRef> {
    let p = timeline::point_at(tx.doc(), on, (begin + end) * 0.5)?;
    let m = put(tx, tl, page, nu, (p[0] / MM, p[1] / MM), (0.0, 0.0), None, &none)?;
    { let sh = tree(tx.doc(), m); let _ = eng.recalc(tx, &sh); }
    timeline::attach(tx, eng, m, on, p).ok()?;
    if timeline::kind(tx.doc(), m).is_some_and(|k| k == Kind::Milestone || k == Kind::Interval) {
        timeline::set_dates(tx, eng, m, begin, end).ok()?;
    }
    if let Some(t) = text {
        timeline::set_description(tx, eng, m, t).ok()?;
    }
    Some(m)
}

// the probe sheet's page (mm)
const PW: f64 = 420.0;
const PH: f64 = 297.0;

fn probe_doc() -> Option<(Document, PageRef)> {
    let tl = match crate::stencil_orgchart::built("timeline") {
        Ok(d) => d,
        Err(e) => {
            out(&format!("error: {e}\n"));
            return None;
        }
    };
    let st = crate::stencil_business::built("standard").ok()?;
    let (mut doc, page) = sheet_doc(PW, PH)?;
    doc.fields.now = clock();
    german(&mut doc);
    let mut tx = doc.transaction("probe");
    let mut eng = crate::stencil_software::metrics_engine();
    let eng = &mut eng;
    let title = |tx: &mut Transaction, x: f64, y: f64, t: &str| {
        put(tx, &st, page, "Text box", (x + 150.0, y), (300.0, 6.0), Some(t), &none);
    };
    title(&mut tx, 10.0, PH - 8.0, "JD33 Probeblatt: Zeitachsen im NetLab-Stil (Design NetLab) – drei Achsen, acht Meilensteinformen, Intervalle, Heute, vergangene Zeit, Beispiel mit erweiterter Achse");

    // ---- the three timelines
    let y = PH - 22.0;
    title(&mut tx, 10.0, y, "Blockzeitachse (Monate, Pfeil am Ende), Linienzeitachse (Wochen), Röhrenzeitachse (Quartale)");
    let a = timeline_at(&mut tx, eng, &tl, page, "Block timeline", 15.0, 140.0, y - 18.0, &cfg(d(2026, 1, 1), d(2026, 7, 1), Scale::Months))?;
    let _ = tx.set_user(SheetRef::Shape(a), "visArrowhead", Value::Num(1.0), None);
    { let sh = tree(tx.doc(), a); let _ = eng.recalc(&mut tx, &sh); }
    timeline_at(&mut tx, eng, &tl, page, "Line timeline", 155.0, 280.0, y - 18.0, &cfg(d(2026, 3, 2), d(2026, 4, 27), Scale::Weeks))?;
    timeline_at(&mut tx, eng, &tl, page, "Cylindrical timeline", 295.0, 410.0, y - 18.0, &cfg(d(2026, 1, 1), d(2027, 1, 1), Scale::Quarters))?;

    // ---- the eight milestone forms on one timeline
    let y = PH - 62.0;
    title(&mut tx, 10.0, y, "Meilensteine: Raute, Linie, Nadel, Dreieck, Doppeldreieck, Kreuz, Quadrat, Kreis (Datum fett, Beschreibung darunter)");
    let b = timeline_at(&mut tx, eng, &tl, page, "Block timeline", 15.0, 405.0, y - 32.0, &cfg(d(2026, 1, 1), d(2026, 9, 1), Scale::Months))?;
    let ms = ["Diamond milestone", "Line milestone", "Pin milestone", "Triangle milestone", "Double triangle milestone", "Cross milestone", "Square milestone", "Circle milestone"];
    let names = ["Raute", "Linie", "Nadel", "Dreieck", "Doppeldreieck", "Kreuz", "Quadrat", "Kreis"];
    for (i, (nu, n)) in ms.iter().zip(names).enumerate() {
        let date = d(2026, 1, 20) + i as f64 * 27.0;
        marker(&mut tx, eng, &tl, page, nu, b, date, date, Some(n))?;
    }

    // ---- intervals, today, elapsed time
    let y = PH - 112.0;
    title(&mut tx, 10.0, y, "Intervalle: Block, eckige und geschweifte Klammer; Heute-Markierung (15.6.2026) und vergangene Zeit; Linienzeitachse mit Meilenstein");
    let c = timeline_at(&mut tx, eng, &tl, page, "Block timeline", 15.0, 260.0, y - 30.0, &cfg(d(2026, 1, 1), d(2026, 12, 31), Scale::Months))?;
    marker(&mut tx, eng, &tl, page, "Block interval", c, d(2026, 1, 15), d(2026, 3, 15), Some("Konzept"))?;
    marker(&mut tx, eng, &tl, page, "Square bracket interval", c, d(2026, 4, 1), d(2026, 5, 31), Some("Umsetzung"))?;
    marker(&mut tx, eng, &tl, page, "Curly bracket interval", c, d(2026, 8, 15), d(2026, 11, 30), Some("Test und Einführung"))?;
    marker(&mut tx, eng, &tl, page, "Elapsed time", c, 0.0, 0.0, None)?;
    marker(&mut tx, eng, &tl, page, "Today marker", c, clock(), clock(), None)?;
    let e = timeline_at(&mut tx, eng, &tl, page, "Line timeline", 275.0, 405.0, y - 30.0, &cfg(d(2026, 6, 1), d(2026, 7, 1), Scale::Weeks))?;
    marker(&mut tx, eng, &tl, page, "Diamond milestone", e, d(2026, 6, 12), d(2026, 6, 12), Some("Abnahme"))?;
    marker(&mut tx, eng, &tl, page, "Block interval", e, d(2026, 6, 15), d(2026, 6, 26), Some("Schulung"))?;

    // ---- the example: a project timeline and an expanded part
    let y = PH - 170.0;
    title(&mut tx, 10.0, y, "Beispiel: Projekt „Neue Website“ 2026; darunter der Abschnitt März bis Juli erweitert (Wochen), mit synchronisiertem Meilenstein und Intervall");
    let p = timeline_at(&mut tx, eng, &tl, page, "Block timeline", 15.0, 405.0, y - 30.0, &cfg(d(2026, 1, 1), d(2027, 1, 1), Scale::Months))?;
    let k = marker(&mut tx, eng, &tl, page, "Diamond milestone", p, d(2026, 1, 12), d(2026, 1, 12), Some("Kick-off"))?;
    let _ = k;
    marker(&mut tx, eng, &tl, page, "Block interval", p, d(2026, 1, 15), d(2026, 2, 27), Some("Konzept"))?;
    let impl_ = marker(&mut tx, eng, &tl, page, "Block interval", p, d(2026, 3, 2), d(2026, 7, 31), Some("Umsetzung"))?;
    let launch = marker(&mut tx, eng, &tl, page, "Circle milestone", p, d(2026, 5, 4), d(2026, 5, 4), Some("Entwurf fertig"))?;
    marker(&mut tx, eng, &tl, page, "Curly bracket interval", p, d(2026, 8, 3), d(2026, 9, 30), Some("Test"))?;
    marker(&mut tx, eng, &tl, page, "Triangle milestone", p, d(2026, 10, 1), d(2026, 10, 1), Some("Start"))?;
    marker(&mut tx, eng, &tl, page, "Today marker", p, clock(), clock(), None)?;
    let x = timeline_at(&mut tx, eng, &tl, page, "Expanded timeline", 80.0, 360.0, y - 78.0, &cfg(d(2026, 3, 1), d(2026, 8, 1), Scale::Weeks))?;
    timeline::expand(&mut tx, eng, p, x, d(2026, 3, 1), d(2026, 8, 1)).ok()?;
    let si = marker(&mut tx, eng, &tl, page, "Synchronized interval", x, d(2026, 3, 2), d(2026, 7, 31), None)?;
    timeline::synchronize(&mut tx, eng, si, impl_).ok()?;
    timeline::set_description(&mut tx, eng, si, "Umsetzung").ok()?;
    let sm = marker(&mut tx, eng, &tl, page, "Synchronized milestone", x, d(2026, 5, 4), d(2026, 5, 4), None)?;
    timeline::synchronize(&mut tx, eng, sm, launch).ok()?;
    timeline::set_description(&mut tx, eng, sm, "Entwurf fertig").ok()?;
    marker(&mut tx, eng, &tl, page, "Square bracket interval", x, d(2026, 3, 16), d(2026, 4, 10), Some("Seitenbau"))?;
    marker(&mut tx, eng, &tl, page, "Pin milestone", x, d(2026, 6, 22), d(2026, 6, 22), Some("Inhalte da"))?;
    recalc_all(&mut tx, eng, page);
    let _ = tx.commit();
    Some((doc, page))
}

// the drawings here show German month names (the app sets them from its language)
fn german(doc: &mut Document) {
    doc.fields.months = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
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

/// diagramiotest --write-jd33-probe DIR
pub fn previews(dir: &str) -> i32 {
    let Some((mut doc, page)) = probe_doc() else { return 1 };
    let mut ok = crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd33.vsdx"));
    ok &= render_page(&mut doc, page, &format!("{dir}/probeblatt-jd33.png"), 150.0);
    for (id, file) in [(catalog::CONTOUR, "probeblatt-jd33-kontur.png"), (catalog::CONTRAST, "probeblatt-jd33-kontrast.png")] {
        if let Some(mut other) = in_design(&doc, id) {
            ok &= render_page(&mut other, page, &format!("{dir}/{file}"), 110.0);
        }
    }
    ok &= crate::stencil_overview::write(dir, "timeline");
    if ok { 0 } else { 1 }
}

// ---------------------------------------------------------------- the checks

pub fn run(h: &mut H) {
    let mut metric: Option<Document> = None;
    for m in [Measure::Metric, Measure::Us] {
        let tag = format!("stencils/timeline/{}", if m == Measure::Us { "us" } else { "metric" });
        let bytes = match stencil::build_vssx(&files_of("stencils", "timeline"), m) {
            Ok((_, b)) => b,
            Err(e) => {
                h.check(&tag, false, format!("{e}"));
                continue;
            }
        };
        let Some(mut doc) = crate::stencils::read_back(h, &format!("{tag}/roundtrip"), &bytes) else { continue };
        let names: Vec<String> = doc.masters().map(|mr| MasterTexts::of(&doc, mr).name_u).collect();
        let five = doc.masters().all(|mr| {
            let t = MasterTexts::of(&doc, mr);
            t.names.iter().chain(t.prompts.iter()).all(|x| !x.is_empty())
        });
        let st = instance::StencilTexts::of(&doc);
        let hidden = doc.master_by_name_u(timeline::TICK_MASTER).and_then(|t| doc.master(t)).is_some_and(|ms| {
            ms.header.attrs.iter().any(|(k, v)| doc.str(*k) == "Hidden" && doc.str(*v) == "1")
        });
        h.check(
            &format!("{tag}/masters"),
            names == MASTERS && five && st.category == "schedule" && hidden,
            format!("{} masters {names:?}, five languages {five}, category {}, the tick master hidden {hidden}", names.len(), st.category),
        );
        doc.fields.now = stencil::BUILD_CLOCK;
        let (cells, written, bad) = crate::stencil_shapes::engine_state(&doc);
        h.check(&format!("{tag}/engine"), bad.is_empty() && written == 0, format!("{cells} formula cells, {written} changed, kept {bad:?}"));
        if m == Measure::Metric {
            metric = Some(doc);
        }
    }
    let Some(tl) = metric else { return };
    if h.on("stencils/timeline/attach") {
        attach_checks(h, &tl);
    }
    if h.on("stencils/timeline/ticks") {
        tick_checks(h, &tl);
    }
    if h.on("stencils/timeline/roundtrip") {
        roundtrip(h);
    }
}

/// the masters of the stencil in its order (NameU)
const MASTERS: [&str; 20] = [
    "Block timeline",
    "Line timeline",
    "Cylindrical timeline",
    "Diamond milestone",
    "Line milestone",
    "Pin milestone",
    "Triangle milestone",
    "Double triangle milestone",
    "Cross milestone",
    "Square milestone",
    "Circle milestone",
    "Block interval",
    "Square bracket interval",
    "Curly bracket interval",
    "Today marker",
    "Elapsed time",
    "Expanded timeline",
    "Synchronized milestone",
    "Synchronized interval",
    "Timeline tick",
];

// a drawing with a block timeline 1 Jan .. 1 Jul 2026 from x 20 to 200 mm at y 100 mm
fn base(tl: &Document) -> Option<(Document, PageRef, ShapeRef)> {
    let (mut doc, page) = sheet_doc(297.0, 210.0)?;
    doc.fields.now = clock();
    german(&mut doc);
    let mut tx = doc.transaction("base");
    let mut eng = crate::stencil_software::metrics_engine();
    let s = timeline_at(&mut tx, &mut eng, tl, page, "Block timeline", 20.0, 200.0, 100.0, &cfg(d(2026, 1, 1), d(2026, 7, 1), Scale::Months))?;
    let _ = tx.commit();
    Some((doc, page, s))
}

fn near(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

fn pin(doc: &Document, s: ShapeRef) -> [f64; 2] {
    let f = ops::frame(doc, s);
    let v = |n: &str| crate::stencils::cell(doc, SheetRef::Shape(s), None, None, n).and_then(|c| c.value.num()).unwrap_or(f64::NAN);
    f.at([v("LocPinX"), v("LocPinY")])
}

fn attach_checks(h: &mut H, tl: &Document) {
    let name = "stencils/timeline/attach";
    let Some((mut doc, page, t)) = base(tl) else {
        h.check(name, false, String::from("no base drawing"));
        return;
    };
    let mut eng = crate::stencil_software::metrics_engine();
    let mut tx = doc.transaction("attach");
    // a milestone dropped at 40 % of the axis
    let at = [(20.0 + 180.0 * 0.4) * MM, 100.0 * MM];
    let m = put(&mut tx, tl, page, "Diamond milestone", (at[0] / MM, at[1] / MM + 2.0), (0.0, 0.0), None, &none);
    let Some(m) = m else {
        h.check(name, false, String::from("no milestone"));
        return;
    };
    { let sh = tree(tx.doc(), m); let _ = eng.recalc(&mut tx, &sh); }
    let r = timeline::attach(&mut tx, &mut eng, m, t, at);
    h.check(name, r.is_ok(), format!("attach: {r:?}"));
    let doc_ = tx.doc();
    h.check(name, timeline::timeline_of(doc_, m) == Some(t), String::from("the milestone is set onto the timeline"));
    let (b, e) = timeline::span(doc_, t).unwrap_or((0.0, 0.0));
    let date = timeline::dates(doc_, m).map_or(0.0, |x| x.0);
    let want = diagram_core::formula::math::round(b + (e - b) * 0.4);
    h.check(name, near(date, want, 0.01), format!("its date from the place: {date} want {want}"));
    let p = pin(doc_, m);
    h.check(name, near(p[0], at[0], 0.6 * MM) && near(p[1], at[1], 0.01), format!("on the axis at the date: {p:?} want {at:?}"));
    // a new date: the place follows
    let _ = timeline::set_dates(&mut tx, &mut eng, m, d(2026, 4, 1), d(2026, 4, 1));
    let p = pin(tx.doc(), m);
    let want = timeline::point_at(tx.doc(), t, d(2026, 4, 1)).unwrap_or([0.0; 2]);
    h.check(name, near(p[0], want[0], 0.01), format!("a new date moves it: {p:?} want {want:?}"));
    // the timeline's end a month later: the milestone moves left (formulas only)
    let mut c = timeline::config(tx.doc(), t).unwrap_or_else(|| cfg(0.0, 1.0, Scale::Months));
    c.end = d(2026, 8, 1);
    let _ = timeline::configure(&mut tx, &mut eng, t, &c);
    let p2 = pin(tx.doc(), m);
    h.check(name, p2[0] < p[0] - 1.0 * MM, format!("a later end moves it left: {} -> {}", p[0], p2[0]));
    // the timeline moved 30 mm up: the milestone goes with it
    let sheets: Vec<SheetRef> = tree(tx.doc(), t);
    for cell in ["BeginY", "EndY"] {
        let v = crate::stencils::cell(tx.doc(), SheetRef::Shape(t), None, None, cell).and_then(|c| c.value.num()).unwrap_or(0.0);
        set_cell(&mut tx, t, cell, v + 30.0 * MM, Some(Unit::Millimeters));
    }
    let _ = eng.recalc(&mut tx, &sheets);
    let all: Vec<SheetRef> = tx.doc().all_shapes(Owner::Page(page)).map(SheetRef::Shape).collect();
    let _ = eng.recalc(&mut tx, &all);
    let p3 = pin(tx.doc(), m);
    h.check(name, near(p3[1], p2[1] + 30.0 * MM, 0.01), format!("a moved timeline takes it along: {} -> {}", p2[1], p3[1]));
    // an interval dropped 40 mm wide around 70 %
    let at = timeline::point_at(tx.doc(), t, d(2026, 6, 1)).unwrap_or([0.0; 2]);
    if let Some(iv) = put(&mut tx, tl, page, "Block interval", (at[0] / MM, at[1] / MM), (0.0, 0.0), None, &none) {
        { let sh = tree(tx.doc(), iv); let _ = eng.recalc(&mut tx, &sh); }
        let r = timeline::attach(&mut tx, &mut eng, iv, t, at);
        let (b0, e0) = timeline::dates(tx.doc(), iv).unwrap_or((0.0, 0.0));
        h.check(name, r.is_ok() && e0 > b0 && e0 - b0 > 20.0, format!("an interval from its ends: {b0} .. {e0}"));
        let w = ops::frame(tx.doc(), iv).w;
        let tw = ops::frame(tx.doc(), t).w;
        let (tb, te) = timeline::span(tx.doc(), t).unwrap_or((0.0, 1.0));
        h.check(name, near(w, tw * (e0 - b0) / (te - tb), 0.01), format!("its width is its share: {w}"));
    } else {
        h.check(name, false, String::from("no interval"));
    }
    // moved by hand to 10 % of the axis: the date of the new place
    let to = timeline::point_at(tx.doc(), t, d(2026, 1, 25)).unwrap_or([0.0; 2]);
    set_cell(&mut tx, m, "PinX", to[0], Some(Unit::Millimeters));
    set_cell(&mut tx, m, "PinY", to[1] + 1.0 * MM, Some(Unit::Millimeters));
    let r = timeline::moved(&mut tx, &mut eng, m);
    let date = timeline::dates(tx.doc(), m).map_or(0.0, |x| x.0);
    h.check(name, r.ok().flatten() == Some(t) && near(date, d(2026, 1, 25), 1.0), format!("moved: the date of the new place, {date}"));
    // moved far away: loose
    set_cell(&mut tx, m, "PinY", to[1] + 80.0 * MM, Some(Unit::Millimeters));
    let r = timeline::moved(&mut tx, &mut eng, m);
    h.check(name, r.ok().flatten().is_none() && timeline::timeline_of(tx.doc(), m).is_none(), String::from("moved away: loose"));
    let _ = tx.commit();
}

fn tick_checks(h: &mut H, tl: &Document) {
    let name = "stencils/timeline/ticks";
    let Some((mut doc, page, t)) = base(tl) else {
        h.check(name, false, String::from("no base drawing"));
        return;
    };
    let ticks = timeline::tick_shapes(&doc, t);
    h.check(name, ticks.len() == 5, format!("1.1. .. 1.7. in months: 5 ticks, got {}", ticks.len()));
    let shown: Vec<String> = ticks.iter().map(|&s| field::plain(&doc, s)).collect();
    h.check(name, shown.first().is_some_and(|s| s.contains("Feb") && s.contains("2026")), format!("the first shows Feb 2026: {shown:?}"));
    // the tick of 1 April lies at its date
    let x = ticks.get(2).map(|&s| pin(&doc, s)[0]).unwrap_or(0.0);
    let want = timeline::point_at(&doc, t, d(2026, 4, 1)).map_or(0.0, |p| p[0]);
    h.check(name, near(x, want, 0.01), format!("the April tick at its date: {x} want {want}"));
    // in weeks
    let mut eng = crate::stencil_software::metrics_engine();
    let mut tx = doc.transaction("weeks");
    let mut c = timeline::config(tx.doc(), t).unwrap_or_else(|| cfg(0.0, 1.0, Scale::Weeks));
    c.end = d(2026, 2, 1);
    c.scale = Scale::Weeks;
    let _ = timeline::configure(&mut tx, &mut eng, t, &c);
    let n = timeline::tick_shapes(tx.doc(), t).len();
    h.check(name, n == 4, format!("January in weeks from Monday: 4 ticks, got {n}"));
    // the dates changed by the shape data only (Visio's way): the ticks follow by formula and those
    // outside hide
    let _ = tx.set_user(SheetRef::Shape(t), "visEndDate", Value::Num(d(2026, 1, 15)), Some(Unit::Date));
    let all: Vec<SheetRef> = tx.doc().all_shapes(Owner::Page(page)).map(SheetRef::Shape).collect();
    let _ = eng.recalc(&mut tx, &all);
    let hidden = timeline::tick_shapes(tx.doc(), t)
        .into_iter()
        .filter(|&s| user_num(tx.doc(), s, "JFD_Inside") == Some(0.0))
        .count();
    h.check(name, hidden == 2, format!("an earlier end hides the two ticks after it: {hidden}"));
    let _ = tx.commit();
}

fn roundtrip(h: &mut H) {
    let name = "stencils/timeline/roundtrip";
    let Some((doc, page)) = probe_doc() else {
        h.check(name, false, String::from("no probe drawing"));
        return;
    };
    let count = |d: &Document, p: PageRef| -> (usize, usize, usize) {
        let all: Vec<ShapeRef> = d.top_shapes(Owner::Page(p)).collect();
        let tls = all.iter().filter(|&&s| timeline::is_timeline(d, s)).count();
        let ms = all.iter().filter(|&&s| timeline::timeline_of(d, s).is_some()).count();
        let ticks: usize = all.iter().filter(|&&s| timeline::is_timeline(d, s)).map(|&s| timeline::tick_shapes(d, s).len()).sum();
        (tls, ms, ticks)
    };
    let before = count(&doc, page);
    h.check(name, before.0 == 8 && before.1 >= 25, format!("timelines, markers: {before:?}"));
    match vsdx::write(&doc, &vsdx::WriteOptions::DEFAULT).ok().and_then(|b| vsdx::read(&b, &Limits::VSDX).ok()) {
        Some(back) => {
            let back = back.doc;
            let p = back.pages().next();
            let after = p.map(|p| count(&back, p)).unwrap_or_default();
            h.check(name, after == before, format!("read back: {after:?} want {before:?}"));
        }
        None => h.check(name, false, String::from("write/read failed")),
    }
}

/// diagramiotest --write-jd33-gegenprobe DIR: the files of the Visio counter-check of JD33 -- the
/// stencil in both measures (jfd_timeline_m.vssx, jfd_timeline_u.vssx), the probe sheet
/// (probeblatt-jd33.vsdx: every visible master, set onto timelines) and the same in the design
/// Kontrast (probeblatt-jd33-kontrast.vsdx)
pub fn gegenprobe(dir: &str) -> i32 {
    let mut ok = true;
    for m in [Measure::Metric, Measure::Us] {
        match stencil::build_vssx(&files_of("stencils", "timeline"), m) {
            Ok((_, bytes)) => {
                let path = format!("{dir}/{}", stencil::file_name("timeline", m));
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
    let Some((doc, _)) = probe_doc() else { return 1 };
    ok &= crate::stencil_business::save(&doc, &format!("{dir}/probeblatt-jd33.vsdx"));
    if let Some(k) = in_design(&doc, catalog::CONTRAST) {
        ok &= crate::stencil_business::save(&k, &format!("{dir}/probeblatt-jd33-kontrast.vsdx"));
    }
    if ok { 0 } else { 1 }
}
