// schedule_ui -- (JD40) Gantt charts, calendars and PERT networks in the app (SH-263, SH-264, SH-265;
// RK-07, RK-12, AS-07 and AS-08 in part; VL-81, VL-82): the registers Gantt-Diagramm and Kalender,
// their dialogs, what dropped and moved shapes do, the network recomputed after edits -- on
// diagram_core::gantt, calendar, pert and diagram_io::ics
//
//   SchedState               the dialogs' fields
//   has_gantt / has_calendar  the page shown has a chart / a calendar sheet, or the drawing's
//                            template brought the register (User.JFD_Registers "gantt", "calendar")
//   owns / available / run   the commands GANTT_* and CAL_* (commands.rs)
//   dropped / dropped_many   the last hook of a drop: a Gantt chart gets a scale and five tasks
//                            (its options open next pass), a task, milestone, bar, today line or
//                            column dropped onto a chart becomes one of its rows (or shows it); a
//                            calendar sheet gets this month (this week, this day, this year: its
//                            twelve months), the first day of the week and the holidays of the
//                            app's region, then its dialog opens; an appointment, event or symbol
//                            dropped onto a sheet sits on the day there
//   moved                    calendar entries released: onto the day under them, or loose
//   after_edit               (edit_doc.rs, every finished edit) a chart whose rows or links
//                            changed is numbered and linked anew; a PERT network whose nodes or
//                            connectors changed gets its formulas anew
//   data_changed             (pane_data.rs) a calendar sheet's month: its entries arranged anew
//   menu_states / dialogs    the shape menu's entries, the dialogs every pass
//
// Dates are typed as "3.12.2026" (in English "12/3/2026"), ISO "2026-12-03" also works
// (timeline::parse_date).  Import and export of tasks: CSV (or .xlsx to read) with the columns
// No., task, start, finish, duration, complete, resources, level, predecessors (numbers, ";").

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::calendar::{self, Entry, Sheet};
use diagram_core::formula::Engine;
use diagram_core::gantt::{self, Config, TaskEdit, TaskKind, TaskSpec, Week};
use diagram_core::pert;
use diagram_core::timeline::{self, Scale};
use diagram_core::{instance, CellAddr, Document, EditError, MasterRef, Owner, ShapeRef, SheetRef, Transaction, Unit, Value};
use ui::i18n::{self, t, tf};
use ui::*;

use crate::commands::*;
use crate::edit_canvas::{self, key_of};
use crate::stencils::{Origin, Stencils, BUILTIN};
use crate::{edit_doc, Diagrammer};

const ID_GOPT: u32 = 0x7EF4_0000;
const ID_GTASK: u32 = 0x7EF5_0000;
const ID_CAL: u32 = 0x7EF6_0000;
const ID_ENTRY: u32 = 0x7EF7_0000;
const ID_FILE: u32 = 0x7EF8_0000;
const ID_COLS: u32 = 0x7EF9_0000;
const ID_WORK: u32 = 0x7EFA_0000;

const MM: f64 = 1.0 / 25.4;

// i18n
const UNITS: [&str; 5] = ["Tage", "Wochen", "Monate", "Quartale", "Jahre"];
// i18n
const WEEKS: [&str; 4] = ["Montag bis Freitag", "Montag bis Samstag", "Sonntag bis Donnerstag", "Alle sieben Tage"];
// i18n
const WEEKDAYS: [&str; 7] = ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"];
// i18n
const REGIONS: [&str; 9] = ["Deutschland", "Österreich", "Schweiz", "USA", "Vereinigtes Königreich", "Frankreich", "Italien", "Spanien", "Keine Feiertage"];
const REGION_TAGS: [&str; 9] = ["de-DE", "de-AT", "de-CH", "en-US", "en-GB", "fr-FR", "it-IT", "es-ES", "xx"];
// i18n
const MONTHS: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];

fn week_of(i: i32) -> Week {
    match i {
        1 => Week { first: 1, days: 6 },
        2 => Week { first: 7, days: 5 },
        3 => Week { first: 1, days: 7 },
        _ => Week::MON_FRI,
    }
}

fn week_index(w: Week) -> i32 {
    match (w.first, w.days) {
        (1, 6) => 1,
        (7, 5) => 2,
        (_, 7) => 3,
        _ => 0,
    }
}

fn unit_of(i: i32) -> Scale {
    Scale::of_code(f64::from(i.clamp(0, 4) + 3))
}

fn unit_index(s: Scale) -> i32 {
    (s.code() as i32 - 3).clamp(0, 4)
}

#[derive(Copy, Clone, PartialEq, Eq, Default)]
enum FileKind {
    #[default]
    GanttImport,
    GanttExport,
    IcsImport,
}

/// the dialogs' state
#[derive(Default)]
pub(crate) struct SchedState {
    // Gantt-Optionen
    gopt: Shared<i32>,
    gopt_chart: Option<ShapeRef>,
    g_start: String,
    g_end: String,
    g_major: i32,
    g_minor: i32,
    g_week: i32,
    g_progress: i32,
    g_resources: i32,
    g_err: String,
    // Vorgang bearbeiten
    gtask: Shared<i32>,
    gtask_row: Option<ShapeRef>,
    t_kind: i32,
    t_name: String,
    t_start: String,
    t_finish: String,
    t_dur: String,
    t_complete: String,
    t_res: String,
    t_err: String,
    // Kalender konfigurieren
    cal: Shared<i32>,
    cal_sheet: Option<ShapeRef>,
    c_kind: i32,
    c_month: i32,
    c_year: String,
    c_date: String,
    c_weeks: String,
    c_first: i32,
    c_region: i32,
    c_err: String,
    // Termin bearbeiten
    entry: Shared<i32>,
    entry_e: Option<ShapeRef>,
    e_subject: String,
    e_start: String,
    e_end: String,
    e_loc: String,
    e_err: String,
    // the file dialogs of import and export
    file: Shared<i32>,
    file_kind: FileKind,
    file_path: String,
    file_target: Option<ShapeRef>,
    /// a chart or sheet dropped this pass: its dialog opens next
    after_drop: Option<ShapeRef>,
    // (JD51) Spalte einfügen / ausblenden: the chart, true to show, the columns offered, the one chosen
    cols: Shared<i32>,
    cols_chart: Option<ShapeRef>,
    cols_show: bool,
    cols_list: Vec<usize>,
    cols_pick: i32,
    // (JD51) Arbeitszeit: the chart, the working days Monday .. Sunday
    work: Shared<i32>,
    work_chart: Option<ShapeRef>,
    work_days: [i32; 7],
    work_err: String,
    /// a shape to select next pass, its dialog to open
    select: Option<(ShapeRef, bool)>,
}

// ---------------------------------------------------------------- targets

fn page_doc(app: &Diagrammer) -> Option<(&Document, Owner)> {
    let page = app.model.page?;
    Some((&app.opened.as_ref()?.doc, Owner::Page(page)))
}

/// whether the register Gantt-Diagramm shows
pub(crate) fn has_gantt(app: &Diagrammer) -> bool {
    page_doc(app).is_some_and(|(doc, owner)| doc.top_shapes(owner).any(|s| gantt::is_chart(doc, s))) || crate::templates::has_register(app, "gantt")
}

/// whether the register Kalender shows
pub(crate) fn has_calendar(app: &Diagrammer) -> bool {
    page_doc(app).is_some_and(|(doc, owner)| doc.top_shapes(owner).any(|s| calendar::sheet_kind(doc, s).is_some())) || crate::templates::has_register(app, "calendar")
}

/// whether `id` is one of the registers' commands
pub(crate) fn owns(id: u32) -> bool {
    (GANTT_OPTIONS..=GANTT_WORKTIME).contains(&id)
}

// the chart a command acts on: the selected chart, the chart of a selected row or link, else the
// page's first
fn chart(app: &Diagrammer) -> Option<ShapeRef> {
    let (doc, owner) = page_doc(app)?;
    let sel = edit_canvas::selected(app);
    sel.iter().find_map(|&s| gantt::chart_of(doc, s)).or_else(|| doc.top_shapes(owner).find(|&s| gantt::is_chart(doc, s)))
}

// the selected task rows, in the order they were selected
fn rows(app: &Diagrammer) -> Vec<ShapeRef> {
    let Some((doc, _)) = page_doc(app) else { return Vec::new() };
    edit_canvas::selected(app).into_iter().filter(|&s| gantt::is_task(doc, s) && gantt::chart_of(doc, s).is_some()).collect()
}

// the sheet a calendar command acts on: the selected sheet, the sheet of a selected entry, else the
// page's first
fn sheet(app: &Diagrammer) -> Option<ShapeRef> {
    let (doc, owner) = page_doc(app)?;
    let sel = edit_canvas::selected(app);
    sel.iter()
        .copied()
        .find(|&s| calendar::sheet_kind(doc, s).is_some())
        .or_else(|| sel.iter().find_map(|&s| calendar::sheet_of(doc, s)))
        .or_else(|| doc.top_shapes(owner).find(|&s| calendar::sheet_kind(doc, s).is_some()))
}

fn entry(app: &Diagrammer) -> Option<ShapeRef> {
    let (doc, _) = page_doc(app)?;
    edit_canvas::selected(app).into_iter().find(|&s| matches!(calendar::entry_kind(doc, s), Some(Entry::Appointment | Entry::Event)))
}

/// when a command can run
pub(crate) fn available(app: &Diagrammer, id: u32) -> bool {
    if !owns(id) {
        return true;
    }
    let Some((doc, _)) = page_doc(app) else { return false };
    match id {
        GANTT_OPTIONS | GANTT_TASK_NEW | GANTT_MILESTONE_NEW | GANTT_IMPORT | GANTT_EXPORT => chart(app).is_some(),
        // (JD51) the columns, the scale, the working time
        GANTT_COL_INSERT => chart(app).and_then(|c| gantt::config(doc, c)).is_some_and(|cfg| cfg.widths.iter().any(|&w| w <= 0.0)),
        GANTT_COL_HIDE => chart(app).and_then(|c| gantt::config(doc, c)).is_some_and(|cfg| cfg.widths.iter().enumerate().any(|(i, &w)| i != 1 && w > 0.0)),
        GANTT_PREV | GANTT_NEXT | GANTT_GO_START | GANTT_GO_FINISH | GANTT_WORKTIME => chart(app).is_some(),
        GANTT_SCROLL_TASK => rows(app).len() == 1,
        GANTT_TASK_DELETE | GANTT_INDENT | GANTT_OUTDENT => !rows(app).is_empty(),
        GANTT_TASK_EDIT => rows(app).len() == 1,
        GANTT_LINK => rows(app).len() >= 2,
        GANTT_UNLINK => {
            let r = rows(app);
            let sel = edit_canvas::selected(app);
            sel.iter().any(|&s| gantt::is_link(doc, s))
                || r.first().and_then(|&a| gantt::chart_of(doc, a)).is_some_and(|c| gantt::links(doc, c).iter().any(|l| r.contains(&l.from) && r.contains(&l.to)))
        }
        CAL_CONFIGURE => sheet(app).is_some(),
        CAL_APPOINTMENT_NEW | CAL_IMPORT => sheet(app).is_some_and(|s| calendar::sheet_kind(doc, s) != Some(Sheet::Year)),
        CAL_ENTRY_EDIT => entry(app).is_some(),
        _ => false,
    }
}

/// every pass after commands::states: the shape menu's entries only for rows and entries
pub(crate) fn menu_states(app: &Diagrammer, ui: &mut Ui) {
    if rows(app).len() != 1 {
        ui.cmd_state(GANTT_TASK_EDIT, CF_DISABLED | CF_HIDDEN);
    }
    if entry(app).is_none() {
        ui.cmd_state(CAL_ENTRY_EDIT, CF_DISABLED | CF_HIDDEN);
    }
}

// ---------------------------------------------------------------- dates as text

fn english() -> bool {
    crate::stencils::lang() == 1
}

fn date_text(doc: &Document, x: f64, with_time: bool) -> String {
    let p = match (english(), with_time) {
        (true, true) => "{{M/d/yyyy HH:mm}}",
        (true, false) => "{{M/d/yyyy}}",
        (false, true) => "{{d.M.yyyy HH:mm}}",
        (false, false) => "{{d.M.yyyy}}",
    };
    timeline::format_date(doc, x, p)
}

fn date_hint() -> &'static str {
    if english() { "12/3/2026" } else { "3.12.2026" }
}

fn number(s: &str) -> Option<f64> {
    s.trim().replace(',', ".").trim_end_matches('%').trim().parse::<f64>().ok().filter(|x| x.is_finite())
}

// the master `nu`: from a built-in stencil of the app, else the drawing's own
fn master_of(tx: &mut Transaction, st: &Stencils, file: &str, nu: &str) -> Result<MasterRef, EditError> {
    if let Some(m) = tx.doc().master_by_name_u(nu) {
        return Ok(m);
    }
    let src = st.loaded.iter().find(|l| matches!(l.origin, Origin::Builtin(k) if BUILTIN.get(k).is_some_and(|b| b.file == file))).map(|l| &l.doc);
    match src.and_then(|d| d.master_by_name_u(nu).map(|m| (d, m))) {
        Some((d, m)) => instance::import_master(tx, d, m),
        None => Err(EditError::Invalid),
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

fn region_tag() -> String {
    String::from(i18n::locale().tag())
}

fn region_now() -> calendar::Region {
    calendar::region(&region_tag(), Some(calendar::visio_weekday(i18n::locale().first_weekday())))
}

// ---------------------------------------------------------------- commands

/// run a command of the registers
pub(crate) fn run(app: &mut Diagrammer, ui: &mut Ui, id: u32) {
    match id {
        GANTT_OPTIONS => {
            if let Some(c) = chart(app) {
                open_options(app, c);
            }
        }
        GANTT_TASK_NEW | GANTT_MILESTONE_NEW => new_task(app, ui, id == GANTT_MILESTONE_NEW),
        GANTT_TASK_DELETE => {
            let rs = rows(app);
            let Some(c) = rs.first().and_then(|&r| page_doc(app).and_then(|(doc, _)| gantt::chart_of(doc, r))) else { return };
            if let Some(o) = app.opened.as_mut() {
                let _ = edit_doc::edit(o, t("Vorgang löschen"), true, |tx, eng| gantt::delete_tasks(tx, eng, c, &rs));
            }
            app.se.select(&[]);
        }
        GANTT_INDENT | GANTT_OUTDENT => {
            let rs = rows(app);
            let deeper = id == GANTT_INDENT;
            if let Some(o) = app.opened.as_mut() {
                let label = if deeper { t("Einzug vergrößern") } else { t("Einzug verkleinern") };
                let _ = edit_doc::edit(o, label, true, |tx, eng| {
                    for &r in &rs {
                        let l = gantt::task(tx.doc(), r).map_or(0, |t| t.level);
                        let nl = if deeper { l + 1 } else { l.saturating_sub(1) };
                        gantt::set_level(tx, eng, r, nl)?;
                    }
                    Ok(())
                });
            }
        }
        GANTT_LINK => {
            let rs = rows(app);
            if let Some(o) = app.opened.as_mut() {
                let r = edit_doc::edit(o, t("Vorgänge verknüpfen"), true, |tx, eng| {
                    for w in rs.windows(2) {
                        gantt::link(tx, eng, w[0], w[1])?;
                    }
                    Ok(())
                });
                if r.is_err() {
                    ui.announce(t("Die Vorgänge lassen sich so nicht verknüpfen (ein Kreis oder zwei Diagramme)."), LIVE_POLITE);
                }
            }
        }
        GANTT_UNLINK => {
            let rs = rows(app);
            let sel = edit_canvas::selected(app);
            let Some((doc, _)) = page_doc(app) else { return };
            let link_shapes: Vec<ShapeRef> = sel.iter().copied().filter(|&s| gantt::is_link(doc, s)).collect();
            let c = rs.first().or(link_shapes.first()).and_then(|&s| gantt::chart_of(doc, s));
            let Some(c) = c else { return };
            if let Some(o) = app.opened.as_mut() {
                let _ = edit_doc::edit(o, t("Verknüpfung lösen"), true, |tx, eng| {
                    let mut gone = link_shapes.clone();
                    for l in gantt::links(tx.doc(), c) {
                        if rs.contains(&l.from) && rs.contains(&l.to) && !gone.contains(&l.shape) {
                            gone.push(l.shape);
                        }
                    }
                    if !gone.is_empty() {
                        tx.delete_shapes(&gone)?;
                    }
                    gantt::relink(tx, eng, c)
                });
            }
        }
        GANTT_TASK_EDIT => {
            if let Some(&r) = rows(app).first() {
                open_task(app, r);
            }
        }
        GANTT_IMPORT | GANTT_EXPORT | CAL_IMPORT => {
            let (kind, target) = match id {
                GANTT_IMPORT => (FileKind::GanttImport, chart(app)),
                GANTT_EXPORT => (FileKind::GanttExport, chart(app)),
                _ => (FileKind::IcsImport, sheet(app)),
            };
            let s = &mut app.sched;
            s.file_kind = kind;
            s.file_target = target;
            if kind == FileKind::GanttExport {
                let dir = plat::arg_value("--export-dir").map(|d| format!("{}/", d.trim_end_matches(['/', '\\']))).unwrap_or_default();
                s.file_path = format!("{dir}{}.csv", t("Vorgänge"));
            } else if let Some(d) = plat::arg_value("--data-dir") {
                s.file_path = format!("{}/", d.trim_end_matches(['/', '\\']));
            }
            s.file.set(1);
        }
        GANTT_COL_INSERT | GANTT_COL_HIDE => open_columns(app, id == GANTT_COL_INSERT),
        GANTT_WORKTIME => open_worktime(app),
        GANTT_PREV | GANTT_NEXT | GANTT_GO_START | GANTT_GO_FINISH | GANTT_SCROLL_TASK => scroll(app, id),
        CAL_CONFIGURE => {
            if let Some(s) = sheet(app) {
                open_calendar(app, s);
            }
        }
        CAL_APPOINTMENT_NEW => new_appointment(app, ui),
        CAL_ENTRY_EDIT => {
            if let Some(e) = entry(app) {
                open_entry(app, e);
            }
        }
        _ => {}
    }
    ui.repass();
}

// Vorgang einfügen / Meilenstein einfügen: below the selected row (else at the end), starting after
// it (else at the scale's start), selected, its dialog open
fn new_task(app: &mut Diagrammer, ui: &mut Ui, milestone: bool) {
    let Some(c) = chart(app) else { return };
    let after = rows(app).last().copied();
    let lang = crate::stencils::lang();
    let Some(o) = app.opened.as_mut() else { return };
    let label = if milestone { t("Meilenstein einfügen") } else { t("Vorgang einfügen") };
    let r = edit_doc::edit(o, label, true, |tx, eng| {
        let doc = tx.doc();
        let order = gantt::rows(doc, c);
        let cfg = gantt::config(doc, c).ok_or(EditError::Invalid)?;
        let (at, start, level) = match after.and_then(|a| gantt::task(doc, a)) {
            Some(t) => (t.index as usize, cfg.week.next_after(t.finish), t.level),
            None => (order.len(), cfg.week.on_or_after(cfg.start.max(doc.fields.now.floor_or(cfg.start))), 0),
        };
        let name = if milestone { String::from(t("Meilenstein")) } else { tf("Vorgang {}", &[&format!("{}", order.len() + 1)]) };
        let spec = TaskSpec { level, ..if milestone { TaskSpec::milestone(&name, start) } else { TaskSpec::task(&name, start, 5.0) } };
        gantt::insert_task(tx, eng, c, at, &spec, lang)
    });
    match r {
        Ok(s) => {
            app.se.select(&[key_of(s)]);
            open_task(app, s);
        }
        Err(e) => ui.announce(&tf("Das Shape lässt sich nicht ablegen: {}", &[&format!("{e:?}")]), LIVE_POLITE),
    }
}

trait FloorOr {
    fn floor_or(self, other: f64) -> f64;
}

impl FloorOr for f64 {
    fn floor_or(self, other: f64) -> f64 {
        if self.is_finite() { diagram_core::formula::math::floor(self) } else { other }
    }
}

// Termin einfügen: on the sheet's today (else its first day of the month or period) at 9:00, an
// hour long, selected, its dialog open
fn new_appointment(app: &mut Diagrammer, ui: &mut Ui) {
    let Some(s) = sheet(app) else { return };
    let Some(page) = app.model.page else { return };
    let lang = crate::stencils::lang();
    let st = &app.stencils;
    let Some(o) = app.opened.as_mut() else { return };
    let r = edit_doc::edit(o, t("Termin einfügen"), true, |tx, eng| {
        let doc = tx.doc();
        let today = doc.fields.now.floor_or(f64::NAN);
        let first = diagram_core::structure::user_num(doc, s, "JFD_CFirst").unwrap_or(0.0);
        let f1 = diagram_core::structure::user_num(doc, s, "JFD_CF1").unwrap_or(first);
        let day = if calendar::point_of(doc, s, today, None).is_some() { today } else { f1 };
        let at = calendar::point_of(doc, s, day, Some(9.0)).ok_or(EditError::Invalid)?;
        let m = master_of(tx, st, "calendar", "Appointment")?;
        let e = instance::place(tx, page, m, at[0], at[1], lang)?;
        let sh = tree(tx.doc(), e);
        eng.recalc(tx, &sh)?;
        calendar::attach(tx, eng, e, s, at)?;
        calendar::set_entry_dates(tx, eng, e, day + 9.0 / 24.0, day + 10.0 / 24.0)?;
        Ok(e)
    });
    match r {
        Ok(e) => {
            app.se.select(&[key_of(e)]);
            open_entry(app, e);
        }
        Err(e) => ui.announce(&tf("Das Shape lässt sich nicht ablegen: {}", &[&format!("{e:?}")]), LIVE_POLITE),
    }
}

fn open_options(app: &mut Diagrammer, c: ShapeRef) {
    let Some((doc, _)) = page_doc(app) else { return };
    let Some(cfg) = gantt::config(doc, c) else { return };
    let (a, z) = (date_text(doc, cfg.start, false), date_text(doc, cfg.end - 1.0, false));
    let s = &mut app.sched;
    s.gopt_chart = Some(c);
    s.g_start = a;
    s.g_end = z;
    s.g_major = unit_index(cfg.major);
    s.g_minor = unit_index(cfg.minor);
    s.g_week = week_index(cfg.week);
    s.g_progress = i32::from(cfg.widths[5] > 0.0);
    s.g_resources = i32::from(cfg.widths[6] > 0.0);
    s.g_err.clear();
    s.gopt.set(1);
}

fn open_task(app: &mut Diagrammer, r: ShapeRef) {
    let Some((doc, _)) = page_doc(app) else { return };
    let Some(tk) = gantt::task(doc, r) else { return };
    let (a, z) = (date_text(doc, tk.start, false), date_text(doc, tk.finish, false));
    let s = &mut app.sched;
    s.gtask_row = Some(r);
    s.t_kind = tk.kind.code() as i32;
    s.t_name = tk.name;
    s.t_start = a;
    s.t_finish = z;
    s.t_dur = format!("{}", tk.duration);
    s.t_complete = format!("{}", tk.complete);
    s.t_res = tk.resources;
    s.t_err.clear();
    s.gtask.set(1);
}

fn open_calendar(app: &mut Diagrammer, sh: ShapeRef) {
    let Some((doc, _)) = page_doc(app) else { return };
    let Some(kind) = calendar::sheet_kind(doc, sh) else { return };
    let n = |c: &str| diagram_core::structure::user_num(doc, sh, c).unwrap_or(0.0);
    let year = if kind == Sheet::Year { prop_num(doc, sh, "Year").unwrap_or(2026.0) } else { n("JFD_CY") };
    let date = prop_num(doc, sh, "Date").map(|d| date_text(doc, d, false)).unwrap_or_default();
    let weeks = prop_num(doc, sh, "Weeks").unwrap_or(3.0);
    let ws = n("JFD_CWS").clamp(1.0, 7.0) as i32;
    let cm = (n("JFD_CM").clamp(1.0, 12.0) as i32) - 1;
    let hn = diagram_core::structure::user_text(doc, sh, "JFD_CHN").unwrap_or_default();
    let region = REGION_TAGS.iter().position(|tag| {
        let r = calendar::region(tag, None);
        r.holidays.iter().map(|h| h.name).collect::<Vec<_>>().join(";") == hn
    });
    let s = &mut app.sched;
    s.cal_sheet = Some(sh);
    s.c_kind = match kind {
        Sheet::Month | Sheet::MiniMonth => 0,
        Sheet::Year => 1,
        Sheet::Weeks => 2,
        _ => 3,
    };
    s.c_month = cm;
    s.c_year = format!("{year}");
    s.c_date = date;
    s.c_weeks = format!("{weeks}");
    s.c_first = ws - 1;
    s.c_region = region.map_or(8, |i| i as i32);
    s.c_err.clear();
    s.cal.set(1);
}

fn prop_num(doc: &Document, s: ShapeRef, name: &str) -> Option<f64> {
    let st = doc.strings();
    let a = CellAddr::row(diagram_core::SecKey::one(st.get("Property")?), diagram_core::RowKey::Named(st.get(name)?), st.get("Value")?);
    doc.resolve(SheetRef::Shape(s), &a).num()
}

fn prop_text(doc: &Document, s: ShapeRef, name: &str) -> String {
    let st = doc.strings();
    let (Some(p), Some(n), Some(v)) = (st.get("Property"), st.get(name), st.get("Value")) else { return String::new() };
    match doc.resolve(SheetRef::Shape(s), &CellAddr::row(diagram_core::SecKey::one(p), diagram_core::RowKey::Named(n), v)).value() {
        Value::Text(t) => String::from(doc.str(t)),
        _ => String::new(),
    }
}

fn open_entry(app: &mut Diagrammer, e: ShapeRef) {
    let Some((doc, _)) = page_doc(app) else { return };
    let Some((a, b)) = calendar::dates(doc, e) else { return };
    let timed = calendar::entry_kind(doc, e) == Some(Entry::Appointment);
    let (sa, sb) = (date_text(doc, a, timed), date_text(doc, b, timed));
    let (subj, loc) = (prop_text(doc, e, "Subject"), prop_text(doc, e, "Location"));
    let s = &mut app.sched;
    s.entry_e = Some(e);
    s.e_subject = subj;
    s.e_start = sa;
    s.e_end = sb;
    s.e_loc = loc;
    s.e_err.clear();
    s.entry.set(1);
}

// ---------------------------------------------------------------- hooks

fn is_row_master(doc: &Document, s: ShapeRef) -> Option<TaskKind> {
    if gantt::is_task(doc, s) {
        return diagram_core::structure::user_num(doc, s, gantt::KIND).map(TaskKind::of);
    }
    match diagram_core::structure::user_num(doc, s, "JFD_GBar")? as i64 {
        1 => Some(TaskKind::Milestone),
        2 => Some(TaskKind::Summary),
        _ => Some(TaskKind::Task),
    }
}

// the topmost chart of the page under page point `p`
fn chart_at(doc: &Document, owner: Owner, p: [f64; 2], skip: ShapeRef) -> Option<ShapeRef> {
    let mut found = None;
    for s in doc.top_shapes(owner) {
        if s != skip && gantt::is_chart(doc, s) && gantt::position_at(doc, s, p).is_some() {
            found = Some(s);
        }
    }
    found
}

/// (stencils_drop.rs) the last hook of a drop (see the module comment); `dialog`: open the
/// dropped chart's or sheet's dialog next pass
pub(crate) fn dropped(tx: &mut Transaction, eng: &mut Engine, owner: Owner, shape: ShapeRef, st: &mut SchedState) -> Result<(), EditError> {
    if drop_one(tx, eng, owner, shape)? {
        st.after_drop = Some(shape);
    }
    Ok(())
}

/// (autoconn::place_many) the same for several shapes dropped together (no dialog)
pub(crate) fn dropped_many(tx: &mut Transaction, eng: &mut Engine, owner: Owner, shapes: &[ShapeRef]) -> Result<(), EditError> {
    // charts and sheets first: what is dropped with them finds them set up
    let (first, rest): (Vec<ShapeRef>, Vec<ShapeRef>) = shapes.iter().partition(|&&s| gantt::is_chart(tx.doc(), s) || calendar::sheet_kind(tx.doc(), s).is_some());
    for s in first.into_iter().chain(rest) {
        if tx.doc().shape(s).is_some() {
            drop_one(tx, eng, owner, s)?;
        }
    }
    Ok(())
}

// -> a new chart or sheet (its dialog may open)
fn drop_one(tx: &mut Transaction, eng: &mut Engine, owner: Owner, s: ShapeRef) -> Result<bool, EditError> {
    let doc = tx.doc();
    let lang = crate::stencils::lang();
    let now = doc.fields.now.floor_or(46_023.0);
    // only shapes on the page take part (a drop into an open group is the group's)
    if doc.shape(s).and_then(|x| x.parent()).is_some() {
        return Ok(false);
    }
    if gantt::is_chart(doc, s) {
        let mut cfg = gantt::config(doc, s).ok_or(EditError::Invalid)?;
        let start = Week::MON_FRI.on_or_after(now - f64::from((diagram_core::field::civil(now).6 + 6) % 7));
        let (a, z, major, minor, day) = gantt::suggest(start, start + 34.0, 130.0 * MM);
        (cfg.start, cfg.end, cfg.major, cfg.minor, cfg.day_width) = (a, z, major, minor, day);
        gantt::configure(tx, eng, s, &cfg)?;
        let specs: Vec<TaskSpec> = (0..5).map(|i| TaskSpec::task(&tf("Vorgang {}", &[&format!("{}", i + 1)]), start + 7.0 * f64::from(i), 5.0)).collect();
        gantt::import(tx, eng, s, &specs, lang)?;
        return Ok(true);
    }
    if let Some(kind) = calendar::sheet_kind(doc, s) {
        let (y, m, _, _, _, _, _) = diagram_core::field::civil(now);
        calendar::set_region(tx, eng, s, &region_now())?;
        match kind {
            Sheet::Month | Sheet::MiniMonth => calendar::set_month(tx, eng, s, y, m)?,
            Sheet::Year => {
                let a = tx.named("Property", "Year", "Value");
                tx.set_constant(SheetRef::Shape(s), &a, Value::Num(y as f64), None)?;
                calendar::layout_year(tx, eng, s, lang)?;
                calendar::set_region(tx, eng, s, &region_now())?;
            }
            _ => calendar::set_date(tx, eng, s, now, None)?,
        }
        return Ok(true);
    }
    let pin = diagram_core::ops::frame(doc, s).centre();
    // a task, milestone, summary or loose bar onto a chart: a row there
    if let (Some(kind), Some(c)) = (is_row_master(doc, s), chart_at(doc, owner, pin, s)) {
        let at = gantt::position_at(doc, c, pin).unwrap_or(usize::MAX);
        let cfg = gantt::config(doc, c).ok_or(EditError::Invalid)?;
        let date = gantt::date_at(doc, c, pin).unwrap_or(cfg.start);
        let level = gantt::rows(doc, c).get(at.saturating_sub(1)).and_then(|&r| gantt::task(doc, r)).map_or(0, |t| t.level);
        let name = match kind {
            TaskKind::Milestone => String::from(t("Meilenstein")),
            TaskKind::Summary => String::from(t("Sammelvorgang")),
            TaskKind::Task => tf("Vorgang {}", &[&format!("{}", gantt::rows(doc, c).len() + 1)]),
        };
        let spec = if kind == TaskKind::Milestone { TaskSpec::milestone(&name, date) } else { TaskSpec { level, ..TaskSpec::task(&name, date, 5.0) } };
        tx.delete_shapes(&[s])?;
        gantt::insert_task(tx, eng, c, at, &spec, lang)?;
        return Ok(false);
    }
    // the today line onto a chart
    if diagram_core::structure::user_num(doc, s, gantt::TODAY).is_some() {
        if let Some(c) = chart_at(doc, owner, pin, s) {
            gantt::attach_today(tx, eng, c, s)?;
        }
        return Ok(false);
    }
    // a column onto a chart: the column chosen in its shape data shows
    if diagram_core::structure::user_num(doc, s, "JFD_GColumn").is_some() {
        if let Some(c) = chart_at(doc, owner, pin, s) {
            // User.JFD_GColumn: the column's number (6 Fortschritt, 7 Ressourcen)
            let resources = diagram_core::structure::user_num(doc, s, "JFD_GColumn").is_some_and(|x| x >= 7.0);
            let mut cfg = gantt::config(doc, c).ok_or(EditError::Invalid)?;
            let k = if resources { 6 } else { 5 };
            cfg.widths[k] = if resources { 25.0 * MM } else { 19.0 * MM };
            tx.delete_shapes(&[s])?;
            gantt::configure(tx, eng, c, &cfg)?;
        }
        return Ok(false);
    }
    // an appointment, event or symbol onto a calendar sheet
    if calendar::entry_kind(doc, s).is_some() {
        if let Some(sheet) = calendar::sheet_at(doc, owner, pin, &[s]) {
            calendar::attach(tx, eng, s, sheet, pin)?;
        }
    }
    Ok(false)
}

/// (templates.rs) a new drawing from a template: its calendar sheets show this month (this week,
/// day, year) with the first day of the week and the holidays of the app's region, as a dropped
/// sheet does (part of the new drawing, no undo step)
pub(crate) fn from_template(doc: &mut Document) {
    let (now, _) = crate::cmds_text::local_now();
    let now = diagram_core::formula::math::floor(now);
    let sheets: Vec<ShapeRef> = doc.pages().flat_map(|p| doc.top_shapes(Owner::Page(p)).collect::<Vec<_>>()).filter(|&s| calendar::sheet_kind(doc, s).is_some()).collect();
    if sheets.is_empty() {
        return;
    }
    let region = region_now();
    let mut eng = Engine::new();
    let mut tx = doc.transaction("Kalender");
    for s in sheets {
        let (y, m, _, _, _, _, _) = diagram_core::field::civil(now);
        let r = match calendar::sheet_kind(tx.doc(), s) {
            Some(Sheet::Month | Sheet::MiniMonth) => calendar::set_month(&mut tx, &mut eng, s, y, m),
            Some(Sheet::Year) => {
                let a = tx.named("Property", "Year", "Value");
                tx.set_constant(SheetRef::Shape(s), &a, Value::Num(y as f64), None)
            }
            _ => calendar::set_date(&mut tx, &mut eng, s, now, None),
        };
        let _ = r.and_then(|_| calendar::set_region(&mut tx, &mut eng, s, &region));
    }
    let _ = tx.commit();
}

/// (edit_canvas.rs, a move) calendar entries released: onto the day under them, or loose
pub(crate) fn moved(tx: &mut Transaction, eng: &mut Engine, shapes: &[ShapeRef], done: bool) -> Result<(), EditError> {
    if !done {
        return Ok(());
    }
    for &s in shapes {
        let doc = tx.doc();
        if calendar::entry_kind(doc, s).is_none() {
            continue;
        }
        // an entry moved together with its sheet stays where it is on it
        if calendar::sheet_of(doc, s).is_some_and(|sh| shapes.contains(&sh)) {
            continue;
        }
        calendar::moved(tx, eng, s)?;
    }
    Ok(())
}

/// (edit_doc.rs) after every finished edit: the charts and PERT networks of the pages it touched
/// follow their structure (see the module comment)
pub(crate) fn after_edit(tx: &mut Transaction, eng: &mut Engine) -> Result<(), EditError> {
    let touched = tx.sheets();
    let mut owners: Vec<Owner> = Vec::new();
    let mut charts: Vec<ShapeRef> = Vec::new();
    let mut net_pages: Vec<Owner> = Vec::new();
    for sh in &touched {
        let SheetRef::Shape(s) = *sh else { continue };
        let doc = tx.doc();
        if !owners.contains(&s.owner) {
            owners.push(s.owner);
        }
        match doc.shape(s) {
            Some(_) => {
                if let Some(c) = gantt::chart_of(doc, s) {
                    if !charts.contains(&c) {
                        charts.push(c);
                    }
                }
                if (pert::is_node(doc, s) || diagram_core::glue::is_one_d(doc, s)) && !net_pages.contains(&s.owner) {
                    net_pages.push(s.owner);
                }
            }
            // something deleted: the charts and networks of its page look again
            None => {
                if !net_pages.contains(&s.owner) {
                    net_pages.push(s.owner);
                }
                for c in doc.top_shapes(s.owner).filter(|&c| gantt::is_chart(doc, c)) {
                    if !charts.contains(&c) {
                        charts.push(c);
                    }
                }
            }
        }
    }
    for c in charts {
        if tx.doc().shape(c).is_some() {
            gantt::repair(tx, eng, c)?;
        }
    }
    for o in net_pages {
        if !pert::nodes(tx.doc(), o).is_empty() {
            // a circle in the links: the formulas stay as they were
            match pert::relink(tx, eng, o) {
                Ok(()) | Err(EditError::Invalid) => {}
                Err(e) => return Err(e),
            }
        }
    }
    Ok(())
}

/// (pane_data.rs) shape data changed: a calendar sheet's entries arranged anew
pub(crate) fn data_changed(tx: &mut Transaction, eng: &mut Engine, sheets: &[SheetRef]) -> Result<(), EditError> {
    for &sh in sheets {
        if let SheetRef::Shape(s) = sh {
            if calendar::sheet_kind(tx.doc(), s).is_some_and(|k| k != Sheet::Year) {
                calendar::follow(tx, eng, s)?;
                calendar::arrange(tx, eng, s)?;
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- dialogs

/// every pass: the selection after an insert, the dialog of a dropped chart or sheet, the dialogs
pub(crate) fn dialogs(app: &mut Diagrammer, ui: &mut Ui) {
    if let Some((s, _)) = app.sched.select.take() {
        app.se.select(&[key_of(s)]);
        ui.repass();
    }
    if let Some(s) = app.sched.after_drop.take() {
        let kind = page_doc(app).map(|(doc, _)| (gantt::is_chart(doc, s), calendar::sheet_kind(doc, s).is_some()));
        match kind {
            Some((true, _)) => open_options(app, s),
            Some((_, true)) => open_calendar(app, s),
            _ => {}
        }
        ui.repass();
    }
    options_dialog(app, ui);
    task_dialog(app, ui);
    calendar_dialog(app, ui);
    entry_dialog(app, ui);
    file_dialog(app, ui);
    columns_dialog(app, ui);
    worktime_dialog(app, ui);
}

fn row_label(ui: &mut Ui, text: &str) {
    ui.next_size(170, 0);
    ui.text(TS_BODY, text);
}

fn field(ui: &mut Ui, id: u32, label: &str, hint: Option<&str>, value: &mut String) {
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    row_label(ui, label);
    ui.next_size(220, 0);
    ui.textbox(id, hint, value, 200);
    ui.box_end();
}

fn combo(ui: &mut Ui, id: u32, label: &str, value: &mut i32, items: &[&str]) {
    ui.box_begin(0, BOX_H | BOX_XCENTER, 8);
    row_label(ui, label);
    ui.next_size(220, 0);
    ui.combobox(id, value, items);
    ui.box_end();
}

fn error_line(ui: &mut Ui, e: &str) {
    if !e.is_empty() {
        ui.next_size(420, 0);
        ui.text(TS_BODY | TX_WRAP, e);
    }
}

// the buttons: None while open, Some(true) OK, Some(false) cancelled (closed)
fn buttons(ui: &mut Ui, open: &Shared<i32>) -> Option<bool> {
    let r = ui.dialog_buttons(Some(t("OK")), None, Some(t("Abbrechen")));
    ui.dialog_end();
    if r == DLG_NONE {
        return None;
    }
    if r != DLG_PRIMARY {
        open.set(0);
        ui.repass();
        return Some(false);
    }
    Some(true)
}

// Gantt-Optionen: the scale's dates and units, the working week, the optional columns
fn options_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    if app.sched.gopt.get() == 0 {
        return;
    }
    let open = app.sched.gopt.clone();
    if !ui.dialog_begin(ID_GOPT, t("Gantt-Optionen"), &open) {
        return;
    }
    let units: Vec<&str> = UNITS.iter().map(|s| t(s)).collect();
    let weeks: Vec<&str> = WEEKS.iter().map(|s| t(s)).collect();
    let s = &mut app.sched;
    ui.next_size(420, 0);
    ui.box_begin(ID_GOPT + 1, BOX_V, 6);
    field(ui, ID_GOPT + 2, t("Anfang der Skala"), Some(date_hint()), &mut s.g_start);
    field(ui, ID_GOPT + 3, t("Ende der Skala"), Some(date_hint()), &mut s.g_end);
    combo(ui, ID_GOPT + 4, t("Haupteinheit"), &mut s.g_major, &units);
    combo(ui, ID_GOPT + 5, t("Untereinheit"), &mut s.g_minor, &units);
    combo(ui, ID_GOPT + 6, t("Arbeitstage"), &mut s.g_week, &weeks);
    ui.checkbox(ID_GOPT + 7, t("Spalte Fortschritt anzeigen"), &mut s.g_progress);
    ui.checkbox(ID_GOPT + 8, t("Spalte Ressourcen anzeigen"), &mut s.g_resources);
    error_line(ui, &s.g_err);
    ui.box_end();
    match buttons(ui, &open) {
        Some(true) => {}
        _ => return,
    }
    let s = &app.sched;
    let (Some(a), Some(z)) = (timeline::parse_date(&s.g_start), timeline::parse_date(&s.g_end)) else {
        app.sched.g_err = String::from(t("Anfang und Ende bitte als Datum schreiben, etwa 3.12.2026."));
        ui.repass();
        return;
    };
    let (a, z) = (diagram_core::formula::math::floor(a), diagram_core::formula::math::floor(z) + 1.0);
    if z <= a {
        app.sched.g_err = String::from(t("Das Ende muss nach dem Anfang liegen."));
        ui.repass();
        return;
    }
    let (major, minor) = (unit_of(s.g_major), unit_of(s.g_minor));
    if minor > major {
        app.sched.g_err = String::from(t("Die Untereinheit darf nicht größer als die Haupteinheit sein."));
        ui.repass();
        return;
    }
    let Some(c) = s.gopt_chart else { return };
    let (week, progress, resources) = (week_of(s.g_week), s.g_progress != 0, s.g_resources != 0);
    if let Some(o) = app.opened.as_mut() {
        let r = edit_doc::edit(o, t("Gantt-Optionen"), true, |tx, eng| {
            let mut cfg: Config = gantt::config(tx.doc(), c).ok_or(EditError::Invalid)?;
            // the day so wide that the minor unit's label fits: days 4 mm, weeks 18 mm a week ...
            let per_minor = match minor {
                Scale::Days => 4.5,
                Scale::Weeks => 3.0,
                Scale::Months => 1.0,
                Scale::Quarters => 0.35,
                _ => 0.12,
            };
            (cfg.start, cfg.end, cfg.major, cfg.minor, cfg.week) = (a, z, major, minor, week);
            cfg.day_width = per_minor * MM;
            cfg.widths[5] = if progress { cfg.widths[5].max(19.0 * MM) } else { 0.0 };
            cfg.widths[6] = if resources { cfg.widths[6].max(25.0 * MM) } else { 0.0 };
            gantt::configure(tx, eng, c, &cfg)
        });
        if let Err(e) = r {
            app.sched.g_err = tf("Die Optionen lassen sich nicht setzen: {}", &[&format!("{e:?}")]);
            ui.repass();
            return;
        }
    }
    app.sched.gopt.set(0);
    ui.repass();
}

// Vorgang bearbeiten: name, start, finish or duration, complete, resources
fn task_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    if app.sched.gtask.get() == 0 {
        return;
    }
    let open = app.sched.gtask.clone();
    if !ui.dialog_begin(ID_GTASK, t("Vorgang bearbeiten"), &open) {
        return;
    }
    let s = &mut app.sched;
    let kind = TaskKind::of(f64::from(s.t_kind));
    ui.next_size(420, 0);
    ui.box_begin(ID_GTASK + 1, BOX_V, 6);
    field(ui, ID_GTASK + 2, t("Name"), None, &mut s.t_name);
    if kind == TaskKind::Summary {
        ui.next_size(420, 0);
        ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, t("Ein Sammelvorgang nimmt Anfang, Ende und Fortschritt von den eingerückten Vorgängen darunter."));
    } else {
        field(ui, ID_GTASK + 3, if kind == TaskKind::Milestone { t("Datum") } else { t("Anfang") }, Some(date_hint()), &mut s.t_start);
        if kind == TaskKind::Task {
            field(ui, ID_GTASK + 4, t("Ende"), Some(date_hint()), &mut s.t_finish);
            field(ui, ID_GTASK + 5, t("Dauer (Arbeitstage)"), None, &mut s.t_dur);
            field(ui, ID_GTASK + 6, t("Fortschritt (%)"), None, &mut s.t_complete);
        }
    }
    field(ui, ID_GTASK + 7, t("Ressourcen"), None, &mut s.t_res);
    error_line(ui, &s.t_err);
    ui.box_end();
    match buttons(ui, &open) {
        Some(true) => {}
        _ => return,
    }
    let Some(r) = app.sched.gtask_row else { return };
    let Some((doc, _)) = page_doc(app) else { return };
    let Some(old) = gantt::task(doc, r) else { return };
    let s = &app.sched;
    let mut e = TaskEdit { name: Some(s.t_name.clone()), resources: Some(s.t_res.clone()), ..TaskEdit::default() };
    if kind != TaskKind::Summary {
        let Some(start) = timeline::parse_date(&s.t_start) else {
            app.sched.t_err = String::from(t("Das Datum bitte so schreiben: 3.12.2026."));
            ui.repass();
            return;
        };
        if diagram_core::formula::math::floor(start) != old.start {
            e.start = Some(start);
        }
        if kind == TaskKind::Task {
            let dur = number(&s.t_dur);
            let fin = timeline::parse_date(&s.t_finish);
            let (Some(dur), Some(fin)) = (dur, fin) else {
                app.sched.t_err = String::from(t("Ende und Dauer bitte als Datum und Zahl schreiben."));
                ui.repass();
                return;
            };
            // the finish typed wins over the duration when only it changed
            if diagram_core::formula::math::floor(fin) != old.finish && dur == old.duration {
                e.finish = Some(diagram_core::formula::math::floor(fin));
            } else if dur != old.duration {
                e.duration = Some(dur.max(1.0));
            }
            e.complete = number(&s.t_complete);
        }
    }
    if let Some(o) = app.opened.as_mut() {
        let _ = edit_doc::edit(o, t("Vorgang bearbeiten"), true, |tx, eng| gantt::set_task(tx, eng, r, &e));
    }
    app.sched.gtask.set(0);
    ui.repass();
}

// Kalender konfigurieren: the month and year (a month, a year: the year), or the date (a week, a
// day, several weeks with their number), the first day of the week, the holidays' region
fn calendar_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    if app.sched.cal.get() == 0 {
        return;
    }
    let open = app.sched.cal.clone();
    if !ui.dialog_begin(ID_CAL, t("Kalender konfigurieren"), &open) {
        return;
    }
    let months: Vec<&str> = MONTHS.iter().map(|s| t(s)).collect();
    let days: Vec<&str> = WEEKDAYS.iter().map(|s| t(s)).collect();
    let regions: Vec<&str> = REGIONS.iter().map(|s| t(s)).collect();
    let s = &mut app.sched;
    ui.next_size(420, 0);
    ui.box_begin(ID_CAL + 1, BOX_V, 6);
    match s.c_kind {
        0 => {
            combo(ui, ID_CAL + 2, t("Monat"), &mut s.c_month, &months);
            field(ui, ID_CAL + 3, t("Jahr"), None, &mut s.c_year);
        }
        1 => field(ui, ID_CAL + 3, t("Jahr"), None, &mut s.c_year),
        2 => {
            field(ui, ID_CAL + 4, t("Erster Tag"), Some(date_hint()), &mut s.c_date);
            field(ui, ID_CAL + 5, t("Wochen"), None, &mut s.c_weeks);
        }
        _ => field(ui, ID_CAL + 4, t("Datum"), Some(date_hint()), &mut s.c_date),
    }
    combo(ui, ID_CAL + 6, t("Woche beginnt am"), &mut s.c_first, &days);
    combo(ui, ID_CAL + 7, t("Feiertage"), &mut s.c_region, &regions);
    error_line(ui, &s.c_err);
    ui.box_end();
    match buttons(ui, &open) {
        Some(true) => {}
        _ => return,
    }
    let s = &app.sched;
    let Some(sh) = s.cal_sheet else { return };
    let kind = s.c_kind;
    let year = number(&s.c_year).map(|y| y as i64).filter(|y| (1601..=9999).contains(y));
    let date = timeline::parse_date(&s.c_date);
    let weeks = number(&s.c_weeks).map(|w| (w as u32).clamp(1, 6));
    let month = (s.c_month.clamp(0, 11) + 1) as u32;
    let mut region = calendar::region(REGION_TAGS[s.c_region.clamp(0, 8) as usize], Some((s.c_first.clamp(0, 6) + 1) as u32));
    region.week_start = (s.c_first.clamp(0, 6) + 1) as u32;
    let ok = match kind {
        0 | 1 => year.is_some(),
        _ => date.is_some(),
    };
    if !ok {
        app.sched.c_err = String::from(if kind <= 1 { t("Das Jahr bitte als Zahl schreiben, etwa 2026.") } else { t("Das Datum bitte so schreiben: 3.12.2026.") });
        ui.repass();
        return;
    }
    let lang = crate::stencils::lang();
    if let Some(o) = app.opened.as_mut() {
        let _ = edit_doc::edit(o, t("Kalender konfigurieren"), true, |tx, eng| {
            match kind {
                0 => calendar::set_month(tx, eng, sh, year.unwrap_or(2026), month)?,
                1 => {
                    let a = tx.named("Property", "Year", "Value");
                    tx.set_constant(SheetRef::Shape(sh), &a, Value::Num(year.unwrap_or(2026) as f64), None)?;
                    if !tx.doc().shape(sh).is_some_and(|x| x.children().any(|c| calendar::sheet_kind(tx.doc(), c) == Some(Sheet::MiniMonth))) {
                        calendar::layout_year(tx, eng, sh, lang)?;
                    }
                }
                _ => calendar::set_date(tx, eng, sh, date.unwrap_or(0.0), weeks)?,
            }
            calendar::set_region(tx, eng, sh, &region)?;
            calendar::follow(tx, eng, sh)?;
            calendar::arrange(tx, eng, sh)
        });
    }
    app.sched.cal.set(0);
    ui.repass();
}

// Termin bearbeiten: subject, start, end, location
fn entry_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    if app.sched.entry.get() == 0 {
        return;
    }
    let open = app.sched.entry.clone();
    if !ui.dialog_begin(ID_ENTRY, t("Termin bearbeiten"), &open) {
        return;
    }
    let timed = page_doc(app).zip(app.sched.entry_e).is_some_and(|((doc, _), e)| calendar::entry_kind(doc, e) == Some(Entry::Appointment));
    let s = &mut app.sched;
    ui.next_size(420, 0);
    ui.box_begin(ID_ENTRY + 1, BOX_V, 6);
    field(ui, ID_ENTRY + 2, t("Betreff"), None, &mut s.e_subject);
    let hint = if timed { if english() { "12/3/2026 14:30" } else { "3.12.2026 14:30" } } else { date_hint() };
    field(ui, ID_ENTRY + 3, if timed { t("Beginn") } else { t("Erster Tag") }, Some(hint), &mut s.e_start);
    field(ui, ID_ENTRY + 4, if timed { t("Ende") } else { t("Letzter Tag") }, Some(hint), &mut s.e_end);
    if timed {
        field(ui, ID_ENTRY + 5, t("Ort"), None, &mut s.e_loc);
    }
    error_line(ui, &s.e_err);
    ui.box_end();
    match buttons(ui, &open) {
        Some(true) => {}
        _ => return,
    }
    let s = &app.sched;
    let (Some(a), Some(b)) = (timeline::parse_date(&s.e_start), timeline::parse_date(&s.e_end)) else {
        app.sched.e_err = String::from(t("Das Datum bitte so schreiben: 3.12.2026."));
        ui.repass();
        return;
    };
    if b < a {
        app.sched.e_err = String::from(t("Das Ende muss nach dem Anfang liegen."));
        ui.repass();
        return;
    }
    let (Some(e), subj, loc) = (s.entry_e, s.e_subject.clone(), s.e_loc.clone()) else { return };
    if let Some(o) = app.opened.as_mut() {
        let _ = edit_doc::edit(o, t("Termin bearbeiten"), true, |tx, eng| {
            for (n, v) in [("Subject", &subj), ("Location", &loc)] {
                let addr = tx.named("Property", n, "Value");
                let tv = tx.intern(v);
                if tx.doc().resolve(SheetRef::Shape(e), &addr).exists() {
                    tx.set_constant(SheetRef::Shape(e), &addr, Value::Text(tv), Some(Unit::Str))?;
                }
            }
            calendar::set_entry_dates(tx, eng, e, a, b)
        });
    }
    app.sched.entry.set(0);
    ui.repass();
}

// ---------------------------------------------------------------- import and export

fn file_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    let kind = app.sched.file_kind;
    let (flags, exts): (u32, Vec<&str>) = match kind {
        FileKind::GanttImport => (FD_OPEN, alloc::vec![t("csv;txt;xlsx=Vorgangslisten"), t("=Alle Dateien")]),
        FileKind::GanttExport => (FD_SAVE, alloc::vec![t("csv=CSV-Datei")]),
        FileKind::IcsImport => (FD_OPEN, alloc::vec![t("ics=iCalendar-Dateien"), t("=Alle Dateien")]),
    };
    let s = &mut app.sched;
    let dlg = s.file.clone();
    let was = dlg.get() != 0;
    if ui.filedlg(ID_FILE, flags, &dlg, &mut s.file_path, 4096, &exts) & EV_ACT != 0 {
        let path = ui.filedlg_paths().into_iter().next().unwrap_or_else(|| s.file_path.clone());
        let msg = match kind {
            FileKind::GanttImport => import_tasks(app, &path),
            FileKind::GanttExport => export_tasks(app, &path),
            FileKind::IcsImport => import_ics(app, &path),
        };
        ui.announce(&msg, LIVE_POLITE);
        app.stencils.error = Some(msg);
    }
    if was && dlg.get() == 0 {
        ui.repass();
    }
}

/// the header of the task list (CSV), in the app's language
fn headers() -> Vec<&'static str> {
    alloc::vec![t("Nr."), t("Vorgang"), t("Anfang"), t("Ende"), t("Dauer"), t("Fortschritt"), t("Ressourcen"), t("Ebene"), t("Vorgänger")]
}

/// the rows of a chart's task list (strings; dates ISO 8601)
pub(crate) fn task_rows(doc: &Document, chart: ShapeRef) -> Vec<Vec<String>> {
    let ts = gantt::tasks(doc, chart);
    let ls = gantt::links(doc, chart);
    let mut out = alloc::vec![headers().into_iter().map(String::from).collect::<Vec<_>>()];
    for tk in &ts {
        let preds: Vec<String> = ls.iter().filter(|l| l.to == tk.row).filter_map(|l| ts.iter().find(|x| x.row == l.from)).map(|x| format!("{}", x.index)).collect();
        out.push(alloc::vec![
            format!("{}", tk.index),
            tk.name.clone(),
            timeline::format_date(doc, tk.start, "{{yyyy-MM-dd}}"),
            timeline::format_date(doc, tk.finish, "{{yyyy-MM-dd}}"),
            format!("{}", tk.duration),
            format!("{}", tk.complete),
            tk.resources.clone(),
            format!("{}", tk.level),
            preds.join(";"),
        ]);
    }
    out
}

fn export_tasks(app: &mut Diagrammer, path: &str) -> String {
    let Some(c) = app.sched.file_target else { return String::from(t("Es ist kein Gantt-Diagramm gewählt.")) };
    let Some((doc, _)) = page_doc(app) else { return String::new() };
    let rows: Vec<Vec<sheet_io::Value>> = task_rows(doc, c).into_iter().map(|r| r.into_iter().map(sheet_io::Value::Text).collect()).collect();
    let opts = if english() { sheet_io::csv::WriteOptions::DEFAULT } else { sheet_io::csv::WriteOptions::GERMAN };
    let opts = sheet_io::csv::WriteOptions { guard_formulas: true, ..opts };
    match sheet_io::csv::write(&rows, &opts) {
        Ok(bytes) if plat::write_file(path, &bytes) => tf("{} Vorgänge exportiert.", &[&format!("{}", rows.len() - 1)]),
        _ => tf("Die Datei lässt sich nicht schreiben: {}", &[path]),
    }
}

// the rows of a table file (CSV, text or .xlsx's first sheet) as texts
fn read_table(path: &str) -> Result<Vec<Vec<String>>, String> {
    let bytes = plat::read_file(path).ok_or_else(|| tf("Die Datei lässt sich nicht lesen: {}", &[path]))?;
    let text = |v: &sheet_io::Value| match v {
        sheet_io::Value::Text(s) => s.clone(),
        sheet_io::Value::Number(x) => format!("{x}"),
        sheet_io::Value::Date(d) => timeline::format_date(&Document::new(diagram_core::DocKind::Drawing), *d, "{{yyyy-MM-dd}}"),
        sheet_io::Value::Bool(b) => format!("{b}"),
        _ => String::new(),
    };
    let lower = path.to_ascii_lowercase();
    let table = if lower.ends_with(".xlsx") || lower.ends_with(".xlsm") {
        let wb = sheet_io::xlsx::Workbook::open(&bytes, sheet_io::xlsx::Limits::DEFAULT).map_err(|e| format!("{e:?}"))?;
        wb.sheet_table(0, false).map_err(|e| format!("{e:?}"))?
    } else {
        let csv = sheet_io::csv::read(&bytes, &sheet_io::csv::Options::DEFAULT).map_err(|e| format!("{e:?}"))?;
        sheet_io::csv::to_table(&csv, false, false, 1_000_000).map_err(|e| format!("{e:?}"))?
    };
    Ok(table.rows.iter().map(|r| r.iter().map(text).collect()).collect())
}

/// task specs from the rows of a task list (the first row a header when its start is no date)
pub(crate) fn specs_of(rows: &[Vec<String>]) -> Vec<TaskSpec> {
    let mut out = Vec::new();
    let mut numbers: Vec<String> = Vec::new();
    for r in rows {
        let cell = |i: usize| r.get(i).map(|s| s.trim()).unwrap_or("");
        let Some(start) = timeline::parse_date(cell(2)) else { continue };
        let finish = timeline::parse_date(cell(3));
        let dur = number(cell(4));
        let name = if cell(1).is_empty() { String::from(t("Vorgang")) } else { String::from(cell(1)) };
        let milestone = dur == Some(0.0) || finish.is_some_and(|f| diagram_core::formula::math::floor(f) < diagram_core::formula::math::floor(start));
        let duration = match (dur, finish) {
            (Some(d), _) if d > 0.0 => d,
            (_, Some(f)) => Week::MON_FRI.working_days(start, f).max(1.0),
            _ => 1.0,
        };
        let mut spec = if milestone { TaskSpec::milestone(&name, start) } else { TaskSpec::task(&name, start, duration) };
        spec.complete = number(cell(5)).unwrap_or(0.0);
        spec.resources = String::from(cell(6));
        spec.level = number(cell(7)).map_or(0, |l| l.max(0.0) as u32);
        numbers.push(String::from(cell(0)));
        spec.preds = cell(8).split([';', ',']).filter(|p| !p.trim().is_empty()).filter_map(|p| numbers.iter().position(|n| n == p.trim())).collect();
        out.push(spec);
    }
    // predecessors named later in the list
    for (i, r) in rows.iter().filter(|r| r.get(2).and_then(|s| timeline::parse_date(s.trim())).is_some()).enumerate() {
        let list = r.get(8).map(|s| s.as_str()).unwrap_or("");
        for p in list.split([';', ',']).map(str::trim).filter(|p| !p.is_empty()) {
            if let Some(k) = numbers.iter().position(|n| n == p) {
                if k != i && !out[i].preds.contains(&k) {
                    out[i].preds.push(k);
                }
            }
        }
    }
    out
}

fn import_tasks(app: &mut Diagrammer, path: &str) -> String {
    let Some(c) = app.sched.file_target else { return String::from(t("Es ist kein Gantt-Diagramm gewählt.")) };
    let rows = match read_table(path) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let specs = specs_of(&rows);
    if specs.is_empty() {
        return String::from(t("Die Datei enthält keine Vorgänge (Spalten: Nr., Vorgang, Anfang, Ende, Dauer …)."));
    }
    let lang = crate::stencils::lang();
    let n = specs.len();
    let Some(o) = app.opened.as_mut() else { return String::new() };
    let r = edit_doc::edit(o, t("Vorgänge importieren"), true, |tx, eng| {
        gantt::import(tx, eng, c, &specs, lang)?;
        // the scale over all tasks
        if let (Some((a, z)), Some(mut cfg)) = (gantt::span(tx.doc(), c), gantt::config(tx.doc(), c)) {
            if a < cfg.start || z >= cfg.end {
                let width = (cfg.end - cfg.start) * cfg.day_width;
                let (s0, e0, major, minor, day) = gantt::suggest(a.min(cfg.start), z.max(cfg.end - 1.0), width.max(120.0 * MM));
                (cfg.start, cfg.end, cfg.major, cfg.minor, cfg.day_width) = (s0, e0, major, minor, day);
                gantt::configure(tx, eng, c, &cfg)?;
            }
        }
        Ok(())
    });
    match r {
        Ok(()) => tf("{} Vorgänge importiert.", &[&format!("{n}")]),
        Err(e) => tf("Die Vorgänge lassen sich nicht importieren: {}", &[&format!("{e:?}")]),
    }
}

fn import_ics(app: &mut Diagrammer, path: &str) -> String {
    let Some(sh) = app.sched.file_target else { return String::from(t("Es ist kein Kalenderblatt gewählt.")) };
    let Some(bytes) = plat::read_file(path) else { return tf("Die Datei lässt sich nicht lesen: {}", &[path]) };
    let Some(page) = app.model.page else { return String::new() };
    let offset = app.opened.as_ref().map_or(0.0, |o| o.doc.fields.utc_offset);
    let events = match diagram_io::ics::read(&diagram_io::ics::decode(&bytes), offset) {
        Ok(v) => v,
        Err(_) => return String::from(t("Die Datei ist kein iCalendar-Kalender (.ics).")),
    };
    let lang = crate::stencils::lang();
    let st = &app.stencils;
    let Some(o) = app.opened.as_mut() else { return String::new() };
    let mut skipped = 0usize;
    let r = edit_doc::edit(o, t("Termine importieren"), true, |tx, eng| {
        let mut made = 0usize;
        for ev in &events {
            let day = diagram_core::formula::math::floor(ev.start);
            let Some(at) = calendar::point_of(tx.doc(), sh, day, None) else {
                skipped += 1;
                continue;
            };
            let multi = ev.all_day;
            let m = master_of(tx, st, "calendar", if multi { "Multi-day event" } else { "Appointment" })?;
            let e = instance::place(tx, page, m, at[0], at[1], lang)?;
            let shs = tree(tx.doc(), e);
            eng.recalc(tx, &shs)?;
            let subj = tx.named("Property", "Subject", "Value");
            let sv = tx.intern(&ev.summary);
            tx.set_constant(SheetRef::Shape(e), &subj, Value::Text(sv), Some(Unit::Str))?;
            if !multi && !ev.location.is_empty() {
                let loc = tx.named("Property", "Location", "Value");
                let lv = tx.intern(&ev.location);
                tx.set_constant(SheetRef::Shape(e), &loc, Value::Text(lv), Some(Unit::Str))?;
            }
            calendar::attach(tx, eng, e, sh, at)?;
            calendar::set_entry_dates(tx, eng, e, ev.start, if multi { diagram_core::formula::math::floor(ev.end) } else { ev.end })?;
            made += 1;
        }
        calendar::arrange(tx, eng, sh)?;
        Ok(made)
    });
    match r {
        Ok(n) if skipped > 0 => tf("{} Termine übernommen, {} außerhalb des gezeigten Zeitraums übergangen.", &[&format!("{n}"), &format!("{skipped}")]),
        Ok(n) => tf("{} Termine übernommen.", &[&format!("{n}")]),
        Err(e) => tf("Die Termine lassen sich nicht importieren: {}", &[&format!("{e:?}")]),
    }
}

// ---------------------------------------------------------------- (JD51) columns, navigation, working time

// the columns of the table (as their header says)
fn column_names() -> [&'static str; gantt::COLUMNS] {
    [t("Nr."), t("Vorgang"), t("Anfang"), t("Ende"), t("Dauer"), t("Fortschritt"), t("Ressourcen")]
}

// Spalte einfügen (the hidden columns) or ausblenden (the shown ones but the task name)
fn open_columns(app: &mut Diagrammer, show: bool) {
    let Some(c) = chart(app) else { return };
    let Some(cfg) = page_doc(app).and_then(|(doc, _)| gantt::config(doc, c)) else { return };
    let list: Vec<usize> = (0..gantt::COLUMNS).filter(|&i| if show { cfg.widths[i] <= 0.0 } else { i != 1 && cfg.widths[i] > 0.0 }).collect();
    if list.is_empty() {
        return;
    }
    let s = &mut app.sched;
    s.cols_chart = Some(c);
    s.cols_show = show;
    s.cols_list = list;
    s.cols_pick = 0;
    s.cols.set(1);
}

fn columns_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    if app.sched.cols.get() == 0 {
        return;
    }
    let open = app.sched.cols.clone();
    let title = if app.sched.cols_show { t("Spalte einfügen") } else { t("Spalte ausblenden") };
    if !ui.dialog_begin(ID_COLS, title, &open) {
        return;
    }
    let names = column_names();
    let items: Vec<&str> = app.sched.cols_list.iter().map(|&i| names[i]).collect();
    let s = &mut app.sched;
    ui.next_size(420, 0);
    ui.box_begin(ID_COLS + 1, BOX_V, 6);
    combo(ui, ID_COLS + 2, t("Spalte"), &mut s.cols_pick, &items);
    ui.box_end();
    match buttons(ui, &open) {
        Some(true) => {}
        _ => return,
    }
    let s = &app.sched;
    let (Some(c), Some(&col)) = (s.cols_chart, s.cols_list.get(s.cols_pick.max(0) as usize)) else { return };
    let show = s.cols_show;
    if let Some(o) = app.opened.as_mut() {
        let _ = edit_doc::edit(o, title, true, |tx, eng| {
            let mut cfg: Config = gantt::config(tx.doc(), c).ok_or(EditError::Invalid)?;
            cfg.widths[col] = if show { gantt::COLUMN_WIDTHS_MM[col] * MM } else { 0.0 };
            gantt::configure(tx, eng, c, &cfg)
        });
    }
    app.sched.cols.set(0);
    ui.repass();
}

// Zurück, Weiter, Zum Anfang, Zum Ende, Zum Vorgang: the scale moved, its length kept
fn scroll(app: &mut Diagrammer, id: u32) {
    let Some(c) = chart(app) else { return };
    let (cfg, tasks) = match page_doc(app) {
        Some((doc, _)) => (gantt::config(doc, c), gantt::tasks(doc, c)),
        None => return,
    };
    let Some(cfg) = cfg else { return };
    let row = rows(app).first().copied();
    let new = match id {
        GANTT_PREV => gantt::scroll_by(&cfg, false),
        GANTT_NEXT => gantt::scroll_by(&cfg, true),
        GANTT_GO_START => match tasks.iter().map(|t| t.start).reduce(f64::min) {
            Some(a) => gantt::scroll_to(&cfg, a),
            None => return,
        },
        GANTT_GO_FINISH => match tasks.iter().map(|t| t.finish).reduce(f64::max) {
            // the last day at the right end: the scale begins its length earlier
            Some(z) => {
                let len = cfg.end - cfg.start;
                let s = gantt::scroll_to(&cfg, z + 1.0 - len);
                if s.end <= z { gantt::scroll_to(&cfg, z + 1.0 - len + 7.0) } else { s }
            }
            None => return,
        },
        _ => match row.and_then(|r| tasks.iter().find(|t| t.row == r)) {
            Some(t) => gantt::scroll_to(&cfg, t.start),
            None => return,
        },
    };
    if new == cfg {
        return;
    }
    if let Some(o) = app.opened.as_mut() {
        let _ = edit_doc::edit(o, t("Zeitskala verschieben"), true, |tx, eng| gantt::configure(tx, eng, c, &new));
    }
}

// Arbeitszeit: the working days of the week (one run of days: our working days are counted as a run
// from its first day, Week)
fn open_worktime(app: &mut Diagrammer) {
    let Some(c) = chart(app) else { return };
    let Some(cfg) = page_doc(app).and_then(|(doc, _)| gantt::config(doc, c)) else { return };
    let mut days = [0; 7];
    for k in 0..cfg.week.days {
        // Week counts 1 Monday .. 7 Sunday
        days[((cfg.week.first - 1 + k) % 7) as usize] = 1;
    }
    let s = &mut app.sched;
    s.work_chart = Some(c);
    s.work_days = days;
    s.work_err.clear();
    s.work.set(1);
}

// the working days as a Week: one run (Sunday to Monday may wrap), None for none or a gap
fn week_of_days(days: &[i32; 7]) -> Option<Week> {
    let n = days.iter().filter(|&&d| d != 0).count() as u32;
    if n == 0 {
        return None;
    }
    if n == 7 {
        return Some(Week { first: 1, days: 7 });
    }
    // the first day of the run: a working day after a free one
    let first = (0..7).find(|&i| days[i] != 0 && days[(i + 6) % 7] == 0)?;
    let run = (0..7).take_while(|&k| days[(first + k) % 7] != 0).count() as u32;
    (run == n).then_some(Week { first: first as u32 + 1, days: n })
}

fn worktime_dialog(app: &mut Diagrammer, ui: &mut Ui) {
    if app.sched.work.get() == 0 {
        return;
    }
    let open = app.sched.work.clone();
    if !ui.dialog_begin(ID_WORK, t("Arbeitszeit"), &open) {
        return;
    }
    let s = &mut app.sched;
    ui.next_size(420, 0);
    ui.box_begin(ID_WORK + 1, BOX_V, 6);
    ui.next_size(420, 0);
    ui.text(TS_BODY | TX_WRAP, t("Die Dauer eines Vorgangs zählt nur Arbeitstage. Die Arbeitstage folgen aufeinander (etwa Montag bis Freitag)."));
    for (k, name) in WEEKDAYS.iter().enumerate() {
        ui.checkbox(ID_WORK + 10 + k as u32, t(name), &mut s.work_days[k]);
    }
    error_line(ui, &s.work_err);
    ui.box_end();
    match buttons(ui, &open) {
        Some(true) => {}
        _ => return,
    }
    let Some(week) = week_of_days(&app.sched.work_days) else {
        app.sched.work.set(1);
        app.sched.work_err = String::from(t("Bitte Arbeitstage wählen, die aufeinander folgen."));
        ui.repass();
        return;
    };
    let Some(c) = app.sched.work_chart else { return };
    if let Some(o) = app.opened.as_mut() {
        let _ = edit_doc::edit(o, t("Arbeitszeit"), true, |tx, eng| {
            let mut cfg: Config = gantt::config(tx.doc(), c).ok_or(EditError::Invalid)?;
            cfg.week = week;
            gantt::configure(tx, eng, c, &cfg)
        });
    }
    app.sched.work.set(0);
    ui.repass();
}
