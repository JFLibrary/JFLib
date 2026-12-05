// calendar -- (JD40) calendar sheets (SH-264, VL-81, RK-07 and AS-08 in part): month, several
// weeks, week, day, mini month and year; appointments, multi-day events and symbols that sit on
// their days; the holidays and the first day of the week of a region
//
//   Sheet / sheet_kind(doc, s)    what a calendar sheet is (User.JFD_CSheet)
//   Entry / entry_kind(doc, s)    an appointment, a multi-day event, a symbol, a mark (User.JFD_CEntry)
//   Rule / Region / region(tag)   a region's holidays (fixed dates, Easter offsets, the n-th or last
//                                 weekday of a month) and its first day of the week; easter(year),
//                                 holidays(&region, year) compute them (the sheets do by formula)
//   set_region(tx, eng, sheet, &region)   a sheet's holidays and week written as formulas
//   set_month / set_date          a sheet's month and year (month, mini month) or its first date
//   date_at(doc, sheet, p)        the day (and on a week or day sheet the time) under a page point
//   attach(tx, eng, e, sheet, at) an entry set onto a sheet: its date from where it was dropped,
//                                 then its place, size and visibility follow its dates and the
//                                 sheet's by formula (in Visio too); moved / detach / arrange
//   layout_year(tx, eng, year)    the twelve small months of a year (master "Mini month")
//
// All dates in formulas are plain numbers (gantt.rs, head comment).  A sheet's cells that the
// entries read: JFD_CFirst (the first day shown), JFD_CCols, JFD_CRows, JFD_CDays (days shown),
// JFD_CTimed (1: hours down the columns), JFD_CGridX0, JFD_CGridTop (the grid's left and top in the
// sheet), JFD_CCellW, JFD_CCellH (a day; on a timed sheet an hour), JFD_CHourFrom, JFD_CHourTo,
// JFD_CAllDay (the strip for events on a timed sheet).  Holidays: JFD_CH1 .. JFD_CHn (their days in
// the sheet's year: DATE(...) or JFD_CEaster + offset ...), JFD_CHN their names; a day cell's
// User.Hol is the number of its holiday (0: none).
//
// Angenommen (own cells, no Visio counterpart: Visio's calendar shapes live in its add-on): the cell
// names JFD_C..., the holiday tables (national holidays only; the substitute days of some regions
// left out), an entry sitting on a sheet that is not turned.

#[cfg(test)]
mod tests;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::cell::Value;
use crate::document::{Document, Owner, ShapeRef, SheetRef};
use crate::edit::{EditError, Transaction};
use crate::field;
use crate::formula::{math, Engine};
use crate::instance;
use crate::ops;
use crate::sheet::{CellAddr, RowKey, SecKey};
use crate::structure::user_num;
use crate::units::Unit;

/// the year sheet's month master
pub const MINI_MONTH_MASTER: &str = "Mini month";

/// what a calendar sheet is
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Sheet {
    /// a month of six weeks (1)
    Month,
    /// a small month (2)
    MiniMonth,
    /// several weeks from a date (3)
    Weeks,
    /// seven days with hours (4)
    Week,
    /// one day with hours (5)
    Day,
    /// twelve small months (6)
    Year,
}

/// the kind of a calendar sheet (User.JFD_CSheet)
pub fn sheet_kind(doc: &Document, s: ShapeRef) -> Option<Sheet> {
    Some(match user_num(doc, s, "JFD_CSheet")? as i64 {
        1 => Sheet::Month,
        2 => Sheet::MiniMonth,
        3 => Sheet::Weeks,
        4 => Sheet::Week,
        5 => Sheet::Day,
        6 => Sheet::Year,
        _ => return None,
    })
}

/// what sits on a calendar sheet
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Entry {
    /// a block with a time and a subject (1)
    Appointment,
    /// a bar over several days (2)
    Event,
    /// a symbol in the corner of a day (3)
    Symbol,
    /// a ring around a day's number (4)
    Mark,
}

/// the kind of an entry (User.JFD_CEntry)
pub fn entry_kind(doc: &Document, s: ShapeRef) -> Option<Entry> {
    Some(match user_num(doc, s, "JFD_CEntry")? as i64 {
        1 => Entry::Appointment,
        2 => Entry::Event,
        3 => Entry::Symbol,
        4 => Entry::Mark,
        _ => return None,
    })
}

// ---------------------------------------------------------------- holidays

/// when a holiday is
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum When {
    /// a day of a month
    Fixed(u32, u32),
    /// days after Easter Sunday (negative: before)
    Easter(i32),
    /// the n-th weekday (1 Monday .. 7 Sunday) of a month
    Nth(u32, u32, u32),
    /// the last weekday of a month
    Last(u32, u32),
}

/// a holiday
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Rule {
    /// its name in the region's language
    pub name: &'static str,
    /// when it is
    pub when: When,
}

/// a region's calendar: its first day of the week, its working week and its holidays
#[derive(Clone, PartialEq, Debug)]
pub struct Region {
    /// the first day of a week, 1 Monday .. 7 Sunday
    pub week_start: u32,
    /// the first working day, 1 Monday .. 7 Sunday
    pub work_first: u32,
    /// the number of working days
    pub work_days: u32,
    /// the holidays
    pub holidays: Vec<Rule>,
}

const fn r(name: &'static str, when: When) -> Rule {
    Rule { name, when }
}

use When::{Easter, Fixed, Last, Nth};

const DE: &[Rule] = &[
    r("Neujahr", Fixed(1, 1)),
    r("Karfreitag", Easter(-2)),
    r("Ostermontag", Easter(1)),
    r("Tag der Arbeit", Fixed(5, 1)),
    r("Christi Himmelfahrt", Easter(39)),
    r("Pfingstmontag", Easter(50)),
    r("Tag der Deutschen Einheit", Fixed(10, 3)),
    r("1. Weihnachtstag", Fixed(12, 25)),
    r("2. Weihnachtstag", Fixed(12, 26)),
];
const AT: &[Rule] = &[
    r("Neujahr", Fixed(1, 1)),
    r("Heilige Drei Könige", Fixed(1, 6)),
    r("Ostermontag", Easter(1)),
    r("Staatsfeiertag", Fixed(5, 1)),
    r("Christi Himmelfahrt", Easter(39)),
    r("Pfingstmontag", Easter(50)),
    r("Fronleichnam", Easter(60)),
    r("Mariä Himmelfahrt", Fixed(8, 15)),
    r("Nationalfeiertag", Fixed(10, 26)),
    r("Allerheiligen", Fixed(11, 1)),
    r("Mariä Empfängnis", Fixed(12, 8)),
    r("Christtag", Fixed(12, 25)),
    r("Stefanitag", Fixed(12, 26)),
];
const CH: &[Rule] = &[
    r("Neujahr", Fixed(1, 1)),
    r("Karfreitag", Easter(-2)),
    r("Ostermontag", Easter(1)),
    r("Auffahrt", Easter(39)),
    r("Pfingstmontag", Easter(50)),
    r("Bundesfeier", Fixed(8, 1)),
    r("Weihnachten", Fixed(12, 25)),
    r("Stephanstag", Fixed(12, 26)),
];
const US: &[Rule] = &[
    r("New Year's Day", Fixed(1, 1)),
    r("Martin Luther King Jr. Day", Nth(1, 1, 3)),
    r("Washington's Birthday", Nth(2, 1, 3)),
    r("Memorial Day", Last(5, 1)),
    r("Juneteenth", Fixed(6, 19)),
    r("Independence Day", Fixed(7, 4)),
    r("Labor Day", Nth(9, 1, 1)),
    r("Columbus Day", Nth(10, 1, 2)),
    r("Veterans Day", Fixed(11, 11)),
    r("Thanksgiving Day", Nth(11, 4, 4)),
    r("Christmas Day", Fixed(12, 25)),
];
const GB: &[Rule] = &[
    r("New Year's Day", Fixed(1, 1)),
    r("Good Friday", Easter(-2)),
    r("Easter Monday", Easter(1)),
    r("Early May bank holiday", Nth(5, 1, 1)),
    r("Spring bank holiday", Last(5, 1)),
    r("Summer bank holiday", Last(8, 1)),
    r("Christmas Day", Fixed(12, 25)),
    r("Boxing Day", Fixed(12, 26)),
];
const FR: &[Rule] = &[
    r("Jour de l'an", Fixed(1, 1)),
    r("Lundi de Pâques", Easter(1)),
    r("Fête du Travail", Fixed(5, 1)),
    r("Victoire 1945", Fixed(5, 8)),
    r("Ascension", Easter(39)),
    r("Lundi de Pentecôte", Easter(50)),
    r("Fête nationale", Fixed(7, 14)),
    r("Assomption", Fixed(8, 15)),
    r("Toussaint", Fixed(11, 1)),
    r("Armistice 1918", Fixed(11, 11)),
    r("Noël", Fixed(12, 25)),
];
const IT: &[Rule] = &[
    r("Capodanno", Fixed(1, 1)),
    r("Epifania", Fixed(1, 6)),
    r("Lunedì dell'Angelo", Easter(1)),
    r("Festa della Liberazione", Fixed(4, 25)),
    r("Festa del Lavoro", Fixed(5, 1)),
    r("Festa della Repubblica", Fixed(6, 2)),
    r("Ferragosto", Fixed(8, 15)),
    r("Ognissanti", Fixed(11, 1)),
    r("Immacolata Concezione", Fixed(12, 8)),
    r("Natale", Fixed(12, 25)),
    r("Santo Stefano", Fixed(12, 26)),
];
const ES: &[Rule] = &[
    r("Año Nuevo", Fixed(1, 1)),
    r("Epifanía del Señor", Fixed(1, 6)),
    r("Viernes Santo", Easter(-2)),
    r("Fiesta del Trabajo", Fixed(5, 1)),
    r("Asunción de la Virgen", Fixed(8, 15)),
    r("Fiesta Nacional de España", Fixed(10, 12)),
    r("Todos los Santos", Fixed(11, 1)),
    r("Día de la Constitución", Fixed(12, 6)),
    r("Inmaculada Concepción", Fixed(12, 8)),
    r("Navidad", Fixed(12, 25)),
];

/// the calendar of a region (a BCP 47 tag such as "de-DE"; a language alone takes its main
/// region; unknown regions: Monday, no holidays); `week_start` 1 Monday .. 7 Sunday overrides
/// the region's (the app passes its locale's)
pub fn region(tag: &str, week_start: Option<u32>) -> Region {
    let t = tag.replace('_', "-");
    let mut parts = t.split('-');
    let lang = parts.next().unwrap_or("").to_ascii_lowercase();
    let reg = parts.find(|p| p.len() == 2).map(|p| p.to_ascii_uppercase()).unwrap_or_default();
    let rules: &[Rule] = match (lang.as_str(), reg.as_str()) {
        (_, "AT") => AT,
        (_, "CH") | (_, "LI") => CH,
        (_, "DE") => DE,
        (_, "US") => US,
        (_, "GB") => GB,
        (_, "FR") => FR,
        (_, "IT") => IT,
        (_, "ES") => ES,
        ("de", "") => DE,
        ("en", "") => US,
        ("fr", "") => FR,
        ("it", "") => IT,
        ("es", "") => ES,
        _ => &[],
    };
    let first = if reg == "US" || (reg.is_empty() && lang == "en") { 7 } else { 1 };
    Region { week_start: week_start.unwrap_or(first).clamp(1, 7), work_first: 1, work_days: 5, holidays: rules.to_vec() }
}

fn day(y: i64, m: u32, d: u32) -> f64 {
    field::ole_days(y, m, d, 0, 0, 0)
}

// 1 Monday .. 7 Sunday
fn weekday(x: f64) -> u32 {
    let wd = field::civil(x).6;
    if wd == 0 {
        7
    } else {
        wd
    }
}

/// Easter Sunday of a Gregorian year (Meeus/Jones/Butcher; the sheets compute the same)
pub fn easter(year: i64) -> f64 {
    let a = year.rem_euclid(19);
    let b = year.div_euclid(100);
    let c = year.rem_euclid(100);
    let h = (19 * a + b - b.div_euclid(4) - (b - (b + 8).div_euclid(25) + 1).div_euclid(3) + 15).rem_euclid(30);
    let l = (32 + 2 * b.rem_euclid(4) + 2 * c.div_euclid(4) - h - c.rem_euclid(4)).rem_euclid(7);
    let m = (a + 11 * h + 22 * l).div_euclid(451);
    let month = (h + l - 7 * m + 114).div_euclid(31);
    let dd = (h + l - 7 * m + 114).rem_euclid(31) + 1;
    day(year, month as u32, dd as u32)
}

/// the day of a rule in a year
pub fn date_of(rule: &Rule, year: i64) -> f64 {
    match rule.when {
        Fixed(m, d) => day(year, m, d),
        Easter(o) => easter(year) + f64::from(o),
        Nth(m, wd, n) => {
            let first = day(year, m, 1);
            first + f64::from((wd + 7 - weekday(first)) % 7) + 7.0 * f64::from(n.max(1) - 1)
        }
        Last(m, wd) => {
            let last = day(year, m + 1, 1) - 1.0;
            last - f64::from((weekday(last) + 7 - wd) % 7)
        }
    }
}

/// a region's holidays in a year: (day, name), in the order of the rules
pub fn holidays(region: &Region, year: i64) -> Vec<(f64, &'static str)> {
    region.holidays.iter().map(|r| (date_of(r, year), r.name)).collect()
}

/// a rule as a formula of the sheet's cells User.JFD_CY and User.JFD_CEaster (a plain number)
pub fn rule_formula(rule: &Rule) -> String {
    match rule.when {
        Fixed(m, d) => format!("DATE(User.JFD_CY,{m},{d})/DATETIME(1)"),
        Easter(o) => format!("User.JFD_CEaster{o:+}"),
        Nth(m, wd, n) => {
            let f = format!("DATE(User.JFD_CY,{m},1)");
            format!("{f}/DATETIME(1)+MODULUS({wd}-WEEKDAY({f})+7,7)+{}", 7 * (n.max(1) - 1))
        }
        Last(m, wd) => {
            let l = format!("DATE(User.JFD_CY,{},0)", m + 1);
            format!("{l}/DATETIME(1)-MODULUS(WEEKDAY({l})-{wd}+7,7)")
        }
    }
}

fn set_num(tx: &mut Transaction, s: ShapeRef, name: &str, v: f64) -> Result<(), EditError> {
    tx.set_user(SheetRef::Shape(s), name, Value::Num(v), None)
}

fn set_f(tx: &mut Transaction, s: ShapeRef, name: &str, f: &str) -> Result<(), EditError> {
    tx.set_user_formula(SheetRef::Shape(s), name, f)
}

fn set_single(tx: &mut Transaction, s: ShapeRef, cell: &str, f: &str) -> Result<(), EditError> {
    let c = tx.intern(cell);
    tx.force_formula(SheetRef::Shape(s), &CellAddr::single(c), f)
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

/// a sheet's first day of the week, working week and holidays written (a year: its months too);
/// the day cells' holiday numbers rewritten for the region's number of holidays
pub fn set_region(tx: &mut Transaction, eng: &mut Engine, sheet: ShapeRef, region: &Region) -> Result<(), EditError> {
    let kind = sheet_kind(tx.doc(), sheet).ok_or(EditError::Invalid)?;
    set_num(tx, sheet, "JFD_CWS", f64::from(region.week_start))?;
    set_num(tx, sheet, "JFD_CWF", f64::from(region.work_first))?;
    set_num(tx, sheet, "JFD_CWK", f64::from(region.work_days))?;
    if kind == Sheet::Year {
        let months: Vec<ShapeRef> = tx.doc().shape(sheet).map(|s| s.children().filter(|&c| sheet_kind(tx.doc(), c).is_some()).collect()).unwrap_or_default();
        for m in months {
            set_region(tx, eng, m, region)?;
        }
        return recalc(tx, eng, &[sheet]);
    }
    let n = region.holidays.len();
    let old = user_num(tx.doc(), sheet, "JFD_CHCount").unwrap_or(0.0).max(0.0) as usize;
    for (i, rule) in region.holidays.iter().enumerate() {
        set_f(tx, sheet, &format!("JFD_CH{}", i + 1), &rule_formula(rule))?;
    }
    for i in n..old {
        set_num(tx, sheet, &format!("JFD_CH{}", i + 1), 0.0)?;
    }
    set_num(tx, sheet, "JFD_CHCount", n as f64)?;
    let names: Vec<&str> = region.holidays.iter().map(|r| r.name).collect();
    let t = tx.intern(&names.join(";"));
    tx.set_user(SheetRef::Shape(sheet), "JFD_CHN", Value::Text(t), Some(Unit::Str))?;
    let sid = id_of(tx.doc(), sheet)?;
    let hol = if n == 0 { String::from("0") } else { (1..=n).map(|i| format!("(User.D=Sheet.{sid}!User.JFD_CH{i})*{i}")).collect::<Vec<_>>().join("+") };
    let cells: Vec<ShapeRef> = tx.doc().shape(sheet).map(|s| s.children().filter(|&c| user_num(tx.doc(), c, "Hol").is_some()).collect()).unwrap_or_default();
    for c in cells {
        set_f(tx, c, "Hol", &hol)?;
    }
    recalc(tx, eng, &[sheet])
}

fn prop_addr(tx: &mut Transaction, name: &str) -> CellAddr {
    tx.named("Property", name, "Value")
}

/// a month or mini month sheet shows `month` (1 .. 12) of `year`; a year sheet `year`
pub fn set_month(tx: &mut Transaction, eng: &mut Engine, sheet: ShapeRef, year: i64, month: u32) -> Result<(), EditError> {
    let kind = sheet_kind(tx.doc(), sheet).ok_or(EditError::Invalid)?;
    let a = prop_addr(tx, "Year");
    tx.set_constant(SheetRef::Shape(sheet), &a, Value::Num(year as f64), None)?;
    if matches!(kind, Sheet::Month | Sheet::MiniMonth) {
        let a = prop_addr(tx, "Month");
        tx.set_formula(SheetRef::Shape(sheet), &a, &format!("INDEX({},Prop.Month.Format)", month.clamp(1, 12) - 1))?;
    }
    recalc(tx, eng, &[sheet])?;
    follow(tx, eng, sheet)
}

/// a sheet of several weeks, a week or a day shows the period with day `date` (several weeks:
/// `weeks` of them, 1 .. 6)
pub fn set_date(tx: &mut Transaction, eng: &mut Engine, sheet: ShapeRef, date: f64, weeks: Option<u32>) -> Result<(), EditError> {
    let kind = sheet_kind(tx.doc(), sheet).ok_or(EditError::Invalid)?;
    if !matches!(kind, Sheet::Weeks | Sheet::Week | Sheet::Day) {
        return Err(EditError::Invalid);
    }
    let a = prop_addr(tx, "Date");
    tx.set_formula(SheetRef::Shape(sheet), &a, &format!("DATETIME({})", math::floor(date)))?;
    if let (Some(w), Sheet::Weeks) = (weeks, kind) {
        let a = prop_addr(tx, "Weeks");
        tx.set_constant(SheetRef::Shape(sheet), &a, Value::Num(f64::from(w.clamp(1, 6))), None)?;
    }
    recalc(tx, eng, &[sheet])?;
    follow(tx, eng, sheet)
}

/// the entries set onto a sheet, recalculated (after its month, date or place changed)
pub fn follow(tx: &mut Transaction, eng: &mut Engine, sheet: ShapeRef) -> Result<(), EditError> {
    let es = entries(tx.doc(), sheet);
    recalc(tx, eng, &es)
}

// ---------------------------------------------------------------- places

fn n(doc: &Document, s: ShapeRef, name: &str) -> f64 {
    user_num(doc, s, name).unwrap_or(0.0)
}

/// the day under page point `p` on a sheet (a plain day number) and, on a week or day sheet, the
/// time of day (hours, in quarters); None off the grid or on a hidden row
pub fn date_at(doc: &Document, sheet: ShapeRef, p: [f64; 2]) -> Option<(f64, Option<f64>)> {
    let kind = sheet_kind(doc, sheet)?;
    if kind == Sheet::Year {
        return None;
    }
    let l = ops::frame(doc, sheet).local(p)?;
    let (x0, top, cw, ch) = (n(doc, sheet, "JFD_CGridX0"), n(doc, sheet, "JFD_CGridTop"), n(doc, sheet, "JFD_CCellW"), n(doc, sheet, "JFD_CCellH"));
    let (cols, rows) = (n(doc, sheet, "JFD_CCols").max(1.0), n(doc, sheet, "JFD_CRows").max(1.0));
    if cw <= 0.0 || ch <= 0.0 {
        return None;
    }
    let col = math::floor((l[0] - x0) / cw);
    if col < 0.0 || col >= cols {
        return None;
    }
    let first = n(doc, sheet, "JFD_CFirst");
    if n(doc, sheet, "JFD_CTimed") != 0.0 {
        let (from, to) = (n(doc, sheet, "JFD_CHourFrom"), n(doc, sheet, "JFD_CHourTo"));
        let h = from + (top - l[1]) / ch;
        let all_day = n(doc, sheet, "JFD_CAllDay");
        if l[1] > all_day || l[1] < 0.0 {
            return None;
        }
        let hour = if l[1] > top { None } else { Some((math::floor(h * 4.0) / 4.0).clamp(from, (to - 0.25).max(from))) };
        return Some((first + col, hour));
    }
    let row = math::floor((top - l[1]) / ch);
    if row < 0.0 || row >= rows {
        return None;
    }
    Some((first + row * cols + col, None))
}

/// the page point in the middle of day `day`'s cell on a sheet (on a timed sheet: of its column at
/// `hour`, else its top); None when the sheet does not show the day
pub fn point_of(doc: &Document, sheet: ShapeRef, day: f64, hour: Option<f64>) -> Option<[f64; 2]> {
    sheet_kind(doc, sheet).filter(|&k| k != Sheet::Year)?;
    let (x0, top, cw, ch) = (n(doc, sheet, "JFD_CGridX0"), n(doc, sheet, "JFD_CGridTop"), n(doc, sheet, "JFD_CCellW"), n(doc, sheet, "JFD_CCellH"));
    let cols = n(doc, sheet, "JFD_CCols").max(1.0);
    let idx = math::floor(day) - n(doc, sheet, "JFD_CFirst");
    if idx < 0.0 || idx >= n(doc, sheet, "JFD_CDays") {
        return None;
    }
    let col = idx - cols * math::floor(idx / cols);
    let row = math::floor(idx / cols);
    let l = if n(doc, sheet, "JFD_CTimed") != 0.0 {
        let from = n(doc, sheet, "JFD_CHourFrom");
        [x0 + (col + 0.5) * cw, top - (hour.unwrap_or(from) - from + 0.5) * ch]
    } else {
        [x0 + (col + 0.5) * cw, top - (row + 0.5) * ch]
    };
    Some(ops::frame(doc, sheet).at(l))
}

/// the sheet under page point `p` (the topmost calendar sheet of `owner` whose grid holds it)
pub fn sheet_at(doc: &Document, owner: Owner, p: [f64; 2], skip: &[ShapeRef]) -> Option<ShapeRef> {
    let mut found = None;
    for s in doc.top_shapes(owner) {
        if !skip.contains(&s) && sheet_kind(doc, s).is_some_and(|k| k != Sheet::Year) && date_at(doc, s, p).is_some() {
            found = Some(s);
        }
    }
    found
}

/// the sheet an entry is set onto (the Sheet.N! its User.JFD_CIdx reads)
pub fn sheet_of(doc: &Document, e: ShapeRef) -> Option<ShapeRef> {
    entry_kind(doc, e)?;
    let st = doc.strings();
    let a = CellAddr::row(SecKey::one(st.get("User")?), RowKey::Named(st.get("JFD_COn")?), st.get("Value")?);
    let f = match doc.resolve(SheetRef::Shape(e), &a).formula() {
        crate::Formula::Expr(f) => String::from(doc.str(f)),
        _ => return None,
    };
    let rest = f.strip_prefix("Sheet.")?;
    let id: u32 = rest.split('!').next()?.parse().ok()?;
    doc.shape_by_id(e.owner, id).filter(|&s| sheet_kind(doc, s).is_some())
}

/// the entries set onto a sheet
pub fn entries(doc: &Document, sheet: ShapeRef) -> Vec<ShapeRef> {
    doc.top_shapes(sheet.owner).filter(|&s| s != sheet && sheet_of(doc, s) == Some(sheet)).collect()
}

fn prop_num(doc: &Document, s: ShapeRef, name: &str) -> Option<f64> {
    let st = doc.strings();
    let a = CellAddr::row(SecKey::one(st.get("Property")?), RowKey::Named(st.get(name)?), st.get("Value")?);
    doc.resolve(SheetRef::Shape(s), &a).num()
}

/// an entry's first and last moment (plain day numbers with the time of day)
pub fn dates(doc: &Document, e: ShapeRef) -> Option<(f64, f64)> {
    let a = prop_num(doc, e, "Start")?;
    let b = prop_num(doc, e, "End").unwrap_or(a);
    Some((a, b.max(a)))
}

fn set_dates(tx: &mut Transaction, e: ShapeRef, start: f64, end: Option<f64>) -> Result<(), EditError> {
    let a = prop_addr(tx, "Start");
    tx.set_formula(SheetRef::Shape(e), &a, &format!("DATETIME({start})"))?;
    if let Some(end) = end {
        let a = prop_addr(tx, "End");
        tx.set_formula(SheetRef::Shape(e), &a, &format!("DATETIME({end})"))?;
    }
    Ok(())
}

/// entry `e` set onto `sheet` at page point `at`: its day (and on a timed sheet its time) from
/// there, keeping its length; then its formulas.  Invalid: not an entry, not a sheet with a grid,
/// `at` off the grid
pub fn attach(tx: &mut Transaction, eng: &mut Engine, e: ShapeRef, sheet: ShapeRef, at: [f64; 2]) -> Result<(), EditError> {
    let kind = entry_kind(tx.doc(), e).ok_or(EditError::Invalid)?;
    let (d, hour) = date_at(tx.doc(), sheet, at).ok_or(EditError::Invalid)?;
    let (a, b) = dates(tx.doc(), e).unwrap_or((d, d));
    match kind {
        Entry::Appointment => {
            let len = (b - a).max(0.0);
            let t = hour.map_or(a - math::floor(a), |h| h / 24.0);
            set_dates(tx, e, d + t, Some(d + t + len))?;
        }
        Entry::Event => {
            let len = math::floor(b) - math::floor(a);
            set_dates(tx, e, d, Some(d + len.max(0.0)))?;
        }
        Entry::Symbol | Entry::Mark => set_dates(tx, e, d, None)?,
    }
    link(tx, eng, e, sheet)?;
    arrange(tx, eng, sheet)
}

/// an entry's dates set (the end of a symbol is its start) and its sheet's entries arranged
pub fn set_entry_dates(tx: &mut Transaction, eng: &mut Engine, e: ShapeRef, start: f64, end: f64) -> Result<(), EditError> {
    let kind = entry_kind(tx.doc(), e).ok_or(EditError::Invalid)?;
    let end = if matches!(kind, Entry::Symbol | Entry::Mark) { None } else { Some(end.max(start)) };
    set_dates(tx, e, start, end)?;
    recalc(tx, eng, &[e])?;
    if let Some(s) = sheet_of(tx.doc(), e) {
        arrange(tx, eng, s)?;
    }
    Ok(())
}

// the formulas that put entry `e` onto `sheet` (both on the page)
fn link(tx: &mut Transaction, eng: &mut Engine, e: ShapeRef, sheet: ShapeRef) -> Result<(), EditError> {
    let kind = entry_kind(tx.doc(), e).ok_or(EditError::Invalid)?;
    if e.owner != sheet.owner || tx.doc().shape(e).and_then(|s| s.parent()).is_some() || tx.doc().shape(sheet).and_then(|s| s.parent()).is_some() {
        return Err(EditError::Invalid);
    }
    let sid = id_of(tx.doc(), sheet)?;
    let s = |c: &str| format!("Sheet.{sid}!User.{c}");
    set_f(tx, e, "JFD_COn", &s("JFD_CFirst"))?;
    let ox = format!("Sheet.{sid}!PinX-Sheet.{sid}!LocPinX");
    let oy = format!("Sheet.{sid}!PinY-Sheet.{sid}!LocPinY");
    match kind {
        Entry::Event => {
            for c in ["JFD_CFirst", "JFD_CCols", "JFD_CRows", "JFD_CTimed", "JFD_CGridX0", "JFD_CGridTop", "JFD_CCellW", "JFD_CCellH", "JFD_CAllDay"] {
                set_f(tx, e, c, &s(c))?;
            }
            set_single(tx, e, "Width", &format!("Sheet.{sid}!Width"))?;
            set_single(tx, e, "Height", &format!("Sheet.{sid}!Height"))?;
            set_single(tx, e, "LocPinX", "Width*0.5")?;
            set_single(tx, e, "LocPinY", "Height*0.5")?;
            set_single(tx, e, "PinX", &format!("{ox}+Width*0.5"))?;
            set_single(tx, e, "PinY", &format!("{oy}+Height*0.5"))?;
            set_single(tx, e, "Angle", "0 deg")?;
        }
        _ => {
            set_f(tx, e, "JFD_CS0", "Prop.Start/DATETIME(1)")?;
            set_f(tx, e, "JFD_CIdx", &format!("INT(User.JFD_CS0)-{}", s("JFD_CFirst")))?;
            set_f(tx, e, "JFD_CShown", &format!("AND(User.JFD_CIdx>=0,User.JFD_CIdx<{})", s("JFD_CDays")))?;
            // a hidden entry (another month) stays on the sheet's first or last day: far off, it
            // would widen the drawing's extent
            let idx = format!("MIN(MAX(User.JFD_CIdx,0),{}-1)", s("JFD_CDays"));
            set_f(tx, e, "JFD_CCol", &format!("MODULUS({idx},{})", s("JFD_CCols")))?;
            set_f(tx, e, "JFD_CTop", &format!("IF({t},{a},{g}-INT({idx}/{c})*{h})", t = s("JFD_CTimed"), a = s("JFD_CAllDay"), g = s("JFD_CGridTop"), c = s("JFD_CCols"), h = s("JFD_CCellH")))?;
            let left = format!("{}+User.JFD_CCol*{}", s("JFD_CGridX0"), s("JFD_CCellW"));
            match kind {
                Entry::Appointment => {
                    set_f(tx, e, "JFD_CS1", "Prop.End/DATETIME(1)")?;
                    set_f(tx, e, "JFD_CH0", "(User.JFD_CS0-INT(User.JFD_CS0))*24")?;
                    set_f(tx, e, "JFD_CH1", &format!("IF(INT(User.JFD_CS1)>INT(User.JFD_CS0),{to},(User.JFD_CS1-INT(User.JFD_CS1))*24)", to = s("JFD_CHourTo")))?;
                    let (from, to, top, ch) = (s("JFD_CHourFrom"), s("JFD_CHourTo"), s("JFD_CGridTop"), s("JFD_CCellH"));
                    set_f(tx, e, "JFD_CY0", &format!("IF({t},{top}-(MIN(MAX(User.JFD_CH0,{from}),{to})-{from})*{ch},User.JFD_CTop-User.U*5-User.JFD_COff)", t = s("JFD_CTimed")))?;
                    set_f(tx, e, "JFD_CHT", &format!("IF({t},MAX((MIN(User.JFD_CH1,{to})-MAX(User.JFD_CH0,{from}))*{ch},User.U*4),User.JFD_CHG)", t = s("JFD_CTimed")))?;
                    set_single(tx, e, "Width", &format!("{}-User.U*1.5", s("JFD_CCellW")))?;
                    set_single(tx, e, "Height", "User.JFD_CHT")?;
                    set_single(tx, e, "LocPinX", "Width*0.5")?;
                    set_single(tx, e, "LocPinY", "Height*0.5")?;
                    set_single(tx, e, "PinX", &format!("{ox}+{left}+{}*0.5", s("JFD_CCellW")))?;
                    set_single(tx, e, "PinY", &format!("{oy}+User.JFD_CY0-Height*0.5"))?;
                }
                Entry::Symbol => {
                    set_single(tx, e, "Width", "User.U*4.5")?;
                    set_single(tx, e, "Height", "User.U*4.5")?;
                    set_single(tx, e, "LocPinX", "Width*0.5")?;
                    set_single(tx, e, "LocPinY", "Height*0.5")?;
                    set_single(tx, e, "PinX", &format!("{ox}+{left}+{}-Width*0.5-User.U*0.7-User.JFD_CSlot*(Width+User.U*0.5)", s("JFD_CCellW")))?;
                    set_single(tx, e, "PinY", &format!("{oy}+User.JFD_CTop-Height*0.5-User.U*0.3"))?;
                }
                _ => {
                    set_single(tx, e, "PinX", &format!("{ox}+{left}+User.U*3.6"))?;
                    set_single(tx, e, "PinY", &format!("{oy}+User.JFD_CTop-User.U*3.3"))?;
                }
            }
            set_single(tx, e, "Angle", "0 deg")?;
            if matches!(kind, Entry::Symbol | Entry::Mark) {
                hide_with_entry(tx, e)?;
            }
        }
    }
    recalc(tx, eng, &[e])
}

// a symbol's or a mark's drawing hides with the entry (its own geometry and its parts'): their
// masters come from SVG drawings and have no NoShow of their own; a hidden entry stays on its sheet
// (link), so without it the symbols of another month piled up on the sheet's first day
fn hide_with_entry(tx: &mut Transaction, e: ShapeRef) -> Result<(), EditError> {
    let eid = id_of(tx.doc(), e)?;
    let mut shapes = alloc::vec![e];
    let mut i = 0;
    while i < shapes.len() {
        let kids: Vec<ShapeRef> = tx.doc().shape(shapes[i]).map(|s| s.children().collect()).unwrap_or_default();
        shapes.extend(kids);
        i += 1;
    }
    for s in shapes {
        let f = if s == e { String::from("NOT(User.JFD_CShown)") } else { format!("NOT(Sheet.{eid}!User.JFD_CShown)") };
        let sheet = SheetRef::Shape(s);
        for sec in tx.doc().geometry(sheet) {
            tx.force_formula(sheet, &CellAddr::section(sec, crate::names::NO_SHOW), &f)?;
        }
    }
    Ok(())
}

/// entry `e` loose again: its place and size kept as values, nothing reads a sheet
pub fn detach(tx: &mut Transaction, eng: &mut Engine, e: ShapeRef) -> Result<(), EditError> {
    let s = SheetRef::Shape(e);
    for cell in ["PinX", "PinY", "Width", "Height", "LocPinX", "LocPinY"] {
        let c = tx.intern(cell);
        let a = CellAddr::single(c);
        let v = tx.doc().resolve(s, &a).num().unwrap_or(0.0);
        tx.set_constant(s, &a, Value::Num(v), Some(Unit::Inches))?;
    }
    for c in ["JFD_COn", "JFD_CShown"] {
        let v = n(tx.doc(), e, c);
        set_num(tx, e, c, if c == "JFD_CShown" { 1.0 } else { v })?;
    }
    recalc(tx, eng, &[e])
}

/// an entry the user moved: onto the sheet under its pin, on the day there, or loose -> the sheet
pub fn moved(tx: &mut Transaction, eng: &mut Engine, e: ShapeRef) -> Result<Option<ShapeRef>, EditError> {
    let doc = tx.doc();
    if entry_kind(doc, e).is_none() {
        return Ok(None);
    }
    let f = ops::frame(doc, e);
    let at = match entry_kind(doc, e) {
        // an event covers the sheet: where its text is
        Some(Entry::Event) => f.at([n(doc, e, "X0") + 0.01, n(doc, e, "Y") - 0.01]),
        _ => f.centre(),
    };
    let old = sheet_of(doc, e);
    match sheet_at(doc, e.owner, at, &[e]) {
        Some(sheet) => {
            attach(tx, eng, e, sheet, at)?;
            if let Some(o) = old.filter(|&o| o != sheet) {
                arrange(tx, eng, o)?;
            }
            Ok(Some(sheet))
        }
        None => {
            if old.is_some() {
                detach(tx, eng, e)?;
                if let Some(o) = old {
                    arrange(tx, eng, o)?;
                }
            }
            Ok(None)
        }
    }
}

/// the entries of a sheet that share a day arranged: the events in slots of their own at the top
/// of their days (User.JFD_CSlot, one bar each), the appointments of a day below them one after the
/// other by their heights (User.JFD_COff), the symbols beside each other from the right
/// (User.JFD_CSlot); each in the order of its start
pub fn arrange(tx: &mut Transaction, eng: &mut Engine, sheet: ShapeRef) -> Result<(), EditError> {
    let es = entries(tx.doc(), sheet);
    recalc(tx, eng, &es)?;
    let mut items: Vec<(Entry, f64, f64, ShapeRef)> = es
        .iter()
        .filter_map(|&e| {
            let k = entry_kind(tx.doc(), e)?;
            let (a, b) = dates(tx.doc(), e)?;
            Some((k, a, b, e))
        })
        .collect();
    items.sort_by(|x, y| x.1.partial_cmp(&y.1).unwrap_or(core::cmp::Ordering::Equal));
    let mm = 1.0 / 25.4;
    // events: the lowest slot free on all their days
    let mut taken: Vec<(f64, u32)> = Vec::new();
    for &(_, a, b, e) in items.iter().filter(|x| x.0 == Entry::Event) {
        let (d0, d1) = (math::floor(a), math::floor(b));
        let mut slot = 0u32;
        while taken.iter().any(|&(d, s)| s == slot && d >= d0 && d <= d1) {
            slot += 1;
        }
        let mut d = d0;
        while d <= d1 {
            taken.push((d, slot));
            d += 1.0;
        }
        set_num(tx, e, "JFD_CSlot", f64::from(slot))?;
    }
    let bar = n(tx.doc(), sheet, "JFD_CEventH").max(4.0 * mm) + 0.5 * mm;
    // appointments: below the day's event slots, one after the other
    let mut used: Vec<(f64, f64)> = Vec::new();
    for &(_, a, _, e) in items.iter().filter(|x| x.0 == Entry::Appointment) {
        let d = math::floor(a);
        let slots = taken.iter().filter(|t| t.0 == d).map(|t| t.1 + 1).max().unwrap_or(0);
        let below = used.iter().filter(|u| u.0 == d).map(|u| u.1).sum::<f64>();
        let off = f64::from(slots) * bar + below;
        tx.set_user(SheetRef::Shape(e), "JFD_COff", Value::Num(off), Some(Unit::Millimeters))?;
        let h = n(tx.doc(), e, "JFD_CHG").max(4.5 * mm);
        used.push((d, h + 0.5 * mm));
    }
    // symbols: side by side from the right
    let mut side: Vec<(f64, u32)> = Vec::new();
    for &(_, a, _, e) in items.iter().filter(|x| x.0 == Entry::Symbol) {
        let d = math::floor(a);
        let slot = side.iter().filter(|t| t.0 == d).count() as u32;
        side.push((d, slot));
        set_num(tx, e, "JFD_CSlot", f64::from(slot))?;
    }
    recalc(tx, eng, &es)
}

// ---------------------------------------------------------------- the year

/// the twelve small months of a year sheet laid out anew (master MINI_MONTH_MASTER of the
/// document): four columns, three rows, each one showing its month of the sheet's year by formula
pub fn layout_year(tx: &mut Transaction, eng: &mut Engine, year: ShapeRef, lang: usize) -> Result<Vec<ShapeRef>, EditError> {
    if sheet_kind(tx.doc(), year) != Some(Sheet::Year) {
        return Err(EditError::Invalid);
    }
    let old: Vec<ShapeRef> = tx.doc().shape(year).map(|s| s.children().filter(|&c| sheet_kind(tx.doc(), c) == Some(Sheet::MiniMonth)).collect()).unwrap_or_default();
    if !old.is_empty() {
        tx.delete_shapes(&old)?;
    }
    let m = tx.doc().master_by_name_u(MINI_MONTH_MASTER).ok_or(EditError::Invalid)?;
    let page = match year.owner {
        Owner::Page(p) => p,
        _ => return Err(EditError::Invalid),
    };
    let at = ops::frame(tx.doc(), year).centre();
    let mut made = Vec::new();
    for _ in 0..12 {
        made.push(instance::place(tx, page, m, at[0], at[1], lang)?);
    }
    crate::groups::add_to_group(tx, eng, year, &made)?;
    let yid = id_of(tx.doc(), year)?;
    let y = |c: &str| format!("Sheet.{yid}!{c}");
    for (i, &s) in made.iter().enumerate() {
        let (row, col) = (i / 4, i % 4);
        let a = prop_addr(tx, "Month");
        tx.set_formula(SheetRef::Shape(s), &a, &format!("INDEX({i},Prop.Month.Format)"))?;
        let a = prop_addr(tx, "Year");
        tx.set_formula(SheetRef::Shape(s), &a, &format!("GUARD({})", y("Prop.Year")))?;
        for c in ["JFD_CWS", "JFD_CWF", "JFD_CWK"] {
            set_f(tx, s, c, &y(&format!("User.{c}")))?;
        }
        set_single(tx, s, "PinX", &format!("GUARD({}*{})", y("User.U"), 24.5 + 53.0 * col as f64))?;
        set_single(tx, s, "PinY", &format!("GUARD({}-{}*{})", y("Height"), y("User.U"), 14.0 + 22.5 + 49.0 * row as f64))?;
        set_single(tx, s, "LocPinX", "GUARD(Width*0.5)")?;
        set_single(tx, s, "LocPinY", "GUARD(Height*0.5)")?;
    }
    recalc(tx, eng, &[year])?;
    Ok(made)
}

/// a weekday's number as Visio counts it (1 Monday .. 7 Sunday) from a locale's (0 Monday ..
/// 6 Sunday)
pub fn visio_weekday(locale_first: u32) -> u32 {
    locale_first.min(6) + 1
}
