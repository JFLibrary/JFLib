// pert tests -- (JD40) the forward and backward pass (cargo test -p jflib-diagram-core --lib pert)
//
// The nodes and their formulas need the masters of stencils/pert: diagramiotest checks them.

use super::*;

#[test]
fn forward_and_backward_pass() {
    // A(3) -> B(2) -> D(4); A -> C(5) -> D; the critical path A, C, D
    let d = [3.0, 2.0, 5.0, 4.0];
    let t = schedule(&d, &[(0, 1), (0, 2), (1, 3), (2, 3)]).unwrap();
    assert_eq!((t[0].es, t[0].ef, t[0].tf), (0.0, 3.0, 0.0));
    assert_eq!((t[1].es, t[1].ef, t[1].ls, t[1].lf, t[1].tf, t[1].ff), (3.0, 5.0, 6.0, 8.0, 3.0, 3.0));
    assert_eq!((t[2].es, t[2].ef, t[2].tf), (3.0, 8.0, 0.0));
    assert_eq!((t[3].es, t[3].ef, t[3].lf, t[3].tf, t[3].ff), (8.0, 12.0, 12.0, 0.0, 0.0));
    // two ends: the project ends with the later one, the other has float
    let t = schedule(&[2.0, 3.0, 1.0], &[(0, 1), (0, 2)]).unwrap();
    assert_eq!(t[2].lf, 5.0);
    assert_eq!(t[2].tf, 2.0);
    assert_eq!(t[2].ff, 2.0);
    // a circle
    assert!(schedule(&[1.0, 1.0], &[(0, 1), (1, 0)]).is_none());
    // nothing linked
    let t = schedule(&[4.0, 6.0], &[]).unwrap();
    assert_eq!((t[0].tf, t[1].tf), (2.0, 0.0));
}
