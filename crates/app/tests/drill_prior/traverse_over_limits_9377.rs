//! #9377: the least height of a block of another folder over the first one that holds a start on its exact top.
//! Provenance: our own synthetic fixtures, specced from the reviews of the PR of the issue.
//!
//! Gate map (#9377): covers app::operation (first_traverse_live, on_standing_top).

use super::*;

/// The tool looks along Y-, and the first block has its top at 20 there. The second block is behind X-60 and `higher`. No axis turns.
/// The posted number is rounded by up to 0.002 mm. A block that is higher by less is on the level of the setup's own stock, where the
/// height is a choice of the user (#9330).
#[test]
fn a_start_on_the_top_of_a_block_is_held_from_the_rounding_of_the_post_on() {
    for (higher, over, hit) in [
        (0.001, 0.0, false),
        (0.0019, 0.0, false),
        (0.0021, 0.0, true),
        (0.003, 0.0, true),
        (0.003, 0.01, false),
        // Under its top a block is held at each height.
        (0.001, -0.001, true),
    ] {
        let what = format!("{higher} mm higher, the start {over} over it");
        let kind = PatternKind::Linear { dir: [-110.0, -higher, 0.0], count: 2, spacing: 110.0_f64.hypot(higher) };
        let mut d = slot_on(Doc::new(30.0, None), &kind);
        let lean = Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0; 3] };
        let mut disc = disc_at(75.0, lean.frame().expect("frame").to_local(Point3::new(0.0, 0.0, 15.0)).y);
        if let OpParams::Circular { tilt, clearance_z, retract_z, top_z, bottom_z, .. } = &mut disc {
            (*tilt, *clearance_z, *retract_z) = (Some(lean), Height::fixed(20.0 + higher + over), Some(Height::fixed(20.0)));
            (*top_z, *bottom_z) = (Height::fixed(19.0), Height::fixed(17.0));
        }
        d.add("Disc", "Short", SrcRef::Stock, disc);
        let read = live(&d, "Disc");
        assert_eq!(read.is_some(), hit, "{what}: {read:?}");
        assert!(read.is_none_or(|top| (top - 20.0 - higher).abs() < 1e-6), "{what}: {read:?}");
        // The usual machine has no axis that tilts, so the post says something for each row.
        let why = verdict(&d, "Disc").1.expect_err(&what);
        assert_eq!(why.contains("unknown position at the clearance height"), hit, "{what}: {why}");
    }
}
