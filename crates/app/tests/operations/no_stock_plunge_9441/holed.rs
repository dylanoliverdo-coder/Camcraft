//! #9441, the refusal pins on the issue's own holed block: there the planner
//! DOES make the straight feed at the point the issue names, and the (d4)
//! reading refuses it by name - upright, on the B90 plane, and in the move of
//! the returned path.
//! Provenance: our own fixtures over plain shop practice (the issue's own job).
//! Gate map: covers app::operation (generate's upright and tilted thin-stock wiring).

use super::*;

#[test]
fn the_issue_s_holed_block_refuses_the_plunge_upright_and_on_the_plane() {
    // m3-jay's section 1, PR #9475: on the issue's own holed block the
    // planner DOES make the straight feed at (10.200, -6.200), and the
    // (d4) reading refuses it by name - upright and on the B90 plane,
    // 2D Pocket and 2D Offset. These pins go red with the readings off.
    for tilted in [false, true] {
        let (world, _h) = if tilted { world_holed_tilted() } else { world_holed() };
        let tilt = tilted.then(tilt90);
        for p in [pocket(14.0, 16.0, tilt), offset(14.0, tilt)] {
            let (path, w) = generate(&world, NC, p)
                .unwrap_or_else(|e| panic!("the no-stock job must generate; the refusal is a warning, not an error: {e}"));
            assert!(
                !centre_cut_plunges(&w).is_empty(),
                "the holed block's straight feed into part metal above Top of Part must be refused by name (#9441): {w:?}"
            );
            if !tilted {
                let straight = straight_feeds_through_band(&path, 14.0, 15.0);
                assert!(
                    straight.iter().any(|m| (m.from.x - 10.2).abs() < 0.01 && (m.from.y + 6.2).abs() < 0.01),
                    "the planner makes the feed at the point the issue names and the law refuses it: {straight:?}"
                );
            }
        }
    }
}

#[test]
fn the_true_top_refuses_zigzag_but_not_offset_rings_on_the_holed_block() {
    // mkinney's section 3, PR #9475: Top of Part at the true part top on
    // the holed block - the offset rings post, but the zigzag feeds dive
    // into part metal below the top (the metal is real; mkinney measured
    // it under the feeds), and a tool that is not centre-cutting is
    // refused by name. The PR's true-top pin ran the solid block only,
    // where the planner substitutes. mkinney's adaptive row (it falls
    // back, `StrategyFallback`; refused with 8 findings) stays as
    // measured evidence and is not pinned here: the reconstructed 2D
    // Adaptive operation (Spiral, Plunge) generates a clean path on this
    // tree, and no field combination was found that forces the
    // reviewer's fallback path (the decision file records this).
    let (world, _h) = world_holed();
    for (what, params, refused) in [
        ("zigzag", pocket_with(PocketStrategy::Zigzag, 15.0, 17.0, None), true),
        ("offset rings", pocket(15.0, 17.0, None), false),
    ] {
        let (path, w) = generate(&world, NC, params)
            .unwrap_or_else(|e| panic!("the {what} job must generate: {e}"));
        assert!(!path.moves.is_empty(), "the {what} job cuts: {w:?}");
        let found = centre_cut_plunges(&w);
        assert_eq!(
            !found.is_empty(),
            refused,
            "{what} at the true top on the holed block: {:?} findings",
            found.len()
        );
    }
}

#[test]
fn the_tilted_refusal_names_the_move_of_the_returned_path() {
    // PR #9475 blocker (SHOULD-FIX): the thin-stock law judges the
    // LOCAL path, so its `CenterCutPlunge` named a local move (11 on
    // the blocker's job), while the refusal words read the index on
    // the path they are given - the returned world path, where the
    // convicted feed is move 39. The generate arm re-points each
    // convicted move through the world map before the return. B90
    // turns the plane ((x, y, z) -> (z, x, y)), so the convicted
    // straight feed is the one world move with y and z constant and x
    // descending: the ring chords vary y and z, and a chord named by a
    // local index fails this. Red before the re-point, green after.
    let (world, _h) = world_holed_tilted();
    let (path, w) = generate(&world, NC, pocket(14.0, 16.0, Some(tilt90())))
        .unwrap_or_else(|e| panic!("the tilted job must generate: {e}"));
    let found = centre_cut_plunges(&w);
    assert!(!found.is_empty(), "the feed into the metal band must be convicted on the plane: {w:?}");
    for w in found {
        let Warning::CenterCutPlunge { at } = *w else { unreachable!() };
        let m = path.moves.get(at).unwrap_or_else(|| panic!("the convicted move {at} must exist on the returned path ({} moves)", path.moves.len()));
        assert!(m.arc.is_none(), "move {at} must be the straight feed, not a chord: {m:?}");
        assert!(
            (m.from.y - m.to.y).abs() < 1e-6 && (m.from.z - m.to.z).abs() < 1e-6,
            "move {at} must hold y and z (the B90 tool axis is world X): {m:?}"
        );
        assert!(m.to.x < m.from.x, "move {at} must descend in world X: {m:?}");
    }
}