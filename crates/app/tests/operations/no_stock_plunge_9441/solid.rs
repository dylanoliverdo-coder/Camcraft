//! #9441, the no-stock pins on the solid block: there the planner substitutes
//! the axial entry descent, no raw feed reaches the (d4) law and the job posts
//! clean, and the declared-stock twin where the stock path is #7469's.
//! Provenance: our own fixtures over plain shop practice (the issue's own job).
//! Gate map: covers app::operation (generate's upright thin-stock wiring).

use super::*;

#[test]
fn a_feed_plunge_into_part_metal_above_top_of_part_is_not_made() {
    let (world, _h) = world();
    // Top of Part 1 mm under the part top: the entry feed would fall
    // from 2 mm above Top of Part straight through the 1 mm of part
    // metal. The issue's requirement (1): that feed is refused by name
    // OR not made. On this tree the planner does not make it, so the
    // pin holds the feed out of the metal band and the job posts.
    let (path, w) = generate(&world, NC, pocket(14.0, 16.0, None))
        .unwrap_or_else(|e| panic!("the no-stock job must generate; the refusal is a warning, not an error: {e}"));
    assert!(!path.moves.is_empty(), "the job cuts: {w:?}");
    let straight = straight_feeds_through_band(&path, 14.0, 15.0);
    assert!(
        straight.is_empty(),
        "a straight feed of the tool that is not centre-cutting goes through the part metal above Top of Part (#9441): the feed must be refused by name or not made, found {:?}",
        straight.iter().map(|m| (m.from, m.to)).collect::<Vec<_>>()
    );
    assert!(
        centre_cut_plunges(&w).is_empty(),
        "no straight feed is made, so the (d4) law convicts nothing and the job posts: {w:?}"
    );
}

#[test]
fn a_declared_stock_twin_continues_to_post() {
    let (world, _h) = world_twin();
    // The issue's twin: the same job over the declared stock (30 x 22 x
    // 15, the same outline as the holed part). The pocket region is the
    // 7 x 8 hole column, which the 6 mm tool fits: no straight feed goes
    // through metal, and the job posts (the issue's measurement). The
    // stock path is #7469's law, which #9441 leaves as it was.
    let (path, w) = generate(&world, NC, pocket(14.0, 16.0, None))
        .unwrap_or_else(|e| panic!("the declared-stock twin must post: {e}"));
    assert!(!path.moves.is_empty(), "the twin cuts: {w:?}");
    assert!(centre_cut_plunges(&w).is_empty(), "with declared stock no straight feed goes through metal: {w:?}");
}

#[test]
fn a_centre_cutting_tool_with_no_stock_is_not_refused() {
    let (world, _h) = world();
    let (path, w) = generate(&world, CC, pocket(14.0, 16.0, None))
        .unwrap_or_else(|e| panic!("the centre-cutting tool must generate: {e}"));
    assert!(!path.moves.is_empty(), "the job cuts: {w:?}");
    assert!(centre_cut_plunges(&w).is_empty(), "a centre-cutting tool has an edge at its centre and may plunge into the part metal: {w:?}");
}

#[test]
fn top_of_part_at_the_true_top_leaves_the_plunge_clean() {
    let (world, _h) = world();
    // No metal stands above Top of Part: the plunge touches the surface.
    let (path, w) = generate(&world, NC, pocket(15.0, 17.0, None))
        .unwrap_or_else(|e| panic!("the job must generate: {e}"));
    assert!(!path.moves.is_empty(), "the job cuts: {w:?}");
    assert!(centre_cut_plunges(&w).is_empty(), "no metal above Top of Part: the plunge is clean: {w:?}");
}

#[test]
fn a_tilted_plane_with_no_stock_does_not_feed_straight_into_the_part_metal() {
    // The issue's B90 tilted plane: local Z is world X, the block's
    // local top is its max world X (15), Top of Part 1 mm under it. The
    // entry feed would fall along the tool axis through the 1 mm of part
    // metal. On this tree the planner does not make that feed and the
    // job posts clean; the (d4) reading covers the tilted plane where a
    // raw feed does reach it.
    let (world, _h) = world();
    let (path, w) = generate(&world, NC, pocket(14.0, 16.0, Some(tilt90())))
        .unwrap_or_else(|e| panic!("the tilted no-stock job must generate: {e}"));
    assert!(!path.moves.is_empty(), "the tilted job cuts: {w:?}");
    assert!(
        centre_cut_plunges(&w).is_empty(),
        "on this tree the tilted planner does not make the straight feed, so the (d4) law convicts nothing and the job posts: {w:?}"
    );
}
