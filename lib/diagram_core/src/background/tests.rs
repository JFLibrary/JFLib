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
    let make = |tx: &mut Transaction, nu: &str, kind: Kind, parts: usize| {
        let m = tx.add_master(nu, nu).unwrap();
        for (c, v) in [("PageWidth", 11.0), ("PageHeight", 8.5)] {
            let a = tx.single(c);
            tx.set_constant(SheetRef::Master(m), &a, Value::Num(v), Some(Unit::Inches)).unwrap();
        }
        let sk = if parts > 0 { ShapeKind::Group } else { ShapeKind::Shape };
        let s = tx.add_shape(Owner::Master(m), None, sk).unwrap();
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
        tx.set_user(sheet, "Background", Value::Num(kind.mark()), None).unwrap();
        for _ in 0..parts {
            let p = tx.add_shape(Owner::Master(m), Some(s), ShapeKind::Shape).unwrap();
            for (c, f) in [("Width", "GUARD(Sheet.1!Width)"), ("Height", "GUARD(Sheet.1!Height)")] {
                let a = tx.single(c);
                tx.force_formula(SheetRef::Shape(p), &a, f).unwrap();
            }
        }
        m
    };
    let bg = make(&mut tx, "JFD Background - Tint", Kind::Background, 1);
    let bt = make(&mut tx, "JFD Border - Plain", Kind::Border, 0);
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
    let s = apply(&mut tx, &mut eng, p1, &st, bgm, Kind::Background, "VHintergrund-", 0, false).unwrap();
    tx.commit();
    let back = doc.background_of(p1).expect("assigned");
    assert!(doc.page(back).unwrap().header.background);
    assert_eq!(doc.str(doc.page(back).unwrap().header.name_u.unwrap()), "VHintergrund-1", "Name and NameU alike, as Visio");
    assert!(is_gallery_page(&doc, back) && !is_gallery_page(&doc, p1));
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
    let s2 = apply(&mut tx, &mut eng, p1, &st, bgm, Kind::Background, "VHintergrund-", 0, false).unwrap();
    let b = apply(&mut tx, &mut eng, p1, &st, btm, Kind::Border, "VHintergrund-", 0, false).unwrap();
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
    // removing on a page that shares it: page 1 goes on with a copy, page 2 keeps both motifs
    let mut tx = doc.transaction("Kein Hintergrund");
    assert_eq!(remove(&mut tx, &mut eng, p1, Kind::Background, "VHintergrund-").unwrap(), 1);
    tx.commit();
    let copy = doc.background_of(p1).unwrap();
    assert!(copy != back && is_gallery_page(&doc, copy));
    assert_eq!((shapes(&doc, copy, Kind::Background).len(), shapes(&doc, copy, Kind::Border).len()), (0, 1));
    assert_eq!((shapes(&doc, back, Kind::Background).len(), shapes(&doc, back, Kind::Border).len()), (1, 1));
    assert_eq!(doc.background_of(p2), Some(back));
    // the copy is page 1's alone: left empty it goes
    let mut tx = doc.transaction("Kein Rahmen");
    assert_eq!(remove(&mut tx, &mut eng, p1, Kind::Border, "VHintergrund-").unwrap(), 1);
    tx.commit();
    assert_eq!(doc.background_of(p1), None);
    assert!(doc.page(copy).is_none() && doc.page(back).is_some());
}

#[test]
fn a_shared_gallery_page_is_copied_for_the_page_shown_and_none_takes_the_page_off_it() {
    let (st, bgm, btm) = stencil();
    let (mut doc, p1, p2) = drawing();
    let mut eng = Engine::new();
    let mut tx = doc.transaction("Hintergrund");
    apply(&mut tx, &mut eng, p1, &st, btm, Kind::Border, "VHintergrund-", 0, false).unwrap();
    let back = target(tx.doc(), p1).unwrap();
    attach(&mut tx, p2, back).unwrap();
    tx.commit();
    // Visio 16: World on "Zwei", which shares VHintergrund-1 with its border: VHintergrund-2
    let mut tx = doc.transaction("Hintergrund");
    apply(&mut tx, &mut eng, p2, &st, bgm, Kind::Background, "VHintergrund-", 0, false).unwrap();
    tx.commit();
    let own = target(&doc, p2).unwrap();
    assert_ne!(own, back);
    assert_eq!(doc.str(doc.page(own).unwrap().header.name.unwrap()), "VHintergrund-2");
    assert_eq!((shapes(&doc, own, Kind::Background).len(), shapes(&doc, own, Kind::Border).len()), (1, 1));
    assert_eq!((shapes(&doc, back, Kind::Background).len(), shapes(&doc, back, Kind::Border).len()), (0, 1));
    // all: the shared page itself takes it
    let mut tx = doc.transaction("Teilen");
    tx.set_background(p1, Some(own)).unwrap();
    apply(&mut tx, &mut eng, p1, &st, bgm, Kind::Background, "VHintergrund-", 0, true).unwrap();
    assert_eq!((target(tx.doc(), p1), target(tx.doc(), p2)), (Some(own), Some(own)));
    // None on one of two where nothing else is left: only that page loses it
    let lone = shapes(tx.doc(), own, Kind::Border);
    tx.delete_shapes(&lone).unwrap();
    assert_eq!(remove(&mut tx, &mut eng, p1, Kind::Background, "VHintergrund-").unwrap(), 1);
    tx.commit();
    assert_eq!((doc.background_of(p1), doc.background_of(p2)), (None, Some(own)));
    assert_eq!(shapes(&doc, own, Kind::Background).len(), 1);
}

#[test]
fn the_gallery_page_goes_behind_a_background_page_made_by_hand() {
    let (st, bgm, _) = stencil();
    let (mut doc, p1, _) = drawing();
    let mut eng = Engine::new();
    let mut tx = doc.transaction("Hintergrundseite");
    let hand = tx.add_page_like(p1, "Hintergrund-1", "Background-1", true, None).unwrap();
    tx.set_background(p1, Some(hand)).unwrap();
    let logo = crate::ops::new_shape(&mut tx, &mut eng, Owner::Page(hand), crate::ops::Basic::Rectangle, [1.0, 1.0], [2.0, 2.0]).unwrap();
    tx.commit();
    // from the foreground page and from the background page shown itself (Visio 16: both)
    for from in [p1, hand] {
        let mut tx = doc.transaction("Hintergrund");
        let s = apply(&mut tx, &mut eng, from, &st, bgm, Kind::Background, "VHintergrund-", 0, false).unwrap();
        tx.commit();
        let back = doc.background_of(hand).expect("behind the page made by hand");
        assert_eq!(doc.background_of(p1), Some(hand));
        assert_eq!((target(&doc, p1), target(&doc, hand)), (Some(back), Some(back)));
        assert_eq!(doc.top_shapes(Owner::Page(hand)).collect::<Vec<_>>(), [logo]);
        assert_eq!(doc.top_shapes(Owner::Page(back)).collect::<Vec<_>>(), [s]);
        let mut tx = doc.transaction("Kein Hintergrund");
        assert_eq!(remove(&mut tx, &mut eng, from, Kind::Background, "VHintergrund-").unwrap(), 1);
        tx.commit();
        assert_eq!((doc.background_of(p1), doc.background_of(hand)), (Some(hand), None));
    }
    let names: Vec<String> = doc.pages().filter_map(|p| doc.page(p).and_then(|x| x.header.name_u).map(|n| String::from(doc.str(n)))).collect();
    assert_eq!(names, ["Page-1", "Page-2", "Background-1"]);
}

#[test]
fn a_ring_of_background_pages_ends() {
    let (st, bgm, _) = stencil();
    let (mut doc, p1, _) = drawing();
    let mut eng = Engine::new();
    let mut tx = doc.transaction("Ring");
    let a = tx.add_page_like(p1, "A", "A", true, None).unwrap();
    let b = tx.add_page_like(p1, "B", "B", true, None).unwrap();
    tx.set_background(p1, Some(a)).unwrap();
    tx.set_background(a, Some(b)).unwrap();
    // (set_background refuses a ring; a file may hold one)
    let id = tx.doc().page(a).unwrap().header.id;
    let mut h = tx.doc().page(b).unwrap().header.clone();
    h.back_page = Some(id);
    tx.set_page_header(b, h).unwrap();
    assert_eq!(target(tx.doc(), p1), None);
    let _ = apply(&mut tx, &mut eng, p1, &st, bgm, Kind::Background, "VHintergrund-", 0, false);
    tx.commit();
}

// Visio 16: Page.SetTheme on the foreground page gives its gallery page the design as well
#[test]
fn a_design_for_one_page_reaches_its_gallery_page() {
    use crate::design::{apply as design_apply, catalog};
    let (st, bgm, _) = stencil();
    let (mut doc, p1, p2) = drawing();
    let mut eng = Engine::new();
    let mut tx = doc.transaction("Hintergrund");
    apply(&mut tx, &mut eng, p1, &st, bgm, Kind::Background, "VHintergrund-", 0, false).unwrap();
    let d = catalog::contour();
    design_apply::apply(&mut tx, &mut eng, d.id, &d.theme_xml(), design_apply::Scope::Page(p1), 1).unwrap();
    tx.commit();
    let back = target(&doc, p1).unwrap();
    assert_eq!(design_apply::page_design(&doc, p1), Some((d.id, 1)));
    assert_eq!(design_apply::page_design(&doc, back), Some((d.id, 1)));
    assert_eq!(design_apply::page_design(&doc, p2), None);
}
