//! #10026: a tool that points down and stands in the uncut stock is left to the laws
//! of the path. No law of the path reads the spindle nose, so the nose is read here.
//! Provenance: our own numbers.

use super::*;
use crate::tools::ToolGeom;

/// At B60 the 70 mm tool stands in the block: its tip is `deep` mm along the tool
/// under the +X side at Z 0, and the block is over it.
fn read(deep: f64, nose: Option<(f64, f64)>) -> Option<bool> {
    let block = crate::geometry::cube(Point3::new(-60.0, -60.0, -60.0), Point3::new(60.0, 60.0, 60.0)).facets.to_vec();
    let geom = ToolGeom { radius: 5.0, nose_radius: 0.0, flute_len: 25.0, shank_radius: 5.0, shank_len: 15.0, holder_radius: 15.0, holder_len: 30.0 };
    let (s, c) = 60f64.to_radians().sin_cos();
    let tip = Point3::new(60.0 - deep * s, 0.0, -deep * c);
    in_stock(&WayOut { tip, axis: [s, 0.0, c], up: UP, nose }, &block, &Cutter::flat(&geom), GOUGE_TOL)
}

#[test]
fn a_nose_in_the_uncut_stock_is_read_where_the_tool_is_not() {
    let nose = Some((45.0, 110.0));
    assert_eq!(read(60.0, None), Some(false), "the laws of the path judge the tool");
    assert_eq!(read(60.0, nose), Some(true), "the nose is 10 mm out along the tool, and its rim is in the block");
    // The tool is 5 mm deep: the nose is 65 mm out, and its rim is clear of the side.
    assert_eq!(read(5.0, nose), Some(false));
}
