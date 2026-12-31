//! Raised faces and pointed tools keep their own pre-drilled entry credit.
//! Provenance: our own fixture; no vendor material consulted.

use super::{DrillAhead, MoveKind, drilled};
use crate::cl::Move;
use crate::geometry::Point3;

#[test]
fn concentric_equal_diameter_credits_keep_their_own_shape_and_depth() {
    let hole = |tip, cone| DrillAhead {
        radius: 3.0,
        cone,
        moves: vec![Move::new(MoveKind::Plunge, Point3::new(0.0, 0.0, 20.0), Point3::new(0.0, 0.0, tip), Some(100.0))],
    };
    let shapes = [(16.0, None), (14.0, Some(0.6))];
    for [(first_tip, first_cone), (second_tip, second_cone)] in [shapes, [shapes[1], shapes[0]]] {
        let holes = drilled(&[hole(first_tip, first_cone), hole(second_tip, second_cone)]);
        assert_eq!(holes.len(), 2);
        assert!(holes.iter().any(|h| h.tip == 16.0 && h.cot == 0.0));
        assert!(holes.iter().any(|h| h.tip == 14.0 && h.cot == 0.6));
    }
}
