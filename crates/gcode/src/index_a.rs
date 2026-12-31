//! An indexed A axis (#5091): the moves of a section cut at an A index, stated in the part frame.
//! Provenance: RS-274 / ISO 841 (A turns about X, right-handed for the tool relative to the part)
//! and the pose convention of `camcraft_cl::cl::pose` (`axis = Rx(A) z`); the rotation about an
//! axis is the textbook one.

use camcraft_cl::cl::{angles_to_axis, Move};
use camcraft_geometry::geometry::Point3;

/// The largest A index that a program may state (degrees): a typo, never a real index.
pub(crate) const MAX_INDEX_A: f64 = 1.0e6;

/// The point `p` turned by `Rx(turn)` (degrees).
pub(crate) fn turned(p: Point3, turn: f64) -> Point3 {
    let (s, c) = turn.to_radians().sin_cos();
    Point3::new(p.x, p.y * c - p.z * s, p.y * s + p.z * c)
}

/// Turn the machine-frame `moves` of a section cut at A `turn` (degrees, the sense already
/// applied) into the part frame: each point turned by `Rx(turn)`, and the tool direction
/// `Rx(turn) z` as each move's `axis`. Only lines reach here: an arc or a cycle at an index
/// other than 0 is refused by line before it is cut.
pub(crate) fn to_part_frame(moves: &mut [Move], turn: f64) {
    let axis = angles_to_axis([turn, 0.0, 0.0]);
    for m in moves {
        m.from = turned(m.from, turn);
        m.to = turned(m.to, turn);
        m.axis = axis;
    }
}
