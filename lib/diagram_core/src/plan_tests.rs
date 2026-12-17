// plan_tests -- (JD31) the axis pieces of walls and where openings sit (plan.rs); the masters
// themselves are checked with the stencils in diagramiotest (stencils/plans)

use super::*;

#[test]
fn a_point_projects_onto_an_axis_piece() {
    let ax = Axis { a: [1.0, 1.0], b: [5.0, 1.0], section: 2, row_a: 1, row_b: 2 };
    let (along, off) = ax.project([3.0, 1.5]);
    assert!((along - 2.0).abs() < 1e-12 && (off - 0.5).abs() < 1e-12);
    assert_eq!(ax.at(1.5), [2.5, 1.0]);
}

#[test]
fn point_formulas_keep_the_distance_from_the_start() {
    let ax = Axis { a: [0.0, 0.0], b: [4.0, 0.0], section: 2, row_a: 1, row_b: 2 };
    let (x, y) = point_formulas(&ax, 1.25);
    assert!(x.starts_with("Geometry2.X1+1.25 in*(Geometry2.X2-Geometry2.X1)/MAX(SQRT("), "{x}");
    assert!(y.starts_with("Geometry2.Y1+1.25 in*(Geometry2.Y2-Geometry2.Y1)/"), "{y}");
}

// (JD51) In Wände konvertieren: a rectangle gives four edges, a shared edge comes once, short and
// curved edges are left out; a wall laid on an edge has its ends there
#[test]
fn outlines_become_wall_edges() {
    use crate::document::DocKind;
    use crate::ops::{self, Basic};
    let mut doc = Document::new(DocKind::Drawing);
    let mut eng = Engine::new();
    let mut tx = doc.transaction("t");
    let page = tx.add_page("P", "P", false, None).unwrap();
    let owner = Owner::Page(page);
    let r1 = ops::new_shape(&mut tx, &mut eng, owner, Basic::Rectangle, [0.0, 0.0], [4.0, 2.0]).unwrap();
    let r2 = ops::new_shape(&mut tx, &mut eng, owner, Basic::Rectangle, [4.0, 0.0], [6.0, 2.0]).unwrap();
    let el = ops::new_shape(&mut tx, &mut eng, owner, Basic::Ellipse, [0.0, 5.0], [2.0, 6.0]).unwrap();
    let line = glue::new_line(&mut tx, &mut eng, owner, ([0.0, 8.0], Target::None), ([3.0, 8.0], Target::None)).unwrap();
    tx.commit().unwrap();
    let e1 = wall_edges(&doc, &[r1], 0.01, 1e-6);
    assert_eq!(e1.len(), 4, "{e1:?}");
    let both = wall_edges(&doc, &[r1, r2], 0.01, 1e-6);
    assert_eq!(both.len(), 7, "the edge at x = 4 once: {both:?}");
    assert!(wall_edges(&doc, &[el], 0.01, 1e-6).is_empty());
    let l = wall_edges(&doc, &[line], 0.01, 1e-6);
    assert_eq!(l.len(), 1);
    let len = |e: &[[f64; 2]; 2]| sqrt((e[1][0] - e[0][0]).powi(2) + (e[1][1] - e[0][1]).powi(2));
    assert!((len(&l[0]) - 3.0).abs() < 1e-9);
    assert!(wall_edges(&doc, &[line], 3.5, 1e-6).is_empty(), "shorter than min");
    // a wall laid on an edge: a 1-D line moved there
    let mut tx = doc.transaction("w");
    lay_wall(&mut tx, &mut eng, line, [1.0, 1.0], [1.0, 4.0]).unwrap();
    tx.commit().unwrap();
    let (a, b) = glue::ends(&doc, line).unwrap();
    assert!((a[0] - 1.0).abs() < 1e-9 && (a[1] - 1.0).abs() < 1e-9 && (b[0] - 1.0).abs() < 1e-9 && (b[1] - 4.0).abs() < 1e-9, "{a:?} {b:?}");
    let mut tx = doc.transaction("x");
    assert!(lay_wall(&mut tx, &mut eng, r1, [0.0, 0.0], [1.0, 0.0]).is_err(), "a 2-D shape is no wall");
}
