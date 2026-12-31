//! Tests of `closed_count` (#9477). Provenance: our own rows. The tests of the
//! ways and of whole meshes are with their caller, `pick::winding::sheet` in app.

use super::Held;

/// The counts behind a wall, against each way to give its facets to a start or
/// an end of a body.
#[test]
fn the_counts_behind_a_wall_are_all_the_counts() {
    use std::collections::BTreeSet;
    for facets in [vec![1], vec![1, 1], vec![2, 1], vec![1, 3], vec![3, 1, 1], vec![2, 2, 3], vec![1, 2, 1, 4], vec![5, 1, 2, 2]] {
        let mut all = BTreeSet::from([0_usize]);
        let mut held = Held::NONE;
        for wall in facets {
            all = all.iter().flat_map(|k| (0..=wall.min(*k)).map(move |ends| k - ends + (wall - ends))).collect();
            held = held.past(wall);
            assert_eq!((held.lo..=held.hi).step_by(2).collect::<BTreeSet<_>>(), all);
        }
    }
}
