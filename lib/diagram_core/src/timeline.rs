// timeline -- (JD33) timelines (SH-266, RK-06, AS-08 in part): a timeline from a begin to an end
// date, milestones, intervals, the today marker and the elapsed time set onto it by their dates,
// expanded timelines that show a part of another, markers synchronized with markers of another
// timeline, the scale's ticks with their dates
//
//   Kind / kind(doc, s)           a timeline (User.visTimeline) or one of its markers (User.solsh =
//                                 SOLUTION and User.visShapeType), Visio's own as well as ours
//   span(doc, tl), Scale / scale(doc, tl)   the timeline's dates and its scale (visTimeScale)
//   timeline_of(doc, m)           the timeline a marker is set onto: the Sheet.N! its User.visTLShape
//                                 reads (Visio's add-on writes that formula, attach writes it too);
//                                 markers(doc, tl) the markers of a timeline
//   date_at(doc, tl, p), point_at(doc, tl, date)   the date at a page point (projected onto the
//                                 axis) and the axis point of a date
//   timeline_near(doc, owner, p, skip)   the timeline whose axis is near a page point
//   attach(tx, eng, m, tl, at)    a marker set onto a timeline at the page point `at` (its date from
//                                 there; an interval from its ends); afterwards its place follows
//                                 its dates and the timeline's by formulas, in Visio too
//   moved(tx, eng, m)             a marker the user moved: onto the timeline near it with the date
//                                 of its new place, or loose
//   set_dates(...), Config / configure(tx, eng, tl, &cfg)   a marker's dates; the timeline's dates,
//                                 scale, date formats, what it shows -- its ticks laid out anew
//   ticks(begin, end, scale, week_start) / relayout_ticks(tx, eng, tl)   the dates of the scale's
//                                 marks and the timeline's tick subshapes (master TICK_MASTER)
//   expand(tx, eng, tl, ex, begin, end) / parent_of(doc, ex)   Zeitachse erweitern: an expanded
//                                 timeline shows begin .. end of `tl`, lines lead from those dates
//                                 on `tl` to its ends
//   synchronize(tx, eng, m, source) / source_of(doc, m)   a marker whose dates follow another's
//
// Coordinates are the page's (inches, y up).  Nothing runs on its own: opening a file moves no
// marker (PLAN.md, "Fallen").
//
// Belegt (Visio 16, gemessen 2026-12-03 an TIMELN_M.VSSX und den Vorlagen TIMELN_*_M.VSTX, Notiz
// jd33-zeitachse.md): Visio's timeline is a 1-D group; its dates are User.visBeginDate and
// User.visEndDate (days since 30.12.1899, U=DATE; Prop.visBeginDate/visEndDate SETATREF them),
// the scale User.visTimeScale (0 seconds .. 7 years), the formats of the begin and end dates and
// of the ticks User.visBEMask and User.visIntmMask (Visio's FORMAT pictures), User.visTimeline
// "v1.0" marks it ("Addon checks for existence of this cell when 'attaching' new markers").  A
// marker carries User.solsh = SOLUTION and User.visShapeType (11 interval, 12 synchronized
// interval, 13 milestone, 14 synchronized milestone, 15 today, 16 elapsed time), its dates in
// User.visMilestoneDate or User.visIntervalBegin / visIntervalEnd.  Visio's add-on, once it sets a
// marker onto a timeline, writes formulas that read the timeline (Sheet.N!User.visTLShape, its
// dates, Width, Angle, Height, Scratch.X1/Y1 = the begin point on the page): the marker's place
// follows its date in Visio without the add-on.  The ticks are subshapes of the timeline with a
// date field.  The add-on itself does not run in an automated Visio (tried: Drop, Addon.Run,
// visible); what it does by hand is the hand check of JD33.
//
// Angenommen (own formulas, cells JFD_TL...): a marker shares the timeline's parent (both on the
// page, or both in one group) and takes its place from the timeline's ends:
//   PinX = Sheet.T!BeginX+(Sheet.T!EndX-Sheet.T!BeginX)*User.JFD_TLFrac  (PinY the same with Y)
// User.JFD_TLFrac the fraction of the date between the timeline's dates (cut to 0 .. 1), for an
// interval of its middle, User.JFD_TLSpan the interval's share of the length (Width =
// Sheet.T!Width*User.JFD_TLSpan), User.JFD_TLHeight = Sheet.T!Height for the masters' drawing,
// Angle = Sheet.T!Angle.  A timeline of ours also holds Scratch.X1/Y1 (its begin point on the
// page) for markers Visio's add-on sets onto it.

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
use crate::ops;
use crate::sheet::{CellAddr, RowKey, SecKey};
use crate::structure::{user_num, user_text};
use crate::units::Unit;
use crate::{instance, Formula};

/// User.solsh of Visio's timeline shapes (and ours)
pub const SOLUTION: &str = "{C3EB9826-CDD3-4823-9E1B-0C6D073C3B20}";
/// marks a timeline ("v1.0")
pub const TIMELINE: &str = "visTimeline";
/// the timeline's dates
pub const BEGIN: &str = "visBeginDate";
/// see BEGIN
pub const END: &str = "visEndDate";
/// the scale (Scale::code)
pub const SCALE: &str = "visTimeScale";
/// the first day of a week (0 Sunday .. 6 Saturday)
pub const WEEK_START: &str = "visBeginWeek";
/// the format picture of the begin and end dates
pub const BE_MASK: &str = "visBEMask";
/// the format picture of the ticks' dates
pub const TICK_MASK: &str = "visIntmMask";
/// the format picture of a marker's dates
pub const MASK: &str = "visMask";
/// 1: the begin and end dates shown
pub const SHOW_BE: &str = "visDisplayBE";
/// 1: the ticks shown
pub const SHOW_TICKS: &str = "visDisplayIntm";
/// 1: the ticks' dates shown
pub const SHOW_TICK_DATES: &str = "visDisplayIntmDates";
/// 0 a timeline of its own, 2 an expanded one
pub const TL_TYPE: &str = "visTLType";
/// an expanded timeline: a formula reading its parent (Visio: Sheet.N!Height)
pub const PARENT: &str = "visParentTL";
/// a marker's link to its timeline (Sheet.N!User.visTLShape) -- the timeline's drawing kind
pub const LINK: &str = "visTLShape";
/// the kind of a marker
pub const SHAPE_TYPE: &str = "visShapeType";
/// a milestone's date
pub const MS_DATE: &str = "visMilestoneDate";
/// an interval's dates
pub const IV_BEGIN: &str = "visIntervalBegin";
/// see IV_BEGIN
pub const IV_END: &str = "visIntervalEnd";
/// a marker's place along the timeline, 0 .. 1
pub const FRAC: &str = "JFD_TLFrac";
/// an interval's share of the timeline's length
pub const SPAN: &str = "JFD_TLSpan";
/// the timeline's thickness, for the markers' drawing
pub const TL_HEIGHT: &str = "JFD_TLHeight";
/// a tick's date
pub const TICK_DATE: &str = "JFD_TickDate";
/// the NameU of the tick master (a timeline names it with USE in User.JFD_TickMaster)
pub const TICK_MASTER: &str = "Timeline tick";

const EPS: f64 = 1e-9;

fn dist(dx: f64, dy: f64) -> f64 {
    math::sqrt(dx * dx + dy * dy)
}
const MAX_TICKS: usize = 60;

/// what a shape of a timeline is
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Kind {
    /// a timeline (an expanded one too)
    Timeline,
    /// a milestone: one date
    Milestone,
    /// an interval: a begin and an end
    Interval,
    /// a milestone whose date follows another's
    SyncMilestone,
    /// an interval whose dates follow another's
    SyncInterval,
    /// today
    Today,
    /// from the timeline's begin to today
    Elapsed,
}

impl Kind {
    /// User.visShapeType
    pub fn code(self) -> f64 {
        match self {
            Kind::Timeline => 10.0,
            Kind::Interval => 11.0,
            Kind::SyncInterval => 12.0,
            Kind::Milestone => 13.0,
            Kind::SyncMilestone => 14.0,
            Kind::Today => 15.0,
            Kind::Elapsed => 16.0,
        }
    }

    fn of_code(x: f64) -> Option<Kind> {
        [Kind::Timeline, Kind::Interval, Kind::SyncInterval, Kind::Milestone, Kind::SyncMilestone, Kind::Today, Kind::Elapsed]
            .into_iter()
            .find(|k| (k.code() - x).abs() < 0.5)
    }

    /// one date (milestones, today) or two (intervals, elapsed time)
    pub fn is_interval(self) -> bool {
        matches!(self, Kind::Interval | Kind::SyncInterval | Kind::Elapsed)
    }

    /// a marker (anything but a timeline)
    pub fn is_marker(self) -> bool {
        self != Kind::Timeline
    }
}

/// what `s` is in a timeline (None: nothing of one)
pub fn kind(doc: &Document, s: ShapeRef) -> Option<Kind> {
    if user_row_exists(doc, s, TIMELINE) {
        return Some(Kind::Timeline);
    }
    if user_text(doc, s, "solsh").is_some_and(|t| t.eq_ignore_ascii_case(SOLUTION)) {
        return user_num(doc, s, SHAPE_TYPE).and_then(Kind::of_code).filter(|k| k.is_marker());
    }
    None
}

fn user_row_exists(doc: &Document, s: ShapeRef, name: &str) -> bool {
    let (Some(u), Some(n)) = (doc.strings().get("User"), doc.strings().get(name)) else { return false };
    let a = CellAddr::row(SecKey::one(u), RowKey::Named(n), doc.strings().get("Value").unwrap_or(n));
    !matches!(doc.resolve(SheetRef::Shape(s), &a).value(), Value::Absent)
}

/// a timeline
pub fn is_timeline(doc: &Document, s: ShapeRef) -> bool {
    kind(doc, s) == Some(Kind::Timeline)
}

/// the timeline's begin and end dates (None: not a timeline, or no dates)
pub fn span(doc: &Document, tl: ShapeRef) -> Option<(f64, f64)> {
    let b = user_num(doc, tl, BEGIN)?;
    let e = user_num(doc, tl, END)?;
    (b.is_finite() && e.is_finite()).then_some((b, e))
}

/// the units of a timeline's scale (User.visTimeScale)
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Scale {
    /// 0
    Seconds,
    /// 1
    Minutes,
    /// 2
    Hours,
    /// 3
    Days,
    /// 4
    Weeks,
    /// 5
    Months,
    /// 6
    Quarters,
    /// 7
    Years,
}

impl Scale {
    /// all, in the order of their codes
    pub const ALL: [Scale; 8] = [Scale::Seconds, Scale::Minutes, Scale::Hours, Scale::Days, Scale::Weeks, Scale::Months, Scale::Quarters, Scale::Years];

    /// User.visTimeScale
    pub fn code(self) -> f64 {
        Scale::ALL.iter().position(|&s| s == self).unwrap_or(5) as f64
    }

    /// the scale of a code (months for anything else)
    pub fn of_code(x: f64) -> Scale {
        let i = math::round(x);
        if (0.0..8.0).contains(&i) {
            Scale::ALL[i as usize]
        } else {
            Scale::Months
        }
    }

    /// a scale that marks about every n-th of `span` days with at most MAX_TICKS marks
    pub fn fitting(span: f64) -> Scale {
        let span = span.abs();
        if span <= 2.0 / 24.0 {
            Scale::Minutes
        } else if span <= 3.0 {
            Scale::Hours
        } else if span <= 45.0 {
            Scale::Days
        } else if span <= 200.0 {
            Scale::Weeks
        } else if span <= 1500.0 {
            Scale::Months
        } else if span <= 5000.0 {
            Scale::Quarters
        } else {
            Scale::Years
        }
    }

    /// the format picture its ticks show by default, `lang` 0 de, 1 en, 2 es, 3 it, 4 fr
    pub fn default_mask(self, lang: usize) -> &'static str {
        let en = lang == 1;
        match self {
            Scale::Seconds => "{{HH:mm:ss}}",
            Scale::Minutes | Scale::Hours => "{{HH:mm}}",
            Scale::Days | Scale::Weeks => {
                if en {
                    "{{M/d}}"
                } else if lang == 0 {
                    "{{d.M.}}"
                } else {
                    "{{d/M}}"
                }
            }
            Scale::Months | Scale::Quarters => "{{MMM yyyy}}",
            Scale::Years => "{{yyyy}}",
        }
    }
}

/// the scale of a timeline
pub fn scale(doc: &Document, tl: ShapeRef) -> Scale {
    user_num(doc, tl, SCALE).map_or(Scale::Months, Scale::of_code)
}

// ---------------------------------------------------------------- links

// the IDs `Sheet.N!` a formula text names, in order
fn sheet_ids(f: &str) -> Vec<u32> {
    let mut out = Vec::new();
    let b = f.as_bytes();
    let mut i = 0;
    while let Some(k) = f[i..].find("Sheet.") {
        let s = i + k + 6;
        let mut e = s;
        while e < b.len() && b[e].is_ascii_digit() {
            e += 1;
        }
        if e > s && e < b.len() && b[e] == b'!' {
            if let Ok(id) = f[s..e].parse() {
                out.push(id);
            }
        }
        i = e.max(s);
    }
    out
}

fn formula_text(doc: &Document, sheet: SheetRef, addr: &CellAddr) -> String {
    match doc.resolve(sheet, addr).formula() {
        Formula::Expr(f) => String::from(doc.str(f)),
        _ => String::new(),
    }
}

fn user_addr(doc: &Document, name: &str) -> Option<CellAddr> {
    let st = doc.strings();
    Some(CellAddr::row(SecKey::one(st.get("User")?), RowKey::Named(st.get(name)?), st.get("Value")?))
}

// the shape a cell's formula names first with Sheet.N!, on `s`'s owner
fn named_by(doc: &Document, s: ShapeRef, addr: &CellAddr) -> Option<ShapeRef> {
    let f = formula_text(doc, SheetRef::Shape(s), addr);
    sheet_ids(&f).into_iter().filter_map(|id| doc.shape_by_id(s.owner, id)).find(|&t| t != s)
}

/// the timeline marker `m` is set onto (the shape its User.visTLShape reads; Visio's add-on and
/// attach write that)
pub fn timeline_of(doc: &Document, m: ShapeRef) -> Option<ShapeRef> {
    if !kind(doc, m).is_some_and(Kind::is_marker) {
        return None;
    }
    let a = user_addr(doc, LINK)?;
    named_by(doc, m, &a).filter(|&t| is_timeline(doc, t))
}

/// the markers set onto `tl`, in z order
pub fn markers(doc: &Document, tl: ShapeRef) -> Vec<ShapeRef> {
    doc.all_shapes(tl.owner).filter(|&s| s != tl && timeline_of(doc, s) == Some(tl)).collect()
}

/// the timeline an expanded timeline shows a part of (User.visParentTL names it)
pub fn parent_of(doc: &Document, ex: ShapeRef) -> Option<ShapeRef> {
    if !is_timeline(doc, ex) {
        return None;
    }
    let a = user_addr(doc, PARENT)?;
    named_by(doc, ex, &a).filter(|&t| is_timeline(doc, t))
}

/// the marker a synchronized marker follows (the shape its date formula names)
pub fn source_of(doc: &Document, m: ShapeRef) -> Option<ShapeRef> {
    let k = kind(doc, m)?;
    let a = user_addr(doc, if k.is_interval() { IV_BEGIN } else { MS_DATE })?;
    named_by(doc, m, &a).filter(|&t| kind(doc, t).is_some_and(Kind::is_marker))
}

// ---------------------------------------------------------------- the axis

/// the timeline's axis on the page: its begin and end points (the middle of its thickness)
pub fn axis(doc: &Document, tl: ShapeRef) -> ([f64; 2], [f64; 2]) {
    let f = ops::frame(doc, tl);
    (f.at([0.0, f.h * 0.5]), f.at([f.w, f.h * 0.5]))
}

/// where the page point `p` falls along the axis: 0 at the begin, 1 at the end (not cut), and its
/// distance from the axis
pub fn along(doc: &Document, tl: ShapeRef, p: [f64; 2]) -> (f64, f64) {
    let (a, b) = axis(doc, tl);
    let d = [b[0] - a[0], b[1] - a[1]];
    let l2 = d[0] * d[0] + d[1] * d[1];
    if l2 < EPS {
        return (0.0, dist(p[0] - a[0], p[1] - a[1]));
    }
    let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l2;
    let q = [a[0] + d[0] * t, a[1] + d[1] * t];
    (t, dist(p[0] - q[0], p[1] - q[1]))
}

/// the date at page point `p` (projected onto the axis, cut to the timeline's dates)
pub fn date_at(doc: &Document, tl: ShapeRef, p: [f64; 2]) -> Option<f64> {
    let (b, e) = span(doc, tl)?;
    let (t, _) = along(doc, tl, p);
    Some(b + (e - b) * t.clamp(0.0, 1.0))
}

/// the axis point of `date` on the page
pub fn point_at(doc: &Document, tl: ShapeRef, date: f64) -> Option<[f64; 2]> {
    let (b, e) = span(doc, tl)?;
    if (e - b).abs() < EPS {
        return None;
    }
    let t = ((date - b) / (e - b)).clamp(0.0, 1.0);
    let (a, z) = axis(doc, tl);
    Some([a[0] + (z[0] - a[0]) * t, a[1] + (z[1] - a[1]) * t])
}

/// the timeline on `owner` whose axis passes within `reach` (inches; at least half its thickness)
/// of `p` between its ends, the nearest one, without the shapes of `skip`
pub fn timeline_near(doc: &Document, owner: Owner, p: [f64; 2], reach: f64, skip: &[ShapeRef]) -> Option<ShapeRef> {
    let mut best: Option<(f64, ShapeRef)> = None;
    for s in doc.top_shapes(owner) {
        if skip.contains(&s) || !is_timeline(doc, s) {
            continue;
        }
        let (t, dist) = along(doc, s, p);
        let h = ops::frame(doc, s).h.abs() * 0.5;
        if (-0.02..=1.02).contains(&t) && dist <= reach.max(h) && best.is_none_or(|(d, _)| dist < d) {
            best = Some((dist, s));
        }
    }
    best.map(|(_, s)| s)
}

/// a date rounded to what `scale` shows: whole days from the days on, else whole minutes
pub fn round_date(x: f64, scale: Scale) -> f64 {
    if scale >= Scale::Days {
        math::round(x)
    } else {
        math::round(x * 1440.0) / 1440.0
    }
}

// ---------------------------------------------------------------- cells

fn set_user_num(tx: &mut Transaction, s: ShapeRef, name: &str, v: f64, unit: Option<Unit>) -> Result<(), EditError> {
    tx.set_user(SheetRef::Shape(s), name, Value::Num(v), unit)
}

fn set_user_formula(tx: &mut Transaction, s: ShapeRef, name: &str, f: &str) -> Result<(), EditError> {
    tx.set_user_formula(SheetRef::Shape(s), name, f)
}

fn set_single(tx: &mut Transaction, s: ShapeRef, cell: &str, f: &str) -> Result<(), EditError> {
    let c = tx.intern(cell);
    tx.set_formula(SheetRef::Shape(s), &CellAddr::single(c), f)
}

// a shape and all its subshapes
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

fn id_of(doc: &Document, s: ShapeRef) -> Option<u32> {
    doc.shape(s).map(|sh| sh.id())
}

/// a marker's dates: (begin, end) of an interval, (date, date) of a milestone
pub fn dates(doc: &Document, m: ShapeRef) -> Option<(f64, f64)> {
    let k = kind(doc, m)?;
    if k.is_interval() {
        Some((user_num(doc, m, IV_BEGIN)?, user_num(doc, m, IV_END)?))
    } else {
        let d = user_num(doc, m, MS_DATE)?;
        Some((d, d))
    }
}

// ---------------------------------------------------------------- attaching

/// marker `m` set onto timeline `tl`: a milestone at the date of page point `at`, an interval from
/// the date at its left end to the date at its right end (its width as dropped; `at` its middle),
/// the today marker and the elapsed time with their own dates (today; the timeline's begin to
/// today).  Its place, size and angle then follow the dates by formulas (module head).  Invalid:
/// not a marker, not a timeline, not the same parent
pub fn attach(tx: &mut Transaction, eng: &mut Engine, m: ShapeRef, tl: ShapeRef, at: [f64; 2]) -> Result<(), EditError> {
    let doc = tx.doc();
    let k = kind(doc, m).filter(|k| k.is_marker()).ok_or(EditError::Invalid)?;
    if !is_timeline(doc, tl) || m.owner != tl.owner || doc.shape(m).map(|s| s.parent()) != doc.shape(tl).map(|s| s.parent()) {
        return Err(EditError::Invalid);
    }
    let (b, e) = span(doc, tl).ok_or(EditError::Invalid)?;
    let sc = scale(doc, tl);
    let tid = id_of(doc, tl).ok_or(EditError::Invalid)?;
    match k {
        Kind::Milestone => {
            let d = round_date(date_at(doc, tl, at).unwrap_or(b), sc);
            set_user_num(tx, m, MS_DATE, d, Some(Unit::Date))?;
        }
        Kind::Interval => {
            let f = ops::frame(doc, m);
            let half = f.w.abs() * 0.5;
            let (a, z) = axis(doc, tl);
            let len = dist(z[0] - a[0], z[1] - a[1]).max(EPS);
            let dir = [(z[0] - a[0]) / len, (z[1] - a[1]) / len];
            let p0 = [at[0] - dir[0] * half, at[1] - dir[1] * half];
            let p1 = [at[0] + dir[0] * half, at[1] + dir[1] * half];
            let d0 = round_date(date_at(doc, tl, p0).unwrap_or(b), sc);
            let mut d1 = round_date(date_at(doc, tl, p1).unwrap_or(e), sc);
            if d1 <= d0 {
                d1 = d0 + if sc >= Scale::Days { 1.0 } else { 1.0 / 24.0 };
            }
            set_user_num(tx, m, IV_BEGIN, d0, Some(Unit::Date))?;
            set_user_num(tx, m, IV_END, d1, Some(Unit::Date))?;
        }
        Kind::Elapsed => {
            set_user_formula(tx, m, IV_BEGIN, &format!("Sheet.{tid}!User.{BEGIN}"))?;
        }
        Kind::Today | Kind::SyncMilestone | Kind::SyncInterval | Kind::Timeline => {}
    }
    link(tx, eng, m, tl)?;
    // the elapsed time lies right above the timeline, under the other markers
    if k == Kind::Elapsed {
        let parent = tx.doc().shape(tl).and_then(|s| s.parent());
        let sibs: Vec<ShapeRef> = match parent {
            Some(p) => tx.doc().shape(p).map(|s| s.children().collect()).unwrap_or_default(),
            None => tx.doc().top_shapes(tl.owner).collect(),
        };
        if let (Some(i), Some(j)) = (sibs.iter().position(|&s| s == tl), sibs.iter().position(|&s| s == m)) {
            if j > i + 1 {
                tx.move_shape(m, parent, Some(i + 1))?;
            }
        }
    }
    Ok(())
}

// the formulas that put marker `m` onto timeline `tl` (its dates set already)
fn link(tx: &mut Transaction, eng: &mut Engine, m: ShapeRef, tl: ShapeRef) -> Result<(), EditError> {
    let doc = tx.doc();
    let k = kind(doc, m).ok_or(EditError::Invalid)?;
    let tid = id_of(doc, tl).ok_or(EditError::Invalid)?;
    let t = |c: &str| format!("Sheet.{tid}!{c}");
    let frac = |d: &str| format!("MAX(MIN(({d}-{b})/({e}-{b}),1),0)", b = t("User.visBeginDate"), e = t("User.visEndDate"));
    if k.is_interval() {
        set_user_formula(tx, m, FRAC, &format!("({}+{})*0.5", frac(&format!("User.{IV_BEGIN}")), frac(&format!("User.{IV_END}"))))?;
        set_user_formula(tx, m, SPAN, &format!("{}-{}", frac(&format!("User.{IV_END}")), frac(&format!("User.{IV_BEGIN}"))))?;
        set_single(tx, m, "Width", &format!("{}*User.{SPAN}", t("Width")))?;
    } else {
        set_user_formula(tx, m, FRAC, &frac(&format!("User.{MS_DATE}")))?;
    }
    set_user_formula(tx, m, TL_HEIGHT, &t("Height"))?;
    set_user_formula(tx, m, LINK, &t(&format!("User.{LINK}")))?;
    set_single(tx, m, "PinX", &format!("{b}+({e}-{b})*User.{FRAC}", b = t("BeginX"), e = t("EndX")))?;
    set_single(tx, m, "PinY", &format!("{b}+({e}-{b})*User.{FRAC}", b = t("BeginY"), e = t("EndY")))?;
    set_single(tx, m, "Angle", &t("Angle"))?;
    recalc(tx, eng, &[m])
}

/// marker `m` loose again: its place, size and angle kept as values, no formula reads a timeline
pub fn detach(tx: &mut Transaction, eng: &mut Engine, m: ShapeRef) -> Result<(), EditError> {
    let s = SheetRef::Shape(m);
    for cell in ["PinX", "PinY", "Width", "Angle"] {
        let c = tx.intern(cell);
        let a = CellAddr::single(c);
        let v = tx.doc().resolve(s, &a).num().unwrap_or(0.0);
        let unit = if cell == "Angle" { None } else { Some(Unit::Inches) };
        tx.set_constant(s, &a, Value::Num(v), unit)?;
    }
    if let Some(a) = user_addr(tx.doc(), LINK) {
        let v = tx.doc().resolve(s, &a).num().unwrap_or(0.0);
        tx.set_constant(s, &a, Value::Num(v), None)?;
    }
    recalc(tx, eng, &[m])
}

/// a marker the user moved (its pin wherever the move left it): onto the timeline whose axis is
/// near its pin, with the date there (an interval keeps its length), or loose -> the timeline it
/// is set onto now
pub fn moved(tx: &mut Transaction, eng: &mut Engine, m: ShapeRef) -> Result<Option<ShapeRef>, EditError> {
    let doc = tx.doc();
    let Some(k) = kind(doc, m).filter(|k| k.is_marker()) else { return Ok(None) };
    let f = ops::frame(doc, m);
    let pin = pin_point(doc, m);
    let reach = 4.0 / 25.4 + f.h.abs() * 0.5;
    let old = timeline_of(doc, m);
    let parent = doc.shape(m).and_then(|s| s.parent());
    let near = timeline_near(doc, m.owner, pin, reach, &[m]).filter(|&t| doc.shape(t).and_then(|s| s.parent()) == parent);
    match near {
        Some(tl) => {
            match k {
                Kind::Interval | Kind::SyncInterval => {
                    let (b, e) = dates(doc, m).ok_or(EditError::Invalid)?;
                    let len = e - b;
                    let sc = scale(doc, tl);
                    let mid = date_at(doc, tl, pin).ok_or(EditError::Invalid)?;
                    let d0 = round_date(mid - len * 0.5, sc);
                    set_user_num(tx, m, IV_BEGIN, d0, Some(Unit::Date))?;
                    set_user_num(tx, m, IV_END, d0 + len, Some(Unit::Date))?;
                    link(tx, eng, m, tl)?;
                }
                Kind::Milestone | Kind::SyncMilestone => {
                    let d = round_date(date_at(doc, tl, pin).ok_or(EditError::Invalid)?, scale(doc, tl));
                    set_user_num(tx, m, MS_DATE, d, Some(Unit::Date))?;
                    link(tx, eng, m, tl)?;
                }
                // today and the elapsed time keep their dates: back onto the timeline
                _ => link(tx, eng, m, tl)?,
            }
            Ok(Some(tl))
        }
        None => {
            if old.is_some() {
                detach(tx, eng, m)?;
            }
            Ok(None)
        }
    }
}

// the page point of a shape's pin
fn pin_point(doc: &Document, s: ShapeRef) -> [f64; 2] {
    let sh = SheetRef::Shape(s);
    let v = |n: &str| doc.strings().get(n).and_then(|c| doc.resolve(sh, &CellAddr::single(c)).num()).unwrap_or(0.0);
    ops::frame(doc, s).at([v("LocPinX"), v("LocPinY")])
}

/// a marker's dates set (begin = end for a milestone); a synchronized marker no longer follows
pub fn set_dates(tx: &mut Transaction, eng: &mut Engine, m: ShapeRef, begin: f64, end: f64) -> Result<(), EditError> {
    let k = kind(tx.doc(), m).filter(|k| k.is_marker()).ok_or(EditError::Invalid)?;
    if k.is_interval() {
        let (b, e) = if end < begin { (end, begin) } else { (begin, end) };
        set_user_num(tx, m, IV_BEGIN, b, Some(Unit::Date))?;
        set_user_num(tx, m, IV_END, e, Some(Unit::Date))?;
    } else {
        set_user_num(tx, m, MS_DATE, begin, Some(Unit::Date))?;
    }
    recalc(tx, eng, &[m])
}

/// a marker's description (Prop.visName)
pub fn set_description(tx: &mut Transaction, eng: &mut Engine, m: ShapeRef, text: &str) -> Result<(), EditError> {
    let s = SheetRef::Shape(m);
    let (p, n, v) = (tx.intern("Property"), tx.intern("visName"), tx.intern("Value"));
    let a = CellAddr::row(SecKey::one(p), RowKey::Named(n), v);
    let t = tx.intern(text);
    tx.set_constant(s, &a, Value::Text(t), Some(Unit::Str))?;
    recalc(tx, eng, &[m])
}

/// a marker's description
pub fn description(doc: &Document, m: ShapeRef) -> String {
    let st = doc.strings();
    let (Some(p), Some(n), Some(v)) = (st.get("Property"), st.get("visName"), st.get("Value")) else { return String::new() };
    match doc.resolve(SheetRef::Shape(m), &CellAddr::row(SecKey::one(p), RowKey::Named(n), v)).value() {
        Value::Text(t) => String::from(doc.str(t)),
        _ => String::new(),
    }
}

// ---------------------------------------------------------------- synchronizing

/// Synchronisieren: marker `m` follows `source` (its date, or both dates of an interval).  Invalid:
/// not both milestones or both intervals, or `source` is `m`
pub fn synchronize(tx: &mut Transaction, eng: &mut Engine, m: ShapeRef, source: ShapeRef) -> Result<(), EditError> {
    let doc = tx.doc();
    let (Some(k), Some(ks)) = (kind(doc, m), kind(doc, source)) else { return Err(EditError::Invalid) };
    if m == source || !k.is_marker() || !ks.is_marker() || k.is_interval() != ks.is_interval() || m.owner != source.owner {
        return Err(EditError::Invalid);
    }
    let sid = id_of(doc, source).ok_or(EditError::Invalid)?;
    if k.is_interval() {
        set_user_formula(tx, m, IV_BEGIN, &format!("Sheet.{sid}!User.{IV_BEGIN}"))?;
        set_user_formula(tx, m, IV_END, &format!("Sheet.{sid}!User.{IV_END}"))?;
    } else {
        set_user_formula(tx, m, MS_DATE, &format!("Sheet.{sid}!User.{MS_DATE}"))?;
    }
    recalc(tx, eng, &[m])
}

// ---------------------------------------------------------------- configuring

/// what the configuration dialog sets of a timeline
#[derive(Clone, PartialEq, Debug)]
pub struct Config {
    /// the dates
    pub begin: f64,
    /// see begin
    pub end: f64,
    /// the ticks' units
    pub scale: Scale,
    /// the format picture of the begin and end dates
    pub be_mask: String,
    /// the format picture of the ticks' dates
    pub tick_mask: String,
    /// the begin and end dates shown
    pub show_be: bool,
    /// the ticks shown
    pub show_ticks: bool,
    /// the ticks' dates shown
    pub show_tick_dates: bool,
    /// the first day of a week, 0 Sunday .. 6 Saturday
    pub week_start: u32,
}

/// the timeline's configuration as its cells hold it
pub fn config(doc: &Document, tl: ShapeRef) -> Option<Config> {
    let (begin, end) = span(doc, tl)?;
    let flag = |n: &str| user_num(doc, tl, n).is_none_or(|x| x != 0.0);
    Some(Config {
        begin,
        end,
        scale: scale(doc, tl),
        be_mask: user_text(doc, tl, BE_MASK).unwrap_or_default(),
        tick_mask: user_text(doc, tl, TICK_MASK).unwrap_or_default(),
        show_be: flag(SHOW_BE),
        show_ticks: flag(SHOW_TICKS),
        show_tick_dates: flag(SHOW_TICK_DATES),
        week_start: user_num(doc, tl, WEEK_START).map_or(1, |x| (x as u32).min(6)),
    })
}

/// Zeitachse konfigurieren: the cells of `cfg` written (begin before end), the ticks laid out
/// anew; the markers follow by their formulas.  Invalid: not a timeline, begin = end
pub fn configure(tx: &mut Transaction, eng: &mut Engine, tl: ShapeRef, cfg: &Config) -> Result<(), EditError> {
    if !is_timeline(tx.doc(), tl) || !(cfg.begin.is_finite() && cfg.end.is_finite()) || (cfg.end - cfg.begin).abs() < EPS {
        return Err(EditError::Invalid);
    }
    let (b, e) = if cfg.end < cfg.begin { (cfg.end, cfg.begin) } else { (cfg.begin, cfg.end) };
    set_user_num(tx, tl, BEGIN, b, Some(Unit::Date))?;
    set_user_num(tx, tl, END, e, Some(Unit::Date))?;
    set_user_num(tx, tl, SCALE, cfg.scale.code(), None)?;
    set_user_num(tx, tl, WEEK_START, f64::from(cfg.week_start.min(6)), None)?;
    for (n, v) in [(SHOW_BE, cfg.show_be), (SHOW_TICKS, cfg.show_ticks), (SHOW_TICK_DATES, cfg.show_tick_dates)] {
        set_user_num(tx, tl, n, if v { 1.0 } else { 0.0 }, None)?;
    }
    for (n, v) in [(BE_MASK, &cfg.be_mask), (TICK_MASK, &cfg.tick_mask)] {
        if !v.is_empty() {
            let t = tx.intern(v);
            tx.set_user(SheetRef::Shape(tl), n, Value::Text(t), Some(Unit::Str))?;
        }
    }
    recalc(tx, eng, &[tl])?;
    relayout_ticks(tx, eng, tl)?;
    let ms = markers(tx.doc(), tl);
    recalc(tx, eng, &ms)
}

// ---------------------------------------------------------------- ticks

// the first day of the period of `scale` that `x` falls into
fn period_start(x: f64, scale: Scale, week_start: u32) -> f64 {
    let (y, m, d, h, mi, s, wd) = field::civil(x);
    let day = math::floor(x);
    match scale {
        Scale::Seconds => field::ole_days(y, m, d, h, mi, s),
        Scale::Minutes => field::ole_days(y, m, d, h, mi, 0),
        Scale::Hours => field::ole_days(y, m, d, h, 0, 0),
        Scale::Days => day,
        Scale::Weeks => day - f64::from((wd + 7 - week_start.min(6)) % 7),
        Scale::Months => field::ole_days(y, m, 1, 0, 0, 0),
        Scale::Quarters => field::ole_days(y, (m - 1) / 3 * 3 + 1, 1, 0, 0, 0),
        Scale::Years => field::ole_days(y, 1, 1, 0, 0, 0),
    }
}

// `x` moved on by n units of `scale` (months keep the first of the month)
fn step(x: f64, scale: Scale, n: u32) -> f64 {
    let k = f64::from(n);
    match scale {
        Scale::Seconds => x + k / 86_400.0,
        Scale::Minutes => x + k / 1440.0,
        Scale::Hours => x + k / 24.0,
        Scale::Days => x + k,
        Scale::Weeks => x + 7.0 * k,
        Scale::Months | Scale::Quarters | Scale::Years => {
            let months = n as i64 * match scale {
                Scale::Months => 1,
                Scale::Quarters => 3,
                _ => 12,
            };
            let (y, m, _, _, _, _, _) = field::civil(x);
            let m0 = m as i64 - 1 + months;
            field::ole_days(y + m0.div_euclid(12), m0.rem_euclid(12) as u32 + 1, 1, 0, 0, 0)
        }
    }
}

/// the dates of the marks of `scale` strictly between `begin` and `end`: the starts of its periods
/// (every n-th, so that there are at most MAX_TICKS)
pub fn ticks(begin: f64, end: f64, scale: Scale, week_start: u32) -> Vec<f64> {
    let (b, e) = if end < begin { (end, begin) } else { (begin, end) };
    if !(b.is_finite() && e.is_finite()) || e - b < EPS {
        return Vec::new();
    }
    for every in [1u32, 2, 3, 4, 5, 6, 10, 12, 15, 20, 25, 30, 50, 100, 200, 500, 1000] {
        let mut out = Vec::new();
        let mut x = period_start(b, scale, week_start);
        let mut guard = 0;
        while x < e - EPS && guard < 100_000 {
            if x > b + EPS {
                out.push(x);
            }
            x = step(x, scale, every);
            guard += 1;
            if out.len() > MAX_TICKS {
                break;
            }
        }
        if out.len() <= MAX_TICKS {
            return out;
        }
    }
    Vec::new()
}

/// the tick subshapes of a timeline (User.JFD_TickDate), in order
pub fn tick_shapes(doc: &Document, tl: ShapeRef) -> Vec<ShapeRef> {
    let Some(sh) = doc.shape(tl) else { return Vec::new() };
    sh.children().into_iter().filter(|&c| user_num(doc, c, TICK_DATE).is_some()).collect()
}

/// the tick master of `doc` (TICK_MASTER)
pub fn tick_master(doc: &Document) -> Option<MasterRef> {
    doc.master_by_name_u(TICK_MASTER)
}

/// the timeline's ticks laid out anew: the old tick subshapes deleted, one for every date of
/// ticks() (master TICK_MASTER of the document; a document without it gets none), placed by its
/// date (a formula: in Visio too it follows the timeline's dates) with the timeline's tick format
/// -> the new ticks
pub fn relayout_ticks(tx: &mut Transaction, eng: &mut Engine, tl: ShapeRef) -> Result<Vec<ShapeRef>, EditError> {
    let doc = tx.doc();
    let Some(cfg) = config(doc, tl) else { return Ok(Vec::new()) };
    let old = tick_shapes(doc, tl);
    if !old.is_empty() {
        tx.delete_shapes(&old)?;
    }
    let Some(master) = tick_master(tx.doc()) else { return Ok(Vec::new()) };
    let tid = id_of(tx.doc(), tl).ok_or(EditError::Invalid)?;
    // with the begin and end dates shown, no tick right next to them
    let gap = if cfg.show_be { (cfg.end - cfg.begin).abs() * 0.035 } else { 0.0 };
    let dates: Vec<f64> = ticks(cfg.begin, cfg.end, cfg.scale, cfg.week_start).into_iter().filter(|&d| d - cfg.begin.min(cfg.end) > gap && cfg.begin.max(cfg.end) - d > gap).collect();
    let f = ops::frame(tx.doc(), tl);
    let page = match tl.owner {
        Owner::Page(p) => p,
        _ => return Ok(Vec::new()),
    };
    let mut made = Vec::new();
    for d in dates {
        let at = point_at(tx.doc(), tl, d).unwrap_or(f.centre());
        let s = instance::place(tx, page, master, at[0], at[1], 0)?;
        set_user_num(tx, s, TICK_DATE, d, Some(Unit::Date))?;
        made.push(s);
    }
    if made.is_empty() {
        return Ok(made);
    }
    crate::groups::add_to_group(tx, eng, tl, &made)?;
    let t = |c: &str| format!("Sheet.{tid}!{c}");
    let frac = format!("(User.{TICK_DATE}-{b})/({e}-{b})", b = t("User.visBeginDate"), e = t("User.visEndDate"));
    for &s in &made {
        set_single(tx, s, "PinX", &format!("{}*{frac}", t("Width")))?;
        set_single(tx, s, "PinY", &t("Height*0.5"))?;
        set_single(tx, s, "Angle", "0 deg")?;
        set_user_formula(tx, s, "JFD_Inside", &format!("AND({frac}>0,{frac}<1)"))?;
        set_user_formula(tx, s, TL_HEIGHT, &t("Height"))?;
        set_user_formula(tx, s, "JFD_TLKind", &t(&format!("User.{LINK}")))?;
        set_user_formula(tx, s, "JFD_ShowTick", &t(&format!("User.{SHOW_TICKS}")))?;
        set_user_formula(tx, s, "JFD_ShowDate", &t(&format!("User.{SHOW_TICK_DATES}")))?;
        set_user_formula(tx, s, "JFD_Mask", &t(&format!("User.{TICK_MASK}")))?;
    }
    recalc(tx, eng, &[tl])?;
    Ok(made)
}

// ---------------------------------------------------------------- expanding

/// Zeitachse erweitern: `ex` (a timeline) shows begin .. end of `tl`: its dates set, its parent
/// named (User.visParentTL, visTLType 2), the leader lines of its master bound to the points of
/// those dates on `tl` (User.JFD_PB, JFD_PE in its own coordinates), its ticks laid out.  Invalid:
/// not two timelines on the same parent
pub fn expand(tx: &mut Transaction, eng: &mut Engine, tl: ShapeRef, ex: ShapeRef, begin: f64, end: f64) -> Result<(), EditError> {
    let doc = tx.doc();
    if tl == ex || !is_timeline(doc, tl) || !is_timeline(doc, ex) || tl.owner != ex.owner {
        return Err(EditError::Invalid);
    }
    let mut cfg = config(doc, ex).ok_or(EditError::Invalid)?;
    let (b, e) = if end < begin { (end, begin) } else { (begin, end) };
    if e - b < EPS {
        return Err(EditError::Invalid);
    }
    cfg.begin = b;
    cfg.end = e;
    cfg.scale = Scale::fitting(e - b).max(Scale::Days);
    let pid = id_of(doc, tl).ok_or(EditError::Invalid)?;
    let p = |c: &str| format!("Sheet.{pid}!{c}");
    set_user_formula(tx, ex, PARENT, &p("Height"))?;
    set_user_num(tx, ex, TL_TYPE, 2.0, None)?;
    // the parent's point of one of my dates, in my coordinates: on the parent's edge that faces me
    let edge = format!("IF({}<PinY,{},0)", p("PinY"), p("Height"));
    let on = |d: &str| {
        format!(
            "LOCTOLOC(PNT({w}*MAX(MIN(({d}-{b})/({e}-{b}),1),0),{edge}),{w},Width)",
            w = p("Width"),
            b = p("User.visBeginDate"),
            e = p("User.visEndDate")
        )
    };
    set_user_formula(tx, ex, "JFD_PB", &on("User.visBeginDate"))?;
    set_user_formula(tx, ex, "JFD_PE", &on("User.visEndDate"))?;
    set_user_num(tx, ex, "JFD_Expanded", 1.0, Some(Unit::Bool))?;
    configure(tx, eng, ex, &cfg)
}

/// a date in a format picture (what a timeline's labels show), in the document's language
pub fn format_date(doc: &Document, date: f64, picture: &str) -> String {
    field::format(&field::Shown::Num(date, Some(Unit::Date)), picture, &doc.fields)
}

/// a date typed by the user ("3.12.2026", "12/3/2026", "2026-12-03", optionally " 14:30")
pub fn parse_date(text: &str) -> Option<f64> {
    crate::formula::dates_parse(text)
}

/// the timeline a command acts on: the first selected timeline, else the timeline of the first
/// selected marker, else the page's first timeline
pub fn target(doc: &Document, owner: Owner, selected: &[ShapeRef]) -> Option<ShapeRef> {
    selected
        .iter()
        .copied()
        .find(|&s| is_timeline(doc, s))
        .or_else(|| selected.iter().find_map(|&s| timeline_of(doc, s)))
        .or_else(|| doc.top_shapes(owner).find(|&s| is_timeline(doc, s)))
}

/// the markers of `owner` a marker `m` may follow (Synchronisieren): the same number of dates, not
/// itself, not one that follows `m`
pub fn sync_sources(doc: &Document, m: ShapeRef) -> Vec<ShapeRef> {
    let Some(k) = kind(doc, m).filter(|k| k.is_marker()) else { return Vec::new() };
    doc.all_shapes(m.owner)
        .filter(|&s| s != m && kind(doc, s).is_some_and(|ks| ks.is_marker() && ks.is_interval() == k.is_interval() && ks != Kind::Elapsed) && source_of(doc, s) != Some(m))
        .collect()
}

/// a new timeline's dates: the first of this month to the first of the month six months on
pub fn default_span(today: f64) -> (f64, f64) {
    let (y, m, _, _, _, _, _) = field::civil(today);
    let b = field::ole_days(y, m, 1, 0, 0, 0);
    (b, step(b, Scale::Months, 6))
}

/// the page point of a shape's pin (where a marker sits on its timeline)
pub fn pin_of(doc: &Document, s: ShapeRef) -> [f64; 2] {
    pin_point(doc, s)
}

/// a timeline, its ticks and its markers recalculated (after it moved or its dates changed)
pub fn follow(tx: &mut Transaction, eng: &mut Engine, tl: ShapeRef) -> Result<(), EditError> {
    let mut v = markers(tx.doc(), tl);
    v.push(tl);
    recalc(tx, eng, &v)
}

/// a timeline's ends set to `a` and `z` (its parent's coordinates; a top-level shape's: the page)
pub fn set_ends(tx: &mut Transaction, eng: &mut Engine, tl: ShapeRef, a: [f64; 2], z: [f64; 2]) -> Result<(), EditError> {
    for (c, v) in [("BeginX", a[0]), ("BeginY", a[1]), ("EndX", z[0]), ("EndY", z[1])] {
        let cs = tx.intern(c);
        tx.set_constant(SheetRef::Shape(tl), &CellAddr::single(cs), Value::Num(v), Some(Unit::Inches))?;
    }
    recalc(tx, eng, &[tl])
}
