//! Unit tests for `side_chains` (the file-law split: AGENTS.md
//! **400-line files** - the module's `mod tests` lives here, included
//! by `#[path]`, as `air_stock_tests.rs` does).

use super::*;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn labels(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("pick {i}")).collect()
}

#[test]
fn untouched_picks_keep_their_own_chains_in_order() {
    // The identity the digest pins rest on: picks that connect to
    // nothing resolve to the same chains, in the same order, the
    // one-chain-per-pick walk always gave.
    let pts = vec![
        vec![p(0.0, 0.0, 0.0), p(10.0, 0.0, 0.0)],
        vec![p(0.0, 5.0, 0.0), p(10.0, 5.0, 0.0)],
    ];
    let (chains, groups) = join_sides(&pts, &labels(2)).expect("joins");
    assert_eq!(chains.len(), 2);
    assert_eq!(chains[0], pts[0], "the first pick is untouched");
    assert_eq!(chains[1], pts[1]);
    assert_eq!(groups, vec![vec![0], vec![1]]);
}

#[test]
fn touching_picks_join_into_one_side() {
    // The maintainer's end loop: a straight and an arc (here two
    // runs) sharing their corner join into ONE side chain, the
    // shared vertex carried once.
    let pts = vec![
        vec![p(0.0, 0.0, 0.0), p(4.0, 0.0, 0.0)],
        vec![p(4.0, 0.0, 0.0), p(7.0, 3.0, 0.0)],
    ];
    let (chains, groups) = join_sides(&pts, &labels(2)).expect("joins");
    assert_eq!(chains.len(), 1);
    assert_eq!(chains[0], vec![p(0.0, 0.0, 0.0), p(4.0, 0.0, 0.0), p(7.0, 3.0, 0.0)]);
    assert_eq!(groups, vec![vec![0, 1]]);
}

#[test]
fn a_pick_wound_against_the_side_walks_backwards_in() {
    // The feature layer's winding is the mesh's read, never the
    // user's pick: a pick that meets the growing side at its own
    // tail but is wound the other way is reversed into the join.
    let pts = vec![
        vec![p(0.0, 0.0, 0.0), p(4.0, 0.0, 0.0)],
        vec![p(7.0, 3.0, 0.0), p(4.0, 0.0, 0.0)],
    ];
    let (chains, _) = join_sides(&pts, &labels(2)).expect("joins");
    assert_eq!(chains[0], vec![p(0.0, 0.0, 0.0), p(4.0, 0.0, 0.0), p(7.0, 3.0, 0.0)]);
}

#[test]
fn a_pick_that_meets_the_head_prepends() {
    let pts = vec![
        vec![p(4.0, 0.0, 0.0), p(8.0, 0.0, 0.0)],
        vec![p(0.0, 0.0, 0.0), p(4.0, 0.0, 0.0)],
    ];
    let (chains, groups) = join_sides(&pts, &labels(2)).expect("joins");
    assert_eq!(chains[0], vec![p(0.0, 0.0, 0.0), p(4.0, 0.0, 0.0), p(8.0, 0.0, 0.0)]);
    assert_eq!(groups, vec![vec![0, 1]]);
}

#[test]
fn a_looping_group_closes_with_its_own_head() {
    // The maintainer's end loop joined whole: the last pick's tail
    // runs back onto the first pick's head, so the side is the
    // closed ring and its ends are one point - the whole turn is
    // walked by the join itself, nothing left to add.
    let pts = vec![
        vec![p(0.0, 0.0, 0.0), p(4.0, 0.0, 0.0)],
        vec![p(4.0, 0.0, 0.0), p(4.0, 4.0, 0.0)],
        vec![p(4.0, 4.0, 0.0), p(0.0, 4.0, 0.0)],
        vec![p(0.0, 4.0, 0.0), p(0.0, 0.0, 0.0)],
    ];
    let (chains, groups) = join_sides(&pts, &labels(4)).expect("joins");
    assert_eq!(chains.len(), 1);
    let c = &chains[0];
    assert_eq!(c.first().map(pkey), c.last().map(pkey), "the loop is closed: {c:?}");
    assert_eq!(c.first(), c.last(), "the wrap ran back onto the start point: {c:?}");
    assert_eq!(c.len(), 5, "each pick carries one new point past the shared corner: {c:?}");
    assert_eq!(groups, vec![vec![0, 1, 2, 3]]);
}

#[test]
fn a_loop_closed_over_a_dust_gap_takes_the_head_back() {
    // The two reads of the shared corner differ by vertex dust
    // (same quantized key, different bytes): the side closes with
    // the head itself, so the unwrap walks the closing span exact.
    let pts = vec![
        vec![p(0.0, 0.0, 0.0), p(4.0, 0.0, 0.0)],
        vec![p(4.0, 0.0, 0.0), p(4.0, 4.0, 0.0)],
        vec![p(4.0, 4.0, 0.0), p(0.0, 4.0, 0.0)],
        vec![p(0.0, 4.0, 0.0), p(1e-9, 0.0, 0.0)], // tail reads the head corner over vertex dust
    ];
    let (chains, _) = join_sides(&pts, &labels(4)).expect("joins");
    let c = &chains[0];
    assert_eq!(c.first().map(pkey), c.last().map(pkey), "the loop is closed: {c:?}");
    assert_eq!(c.last(), Some(&p(0.0, 0.0, 0.0)), "the dust gap closed with the head: {c:?}");
}

#[test]
fn a_branch_refuses_by_name() {
    // Three picks at one corner: which of the two joins the side
    // is a guess, so the join refuses and names the two picks.
    let pts = vec![
        vec![p(0.0, 0.0, 0.0), p(4.0, 0.0, 0.0)],
        vec![p(4.0, 0.0, 0.0), p(8.0, 0.0, 0.0)],
        vec![p(8.0, 0.0, 0.0), p(8.0, 4.0, 0.0)],
        vec![p(8.0, 0.0, 0.0), p(12.0, 0.0, 0.0)],
    ];
    let e = join_sides(&pts, &labels(4)).expect_err("branches");
    let msg = format!("{e}");
    assert!(msg.contains("branch"), "{msg}");
    assert!(msg.contains("pick 2") && msg.contains("pick 3"), "{msg}");
}

#[test]
fn two_disconnected_groups_stay_two_sides() {
    // The maintainer's two ends: each end's segments join into one
    // side, the two sides stay apart, and the grouping order (the
    // pick order) names them.
    let pts = vec![
        vec![p(0.0, 0.0, 0.0), p(4.0, 0.0, 0.0)],
        vec![p(4.0, 0.0, 0.0), p(8.0, 0.0, 0.0)],
        vec![p(0.0, 5.0, 0.0), p(4.0, 5.0, 0.0)],
        vec![p(4.0, 5.0, 0.0), p(8.0, 5.0, 0.0)],
    ];
    let (chains, groups) = join_sides(&pts, &labels(4)).expect("joins");
    assert_eq!(chains.len(), 2, "two ends, two sides");
    assert_eq!(groups, vec![vec![0, 1], vec![2, 3]]);
}
