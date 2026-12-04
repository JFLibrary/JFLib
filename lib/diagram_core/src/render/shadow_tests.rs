// shadow_tests -- what casts a shadow (shadow.rs, file header), as Visio 16 draws it (its PNGs
// of 2026-12-03)
//
//   cargo test -p jflib-diagram-core --lib shadow_tests

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::hit::tests::{add, add_kind, add_rect, draw, new_doc, poly, rect_pts};
use crate::render::{Item, ItemKind, Paint, Role};
use crate::*;

/// a plain shadow, 1 to the right and 0.5 down; ShdwForegnd is palette colour 2 (red)
const SHADOW: [(&str, f64); 5] = [("ShdwPattern", 1.0), ("ShdwForegnd", 2.0), ("ShapeShdwType", 1.0), ("ShapeShdwOffsetX", 1.0), ("ShapeShdwOffsetY", -0.5)];

/// a shape's cells with the shadow's
fn with(cells: &[(&'static str, f64)]) -> Vec<(&'static str, f64)> {
    let mut v: Vec<(&str, f64)> = SHADOW.iter().copied().filter(|s| !cells.iter().any(|c| c.0 == s.0)).collect();
    v.extend_from_slice(cells);
    v
}

/// an item in a word: what it is, its colour, where its box's middle lies
fn word(k: &ItemKind) -> String {
    match k {
        ItemKind::Fill { path, paint } => {
            let h = path.hull().unwrap();
            let at = format!("{:.1},{:.1}", (h[0] + h[2]) * 0.5, (h[1] + h[3]) * 0.5);
            match paint {
                Paint::Solid(c) => format!("fill {c:08X} {at}"),
                Paint::Hatch { color, .. } => format!("hatch {color:08X} {at}"),
                Paint::Pattern { fore, back, .. } => format!("pattern {fore:08X} {back:08X} {at}"),
                Paint::Gradient(g) => format!("gradient {:?} {at}", g.stops.iter().map(|s| s.1 >> 24).collect::<Vec<_>>()),
            }
        }
        ItemKind::Stroke { path, stroke } => {
            let h = path.hull().unwrap();
            format!("line {:08X} {:.1},{:.1}", stroke.color, (h[0] + h[2]) * 0.5, (h[1] + h[3]) * 0.5)
        }
        ItemKind::Text(t) => format!("text {:08X} {}", t.runs[0].color, t.runs[0].text),
        ItemKind::Image(_) => String::from("image"),
        ItemKind::Soft(s) => format!("soft {:08X} {:?}", s.color, s.parts.iter().map(word).collect::<Vec<_>>()),
    }
}

fn shadows(d: &render::Drawing) -> Vec<String> {
    d.items.iter().filter(|i| i.role == Role::Shadow).map(|i| word(&i.kind)).collect()
}

/// the shadow of a 2 x 1 rectangle at (3, 3) with the text T
fn of(cells: &[(&'static str, f64)]) -> Vec<String> {
    let (mut doc, page) = new_doc();
    add_rect(&mut doc, page, 1, [3.0, 3.0], [2.0, 1.0], &with(cells), Some("T"));
    shadows(&draw(&doc, page))
}

const FILL: &str = "fill FFFF0000 4.0,2.5";
const LINE: &str = "line FFFF0000 4.0,2.5";
const TEXT: &str = "text FFFF0000 T";

#[test]
fn shadow_tests_fill_line_and_text() {
    // the text casts only without a fill pattern
    assert_eq!(of(&[]), [FILL, LINE]);
    assert_eq!(of(&[("LinePattern", 0.0)]), [FILL]);
    assert_eq!(of(&[("FillPattern", 0.0)]), [LINE, TEXT]);
    assert_eq!(of(&[("FillPattern", 0.0), ("LinePattern", 0.0)]), [TEXT]);
    // a fill 100 % transparent casts none, and its text neither
    assert_eq!(of(&[("FillForegndTrans", 1.0)]), [LINE]);
    // each with its own transparency
    assert_eq!(of(&[("FillForegndTrans", 0.6)]), ["fill 66FF0000 4.0,2.5", LINE]);
    assert_eq!(of(&[("FillPattern", 0.0), ("LineColorTrans", 0.6)]), ["line 66FF0000 4.0,2.5", TEXT]);
    // a text's ground casts too (it covers the text)
    assert_eq!(of(&[("FillPattern", 0.0), ("LinePattern", 0.0), ("TextBkgnd", 6.0)]).len(), 2);
    // ShdwPattern only says that there is one
    assert_eq!(of(&[("ShdwPattern", 5.0)]), [FILL, LINE]);
    // an unfilled geometry of a shape with a fill pattern: its line alone
    let (mut doc, page) = new_doc();
    let mut g = poly(&mut doc, 0, &rect_pts(2.0, 1.0));
    let c = Cell::constant(doc.intern("NoFill"), Value::Num(1.0), None);
    g.cells.push(c);
    add(&mut doc, page, None, 1, [3.0, 3.0], [2.0, 1.0], alloc::vec![g], &with(&[]), Some("T"));
    assert_eq!(shadows(&draw(&doc, page)), [LINE]);
    // a text without a geometry casts none, with a hidden one it does
    for (noshow, want) in [(None, &[][..]), (Some(1.0), &[TEXT][..])] {
        let (mut doc, page) = new_doc();
        let g = noshow.map(|v| {
            let mut g = poly(&mut doc, 0, &rect_pts(2.0, 1.0));
            let c = Cell::constant(doc.intern("NoShow"), Value::Num(v), None);
            g.cells.push(c);
            g
        });
        add(&mut doc, page, None, 1, [3.0, 3.0], [2.0, 1.0], g.into_iter().collect(), &with(&[("FillPattern", 0.0)]), Some("T"));
        assert_eq!(shadows(&draw(&doc, page)), want);
    }
}

#[test]
fn shadow_tests_patterns() {
    // an opaque hatch: an area; on a transparent ground: its lines
    let hatch = |c: &[(&'static str, f64)]| {
        let mut v = alloc::vec![("FillPattern", 2.0), ("LinePattern", 0.0)];
        v.extend_from_slice(c);
        of(&v)
    };
    assert_eq!(hatch(&[]), [FILL]);
    assert_eq!(hatch(&[("FillBkgndTrans", 1.0)]), ["hatch FFFF0000 4.0,2.5"]);
    assert_eq!(hatch(&[("FillForegndTrans", 1.0)]), ["pattern 00FF0000 FFFF0000 4.0,2.5"]);
    assert_eq!(hatch(&[("FillForegndTrans", 0.6), ("FillBkgndTrans", 0.6)]), ["fill 66FF0000 4.0,2.5"]);
    // a gradient's opaque stops: an area (FillPattern 25)
    assert_eq!(of(&[("FillPattern", 25.0), ("LinePattern", 0.0)]), [FILL]);
    assert_eq!(of(&[("FillPattern", 25.0), ("LinePattern", 0.0), ("FillBkgndTrans", 1.0)]), ["gradient [255, 0] 4.0,2.5"]);
}

#[test]
fn shadow_tests_one_coverage() {
    // a transparent shadow of several parts is one item: their overlap is no darker
    assert_eq!(of(&[("ShdwForegndTrans", 0.6)]), [format!("soft 66FF0000 {:?}", [FILL, LINE])]);
    // of one part: the part itself
    assert_eq!(of(&[("ShdwForegndTrans", 0.6), ("LinePattern", 0.0)]), ["fill 66FF0000 4.0,2.5"]);
    assert_eq!(of(&[("ShapeShdwBlur", 0.1), ("FillPattern", 0.0)]), [format!("soft FFFF0000 {:?}", [LINE, TEXT])]);
}

#[test]
fn shadow_tests_magnification() {
    // 0 (a design without a shadow gives it) and below: none
    for k in [0.0, -1.0] {
        assert!(of(&[("ShapeShdwScaleFactor", k)]).is_empty());
        assert!(of(&[("ShapeShdwScaleFactor", k), ("ShapeShdwType", 2.0)]).is_empty());
    }
    assert_eq!(of(&[("ShapeShdwScaleFactor", 0.5)]).len(), 2);
    // the page's, for a shadow of the page's kind
    let (mut doc, page) = new_doc();
    let c = Cell::constant(doc.intern("ShdwScaleFactor"), Value::Num(0.0), None);
    doc.page_mut(page).unwrap().sheet.cells.push(c);
    add_rect(&mut doc, page, 1, [3.0, 3.0], [2.0, 1.0], &with(&[("ShapeShdwType", 0.0)]), None);
    assert!(shadows(&draw(&doc, page)).is_empty());
    // lines and texts grow with it
    let (mut doc, page) = new_doc();
    add_rect(&mut doc, page, 1, [3.0, 3.0], [2.0, 1.0], &with(&[("ShapeShdwScaleFactor", 2.0), ("FillPattern", 0.0), ("LineWeight", 0.05)]), Some("T"));
    let d = draw(&doc, page);
    let of_shape = |role: Role| -> Vec<&Item> { d.items.iter().filter(|i| (i.role == Role::Shadow) == (role == Role::Shadow)).collect() };
    let (sh, own) = (of_shape(Role::Shadow), of_shape(Role::Shape));
    let (ItemKind::Stroke { stroke: a, .. }, ItemKind::Stroke { stroke: b, .. }) = (&sh[0].kind, &own[0].kind) else { panic!("lines") };
    assert!((a.width - 2.0 * b.width).abs() < 1e-12);
    let (ItemKind::Text(a), ItemKind::Text(b)) = (&sh[1].kind, &own[1].kind) else { panic!("texts") };
    assert!((a.xform.scale_factor() - 2.0 * b.xform.scale_factor()).abs() < 1e-9);
}

#[test]
fn shadow_tests_oblique_base() {
    // straight up, half as high, from half the line's width below the geometry
    let (mut doc, page) = new_doc();
    add_rect(&mut doc, page, 1, [3.0, 3.0], [2.0, 1.0], &with(&[("ShapeShdwType", 2.0), ("ShapeShdwScaleFactor", 0.5), ("ShapeShdwOffsetX", 0.0), ("ShapeShdwOffsetY", 0.0), ("LineWeight", 0.2)]), None);
    let d = draw(&doc, page);
    let ItemKind::Fill { path, .. } = &d.items[0].kind else { panic!("the fill first") };
    let h = path.hull().unwrap();
    assert!((h[1] - 2.45).abs() < 1e-9 && (h[3] - 2.95).abs() < 1e-9, "{h:?}");
}

/// a group at (3, 3) without geometry, with a filled member (a) and an unfilled one (b, its text
/// casts) -> its shadows; `group`, `member`: their cells
fn group(group: &[(&'static str, f64)], member: &[(&'static str, f64)]) -> Vec<String> {
    let (mut doc, page) = new_doc();
    let g = add_kind(&mut doc, page, None, 1, ShapeKind::Group, [3.0, 3.0], [4.0, 2.0], Vec::new(), &with(group), None);
    for (id, x, pat, t) in [(2u32, 1.0, 1.0, "a"), (3, 3.0, 0.0, "b")] {
        let geo = poly(&mut doc, 0, &rect_pts(1.0, 1.0));
        let mut cells = with(member);
        cells.extend([("FillPattern", pat), ("LinePattern", 1.0 - pat), ("ShdwForegnd", 3.0)]);
        let mut seen: Vec<(&str, f64)> = Vec::new();
        for c in cells.into_iter().rev() {
            if !seen.iter().any(|s| s.0 == c.0) {
                seen.push(c);
            }
        }
        add(&mut doc, page, Some(g), id, [x, 1.0], [1.0, 1.0], alloc::vec![geo], &seen, Some(t));
    }
    shadows(&draw(&doc, page))
}

#[test]
fn shadow_tests_show_of_groups_and_members() {
    let none = [("ShdwPattern", 0.0)];
    let own = ["fill FF00FF00 3.0,2.5", "line FF00FF00 5.0,2.5", "text FF00FF00 b"];
    // the group, 0 (and no cell): its own geometry alone, here none
    assert_eq!(group(&[("ShapeShdwShow", 0.0)], &none), [""; 0]);
    assert_eq!(group(&[], &[("ShapeShdwShow", 0.0)]), own);
    // 1 and 2: all it draws, the members' texts too
    let all = ["fill FFFF0000 3.0,2.5", "text FFFF0000 a", "line FFFF0000 5.0,2.5", "text FFFF0000 b"];
    for show in [1.0, 2.0] {
        assert_eq!(group(&[("ShapeShdwShow", show)], &none), all);
        // with their shadows, when they cast some of their own (theirs on top of the group's)
        let both = group(&[("ShapeShdwShow", show)], &[("ShapeShdwShow", 2.0)]);
        assert_eq!((both.len(), both.iter().filter(|s| s.contains("FF0000 ") && s.contains(" FFFF")).count()), (10, 7), "{both:?}");
        assert_eq!(group(&[("ShapeShdwShow", show)], &[("ShapeShdwShow", 1.0)]), all);
    }
    // a member, 1: none of its own; 0 and 2: its own, whatever the group says
    for (show, want) in [(0.0, &own[..]), (1.0, &[]), (2.0, &own[..])] {
        assert_eq!(group(&none, &[("ShapeShdwShow", show)]), want);
    }
    // at the top level it does not matter
    for show in [0.0, 1.0, 2.0] {
        assert_eq!(of(&[("ShapeShdwShow", show)]), [FILL, LINE]);
    }
    // the group's shadow lies under all of it
    let (mut doc, page) = new_doc();
    let g = add_kind(&mut doc, page, None, 1, ShapeKind::Group, [3.0, 3.0], [4.0, 2.0], Vec::new(), &with(&[("ShapeShdwShow", 2.0)]), None);
    let geo = poly(&mut doc, 0, &rect_pts(1.0, 1.0));
    add(&mut doc, page, Some(g), 2, [1.0, 1.0], [1.0, 1.0], alloc::vec![geo], &[], None);
    let d = draw(&doc, page);
    assert!(d.items[0].role == Role::Shadow && d.items[0].shape == g && d.items[2].role == Role::Shape, "{:?}", d.items.iter().map(|i| i.role).collect::<Vec<_>>());
}

// groups within groups, all casting the shadow of all they draw: what is drawn doubles only for
// the innermost ones
#[test]
fn shadow_tests_nested_groups_stay_bounded() {
    for blur in [0.0, 0.1] {
        let (mut doc, page) = new_doc();
        let cells = with(&[("ShapeShdwShow", 2.0), ("ShapeShdwBlur", blur)]);
        let mut parent = None;
        for id in 1..=100u32 {
            parent = Some(add_kind(&mut doc, page, parent, id, ShapeKind::Group, [2.0, 1.0], [4.0, 2.0], Vec::new(), &cells, None));
        }
        let g = poly(&mut doc, 0, &rect_pts(1.0, 1.0));
        add(&mut doc, page, parent, 101, [1.0, 1.0], [1.0, 1.0], alloc::vec![g], &[], None);
        fn weight(k: &ItemKind) -> usize {
            if let ItemKind::Soft(s) = k { 1 + s.parts.iter().map(weight).sum::<usize>() } else { 1 }
        }
        let d = draw(&doc, page);
        let n: usize = d.items.iter().map(|i| weight(&i.kind)).sum();
        assert!((200..1000).contains(&n), "{n}");
    }
}

// an inner shadow: one item over all the shape draws, its text too; the offset is kept, the
// magnification and the oblique angle do not count
#[test]
fn shadow_tests_inner() {
    let (mut doc, page) = new_doc();
    add_rect(&mut doc, page, 1, [3.0, 3.0], [2.0, 1.0], &with(&[("ShapeShdwType", 3.0), ("ShapeShdwScaleFactor", 2.0), ("ShapeShdwBlur", 0.05), ("FillPattern", 0.0)]), Some("T"));
    let d = draw(&doc, page);
    let last = d.items.last().unwrap();
    let ItemKind::Soft(s) = &last.kind else { panic!("the inner shadow last") };
    assert_eq!((last.role, s.inner, s.blur), (Role::Shadow, Some([1.0, -0.5]), 0.05));
    assert_eq!(s.parts.iter().map(word).collect::<Vec<_>>(), ["line FFFF0000 3.0,3.0", "text FFFF0000 T"]);
    assert_eq!(d.items.iter().filter(|i| i.role == Role::Shadow).count(), 1);
    // the page's kind 3 for a shape of the page's kind
    let (mut doc, page) = new_doc();
    let c = Cell::constant(doc.intern("ShdwType"), Value::Num(3.0), None);
    doc.page_mut(page).unwrap().sheet.cells.push(c);
    add_rect(&mut doc, page, 1, [3.0, 3.0], [2.0, 1.0], &with(&[("ShapeShdwType", 0.0)]), None);
    let d = draw(&doc, page);
    assert!(matches!(&d.items.last().unwrap().kind, ItemKind::Soft(s) if s.inner == Some([0.125, -0.125])));
    assert!(d.notes.is_empty());
}
