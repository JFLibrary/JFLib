// a11y_tests -- (JD20) alternative text, reading order, QuickInfo and the accessibility checks on
// self-built pages (cargo test -p jflib-diagram-core --lib a11y)
//
//   1. alternative text written as Visio writes it, read back, inherited from a master and
//      overridden, dropped; the QuickInfo (Comment) the same way
//   2. the reading order: visNavOrder first, the rest in z-order, numbered anew
//   3. the rules: missing alternative text (pictures, groups, shapes without text; connectors and
//      background pages left out), default page names in five languages, the contrast ratio
//      (WCAG's own examples) and text on dark fills, the reading order of a page
//
// Every document is built here; nothing is read from files.

use alloc::string::String;
use alloc::vec::Vec;

use super::*;
use crate::formula::Engine;
use crate::ops::{self, Basic};
use crate::render::ApproxMeasure;
use crate::{CellAddr, DocKind, Document, Formula, Owner, Page, PageHeader, PageRef, RowKey, SecKey, ShapeKind, ShapeRef, SheetRef, Text, Unit, Value};

struct Fx {
    doc: Document,
    page: PageRef,
    eng: Engine,
}

fn fx(name: &str) -> Fx {
    let mut doc = Document::new(DocKind::Drawing);
    let n = doc.intern(name);
    let page = doc.insert_page(Page::new(PageHeader { id: 0, name: Some(n), name_u: Some(n), ..PageHeader::default() })).unwrap();
    Fx { doc, page, eng: Engine::new() }
}

impl Fx {
    fn rect(&mut self, at: [f64; 2], text: Option<&str>) -> ShapeRef {
        let page = self.page;
        let mut tx = self.doc.transaction("rect");
        let s = ops::new_shape(&mut tx, &mut self.eng, Owner::Page(page), Basic::Rectangle, at, [at[0] + 1.0, at[1] + 0.5]).unwrap();
        if let Some(t) = text {
            tx.set_text(s, Some(Text::plain(t))).unwrap();
        }
        tx.commit();
        s
    }

    fn edit<T>(&mut self, f: impl FnOnce(&mut Transaction) -> T) -> T {
        let mut tx = self.doc.transaction("edit");
        let r = f(&mut tx);
        tx.commit();
        r
    }

    // a constant colour cell ("#RRGGBB")
    fn color(&mut self, s: ShapeRef, cell: &str, rgb: &str) {
        self.edit(|tx| {
            let a = CellAddr::single(tx.intern(cell));
            let v = Value::Text(tx.intern(rgb));
            tx.set_constant(SheetRef::Shape(s), &a, v, Some(Unit::Color)).unwrap();
        });
    }

    // the text colour of the shape's first Character row
    fn text_color(&mut self, s: ShapeRef, rgb: &str) {
        self.edit(|tx| {
            let sheet = SheetRef::Shape(s);
            let sk = SecKey::one(names::CHARACTER);
            if !tx.doc().has_row(sheet, sk, RowKey::Index(0)) {
                tx.add_row(sheet, sk, Some(RowKey::Index(0)), None).unwrap();
            }
            let a = CellAddr::row(sk, RowKey::Index(0), tx.intern("Color"));
            let v = Value::Text(tx.intern(rgb));
            tx.set_constant(sheet, &a, v, Some(Unit::Color)).unwrap();
        });
    }

    fn check(&self) -> Vec<Finding> {
        check(&self.doc, &mut ApproxMeasure)
    }
}

// the local cell of a User row (value, unit, formula) and whether its Prompt is there
fn own_user(doc: &Document, s: ShapeRef, row: &str) -> Option<(String, Option<Unit>, Formula, bool)> {
    let sk = SecKey::one(names::USER);
    let rk = RowKey::Named(doc.sym(row)?);
    let sh = doc.shape(s)?;
    let r = sh.sheet().section(sk)?.rows.iter().find(|r| r.key == rk && !r.del)?;
    let v = r.cells.iter().find(|c| c.name == names::VALUE)?;
    let text = match v.value {
        Value::Text(t) => String::from(doc.str(t)),
        Value::Num(x) => alloc::format!("{x}"),
        Value::Absent => String::new(),
    };
    let prompt = r.cells.iter().any(|c| c.name == names::PROMPT && c.value == Value::Text(doc.sym("").unwrap()));
    Some((text, v.unit, v.formula, prompt))
}

// ---- 1. alternative text and QuickInfo

#[test]
fn alt_text_as_visio_writes_it() {
    let mut f = fx("Netz");
    let s = f.rect([1.0, 1.0], None);
    assert!(alt_text(&f.doc, SheetRef::Shape(s)).is_empty());
    f.edit(|tx| set_alt_text(tx, SheetRef::Shape(s), " WLAN ", "WLAN-Symbol.").unwrap());
    let a = alt_text(&f.doc, SheetRef::Shape(s));
    assert_eq!(a, AltText { title: "WLAN".into(), description: "WLAN-Symbol.".into() });
    // Value V='WLAN' U='STR' without F, Prompt V='' (Visio's master23 in the corpus)
    assert_eq!(own_user(&f.doc, s, ALT_TEXT), Some(("WLAN".into(), Some(Unit::Str), Formula::Absent, true)));
    assert_eq!(own_user(&f.doc, s, ALT_DESCRIPTION), Some(("WLAN-Symbol.".into(), Some(Unit::Str), Formula::Absent, true)));
    // the rows in Visio's order: the title first
    let sk = SecKey::one(names::USER);
    let rows: Vec<String> = f.doc.rows(SheetRef::Shape(s), sk).iter().filter_map(|r| match r.key {
        RowKey::Named(n) => Some(String::from(f.doc.str(n))),
        RowKey::Index(_) => None,
    }).collect();
    assert_eq!(rows, ["visAltText", "visAltDescription"]);
    // a change, then both empty: the own rows go
    f.edit(|tx| set_alt_text(tx, SheetRef::Shape(s), "Funknetz", "").unwrap());
    assert_eq!(alt_text(&f.doc, SheetRef::Shape(s)).title, "Funknetz");
    assert_eq!(own_user(&f.doc, s, ALT_DESCRIPTION), None);
    f.edit(|tx| set_alt_text(tx, SheetRef::Shape(s), "", "").unwrap());
    assert!(alt_text(&f.doc, SheetRef::Shape(s)).is_empty());
    assert!(f.doc.rows(SheetRef::Shape(s), sk).is_empty());
}

#[test]
fn alt_text_inherited_and_overridden() {
    let mut f = fx("Netz");
    let page = f.page;
    let (inst, ms) = {
        let mut tx = f.doc.transaction("master");
        let m = tx.add_master("WLAN", "WLAN").unwrap();
        let ms = ops::new_shape(&mut tx, &mut f.eng, Owner::Master(m), Basic::Rectangle, [0.0, 0.0], [1.0, 1.0]).unwrap();
        set_alt_text(&mut tx, SheetRef::Shape(ms), "WLAN", "WLAN-Symbol.").unwrap();
        set_comment(&mut tx, ms, "Funknetz").unwrap();
        let inst = tx.add_instance(Owner::Page(page), m, 3.0, 3.0).unwrap();
        tx.commit();
        (inst, ms)
    };
    assert_eq!(alt_text(&f.doc, SheetRef::Shape(inst)).title, "WLAN");
    assert_eq!(comment(&f.doc, inst), "Funknetz");
    assert!(!needs_alt_text(&f.doc, inst));
    // emptied on the instance: "" overrides the master's text
    f.edit(|tx| set_alt_text(tx, SheetRef::Shape(inst), "", "").unwrap());
    assert!(alt_text(&f.doc, SheetRef::Shape(inst)).is_empty());
    assert_eq!(own_user(&f.doc, inst, ALT_TEXT).map(|o| o.0), Some(String::new()));
    assert_eq!(alt_text(&f.doc, SheetRef::Shape(ms)).title, "WLAN");
    f.edit(|tx| set_comment(tx, inst, "").unwrap());
    assert_eq!(comment(&f.doc, inst), "");
    assert_eq!(comment(&f.doc, ms), "Funknetz");
}

#[test]
fn comment_cell() {
    let mut f = fx("Netz");
    let s = f.rect([1.0, 1.0], Some("Server"));
    assert_eq!(comment(&f.doc, s), "");
    f.edit(|tx| set_comment(tx, s, "Steht im Keller").unwrap());
    assert_eq!(comment(&f.doc, s), "Steht im Keller");
    let c = f.doc.shape(s).unwrap().sheet().cells.iter().find(|c| f.doc.str(c.name) == COMMENT).copied().unwrap();
    // V='Steht im Keller' without U and F, as Visio's masters keep it
    assert_eq!((c.unit, c.formula), (None, Formula::Absent));
    // a number stays text
    f.edit(|tx| set_comment(tx, s, "42").unwrap());
    let c = f.doc.shape(s).unwrap().sheet().cells.iter().find(|c| f.doc.str(c.name) == COMMENT).copied().unwrap();
    assert_eq!(c.unit, Some(Unit::Str));
    assert_eq!(comment(&f.doc, s), "42");
    // emptied: the own cell goes
    f.edit(|tx| set_comment(tx, s, "").unwrap());
    assert!(!f.doc.shape(s).unwrap().sheet().cells.iter().any(|c| f.doc.str(c.name) == COMMENT));
    // undo brings it back
    let mut tx = f.doc.transaction("x");
    set_comment(&mut tx, s, "neu").unwrap();
    let mut ch = tx.commit().unwrap();
    assert_eq!(comment(&f.doc, s), "neu");
    ch.undo(&mut f.doc);
    assert_eq!(comment(&f.doc, s), "");
}

// ---- 2. the reading order

#[test]
fn reading_order_by_nav_order() {
    let mut f = fx("Netz");
    let a = f.rect([1.0, 1.0], Some("A"));
    let b = f.rect([3.0, 1.0], Some("B"));
    let c = f.rect([5.0, 1.0], Some("C"));
    // without visNavOrder: z-order
    assert_eq!(navorder::order(&f.doc, Owner::Page(f.page)), [a, b, c]);
    f.edit(|tx| {
        navorder::set_value(tx, c, 500.0).unwrap();
        navorder::set_value(tx, a, 2000.0).unwrap();
    });
    assert_eq!(navorder::value(&f.doc, c), Some(500.0));
    assert_eq!(own_user(&f.doc, c, navorder::ROW), Some(("500".into(), None, Formula::Absent, true)));
    // b (none) counts with its place, 2000: after a, which stands before it
    assert_eq!(navorder::order(&f.doc, Owner::Page(f.page)), [c, a, b]);
    let page = f.page;
    let n = f.edit(|tx| navorder::number(tx, Owner::Page(page)).unwrap());
    // a keeps its 2000
    assert_eq!(n, 2);
    assert_eq!([navorder::value(&f.doc, c), navorder::value(&f.doc, a), navorder::value(&f.doc, b)], [Some(1000.0), Some(2000.0), Some(3000.0)]);
    assert_eq!(navorder::order(&f.doc, Owner::Page(f.page)), [c, a, b]);
    // numbered again: nothing changes
    assert_eq!(f.edit(|tx| navorder::number(tx, Owner::Page(page)).unwrap()), 0);
}

// ---- 3. the rules

#[test]
fn page_names() {
    for n in ["Seite-1", "seite 12", "Zeichenblatt-3", "Page-2", "Página-4", "Pagina-1", "PAGE-10"] {
        assert!(is_default_page_name(n), "{n}");
    }
    for n in ["Netzplan", "Seite", "Seite-1a", "Seite-", "Page-x", "Erdgeschoss 1", "Hintergrund-1"] {
        assert!(!is_default_page_name(n), "{n}");
    }
    let f = fx("Seite-1");
    assert_eq!(f.check(), [Finding::new(Rule::DefaultPageName, f.page, None)]);
    let f = fx("Netzplan");
    assert!(f.check().is_empty());
}

#[test]
fn contrast_ratios() {
    let close = |a: f64, b: f64| (a - b).abs() < 0.01;
    assert!(close(contrast(0x000000, 0xFFFFFF), 21.0));
    assert!(close(contrast(0xFFFFFF, 0xFFFFFF), 1.0));
    // WCAG's understanding document: #777777 on white just fails 4.5, #767676 passes
    assert!(contrast(0x777777, 0xFFFFFF) < 4.5);
    assert!(contrast(0x767676, 0xFFFFFF) >= 4.5);
    assert!(close(contrast(0xFF0000, 0xFFFFFF), 4.0));
    assert!(close(luminance(0xFFFFFF), 1.0) && luminance(0) == 0.0);
}

#[test]
fn missing_alt_text() {
    let mut f = fx("Netzplan");
    let page = f.page;
    let named = f.rect([1.0, 1.0], Some("Server"));
    let bare = f.rect([3.0, 1.0], None);
    let with_alt = f.rect([5.0, 1.0], None);
    f.edit(|tx| set_alt_text(tx, SheetRef::Shape(with_alt), "Router", "").unwrap());
    // a connector between them, a group of two bare shapes, a picture
    let (line, group, pic) = f.edit(|tx| {
        let line = tx.add_shape(Owner::Page(page), None, ShapeKind::Shape).unwrap();
        tx.set_length(SheetRef::Shape(line), &CellAddr::single(names::BEGIN_X), 1.0, Unit::Inches).unwrap();
        let group = tx.add_shape(Owner::Page(page), None, ShapeKind::Group).unwrap();
        tx.add_shape(Owner::Page(page), Some(group), ShapeKind::Shape).unwrap();
        let pic = tx.add_shape(Owner::Page(page), None, ShapeKind::Foreign).unwrap();
        (line, group, pic)
    });
    assert!(!needs_alt_text(&f.doc, named));
    assert!(needs_alt_text(&f.doc, bare));
    assert!(!needs_alt_text(&f.doc, with_alt));
    assert!(!needs_alt_text(&f.doc, line));
    assert!(needs_alt_text(&f.doc, group));
    assert!(needs_alt_text(&f.doc, pic));
    let found: Vec<Option<ShapeRef>> = f.check().iter().filter(|x| x.rule == Rule::MissingAltText).map(|x| x.shape).collect();
    assert_eq!(found, [Some(bare), Some(group), Some(pic)]);
    assert!(f.check().iter().all(|x| x.severity == Severity::Error));
    // a group with text of its own is named by it
    f.edit(|tx| tx.set_text(group, Some(Text::plain("Rack"))).unwrap());
    assert!(!needs_alt_text(&f.doc, group));
    // a shape without geometry and text draws nothing
    let empty = f.edit(|tx| tx.add_shape(Owner::Page(page), None, ShapeKind::Shape).unwrap());
    assert!(!needs_alt_text(&f.doc, empty));
}

#[test]
fn background_pages_left_out() {
    let mut f = fx("Netzplan");
    let bg = {
        let n = f.doc.intern("Hintergrund-1");
        f.doc.insert_page(Page::new(PageHeader { id: 1, name: Some(n), background: true, ..PageHeader::default() })).unwrap()
    };
    let page = f.page;
    f.edit(|tx| tx.set_background(page, Some(bg)).unwrap());
    let saved = f.page;
    f.page = bg;
    f.rect([1.0, 1.0], None);
    f.page = saved;
    assert!(f.check().is_empty());
}

#[test]
fn text_contrast_on_fills() {
    let mut f = fx("Netzplan");
    let ok = f.rect([1.0, 1.0], Some("Schwarz auf Weiß"));
    let dark = f.rect([3.0, 1.0], Some("Dunkel"));
    f.color(dark, "FillForegnd", "#1F3864");
    let light = f.rect([5.0, 1.0], Some("Hell"));
    f.color(light, "FillForegnd", "#1F3864");
    f.text_color(light, "#FFFFFF");
    let grey = f.rect([1.0, 3.0], Some("Grau"));
    f.text_color(grey, "#999999");
    let d = render::build(&f.doc, f.page, &mut ApproxMeasure, &render::Options::default());
    let cs = text_contrast(&d);
    let of = |s: ShapeRef| cs.iter().find(|c| c.shape == s).copied().unwrap();
    assert!(!of(ok).too_low() && of(ok).ratio > 20.0);
    assert!(of(dark).too_low());
    assert_eq!((of(dark).text, of(dark).back), (0x000000, 0x1F3864));
    assert!(!of(light).too_low());
    assert!(of(grey).too_low() && !of(grey).large && of(grey).needed == MIN_CONTRAST);
    let found: Vec<Option<ShapeRef>> = f.check().iter().filter(|x| matches!(x.rule, Rule::LowContrast(_))).map(|x| x.shape).collect();
    assert_eq!(found, [Some(dark), Some(grey)]);
    assert!(f.check().iter().all(|x| x.severity == Severity::Warning));
    // large text needs 3 : 1 only (#999999 on white: 2.85, still too low; #888888: 3.54)
    f.edit(|tx| {
        let sheet = SheetRef::Shape(grey);
        let a = CellAddr::row(SecKey::one(names::CHARACTER), RowKey::Index(0), tx.intern("Size"));
        tx.set_constant(sheet, &a, Value::Num(20.0 / 72.0), Some(Unit::Points)).unwrap();
    });
    f.text_color(grey, "#888888");
    let d = render::build(&f.doc, f.page, &mut ApproxMeasure, &render::Options::default());
    let g = text_contrast(&d).into_iter().find(|c| c.shape == grey).unwrap();
    assert!(g.large && g.needed == MIN_CONTRAST_LARGE && !g.too_low());
}

#[test]
fn text_contrast_on_a_pattern_counts_its_ground() {
    // transparent hatch lines over an opaque ground draw as one Pattern item: the ground lies
    // under the text, the thin lines do not
    let mut f = fx("Netzplan");
    let s = f.rect([1.0, 1.0], Some("Muster"));
    f.color(s, "FillForegnd", "#FFFFFF");
    f.color(s, "FillBkgnd", "#1F3864");
    f.edit(|tx| {
        for (cell, v) in [("FillPattern", 2.0), ("FillForegndTrans", 0.6)] {
            let a = CellAddr::single(tx.intern(cell));
            tx.set_constant(SheetRef::Shape(s), &a, Value::Num(v), None).unwrap();
        }
    });
    let d = render::build(&f.doc, f.page, &mut ApproxMeasure, &render::Options::default());
    assert!(d.items.iter().any(|i| matches!(&i.kind, render::ItemKind::Fill { paint: render::Paint::Pattern { .. }, .. })));
    let c = text_contrast(&d).into_iter().find(|c| c.shape == s).unwrap();
    assert_eq!((c.text, c.back), (0x000000, 0x1F3864));
    assert!(c.too_low());
}

#[test]
fn reading_order_rules() {
    let mut f = fx("Netzplan");
    let a = f.rect([1.0, 1.0], Some("A"));
    let b = f.rect([3.0, 1.0], Some("B"));
    let c = f.rect([5.0, 1.0], Some("C"));
    assert!(f.check().is_empty());
    f.edit(|tx| {
        navorder::set_value(tx, a, 1000.0).unwrap();
        navorder::set_value(tx, b, 1000.0).unwrap();
    });
    let rules: Vec<(Rule, Option<ShapeRef>)> = f.check().iter().map(|x| (x.rule, x.shape)).collect();
    assert_eq!(rules, [(Rule::ReadingOrderIncomplete { shapes: 1 }, Some(c)), (Rule::ReadingOrderDuplicate { shapes: 2 }, Some(a))]);
    assert!(f.check().iter().all(|x| x.severity == Severity::Tip));
    let page = f.page;
    f.edit(|tx| navorder::number(tx, Owner::Page(page)).unwrap());
    assert!(f.check().is_empty());
}

#[test]
fn findings_in_order() {
    let mut f = fx("Seite-1");
    let bare = f.rect([3.0, 1.0], None);
    let dark = f.rect([1.0, 1.0], Some("Dunkel"));
    f.color(dark, "FillForegnd", "#202020");
    let sev: Vec<Severity> = f.check().iter().map(|x| x.severity).collect();
    assert_eq!(sev, [Severity::Error, Severity::Warning, Severity::Tip]);
    assert_eq!(f.check()[0].shape, Some(bare));
}
