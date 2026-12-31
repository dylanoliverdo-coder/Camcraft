//! #9716: a cutter with a round corner clears a column only from the height of its corner there, not from its tip. In a slot cut in
//! levels one flute length apart, the ring of stock under the corner of the upper level stands over the flutes of the lower one,
//! and a neck out at that ring meets it. A square end leaves no ring, and levels closer than the flutes by the rise of the corner
//! at the neck take it.
//!
//! Provenance: our own fixtures, from the job of the pre-check of PR #9744 and the shop rule that the axial depth of cut stays
//! within the flute length; no vendor material.
//!
//! Gate map: covers camcraft_sim::verify (kerf_reach, kerf_left, wide_reach).

use super::kerf_reach::{TOP, judge_cutter, shank_hits};
use super::kerf_short_moves::{run, slot};
use camcraft_sim::verify::{Cutter, Mode, ToolGeom};

/// Whether a D8 mill on 8 mm of flute, with a corner and a neck of these radii, is named in a slot of two levels `step` apart.
fn named(corner_r: f64, neck: f64, step: f64, short: bool) -> bool {
    let tool = ToolGeom { radius: 4.0, nose_radius: 0.0, flute_len: 8.0, shank_radius: neck, shank_len: 40.0, holder_radius: 10.0, holder_len: 25.0 };
    let cutter = Cutter { corner_r, ..Cutter::flat(&tool) };
    let moves = run(&slot(&[TOP - step, TOP - 2.0 * step]), short);
    !shank_hits(&judge_cutter(&moves, &tool, Some(cutter), Mode::Area, false, None)).is_empty()
}

#[test]
fn the_ring_under_a_round_corner_stands_over_the_flutes_of_the_next_level() {
    // Corner radius, neck radius, step, named.
    let rows = [
        (0.0, 3.6, 8.0, false),
        (0.0, 4.0, 8.0, false),
        (2.0, 3.6, 8.0, true),
        (2.0, 4.0, 8.0, true),
        (3.5, 3.0, 8.0, true),
        (4.0, 3.0, 8.0, true),
        // The corner of 2 rises 0.8 at 3.6 from the axis.
        (2.0, 3.6, 7.3, true),
        (2.0, 3.6, 7.1, false),
        // The neck stands inside the flat of the corner.
        (2.0, 1.9, 8.0, false),
    ];
    for (corner, neck, step, want) in rows {
        for short in [false, true] {
            assert_eq!(named(corner, neck, step, short), want, "corner {corner}, neck radius {neck}, step {step}, short moves: {short}");
        }
    }
}

/// A shank wider than the cutter by no more than the tolerance is read by law (c5) with the same question.
#[test]
fn a_shank_a_hair_wider_than_the_cutter_meets_the_ring_too() {
    assert!(named(2.0, 4.01, 8.0, false));
    assert!(!named(0.0, 4.01, 8.0, false));
}
