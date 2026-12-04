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
