//! #9421: how deep a posed cutter is in the metal of a bar.
//! Provenance: our own synthetic tools.

use super::*;
use crate::verify::ToolGeom;

/// Whether a tool of radius 3 that leans by 40 degrees meets the point `side` beside its axis and `up` along it. The allowance is 0.01.
fn meets(corner_r: f64, (side, up): (f64, f64)) -> bool {
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 30.0, holder_radius: 3.0, holder_len: 30.0 };
    let (s, c) = 40.0_f64.to_radians().sin_cos();
    let ways = vec![(Frame::new(Point3::ZERO, Some([0.0, s, c])), [0.0; 3])];
    let mut swept = Swept { atoms: Cutter { corner_r, ..Cutter::flat(&tool) }.atoms(), ways, allow: 0.01, pts: Vec::new() };
    swept.meets(Point2::new(side, up * s), (up * c, up * c), 0.0)
}

/// 0.006 mm in the skin of a ball is 0.012 to the side at 30 degrees from its pole, and 0.035 at 10.
#[test]
fn the_true_depth_in_a_ball_is_read() {
    for deg in [3.0_f64, 10.0, 30.0, 45.0, 60.0, 85.0] {
        let (s, c) = deg.to_radians().sin_cos();
        let at = |deep: f64| ((3.0 - deep) * s, 3.0 - (3.0 - deep) * c);
        assert!(!meets(3.0, at(0.006)), "{deg} degrees: under the allowance");
        assert!(meets(3.0, at(0.0112)), "{deg} degrees: over the allowance");
    }
}

/// The joint between two parts of the tool is no skin, and the side and the end of a flat tool are read as before.
#[test]
fn the_joints_of_the_tool_are_no_skin() {
    for up in [2.995, 3.0, 3.005, 9.995, 10.0, 10.005, 39.0] {
        assert!(meets(3.0, (2.98, up)) && meets(0.0, (2.98, up)), "{up} up the tool");
        assert!(!meets(3.0, (2.995, up)) && !meets(0.0, (2.995, up)), "{up} up the tool, in the allowance");
    }
    assert!(meets(0.0, (1.0, 0.012)) && !meets(0.0, (1.0, 0.008)), "the end of a flat tool");
}
