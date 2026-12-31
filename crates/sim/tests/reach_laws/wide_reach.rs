//! #9000: law (c5) reads the open stock under a band wider than the
//! cutter. A D10 cutter runs a slot along the middle of an 80 x 60 block,
//! 25 mm under its top: no wall of the block, of the region or of a part
//! stands under the D40 holder, so law (c) had no sample to read and the
//! program passed. Each row has its control: a band over the stock, stock
//! that this path or the program ahead cleared, or both, one on each side.
//!
//! Provenance: our own fixtures, specced from the #9000 report and the shop
//! rule that shank and holder stay clear of standing stock; no vendor
//! material.
//!
//! Gate map: covers camcraft_sim::verify (wide_reach, engine, prior).

use super::kerf_reach::{TOP, judge_with, mv, shank_hits};
use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::stock_sim::{Columns, Dexel};
use camcraft_sim::verify::{Mode, ToolGeom, VerifyContext, Warning, verify_bodies_with_prior};

const NONE: Vec<usize> = Vec::new();

/// A D10 cutter, 10 mm of flute, a shank of radius `shank_r` `shank` long
/// and a holder of radius `holder_r`.
fn stack(shank_r: f64, shank: f64, holder_r: f64) -> ToolGeom {
    ToolGeom { radius: 5.0, nose_radius: 0.0, flute_len: 10.0, shank_radius: shank_r, shank_len: shank, holder_radius: holder_r, holder_len: 60.0 }
}

/// A slot from (x0, y) to (x1, y), one move for each level: rapid, then a
/// plunge and a feed for each, back and forth.
fn slot(m: &mut Vec<Move>, (x0, x1, y): (f64, f64, f64), levels: &[f64]) {
    m.push(mv(MoveKind::Rapid, (x0, y, 50.0), (x0, y, 45.0)));
    let (mut a, mut b, mut z0) = (x0, x1, 45.0);
    for &z in levels {
        m.push(mv(MoveKind::Plunge, (a, y, z0), (a, y, z)));
        m.push(mv(MoveKind::Feed, (a, y, z), (b, y, z)));
        std::mem::swap(&mut a, &mut b);
        z0 = z;
    }
    m.push(mv(MoveKind::Rapid, (a, y, z0), (a, y, 50.0)));
}

fn one_slot(levels: &[f64]) -> Vec<Move> {
    let mut m = Vec::new();
    slot(&mut m, (-10.0, 10.0, 0.0), levels);
    m
}

fn hits(moves: &[Move], tool: &ToolGeom) -> Vec<usize> {
    sorted(shank_hits(&judge_with(moves, tool, Mode::Area, false, None)))
}

/// The laws report one after the other: the moves in path order.
fn sorted(mut at: Vec<usize>) -> Vec<usize> {
    at.sort_unstable();
    at
}

#[test]
fn a_holder_or_a_wide_shank_in_open_stock_is_named() {
    // Levels of 5 mm down to Z 15. Moves: 0 rapid, then (plunge, feed) at
    // 35, 30, 25, 20, 15.
    let m = one_slot(&[35.0, 30.0, 25.0, 20.0, 15.0]);
    // The holder's bottom is 16 mm over the tip: at Z 25 it is over the
    // top (41), at Z 20 it stands 4 mm in the stock (36).
    assert_eq!(hits(&m, &stack(5.0, 6.0, 20.0)), vec![7, 8, 9, 10], "holder");
    // A D14 shank, 10 mm over the tip: at Z 30 it touches the top, at Z 25
    // it stands 5 mm in.
    assert_eq!(hits(&m, &stack(7.0, 60.0, 7.0)), vec![5, 6, 7, 8, 9, 10], "shank");
    let w = judge_with(&m, &stack(5.0, 6.0, 20.0), Mode::Area, false, None);
    assert!(w.iter().any(Warning::blocks_post), "the post is held: {w:?}");
}

#[test]
fn a_band_over_the_stock_and_a_narrow_stack_pass() {
    let m = one_slot(&[35.0, 30.0, 25.0, 20.0, 15.0]);
    assert_eq!(hits(&m, &stack(5.0, 15.0, 20.0)), NONE, "the holder's bottom at the top, Z 40");
    assert_eq!(hits(&m, &stack(5.0, 14.9, 20.0)), vec![9, 10], "0.1 mm under the top");
    assert_eq!(hits(&m, &stack(5.0, 60.0, 5.0)), NONE, "nothing wider than the cutter");
}

/// A shank a hair wider than the cutter has no annulus outside the
/// tolerance: the flutes' reach decides, as for a plain shank.
#[test]
fn a_band_within_the_tolerance_of_the_cutter_reads_as_a_plain_shank() {
    let deep = one_slot(&[15.0]);
    assert_eq!(hits(&deep, &stack(5.0, 60.0, 5.0)), vec![2], "the plain shank, law (c4)");
    assert_eq!(hits(&deep, &stack(5.005, 60.0, 5.005)), vec![2], "5 um wider");
    assert_eq!(hits(&one_slot(&[35.0, 30.0, 25.0, 20.0, 15.0]), &stack(5.005, 60.0, 5.005)), NONE, "in levels");
}

#[test]
fn stock_this_path_cleared_is_air() {
    // A pocket X +-30, Y +-20 in rows 8 mm apart, to Z 30 and then a slot
    // to Z 15 in its middle: the holder's rim (R 12) stays in the pocket.
    let mut m = Vec::new();
    for k in 0..6 {
        slot(&mut m, (-25.0, 25.0, -20.0 + 8.0 * f64::from(k)), &[35.0, 30.0]);
    }
    let first = m.len();
    slot(&mut m, (-10.0, 10.0, 0.0), &[25.0, 20.0, 15.0]);
    let tool = stack(5.0, 6.0, 12.0);
    assert_eq!(hits(&m, &tool), NONE, "the holder's bottom ends at Z 31 over a floor at Z 30");
    // The slot alone. Its first feed (2) runs 15 mm deep on 10 mm of flute:
    // law (c4) names it, the holder is still over the top there.
    assert_eq!(hits(&m[first..], &tool), vec![2, 3, 4, 5, 6]);
}

fn sq(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    let pts = vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)];
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
}

/// `moves` in the block after a program ahead that cleared Y under `y` to
/// Z `floor`.
fn after_half(moves: &[Move], tool: &ToolGeom, y: f64, floor: f64) -> Vec<usize> {
    let block = sq(-40.0, -30.0, 40.0, 30.0);
    let cx = VerifyContext {
        region: &block,
        stock: Some(&block),
        tool,
        mode: Mode::Area,
        stock_top_z: TOP,
        clearance_z: 50.0,
        gouge_tol: 0.01,
        z_tol: 0.05,
        ..Default::default()
    };
    let mut dex = Dexel::block(-40.0, -30.0, 40.0, 30.0, TOP, 0.5).expect("grid");
    let mut row = -30.0;
    while row <= y - 5.0 {
        dex.subtract(&mv(MoveKind::Feed, (-50.0, row, floor), (50.0, row, floor)), 5.0, 0.01);
        row += 1.0;
    }
    let path = Toolpath { moves: moves.to_vec(), ..Toolpath::default() };
    sorted(shank_hits(&verify_bodies_with_prior(&path, &cx, &[], || Some(Columns::of_grid(&dex)), 0.05)))
}

/// One side of the holder over ground that the program ahead cleared, the
/// other over ground that this path cleared: neither reading alone is clear.
#[test]
fn ground_cleared_in_part_by_each_program_is_air() {
    let tool = stack(5.0, 6.0, 12.0);
    let mut m = Vec::new();
    for k in 0..4 {
        slot(&mut m, (-25.0, 25.0, 4.0 + 6.0 * f64::from(k)), &[35.0, 30.0]);
    }
    let first = m.len();
    slot(&mut m, (-10.0, 10.0, 0.0), &[25.0, 20.0, 15.0]);
    assert_eq!(after_half(&m, &tool, 0.0, 30.0), NONE);
    // Without this path's rows the far half still stands, and with a
    // program ahead that stopped higher the near half does. (2 is law (c4)'s.)
    assert_eq!(after_half(&m[first..], &tool, 0.0, 30.0), vec![2, 3, 4, 5, 6]);
    assert!(!after_half(&m, &tool, 0.0, 33.0).is_empty(), "2 mm over the holder's bottom");
}

/// A Slot off the stock has its own channel for a region and names no
/// stock: the outline says that material stands beside the channel.
#[test]
fn the_outline_of_the_stock_is_read_beside_a_channel_region() {
    // All of the channel is under the flutes: no corner of it stands.
    let (channel, block) = (sq(-10.0, -5.0, 10.0, 5.0), sq(-40.0, -30.0, 40.0, 30.0));
    let far = sq(-40.0, -30.0, 40.0, 8.0);
    let tool = stack(5.0, 6.0, 12.0);
    let run = |outline: Option<&Region>, z: f64| {
        let cx = VerifyContext {
            region: &channel,
            stock_outline: outline,
            tool: &tool,
            mode: Mode::Area,
            stock_top_z: TOP,
            clearance_z: 50.0,
            gouge_tol: 0.01,
            z_tol: 0.05,
            ..Default::default()
        };
        let path = Toolpath { moves: one_slot(&[30.0, z]), ..Toolpath::default() };
        sorted(shank_hits(&verify_bodies_with_prior(&path, &cx, &[], || None, 0.05)))
    };
    assert_eq!(run(Some(&block), 20.0), vec![3, 4], "the holder's bottom at Z 36 in the block");
    assert_eq!(run(Some(&far), 20.0), vec![3, 4], "stock on one side");
    assert_eq!(run(Some(&block), 25.0), NONE, "over the block");
    assert_eq!(run(Some(&channel), 20.0), NONE, "no stock beside the cut");
    assert_eq!(run(None, 20.0), NONE, "no outline: the region stands in");
}

#[test]
fn a_leaning_holder_in_open_stock_is_named() {
    let a = 10f64.to_radians();
    let lean = |levels: &[f64]| -> Vec<Move> {
        one_slot(levels)
            .into_iter()
            .map(|m| if m.kind == MoveKind::Rapid { m } else { m.with_axis([a.sin(), 0.0, a.cos()]) })
            .collect()
    };
    let tool = stack(5.0, 6.0, 12.0);
    // Levels of 5 mm, each within the flutes: law (c4) has no word here.
    let deep = hits(&lean(&[35.0, 30.0, 25.0, 20.0, 15.0]), &tool);
    // The lean lowers the holder's edge by R sin 10 = 2.1 mm: it stands at
    // Z 38.7 with the tip at Z 25, so the plunge to that level is the first.
    assert_eq!(deep, vec![5, 6, 7, 8, 9, 10], "plunges and feeds");
    assert_eq!(hits(&lean(&[35.0]), &tool), NONE, "5 mm deep: the holder is over the top");
}

/// Three clean levels, Z 35, 30 and 25, and no rapid out: move 7 is next.
/// The holder's bottom is 16 mm over the tip, so it is at Z 41 there.
fn down_to_25() -> Vec<Move> {
    let mut m = one_slot(&[35.0, 30.0, 25.0]);
    m.pop();
    assert_eq!(hits(&m, &stack(5.0, 6.0, 20.0)), NONE);
    m
}

#[test]
fn a_ramp_that_takes_the_holder_into_open_stock_is_named() {
    let tool = stack(5.0, 6.0, 20.0);
    let mut down = down_to_25();
    down.push(mv(MoveKind::Feed, (10.0, 0.0, 25.0), (-10.0, 0.0, 20.0)));
    assert_eq!(hits(&down, &tool), vec![7]);
    // Up and out of the stock: at its end the holder is over the top, so
    // only a reading along the ramp names it.
    let mut up = down_to_25();
    up.push(mv(MoveKind::Plunge, (10.0, 0.0, 25.0), (10.0, 0.0, 20.0)));
    up.push(mv(MoveKind::Feed, (10.0, 0.0, 20.0), (-10.0, 0.0, 26.0)));
    assert_eq!(hits(&up, &tool), vec![7, 8]);
}

#[test]
fn a_helix_that_takes_the_holder_into_open_stock_is_named() {
    // A half-turn of radius 10 about the origin, there and back.
    let (east, west) = ((10.0, 0.0), (-10.0, 0.0));
    let turn = |from: (f64, f64), to: (f64, f64), z0: f64, z1: f64| {
        mv(MoveKind::Feed, (from.0, from.1, z0), (to.0, to.1, z1)).with_arc(Point2::new(0.0, 0.0), from == east)
    };
    let mut m = vec![mv(MoveKind::Rapid, (10.0, 0.0, 50.0), (10.0, 0.0, 45.0))];
    let (mut a, mut b, mut z0) = (east, west, 45.0);
    for z in [35.0, 30.0, 25.0] {
        m.push(mv(MoveKind::Plunge, (a.0, a.1, z0), (a.0, a.1, z)));
        m.push(turn(a, b, z, z));
        std::mem::swap(&mut a, &mut b);
        z0 = z;
    }
    // The holder ends 8 mm short of the block's walls: law (c) has no sample.
    let tool = stack(5.0, 6.0, 12.0);
    assert_eq!(hits(&m, &tool), NONE, "the three level turns");
    m.push(turn(a, b, 25.0, 20.0));
    assert_eq!(hits(&m, &tool), vec![7]);
}

/// A post that stands whole inside the kerf of the feed: the shank, wider
/// than the cutter, gets to it before the flutes do. On an arc as on a
/// straight feed, the part of the kerf still ahead of the tip stands.
#[test]
fn a_post_ahead_in_the_kerf_is_met_on_an_arc_as_on_a_straight_feed() {
    let block = sq(-40.0, -40.0, 40.0, 40.0);
    let tool = stack(7.0, 60.0, 7.0);
    let cx = VerifyContext {
        region: &block,
        stock: Some(&block),
        tool: &tool,
        mode: Mode::Area,
        stock_top_z: TOP,
        clearance_z: 50.0,
        gouge_tol: 0.01,
        z_tol: 0.05,
        ..Default::default()
    };
    // The shank starts 10 mm over the tip, at Z 25. The post is 8 mm square.
    let over = |feed: Move, post: [f64; 4], top: f64| {
        let down = mv(MoveKind::Rapid, (feed.from.x, feed.from.y, 50.0), (feed.from.x, feed.from.y, 15.0));
        let path = Toolpath { moves: vec![down, feed], ..Toolpath::default() };
        shank_hits(&super::open_ground::verify_after_clearing(&path, &cx, [-40.0, -40.0, 40.0, 40.0], (post, top)))
    };
    let run = |feed: Move, top: f64| over(feed, [-4.0, 16.0, 4.0, 24.0], top);
    let straight = || mv(MoveKind::Feed, (-20.0, 20.0, 15.0), (20.0, 20.0, 15.0));
    let arc = || mv(MoveKind::Feed, (-20.0, 0.0, 15.0), (20.0, 0.0, 15.0)).with_arc(Point2::new(0.0, 0.0), false);
    assert_eq!(run(straight(), 40.0), vec![1], "straight");
    assert_eq!(run(arc(), 40.0), vec![1], "arc");
    // A post that ends under the shank is the flutes' to cut.
    assert_eq!(run(straight(), 24.0), NONE, "straight, low post");
    assert_eq!(run(arc(), 24.0), NONE, "arc, low post");
    // On a radius of 500 the chord joints stand 6 mm apart: between two of
    // them a post of 2 mm went from ahead of the shank to cut.
    let y = 500.0 - (500.0f64.powi(2) - 30.0f64.powi(2)).sqrt();
    for x in [-3.0, -1.5, 0.0, 2.0, 3.5] {
        let post = [x, -1.0, x + 2.0, 1.0];
        let flat = || mv(MoveKind::Feed, (-30.0, 0.0, 15.0), (30.0, 0.0, 15.0));
        let wide = || mv(MoveKind::Feed, (-30.0, -y, 15.0), (30.0, -y, 15.0)).with_arc(Point2::new(0.0, -500.0), false);
        assert_eq!(over(flat(), post, 40.0), vec![1], "straight, thin post at X {x}");
        assert_eq!(over(wide(), post, 40.0), vec![1], "R 500, thin post at X {x}");
        assert_eq!(over(wide(), post, 24.0), NONE, "R 500, low thin post at X {x}");
    }
}

/// The report's shape: no finding may depend on how far a wall stands.
#[test]
fn the_word_does_not_depend_on_the_distance_to_a_wall() {
    let tool = stack(5.0, 6.0, 20.0);
    for y in [0.0, 5.0, 12.0, 20.0] {
        let mut m = Vec::new();
        slot(&mut m, (-10.0, 10.0, y), &[15.0]);
        assert_eq!(hits(&m, &tool), vec![1, 2], "Y {y}");
    }
}
