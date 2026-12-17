// field -- text fields (TX-06): a <fld IX='n'/> mark in a shape's text shows Field row n of the
// shape, the value of its Value cell in the format picture of its Format cell
//
//   Env                        what fields show that the file does not hold (Document::fields,
//                              set by the app): the decimal sign and the digit groups, month and
//                              day names, the date picture of the general format, the clock
//                              (NOW), when the drawing was made, saved and edited (when the
//                              document's properties do not say), the file's path (DIRECTORY,
//                              FILENAME), the zone's offset (the properties' times are UTC)
//   Shown / format(&v, picture, &env) -> String   a value in a picture of Visio's FORMAT
//   shown(doc, sheet, ix) -> String           the text Field row ix of a sheet shows
//   shown_under(doc, sheet, ix, page)         (JD22) a page field of a background page's shape as
//                                              it shows under the foreground page `page`
//   cached(xml) -> Option<String>             the text a field kept as XML (Visio's own
//                                              <fld IX='n'>text</fld>) has cached
//   Seg / segments(doc, shape)                the shape's text as runs of characters and fields,
//                                              each field with the text it shows (editing in
//                                              place, Find and Replace)
//   plain(doc, shape) -> String                the text as it shows, fields included
//   marked("Länge: {fld 0}") -> Text / marks(&text)   (JD15) a text written with field marks as
//                                              characters and fields (the stencil build tool's
//                                              master texts, the instance of such a master) / the
//                                              Field rows a text names
//   Kind / Spec / insert(tx, eng, shape, at, &spec) -> ix   a new field: its Field row (Value
//                                              formula, Format, Type) and its mark in the text,
//                                              computed at once
//   count_marks(doc)                           the marks of a drawing just read as Visio counts
//                                              them (diagram_io's readers call it)
//   Props / props(doc)                         the document's properties (docProps/core.xml and
//                                              app.xml): title, creator, keywords, dates ...
//   ole_days(y, m, d, h, min, s) / civil(days) dates as Visio keeps them: days since 30 December
//                                              1899, the time of day as the fraction
//
// The Field section (Visio's Text Fields section, [MS-VSDX] Field_Type): Value holds the
// formula (Width, PAGENAME(), NOW(), Prop.Cost, a formula of the user's) and its result in the
// unit the field shows (U="MM" for a length in millimetres, U="DATE" for a date, U="STR" for a
// text); Format holds the format picture as a string.  Type: 0 text, 2 number, 5 date or time,
// 6 duration, 7 currency (Annahme: the numbering of the shape data's Type cell, which the Text
// Fields section shares as far as known here).  The cells UICat, UICod and UIFmt, which only
// Visio's own dialog reads, are not written; Visio's dialog then opens a field of ours as a
// custom formula (Annahme).  A field the file wrote with its text inside
// (<fld IX='0'>19.11.2026</fld>, Visio's way) stays as the reader kept it (TextItem::Other) and
// shows that text (JD4); a field without text inside (ours, TextItem::Field) shows its value,
// which the formula engine computes when what it reads changes.
//
// The order of the rows (measured in Visio 16, .vsdx and .vdx): Visio does not read the IX of a
// <fld> mark.  The n-th mark of a text shows the n-th Field row the shape really has (inherited and
// own rows by rising IX, without the deleted ones), also when the mark has its text inside; a mark
// without a row is a box "OBJ".  So the marks of a text count 0, 1, 2 ... and the rows follow the
// text: ops::set_text puts them into the order of the marks (order_rows), as Visio does when a field
// is put in or taken out.  A row named twice is copied; the row of a field taken out goes, unless a
// formula reads it (Visio writes the value into the formula; here the row stays behind the others and
// the formula keeps following it).  Formulas with Fields.Value[n] follow, also those of other shapes;
// the Field rows of an instance become its own as in Visio.  A text without any field left drops the
// shape's own rows: an instance has its master's again (Visio deletes them there; no mark counts them,
// and the organization chart's cards put their fields back).  The readers give the marks of a file
// the rows Visio shows for them (count_marks).  Transaction::set_text only sets the text: its marks
// must be in order already.  Not followed: instances that hold own Field rows when the text of
// their master's shape is changed (nothing in the app does).
//
// Format pictures (Visio's FORMAT; Annahmen as far as Visio's own documentation was not at hand):
//   numbers   0 a digit or 0, # a digit or nothing, . the decimal sign, , groups of three in the
//             integer part, % times 100, u / U the unit's abbreviation (uu / UU the same), "..."
//             and \c literal text, anything else literal; "a;b;c": a for positive, b for
//             negative (without its sign), c for zero; a length, angle or duration shows in the
//             unit of its cell (25.4 mm for an inch in a cell with U="MM")
//   dates     {{ ... }} around date and time parts: d dd day, ddd dddd its name, ddddd the short
//             date of Env::date, dddddd the long one ((JD22) Visio's FIELDPICTURE(20) and (21);
//             Visio 16 takes these two only as a whole picture without the braces),
//             M MM month,
//             MMM MMMM its name, yy yyyy year, H HH hours (24), h hh hours (12), m mm minutes,
//             s ss seconds, t tt AM / PM; '...' literal inside, text outside the braces literal;
//             (JD22) a date's picture without braces is one as a whole (Visio stores "ddddd" and
//             "M/d/y" for FIELDPICTURE);
//             (JD28) {<n>}, Visio's own codes of its date pictures (FIELDPICTURE(200) gives
//             "{<200>}"): the general format.  Visio 16 shows nothing for a date whose Format is
//             the empty text, so a date of ours in the general format is written "{<200>}"; the
//             same for every other value (measured): insert writes "esc(1)", Visio's general
//             picture with the unit, and "@" for a text
//   texts     @ the text, @+ in capitals, @- in small letters
//   empty     the general format: a number with up to four decimals (a length with its unit),
//             a date in Env::date, a text as it is

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use crate::cell::Value;
use crate::document::{Document, Owner, PageRef, ShapeRef, SheetRef};
use crate::edit::{EditError, Transaction};
use crate::formula::{math, Engine};
use crate::names;
use crate::shape::{Text, TextItem};
use crate::sheet::{CellAddr, RowKey, SecKey};
use crate::units::{Dimension, Unit};

/// what fields show that the file does not hold (see the file header)
#[derive(Clone, Debug)]
pub struct Env {
    /// the decimal sign ('.' in English, ',' in German)
    pub decimal: char,
    /// the sign between groups of three digits
    pub group: char,
    /// January .. December
    pub months: [&'static str; 12],
    /// Sunday .. Saturday
    pub days: [&'static str; 7],
    /// the marks of the morning and the afternoon (t, tt)
    pub am_pm: [&'static str; 2],
    /// the date picture of the general format (without the braces): "M/d/yyyy", "dd.MM.yyyy"
    pub date: &'static str,
    /// now in local time (days since 30 Dec 1899; NaN: unknown, NOW() keeps its stored value)
    pub now: f64,
    /// when the drawing was made (local time; NaN: unknown) when its properties do not say
    pub created: f64,
    /// when it was saved last (the same)
    pub saved: f64,
    /// when it was edited last (NaN: when it was saved)
    pub edited: f64,
    /// the file's path ("": not saved yet)
    pub path: String,
    /// local time minus UTC, in days (the properties' times are UTC)
    pub utc_offset: f64,
}

/// English month names
pub const MONTHS_EN: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
/// English day names, Sunday first
pub const DAYS_EN: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

impl Default for Env {
    fn default() -> Env {
        Env {
            decimal: '.',
            group: ',',
            months: MONTHS_EN,
            days: DAYS_EN,
            am_pm: ["AM", "PM"],
            date: "M/d/yyyy",
            now: f64::NAN,
            created: f64::NAN,
            saved: f64::NAN,
            edited: f64::NAN,
            path: String::new(),
            utc_offset: 0.0,
        }
    }
}

/// a value to show
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shown<'a> {
    /// a number in internal units and the unit of its cell
    Num(f64, Option<Unit>),
    /// a text
    Text(&'a str),
    /// nothing (no value)
    Nothing,
}

/// a value in a format picture (see the file header)
pub fn format(v: &Shown, picture: &str, env: &Env) -> String {
    // (JD19) esc(n) is Visio's own code for a general picture (FIELDPICTURE(0) gives "esc(0)",
    // the Format of Visio's callout fields)
    let picture = if is_esc(picture) || is_code(picture) { "" } else { picture };
    match *v {
        Shown::Nothing => String::new(),
        Shown::Text(s) => text_picture(s, picture),
        Shown::Num(x, unit) => {
            if !x.is_finite() {
                return String::new();
            }
            let p = picture.trim();
            if p.contains("{{") {
                return date_picture(x, picture, env);
            }
            if p.is_empty() || p.starts_with('@') {
                return general(x, unit, env);
            }
            if unit == Some(Unit::Date) {
                return date_parts(x, p, env);
            }
            number_picture(x, unit, picture, env)
        }
    }
}

// (JD28) "{<200>}" ...: a date picture by Visio's number
fn is_code(p: &str) -> bool {
    p.trim().strip_prefix("{<").and_then(|r| r.strip_suffix(">}")).is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
}

// the long date in the order of Env::date
fn long_date(env: &Env) -> &'static str {
    if env.date.contains('.') {
        "dddd, d. MMMM yyyy"
    } else if env.date.starts_with('M') {
        "dddd, MMMM d, yyyy"
    } else {
        "dddd d MMMM yyyy"
    }
}

// "esc(0)", "esc(12)" ...: a picture by Visio's number
fn is_esc(p: &str) -> bool {
    let p = p.trim();
    p.len() > 5 && p[..4].eq_ignore_ascii_case("esc(") && p.ends_with(')') && p[4..p.len() - 1].chars().all(|c| c.is_ascii_digit())
}

// ---- texts

fn text_picture(s: &str, picture: &str) -> String {
    if !picture.contains('@') {
        return String::from(s);
    }
    let mut out = String::new();
    let mut it = picture.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '@' => match it.peek() {
                Some('+') => {
                    it.next();
                    out.push_str(&s.to_uppercase());
                }
                Some('-') => {
                    it.next();
                    out.push_str(&s.to_lowercase());
                }
                _ => out.push_str(s),
            },
            '"' => {
                for d in it.by_ref() {
                    if d == '"' {
                        break;
                    }
                    out.push(d);
                }
            }
            '\\' => {
                if let Some(d) = it.next() {
                    out.push(d);
                }
            }
            c => out.push(c),
        }
    }
    out
}

// literal text outside a date's braces: quotes and backslashes removed
fn literal(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        match c {
            '"' => {}
            '\\' => {
                if let Some(d) = it.next() {
                    out.push(d);
                }
            }
            c => out.push(c),
        }
    }
    out
}

// ---- numbers

/// the abbreviation a picture's u shows for a unit
pub fn unit_abbr(u: Unit) -> &'static str {
    match u {
        Unit::Inches | Unit::InchesFrac | Unit::DrawingLength | Unit::PageLength => "in",
        Unit::Feet | Unit::FeetInches => "ft",
        Unit::Yards => "yd",
        Unit::Miles | Unit::MilesFrac => "mi",
        Unit::NauticalMiles => "nmi",
        Unit::Millimeters => "mm",
        Unit::Centimeters => "cm",
        Unit::Meters => "m",
        Unit::Kilometers => "km",
        Unit::Points | Unit::TextLength => "pt",
        Unit::Picas | Unit::PicasPoints => "p",
        Unit::Didots => "dd",
        Unit::Ciceros | Unit::CicerosDidots => "c",
        Unit::Degrees | Unit::DefaultAngle => "°",
        Unit::Radians => "rad",
        Unit::Days | Unit::DefaultDuration => "d",
        Unit::Hours => "h",
        Unit::Minutes => "min",
        Unit::Seconds => "s",
        Unit::Weeks => "w",
        Unit::Percent => "%",
        _ => "",
    }
}

// the unit a value shows in when it is a length, an angle, a duration or an area
fn converts(u: Option<Unit>) -> Option<Unit> {
    let u = u?;
    matches!(u.dimension(), Dimension::Length | Dimension::Angle | Dimension::Duration | Dimension::Area).then_some(u)
}

// the general format of a number
fn general(x: f64, unit: Option<Unit>, env: &Env) -> String {
    match unit {
        Some(Unit::Date) => return date_parts(x, env.date, env),
        Some(Unit::Bool) => return String::from(if x != 0.0 { "TRUE" } else { "FALSE" }),
        Some(Unit::Percent) => {
            let mut s = digits(x * 100.0, 0, 2, false, env);
            s.push('%');
            return s;
        }
        Some(Unit::Currency) => return digits(x, 2, 2, true, env),
        _ => {}
    }
    match converts(unit) {
        Some(u) => {
            let mut s = digits(u.from_internal(x), 0, 4, false, env);
            let a = unit_abbr(u);
            if !a.is_empty() {
                if a != "°" {
                    s.push(' ');
                }
                s.push_str(a);
            }
            s
        }
        None => digits(x, 0, 4, false, env),
    }
}

// a number with at least `min` and at most `max` decimals, optionally grouped
fn digits(x: f64, min: usize, max: usize, group: bool, env: &Env) -> String {
    let (int, mut frac) = round_split(x.abs(), max);
    while frac.len() > min && frac.ends_with('0') {
        frac.pop();
    }
    let mut out = String::new();
    if x < 0.0 && (int.bytes().any(|b| b != b'0') || frac.bytes().any(|b| b != b'0')) {
        out.push('-');
    }
    out.push_str(&if group { grouped(&int, env.group) } else { int });
    if !frac.is_empty() {
        out.push(env.decimal);
        out.push_str(&frac);
    }
    out
}

// |x| rounded to n decimals: the integer digits and n decimal digits. (JD31) As Visio rounds: the
// value taken at 15 significant digits, a half rounded away from zero -- 3682.5 mm, which the way
// through inches makes 3682.4999999999995, shows 3683 as in Visio (the exact binary value rounded,
// halves to even, gave 3682)
fn round_split(x: f64, n: usize) -> (String, String) {
    let n = n.min(15);
    if !x.is_finite() {
        return (alloc::format!("{x}"), String::new());
    }
    // d.dddddddddddddde±X: the 15 significant digits d and the place of the first one
    let e = alloc::format!("{:.14e}", x.abs());
    let (mant, exp) = e.split_once('e').unwrap_or((e.as_str(), "0"));
    let sig: Vec<u8> = mant.bytes().filter(u8::is_ascii_digit).map(|b| b - b'0').collect();
    // digits before the point: sig[i] has the place 10^(point - 1 - i)
    let point = exp.parse::<i64>().unwrap_or(0) + 1;
    let at = |i: i64| if i >= 0 && (i as usize) < sig.len() { sig[i as usize] } else { 0 };
    // the places 10^top .. 10^-n, top at least 10^0
    let top = (point - 1).max(0);
    let mut d: Vec<u8> = (-(n as i64)..=top).rev().map(|p| at(point - 1 - p)).collect();
    if at(point + n as i64) >= 5 {
        let mut k = d.len();
        loop {
            if k == 0 {
                d.insert(0, 1);
                break;
            }
            k -= 1;
            if d[k] == 9 {
                d[k] = 0;
            } else {
                d[k] += 1;
                break;
            }
        }
    }
    let cut = d.len() - n;
    let int: String = d[..cut].iter().map(|&b| (b'0' + b) as char).collect();
    let frac: String = d[cut..].iter().map(|&b| (b'0' + b) as char).collect();
    let int = match int.trim_start_matches('0') {
        "" => String::from("0"),
        t => String::from(t),
    };
    (int, frac)
}

fn grouped(int: &str, sep: char) -> String {
    let b = int.as_bytes();
    let mut out = String::new();
    for (k, c) in b.iter().enumerate() {
        if k > 0 && (b.len() - k) % 3 == 0 {
            out.push(sep);
        }
        out.push(*c as char);
    }
    out
}

// a picture's sections: split at ';' outside quotes
fn sections(p: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut start, mut quoted, mut esc) = (0, false, false);
    for (i, c) in p.char_indices() {
        if esc {
            esc = false;
            continue;
        }
        match c {
            '\\' => esc = true,
            '"' => quoted = !quoted,
            ';' if !quoted => {
                out.push(&p[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&p[start..]);
    out
}

enum Tok {
    Lit(String),
    Num,
    Unit(bool),
    Percent,
}

fn number_picture(x: f64, unit: Option<Unit>, picture: &str, env: &Env) -> String {
    let secs = sections(picture);
    let (pic, mut v, signed) = if x < 0.0 && secs.len() > 1 {
        (secs[1], -x, false)
    } else if x == 0.0 && secs.len() > 2 {
        (secs[2], x, false)
    } else {
        (secs[0], x, true)
    };
    let shown_unit = converts(unit);
    if let Some(u) = shown_unit {
        v = u.from_internal(v);
    }
    // the picture's parts: literals, the number (at its first digit), units, percent
    let mut toks: Vec<Tok> = Vec::new();
    let (mut int0, mut frac0, mut frac_hash) = (0usize, 0usize, 0usize);
    let (mut group, mut point, mut have_num, mut in_digits) = (false, false, false, false);
    let mut lit = String::new();
    let flush = |lit: &mut String, toks: &mut Vec<Tok>| {
        if !lit.is_empty() {
            toks.push(Tok::Lit(core::mem::take(lit)));
        }
    };
    let mut it = pic.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '0' | '#' => {
                if !have_num {
                    flush(&mut lit, &mut toks);
                    toks.push(Tok::Num);
                    have_num = true;
                }
                in_digits = true;
                match (point, c) {
                    (false, '0') => int0 += 1,
                    (true, '0') => frac0 += 1,
                    (true, _) => frac_hash += 1,
                    _ => {}
                }
            }
            '.' if !point && (in_digits || matches!(it.peek(), Some('0' | '#'))) => {
                if !have_num {
                    flush(&mut lit, &mut toks);
                    toks.push(Tok::Num);
                    have_num = true;
                }
                point = true;
                in_digits = true;
            }
            ',' if in_digits && !point => group = true,
            '%' => {
                flush(&mut lit, &mut toks);
                toks.push(Tok::Percent);
                v *= 100.0;
                in_digits = false;
            }
            'u' | 'U' => {
                flush(&mut lit, &mut toks);
                if it.peek() == Some(&c) {
                    it.next();
                }
                toks.push(Tok::Unit(c == 'U'));
                in_digits = false;
            }
            '"' => {
                for d in it.by_ref() {
                    if d == '"' {
                        break;
                    }
                    lit.push(d);
                }
                in_digits = false;
            }
            '\\' => {
                if let Some(d) = it.next() {
                    lit.push(d);
                }
                in_digits = false;
            }
            c => {
                lit.push(c);
                in_digits = false;
            }
        }
    }
    flush(&mut lit, &mut toks);
    // the number
    let (int, mut frac) = round_split(v.abs(), frac0 + frac_hash);
    while frac.len() > frac0 && frac.ends_with('0') {
        frac.pop();
    }
    let mut int = String::from(int.trim_start_matches('0'));
    // the picture's zeros before the digits, at once (one insert at the front each was
    // quadratic in their number)
    if int.len() < int0 {
        int = "0".repeat(int0 - int.len()) + &int;
    }
    let mut num = String::new();
    let nonzero = int.bytes().any(|b| b != b'0') || frac.bytes().any(|b| b != b'0');
    if signed && v < 0.0 && nonzero {
        num.push('-');
    }
    num.push_str(&if group { grouped(&int, env.group) } else { int });
    if !frac.is_empty() {
        num.push(env.decimal);
        num.push_str(&frac);
    }
    let mut out = String::new();
    for t in toks {
        match t {
            Tok::Lit(s) => out.push_str(&s),
            Tok::Num => out.push_str(&num),
            Tok::Percent => out.push('%'),
            Tok::Unit(upper) => {
                let a = shown_unit.map_or("", unit_abbr);
                if upper {
                    out.push_str(&a.to_uppercase());
                } else {
                    out.push_str(a);
                }
            }
        }
    }
    if !have_num {
        out.insert_str(0, &num);
    }
    out
}

// ---- dates

/// the days since 30 December 1899 of a date and time (Visio's date values)
pub fn ole_days(year: i64, month: u32, day: u32, hour: u32, min: u32, sec: u32) -> f64 {
    let days = days_from_civil(year, month, day) + 25_569;
    days as f64 + (hour as f64 * 3600.0 + min as f64 * 60.0 + sec as f64) / 86_400.0
}

/// (JD22) a date and time as Visio writes it into V of a cell with U="DATE", to the second:
/// "2026-12-02T20:19:56" (None outside the years 1 .. 9999).  Visio 16 takes a plain number there
/// for 0, 30 December 1899
pub fn date_iso(days: f64) -> Option<String> {
    if !(-693_593.0..2_958_466.0).contains(&days) {
        return None;
    }
    let (y, mo, d, h, mi, s, _) = civil(days);
    (1..=9999).contains(&y).then(|| alloc::format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}"))
}

/// (JD22) the days of a date in exactly that spelling (None: any other, so that a value read and
/// written again is the same text)
pub fn iso_date(text: &str) -> Option<f64> {
    let b = text.as_bytes();
    let n = |r: core::ops::Range<usize>| b.get(r).filter(|x| x.iter().all(u8::is_ascii_digit)).map(|x| x.iter().fold(0u32, |v, c| v * 10 + (c - b'0') as u32));
    if b.len() != 19 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let (mo, d, h, mi, s) = (n(5..7)?, n(8..10)?, n(11..13)?, n(14..16)?, n(17..19)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || s > 59 {
        return None;
    }
    let x = ole_days(n(0..4)? as i64, mo, d, h, mi, s);
    (date_iso(x).as_deref() == Some(text)).then_some(x)
}

/// a date value as (year, month, day, hour, minute, second, weekday with Sunday 0)
pub fn civil(days: f64) -> (i64, u32, u32, u32, u32, u32, u32) {
    let mut d = math::floor(days) as i64;
    let mut secs = math::round((days - d as f64) * 86_400.0) as i64;
    if secs >= 86_400 {
        d += 1;
        secs -= 86_400;
    }
    let (y, m, dd) = civil_from_days(d - 25_569);
    // 30 Dec 1899 was a Saturday
    let wd = (d + 6).rem_euclid(7) as u32;
    (y, m, dd, (secs / 3600) as u32, (secs / 60 % 60) as u32, (secs % 60) as u32, wd)
}

// days since 1970-01-01 (H. Hinnant's algorithms)
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d)
}

fn date_picture(x: f64, picture: &str, env: &Env) -> String {
    let mut out = String::new();
    let mut rest = picture;
    while let Some(p) = rest.find("{{") {
        out.push_str(&literal(&rest[..p]));
        let inner = &rest[p + 2..];
        match inner.find("}}") {
            Some(e) => {
                out.push_str(&date_parts(x, &inner[..e], env));
                rest = &inner[e + 2..];
            }
            None => {
                out.push_str(&date_parts(x, inner, env));
                rest = "";
            }
        }
    }
    out.push_str(&literal(rest));
    out
}

fn first_chars(s: &str, n: usize) -> &str {
    match s.char_indices().nth(n) {
        Some((i, _)) => &s[..i],
        None => s,
    }
}

// the date and time parts of a picture (inside the braces)
fn date_parts(x: f64, pat: &str, env: &Env) -> String {
    use core::fmt::Write as _;
    let (y, mo, d, h, mi, s, wd) = civil(x);
    let month = env.months[(mo as usize + 11) % 12];
    let day = env.days[wd as usize % 7];
    let mut out = String::new();
    let cs: Vec<char> = pat.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c == '\'' || c == '"' {
            // literal up to the closing quote
            let mut j = i + 1;
            while j < cs.len() && cs[j] != c {
                out.push(cs[j]);
                j += 1;
            }
            i = j + 1;
            continue;
        }
        let mut n = 1;
        while i + n < cs.len() && cs[i + n] == c {
            n += 1;
        }
        let two = |out: &mut String, v: u32| {
            let _ = if n >= 2 { write!(out, "{v:02}") } else { write!(out, "{v}") };
        };
        match c {
            'y' => {
                let _ = if n <= 2 { write!(out, "{:02}", y.rem_euclid(100)) } else { write!(out, "{y:04}") };
            }
            'M' if n >= 4 => out.push_str(month),
            'M' if n == 3 => out.push_str(first_chars(month, 3)),
            'M' => two(&mut out, mo),
            'd' if n == 5 && !env.date.contains("ddddd") => out.push_str(&date_parts(x, env.date, env)),
            'd' if n == 6 => out.push_str(&date_parts(x, long_date(env), env)),
            'd' if n >= 4 => out.push_str(day),
            'd' if n == 3 => out.push_str(first_chars(day, 3)),
            'd' => two(&mut out, d),
            'H' => two(&mut out, h),
            'h' => two(&mut out, (h + 11) % 12 + 1),
            'm' => two(&mut out, mi),
            's' => two(&mut out, s),
            't' => {
                let m = env.am_pm[(h >= 12) as usize];
                out.push_str(if n >= 2 { m } else { first_chars(m, 1) });
            }
            _ => {
                for _ in 0..n {
                    out.push(c);
                }
            }
        }
        i += n;
    }
    out
}

// ---- fields of a shape

fn field_addr(ix: u32, cell: crate::strings::Sym) -> CellAddr {
    CellAddr::row(SecKey::one(names::FIELD), RowKey::Index(ix), cell)
}

/// the text Field row ix of a sheet shows: its value in its format ("" for an error)
pub fn shown(doc: &Document, sheet: SheetRef, ix: u32) -> String {
    let r = doc.resolve(sheet, &field_addr(ix, names::VALUE));
    if r.error().is_some() {
        return String::new();
    }
    let v = match r.value() {
        Value::Num(x) => Shown::Num(x, r.unit()),
        Value::Text(s) => Shown::Text(doc.str(s)),
        Value::Absent => Shown::Nothing,
    };
    format(&v, picture(doc, sheet, ix), &doc.fields)
}

/// (JD22 pages) the text Field row ix of a sheet on a background page shows where the background
/// is drawn under the foreground page `page`: a page field (`PAGENUMBER()`, `PAGENAME()`,
/// `PAGENAME(1)`) shows that page, so that one page number on a background page numbers every
/// page that uses it (as Visio does, Annahme); None for any other field (it shows as `shown` says)
pub fn shown_under(doc: &Document, sheet: SheetRef, ix: u32, page: PageRef) -> Option<String> {
    let f = doc.resolve(sheet, &field_addr(ix, names::VALUE)).cell?.formula.expr()?;
    let f: String = doc.str(f).chars().filter(|c| !c.is_whitespace()).collect::<String>().to_ascii_uppercase();
    let pg = doc.page(page)?;
    let v = match f.as_str() {
        "PAGENUMBER()" => Shown::Num(doc.foreground_pages().position(|q| q == page).map_or(0.0, |i| (i + 1) as f64), None),
        "PAGENAME()" | "PAGENAME(0)" => Shown::Text(pg.header.name.or(pg.header.name_u).map_or("", |n| doc.str(n))),
        "PAGENAME(1)" => Shown::Text(pg.header.name_u.or(pg.header.name).map_or("", |n| doc.str(n))),
        _ => return None,
    };
    Some(format(&v, picture(doc, sheet, ix), &doc.fields))
}

/// the format picture of Field row ix ("" for none)
pub fn picture(doc: &Document, sheet: SheetRef, ix: u32) -> &str {
    match doc.resolve(sheet, &field_addr(ix, names::FORMAT)).value() {
        Value::Text(s) => doc.str(s),
        _ => "",
    }
}

/// the text inside a <fld ...>text</fld> element (a field as Visio writes it, kept as XML)
pub fn cached(xml: &str) -> Option<String> {
    let t = xml.trim_start();
    if !(t.starts_with("<fld") || t.contains(":fld")) {
        return None;
    }
    let open_end = t.find('>')?;
    if t[..open_end].ends_with('/') {
        return Some(String::new());
    }
    let close = t.rfind("</")?;
    if close < open_end {
        return None;
    }
    Some(crate::render::unescape(&t[open_end + 1..close]))
}

/// a run of a shape's text
#[derive(Clone, Debug, PartialEq)]
pub enum Seg {
    /// characters (the marks between them left out)
    Text(String),
    /// a field: its item in Text::items and the text it shows
    Field {
        /// the index into the text's items
        item: usize,
        /// what it shows
        text: String,
    },
}

impl Seg {
    /// the text the run shows
    pub fn text(&self) -> &str {
        match self {
            Seg::Text(t) => t,
            Seg::Field { text, .. } => text,
        }
    }
}

/// the runs of a text (`sheet`: the shape's, for the values of its fields)
pub fn segments_of(doc: &Document, sheet: SheetRef, text: &Text) -> Vec<Seg> {
    let mut out: Vec<Seg> = Vec::new();
    for (k, it) in text.items.iter().enumerate() {
        match it {
            TextItem::Chars(c) => match out.last_mut() {
                Some(Seg::Text(s)) => s.push_str(c),
                _ => out.push(Seg::Text(String::from(&**c))),
            },
            TextItem::Field(ix) => out.push(Seg::Field { item: k, text: shown(doc, sheet, *ix) }),
            TextItem::Other(x) => {
                if let Some(t) = cached(doc.str(*x)) {
                    out.push(Seg::Field { item: k, text: t });
                }
            }
            TextItem::Cp(_) | TextItem::Pp(_) | TextItem::Tp(_) => {}
        }
    }
    out
}

/// the runs of a shape's text (its master's when it has none of its own)
pub fn segments(doc: &Document, shape: ShapeRef) -> Vec<Seg> {
    match doc.shape(shape).and_then(|s| s.text()) {
        Some(t) => segments_of(doc, SheetRef::Shape(shape), t),
        None => Vec::new(),
    }
}

/// the text of a shape as it shows, fields included
pub fn plain(doc: &Document, shape: ShapeRef) -> String {
    segments(doc, shape).iter().map(|s| s.text()).collect()
}

/// what a field holds (its Type cell)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// a text (Type 0)
    Text,
    /// a number, also a length or an angle (Type 2)
    Number,
    /// a date or a time (Type 5)
    Date,
    /// a duration (Type 6)
    Duration,
    /// an amount of money (Type 7)
    Currency,
}

impl Kind {
    /// the Type cell's value
    pub fn code(self) -> f64 {
        match self {
            Kind::Text => 0.0,
            Kind::Number => 2.0,
            Kind::Date => 5.0,
            Kind::Duration => 6.0,
            Kind::Currency => 7.0,
        }
    }
}

/// a new field
#[derive(Clone, Copy, Debug)]
pub struct Spec<'a> {
    /// the Value cell's formula (Width, PAGENAME(), NOW(), Prop.Cost ...)
    pub formula: &'a str,
    /// the format picture ("" the general format, written as Visio has it: "esc(1)", "{<200>}", "@")
    pub format: &'a str,
    /// the unit the value shows in (MM, DEG, DATE ...; None: a plain number; a text: STR)
    pub unit: Option<Unit>,
    /// what it holds
    pub kind: Kind,
}

// the item index and the byte in it where a text's shown position `at` lies (positions inside
// a field go behind it; None: at the end, in front of Visio's end mark)
fn place(doc: &Document, sheet: SheetRef, text: &Text, at: Option<usize>) -> (usize, usize) {
    let end = || {
        for (k, it) in text.items.iter().enumerate().rev() {
            match it {
                TextItem::Chars(c) if c.ends_with('\n') => return (k, c.len() - 1),
                TextItem::Chars(c) if !c.is_empty() => return (k + 1, 0),
                TextItem::Field(_) | TextItem::Other(_) => return (k + 1, 0),
                _ => {}
            }
        }
        (text.items.len(), 0)
    };
    let Some(at) = at else { return end() };
    let mut pos = 0usize;
    for (k, it) in text.items.iter().enumerate() {
        match it {
            TextItem::Chars(c) => {
                let n = c.chars().count();
                if at <= pos + n {
                    let byte = c.char_indices().nth(at - pos).map_or(c.len(), |(b, _)| b);
                    return (k, byte);
                }
                pos += n;
            }
            TextItem::Field(ix) => {
                if at <= pos {
                    return (k, 0);
                }
                pos += shown(doc, sheet, *ix).chars().count();
                if at < pos {
                    return (k + 1, 0);
                }
            }
            TextItem::Other(x) => {
                if let Some(t) = cached(doc.str(*x)) {
                    if at <= pos {
                        return (k, 0);
                    }
                    pos += t.chars().count();
                    if at < pos {
                        return (k + 1, 0);
                    }
                }
            }
            _ => {}
        }
    }
    end()
}

/// the mark of Field row N in a text written as source (MARK_OPEN N MARK_CLOSE: "{fld 0}"), as
/// the stencil build tool reads a master's text and the instance of such a master gets it (JD15)
pub const MARK_OPEN: &str = "{fld ";
/// the end of a field mark (MARK_OPEN)
pub const MARK_CLOSE: char = '}';
/// (JD28) the mark of a character run in a text written as source ("{cp 1}"): from there on
/// Character row N applies (Visio's `<cp IX='N'/>`), e.g. a bold name over a plain title
pub const CP_OPEN: &str = "{cp ";

/// a text written with field marks ("Länge: {fld 0}") as characters and fields: "{fld N}" with N
/// a row index (decimal digits) is the mark of Field row N, (JD28) "{cp N}" the start of
/// Character row N's run; everything else stays characters (also a "{" that starts no such mark).
/// A text with run marks always starts with one (Cp(0) put before it when it has none there):
/// Visio 16 gives the runs the wrong places in a text whose first run is not marked
pub fn marked(s: &str) -> Text {
    let mut items = Vec::new();
    let mut chars = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('{') {
        let tail = &rest[i..];
        let (open, field) = if tail.starts_with(MARK_OPEN) {
            (MARK_OPEN.len(), true)
        } else if tail.starts_with(CP_OPEN) {
            (CP_OPEN.len(), false)
        } else {
            (0, false)
        };
        let after = &tail[open..];
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        let ix = after[..digits].parse::<u32>().ok().filter(|_| open > 0 && after[digits..].starts_with(MARK_CLOSE));
        match ix {
            Some(ix) => {
                chars.push_str(&rest[..i]);
                if !chars.is_empty() {
                    items.push(TextItem::Chars(Box::from(chars.as_str())));
                    chars.clear();
                }
                items.push(if field { TextItem::Field(ix) } else { TextItem::Cp(ix) });
                rest = &after[digits + MARK_CLOSE.len_utf8()..];
            }
            None => {
                chars.push_str(&rest[..i + 1]);
                rest = &rest[i + 1..];
            }
        }
    }
    chars.push_str(rest);
    if !chars.is_empty() || items.is_empty() {
        items.push(TextItem::Chars(Box::from(chars.as_str())));
    }
    if items.iter().any(|i| matches!(i, TextItem::Cp(_))) && !matches!(items.first(), Some(TextItem::Cp(_))) {
        items.insert(0, TextItem::Cp(0));
    }
    Text { items, extras: crate::Extras::new() }
}

/// the Field rows a text's marks name (the IX of each TextItem::Field, in text order)
pub fn marks(text: &Text) -> Vec<u32> {
    text.items.iter().filter_map(|i| if let TextItem::Field(ix) = i { Some(*ix) } else { None }).collect()
}

/// a text with `item` put in at a shown position (fields count with the text they show; a
/// position inside a field goes behind it; None: at the end, in front of the last line break)
pub fn insert_item(doc: &Document, sheet: SheetRef, text: &Text, at: Option<usize>, item: TextItem) -> Text {
    let (k, byte) = place(doc, sheet, text, at);
    let mut t = text.clone();
    match t.items.get(k) {
        Some(TextItem::Chars(c)) if byte > 0 && byte < c.len() => {
            let (a, b) = (Box::<str>::from(&c[..byte]), Box::<str>::from(&c[byte..]));
            t.items[k] = TextItem::Chars(a);
            t.items.insert(k + 1, item);
            t.items.insert(k + 2, TextItem::Chars(b));
        }
        Some(TextItem::Chars(c)) if byte >= c.len() => t.items.insert(k + 1, item),
        _ => t.items.insert(k.min(t.items.len()), item),
    }
    t
}

// ---- the order of the Field rows (see the file header)

// the Field rows a sheet really has, as Visio counts them
fn row_ixs(doc: &Document, sheet: SheetRef) -> Vec<u32> {
    doc.rows(sheet, SecKey::one(names::FIELD)).iter().filter_map(|r| if let RowKey::Index(i) = r.key { Some(i) } else { None }).collect()
}

// where the digits of IX stand in a <fld IX='n'>text</fld> kept as XML; None: no fld element,
// Some(None): one without IX
fn fld_ix(xml: &str) -> Option<Option<(usize, usize)>> {
    let lead = xml.len() - xml.trim_start().len();
    let tag = xml[lead..].strip_prefix('<')?;
    let tag = &tag[..tag.find('>')?];
    let name = tag.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("");
    if name.rsplit_once(':').map_or(name, |(_, l)| l) != "fld" {
        return None;
    }
    let at = |q: &str| tag.find(q).map(|p| p + q.len());
    let Some(p) = at(" IX='").or_else(|| at(" IX=\"")) else { return Some(None) };
    let n = tag[p..].bytes().take_while(u8::is_ascii_digit).count();
    Some((n > 0).then_some((lead + 1 + p, lead + 1 + p + n)))
}

// the field marks of a text: the item and the Field row it names (a fld without IX: the one
// Visio gives it); marks whose row the sheet does not have have None
fn mark_rows(doc: &Document, rows: &[u32], text: &Text) -> Vec<(usize, Option<u32>)> {
    let mut out = Vec::new();
    for (k, it) in text.items.iter().enumerate() {
        let ix = match it {
            TextItem::Field(ix) => Some(*ix),
            TextItem::Other(x) => {
                let x = doc.str(*x);
                match fld_ix(x) {
                    Some(Some((a, b))) => x[a..b].parse().ok(),
                    Some(None) => rows.get(out.len()).copied(),
                    None => continue,
                }
            }
            _ => continue,
        };
        out.push((k, ix.filter(|i| rows.contains(i))));
    }
    out
}

/// (file header: the order of the rows) the marks of a drawing just read name the rows Visio 16
/// shows there: the n-th mark of a text the n-th Field row its shape really has (inherited and own
/// rows by rising IX, without the deleted ones).  Files of Visio and of this crate are in that order
/// already; a mark past the last row stays as it is
pub fn count_marks(doc: &mut Document) {
    let mut owners: Vec<Owner> = doc.masters().map(Owner::Master).collect();
    owners.extend(doc.pages().map(Owner::Page));
    let mut todo: Vec<(ShapeRef, usize, u32)> = Vec::new();
    for o in owners {
        for s in doc.all_shapes(o) {
            let Some(text) = doc.shape(s).and_then(|x| x.data().text.as_ref()) else { continue };
            if !text.items.iter().any(|i| matches!(i, TextItem::Field(_) | TextItem::Other(_))) {
                continue;
            }
            let rows = row_ixs(doc, SheetRef::Shape(s));
            for ((k, ix), want) in mark_rows(doc, &rows, text).into_iter().zip(&rows) {
                if ix != Some(*want) {
                    todo.push((s, k, *want));
                }
            }
        }
    }
    for (s, k, ix) in todo {
        if let Some(t) = doc.tree_mut(s.owner).and_then(|t| t.data_mut(s.slot)).and_then(|d| d.text.as_mut()) {
            t.items[k] = TextItem::Field(ix);
        }
    }
}

/// before `text` becomes the text of `shape` (ops::set_text): its Field rows in the order of the
/// marks (file header) -> the text with its marks counting 0, 1, 2 ...
pub(crate) fn order_rows(tx: &mut Transaction, shape: ShapeRef, mut text: Text) -> Result<Text, EditError> {
    let sheet = SheetRef::Shape(shape);
    let sk = SecKey::one(names::FIELD);
    let doc = tx.doc();
    let rows = row_ixs(doc, sheet);
    // a mark without a row is a box in Visio: the characters it shows stay, the mark goes
    let marks = mark_rows(doc, &rows, &text);
    for &(k, _) in marks.iter().rev().filter(|m| m.1.is_none()) {
        match &text.items[k] {
            TextItem::Other(x) => text.items[k] = TextItem::Chars(cached(doc.str(*x)).unwrap_or_default().into_boxed_str()),
            _ => {
                text.items.remove(k);
            }
        }
    }
    if rows.is_empty() {
        return Ok(text);
    }
    let marks = mark_rows(doc, &rows, &text);
    let named: Vec<u32> = marks.iter().filter_map(|m| m.1).collect();
    // the rows whose mark goes: those of the text there was
    let old = doc.shape(shape).and_then(|s| s.text()).map(|t| mark_rows(doc, &rows, t)).unwrap_or_default();
    let lost: Vec<u32> = old.iter().filter_map(|m| m.1).filter(|ix| !named.contains(ix)).collect();
    if named.is_empty() {
        if !lost.is_empty() {
            own_rows_out(tx, shape, &lost)?;
        }
        return Ok(text);
    }
    let read = if lost.is_empty() { Default::default() } else { tx.rows_read(sheet, sk, true) };
    let mut want = named.clone();
    want.extend(rows.iter().filter(|ix| !named.contains(ix) && (!lost.contains(ix) || read.contains(ix))));
    let counts = rows.iter().enumerate().all(|(n, ix)| n as u32 == *ix);
    if counts && rows.starts_with(&want) {
        // in order; rows that go stand at the end (an inherited one gets its Del="1")
        for ix in &rows[want.len()..] {
            tx.delete_row(sheet, sk, RowKey::Index(*ix))?;
        }
        return Ok(text);
    }
    tx.arrange_rows(sheet, sk, &want)?;
    for (n, &(k, _)) in marks.iter().enumerate() {
        let new = match &text.items[k] {
            TextItem::Other(x) => {
                let x = String::from(tx.doc().str(*x));
                match fld_ix(&x) {
                    Some(Some((a, b))) => TextItem::Other(tx.intern(&alloc::format!("{}{n}{}", &x[..a], &x[b..]))),
                    _ => continue,
                }
            }
            _ => TextItem::Field(n as u32),
        };
        text.items[k] = new;
    }
    Ok(text)
}

// a shape whose text has no field any more: its own Field rows go, an instance has its master's
// again (no mark counts them).  They stay when one of them was no field of the text or a formula
// of the shape's own or of another shape reads one
fn own_rows_out(tx: &mut Transaction, shape: ShapeRef, lost: &[u32]) -> Result<(), EditError> {
    let sheet = SheetRef::Shape(shape);
    let sk = SecKey::one(names::FIELD);
    let doc = tx.doc();
    let Some(sec) = doc.sheet(sheet).and_then(|s| s.section(sk)) else { return Ok(()) };
    let theirs = doc.master_shape_of(shape).map(|m| row_ixs(doc, SheetRef::Shape(m))).unwrap_or_default();
    let other = sec.rows.iter().any(|r| !r.del && !matches!(r.key, RowKey::Index(i) if lost.contains(&i) || theirs.contains(&i)));
    if other || !tx.rows_read(sheet, sk, false).is_empty() {
        return Ok(());
    }
    tx.drop_section(sheet, sk)
}

/// a new field in a shape's text at the shown position `at` (None: at its end, on a line of
/// its own when the text has words): a Field row with the formula, the format and the type,
/// computed at once, and its mark in the text -> the row's IX (the number of fields before it)
pub fn insert(tx: &mut Transaction, eng: &mut Engine, shape: ShapeRef, at: Option<usize>, spec: &Spec) -> Result<u32, EditError> {
    let sheet = SheetRef::Shape(shape);
    let old = tx.doc().shape(shape).ok_or(EditError::NoShape)?.text().cloned().unwrap_or_default();
    let key = tx.add_row(sheet, SecKey::one(names::FIELD), None, None)?;
    let RowKey::Index(ix) = key else { return Err(EditError::Invalid) };
    let (first, unit) = match spec.kind {
        Kind::Text => (Value::Text(tx.intern("")), Some(Unit::Str)),
        _ => (Value::Num(0.0), spec.unit),
    };
    tx.set_constant(sheet, &field_addr(ix, names::VALUE), first, unit)?;
    tx.set_formula(sheet, &field_addr(ix, names::VALUE), spec.formula)?;
    // Visio shows nothing for a field whose Format is empty (file header)
    let format = match (spec.format, spec.kind) {
        ("", Kind::Text) => "@",
        ("", Kind::Date) => "{<200>}",
        ("", _) => "esc(1)",
        (f, _) => f,
    };
    tx.set_string(sheet, &field_addr(ix, names::FORMAT), format)?;
    tx.set_constant(sheet, &field_addr(ix, names::TYPE), Value::Num(spec.kind.code()), None)?;
    let mut base = old;
    let text = match at {
        Some(_) => insert_item(tx.doc(), sheet, &base, at, TextItem::Field(ix)),
        None => {
            let now: String = segments_of(tx.doc(), sheet, &base).iter().map(|s| s.text()).collect();
            let end_mark = now.ends_with('\n');
            let body = now.strip_suffix('\n').unwrap_or(&now);
            let new_line = !body.is_empty() && !body.ends_with('\n');
            if end_mark {
                if new_line {
                    base = insert_item(tx.doc(), sheet, &base, None, TextItem::Chars(Box::from("\n")));
                }
                insert_item(tx.doc(), sheet, &base, None, TextItem::Field(ix))
            } else {
                // no end mark: behind everything
                if new_line {
                    base.items.push(TextItem::Chars(Box::from("\n")));
                }
                base.items.push(TextItem::Field(ix));
                base
            }
        }
    };
    eng.recalc_cells(tx, &[(sheet, field_addr(ix, names::VALUE))])?;
    // the row goes where the mark stands among the others
    let nth = mark_rows(tx.doc(), &row_ixs(tx.doc(), sheet), &text).iter().filter_map(|m| m.1).position(|i| i == ix).ok_or(EditError::Invalid)?;
    crate::ops::set_text(tx, eng, shape, text)?;
    Ok(nth as u32)
}

// ---- the document's properties

/// the document's properties (docProps/core.xml, docProps/app.xml); dates as days since
/// 30 Dec 1899 in local time (Env::utc_offset), None when the part does not say
#[derive(Clone, Debug, Default)]
pub struct Props {
    pub title: String,
    pub subject: String,
    pub creator: String,
    pub keywords: String,
    pub description: String,
    pub category: String,
    pub manager: String,
    pub company: String,
    pub hyperlink_base: String,
    pub created: Option<f64>,
    pub modified: Option<f64>,
    pub printed: Option<f64>,
}

// the text of the first element with this local name ("" when it is empty, None when missing)
fn elem_text(xml: &str, local: &str) -> Option<String> {
    let mut rest = xml;
    while let Some(p) = rest.find('<') {
        let tag = &rest[p + 1..];
        let end = tag.find('>')?;
        let head = &tag[..end];
        let name = head.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("");
        let lname = name.rsplit_once(':').map_or(name, |(_, l)| l);
        if !head.starts_with('/') && !head.starts_with('?') && lname == local {
            if head.ends_with('/') {
                return Some(String::new());
            }
            let body = &tag[end + 1..];
            let close = body.find("</")?;
            return Some(crate::render::unescape(&body[..close]));
        }
        rest = &tag[end..];
    }
    None
}

// a W3CDTF time (2026-11-19T10:20:30Z, ...+01:00) as days since 30 Dec 1899, UTC
fn w3c_days(s: &str) -> Option<f64> {
    let s = s.trim();
    let num = |a: usize, b: usize| -> Option<u32> { s.get(a..b)?.parse().ok() };
    let y: i64 = s.get(0..4)?.parse().ok()?;
    let (mo, d) = (num(5, 7).unwrap_or(1), num(8, 10).unwrap_or(1));
    let (h, mi, sec) = if s.len() >= 16 { (num(11, 13)?, num(14, 16)?, num(17, 19).unwrap_or(0)) } else { (0, 0, 0) };
    let mut v = ole_days(y, mo, d, h, mi, sec);
    if let Some(tail) = s.get(19..) {
        let tail = tail.trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
        if let Some(sign) = tail.chars().next().filter(|c| *c == '+' || *c == '-') {
            let oh: f64 = tail.get(1..3).and_then(|x| x.parse().ok()).unwrap_or(0.0);
            let om: f64 = tail.get(4..6).and_then(|x| x.parse().ok()).unwrap_or(0.0);
            let off = (oh * 60.0 + om) / 1440.0;
            // local = UTC + offset
            v -= if sign == '+' { off } else { -off };
        }
    }
    Some(v)
}

fn part_text<'d>(doc: &'d Document, kind: &str) -> Option<&'d str> {
    doc.parts
        .iter()
        .find(|p| doc.str(p.content_type).contains(kind) || doc.str(p.rel_type).ends_with(kind))
        .and_then(|p| core::str::from_utf8(&p.data).ok())
}

/// the document's properties (see Props)
pub fn props(doc: &Document) -> Props {
    let mut p = Props::default();
    let off = doc.fields.utc_offset;
    if let Some(x) = part_text(doc, "core-properties") {
        let t = |n: &str| elem_text(x, n).unwrap_or_default();
        p.title = t("title");
        p.subject = t("subject");
        p.creator = t("creator");
        p.keywords = t("keywords");
        p.description = t("description");
        p.category = t("category");
        let date = |n: &str| elem_text(x, n).and_then(|s| w3c_days(&s)).map(|v| v + off);
        p.created = date("created");
        p.modified = date("modified");
        p.printed = date("lastPrinted");
    }
    if let Some(x) = part_text(doc, "extended-properties") {
        let t = |n: &str| elem_text(x, n).unwrap_or_default();
        p.manager = t("Manager");
        p.company = t("Company");
        p.hyperlink_base = t("HyperlinkBase");
    }
    p
}

// the functions whose value comes from the document's properties (or the file), not from cells
const DOC_FUNCS: [&str; 17] = [
    "TITLE(", "SUBJECT(", "CREATOR(", "KEYWORDS(", "DESCRIPTION(", "CATEGORY(", "MANAGER(", "COMPANY(", "HYPERLINKBASE(",
    "DOCCREATION(", "DOCLASTSAVE(", "DOCLASTPRINT(", "DOCLASTEDIT(", "FILENAME(", "DIRECTORY(", "PAGECOUNT(", "NOW(",
];

/// (JD31) the Value cells of the Field rows on the drawing's pages whose formula reads the
/// document's properties, the file or the page count (TITLE(), CREATOR(), DOCLASTSAVE(),
/// FILENAME(), PAGECOUNT() ...): nothing in the cells tells the engine when these change, so
/// whoever changes them (Datei › Eigenschaften, the title blocks of stencils/title_blocks)
/// recalculates these cells (Engine::recalc_cells)
pub fn document_fields(doc: &Document) -> Vec<(SheetRef, CellAddr)> {
    let mut out = Vec::new();
    for page in doc.pages() {
        for s in doc.all_shapes(Owner::Page(page)) {
            let sheet = SheetRef::Shape(s);
            for ix in row_ixs(doc, sheet) {
                let a = field_addr(ix, names::VALUE);
                let r = doc.resolve(sheet, &a);
                let Some(crate::cell::Formula::Expr(f)) = r.cell.map(|c| c.formula) else { continue };
                let f = doc.str(f).to_ascii_uppercase();
                if DOC_FUNCS.iter().any(|n| f.contains(n)) {
                    out.push((sheet, a));
                }
            }
        }
    }
    out
}

/// (JD51) the text of `shape` shows its shape data rows `rows` (Prop.<row>), one per line, as
/// fields: Field rows 0 .. n-1 of the shape's own (an instance's master rows from n on stay, no
/// mark shows them) read the rows' values, in the format of their type (a text "@", a date
/// "{<200>}", others the general format); rows the shape lacks are left out, without any the text
/// is empty -> the rows shown
pub fn show_data(tx: &mut Transaction, eng: &mut Engine, shape: ShapeRef, rows: &[&str]) -> Result<Vec<String>, EditError> {
    let sheet = SheetRef::Shape(shape);
    let present: Vec<(String, f64)> = {
        let doc = tx.doc();
        let have = doc.shape_data(sheet);
        rows.iter()
            .filter(|r| have.iter().any(|h| h.name().is_some_and(|n| n == **r)))
            .map(|r| {
                let ty = doc.sym(r).map_or(0.0, |rs| doc.resolve(sheet, &CellAddr::row(SecKey::one(names::PROPERTY), RowKey::Named(rs), names::TYPE)).num().unwrap_or(0.0));
                (String::from(*r), ty)
            })
            .collect()
    };
    let mut cells = Vec::new();
    for (ix, (row, ty)) in present.iter().enumerate() {
        let ix = ix as u32;
        let sk = SecKey::one(names::FIELD);
        if !tx.doc().has_row(sheet, sk, RowKey::Index(ix)) {
            tx.add_row(sheet, sk, Some(RowKey::Index(ix)), None)?;
        }
        let (kind, format) = match *ty as i32 {
            5 => (Kind::Date, "{<200>}"),
            2 => (Kind::Number, "esc(1)"),
            6 => (Kind::Duration, "esc(1)"),
            7 => (Kind::Currency, "esc(1)"),
            _ => (Kind::Text, "@"),
        };
        let (first, unit) = match kind {
            Kind::Text => (Value::Text(tx.intern("")), Some(Unit::Str)),
            _ => (Value::Num(0.0), None),
        };
        tx.set_constant(sheet, &field_addr(ix, names::VALUE), first, unit)?;
        tx.set_formula(sheet, &field_addr(ix, names::VALUE), &alloc::format!("Prop.{row}"))?;
        tx.set_string(sheet, &field_addr(ix, names::FORMAT), format)?;
        tx.set_constant(sheet, &field_addr(ix, names::TYPE), Value::Num(kind.code()), None)?;
        cells.push((sheet, field_addr(ix, names::VALUE)));
    }
    let marks: Vec<String> = (0..present.len()).map(|i| alloc::format!("{MARK_OPEN}{i}{MARK_CLOSE}")).collect();
    crate::ops::set_text(tx, eng, shape, marked(&marks.join("\n")))?;
    eng.recalc_cells(tx, &cells)?;
    Ok(present.into_iter().map(|p| p.0).collect())
}

#[cfg(test)]
mod tests;
