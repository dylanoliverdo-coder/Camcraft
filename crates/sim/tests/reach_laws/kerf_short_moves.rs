//! #9716: law (c4) gives a path of short moves the answer of the same path in long moves. The flutes clear a column only up to
//! their own length. The edge of the cutter passes a column first and a neck thinner than the cutter comes to it one or more moves
//! later. The rest model read such a column as cleared whole, so with moves shorter than the gap no move was named.
//!
//! Each row cuts the block of `kerf_reach` in whole moves and in moves of 0.5 mm. The clear rows: a plunge, levels that the flutes
//! reach, a ramp and a helix that go down from over the block, a block that the program ahead cut down to the flutes' reach, and a
//! recess under walls that the solids acquit.
//!
//! Provenance: our own fixtures, from the job of #9716 and the shop rule that the axial depth of cut stays within the flute
//! length; no vendor material.
//!
//! Gate map: covers camcraft_sim::verify (kerf_reach, kerf_left, kerf_stock_top, prior::acquit_reach_by_prior).

use super::kerf_reach::{TOP, judge_with, mill, mv, over_the_tray, shank_hits, slab, tray};
use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::geometry::Triangle;
use camcraft_sim::verify::{Mode, ToolGeom, acquit_kerf_by_stock_top, verify};

/// The step of the short moves. The gap of each neck here is more.
const STEP: f64 = 0.5;

pub(super) type P = (f64, f64, f64);

/// A rapid to over the first point, a feed down to it, then feeds through the rest: whole, or in parts of [`STEP`].
pub(super) fn run(points: &[P], short: bool) -> Vec<Move> {
    let (x, y, _) = points[0];
    let mut m = vec![mv(MoveKind::Rapid, (x, y, 50.0), (x, y, TOP + 1.0)), mv(MoveKind::Plunge, (x, y, TOP + 1.0), points[0])];
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = (b.0 - a.0).hypot(b.1 - a.1).max((b.2 - a.2).abs());
        let n = if short { (len / STEP).ceil().max(1.0) as usize } else { 1 };
        let at = |k: usize| {
            let t = k as f64 / n as f64;
            (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t)
        };
        m.extend((0..n).map(|k| mv(MoveKind::Feed, at(k), at(k + 1))));
    }
    m
}

/// A slot along X at each height of `levels`, there and back.
pub(super) fn slot(levels: &[f64]) -> Vec<P> {
    let mut p = Vec::new();
    for (k, &z) in levels.iter().enumerate() {
        let (a, b) = if k % 2 == 0 { (-20.0, 20.0) } else { (20.0, -20.0) };
        p.extend([(a, 0.0, z), (b, 0.0, z)]);
    }
    p
}

fn hit(points: &[P], tool: &ToolGeom, short: bool, prior: Option<f64>) -> bool {
    let prior = prior.map(|top| (top, [-40.0, -30.0, 40.0, 30.0]));
    !shank_hits(&judge_with(&run(points, short), tool, Mode::Area, false, prior)).is_empty()
}

/// 15 mm of flute under a neck of each radius, on a cutter of radius 5.
const NECKS: [f64; 5] = [1.0, 2.5, 4.0, 4.4, 5.0];

fn same(row: &str, points: &[P], prior: Option<f64>, named: bool) {
    for neck in NECKS {
        for short in [false, true] {
            assert_eq!(hit(points, &mill(15.0, neck), short, prior), named, "{row}: neck radius {neck}, short moves: {short}");
        }
    }
}

#[test]
fn a_level_under_stock_that_the_flutes_do_not_reach_is_named() {
    same("one level, 25 deep", &slot(&[15.0]), None, true);
    same("a deep level after a good one", &slot(&[30.0, 10.0]), None, true);
    // 5 mm of the block stand over the flutes of the first level. The flutes of the second one, 10 higher, take them.
    same("a deep level, then one over it", &slot(&[15.0, 25.0]), None, true);
}

#[test]
fn a_path_whose_flutes_reach_the_top_of_each_column_is_clear() {
    same("a plunge", &[(0.0, 0.0, 10.0)], None, false);
    same("levels of 5", &slot(&[35.0, 30.0, 25.0, 20.0, 15.0]), None, false);
    // Each level as deep as the flutes are long.
    same("levels of 15", &slot(&[25.0, 10.0]), None, false);
    // Down 30 in the slot that it cuts, 5 at a time: each column is met with the flutes over what stands there.
    let ramp = |drop: f64| -> Vec<P> {
        let n = (30.0 / drop) as usize;
        (0..=n + 1).map(|k| (if k % 2 == 0 { -10.0 } else { 10.0 }, 0.0, TOP - drop * k.min(n) as f64)).collect()
    };
    same("a ramp back and forth, 5 each way", &ramp(5.0), None, false);
    // 10 each way: the way back meets the end that stands to the top 17.5 deep.
    same("a ramp back and forth, 10 each way", &ramp(10.0), None, true);
}

#[test]
fn a_helix_down_its_own_hole_is_clear_and_the_floor_past_it_is_named() {
    let turn = |k: usize| {
        let t = k as f64 / 24.0;
        let a = std::f64::consts::TAU * t;
        (2.0 * a.cos(), 2.0 * a.sin(), (TOP - 3.0 * t).max(10.0))
    };
    let mut p: Vec<P> = (0..=24 * 11).map(turn).collect();
    same("down 30, pitch 3", &p, None, false);
    p.push((20.0, 0.0, 10.0));
    same("then out of the hole at the floor", &p, None, true);
}

#[test]
fn the_program_ahead_that_cut_to_the_flutes_reach_acquits_the_short_moves() {
    same("ahead to Z 30, the reach", &slot(&[15.0]), Some(30.0), false);
    same("ahead to Z 35", &slot(&[15.0]), Some(35.0), true);
}

#[test]
fn a_recess_under_walls_is_acquitted_by_the_solids_in_short_moves() {
    // The recess floor of the tray at Z 8, its walls to Z 16. A pass 1 deep on 4.5 of flute, and one with the stock really 16 tall.
    // With a holder wider than the cutter, and with none: then the word can only be law (c4)'s.
    for holder_radius in [6.0, 5.0] {
        recess(&ToolGeom { holder_radius, ..mill(4.5, 3.0) });
    }
}

fn recess(tool: &ToolGeom) {
    let moves = run(&[(-10.0, 0.0, 7.0), (10.0, 0.0, 7.0)], true);
    let left = |top: f64| {
        over_the_tray(moves.clone(), tool, 0.0, |p, cx| {
            let mut w = verify(p, cx);
            assert!(!shank_hits(&w).is_empty(), "read at the highest point of the stock the neck is in it");
            let solids: [&[Triangle]; 2] = [&slab(top), &tray(true)];
            acquit_kerf_by_stock_top(p, cx, &[], &solids, 0.05, &mut w);
            shank_hits(&w).len()
        })
    };
    assert_eq!(left(8.0), 0);
    assert!(left(16.0) > 0);
}
