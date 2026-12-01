// tests of background.rs: a motif onto a new background page and replaced, a border above it,
// the background page following its pages' size, Hintergrundfarbe, removing

use alloc::string::String;
use alloc::vec::Vec;

use super::*;
use crate::{DocKind, Page, PageHeader, ShapeKind, Unit};

// a stencil with a background and a border master: the page's size by formula, the category
fn stencil() -> (Document, MasterRef, MasterRef) {
    let mut st = Document::new(DocKind::Stencil);
    let mut tx = st.transaction("Schablone");
    let make = |tx: &mut Transaction, nu: &str, cat: &str, parts: usize| {
        let m = tx.add_master(nu, nu).unwrap();
        for (c, v) in [("PageWidth", 11.0), ("PageHeight", 8.5)] {
            let a = tx.single(c);
            tx.set_constant(SheetRef::Master(m), &a, Value::Num(v), Some(Unit::Inches)).unwrap();
        }
        let kind = if parts > 0 { ShapeKind::Group } else { ShapeKind::Shape };
        let s = tx.add_shape(Owner::Master(m), None, kind).unwrap();
        let sheet = SheetRef::Shape(s);
        for (c, f) in [
            ("Width", "GUARD(ThePage!PageWidth)"),
            ("Height", "GUARD(ThePage!PageHeight)"),
            ("PinX", "GUARD(ThePage!PageWidth*0.5)"),
            ("PinY", "GUARD(ThePage!PageHeight*0.5)"),
            ("LocPinX", "GUARD(Width*0.5)"),
            ("LocPinY", "GUARD(Height*0.5)"),
        ] {
            let a = tx.single(c);
            tx.force_formula(sheet, &a, f).unwrap();
        }
        let v = tx.intern(cat);
        tx.set_user(sheet, "msvShapeCategories", Value::Text(v), Some(Unit::Str)).unwrap();
        for _ in 0..parts {
            let p = tx.add_shape(Owner::Master(m), Some(s), ShapeKind::Shape).unwrap();
            for (c, f) in [("Width", "GUARD(Sheet.1!Width)"), ("Height", "GUARD(Sheet.1!Height)")] {
                let a = tx.single(c);
                tx.force_formula(SheetRef::Shape(p), &a, f).unwrap();
            }
        }
        m
    };
    let bg = make(&mut tx, "JFD Background - Tint", "Background", 1);
    let bt = make(&mut tx, "JFD Border - Plain", "Border", 0);
    tx.commit();
    (st, bg, bt)
}

// a drawing with two foreground pages (A4 landscape and A3 landscape, in inches)
fn drawing() -> (Document, PageRef, PageRef) {
    let mut doc = Document::new(DocKind::Drawing);
    let mut pages = Vec::new();
    for (id, nu) in [(0, "Page-1"), (1, "Page-2")] {
        let mut ph = PageHeader { id, ..PageHeader::default() };
        ph.name_u = Some(doc.intern(nu));
        ph.name = Some(doc.intern(nu));
        pages.push(doc.insert_page(Page::new(ph)).unwrap());
    }
    let mut tx = doc.transaction("Größe");
    for (p, w, h) in [(pages[0], 11.69, 8.27), (pages[1], 16.54, 11.69)] {
        for (c, v) in [("PageWidth", w), ("PageHeight", h)] {
            let a = tx.single(c);
            tx.set_constant(SheetRef::Page(p), &a, Value::Num(v), Some(Unit::Inches)).unwrap();
        }
    }
    tx.commit();
    (doc, pages[0], pages[1])
}

fn num(doc: &Document, s: SheetRef, c: &str) -> f64 {
    doc.resolve(s, &CellAddr::single(doc.sym(c).unwrap())).num().unwrap_or(f64::NAN)
}

fn own(doc: &Document, s: ShapeRef, c: &str) -> bool {
    let sym = doc.sym(c).unwrap();
    // an F="Inh" cell keeps only the value: the formula is the master's
    matches!(doc.sheet(SheetRef::Shape(s)).unwrap().find(&CellAddr::single(sym)), crate::sheet::Local::Cell(c) if c.formula != crate::Formula::Inherited)
}

#[test]
fn a_background_page_is_made_assigned_and_follows_its_pages() {
    let (st, bgm, btm) = stencil();
    let (mut doc, p1, p2) = drawing();
    let mut eng = Engine::new();
    let mut tx = doc.transaction("Hintergrund");
    let s = apply(&mut tx, &mut eng, p1, &st, bgm, Kind::Background, ("VHintergrund-1", "VBackground-1"), 0).unwrap();
    tx.commit();
    let back = doc.background_of(p1).expect("assigned");
    assert!(doc.page(back).unwrap().header.background);
    assert_eq!(doc.str(doc.page(back).unwrap().header.name_u.unwrap()), "VBackground-1");
    assert_eq!(doc.background_of(p2), None, "only the page shown gets it");
    assert_eq!(shapes(&doc, back, Kind::Background), [s]);
    // the pin and size on the master's formulas: the motif fills the background page
    for c in ["PinX", "PinY", "Width", "Height"] {
        assert!(!own(&doc, s, c), "{c} inherited");
    }
    assert!((num(&doc, SheetRef::Page(back), "PageWidth") - 11.69).abs() < 1e-9);
    assert!((num(&doc, SheetRef::Shape(s), "Width") - 11.69).abs() < 1e-9);
    assert!((num(&doc, SheetRef::Shape(s), "PinY") - 8.27 * 0.5).abs() < 1e-9);
    // another background replaces it; a border lies above the background
    let mut tx = doc.transaction("Hintergrund");
    let s2 = apply(&mut tx, &mut eng, p1, &st, bgm, Kind::Background, ("x", "x"), 0).unwrap();
    let b = apply(&mut tx, &mut eng, p1, &st, btm, Kind::Border, ("x", "x"), 0).unwrap();
    tx.commit();
    assert_eq!(doc.background_of(p1), Some(back), "the same background page");
    assert_eq!(shapes(&doc, back, Kind::Background), [s2]);
    let order: Vec<ShapeRef> = doc.top_shapes(Owner::Page(back)).collect();
    assert_eq!(order, [s2, b]);
    // page 2 gets the same background page by hand: it is larger, the background page grows
    let mut tx = doc.transaction("Zuweisen");
    tx.set_background(p2, Some(back)).unwrap();
    let touched = [SheetRef::Page(p2)];
    follow(&mut tx, &mut eng, &touched).unwrap();
    tx.commit();
    assert!((num(&doc, SheetRef::Page(back), "PageWidth") - 16.54).abs() < 1e-9);
    assert!((num(&doc, SheetRef::Shape(s2), "Width") - 16.54).abs() < 1e-9, "the motif follows");
    // the colour of its base part
    let mut tx = doc.transaction("Farbe");
    assert!(set_color(&mut tx, &mut eng, p1, "THEMEGUARD(RGB(10,20,30))").unwrap());
    tx.commit();
    assert_eq!(color_formula(&doc, p1).as_deref(), Some("THEMEGUARD(RGB(10,20,30))"));
    assert_ne!(base(&doc, s2), s2, "the first part");
    // removing: the background, then the border; the empty gallery page goes, the pages lose it
    let mut tx = doc.transaction("Kein Hintergrund");
    assert_eq!(remove(&mut tx, &mut eng, p1, Kind::Background).unwrap(), 1);
    tx.commit();
    assert_eq!(doc.background_of(p1), Some(back));
    let mut tx = doc.transaction("Kein Rahmen");
    assert_eq!(remove(&mut tx, &mut eng, p1, Kind::Border).unwrap(), 1);
    tx.commit();
    assert_eq!(doc.background_of(p1), None);
    assert_eq!(doc.background_of(p2), None);
    assert!(doc.page(back).is_none());
}

#[test]
fn a_page_made_by_hand_keeps_its_content_and_a_background_page_takes_the_motif_itself() {
    let (st, bgm, _) = stencil();
    let (mut doc, p1, _) = drawing();
    let mut eng = Engine::new();
    let mut tx = doc.transaction("Hintergrundseite");
    let back = tx.add_page_like(p1, "Hintergrund-1", "Background-1", true, None).unwrap();
    tx.set_background(p1, Some(back)).unwrap();
    let logo = crate::ops::new_shape(&mut tx, &mut eng, Owner::Page(back), crate::ops::Basic::Rectangle, [1.0, 1.0], [2.0, 2.0]).unwrap();
    tx.commit();
    // shown: the background page itself
    let mut tx = doc.transaction("Hintergrund");
    let s = apply(&mut tx, &mut eng, back, &st, bgm, Kind::Background, ("x", "x"), 0).unwrap();
    tx.commit();
    let order: Vec<ShapeRef> = doc.top_shapes(Owner::Page(back)).collect();
    assert_eq!(order, [s, logo], "the background under the page's own content");
    let mut tx = doc.transaction("Kein Hintergrund");
    remove(&mut tx, &mut eng, p1, Kind::Background).unwrap();
    tx.commit();
    assert!(doc.page(back).is_some(), "a page made by hand stays");
    assert_eq!(doc.background_of(p1), Some(back));
    let names: Vec<String> = doc.pages().filter_map(|p| doc.page(p).and_then(|x| x.header.name_u).map(|n| String::from(doc.str(n)))).collect();
    assert_eq!(names, ["Page-1", "Page-2", "Background-1"]);
}
