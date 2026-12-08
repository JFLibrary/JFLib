// gantt -- (JD40) Gantt charts (SH-263, VL-82, AS-07 in part): tasks with a start, a finish and a
// duration in working days, a time scale, bars, milestones, summary tasks over the indented tasks
// below them, progress, and finish-to-start links between tasks
//
//   Week / count, nth, finish_of, next_after, working_days   a working week (the first working
//                                 weekday and the number of days) and the arithmetic of working
//                                 days; the masters' formulas compute the same (formula_count,
//                                 formula_nth)
//   is_chart / is_task / chart_of / rows(doc, chart)   a chart (User.JFD_GChart) and its task rows
//                                 (User.JFD_GIndex, in that order)
//   Task / task(doc, row) / tasks(doc, chart)   what a row says: number, level, kind, name,
//                                 start, finish, duration, complete, resources
//   Config / config / configure   the scale (dates, units, length of a day), the working week, the
//                                 table's columns; the ticks laid out anew
//   insert_task / import / delete_tasks / set_level / set_task   rows in and out, indented,
//                                 changed; then relink
//   link / unlink / links / predecessors   a link (master LINK_MASTER) glued from the end of one
//                                 bar to the start of another
//   relink(tx, eng, chart)        the formulas that follow the structure written anew: a task's
//                                 start from its predecessors, a summary row from its children
//   relayout_scale(tx, eng, chart)   the ticks of both bands of the scale (master TICK_MASTER)
//   attach_today / date_at / position_at / suggest   the today line, a page point's date and row
//   scroll_to / scroll_by        (JD51) the scale moved to a day or by one upper period
//
// The chart is a group (master "Gantt chart"); its rows, links and ticks are its members, made
// here from masters the chart names with USE (so they travel with a dropped chart).  A row reads the
// chart through mirror cells (User.JFD_G... = Sheet.N!User.JFD_G...), its place from its number.
// All dates in arithmetic are plain numbers (days since 30.12.1899): Visio 16 types every result
// that reads a date as a date (measured 2026-12-05, notes jd40-terminplan.md); x/DATETIME(1) is the
// plain number, DATETIME(x) the date again.
//
// Working days (a week of K days from weekday F, 1 Monday .. 7 Sunday; E = F + 1 is a day number
// that is such a weekday, as 2 = 1.1.1900 is a Monday):
//   count(x) = K*INT((x-E)/7) + MIN(MODULUS(x-E,7)+1, K)   the working days up to day x
//   nth(G)   = E + 7*INT((G-1)/K) + MODULUS(G-1, K)         the G-th working day
// A task: Start = DATETIME(MAX(SETATREF(User.JFD_GPlan), Sheet.p!User.JFD_GNext ...)) -- typing a
// start sets the plan, a predecessor pushes it; Finish = DATETIME(nth(count(start-1)+duration))
// with SETATREF into Prop.Duration (typing a finish sets the duration); JFD_GNext = the first
// working day after the finish (after a milestone: its own day).  A summary row: start and finish
// the MIN and MAX of its children's, the duration their working days, the progress weighted by
// the children's durations.  Visio computes all of it the same way when a date changes there.
//
// Angenommen (own cells, no Visio counterpart: Visio's Gantt chart lives in its add-on): the cell
// names JFD_G..., the row and link masters, the links being finish-to-start only.

#[cfg(test)]
mod tests;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::cell::Value;
use crate::document::{Document, MasterRef, Owner, ShapeRef, SheetRef};
use crate::edit::{EditError, Transaction};
use crate::field;
use crate::formula::{math, Engine};
use crate::glue::{self, End, Target};
use crate::ops;
use crate::sheet::{CellAddr, RowKey, SecKey};
use crate::structure::{user_num, user_text};
use crate::timeline::Scale;
use crate::units::Unit;
use crate::{instance, Formula};

/// marks a chart (1)
pub const CHART: &str = "JFD_GChart";
/// the row master of a task
pub const TASK_MASTER: &str = "Gantt task";
/// the row master of a milestone
pub const MILESTONE_MASTER: &str = "Gantt milestone";
/// the row master of a summary task
pub const SUMMARY_MASTER: &str = "Gantt summary";
/// the link master
pub const LINK_MASTER: &str = "Gantt link";
/// the tick master (hidden)
pub const TICK_MASTER: &str = "Gantt tick";
/// the today line
pub const TODAY_MASTER: &str = "Gantt today";
/// the chart's structure at the last relink (signature)
pub const SIG: &str = "JFD_GSig";
/// a row's number (1 ..)
pub const INDEX: &str = "JFD_GIndex";
/// a row's outline level (0 ..)
pub const LEVEL: &str = "JFD_GLevel";
/// a row's kind (TaskKind::code)
pub const KIND: &str = "JFD_GKind";
/// a task's planned start (the start without predecessors)
pub const PLAN: &str = "JFD_GPlan";
/// marks a link (1)
pub const LINK: &str = "JFD_GLink";
/// marks a today line (1)
pub const TODAY: &str = "JFD_GToday";
/// a tick's band (0 the upper, 1 the lower)
pub const TICK_BAND: &str = "JFD_TickBand";
/// the number of the table's columns: No., name, start, finish, duration, complete, resources
pub const COLUMNS: usize = 7;

// the chart's cells a row mirrors
const MIRROR: [&str; 24] = [
    "JFD_GStart", "JFD_GEnd", "JFD_GDayW", "JFD_GE", "JFD_GK", "JFD_GRowH", "JFD_GW1", "JFD_GW2", "JFD_GW3", "JFD_GW4", "JFD_GW5", "JFD_GW6", "JFD_GW7", "JFD_GX1", "JFD_GX2",
    "JFD_GX3", "JFD_GX4", "JFD_GX5", "JFD_GX6", "JFD_GX7", "JFD_GX8", "JFD_GDateMask", "JFD_GDay1", "JFD_GDays",
];

const MAX_TICKS: usize = 400;

fn modulus(a: f64, b: f64) -> f64 {
    a - b * math::floor(a / b)
}

// ---------------------------------------------------------------- working days

/// a working week: `days` days (1 .. 7) from weekday `first` (1 Monday .. 7 Sunday, as Visio's
/// WEEKDAY counts)
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Week {
    /// the first working weekday, 1 Monday .. 7 Sunday
    pub first: u32,
    /// the number of working days, 1 .. 7
    pub days: u32,
}

impl Week {
    /// Monday to Friday
    pub const MON_FRI: Week = Week { first: 1, days: 5 };

    fn e(self) -> f64 {
        f64::from(self.first.clamp(1, 7) + 1)
    }

    fn k(self) -> f64 {
        f64::from(self.days.clamp(1, 7))
    }

    /// the working days up to day `x` (counted from a fixed day; differences are what count)
    pub fn count(self, x: f64) -> f64 {
        let (e, k) = (self.e(), self.k());
        let x = math::floor(x);
        k * math::floor((x - e) / 7.0) + (modulus(x - e, 7.0) + 1.0).min(k)
    }

    /// the `g`-th working day (count's inverse on working days)
    pub fn nth(self, g: f64) -> f64 {
        let (e, k) = (self.e(), self.k());
        let g = math::floor(g);
        e + 7.0 * math::floor((g - 1.0) / k) + modulus(g - 1.0, k)
    }

    /// whether day `x` is a working day
    pub fn is_working(self, x: f64) -> bool {
        modulus(math::floor(x) - self.e(), 7.0) < self.k()
    }

    /// the working days from `start` to `finish`, both counted
    pub fn working_days(self, start: f64, finish: f64) -> f64 {
        self.count(finish) - self.count(start - 1.0)
    }

    /// the last day of a task that starts on `start` and takes `days` working days (at least one)
    pub fn finish_of(self, start: f64, days: f64) -> f64 {
        self.nth(self.count(start - 1.0) + days.max(1.0))
    }

    /// the first working day after `finish`
    pub fn next_after(self, finish: f64) -> f64 {
        self.nth(self.count(finish) + 1.0)
    }

    /// the first working day on or after `x`
    pub fn on_or_after(self, x: f64) -> f64 {
        self.nth(self.count(x - 1.0) + 1.0)
    }
}

/// count(x) as a formula of the row cells User.JFD_GE and User.JFD_GK (as the masters write it)
pub fn formula_count(x: &str) -> String {
    format!("User.JFD_GK*INT(({x}-User.JFD_GE)/7)+MIN(MODULUS({x}-User.JFD_GE,7)+1,User.JFD_GK)")
}

/// nth(g) as a formula of the row cells User.JFD_GE and User.JFD_GK
pub fn formula_nth(g: &str) -> String {
    format!("User.JFD_GE+7*INT(({g}-1)/User.JFD_GK)+MODULUS({g}-1,User.JFD_GK)")
}

// ---------------------------------------------------------------- reading

/// what a row is
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum TaskKind {
    /// a task with a duration (0)
    Task,
    /// a date without duration (1)
    Milestone,
    /// a row whose dates come from the indented rows below it (2)
    Summary,
}

impl TaskKind {
    /// the code in User.JFD_GKind
    pub fn code(self) -> f64 {
        match self {
            TaskKind::Task => 0.0,
            TaskKind::Milestone => 1.0,
            TaskKind::Summary => 2.0,
        }
    }

    /// the kind of a code
    pub fn of(x: f64) -> TaskKind {
        match x as i64 {
            1 => TaskKind::Milestone,
            2 => TaskKind::Summary,
            _ => TaskKind::Task,
        }
    }

    /// the master a new row of this kind is made of
    pub fn master(self) -> &'static str {
        match self {
            TaskKind::Task => TASK_MASTER,
            TaskKind::Milestone => MILESTONE_MASTER,
            TaskKind::Summary => SUMMARY_MASTER,
        }
    }
}

/// whether `s` is a Gantt chart
pub fn is_chart(doc: &Document, s: ShapeRef) -> bool {
    user_num(doc, s, CHART).is_some_and(|x| x == 1.0)
}

/// whether `s` is a task row (in a chart or loose)
pub fn is_task(doc: &Document, s: ShapeRef) -> bool {
    user_num(doc, s, KIND).is_some() && user_num(doc, s, INDEX).is_some()
}

/// whether `s` is a link
pub fn is_link(doc: &Document, s: ShapeRef) -> bool {
    user_num(doc, s, LINK).is_some_and(|x| x == 1.0)
}

/// the chart a member (a row, a link, a tick, the today line) belongs to
pub fn chart_of(doc: &Document, s: ShapeRef) -> Option<ShapeRef> {
    if is_chart(doc, s) {
        return Some(s);
    }
    doc.shape(s).and_then(|x| x.parent()).filter(|&p| is_chart(doc, p))
}

/// the task rows of a chart in the order of their numbers
pub fn rows(doc: &Document, chart: ShapeRef) -> Vec<ShapeRef> {
    let Some(sh) = doc.shape(chart) else { return Vec::new() };
    let mut v: Vec<(f64, ShapeRef)> = sh.children().filter(|&c| is_task(doc, c)).map(|c| (user_num(doc, c, INDEX).unwrap_or(0.0), c)).collect();
    v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(core::cmp::Ordering::Equal));
    v.into_iter().map(|x| x.1).collect()
}

/// a link of a chart: the link shape, the predecessor's row and the successor's row
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Link {
    /// the link shape
    pub shape: ShapeRef,
    /// the row whose bar end it leaves
    pub from: ShapeRef,
    /// the row whose bar start it reaches
    pub to: ShapeRef,
}

fn target_shape(t: Target) -> Option<ShapeRef> {
    match t {
        Target::Point { shape, .. } => Some(shape),
        Target::Shape(s) => Some(s),
        Target::None => None,
    }
}

/// the links of a chart whose both ends are glued to rows
pub fn links(doc: &Document, chart: ShapeRef) -> Vec<Link> {
    let Some(sh) = doc.shape(chart) else { return Vec::new() };
    sh.children()
        .filter(|&c| is_link(doc, c))
        .filter_map(|c| {
            let [b, e] = glue::glued(doc, c);
            let (from, to) = (target_shape(b)?, target_shape(e)?);
            (is_task(doc, from) && is_task(doc, to) && from != to).then_some(Link { shape: c, from, to })
        })
        .collect()
}

/// the rows linked into `row` (its predecessors)
pub fn predecessors(doc: &Document, row: ShapeRef) -> Vec<ShapeRef> {
    let Some(chart) = chart_of(doc, row) else { return Vec::new() };
    links(doc, chart).into_iter().filter(|l| l.to == row).map(|l| l.from).collect()
}

fn prop_addr(doc: &Document, name: &str) -> Option<CellAddr> {
    let st = doc.strings();
    Some(CellAddr::row(SecKey::one(st.get("Property")?), RowKey::Named(st.get(name)?), st.get("Value")?))
}

fn prop_num(doc: &Document, s: ShapeRef, name: &str) -> Option<f64> {
    let a = prop_addr(doc, name)?;
    doc.resolve(SheetRef::Shape(s), &a).num()
}

fn prop_text(doc: &Document, s: ShapeRef, name: &str) -> String {
    let Some(a) = prop_addr(doc, name) else { return String::new() };
    match doc.resolve(SheetRef::Shape(s), &a).value() {
        Value::Text(t) => String::from(doc.str(t)),
        Value::Num(x) => format!("{x}"),
        Value::Absent => String::new(),
    }
}

/// what a task row says
#[derive(Clone, PartialEq, Debug)]
pub struct Task {
    /// the row
    pub row: ShapeRef,
    /// its number (1 ..)
    pub index: u32,
    /// its outline level (0 ..)
    pub level: u32,
    /// task, milestone or summary
    pub kind: TaskKind,
    /// Prop.Name
    pub name: String,
    /// the first day (a plain day number)
    pub start: f64,
    /// the last day
    pub finish: f64,
    /// working days
    pub duration: f64,
    /// percent done, 0 .. 100
    pub complete: f64,
    /// Prop.Resources
    pub resources: String,
}

/// a task row's data
pub fn task(doc: &Document, row: ShapeRef) -> Option<Task> {
    if !is_task(doc, row) {
        return None;
    }
    Some(Task {
        row,
        index: user_num(doc, row, INDEX).unwrap_or(0.0).max(0.0) as u32,
        level: user_num(doc, row, LEVEL).unwrap_or(0.0).max(0.0) as u32,
        kind: TaskKind::of(user_num(doc, row, KIND).unwrap_or(0.0)),
        name: prop_text(doc, row, "Name"),
        start: math::floor(prop_num(doc, row, "Start").unwrap_or(0.0)),
        finish: math::floor(prop_num(doc, row, "Finish").unwrap_or(0.0)),
        duration: prop_num(doc, row, "Duration").unwrap_or(0.0),
        complete: prop_num(doc, row, "Complete").unwrap_or(0.0),
        resources: prop_text(doc, row, "Resources"),
    })
}

/// the tasks of a chart in their order
pub fn tasks(doc: &Document, chart: ShapeRef) -> Vec<Task> {
    rows(doc, chart).into_iter().filter_map(|r| task(doc, r)).collect()
}

// ---------------------------------------------------------------- configuring

/// a chart's scale, working week and table
#[derive(Clone, PartialEq, Debug)]
pub struct Config {
    /// the first day of the scale (a plain day number)
    pub start: f64,
    /// the day after the scale's last day
    pub end: f64,
    /// the upper band's unit
    pub major: Scale,
    /// the lower band's unit
    pub minor: Scale,
    /// the length of a day on the page (inches)
    pub day_width: f64,
    /// the working week
    pub week: Week,
    /// the widths of the table's columns (inches; 0: hidden)
    pub widths: [f64; COLUMNS],
    /// the height of a row (inches)
    pub row_height: f64,
    /// the height of the header (inches)
    pub head_height: f64,
}

fn n(doc: &Document, s: ShapeRef, name: &str) -> f64 {
    user_num(doc, s, name).unwrap_or(0.0)
}

/// a chart's configuration as its cells hold it
pub fn config(doc: &Document, chart: ShapeRef) -> Option<Config> {
    if !is_chart(doc, chart) {
        return None;
    }
    let mut widths = [0.0; COLUMNS];
    for (i, w) in widths.iter_mut().enumerate() {
        *w = n(doc, chart, &format!("JFD_GW{}", i + 1));
    }
    Some(Config {
        start: n(doc, chart, "JFD_GStart"),
        end: n(doc, chart, "JFD_GEnd"),
        major: Scale::of_code(n(doc, chart, "JFD_GMajor")),
        minor: Scale::of_code(n(doc, chart, "JFD_GMinor")),
        day_width: n(doc, chart, "JFD_GDayW"),
        week: Week { first: n(doc, chart, "JFD_GWFirst").clamp(1.0, 7.0) as u32, days: n(doc, chart, "JFD_GWDays").clamp(1.0, 7.0) as u32 },
        widths,
        row_height: n(doc, chart, "JFD_GRowH"),
        head_height: n(doc, chart, "JFD_GHeadH"),
    })
}

fn set_num(tx: &mut Transaction, s: ShapeRef, name: &str, v: f64, unit: Option<Unit>) -> Result<(), EditError> {
    tx.set_user(SheetRef::Shape(s), name, Value::Num(v), unit)
}

fn set_f(tx: &mut Transaction, s: ShapeRef, name: &str, f: &str) -> Result<(), EditError> {
    tx.set_user_formula(SheetRef::Shape(s), name, f)
}

fn set_single(tx: &mut Transaction, s: ShapeRef, cell: &str, f: &str) -> Result<(), EditError> {
    let c = tx.intern(cell);
    tx.force_formula(SheetRef::Shape(s), &CellAddr::single(c), f)
}

fn set_prop(tx: &mut Transaction, s: ShapeRef, name: &str, f: &str) -> Result<(), EditError> {
    let a = tx.named("Property", name, "Value");
    if has_formula(tx, s, &a, f) {
        return Ok(());
    }
    tx.force_formula(SheetRef::Shape(s), &a, f)
}

// whether the cell's own formula is `f` already (relink writes only what changed: an edit after
// which nothing moved stays without new formulas)
fn has_formula(tx: &Transaction, s: ShapeRef, a: &CellAddr, f: &str) -> bool {
    match tx.doc().resolve(SheetRef::Shape(s), a).formula() {
        crate::Formula::Expr(x) => tx.doc().str(x) == f,
        _ => false,
    }
}

fn set_prop_value(tx: &mut Transaction, s: ShapeRef, name: &str, v: Value, unit: Option<Unit>) -> Result<(), EditError> {
    let a = tx.named("Property", name, "Value");
    tx.force_constant(SheetRef::Shape(s), &a, v, unit)
}

fn inherit_prop(tx: &mut Transaction, s: ShapeRef, name: &str) -> Result<(), EditError> {
    let a = tx.named("Property", name, "Value");
    tx.inherit_cell(SheetRef::Shape(s), &a)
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

fn recalc(tx: &mut Transaction, eng: &mut Engine, shapes: &[ShapeRef]) -> Result<(), EditError> {
    let mut sheets = Vec::new();
    for &s in shapes {
        sheets.extend(tree(tx.doc(), s));
    }
    eng.recalc(tx, &sheets)?;
    Ok(())
}

fn id_of(doc: &Document, s: ShapeRef) -> Result<u32, EditError> {
    doc.shape(s).map(|x| x.id()).ok_or(EditError::NoShape)
}

/// Gantt-Optionen: the cells of `cfg` written, the scale laid out anew, the rows recalculated
pub fn configure(tx: &mut Transaction, eng: &mut Engine, chart: ShapeRef, cfg: &Config) -> Result<(), EditError> {
    if !is_chart(tx.doc(), chart) || !(cfg.start.is_finite() && cfg.end.is_finite()) || cfg.end - cfg.start < 1.0 || cfg.day_width <= 0.0 {
        return Err(EditError::Invalid);
    }
    set_num(tx, chart, "JFD_GStart", math::floor(cfg.start), None)?;
    set_num(tx, chart, "JFD_GEnd", math::floor(cfg.end), None)?;
    set_num(tx, chart, "JFD_GMajor", cfg.major.code(), None)?;
    set_num(tx, chart, "JFD_GMinor", cfg.minor.code(), None)?;
    set_num(tx, chart, "JFD_GDayW", cfg.day_width, Some(Unit::Millimeters))?;
    set_num(tx, chart, "JFD_GWFirst", f64::from(cfg.week.first.clamp(1, 7)), None)?;
    set_num(tx, chart, "JFD_GWDays", f64::from(cfg.week.days.clamp(1, 7)), None)?;
    for (i, w) in cfg.widths.iter().enumerate() {
        set_num(tx, chart, &format!("JFD_GW{}", i + 1), w.max(0.0), Some(Unit::Millimeters))?;
    }
    if cfg.row_height > 0.0 {
        set_num(tx, chart, "JFD_GRowH", cfg.row_height, Some(Unit::Millimeters))?;
    }
    if cfg.head_height > 0.0 {
        set_num(tx, chart, "JFD_GHeadH", cfg.head_height, Some(Unit::Millimeters))?;
    }
    recalc(tx, eng, &[chart])?;
    relayout_scale(tx, eng, chart)?;
    relink(tx, eng, chart)
}

/// a scale for tasks from `first` to `last` (plain day numbers): the scale's first and end day, the
/// units and the length of a day, so that the chart's time part is about `width` inches wide
pub fn suggest(first: f64, last: f64, width: f64) -> (f64, f64, Scale, Scale, f64) {
    let (a, b) = if last < first { (last, first) } else { (first, last) };
    let span = (b - a).max(1.0) + 1.0;
    let (major, minor) = if span <= 21.0 {
        (Scale::Weeks, Scale::Days)
    } else if span <= 120.0 {
        (Scale::Months, Scale::Weeks)
    } else if span <= 400.0 {
        (Scale::Quarters, Scale::Months)
    } else {
        (Scale::Years, Scale::Quarters)
    };
    // from the start of the lower band's period before the first task to a week after the last
    let start = period_start(a - 2.0, minor, 1);
    let end = step(period_start(b + 3.0, minor, 1), minor);
    let day = (width / (end - start)).max(0.2 / 25.4);
    (start, end, major, minor, day)
}

// ---------------------------------------------------------------- rows

/// a row to make (insert_task, import)
#[derive(Clone, PartialEq, Debug)]
pub struct TaskSpec {
    /// Prop.Name
    pub name: String,
    /// task or milestone (a summary row becomes one by its children)
    pub kind: TaskKind,
    /// the planned first day (a plain day number; moved onto a working day)
    pub start: f64,
    /// working days (a milestone: 0)
    pub duration: f64,
    /// percent done
    pub complete: f64,
    /// outline level
    pub level: u32,
    /// Prop.Resources
    pub resources: String,
    /// import: the positions (0 ..) of the predecessors among the specs
    pub preds: Vec<usize>,
}

impl TaskSpec {
    /// a task named `name` from `start` taking `duration` working days
    pub fn task(name: &str, start: f64, duration: f64) -> TaskSpec {
        TaskSpec { name: String::from(name), kind: TaskKind::Task, start, duration, complete: 0.0, level: 0, resources: String::new(), preds: Vec::new() }
    }

    /// a milestone
    pub fn milestone(name: &str, date: f64) -> TaskSpec {
        TaskSpec { kind: TaskKind::Milestone, duration: 0.0, ..TaskSpec::task(name, date, 0.0) }
    }
}

fn master(doc: &Document, name_u: &str) -> Result<MasterRef, EditError> {
    doc.master_by_name_u(name_u).ok_or(EditError::Invalid)
}

fn page_of(s: ShapeRef) -> Result<crate::document::PageRef, EditError> {
    match s.owner {
        Owner::Page(p) => Ok(p),
        _ => Err(EditError::Invalid),
    }
}

// the formulas that put row `r` into chart `chart` (its number set already)
fn attach_row(tx: &mut Transaction, chart: ShapeRef, r: ShapeRef) -> Result<(), EditError> {
    let cid = id_of(tx.doc(), chart)?;
    let c = |x: &str| format!("Sheet.{cid}!{x}");
    for m in MIRROR {
        set_f(tx, r, m, &c(&format!("User.{m}")))?;
    }
    set_single(tx, r, "Width", &format!("GUARD({})", c("Width")))?;
    set_single(tx, r, "Height", &format!("GUARD({})", c("User.JFD_GRowH")))?;
    set_single(tx, r, "PinX", &format!("GUARD({}*0.5)", c("Width")))?;
    set_single(tx, r, "PinY", &format!("GUARD({}-{}-(User.{INDEX}-0.5)*{})", c("Height"), c("User.JFD_GHeadH"), c("User.JFD_GRowH")))?;
    set_single(tx, r, "LocPinX", "GUARD(Width*0.5)")?;
    set_single(tx, r, "LocPinY", "GUARD(Height*0.5)")?;
    set_single(tx, r, "Angle", "GUARD(0 deg)")
}

// a new row of `spec` (not yet numbered) in the chart -> the row
fn make_row(tx: &mut Transaction, eng: &mut Engine, chart: ShapeRef, spec: &TaskSpec, index: u32, lang: usize) -> Result<ShapeRef, EditError> {
    let page = page_of(chart)?;
    let m = master(tx.doc(), spec.kind.master())?;
    let f = ops::frame(tx.doc(), chart);
    let at = f.centre();
    let r = instance::place(tx, page, m, at[0], at[1], lang)?;
    crate::groups::add_to_group(tx, eng, chart, &[r])?;
    set_num(tx, r, INDEX, f64::from(index), None)?;
    set_num(tx, r, LEVEL, f64::from(spec.level), None)?;
    set_num(tx, r, KIND, spec.kind.code(), None)?;
    attach_row(tx, chart, r)?;
    let name = tx.intern(&spec.name);
    set_prop_value(tx, r, "Name", Value::Text(name), Some(Unit::Str))?;
    let week = config(tx.doc(), chart).map_or(Week::MON_FRI, |c| c.week);
    let start = if spec.kind == TaskKind::Milestone { math::floor(spec.start) } else { week.on_or_after(spec.start) };
    set_num(tx, r, PLAN, start, None)?;
    if spec.kind != TaskKind::Milestone {
        set_prop_value(tx, r, "Duration", Value::Num(math::round(spec.duration.max(1.0))), None)?;
    }
    set_prop_value(tx, r, "Complete", Value::Num(spec.complete.clamp(0.0, 100.0)), None)?;
    if !spec.resources.is_empty() {
        let t = tx.intern(&spec.resources);
        set_prop_value(tx, r, "Resources", Value::Text(t), Some(Unit::Str))?;
    }
    Ok(r)
}

// the chart's number of rows and the rows' numbers in this order
fn renumber(tx: &mut Transaction, chart: ShapeRef, order: &[ShapeRef]) -> Result<(), EditError> {
    for (i, &r) in order.iter().enumerate() {
        if user_num(tx.doc(), r, INDEX) != Some((i + 1) as f64) {
            set_num(tx, r, INDEX, (i + 1) as f64, None)?;
        }
    }
    set_num(tx, chart, "JFD_GRows", order.len() as f64, None)
}

/// Vorgang einfügen: a row of `spec` at position `at` (0 = first; past the end: last), numbered
/// in, the chart one row higher -> the row
pub fn insert_task(tx: &mut Transaction, eng: &mut Engine, chart: ShapeRef, at: usize, spec: &TaskSpec, lang: usize) -> Result<ShapeRef, EditError> {
    if !is_chart(tx.doc(), chart) {
        return Err(EditError::Invalid);
    }
    let mut order = rows(tx.doc(), chart);
    let at = at.min(order.len());
    // the chart grows first, so that the new member lies inside it
    set_num(tx, chart, "JFD_GRows", (order.len() + 1) as f64, None)?;
    recalc(tx, eng, &[chart])?;
    let r = make_row(tx, eng, chart, spec, (at + 1) as u32, lang)?;
    order.insert(at, r);
    renumber(tx, chart, &order)?;
    relayout_scale(tx, eng, chart)?;
    relink(tx, eng, chart)?;
    Ok(r)
}

/// rows of `specs` appended in order, their links (TaskSpec::preds) made -> the rows
pub fn import(tx: &mut Transaction, eng: &mut Engine, chart: ShapeRef, specs: &[TaskSpec], lang: usize) -> Result<Vec<ShapeRef>, EditError> {
    if !is_chart(tx.doc(), chart) {
        return Err(EditError::Invalid);
    }
    let mut order = rows(tx.doc(), chart);
    set_num(tx, chart, "JFD_GRows", (order.len() + specs.len()) as f64, None)?;
    recalc(tx, eng, &[chart])?;
    let mut made = Vec::new();
    let mut prev_level: Option<u32> = order.last().and_then(|&r| user_num(tx.doc(), r, LEVEL)).map(|x| x as u32);
    for spec in specs {
        let mut s = spec.clone();
        s.level = s.level.min(prev_level.map_or(0, |l| l + 1));
        prev_level = Some(s.level);
        let r = make_row(tx, eng, chart, &s, (order.len() + 1) as u32, lang)?;
        order.push(r);
        made.push(r);
    }
    renumber(tx, chart, &order)?;
    relayout_scale(tx, eng, chart)?;
    relink(tx, eng, chart)?;
    for (i, spec) in specs.iter().enumerate() {
        for &p in &spec.preds {
            if p < made.len() && p != i {
                link_rows(tx, eng, chart, made[p], made[i])?;
            }
        }
    }
    relink(tx, eng, chart)?;
    Ok(made)
}

/// loose task rows lying on the chart (a template's starter places them so) made its rows: in the
/// order of their places from the top, each one's name (with its translations, the User.JFD_Tr...
/// cells), plan, duration, progress, level and resources taken over, its predecessors from
/// User.JFD_GPreds ("1;2": numbers among these rows); the loose shapes deleted, the scale laid
/// out over the tasks (140 mm) -> the new rows
pub fn adopt(tx: &mut Transaction, eng: &mut Engine, chart: ShapeRef, lang: usize) -> Result<Vec<ShapeRef>, EditError> {
    let doc = tx.doc();
    let f = ops::frame(doc, chart);
    let mut loose: Vec<(f64, ShapeRef)> = doc
        .top_shapes(chart.owner)
        .filter(|&s| s != chart && is_task(doc, s))
        .filter_map(|s| {
            let p = ops::frame(doc, s).centre();
            let l = f.local(p)?;
            (l[0] >= 0.0 && l[0] <= f.w && l[1] <= f.h).then_some((p[1], s))
        })
        .collect();
    loose.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(core::cmp::Ordering::Equal));
    let mut specs = Vec::new();
    let mut tr: Vec<Vec<(String, String)>> = Vec::new();
    for &(_, s) in &loose {
        let kind = base_kind(doc, s);
        let mut spec = TaskSpec {
            name: prop_text(doc, s, "Name"),
            kind,
            start: user_num(doc, s, PLAN).unwrap_or(0.0),
            duration: prop_num(doc, s, "Duration").unwrap_or(1.0),
            complete: prop_num(doc, s, "Complete").unwrap_or(0.0),
            level: user_num(doc, s, LEVEL).unwrap_or(0.0).max(0.0) as u32,
            resources: prop_text(doc, s, "Resources"),
            preds: Vec::new(),
        };
        if let Some(p) = user_text(doc, s, "JFD_GPreds") {
            spec.preds = p.split([';', ',']).filter_map(|x| x.trim().parse::<usize>().ok()).filter(|&k| k >= 1).map(|k| k - 1).collect();
        }
        specs.push(spec);
        // the translated cells (User.JFD_Tr1 ...) go along with the row
        let mut cells = Vec::new();
        let st = doc.strings();
        if let (Some(u), Some(v)) = (st.get("User"), st.get("Value")) {
            if let Some(sec) = doc.sheet(SheetRef::Shape(s)).and_then(|sh| sh.section(SecKey::one(u))) {
                for row in sec.rows.iter() {
                    if let RowKey::Named(n) = row.key {
                        let name = doc.str(n);
                        if name.starts_with("JFD_Tr") {
                            if let Value::Text(t) = doc.resolve(SheetRef::Shape(s), &CellAddr::row(SecKey::one(u), RowKey::Named(n), v)).value() {
                                cells.push((String::from(name), String::from(doc.str(t))));
                            }
                        }
                    }
                }
            }
        }
        tr.push(cells);
    }
    if specs.is_empty() {
        return Ok(Vec::new());
    }
    let gone: Vec<ShapeRef> = loose.iter().map(|x| x.1).collect();
    tx.delete_shapes(&gone)?;
    let made = import(tx, eng, chart, &specs, lang)?;
    // the scale over the tasks as their links put them, 140 mm wide
    if let (Some((a, z)), Some(mut cfg)) = (span(tx.doc(), chart), config(tx.doc(), chart)) {
        (cfg.start, cfg.end, cfg.major, cfg.minor, cfg.day_width) = suggest(a, z, 140.0 / 25.4);
        configure(tx, eng, chart, &cfg)?;
    }
    for (r, cells) in made.iter().zip(tr) {
        for (n, t) in cells {
            let v = tx.intern(&t);
            tx.set_user(SheetRef::Shape(*r), &n, Value::Text(v), Some(Unit::Str))?;
        }
    }
    Ok(made)
}

/// Vorgang löschen: rows (and the links at them) deleted, the rest numbered anew
pub fn delete_tasks(tx: &mut Transaction, eng: &mut Engine, chart: ShapeRef, gone: &[ShapeRef]) -> Result<(), EditError> {
    let doc = tx.doc();
    let mut del: Vec<ShapeRef> = gone.iter().copied().filter(|&r| is_task(doc, r) && chart_of(doc, r) == Some(chart)).collect();
    if del.is_empty() {
        return Ok(());
    }
    for l in links(doc, chart) {
        if del.contains(&l.from) || del.contains(&l.to) {
            del.push(l.shape);
        }
    }
    // links glued to nothing any more go too
    tx.delete_shapes(&del)?;
    let order = rows(tx.doc(), chart);
    renumber(tx, chart, &order)?;
    normalize_levels(tx, &order)?;
    relink(tx, eng, chart)
}

fn normalize_levels(tx: &mut Transaction, order: &[ShapeRef]) -> Result<(), EditError> {
    let mut prev: Option<u32> = None;
    for &r in order {
        let l = user_num(tx.doc(), r, LEVEL).unwrap_or(0.0).max(0.0) as u32;
        let ok = l.min(prev.map_or(0, |p| p + 1));
        if ok != l {
            set_num(tx, r, LEVEL, f64::from(ok), None)?;
        }
        prev = Some(ok);
    }
    Ok(())
}

/// Einzug vergrößern / verkleinern: a row's outline level (at most one deeper than the row above;
/// the rows below that hung under it move with it)
pub fn set_level(tx: &mut Transaction, eng: &mut Engine, row: ShapeRef, level: u32) -> Result<(), EditError> {
    let chart = chart_of(tx.doc(), row).ok_or(EditError::Invalid)?;
    let order = rows(tx.doc(), chart);
    let i = order.iter().position(|&r| r == row).ok_or(EditError::Invalid)?;
    let lv = |doc: &Document, r: ShapeRef| user_num(doc, r, LEVEL).unwrap_or(0.0).max(0.0) as i64;
    let old = lv(tx.doc(), row);
    let max = if i == 0 { 0 } else { lv(tx.doc(), order[i - 1]) + 1 };
    let new = i64::from(level).min(max).max(0);
    if new == old {
        return Ok(());
    }
    let delta = new - old;
    set_num(tx, row, LEVEL, new as f64, None)?;
    for &r in &order[i + 1..] {
        let l = lv(tx.doc(), r);
        if l <= old {
            break;
        }
        set_num(tx, r, LEVEL, (l + delta).max(0) as f64, None)?;
    }
    normalize_levels(tx, &order)?;
    relink(tx, eng, chart)
}

/// what set_task changes (None: unchanged)
#[derive(Clone, Default, PartialEq, Debug)]
pub struct TaskEdit {
    /// Prop.Name
    pub name: Option<String>,
    /// the planned start
    pub start: Option<f64>,
    /// the duration in working days
    pub duration: Option<f64>,
    /// the last day (sets the duration)
    pub finish: Option<f64>,
    /// percent done
    pub complete: Option<f64>,
    /// Prop.Resources
    pub resources: Option<String>,
}

/// a row's data changed; a summary row keeps the dates of its children
pub fn set_task(tx: &mut Transaction, eng: &mut Engine, row: ShapeRef, e: &TaskEdit) -> Result<(), EditError> {
    let t = task(tx.doc(), row).ok_or(EditError::Invalid)?;
    let week = chart_of(tx.doc(), row).and_then(|c| config(tx.doc(), c)).map_or(Week::MON_FRI, |c| c.week);
    if let Some(name) = &e.name {
        let s = tx.intern(name);
        set_prop_value(tx, row, "Name", Value::Text(s), Some(Unit::Str))?;
    }
    if let Some(r) = &e.resources {
        let s = tx.intern(r);
        set_prop_value(tx, row, "Resources", Value::Text(s), Some(Unit::Str))?;
    }
    if let Some(c) = e.complete {
        if t.kind != TaskKind::Summary {
            set_prop_value(tx, row, "Complete", Value::Num(c.clamp(0.0, 100.0)), None)?;
        }
    }
    if t.kind != TaskKind::Summary {
        let start = match e.start {
            Some(s) if t.kind == TaskKind::Milestone => math::floor(s),
            Some(s) => week.on_or_after(s),
            None => t.start,
        };
        if e.start.is_some() {
            set_num(tx, row, PLAN, start, None)?;
        }
        if t.kind == TaskKind::Task {
            let d = match (e.duration, e.finish) {
                (Some(d), _) => Some(d),
                (None, Some(f)) => Some(week.working_days(start, f)),
                _ => None,
            };
            if let Some(d) = d {
                set_prop_value(tx, row, "Duration", Value::Num(math::round(d.max(1.0))), None)?;
            }
        }
    }
    recalc(tx, eng, &[row])?;
    if let Some(chart) = chart_of(tx.doc(), row) {
        follow(tx, eng, chart)?;
    }
    Ok(())
}

// ---------------------------------------------------------------- links

fn link_rows(tx: &mut Transaction, eng: &mut Engine, chart: ShapeRef, from: ShapeRef, to: ShapeRef) -> Result<ShapeRef, EditError> {
    if let Some(l) = links(tx.doc(), chart).into_iter().find(|l| l.from == from && l.to == to) {
        return Ok(l.shape);
    }
    let page = page_of(chart)?;
    let m = master(tx.doc(), LINK_MASTER)?;
    let at = ops::frame(tx.doc(), chart).centre();
    let s = instance::place(tx, page, m, at[0], at[1], 0)?;
    crate::groups::add_to_group(tx, eng, chart, &[s])?;
    let pts_from = glue::connection_points(tx.doc(), from);
    let pts_to = glue::connection_points(tx.doc(), to);
    let (Some(pb), Some(pe)) = (pts_from.get(1).copied(), pts_to.first().copied()) else { return Err(EditError::Invalid) };
    glue::glue(tx, eng, s, End::Begin, pb.at, Target::Point { shape: from, row: pb.row })?;
    glue::glue(tx, eng, s, End::End, pe.at, Target::Point { shape: to, row: pe.row })?;
    Ok(s)
}

/// Vorgänge verknüpfen: a link from the end of `from` to the start of `to` (both rows of one
/// chart; a link that would close a circle is refused) -> the link
pub fn link(tx: &mut Transaction, eng: &mut Engine, from: ShapeRef, to: ShapeRef) -> Result<ShapeRef, EditError> {
    let doc = tx.doc();
    let chart = chart_of(doc, from).ok_or(EditError::Invalid)?;
    if from == to || chart_of(doc, to) != Some(chart) || !is_task(doc, from) || !is_task(doc, to) || reaches(doc, chart, to, from) {
        return Err(EditError::Invalid);
    }
    let s = link_rows(tx, eng, chart, from, to)?;
    relink(tx, eng, chart)?;
    Ok(s)
}

// whether `to` follows `from` along the links
fn reaches(doc: &Document, chart: ShapeRef, from: ShapeRef, to: ShapeRef) -> bool {
    let ls = links(doc, chart);
    let mut seen = alloc::vec![from];
    let mut i = 0;
    while i < seen.len() {
        let c = seen[i];
        if c == to {
            return true;
        }
        for l in &ls {
            if l.from == c && !seen.contains(&l.to) {
                seen.push(l.to);
            }
        }
        i += 1;
    }
    false
}

/// Verknüpfung lösen: the links between `from` and `to` (either way) deleted
pub fn unlink(tx: &mut Transaction, eng: &mut Engine, from: ShapeRef, to: ShapeRef) -> Result<(), EditError> {
    let chart = chart_of(tx.doc(), from).ok_or(EditError::Invalid)?;
    let gone: Vec<ShapeRef> = links(tx.doc(), chart).into_iter().filter(|l| (l.from == from && l.to == to) || (l.from == to && l.to == from)).map(|l| l.shape).collect();
    if !gone.is_empty() {
        tx.delete_shapes(&gone)?;
    }
    relink(tx, eng, chart)
}

/// the formulas that follow the chart's structure written anew: every row's kind (a row with
/// indented rows below it is a summary), a summary row's dates from its children, a task's start
/// from its predecessors; then everything recalculated and the links following
pub fn relink(tx: &mut Transaction, eng: &mut Engine, chart: ShapeRef) -> Result<(), EditError> {
    let order = rows(tx.doc(), chart);
    let ls = links(tx.doc(), chart);
    let ids: Vec<u32> = order.iter().map(|&r| id_of(tx.doc(), r)).collect::<Result<_, _>>()?;
    let levels: Vec<i64> = order.iter().map(|&r| user_num(tx.doc(), r, LEVEL).unwrap_or(0.0) as i64).collect();
    for (i, &r) in order.iter().enumerate() {
        // the direct children: the rows below, one level deeper, until the level comes back
        let mut kids = Vec::new();
        for j in i + 1..order.len() {
            if levels[j] <= levels[i] {
                break;
            }
            if levels[j] == levels[i] + 1 {
                kids.push(ids[j]);
            }
        }
        let base = base_kind(tx.doc(), r);
        let set_kind = |tx: &mut Transaction, k: TaskKind| -> Result<(), EditError> {
            if user_num(tx.doc(), r, KIND) != Some(k.code()) {
                set_num(tx, r, KIND, k.code(), None)?;
            }
            Ok(())
        };
        if !kids.is_empty() {
            let list = |cell: &str| kids.iter().map(|id| format!("Sheet.{id}!{cell}")).collect::<Vec<_>>().join(",");
            set_kind(tx, TaskKind::Summary)?;
            set_prop(tx, r, "Start", &format!("GUARD(DATETIME(MIN({})))", list("User.JFD_GSn")))?;
            set_prop(tx, r, "Finish", &format!("GUARD(DATETIME(MAX({})))", list("User.JFD_GFn")))?;
            set_prop(tx, r, "Duration", &format!("GUARD({}-User.JFD_GS0)", formula_count("User.JFD_GFn")))?;
            let weighted = kids.iter().map(|id| format!("Sheet.{id}!Prop.Duration*Sheet.{id}!Prop.Complete")).collect::<Vec<_>>().join("+");
            let total = kids.iter().map(|id| format!("Sheet.{id}!Prop.Duration")).collect::<Vec<_>>().join("+");
            set_prop(tx, r, "Complete", &format!("GUARD(ROUND(({weighted})/MAX({total},1),0))"))?;
        } else {
            let was_summary = user_num(tx.doc(), r, KIND).map(TaskKind::of) == Some(TaskKind::Summary);
            set_kind(tx, base)?;
            if was_summary {
                for p in ["Finish", "Duration", "Complete"] {
                    inherit_prop(tx, r, p)?;
                }
                if base == TaskKind::Task && prop_num(tx.doc(), r, "Duration").is_none_or(|d| d < 1.0) {
                    set_prop_value(tx, r, "Duration", Value::Num(1.0), None)?;
                }
            }
            let preds: Vec<u32> = ls.iter().filter(|l| l.to == r).filter_map(|l| order.iter().position(|&x| x == l.from).map(|k| ids[k])).collect();
            if preds.is_empty() {
                set_prop(tx, r, "Start", &format!("DATETIME(SETATREF(User.{PLAN}))"))?;
            } else {
                let after = preds.iter().map(|id| format!("Sheet.{id}!User.JFD_GNext")).collect::<Vec<_>>().join(",");
                set_prop(tx, r, "Start", &format!("DATETIME(MAX(SETATREF(User.{PLAN}),{after}))"))?;
            }
        }
    }
    let sig = signature(tx.doc(), chart);
    if user_text(tx.doc(), chart, SIG).as_deref() != Some(sig.as_str()) {
        let t = tx.intern(&sig);
        tx.set_user(SheetRef::Shape(chart), SIG, Value::Text(t), Some(Unit::Str))?;
    }
    follow(tx, eng, chart)
}

/// the chart's structure as text: the rows in their order (ID, level, kind of master), the links
/// (from, to); relink keeps it in User.JFD_GSig, repair compares
pub fn signature(doc: &Document, chart: ShapeRef) -> String {
    let mut out = String::new();
    for r in rows(doc, chart) {
        let id = doc.shape(r).map_or(0, |s| s.id());
        let l = user_num(doc, r, LEVEL).unwrap_or(0.0);
        out.push_str(&format!("{id}:{l};"));
    }
    out.push('|');
    for l in links(doc, chart) {
        let (a, b) = (doc.shape(l.from).map_or(0, |s| s.id()), doc.shape(l.to).map_or(0, |s| s.id()));
        out.push_str(&format!("{a}>{b};"));
    }
    out
}

/// after the user deleted rows or links of a chart, or glued links anew: the dangling links
/// deleted, the rows numbered without gaps, the chart's height, and relink when the structure
/// changed -> whether it changed
pub fn repair(tx: &mut Transaction, eng: &mut Engine, chart: ShapeRef) -> Result<bool, EditError> {
    if !is_chart(tx.doc(), chart) {
        return Ok(false);
    }
    // links not glued to two rows of the chart go
    let ok: Vec<ShapeRef> = links(tx.doc(), chart).into_iter().map(|l| l.shape).collect();
    let dangling: Vec<ShapeRef> = tx.doc().shape(chart).map(|s| s.children().filter(|&c| is_link(tx.doc(), c) && !ok.contains(&c)).collect()).unwrap_or_default();
    if !dangling.is_empty() {
        tx.delete_shapes(&dangling)?;
    }
    let order = rows(tx.doc(), chart);
    let numbered = order.iter().enumerate().all(|(i, &r)| user_num(tx.doc(), r, INDEX) == Some((i + 1) as f64)) && user_num(tx.doc(), chart, "JFD_GRows") == Some(order.len() as f64);
    if !numbered {
        renumber(tx, chart, &order)?;
        normalize_levels(tx, &order)?;
    }
    if !numbered || user_text(tx.doc(), chart, SIG).as_deref() != Some(signature(tx.doc(), chart).as_str()) {
        relink(tx, eng, chart)?;
        return Ok(true);
    }
    Ok(false)
}

// the kind a row has without children: its master's (a summary master's rows are tasks)
fn base_kind(doc: &Document, r: ShapeRef) -> TaskKind {
    let nu = doc.master_of(r).map(|m| instance::MasterTexts::of(doc, m).name_u);
    if nu.as_deref() == Some(MILESTONE_MASTER) {
        TaskKind::Milestone
    } else {
        TaskKind::Task
    }
}

/// the chart's rows recalculated in their order (a row reads the rows above and its children
/// below), twice, then the links following their rows
pub fn follow(tx: &mut Transaction, eng: &mut Engine, chart: ShapeRef) -> Result<(), EditError> {
    recalc(tx, eng, &[chart])?;
    let order = rows(tx.doc(), chart);
    for _ in 0..2 {
        recalc(tx, eng, &order)?;
        let mut rev = order.clone();
        rev.reverse();
        recalc(tx, eng, &rev)?;
    }
    let ls: Vec<ShapeRef> = tx.doc().shape(chart).map(|s| s.children().filter(|&c| is_link(tx.doc(), c)).collect()).unwrap_or_default();
    if !ls.is_empty() {
        glue::update(tx, eng, &ls)?;
    }
    Ok(())
}

// ---------------------------------------------------------------- the scale

// the first day of the period of `scale` that day `x` falls into (weeks from weekday `first`)
fn period_start(x: f64, scale: Scale, first: u32) -> f64 {
    let (y, m, _, _, _, _, wd) = field::civil(x);
    let day = math::floor(x);
    match scale {
        Scale::Weeks => day - f64::from((wd + 7 - first % 7) % 7),
        Scale::Months => field::ole_days(y, m, 1, 0, 0, 0),
        Scale::Quarters => field::ole_days(y, (m - 1) / 3 * 3 + 1, 1, 0, 0, 0),
        Scale::Years => field::ole_days(y, 1, 1, 0, 0, 0),
        _ => day,
    }
}

// the start of the next period
fn step(x: f64, scale: Scale) -> f64 {
    let months = |k: i64| {
        let (y, m, _, _, _, _, _) = field::civil(x);
        let m0 = m as i64 - 1 + k;
        field::ole_days(y + m0.div_euclid(12), m0.rem_euclid(12) as u32 + 1, 1, 0, 0, 0)
    };
    match scale {
        Scale::Weeks => x + 7.0,
        Scale::Months => months(1),
        Scale::Quarters => months(3),
        Scale::Years => months(12),
        _ => x + 1.0,
    }
}

/// (JD51) Navigation › Zum Anfang, Zum Ende, Zum Vorgang: the scale moved so that it begins with the
/// period of its lower band that holds day `day`, its length in days kept
pub fn scroll_to(cfg: &Config, day: f64) -> Config {
    let len = (cfg.end - cfg.start).max(1.0);
    let start = period_start(day, cfg.minor, cfg.week.first);
    Config { start, end: start + len, ..cfg.clone() }
}

/// (JD51) Navigation › Zurück, Weiter: the scale moved by one period of its upper band, earlier
/// (`later` false) or later, its length in days kept; the start goes to the beginning of a period
pub fn scroll_by(cfg: &Config, later: bool) -> Config {
    let len = (cfg.end - cfg.start).max(1.0);
    let here = period_start(cfg.start, cfg.major, cfg.week.first);
    let start = if later { step(here, cfg.major) } else if here < cfg.start { here } else { period_start(here - 1.0, cfg.major, cfg.week.first) };
    Config { start, end: start + len, ..cfg.clone() }
}

/// (JD51) the widths of the table's columns a chart starts with (mm): No., name, start, finish,
/// duration, complete, resources (the last two hidden on a new chart)
pub const COLUMN_WIDTHS_MM: [f64; COLUMNS] = [8.0, 45.0, 17.0, 17.0, 15.0, 19.0, 25.0];

/// the periods of `scale` that meet the days `start` .. `end` (end excluded): (first day, first
/// day of the next)
pub fn periods(start: f64, end: f64, scale: Scale, first: u32) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    if !(start.is_finite() && end.is_finite()) || end <= start {
        return out;
    }
    let mut x = period_start(start, scale, first);
    while x < end && out.len() < MAX_TICKS {
        let nx = step(x, scale);
        out.push((x, nx));
        x = nx;
    }
    out
}

// the label of a tick of `scale` in band `band` as text (a formula; the chart is Sheet.cid); "" for
// a tick that shows its date (tick_picture)
fn label_formula(scale: Scale, band: u32, cid: u32) -> String {
    let d = "User.JFD_TickDate";
    if tick_picture(scale, band, cid).is_some() {
        return String::from("\"\"");
    }
    match (scale, band) {
        (Scale::Days, _) => format!("DAY({d})&\"\""),
        (Scale::Weeks, _) => format!("Sheet.{cid}!User.JFD_GWeek&\" \"&(INT((DAYOFYEAR({d}+3-MODULUS(WEEKDAY({d})-1,7))-1)/7)+1)"),
        (Scale::Quarters, 1) => format!("\"Q\"&INT((MONTH({d})-1)/3+1)"),
        (Scale::Quarters, _) => format!("\"Q\"&INT((MONTH({d})-1)/3+1)&\" \"&YEAR({d})"),
        _ => format!("YEAR({d})&\"\""),
    }
}

// the date picture of a tick that shows its date (a formula of the chart's short picture or a constant
// in quotes); None: the label is text (label_formula)
fn tick_picture(scale: Scale, band: u32, cid: u32) -> Option<String> {
    match (scale, band) {
        (Scale::Days, 1) => None,
        (Scale::Days, _) | (Scale::Weeks, 1) => Some(format!("Sheet.{cid}!User.JFD_GShortMask")),
        (Scale::Months, 1) => Some(String::from("\"MMM\"")),
        (Scale::Months, _) => Some(String::from("\"MMMM yyyy\"")),
        _ => None,
    }
}

// a tick's text field (row 0): a date field in picture `pic` (a formula), else the text label.  A date
// in a field, not FORMAT(): Visio formats a field itself, in its own language; FORMAT() with a date
// picture gives #VALUE! in a document whose language Visio leaves unset (DocLangID 4096), and its
// result kept in the file is in the language of whoever computed it last (measured in Visio 16).
// The pictures without braces: in such a document Visio shows nothing for one in braces
fn tick_field(tx: &mut Transaction, s: ShapeRef, pic: Option<&str>) -> Result<(), EditError> {
    let sheet = SheetRef::Shape(s);
    let at = |cell| CellAddr::row(SecKey::one(crate::names::FIELD), RowKey::Index(0), cell);
    match pic {
        Some(pic) => {
            tx.set_constant(sheet, &at(crate::names::VALUE), Value::Num(0.0), Some(Unit::Date))?;
            tx.set_formula(sheet, &at(crate::names::VALUE), "DATETIME(User.JFD_TickDate)")?;
            tx.set_formula(sheet, &at(crate::names::FORMAT), pic)?;
            tx.set_constant(sheet, &at(crate::names::TYPE), Value::Num(5.0), None)
        }
        None => {
            let empty = Value::Text(tx.intern(""));
            tx.set_constant(sheet, &at(crate::names::VALUE), empty, Some(Unit::Str))?;
            tx.set_formula(sheet, &at(crate::names::VALUE), "User.JFD_TickLabel")?;
            tx.set_string(sheet, &at(crate::names::FORMAT), "@")?;
            tx.set_constant(sheet, &at(crate::names::TYPE), Value::Num(0.0), None)
        }
    }
}

/// the ticks of the scale laid out anew: the old ones deleted, one per period of the upper and the
/// lower band (master TICK_MASTER; a document without it gets none), placed by their dates with
/// formulas (they follow the chart's dates in Visio too) -> the new ticks
pub fn relayout_scale(tx: &mut Transaction, eng: &mut Engine, chart: ShapeRef) -> Result<Vec<ShapeRef>, EditError> {
    let Some(cfg) = config(tx.doc(), chart) else { return Ok(Vec::new()) };
    let old: Vec<ShapeRef> = tx.doc().shape(chart).map(|s| s.children().filter(|&c| user_num(tx.doc(), c, TICK_BAND).is_some()).collect()).unwrap_or_default();
    if !old.is_empty() {
        tx.delete_shapes(&old)?;
    }
    let Some(m) = tx.doc().master_by_name_u(TICK_MASTER) else { return Ok(Vec::new()) };
    let page = page_of(chart)?;
    let cid = id_of(tx.doc(), chart)?;
    let at = ops::frame(tx.doc(), chart).centre();
    let mut made: Vec<(ShapeRef, u32, Scale, f64, f64)> = Vec::new();
    for (band, scale) in [(0u32, cfg.major), (1u32, cfg.minor)] {
        for (a, b) in periods(cfg.start, cfg.end, scale, cfg.week.first) {
            let s = instance::place(tx, page, m, at[0], at[1], 0)?;
            made.push((s, band, scale, a, b));
        }
    }
    if made.is_empty() {
        return Ok(Vec::new());
    }
    let shapes: Vec<ShapeRef> = made.iter().map(|x| x.0).collect();
    crate::groups::add_to_group(tx, eng, chart, &shapes)?;
    let c = |x: &str| format!("Sheet.{cid}!{x}");
    for &(s, band, scale, a, b) in &made {
        set_num(tx, s, "JFD_TickDate", a, None)?;
        set_num(tx, s, "JFD_TickEnd", b, None)?;
        set_num(tx, s, TICK_BAND, f64::from(band), None)?;
        set_num(tx, s, "JFD_TickShade", if band == 1 && scale == Scale::Days { 1.0 } else { 0.0 }, None)?;
        set_f(tx, s, "JFD_TickLabel", &label_formula(scale, band, cid))?;
        tick_field(tx, s, tick_picture(scale, band, cid).as_deref())?;
        set_f(tx, s, "JFD_GE", &c("User.JFD_GE"))?;
        set_f(tx, s, "JFD_GK", &c("User.JFD_GK"))?;
        let top = if band == 0 { "0.5" } else { "1" };
        set_f(tx, s, "JFD_GBodyH", &format!("{}-{}*{top}", c("Height"), c("User.JFD_GHeadH")))?;
        let x0 = format!("MAX(User.JFD_TickDate,{})", c("User.JFD_GStart"));
        let x1 = format!("MIN(User.JFD_TickEnd,{})", c("User.JFD_GEnd"));
        set_single(tx, s, "PinX", &format!("GUARD({}+(({x0}+{x1})*0.5-{})*{})", c("User.JFD_GX8"), c("User.JFD_GStart"), c("User.JFD_GDayW")))?;
        set_single(tx, s, "Width", &format!("GUARD(MAX({x1}-{x0},0)*{})", c("User.JFD_GDayW")))?;
        let y = if band == 0 { "0.25" } else { "0.75" };
        set_single(tx, s, "PinY", &format!("GUARD({}-{}*{y})", c("Height"), c("User.JFD_GHeadH")))?;
        set_single(tx, s, "Height", &format!("GUARD({}*0.5)", c("User.JFD_GHeadH")))?;
        set_single(tx, s, "LocPinX", "GUARD(Width*0.5)")?;
        set_single(tx, s, "LocPinY", "GUARD(Height*0.5)")?;
        set_single(tx, s, "Angle", "GUARD(0 deg)")?;
    }
    // right above the frame's header band (its first part), under its lines, titles and the rows
    for &s in shapes.iter().rev() {
        tx.move_shape(s, Some(chart), Some(1))?;
    }
    recalc(tx, eng, &shapes)?;
    Ok(shapes)
}

// ---------------------------------------------------------------- places on the chart

/// the date (a plain day number, the whole day) at a page point over the chart's scale; None left
/// of the scale or off the chart
pub fn date_at(doc: &Document, chart: ShapeRef, p: [f64; 2]) -> Option<f64> {
    let cfg = config(doc, chart)?;
    let f = ops::frame(doc, chart);
    let l = f.local(p)?;
    let x8 = n(doc, chart, "JFD_GX8");
    if l[0] < x8 || l[0] > f.w || cfg.day_width <= 0.0 {
        return None;
    }
    Some(math::floor(cfg.start + (l[0] - x8) / cfg.day_width))
}

/// the position (0 ..) a row dropped at page point `p` gets: before the row it lands on, after
/// the last below them, None off the chart
pub fn position_at(doc: &Document, chart: ShapeRef, p: [f64; 2]) -> Option<usize> {
    let cfg = config(doc, chart)?;
    let f = ops::frame(doc, chart);
    let l = f.local(p)?;
    if l[0] < 0.0 || l[0] > f.w || l[1] < -cfg.row_height || l[1] > f.h {
        return None;
    }
    let count = rows(doc, chart).len();
    let from_top = f.h - cfg.head_height - l[1];
    if cfg.row_height <= 0.0 {
        return Some(count);
    }
    Some(((from_top / cfg.row_height).max(0.0) as usize).min(count))
}

/// the today line `t` (master TODAY_MASTER) set into the chart: at today's date (NOW(), in Visio
/// too it moves on every day), over the rows
pub fn attach_today(tx: &mut Transaction, eng: &mut Engine, chart: ShapeRef, t: ShapeRef) -> Result<(), EditError> {
    if !is_chart(tx.doc(), chart) || user_num(tx.doc(), t, TODAY).is_none() {
        return Err(EditError::Invalid);
    }
    if tx.doc().shape(t).and_then(|s| s.parent()) != Some(chart) {
        crate::groups::add_to_group(tx, eng, chart, &[t])?;
    }
    let cid = id_of(tx.doc(), chart)?;
    let c = |x: &str| format!("Sheet.{cid}!{x}");
    set_single(tx, t, "PinX", &format!("GUARD({}+(INT(NOW()/DATETIME(1))+0.5-{})*{})", c("User.JFD_GX8"), c("User.JFD_GStart"), c("User.JFD_GDayW")))?;
    set_single(tx, t, "PinY", &format!("GUARD(({}-{})*0.5)", c("Height"), c("User.JFD_GHeadH")))?;
    set_single(tx, t, "Height", &format!("GUARD({}-{})", c("Height"), c("User.JFD_GHeadH")))?;
    set_single(tx, t, "LocPinX", "GUARD(Width*0.5)")?;
    set_single(tx, t, "LocPinY", "GUARD(Height*0.5)")?;
    set_single(tx, t, "Angle", "GUARD(0 deg)")?;
    set_single(tx, t, "HideText", "TRUE")?;
    // off the scale: hidden (the master's geometry reads User.JFD_GOff)
    let hide = format!("OR(INT(NOW()/DATETIME(1))<{},INT(NOW()/DATETIME(1))>={})", c("User.JFD_GStart"), c("User.JFD_GEnd"));
    set_f(tx, t, "JFD_GOff", &hide)?;
    recalc(tx, eng, &[t])
}

/// the text a format picture makes of a day (the chart's language)
pub fn format_day(doc: &Document, day: f64, picture: &str) -> String {
    field::format(&field::Shown::Num(day, Some(Unit::Date)), picture, &doc.fields)
}

/// the first and last day of a chart's tasks
pub fn span(doc: &Document, chart: ShapeRef) -> Option<(f64, f64)> {
    let ts = tasks(doc, chart);
    let a = ts.iter().map(|t| t.start).fold(f64::INFINITY, f64::min);
    let b = ts.iter().map(|t| t.finish.max(t.start)).fold(f64::NEG_INFINITY, f64::max);
    (a.is_finite() && b.is_finite()).then_some((a, b))
}

/// a text of a User cell of the chart (the date picture, the words of the scale)
pub fn chart_text(doc: &Document, chart: ShapeRef, name: &str) -> String {
    user_text(doc, chart, name).unwrap_or_default()
}

#[allow(dead_code)]
fn formula_of(doc: &Document, s: ShapeRef, addr: &CellAddr) -> String {
    match doc.resolve(SheetRef::Shape(s), addr).formula() {
        Formula::Expr(f) => String::from(doc.str(f)),
        _ => String::new(),
    }
}
