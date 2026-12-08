// gantt tests -- (JD40) the arithmetic of working days, the masters' formulas against it, the
// periods of the scale (cargo test -p jflib-diagram-core --lib gantt)
//
// The rows, links and ticks themselves need the masters of stencils/gantt: diagramiotest checks
// them (stencils/gantt/...).

use super::*;
use crate::document::DocKind;
use crate::{Page, PageHeader};
use crate::ops::{self, Basic};

fn day(y: i64, m: u32, d: u32) -> f64 {
    field::ole_days(y, m, d, 0, 0, 0)
}

// the brute-force count of working days from `a` to `b`, both counted
fn brute(week: Week, a: f64, b: f64) -> f64 {
    let mut n = 0.0;
    let mut x = a;
    while x <= b {
        if week.is_working(x) {
            n += 1.0;
        }
        x += 1.0;
    }
    n
}

#[test]
fn working_days_mon_fri() {
    let w = Week::MON_FRI;
    // 1 January 2026 is a Thursday, 5 January a Monday
    assert!(w.is_working(day(2026, 1, 1)));
    assert!(!w.is_working(day(2026, 1, 3)));
    assert!(!w.is_working(day(2026, 1, 4)));
    assert_eq!(w.working_days(day(2026, 1, 5), day(2026, 1, 9)), 5.0);
    assert_eq!(w.working_days(day(2026, 1, 5), day(2026, 1, 12)), 6.0);
    // five days from a Monday end on Friday, six on the next Monday
    assert_eq!(w.finish_of(day(2026, 1, 5), 5.0), day(2026, 1, 9));
    assert_eq!(w.finish_of(day(2026, 1, 5), 6.0), day(2026, 1, 12));
    // from a Thursday: Thursday, Friday, Monday
    assert_eq!(w.finish_of(day(2026, 1, 1), 3.0), day(2026, 1, 5));
    // the day after a Friday is Monday; a Saturday moves onto Monday
    assert_eq!(w.next_after(day(2026, 1, 9)), day(2026, 1, 12));
    assert_eq!(w.on_or_after(day(2026, 1, 10)), day(2026, 1, 12));
    assert_eq!(w.on_or_after(day(2026, 1, 12)), day(2026, 1, 12));
}

#[test]
fn working_days_other_weeks() {
    for week in [Week { first: 7, days: 5 }, Week { first: 1, days: 6 }, Week { first: 1, days: 7 }, Week { first: 6, days: 4 }, Week { first: 3, days: 1 }] {
        let a = day(2026, 2, 1);
        for len in 0..40 {
            for off in 0..7 {
                let s = a + f64::from(off);
                let f = s + f64::from(len);
                assert_eq!(week.working_days(s, f), brute(week, s, f), "{week:?} {off} {len}");
            }
        }
        // nth inverts count on working days, finish_of covers the duration
        for off in 0..21 {
            let s = week.on_or_after(a + f64::from(off));
            assert!(week.is_working(s));
            for d in 1..12 {
                let f = week.finish_of(s, f64::from(d));
                assert!(week.is_working(f), "{week:?}");
                assert_eq!(week.working_days(s, f), f64::from(d), "{week:?} {off} {d}");
            }
            assert_eq!(week.nth(week.count(s)), s);
        }
    }
    // Sunday to Thursday: Friday and Saturday off
    let w = Week { first: 7, days: 5 };
    assert!(!w.is_working(day(2026, 1, 2)) && !w.is_working(day(2026, 1, 3)) && w.is_working(day(2026, 1, 4)));
}

// a shape with User cells E, K (as a row mirrors them), X and the formulas of the masters
fn formula_shape(week: Week) -> (Document, ShapeRef, Engine) {
    let mut doc = Document::new(DocKind::Drawing);
    let page = doc.insert_page(Page::new(PageHeader { id: 0, ..PageHeader::default() })).unwrap();
    let mut eng = Engine::new();
    let s = {
        let mut tx = doc.transaction("shape");
        let s = ops::new_shape(&mut tx, &mut eng, Owner::Page(page), Basic::Rectangle, [0.0, 0.0], [1.0, 1.0]).unwrap();
        let sh = SheetRef::Shape(s);
        tx.set_user(sh, "JFD_GE", Value::Num(f64::from(week.first + 1)), None).unwrap();
        tx.set_user(sh, "JFD_GK", Value::Num(f64::from(week.days)), None).unwrap();
        tx.set_user(sh, "X", Value::Num(0.0), None).unwrap();
        tx.set_user(sh, "G", Value::Num(1.0), None).unwrap();
        tx.set_user_formula(sh, "C", &formula_count("User.X")).unwrap();
        tx.set_user_formula(sh, "N", &formula_nth("User.G")).unwrap();
        // a date typed as a date, made a plain number (Visio types results that read a date)
        tx.set_user_formula(sh, "D", "DATETIME(User.X)").unwrap();
        tx.set_user_formula(sh, "P", "INT(User.D/DATETIME(1))").unwrap();
        tx.commit();
        s
    };
    (doc, s, eng)
}

fn eval(doc: &mut Document, eng: &mut Engine, s: ShapeRef, set: (&str, f64), read: &str) -> f64 {
    let mut tx = doc.transaction("set");
    tx.set_user(SheetRef::Shape(s), set.0, Value::Num(set.1), None).unwrap();
    eng.recalc(&mut tx, &[SheetRef::Shape(s)]).unwrap();
    tx.commit();
    user_num(doc, s, read).unwrap()
}

#[test]
fn formulas_count_and_nth_like_week() {
    for week in [Week::MON_FRI, Week { first: 7, days: 5 }, Week { first: 1, days: 6 }, Week { first: 1, days: 7 }] {
        let (mut doc, s, mut eng) = formula_shape(week);
        let a = day(2026, 3, 1);
        for off in 0..30 {
            let x = a + f64::from(off);
            assert_eq!(eval(&mut doc, &mut eng, s, ("X", x), "C"), week.count(x), "{week:?} count {off}");
            assert_eq!(eval(&mut doc, &mut eng, s, ("X", x), "P"), x, "plain number of a date");
        }
        let g0 = week.count(a);
        for k in 0..20 {
            let g = g0 + f64::from(k);
            assert_eq!(eval(&mut doc, &mut eng, s, ("G", g), "N"), week.nth(g), "{week:?} nth {k}");
        }
    }
}

#[test]
fn periods_of_the_scale() {
    let p = periods(day(2026, 1, 14), day(2026, 3, 2), Scale::Months, 1);
    assert_eq!(p.len(), 3);
    assert_eq!(p[0], (day(2026, 1, 1), day(2026, 2, 1)));
    assert_eq!(p[2], (day(2026, 3, 1), day(2026, 4, 1)));
    // weeks from Monday: 14 January 2026 is a Wednesday
    let w = periods(day(2026, 1, 14), day(2026, 1, 26), Scale::Weeks, 1);
    assert_eq!(w[0].0, day(2026, 1, 12));
    assert_eq!(w.len(), 2);
    // weeks from Sunday
    let s = periods(day(2026, 1, 14), day(2026, 1, 20), Scale::Weeks, 7);
    assert_eq!(s[0].0, day(2026, 1, 11));
    assert_eq!(periods(day(2026, 1, 1), day(2026, 1, 8), Scale::Days, 1).len(), 7);
    assert_eq!(periods(day(2026, 2, 1), day(2027, 1, 1), Scale::Quarters, 1).len(), 4);
    assert!(periods(day(2026, 2, 1), day(2026, 1, 1), Scale::Days, 1).is_empty());
}

#[test]
fn suggested_scales() {
    let (a, b, major, minor, dw) = suggest(day(2026, 1, 12), day(2026, 3, 6), 7.0);
    assert_eq!((major, minor), (Scale::Months, Scale::Weeks));
    assert!(a <= day(2026, 1, 12) && b > day(2026, 3, 6));
    assert!((dw * (b - a) - 7.0).abs() < 1e-9);
    let (_, _, major, minor, _) = suggest(day(2026, 1, 12), day(2026, 1, 20), 7.0);
    assert_eq!((major, minor), (Scale::Weeks, Scale::Days));
    let (_, _, major, _, _) = suggest(day(2026, 1, 1), day(2027, 6, 1), 7.0);
    assert_eq!(major, Scale::Years);
}

#[test]
fn kinds_and_labels() {
    for k in [TaskKind::Task, TaskKind::Milestone, TaskKind::Summary] {
        assert_eq!(TaskKind::of(k.code()), k);
    }
    assert_eq!(TaskKind::Milestone.master(), MILESTONE_MASTER);
    assert!(label_formula(Scale::Weeks, 0, 7).contains("Sheet.7!User.JFD_GWeek"));
    assert!(label_formula(Scale::Days, 1, 7).starts_with("DAY("));
}

// (JD51) Navigation: the scale moves to a day (from the start of its lower period) and by one upper
// period, its length kept
#[test]
fn the_scale_scrolls() {
    let cfg = Config {
        start: day(2026, 12, 7),
        end: day(2027, 1, 4),
        major: Scale::Months,
        minor: Scale::Weeks,
        day_width: 0.1,
        week: Week::MON_FRI,
        widths: [0.3; COLUMNS],
        row_height: 0.2,
        head_height: 0.4,
    };
    let len = cfg.end - cfg.start;
    // Thursday 21.1.2027: its week from Monday 18.1.
    let c = scroll_to(&cfg, day(2027, 1, 21));
    assert_eq!((c.start, c.end - c.start), (day(2027, 1, 18), len));
    assert_eq!(c.widths, cfg.widths);
    // a month later: from 1.1.2027; back from there to 1.12.2026, and back once more to 1.11.
    let n = scroll_by(&cfg, true);
    assert_eq!((n.start, n.end - n.start), (day(2027, 1, 1), len));
    let b = scroll_by(&n, false);
    assert_eq!(b.start, day(2026, 12, 1));
    // a start inside a month goes back to that month's first day
    assert_eq!(scroll_by(&cfg, false).start, day(2026, 12, 1));
    assert_eq!(scroll_by(&b, false).start, day(2026, 11, 1));
}
