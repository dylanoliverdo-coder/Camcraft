//! #9814: a path in `Mode::Engrave` rides its centre on a line of the stock and cuts it as a slot does, so its neck, its shank and
//! its holder answer to the laws (c), (c4) and (c5). #9822: so does a ride on a part with raw stock over it. `Mode::Mark` is the same
//! ride on a drawn line, or on a part in a setup with no stock: the mark law of the operation alone judges the stack there.
//!
//! Provenance: our own fixtures, from the shop rule that the shank stays clear of standing stock; no vendor material.
//!
//! Gate map (#9814): covers camcraft_sim::verify (kerf_reach, wide_reach, reach, engine, types, kerf_stock_top, stock_top_shell).

use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::geometry::{Point3, Triangle, cube};
use camcraft_sim::verify::{Mode, VerifyContext, Warning, acquit_kerf_by_stock_top, verify};

use super::kerf_reach::{TOP, judge_with, mill, mv, over_the_tray, shank_hits, short, slab};

/// Down in air beside the block, then a level feed through its middle at each of `levels`: move 1 of each four.
fn feeds(levels: &[f64]) -> Vec<Move> {
    levels
        .iter()
        .flat_map(|&z| {
            [
                mv(MoveKind::Rapid, (-60.0, 0.0, 50.0), (-60.0, 0.0, z)),
                mv(MoveKind::Feed, (-60.0, 0.0, z), (60.0, 0.0, z)),
                mv(MoveKind::Rapid, (60.0, 0.0, z), (60.0, 0.0, 50.0)),
                mv(MoveKind::Rapid, (60.0, 0.0, 50.0), (-60.0, 0.0, 50.0)),
            ]
        })
        .collect()
}

const NONE: Vec<usize> = Vec::new();

/// 25 mm deep on 15 mm of flute: a neck, a plain shank and a shank wider than the cutter each run in 10 mm of stock.
#[test]
fn a_feed_deeper_than_the_flutes_is_one_hit_on_stock() {
    for shank in [2.0, 3.5, 5.0, 8.0] {
        let hits = |mode, prior| shank_hits(&judge_with(&feeds(&[15.0]), &mill(15.0, shank), mode, false, prior));
        assert_eq!(hits(Mode::Engrave, None), vec![1], "shank radius {shank}");
        assert_eq!(hits(Mode::Engrave, None), hits(Mode::Area, None), "shank radius {shank}: as a slot");
        assert_eq!(hits(Mode::Mark, None), NONE, "shank radius {shank}: the mark law speaks there");
        // The program ahead cut the block down to just under the reach of the flutes, and then 1 mm less.
        let block = [-40.0, -30.0, 40.0, 30.0];
        for (top, want) in [(29.9, NONE), (31.0, vec![1])] {
            assert_eq!(hits(Mode::Engrave, Some((top, block))), want, "shank radius {shank}: cut to Z{top}");
            assert_eq!(hits(Mode::Area, Some((top, block))), want, "shank radius {shank}: as a slot, cut to Z{top}");
        }
    }
}

/// The levels before cut the column over the flutes. A shank wider than the cutter meets the walls beside it.
#[test]
fn levels_as_deep_as_the_flutes_are_clear() {
    let hits = |shank: f64, last: f64| shank_hits(&judge_with(&feeds(&[TOP - 15.0, last]), &mill(15.0, shank), Mode::Engrave, false, None));
    assert_eq!(hits(3.5, TOP - 30.0), NONE);
    assert_eq!(hits(5.0, TOP - 30.0), NONE);
    assert_eq!(hits(3.5, TOP - 30.5), vec![5], "0.5 mm deeper");
    assert_eq!(hits(8.0, TOP - 30.0), vec![5], "the walls of the kerf");
}

/// The centre still rides on the edge: no law reads that as a gouge.
#[test]
fn a_ride_on_the_edge_of_the_block_is_no_gouge() {
    let edge = [mv(MoveKind::Feed, (-60.0, 30.0, 30.0), (60.0, 30.0, 30.0))];
    for mode in [Mode::Engrave, Mode::Mark] {
        let w = judge_with(&edge, &mill(15.0, 5.0), mode, false, None);
        assert!(!w.iter().any(|w| matches!(w, Warning::Gouge { .. } | Warning::ShankHit { .. })), "{mode:?}: {w:?}");
    }
}

/// #9822: a level feed 1 mm into a floor at Z 8. The stock's highest point is Z 16, that of a tower far from the feed. The stock is a
/// slab and a tower: two closed shells, apart or one in the other. A tower over the feed, and a shell that proves nothing, keep the hit.
#[test]
fn a_stock_of_more_than_one_shell_is_read_under_the_shank() {
    let tower = |x0: f64, x1: f64, z0: f64| cube(Point3::new(x0, -10.0, z0), Point3::new(x1, 10.0, 16.0)).facets.to_vec();
    let turned = |f: Vec<Triangle>| f.iter().map(|t| Triangle::new(t.a, t.c, t.b)).collect::<Vec<_>>();
    let after = |more: Vec<Triangle>| {
        let stock = [slab(8.0), more].concat();
        let down = mv(MoveKind::Plunge, (0.0, -5.0, 10.0), (0.0, -5.0, 7.0));
        let feed = mv(MoveKind::Feed, (0.0, -5.0, 7.0), (0.0, 5.0, 7.0));
        over_the_tray(vec![down, feed], &short(4.5, 40.5), 0.0, |p, cx| {
            let cx = VerifyContext { mode: Mode::Engrave, ..cx.clone() };
            let mut w = verify(p, &cx);
            assert_eq!(shank_hits(&w), vec![1], "read at the highest point of the stock");
            acquit_kerf_by_stock_top(p, &cx, &[], &[&stock], 0.05, &mut w);
            shank_hits(&w)
        })
    };
    assert_eq!(after(tower(30.0, 40.0, 9.0)), NONE, "apart");
    assert_eq!(after(tower(30.0, 40.0, 0.0)), NONE, "one in the other");
    assert_eq!(after(tower(3.0, 13.0, 0.0)), vec![1], "over the shank");
    assert_eq!(after(turned(tower(30.0, 40.0, 0.0))), vec![1], "wound inwards");
    let mut open = tower(30.0, 40.0, 0.0);
    open.pop();
    assert_eq!(after(open), vec![1], "open");
}
