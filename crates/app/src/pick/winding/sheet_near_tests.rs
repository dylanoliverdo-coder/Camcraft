//! Tests of `sheet`: walls that are close together, but not at one place (#9477).
//! Provenance: our own synthetic meshes.

use super::{TOL, block, in_each_pose};
use crate::geometry::Triangle;

fn free(facets: &[Triangle]) -> bool {
    super::super::free_on_both_sides(facets.to_vec(), TOL).is_some()
}

/// A plate that is thicker than the tolerance, with the wall of a block between
/// its two walls: they are not at one place.
#[test]
fn a_thin_plate_about_a_wall_is_closed() {
    let blocks = [block([0.0, 0.0, -10.0], [20.0, 20.0, 0.0]), block([20.0, 0.0, -10.0], [30.0, 20.0, 0.0])].concat();
    for (below, above) in [(0.000_55, 0.000_55), (0.000_75, 0.000_75), (0.000_95, 0.000_95), (0.000_3, 0.000_9), (0.000_9, 0.000_3)] {
        let plate = block([-5.0, -5.0, -below], [35.0, 25.0, above]);
        let facets = [blocks.clone(), plate].concat();
        assert!(!free(&facets), "{below} below, {above} above");
        in_each_pose(&format!("{below} below, {above} above"), &facets, false);
    }
}

/// Thick blocks with gaps over the wall that are about as small as the tolerance.
/// The place beside the wall is not between the facets at the start.
#[test]
fn thick_blocks_with_gaps_of_the_tolerance_are_closed() {
    for (low, high) in [(0.000_99, 0.001_05), (0.000_6, 0.001_05), (0.000_8, 0.001_5), (0.000_99, 0.001_9), (0.000_5, 0.001_01)] {
        let facets = [
            block([0.0, 0.0, -10.0], [20.0, 20.0, 0.0]),
            block([1.0, 1.0, low], [19.0, 19.0, 10.0]),
            block([1.0, 1.0, low], [18.0, 18.0, 12.0]),
            block([-5.0, -5.0, high], [25.0, 25.0, 15.0]),
        ]
        .concat();
        assert!(!free(&facets), "gaps {low} and {high}");
        in_each_pose(&format!("gaps {low} and {high}"), &facets, false);
    }
}

/// The place beside the wall is behind the last facet of the start, not at half of
/// the way to the next facet. Here that half is in the gap of 0.00099 mm: no body is
/// there, but the four walls at the end of the gap are walls of the start.
#[test]
fn the_place_beside_a_wall_is_behind_all_facets_at_the_start() {
    let on = |low: f64, wide: f64, top: f64| block([-wide, -wide, low], [20.0 + wide, 20.0 + wide, top]);
    let facets = [
        block([0.0, 0.0, -10.0], [20.0, 20.0, 0.0]),
        on(0.000_99, 1.0, 10.0),
        on(0.000_99, 2.0, 11.0),
        on(0.000_99, 3.0, 12.0),
        on(0.000_99, 4.0, 13.0),
        on(0.001_6, 5.0, 14.0),
    ]
    .concat();
    assert!(!free(&facets));
    in_each_pose("four walls 0.00099 mm over the wall", &facets, false);
}
