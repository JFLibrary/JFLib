// ics -- (JD40, RK-07, AS-08 in part) the events of an iCalendar file (RFC 5545, .ics) for the
// calendar sheets: Termine importieren (instead of Visio's import from Outlook, NO-10)
//
//   read(text, utc_offset) -> Result<Vec<Event>, Error>   the VEVENTs of a calendar: summary,
//                       location, start and end (days since 30.12.1899, local time), whether it
//                       lasts whole days
//   decode(bytes) -> String   the file's text (UTF-8, a BOM dropped; else Windows-1252)
//
// Read are lines unfolded (a line starting with a space or a tab continues the one before), the
// properties SUMMARY, LOCATION, DTSTART, DTEND, DURATION with their values unescaped (\n \, \; \\).
// DTSTART;VALUE=DATE:20261211 is a whole day; DTEND of whole days is the day after the last (RFC
// 5545 3.6.1), DURATION (P1D, PT1H30M, P1W) where DTEND is missing.  Times with Z are UTC and get
// `utc_offset` (local minus UTC, days); times with TZID or without a zone count as local.  Not read:
// repetitions (RRULE: the first occurrence only), alarms, time zone tables (VTIMEZONE), to-dos.
// Limits: 4 MiB of text, 100 000 events.

use alloc::string::String;
use alloc::vec::Vec;

/// an event of the calendar
#[derive(Clone, PartialEq, Debug)]
pub struct Event {
    /// SUMMARY
    pub summary: String,
    /// LOCATION
    pub location: String,
    /// the start, days since 30.12.1899 (local time)
    pub start: f64,
    /// the end: the last moment; a whole-day event its last day (start of that day)
    pub end: f64,
    /// it lasts whole days (DTSTART with VALUE=DATE)
    pub all_day: bool,
}

/// why a file is no calendar
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Error {
    /// no BEGIN:VCALENDAR
    NotACalendar,
    /// more than the limits allow
    TooLarge,
}

const MAX_BYTES: usize = 4 << 20;
const MAX_EVENTS: usize = 100_000;

/// the text of a file: UTF-8 (a BOM dropped), else Windows-1252 read as Latin-1
pub fn decode(bytes: &[u8]) -> String {
    let b = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    match core::str::from_utf8(b) {
        Ok(s) => String::from(s),
        Err(_) => b.iter().map(|&c| char::from(c)).collect(),
    }
}

// the logical lines: folded lines joined
fn unfold(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(rest) = line.strip_prefix([' ', '\t']) {
            if let Some(last) = out.last_mut() {
                last.push_str(rest);
                continue;
            }
        }
        out.push(String::from(line));
    }
    out
}

fn unescape(v: &str) -> String {
    let mut out = String::new();
    let mut it = v.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n' | 'N') => out.push('\n'),
                Some(x) => out.push(x),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn days_from_civil(y: i64, m: u32, d: u32) -> f64 {
    // days since 30.12.1899 (Howard Hinnant's days_from_civil, shifted)
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (i64::from(m) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era * 146_097 + doe - 719_468 + 25_569) as f64
}

fn digits(s: &str) -> Option<i64> {
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok()).flatten()
}

// a DATE (20261211) or DATE-TIME (20261208T140000[Z]) -> (days, whole day, UTC)
fn date_time(v: &str) -> Option<(f64, bool, bool)> {
    let v = v.trim();
    let (date, time) = match v.split_once('T') {
        Some((d, t)) => (d, Some(t)),
        None => (v, None),
    };
    if date.len() != 8 {
        return None;
    }
    let (y, m, d) = (digits(&date[0..4])?, digits(&date[4..6])? as u32, digits(&date[6..8])? as u32);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let day = days_from_civil(y, m, d);
    match time {
        None => Some((day, true, false)),
        Some(t) => {
            let utc = t.ends_with('Z');
            let t = t.trim_end_matches('Z');
            if t.len() < 4 {
                return None;
            }
            let h = digits(&t[0..2])? as f64;
            let mi = digits(&t[2..4])? as f64;
            let s = if t.len() >= 6 { digits(&t[4..6])? as f64 } else { 0.0 };
            Some((day + (h * 3600.0 + mi * 60.0 + s) / 86_400.0, false, utc))
        }
    }
}

// a DURATION (P1W, P2D, PT1H30M, P1DT2H) in days
fn duration(v: &str) -> Option<f64> {
    let v = v.trim();
    let (neg, v) = match v.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, v.strip_prefix('+').unwrap_or(v)),
    };
    let v = v.strip_prefix('P')?;
    let mut days = 0.0;
    let mut num = String::new();
    let mut in_time = false;
    for c in v.chars() {
        match c {
            'T' => in_time = true,
            '0'..='9' => num.push(c),
            _ => {
                let n: f64 = num.parse().ok()?;
                num.clear();
                days += match (c, in_time) {
                    ('W', _) => n * 7.0,
                    ('D', _) => n,
                    ('H', true) => n / 24.0,
                    ('M', true) => n / 1440.0,
                    ('S', true) => n / 86_400.0,
                    _ => return None,
                };
            }
        }
    }
    Some(if neg { -days } else { days })
}

/// the events of an iCalendar text (see the module comment); `utc_offset` is local time minus UTC
/// in days
pub fn read(text: &str, utc_offset: f64) -> Result<Vec<Event>, Error> {
    if text.len() > MAX_BYTES {
        return Err(Error::TooLarge);
    }
    let lines = unfold(text);
    if !lines.iter().any(|l| l.trim().eq_ignore_ascii_case("BEGIN:VCALENDAR")) {
        return Err(Error::NotACalendar);
    }
    let mut out = Vec::new();
    let mut cur: Option<(String, String, Option<(f64, bool, bool)>, Option<(f64, bool, bool)>, Option<f64>)> = None;
    let mut depth_other = 0usize;
    for l in &lines {
        let Some((name_params, value)) = l.split_once(':') else { continue };
        let mut parts = name_params.split(';');
        let name = parts.next().unwrap_or("").trim().to_ascii_uppercase();
        let params: Vec<String> = parts.map(|p| p.to_ascii_uppercase()).collect();
        match name.as_str() {
            "BEGIN" if value.trim().eq_ignore_ascii_case("VEVENT") && cur.is_none() => cur = Some((String::new(), String::new(), None, None, None)),
            "BEGIN" if cur.is_some() => depth_other += 1,
            "END" if cur.is_some() && depth_other > 0 => depth_other -= 1,
            "END" if value.trim().eq_ignore_ascii_case("VEVENT") => {
                if let Some((summary, location, start, end, dur)) = cur.take() {
                    if let Some((s, all_day, su)) = start {
                        let s = if su { s + utc_offset } else { s };
                        let e = match (end, dur) {
                            (Some((e, _, eu)), _) => if eu { e + utc_offset } else { e },
                            (None, Some(d)) => s + d,
                            (None, None) => if all_day { s + 1.0 } else { s },
                        };
                        // whole days: DTEND is the day after the last
                        let e = if all_day { (e - 1.0).max(s) } else { e.max(s) };
                        out.push(Event { summary, location, start: s, end: e, all_day });
                        if out.len() > MAX_EVENTS {
                            return Err(Error::TooLarge);
                        }
                    }
                }
            }
            _ if depth_other > 0 => {}
            "SUMMARY" => {
                if let Some(c) = cur.as_mut() {
                    c.0 = unescape(value);
                }
            }
            "LOCATION" => {
                if let Some(c) = cur.as_mut() {
                    c.1 = unescape(value);
                }
            }
            "DTSTART" | "DTEND" => {
                if let Some(c) = cur.as_mut() {
                    let mut dt = date_time(value);
                    if params.iter().any(|p| p == "VALUE=DATE") {
                        dt = dt.map(|(x, _, u)| (x, true, u));
                    }
                    if name == "DTSTART" {
                        c.2 = dt;
                    } else {
                        c.3 = dt;
                    }
                }
            }
            "DURATION" => {
                if let Some(c) = cur.as_mut() {
                    c.4 = duration(value);
                }
            }
            _ => {}
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAL: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//EN\r\nBEGIN:VEVENT\r\nUID:1\r\nSUMMARY:Team\r\n treffen\r\nLOCATION:Raum 1\\, Haus B\r\nDTSTART:20261208T140000\r\nDTEND:20261208T153000\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nSUMMARY:Messe\r\nDTSTART;VALUE=DATE:20261211\r\nDTEND;VALUE=DATE:20261218\r\nBEGIN:VALARM\r\nSUMMARY:not this\r\nEND:VALARM\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nSUMMARY:Anruf\r\nDTSTART:20261201T080000Z\r\nDURATION:PT45M\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn events_of_a_calendar() {
        let ev = read(CAL, 1.0 / 24.0).unwrap();
        assert_eq!(ev.len(), 3);
        // 8 December 2026 is day 46364
        assert_eq!(ev[0].summary, "Teamtreffen");
        assert_eq!(ev[0].location, "Raum 1, Haus B");
        assert!((ev[0].start - (46364.0 + 14.0 / 24.0)).abs() < 1e-9);
        assert!((ev[0].end - (46364.0 + 15.5 / 24.0)).abs() < 1e-9);
        assert!(!ev[0].all_day);
        // whole days 11 .. 17 December (DTEND is the day after)
        assert_eq!((ev[1].summary.as_str(), ev[1].start, ev[1].end, ev[1].all_day), ("Messe", 46367.0, 46373.0, true));
        // UTC 08:00 is 09:00 one hour east; 45 minutes long
        assert!((ev[2].start - (46357.0 + 9.0 / 24.0)).abs() < 1e-9);
        assert!((ev[2].end - ev[2].start - 0.75 / 24.0).abs() < 1e-9);
    }

    #[test]
    fn not_a_calendar_and_odd_values() {
        assert_eq!(read("hello", 0.0), Err(Error::NotACalendar));
        assert_eq!(duration("P1W"), Some(7.0));
        assert_eq!(duration("P1DT12H"), Some(1.5));
        assert_eq!(date_time("2026120"), None);
        assert_eq!(date_time("20261301"), None);
        assert_eq!(days_from_civil(1899, 12, 30), 0.0);
        assert_eq!(days_from_civil(2026, 1, 1), 46023.0);
        assert_eq!(decode(&[0xEF, 0xBB, 0xBF, b'a']), "a");
        assert_eq!(decode(&[0xE4]), "ä");
    }
}
