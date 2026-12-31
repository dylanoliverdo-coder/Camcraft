//! #8185: the tool shape of the V2 2D Contour comes from the caller. A bull
//! nose cuts the vertical wall with its side as the flat end mill of its
//! diameter does, so it gets the same lap; its corner radius reaches the
//! kernel, whose entry stage reads the flat bottom of the real tool; a
//! corner radius that no tool has is refused by name. Provenance: our own
//! design record `docs/decisions/8185-v2-contour-overrides-tools.md`.

use super::super::*;
use super::{inside, params, roughing, walls};
use camcraft_pathkernel::entry::HELIX_CORE;
use camcraft_pathkernel::frame::BAD_TOOL;

fn with_corner(cp: &ContourParams, corner: f64) -> Result<Toolpath, GenError> {
    let (w, rough) = (walls(), [roughing(0.2, -5.0)]);
    contour_v2(cp, ContourJob { corner, ..inside(&w, &rough) })
}

#[test]
fn a_bull_nose_gets_the_lap_of_the_flat_end_mill_of_its_diameter() {
    let cp = params();
    let flat = with_corner(&cp, 0.0).expect("flat");
    for corner in [0.5, 1.0, 2.0] {
        let bull = with_corner(&cp, corner).unwrap_or_else(|e| panic!("corner {corner}: {e}"));
        assert_eq!(bull.moves, flat.moves, "corner {corner}: the side of the tool cuts the wall");
    }
}

#[test]
fn the_helix_entry_reads_the_flat_bottom_of_the_real_tool() {
    // A helix of R 2.5: within the flat bottom of a flat end mill (R 3) and of
    // a bull nose with a corner of 0.5, above that of a corner of 1 (R 2).
    let cp = ContourParams { entry: Entry3D::Helix, helix_radius: 2.5, ..params() };
    for corner in [0.0, 0.5] {
        with_corner(&cp, corner).unwrap_or_else(|e| panic!("corner {corner}: the helix fits: {e}"));
    }
    let Err(e) = with_corner(&cp, 1.0) else { panic!("a helix wider than the flat bottom of the bull nose") };
    let text = e.to_string();
    assert!(text.contains(HELIX_CORE) && text.contains("DEBUGGING V2 PATHS"), "{text}");
}

#[test]
fn a_corner_radius_that_no_tool_has_is_refused_by_name() {
    for corner in [-0.1, 3.1, f64::NAN] {
        let Err(e) = with_corner(&params(), corner) else { panic!("corner {corner}: planned") };
        assert!(e.to_string().contains(BAD_TOOL), "corner {corner}: {e}");
    }
}
