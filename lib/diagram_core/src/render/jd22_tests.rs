// jd22_tests -- (JD22 format) shadows as the display list draws them (kinds, the page's
// default, blur, a group's one shadow) and tab stops in the text layout
//
//   cargo test -p jflib-diagram-core --lib jd22

use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::hit::tests::{add, add_kind, add_rect, draw, new_doc, poly, rect_pts};
use crate::render::{Item, ItemKind, Role, TextRun};
use crate::*;

fn shadows(d: &crate::render::Drawing) -> Vec<&Item> {
    d.items.iter().filter(|i| i.role == Role::Shadow).collect()
}

fn hull(it: &Item) -> [f64; 4] {
    match &it.kind {
        ItemKind::Fill { path, .. } | ItemKind::Stroke { path, .. } => path.hull().unwrap(),
        ItemKind::Soft(s) => s.path.hull().unwrap(),
        _ => it.bbox,
    }
}

fn close4(a: [f64; 4], b: [f64; 4]) -> bool {
    a.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() < 1e-9)
}

fn page_cell(doc: &mut Document, page: PageRef, name: &str, v: f64) {
    let c = Cell::constant(doc.intern(name), Value::Num(v), None);
    doc.page_mut(page).unwrap().sheet.cells.push(c);
}

#[test]
fn jd22_simple_shadow_offset_and_scale() {
    let (mut doc, page) = new_doc();
    // a 2 x 1 rectangle at (3, 3): box 2 .. 4 by 2.5 .. 3.5
    add_rect(&mut doc, page, 1, [3.0, 3.0], [2.0, 1.0], &[("ShdwPattern", 1.0), ("ShapeShdwType", 1.0), ("ShapeShdwOffsetX", 0.2), ("ShapeShdwOffsetY", -0.1)], None);
    let d = draw(&doc, page);
    let s = shadows(&d);
    assert_eq!(s.len(), 1);
    assert!(matches!(s[0].kind, ItemKind::Fill { .. }), "no blur: a plain fill");
    assert!(close4(hull(s[0]), [2.2, 2.4, 4.2, 3.4]));
    // magnified 1.5 around the shadowed pin (3.2, 2.9)
    let (mut doc, page) = new_doc();
    add_rect(&mut doc, page, 1, [3.0, 3.0], [2.0, 1.0], &[("ShdwPattern", 1.0), ("ShapeShdwType", 1.0), ("ShapeShdwOffsetX", 0.2), ("ShapeShdwOffsetY", -0.1), ("ShapeShdwScaleFactor", 1.5)], None);
    let d = draw(&doc, page);
    assert!(close4(hull(shadows(&d)[0]), [3.2 - 1.5, 2.9 - 0.75, 3.2 + 1.5, 2.9 + 0.75]));
    // type 1 with no offset: right under the shape (Visio's; the page's default does not count)
    let (mut doc, page) = new_doc();
    add_rect(&mut doc, page, 1, [3.0, 3.0], [2.0, 1.0], &[("ShdwPattern", 1.0), ("ShapeShdwType", 1.0)], None);
    let d = draw(&doc, page);
    assert!(close4(hull(shadows(&d)[0]), [2.0, 2.5, 4.0, 3.5]));
}

#[test]
fn jd22_page_default_shadow() {
    let (mut doc, page) = new_doc();
    page_cell(&mut doc, page, "ShdwOffsetX", 0.3);
    page_cell(&mut doc, page, "ShdwOffsetY", 0.25);
    // the shape's own offset is passed over with type 0 (the page's)
    add_rect(&mut doc, page, 1, [3.0, 3.0], [2.0, 1.0], &[("ShdwPattern", 1.0), ("ShapeShdwOffsetX", 1.0)], None);
    let d = draw(&doc, page);
    assert!(close4(hull(shadows(&d)[0]), [2.3, 2.75, 4.3, 3.75]));
    // the page's oblique type: from the lowest point up along 90 degrees (to the right), half as long
    let (mut doc, page) = new_doc();
    page_cell(&mut doc, page, "ShdwOffsetX", 0.0);
    page_cell(&mut doc, page, "ShdwOffsetY", 0.0);
    page_cell(&mut doc, page, "ShdwType", 2.0);
    page_cell(&mut doc, page, "ShdwObliqueAngle", core::f64::consts::FRAC_PI_2);
    page_cell(&mut doc, page, "ShdwScaleFactor", 0.5);
    add_rect(&mut doc, page, 1, [3.0, 3.0], [2.0, 1.0], &[("ShdwPattern", 1.0)], None);
    let d = draw(&doc, page);
    let h = hull(shadows(&d)[0]);
    // the top edge (1 above the base 2.5) goes 0.5 to the right and lies on the base
    assert!(close4(h, [2.0, 2.5, 4.5, 2.5]), "{h:?}");
}

// the page's default shadow has a hard edge whatever the shape's blur says (Visio 16)
#[test]
fn jd22_page_default_shadow_is_not_blurred() {
    let (mut doc, page) = new_doc();
    page_cell(&mut doc, page, "ShdwOffsetX", 0.3);
    add_rect(&mut doc, page, 1, [3.0, 3.0], [2.0, 1.0], &[("ShdwPattern", 1.0), ("ShapeShdwType", 0.0), ("ShapeShdwBlur", 4.0 / 72.0)], None);
    let d = draw(&doc, page);
    assert!(matches!(shadows(&d)[0].kind, ItemKind::Fill { .. }));
}

#[test]
fn jd22_blurred_shadow_is_soft() {
    let (mut doc, page) = new_doc();
    let blur = 4.0 / 72.0;
    add_rect(&mut doc, page, 1, [3.0, 3.0], [2.0, 1.0], &[("ShdwPattern", 1.0), ("ShapeShdwType", 1.0), ("ShapeShdwOffsetY", -0.1), ("ShapeShdwBlur", blur), ("ShdwForegndTrans", 0.6)], None);
    let d = draw(&doc, page);
    let s = shadows(&d);
    let ItemKind::Soft(soft) = &s[0].kind else { panic!("a soft item") };
    assert!((soft.blur - blur).abs() < 1e-12);
    assert!(soft.stroke.is_none());
    assert_eq!(soft.color >> 24, 102, "60 % transparent");
    // the box reaches 1.5 blur past the shadow
    let b = s[0].bbox;
    assert!((b[0] - (2.0 - 1.5 * blur)).abs() < 1e-9 && (b[1] - (2.4 - 1.5 * blur)).abs() < 1e-9);
    // a line without fill casts a soft line
    let (mut doc, page) = new_doc();
    let g = poly(&mut doc, 0, &[[0.0, 0.0], [2.0, 0.0]]);
    add(&mut doc, page, None, 1, [3.0, 3.0], [2.0, 0.0], alloc::vec![g], &[("ShdwPattern", 1.0), ("ShapeShdwType", 1.0), ("ShapeShdwBlur", blur)], None);
    let d = draw(&doc, page);
    let ItemKind::Soft(soft) = &shadows(&d)[0].kind else { panic!("a soft line") };
    assert!(soft.stroke.is_some());
}

#[test]
fn jd22_group_casts_one_shadow() {
    let (mut doc, page) = new_doc();
    let gs = poly(&mut doc, 0, &rect_pts(4.0, 2.0));
    let group = add_kind(&mut doc, page, None, 1, ShapeKind::Group, [4.0, 4.0], [4.0, 2.0], alloc::vec![gs], &[("ShdwPattern", 1.0), ("ShapeShdwType", 1.0), ("ShapeShdwOffsetX", 0.1), ("ShapeShdwShow", 0.0)], None);
    // two members with shadows of their own
    for (id, x) in [(2u32, 1.0), (3, 3.0)] {
        let g = poly(&mut doc, 0, &rect_pts(1.0, 1.0));
        add(&mut doc, page, Some(group), id, [x, 1.0], [1.0, 1.0], alloc::vec![g], &[("ShdwPattern", 1.0), ("ShapeShdwType", 1.0), ("ShapeShdwOffsetX", 0.5)], None);
    }
    let d = draw(&doc, page);
    let s = shadows(&d);
    assert_eq!(s.len(), 1, "one shadow for the group");
    assert_eq!(s[0].shape, group);
    // without ShapeShdwShow 0 every shape casts its own
    let (mut doc, page) = new_doc();
    let gs = poly(&mut doc, 0, &rect_pts(4.0, 2.0));
    let group = add_kind(&mut doc, page, None, 1, ShapeKind::Group, [4.0, 4.0], [4.0, 2.0], alloc::vec![gs], &[("ShdwPattern", 1.0), ("ShapeShdwType", 1.0)], None);
    for (id, x) in [(2u32, 1.0), (3, 3.0)] {
        let g = poly(&mut doc, 0, &rect_pts(1.0, 1.0));
        add(&mut doc, page, Some(group), id, [x, 1.0], [1.0, 1.0], alloc::vec![g], &[("ShdwPattern", 1.0), ("ShapeShdwType", 1.0)], None);
    }
    assert_eq!(shadows(&draw(&doc, page)).len(), 3);
}

// ---- tab stops

/// a 4 x 1 inch shape with the text, no margins, left aligned, 12 pt (ApproxMeasure: half an
/// em per character), with the Tabs row 0 of (position, alignment)
fn tab_runs(text: &str, stops: &[(f64, f64)], default: Option<f64>) -> Vec<TextRun> {
    tab_runs_in(text, stops, default, 0.0, '.')
}

// with a left margin and the place's decimal sign
fn tab_runs_in(text: &str, stops: &[(f64, f64)], default: Option<f64>, margin: f64, decimal: char) -> Vec<TextRun> {
    let (mut doc, page) = new_doc();
    doc.fields.decimal = decimal;
    let mut cells: Vec<(&str, f64)> = alloc::vec![("LeftMargin", margin), ("RightMargin", 0.0), ("TopMargin", 0.0), ("BottomMargin", 0.0)];
    if let Some(d) = default {
        cells.push(("DefaultTabStop", d));
    }
    let tabs = doc.intern("Tabs");
    let mut sec = Section::new(SecKey { name: tabs, index: 0 });
    let mut row = Row::new(RowKey::Index(0));
    for (k, &(pos, al)) in stops.iter().enumerate() {
        row.cells.push(Cell::constant(doc.intern(&alloc::format!("Position{k}")), Value::Num(pos), None));
        row.cells.push(Cell::constant(doc.intern(&alloc::format!("Alignment{k}")), Value::Num(al), None));
    }
    sec.rows.push(row);
    let para = doc.intern("Paragraph");
    let mut ps = Section::new(SecKey { name: para, index: 0 });
    let mut pr = Row::new(RowKey::Index(0));
    pr.cells.push(Cell::constant(doc.intern("HorzAlign"), Value::Num(0.0), None));
    ps.rows.push(pr);
    let s = add(&mut doc, page, None, 1, [4.0, 4.0], [4.0, 1.0], alloc::vec![sec, ps], &cells, Some(text));
    let d = draw(&doc, page);
    let mut runs: Vec<TextRun> = Vec::new();
    for it in d.items.iter().filter(|i| i.shape == s) {
        if let ItemKind::Text(t) = &it.kind {
            runs.extend(t.runs.iter().cloned());
        }
    }
    runs
}

fn x_of(runs: &[TextRun], text: &str) -> f64 {
    runs.iter().find(|r| r.text == text).map(|r| r.at[0]).unwrap_or(f64::NAN)
}

/// 12 pt, half an em per character
const CH: f64 = 12.0 / 72.0 * 0.5;

#[test]
fn jd22_tab_stops_of_all_kinds() {
    // left: the text after the tab starts at the stop
    let r = tab_runs("a\tb", &[(1.0, 0.0)], None);
    assert!((x_of(&r, "b") - 1.0).abs() < 1e-9, "{r:?}");
    assert!((x_of(&r, "a") - 0.0).abs() < 1e-9);
    // centre: centred on the stop
    let r = tab_runs("a\tbb", &[(2.0, 1.0)], None);
    assert!((x_of(&r, "bb") - (2.0 - CH)).abs() < 1e-9, "{r:?}");
    // right: ends at the stop
    let r = tab_runs("a\tbbb", &[(3.0, 2.0)], None);
    assert!((x_of(&r, "bbb") - (3.0 - 3.0 * CH)).abs() < 1e-9, "{r:?}");
    // decimal: the point at the stop ("12" before it)
    let r = tab_runs("a\t12.50", &[(2.5, 3.0)], None);
    assert!((x_of(&r, "12.50") - (2.5 - 2.0 * CH)).abs() < 1e-9, "{r:?}");
    // comma (4): the comma at the stop; decimal without a point: as a right stop
    let r = tab_runs("a\t1,5", &[(2.5, 4.0)], None);
    assert!((x_of(&r, "1,5") - (2.5 - CH)).abs() < 1e-9, "{r:?}");
    let r = tab_runs("a\t125", &[(2.5, 3.0)], None);
    assert!((x_of(&r, "125") - (2.5 - 3.0 * CH)).abs() < 1e-9, "{r:?}");
}

// Visio 16 (2026-12-02): a stop at 20 mm in a block with a margin of 4 pt starts the text at 20 mm
// plus 4 pt; a decimal stop on a German system takes the comma ("12.5" ends at the stop)
#[test]
fn jd22_tab_stops_count_from_the_inner_edge_and_take_the_places_decimal_sign() {
    let m = 4.0 / 72.0;
    for (stops, text, find, at) in [
        (&[(1.0, 0.0)][..], "a	b", "b", 1.0 + m),
        (&[(2.0, 2.0)][..], "a	bbb", "bbb", 2.0 + m - 3.0 * CH),
        (&[][..], "a	b", "b", 0.5 + m),
        (&[(2.5, 3.0)][..], "a	12.5", "12.5", 2.5 + m - 4.0 * CH),
        (&[(2.5, 3.0)][..], "a	12,5", "12,5", 2.5 + m - 2.0 * CH),
        (&[(2.5, 4.0)][..], "a	12,5", "12,5", 2.5 + m - 2.0 * CH),
    ] {
        let r = tab_runs_in(text, stops, None, m, ',');
        assert!((x_of(&r, find) - at).abs() < 1e-9, "{text:?} {r:?}");
    }
}

#[test]
fn jd22_tab_stops_in_order_then_defaults() {
    // two stops given out of order, then the default stops (0.75) past the last
    let r = tab_runs("a\tb\tc\td", &[(2.0, 0.0), (1.0, 0.0)], Some(0.75));
    assert!((x_of(&r, "b") - 1.0).abs() < 1e-9, "{r:?}");
    assert!((x_of(&r, "c") - 2.0).abs() < 1e-9, "{r:?}");
    assert!((x_of(&r, "d") - 2.25).abs() < 1e-9, "{r:?}");
    // no stops: the default stops from the block's inner edge
    let r = tab_runs("a\tb", &[], None);
    assert!((x_of(&r, "b") - 0.5).abs() < 1e-9, "{r:?}");
    // a centre stop too close to the pen: the text stays where the pen is
    let r = tab_runs("aaaa\tbbbbbbbbbb", &[(0.4, 1.0)], None);
    assert!((x_of(&r, "bbbbbbbbbb") - 4.0 * CH).abs() < 1e-9, "{r:?}");
}

#[test]
fn jd22_tab_row_of_tp_mark() {
    // a text naming Tabs row 1 with tp
    let (mut doc, page) = new_doc();
    let tabs = doc.intern("Tabs");
    let mut sec = Section::new(SecKey { name: tabs, index: 0 });
    for (ix, pos) in [(0u32, 1.0), (1, 2.0)] {
        let mut row = Row::new(RowKey::Index(ix));
        row.cells.push(Cell::constant(doc.intern("Position0"), Value::Num(pos), None));
        row.cells.push(Cell::constant(doc.intern("Alignment0"), Value::Num(0.0), None));
        sec.rows.push(row);
    }
    let para = doc.intern("Paragraph");
    let mut ps = Section::new(SecKey { name: para, index: 0 });
    let mut pr = Row::new(RowKey::Index(0));
    pr.cells.push(Cell::constant(doc.intern("HorzAlign"), Value::Num(0.0), None));
    ps.rows.push(pr);
    let mut data = ShapeData::new(ShapeKind::Shape);
    for (n, v) in [("PinX", 4.0), ("PinY", 4.0), ("Width", 4.0), ("Height", 1.0), ("LocPinX", 2.0), ("LocPinY", 0.5), ("LeftMargin", 0.0)] {
        let c = Cell::constant(doc.intern(n), Value::Num(v), None);
        data.sheet.cells.push(c);
    }
    data.sheet.sections = alloc::vec![sec, ps];
    let mut text = Text::plain("a\tb\n");
    text.items.insert(0, TextItem::Tp(1));
    data.text = Some(Box::new(text));
    let slot = doc.page_mut(page).unwrap().shapes.insert(None, 1, data).unwrap();
    let s = ShapeRef { owner: Owner::Page(page), slot };
    assert_eq!(crate::render::tab_stops(&doc, SheetRef::Shape(s), 1), alloc::vec![(2.0, 0)]);
    let d = draw(&doc, page);
    let runs: Vec<TextRun> = d.items.iter().filter_map(|i| if let ItemKind::Text(t) = &i.kind { Some(t.runs.clone()) } else { None }).flatten().collect();
    assert!((x_of(&runs, "b") - 2.0).abs() < 1e-9, "{runs:?}");
}
