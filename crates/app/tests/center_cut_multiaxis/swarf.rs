//! The centre-cutting law on Swarf's first raster entry, split from
//! `center_cut_multiaxis.rs` (#6264) along its Swarf seam: the forced
//! sloped-entry retry ramps the first entry in instead of plunging it.
//!
//! Gate map (M11.3): covers motion::multiaxis (swarf, the entry ramp),
//! motion::plunge_law (Solid, first_solid_plunge).
//! Provenance: our own fixture (the rotary suite's turned bar, laid on
//! its side); no vendor material consulted.

use super::*;

/// #15: Swarf's first raster entry under the forced sloped-entry retry.
/// The raster's first drop onto its first line plunges into the bar
/// (read with the stock topping out at the Top of Part Z); under the
/// retry it becomes an air drop to that top behind the line's start
/// and a ramp down the line's tangent - proved clear of the part - so
/// that entry no longer plunges, and the note says which way it went.
#[test]
fn swarf_first_entry_ramps_under_the_forced_retry() {
    use camcraft_app::finishing3d::{Finish3DParams, FinishPattern};
    use camcraft_app::multiaxis::{swarf5d, AxisControl, Shank};
    let axis = AxisControl { lead_deg: 0.0, lag_deg: 0.0, max_tilt_deg: Some(60.0) };
    let stack = Shank { flute_len: 12.0, shank_r: R, shank_len: 20.0, holder_r: 10.0, holder_len: 25.0 };
    let base = Finish3DParams {
        gap_link: camcraft_motion::finishing3d::GapLink::Jump,
        pattern: FinishPattern::Parallel,
        stepover: Some(2.0),
        tool_diameter: 2.0 * R,
        tolerance: 0.1,
        chord_tolerance: None,
        clearance_z: 20.0,
        retract_z: None,
        top_z: 6.0,
        bottom_z: 1.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    };
    let sloped = Finish3DParams { ramp: true, entry_ramp: true, ..base };
    let s = |p: Point3| Point3::new(p.z, p.x, p.y);
    let laid: Vec<Triangle> = turned_bar().facets.iter().map(|t| Triangle::new(s(t.a), s(t.b), s(t.c))).collect();
    let plain = swarf5d(&laid, &base, &axis, &stack).expect("swarf");
    let slope = swarf5d(&laid, &sloped, &axis, &stack).expect("swarf sloped");
    let bar = Solid { top: 6.0, footprint: None };
    let first = first_solid_plunge(&plain, R, &bar);
    assert!(first.is_some(), "the plain raster's first entry drops into the bar");
    assert!(
        slope.notes.iter().any(|n| n.starts_with("swarf: the first raster entry ramps in")),
        "the lead-in is stated: {:?}",
        slope.notes
    );
    assert_ne!(first_solid_plunge(&slope, R, &bar), first, "the first entry no longer plunges where it did");
}
