//! #5448: law (c4) reads an arc at its own heights. A helix is an arc whose ends stand at
//! different Zs. Read at its end's Z, as the law first read every arc, a RISING helix that starts
//! deep in the block stood clear: the band's bottom was taken at the high end, above the stock,
//! while the low start ran with the shank in 10 mm of solid stock. Each chord joint is read at its
//! own Z on the arc. The same arc written as straight chords is the control: it is named where the
//! arc is, and clear where the arc is.
//!
//! The flutes' reach is taken from where the tip came within a radius of the column, for the stay
//! it is in. An arc that goes down while it leaves the block meets every column of the block with
//! its flutes still over the top and cuts it from the top down: clear, however deep it ends. A
//! column the arc left and came back to is read from its return: the tool went down in between.
//!
//! The re-read against the solids asks the bands wider than the cutter at the helix's own heights
//! too: a holder that starts under the walls' top keeps the hit.
//!
//! Provenance: the rising half-turn and its chord control are the probe of the review of #5649;
//! the fixtures are our own, on the block of `kerf_reach`; no vendor material.
//!
//! Gate map: covers camcraft_sim::verify (kerf_reach).

use super::kerf_reach::{TOP, judge_with, mill, mv, over_the_tray, shank_hits, short, slab, tray};
use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::geo2d::Point2;
use camcraft_sim::geometry::Triangle;
use camcraft_sim::verify::{Mode, ToolGeom, acquit_kerf_by_stock_top, verify};

/// A rapid down to the start of an arc about `c`, radius `r`, then the arc: from the angle `a0`
/// over `sweep` degrees (counter-clockwise when positive), the tip going from `z0` to `z1`. The arc
/// is one move (`n` = 0) or `n` straight chords of equal sweep.
fn turn(c: (f64, f64), r: f64, (a0, sweep): (f64, f64), (z0, z1): (f64, f64), n: usize) -> Vec<Move> {
    let at = |f: f64| {
        let t = (a0 + sweep * f).to_radians();
        (c.0 + r * t.cos(), c.1 + r * t.sin(), z0 + (z1 - z0) * f)
    };
    let (x, y, _) = at(0.0);
    let mut m = vec![mv(MoveKind::Rapid, (x, y, 50.0), at(0.0))];
    if n == 0 {
        m.push(mv(MoveKind::Feed, at(0.0), at(1.0)).with_arc(Point2::new(c.0, c.1), sweep > 0.0));
    } else {
        m.extend((0..n).map(|k| mv(MoveKind::Feed, at(k as f64 / n as f64), at((k + 1) as f64 / n as f64))));
    }
    m
}

/// The shank hits of `moves` over the whole block.
fn hits(moves: &[Move], tool: &ToolGeom) -> Vec<usize> {
    shank_hits(&judge_with(moves, tool, Mode::Area, false, None))
}

/// A hole cut all the way down at (25, 0), to Z 15, then a half-turn of radius 25 about the
/// block's middle from its bottom, the tip ending at `z1`: one arc, or `n` chords.
fn from_a_hole(z1: f64, n: usize) -> Vec<Move> {
    let mut m = vec![mv(MoveKind::Rapid, (25.0, 0.0, 50.0), (25.0, 0.0, 45.0)), mv(MoveKind::Plunge, (25.0, 0.0, 45.0), (25.0, 0.0, 15.0))];
    m.extend(turn((0.0, 0.0), 25.0, (0.0, 180.0), (15.0, z1), n).into_iter().skip(1));
    m
}

#[test]
fn a_rising_helix_out_of_a_deep_hole_puts_the_shank_in_stock() {
    // From the hole's bottom the tip climbs a half-turn to the block's top. The first 10 mm of
    // the climb run under 10 mm of solid stock on 15 mm of flute.
    assert_eq!(hits(&from_a_hole(TOP, 0), &mill(15.0, 5.0)), vec![2]);
    // With 25 mm of flute it is clear.
    assert_eq!(hits(&from_a_hole(TOP, 0), &mill(25.0, 5.0)), Vec::<usize>::new());
}

#[test]
fn the_same_rising_helix_as_straight_chords_is_named_where_the_arc_is() {
    let chords = hits(&from_a_hole(TOP, 128), &mill(15.0, 5.0));
    // The chords that run under Z 25, the top less the flutes: from the first one on.
    assert_eq!(chords.first(), Some(&2), "{chords:?}");
    assert!(chords.len() > 40 && chords.iter().all(|&i| i < 2 + 52), "{chords:?}");
    assert_eq!(hits(&from_a_hole(TOP, 128), &mill(25.0, 5.0)), Vec::<usize>::new());
}

#[test]
fn a_rising_semicircle_that_ends_under_the_top_keeps_its_early_shank_hit() {
    // The review's probe: a hole to Z 15 at (10, 0), then a half-turn of radius 10 that climbs to
    // `end`. Level, it is named. Rising to Z 35, still under the top: its first quarter runs with
    // the flutes' top under the stock's, and the end's height alone would read it clear.
    let run = |end: f64| {
        let moves = [
            mv(MoveKind::Rapid, (10.0, 0.0, 50.0), (10.0, 0.0, 45.0)),
            mv(MoveKind::Plunge, (10.0, 0.0, 45.0), (10.0, 0.0, 15.0)),
            mv(MoveKind::Feed, (10.0, 0.0, 15.0), (-10.0, 0.0, end)).with_arc(Point2::new(0.0, 0.0), true),
        ];
        hits(&moves, &mill(15.0, 5.0))
    };
    assert_eq!(run(15.0), vec![2]);
    assert_eq!(run(35.0), vec![2]);
}

#[test]
fn a_helix_that_goes_down_past_the_flutes_reach_is_named() {
    // From the block's top down 25 in a half-turn: the far columns are first met 25 deep.
    let down = |z1: f64| turn((0.0, 0.0), 25.0, (0.0, 180.0), (TOP, z1), 0);
    assert_eq!(hits(&down(15.0), &mill(15.0, 5.0)), vec![1]);
    // Down 12, within the flutes the whole way.
    assert_eq!(hits(&down(28.0), &mill(15.0, 5.0)), Vec::<usize>::new());
}

#[test]
fn an_arc_that_goes_down_as_it_leaves_the_block_is_clear() {
    // A shallow arc across the block's +X edge, from 1.7 mm inside it to 1.7 mm outside, the tip
    // from 1 over the top down to Z 20. Every column of the block under the cutter is met in the
    // upper half of the arc, with the flutes still over the top, and is cut from the top down
    // while it stays under the cutter. Read at each point's own height with no first contact, the
    // end would be named: Z 20 and 15 mm of flute stand 5 under the top.
    let out = |n: usize| turn((40.0, -50.0), 50.0, (92.0, -4.0), (41.0, 20.0), n);
    assert_eq!(hits(&out(0), &mill(15.0, 5.0)), Vec::<usize>::new());
    assert_eq!(hits(&out(64), &mill(15.0, 5.0)), Vec::<usize>::new());
}

#[test]
fn a_column_the_helix_left_and_came_back_to_is_read_from_its_return() {
    // A half-turn of radius 2 about the block's +X edge, from 2 mm inside it to 2 mm outside,
    // the same heights. The columns on the edge 4.6 mm to the side stand under the cutter at the
    // start, 1 over the top, where nothing is cut; the tool swings away, and they are under it
    // again at the end, 20 mm down: the shank meets them. The chords name the last one.
    let round = |n: usize| turn((40.0, 0.0), 2.0, (180.0, 180.0), (41.0, 20.0), n);
    assert_eq!(hits(&round(0), &mill(15.0, 5.0)), vec![1]);
    assert_eq!(hits(&round(64), &mill(15.0, 5.0)), vec![64]);
}

#[test]
fn a_level_arc_reads_as_a_level_pass() {
    // The hole, then a level half-turn at its bottom, 25 under the top: named on 15 mm of flute,
    // clear on 25.
    assert_eq!(hits(&from_a_hole(15.0, 0), &mill(15.0, 5.0)), vec![2]);
    assert_eq!(hits(&from_a_hole(15.0, 0), &mill(25.0, 5.0)), Vec::<usize>::new());
}

#[test]
fn a_rising_helix_whose_holder_starts_under_the_walls_top_keeps_the_hit() {
    // The tray of `kerf_reach`: the stock stands to the recess floor, Z 8, the walls round it to
    // Z 16. A 3 mm shank under a D50 holder: at Z 7 the holder stands at Z 14.5, under the walls'
    // top. From there the tip climbs a half-turn to Z 9.5, where the holder has cleared them. Law
    // (c4) names the helix (2) on the over-read stock top, and the solids do not bear that out.
    // But the word stands: at the helix's own heights the holder does not clear the solids. Read
    // at the helix's end alone, as law (c) reads an arc, the holder is over them and the word
    // would go. The plunge (1) ends where the helix starts, with the holder under the walls' top:
    // law (c5) names it (#9000), and the solids bear that out.
    let sorted = |w: &[camcraft_sim::verify::Warning]| {
        let mut at = shank_hits(w);
        at.sort_unstable();
        at
    };
    let mut moves = vec![mv(MoveKind::Rapid, (5.0, 0.0, 45.0), (5.0, 0.0, 10.0)), mv(MoveKind::Plunge, (5.0, 0.0, 10.0), (5.0, 0.0, 7.0))];
    moves.extend(turn((0.0, 0.0), 5.0, (0.0, 180.0), (7.0, 9.5), 0).into_iter().skip(1));
    let solids: [&[Triangle]; 2] = [&slab(8.0), &tray(true)];
    let (before, after) = over_the_tray(moves, &short(4.5, 3.0), 0.0, |p, cx| {
        let mut w = verify(p, cx);
        let before = sorted(&w);
        acquit_kerf_by_stock_top(p, cx, &[], &solids, 0.05, &mut w);
        (before, sorted(&w))
    });
    assert_eq!((before, after), (vec![1, 2], vec![1, 2]));
}
