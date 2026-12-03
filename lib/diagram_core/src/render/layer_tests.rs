// layer_tests -- what a layer's colour makes of its shapes (render/mod.rs, file header), as
// Visio 16 draws them (its PNG and SVG of 2026-12-02)
//
//   cargo test -p jflib-diagram-core --lib layer_color

use alloc::vec::Vec;

use crate::hit::tests::{add, add_rect, draw, new_doc, poly};
use crate::render::{Drawing, ItemKind, Paint, Role};
use crate::*;

const BLUE: &str = "#0000ff";

/// layers with these colours (empty: 255, none) and transparencies
fn layers(doc: &mut Document, page: PageRef, list: &[(&str, f64)]) {
    let mut sec = Section::new(SecKey::one(doc.intern("Layer")));
    for (i, &(color, trans)) in list.iter().enumerate() {
        let mut row = Row::new(RowKey::Index(i as u32));
        let v = if color.is_empty() { Value::Num(255.0) } else { Value::Text(doc.intern(color)) };
        row.cells.push(Cell::constant(doc.intern("Color"), v, None));
        row.cells.push(Cell::constant(doc.intern("ColorTrans"), Value::Num(trans), None));
        row.cells.push(Cell::constant(doc.intern("Visible"), Value::Num(1.0), None));
        sec.rows.push(row);
    }
    doc.page_mut(page).unwrap().sheet.sections.push(sec);
}

/// put the shape on the layers "0;1" and give it text cells (colours)
fn on(doc: &mut Document, s: ShapeRef, member: &str, texts: &[(&str, &str)]) {
    let mut cells = alloc::vec![("LayerMember", member)];
    cells.extend_from_slice(texts);
    for (n, v) in cells {
        let c = Cell::constant(doc.intern(n), Value::Text(doc.intern(v)), None);
        doc.sheet_mut(SheetRef::Shape(s)).unwrap().cells.push(c);
    }
}

/// what one shape draws: the fills, the line and the text colours
#[derive(Debug, Default, PartialEq)]
struct Look {
    fills: Vec<Paint>,
    lines: Vec<u32>,
    text: Vec<u32>,
    ground: Vec<Paint>,
}

fn look(d: &Drawing) -> Look {
    let mut l = Look::default();
    for i in &d.items {
        match (&i.kind, i.role) {
            (_, Role::Shadow) => {}
            (ItemKind::Fill { paint, .. }, Role::Text) => l.ground.push(paint.clone()),
            (ItemKind::Fill { paint, .. }, _) => l.fills.push(paint.clone()),
            (ItemKind::Stroke { stroke, .. }, _) => l.lines.push(stroke.color),
            (ItemKind::Text(t), _) => l.text.extend(t.runs.iter().map(|r| r.color)),
            _ => {}
        }
    }
    l
}

/// a rectangle with text and own colours on layers of these colours
fn boxed(list: &[(&str, f64)], member: &str, cells: &[(&str, f64)]) -> Look {
    let (mut doc, page) = new_doc();
    layers(&mut doc, page, list);
    let s = add_rect(&mut doc, page, 1, [3.0, 3.0], [2.0, 1.0], cells, Some("Text"));
    on(&mut doc, s, member, &[("FillForegnd", "#ffc800"), ("FillBkgnd", "#00c800"), ("LineColor", "#008000")]);
    look(&draw(&doc, page))
}

#[test]
fn layer_color_fills_white_and_draws_in_the_colour() {
    let want = Look { fills: alloc::vec![Paint::Solid(0xFFFF_FFFF)], lines: alloc::vec![0xFF00_00FF], text: alloc::vec![0xFF00_00FF], ground: Vec::new() };
    assert_eq!(boxed(&[(BLUE, 0.0)], "0", &[]), want);
    // own transparencies do not count, also 100 %
    assert_eq!(boxed(&[(BLUE, 0.0)], "0", &[("FillForegndTrans", 1.0), ("LineColorTrans", 0.5)]), want);
    // without a colour the shape keeps its own
    let own = boxed(&[("", 0.0)], "0", &[]);
    assert_eq!((own.fills, own.lines), (alloc::vec![Paint::Solid(0xFFFF_C800)], alloc::vec![0xFF00_8000]));
    // no fill stays no fill
    assert!(boxed(&[(BLUE, 0.0)], "0", &[("FillPattern", 0.0)]).fills.is_empty());
    // only a white layer fills black
    let white = boxed(&[("#ffffff", 0.0)], "0", &[]);
    assert_eq!((white.fills, white.lines, white.text), (alloc::vec![Paint::Solid(0xFF00_0000)], alloc::vec![0xFFFF_FFFF], alloc::vec![0xFFFF_FFFF]));
    assert_eq!(boxed(&[("#fffffe", 0.0)], "0", &[]).fills, alloc::vec![Paint::Solid(0xFFFF_FFFF)]);
    // the layer's transparency is on everything
    let half = boxed(&[(BLUE, 0.5)], "0", &[]);
    assert_eq!((half.fills, half.lines, half.text), (alloc::vec![Paint::Solid(0x80FF_FFFF)], alloc::vec![0x8000_00FF], alloc::vec![0x8000_00FF]));
}

#[test]
fn layer_color_patterns_and_gradients() {
    // a hatch: the layer's colour on white
    let l = boxed(&[(BLUE, 0.0)], "0", &[("FillPattern", 4.0), ("FillForegndTrans", 0.5), ("FillBkgndTrans", 0.5)]);
    assert!(matches!(&l.fills[..], [Paint::Solid(0xFFFF_FFFF), Paint::Hatch { color: 0xFF00_00FF, .. }]), "{:?}", l.fills);
    // an old gradient (28): from the layer's colour to white
    let l = boxed(&[(BLUE, 0.0)], "0", &[("FillPattern", 28.0)]);
    let Paint::Gradient(g) = &l.fills[0] else { panic!("{:?}", l.fills) };
    assert_eq!((g.stops[0].1, g.stops[g.stops.len() - 1].1), (0xFF00_00FF, 0xFFFF_FFFF));
    // FillGradientEnabled: plain white
    let (mut doc, page) = new_doc();
    layers(&mut doc, page, &[(BLUE, 0.0)]);
    let g = poly(&mut doc, 0, &[[0.0, 0.0], [2.0, 0.0], [2.0, 1.0], [0.0, 1.0], [0.0, 0.0]]);
    let mut sec = Section::new(SecKey::one(doc.intern("FillGradient")));
    for (i, c) in ["#ff0000", "#008000"].iter().enumerate() {
        let mut row = Row::new(RowKey::Index(i as u32));
        row.cells.push(Cell::constant(doc.intern("GradientStopColor"), Value::Text(doc.intern(c)), None));
        row.cells.push(Cell::constant(doc.intern("GradientStopPosition"), Value::Num(i as f64), None));
        sec.rows.push(row);
    }
    let s = add(&mut doc, page, None, 1, [3.0, 3.0], [2.0, 1.0], alloc::vec![g, sec], &[("FillGradientEnabled", 1.0)], None);
    assert!(matches!(look(&draw(&doc, page)).fills[..], [Paint::Gradient(_)]));
    on(&mut doc, s, "0", &[]);
    assert_eq!(look(&draw(&doc, page)).fills, alloc::vec![Paint::Solid(0xFFFF_FFFF)]);
}

#[test]
fn layer_color_text_background_and_shadow() {
    // the text's background in the fill's colour (TextBkgnd 6: colour 5, yellow)
    let l = boxed(&[(BLUE, 0.0)], "0", &[("TextBkgnd", 6.0)]);
    assert_eq!(l.ground, alloc::vec![Paint::Solid(0xFFFF_FFFF)]);
    assert_eq!(boxed(&[("#ffffff", 0.0)], "0", &[("TextBkgnd", 6.0)]).ground, alloc::vec![Paint::Solid(0xFF00_0000)]);
    // a shadow keeps its own colour
    let (mut doc, page) = new_doc();
    layers(&mut doc, page, &[(BLUE, 0.0)]);
    let s = add_rect(&mut doc, page, 1, [3.0, 3.0], [2.0, 1.0], &[("ShdwPattern", 1.0), ("ShapeShdwType", 1.0), ("ShapeShdwOffsetX", 0.1)], None);
    on(&mut doc, s, "0", &[("ShdwForegnd", "#ff00ff")]);
    let d = draw(&doc, page);
    let sh: Vec<&ItemKind> = d.items.iter().filter(|i| i.role == Role::Shadow).map(|i| &i.kind).collect();
    assert!(matches!(sh[..], [ItemKind::Fill { paint: Paint::Solid(0xFFFF_00FF), .. }, ItemKind::Stroke { .. }]), "{sh:?}");
}

#[test]
fn layer_color_of_several_layers() {
    let blue = alloc::vec![0xFF00_00FF];
    let own = alloc::vec![0xFF00_8000];
    // the same colour on both: it shows; different ones, or one without a colour: the own ones
    assert_eq!(boxed(&[(BLUE, 0.0), (BLUE, 0.0)], "0;1", &[]).lines, blue);
    assert_eq!(boxed(&[(BLUE, 0.0), ("#ff0000", 0.0)], "0;1", &[]).lines, own);
    assert_eq!(boxed(&[("", 0.0), (BLUE, 0.0)], "0;1", &[]).lines, own);
    assert_eq!(boxed(&[(BLUE, 0.0), ("", 0.0)], "0;1", &[]).lines, own);
}
