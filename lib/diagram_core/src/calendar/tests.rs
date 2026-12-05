// calendar tests -- (JD40) Easter and the holidays of the regions, the rules' formulas against them
// (cargo test -p jflib-diagram-core --lib calendar)
//
// The sheets and entries themselves need the masters of stencils/calendar: diagramiotest checks
// them (stencils/calendar/...).

use super::*;
use crate::document::DocKind;
use crate::ops::{self, Basic};
use crate::{Page, PageHeader};

#[test]
fn easter_sundays() {
    for (y, m, d) in [(2000, 4, 23), (2019, 4, 21), (2024, 3, 31), (2025, 4, 20), (2026, 4, 5), (2027, 3, 28), (2038, 4, 25), (2285, 3, 22)] {
        assert_eq!(easter(y), day(y, m, d), "{y}");
    }
}

#[test]
fn holidays_of_regions() {
    let de = region("de-DE", None);
    assert_eq!(de.week_start, 1);
    let h = holidays(&de, 2026);
    assert_eq!(h.len(), 9);
    assert!(h.contains(&(day(2026, 4, 3), "Karfreitag")));
    assert!(h.contains(&(day(2026, 5, 14), "Christi Himmelfahrt")));
    assert!(h.contains(&(day(2026, 5, 25), "Pfingstmontag")));
    let us = region("en-US", None);
    assert_eq!(us.week_start, 7);
    let h = holidays(&us, 2026);
    assert!(h.contains(&(day(2026, 1, 19), "Martin Luther King Jr. Day")));
    assert!(h.contains(&(day(2026, 5, 25), "Memorial Day")));
    assert!(h.contains(&(day(2026, 11, 26), "Thanksgiving Day")));
    let gb = holidays(&region("en-GB", None), 2026);
    assert!(gb.contains(&(day(2026, 8, 31), "Summer bank holiday")));
    assert!(gb.contains(&(day(2026, 5, 4), "Early May bank holiday")));
    assert!(holidays(&region("de-AT", None), 2026).contains(&(day(2026, 6, 4), "Fronleichnam")));
    assert_eq!(region("fr", None).holidays.len(), 11);
    assert!(region("xx-YY", Some(3)).holidays.is_empty());
    assert_eq!(region("xx-YY", Some(3)).week_start, 3);
    assert_eq!(visio_weekday(0), 1);
    assert_eq!(visio_weekday(6), 7);
}

// the formulas of the rules (the sheets' User.JFD_CH1 ...) against date_of
#[test]
fn rule_formulas_like_date_of() {
    let mut doc = Document::new(DocKind::Drawing);
    let page = doc.insert_page(Page::new(PageHeader { id: 0, ..PageHeader::default() })).unwrap();
    let mut eng = Engine::new();
    let regions = ["de-DE", "de-AT", "de-CH", "en-US", "en-GB", "fr-FR", "it-IT", "es-ES"];
    for year in [2026i64, 2027, 2031] {
        for tag in regions {
            let reg = region(tag, None);
            let mut tx = doc.transaction("rules");
            let s = ops::new_shape(&mut tx, &mut eng, Owner::Page(page), Basic::Rectangle, [0.0, 0.0], [1.0, 1.0]).unwrap();
            let sh = SheetRef::Shape(s);
            tx.set_user(sh, "JFD_CY", Value::Num(year as f64), None).unwrap();
            tx.set_user(sh, "JFD_CEaster", Value::Num(easter(year)), None).unwrap();
            for (i, rule) in reg.holidays.iter().enumerate() {
                tx.set_user_formula(sh, &format!("H{i}"), &rule_formula(rule)).unwrap();
            }
            eng.recalc(&mut tx, &[sh]).unwrap();
            tx.commit();
            for (i, rule) in reg.holidays.iter().enumerate() {
                assert_eq!(user_num(&doc, s, &format!("H{i}")), Some(date_of(rule, year)), "{tag} {year} {}", rule.name);
            }
        }
    }
}
