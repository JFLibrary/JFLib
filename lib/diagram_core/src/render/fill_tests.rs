// fill_tests -- open paths and line ends, the text's ground, DisplayMode and hatches with
// transparent colours, as Visio 16 draws them (its PNGs of 2026-12-03)
//
//   cargo test -p jflib-diagram-core --lib fill_tests

use alloc::vec::Vec;

use crate::geometry::Seg;
use crate::hit::tests::{add, add_kind, draw, new_doc, poly, rect_pts};
use crate::render::{blend, Drawing, ItemKind, Paint, Role};
use crate::*;

/// a Geometry section through the points with NoFill
fn sec(doc: &mut Document, ix: u32, pts: &[[f64; 2]], no_fill: bool) -> Section {
    let mut s = poly(doc, ix, pts);
    let c = Cell::constant(doc.intern("NoFill"), Value::Num(no_fill as u8 as f64), None);
    s.cells.push(c);
    s
}

/// one section of several sub-paths
fn join(mut a: Section, b: Section) -> Section {
    let n = a.rows.len() as u32;
    for (i, mut r) in b.rows.into_iter().enumerate() {
        r.key = RowKey::Index(n + 1 + i as u32);
        a.rows.push(r);
    }
    a
}

/// a 4 x 1 shape with its local origin at (0, 0) and these sections
fn shape(make: &dyn Fn(&mut Document) -> Vec<Section>, cells: &[(&str, f64)]) -> Drawing {
    let (mut doc, page) = new_doc();
    let s = make(&mut doc);
    add(&mut doc, page, None, 1, [2.0, 0.5], [4.0, 1.0], s, cells, None);
    draw(&doc, page)
}

/// where the line ends' tips are: the filled triangle's x (EndArrow 4) and the dot's (BeginArrow 10)
fn ends(d: &Drawing) -> Vec<f64> {
    let mut v: Vec<f64> = d
        .items
        .iter()
        .filter(|i| i.role == Role::Arrow)
        .map(|i| {
            let ItemKind::Fill { path, .. } = &i.kind else { panic!("a filled end") };
            let h = path.hull().unwrap();
            ((h[0] + h[2]) * 5.0 + 0.5) as i64 as f64 / 10.0
        })
        .collect();
    v.sort_by(f64::total_cmp);
    v
}

fn areas(d: &Drawing) -> usize {
    d.items.iter().filter(|i| i.role == Role::Shape && matches!(i.kind, ItemKind::Fill { .. })).count()
}

const V1: [[f64; 2]; 3] = [[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]];
const V2: [[f64; 2]; 3] = [[3.0, 0.0], [3.5, 1.0], [4.0, 0.0]];
const ARROWS: [(&str, f64); 3] = [("BeginArrow", 10.0), ("EndArrow", 10.0), ("LineWeight", 0.02)];

#[test]
fn fill_tests_open_paths_are_filled() {
    let d = shape(&|doc| alloc::vec![sec(doc, 0, &V1, false)], &[]);
    let ItemKind::Fill { path, .. } = &d.items[0].kind else { panic!("the fill first") };
    // closed back to its start, the line stays open
    assert!(path.subs[0].closed && path.subs[0].segs.last() == Some(&Seg::Line([0.0, 0.0])));
    let ItemKind::Stroke { path, .. } = &d.items[1].kind else { panic!("the line") };
    assert!(!path.subs[0].closed && path.subs[0].segs.len() == 2);
    // not with NoFill, and two points span no area
    assert_eq!(areas(&shape(&|doc| alloc::vec![sec(doc, 0, &V1, true)], &[])), 0);
    assert_eq!(areas(&shape(&|doc| alloc::vec![sec(doc, 0, &V1[..2], false)], &[])), 0);
    // Rounding turns the corners there are, not the ones that close the area
    let d = shape(&|doc| alloc::vec![sec(doc, 0, &V1, false)], &[("Rounding", 0.1)]);
    let ItemKind::Fill { path, .. } = &d.items[0].kind else { panic!("the fill first") };
    assert_eq!(path.subs[0].segs.iter().filter(|s| matches!(s, Seg::Cubic(..))).count(), 1);
}

#[test]
fn fill_tests_line_ends_need_nofill() {
    // none without NoFill, whatever FillPattern says
    for cells in [&[][..], &[("FillPattern", 0.0)], &[("FillForegndTrans", 1.0)]] {
        let mut c = ARROWS.to_vec();
        c.extend_from_slice(cells);
        assert!(ends(&shape(&|doc| alloc::vec![sec(doc, 0, &V1, false)], &c)).is_empty());
    }
    assert!(ends(&shape(&|doc| alloc::vec![sec(doc, 0, &V1[..2], false)], &ARROWS)).is_empty());
    assert_eq!(ends(&shape(&|doc| alloc::vec![sec(doc, 0, &V1, true)], &ARROWS)), [0.0, 1.0]);
}

#[test]
fn fill_tests_line_ends_by_section() {
    // each section with NoFill has both, whatever the others are
    assert_eq!(ends(&shape(&|doc| alloc::vec![sec(doc, 0, &V1, true), sec(doc, 1, &V2, true)], &ARROWS)), [0.0, 1.0, 3.0, 4.0]);
    assert_eq!(ends(&shape(&|doc| alloc::vec![sec(doc, 0, &V1, false), sec(doc, 1, &V2, true)], &ARROWS)), [3.0, 4.0]);
    assert_eq!(ends(&shape(&|doc| alloc::vec![sec(doc, 0, &V1, true), sec(doc, 1, &V2, false)], &ARROWS)), [0.0, 1.0]);
    // in a section: the first sub-path begins, the last one ends
    let d = shape(&|doc| { let (a, b) = (sec(doc, 0, &V1, true), sec(doc, 0, &V2, true)); alloc::vec![join(a, b)] }, &ARROWS);
    assert_eq!(ends(&d), [0.0, 4.0]);
    // a closed sub-path carries them too
    let ring = [V1[0], V1[1], V1[2], V1[0]];
    let d = shape(&|doc| alloc::vec![sec(doc, 0, &ring, true)], &ARROWS);
    assert_eq!(ends(&d), [0.0, 0.0]);
    let d = shape(&|doc| { let (a, b) = (sec(doc, 0, &ring, true), sec(doc, 0, &V2, true)); alloc::vec![join(a, b)] }, &ARROWS);
    assert_eq!(ends(&d), [0.0, 4.0]);
}

/// the ground of a text in a 4 x 2 shape at (2, 1), 12 pt, half an em a character (x0, y0, x1, y1)
fn ground(text: &str, cells: &[(&str, f64)], para: &[(&str, f64)]) -> [f64; 4] {
    let (mut doc, page) = new_doc();
    let name = doc.intern("Paragraph");
    let mut ps = Section::new(SecKey { name, index: 0 });
    let mut row = Row::new(RowKey::Index(0));
    for &(n, v) in para {
        let c = Cell::constant(doc.intern(n), Value::Num(v), None);
        row.cells.push(c);
    }
    ps.rows.push(row);
    let mut c: Vec<(&str, f64)> = alloc::vec![("TextBkgnd", 6.0)];
    c.extend_from_slice(cells);
    add(&mut doc, page, None, 1, [2.0, 1.0], [4.0, 2.0], alloc::vec![ps], &c, Some(text));
    let d = draw(&doc, page);
    let it = d.items.iter().find(|i| i.role == Role::Text && matches!(i.kind, ItemKind::Fill { .. })).expect("a ground");
    it.bbox
}

#[test]
fn fill_tests_text_ground_is_the_lines_box() {
    let near = |a: [f64; 4], b: [f64; 4]| assert!(a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9), "{a:?} {b:?}");
    const CH: f64 = 12.0 / 72.0 * 0.5;
    const LINE: f64 = 12.0 / 72.0 * 1.2;
    let m = [("LeftMargin", 0.3), ("RightMargin", 0.3), ("TopMargin", 0.2), ("BottomMargin", 0.2)];
    // centred, without the margins
    near(ground("ab", &m, &[]), [2.0 - CH, 1.0 - LINE * 0.5, 2.0 + CH, 1.0 + LINE * 0.5]);
    // as wide as the widest line; trailing spaces do not count
    near(ground("ab\nabcd\nc", &[], &[]), [2.0 - 2.0 * CH, 1.0 - LINE * 1.5, 2.0 + 2.0 * CH, 1.0 + LINE * 1.5]);
    near(ground("ab   ", &m, &[("HorzAlign", 0.0)]), [0.3, 1.0 - LINE * 0.5, 0.3 + 2.0 * CH, 1.0 + LINE * 0.5]);
    // the space before the first and after the last paragraph does not count, between them it does
    near(ground("a\nb", &[], &[("SpBefore", 0.1), ("SpAfter", 0.1)]), [2.0 - CH * 0.5, 1.0 - LINE - 0.1, 2.0 + CH * 0.5, 1.0 + LINE + 0.1]);
}

#[test]
fn fill_tests_display_mode_0_hides_the_group_itself() {
    for (mode, texts, fills) in [(0.0, 1, 1), (1.0, 2, 2), (2.0, 2, 2), (3.0, 2, 2)] {
        let (mut doc, page) = new_doc();
        let g = poly(&mut doc, 0, &rect_pts(4.0, 2.0));
        let group = add_kind(&mut doc, page, None, 1, ShapeKind::Group, [2.0, 1.0], [4.0, 2.0], alloc::vec![g], &[("DisplayMode", mode)], Some("G"));
        let g = poly(&mut doc, 0, &rect_pts(1.0, 1.0));
        add(&mut doc, page, Some(group), 2, [1.0, 1.0], [1.0, 1.0], alloc::vec![g], &[], Some("a"));
        let d = draw(&doc, page);
        let n = d.items.iter().filter(|i| matches!(i.kind, ItemKind::Text(_))).count();
        assert_eq!((n, areas(&d)), (texts, fills), "{mode}");
    }
}

#[test]
fn fill_tests_hatch_with_transparent_colours() {
    let paint = |fg: f64, bg: f64| -> Vec<Paint> {
        let d = shape(&|doc| alloc::vec![poly(doc, 0, &rect_pts(4.0, 1.0))], &[("FillPattern", 2.0), ("FillForegndTrans", fg), ("FillBkgndTrans", bg), ("FillForegnd", 2.0), ("FillBkgnd", 4.0)]);
        d.items.iter().filter_map(|i| if let ItemKind::Fill { paint, .. } = &i.kind { Some(paint.clone()) } else { None }).collect()
    };
    // opaque lines lie on the ground; transparent ones lie beside it
    assert!(matches!(paint(0.0, 0.6)[..], [Paint::Solid(_), Paint::Hatch { .. }]));
    let p = paint(0.6, 0.0);
    let [Paint::Pattern { fore, back, .. }] = &p[..] else { panic!("{p:?}") };
    assert_eq!((fore >> 24, back >> 24), (102, 255));
    assert!(matches!(paint(0.6, 1.0)[..], [Paint::Hatch { .. }]));
}

#[test]
fn fill_tests_blend_weighs_by_alpha() {
    assert_eq!(blend(0xFF00_0000, 0xFFFF_FFFF, 0.5), 0xFF80_8080);
    // a transparent colour lends none of itself
    assert_eq!(blend(0xFFFF_0000, 0x0000_FF00, 0.5), 0x80FF_0000);
    assert_eq!(blend(0, 0, 0.5), 0);
    assert_eq!((blend(0xFF11_2233, 0x8044_5566, 0.0), blend(0xFF11_2233, 0x8044_5566, 1.0)), (0xFF11_2233, 0x8044_5566));
}
