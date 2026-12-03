// timeline tests -- see timeline.rs
use super::*;

#[test]
fn ticks_of_months_and_weeks() {
    let b = field::ole_days(2026, 1, 15, 0, 0, 0);
    let e = field::ole_days(2026, 6, 30, 0, 0, 0);
    let t = ticks(b, e, Scale::Months, 1);
    let firsts: Vec<(i64, u32, u32)> = t.iter().map(|&x| { let c = field::civil(x); (c.0, c.1, c.2) }).collect();
    assert_eq!(firsts, alloc::vec![(2026, 2, 1), (2026, 3, 1), (2026, 4, 1), (2026, 5, 1), (2026, 6, 1)]);
    // weeks from Monday: 2026-01-15 is a Thursday, the next Monday the 19th
    let w = ticks(b, b + 15.0, Scale::Weeks, 1);
    assert_eq!(field::civil(w[0]).2, 19);
    assert_eq!(field::civil(w[0]).6, 1);
    assert_eq!(w.len(), 2);
    // quarters and years
    let q = ticks(b, field::ole_days(2027, 1, 1, 0, 0, 0), Scale::Quarters, 1);
    assert_eq!(q.iter().map(|&x| field::civil(x).1).collect::<Vec<_>>(), alloc::vec![4, 7, 10]);
    let y = ticks(b, field::ole_days(2030, 3, 1, 0, 0, 0), Scale::Years, 1);
    assert_eq!(y.len(), 4);
    // days over ten years: every n-th so that MAX_TICKS hold
    let d = ticks(b, b + 3650.0, Scale::Days, 1);
    assert!(!d.is_empty() && d.len() <= MAX_TICKS);
}

#[test]
fn scale_codes_and_rounding() {
    for s in Scale::ALL {
        assert_eq!(Scale::of_code(s.code()), s);
    }
    assert_eq!(Scale::of_code(9.0), Scale::Months);
    assert_eq!(round_date(46_000.4, Scale::Days), 46_000.0);
    assert!((round_date(46_000.4, Scale::Hours) - 46_000.4).abs() < 1.0 / 1440.0);
    assert_eq!(Scale::fitting(30.0), Scale::Days);
    assert_eq!(Scale::fitting(365.0), Scale::Months);
}

#[test]
fn sheet_ids_of_formulas() {
    assert_eq!(sheet_ids("Sheet.12!User.visTLShape"), alloc::vec![12]);
    assert_eq!(sheet_ids("MAX(Sheet.3!Width,Sheet.44!Height)+Sheet.x"), alloc::vec![3, 44]);
    assert!(sheet_ids("User.visTLShape").is_empty());
}
