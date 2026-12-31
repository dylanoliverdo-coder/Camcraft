//! #9175: what a move meets of the stock beside a block.
//! Provenance: our own block-in-block fixtures.

use super::*;

/// A block of 60 x 60 to Z58, and in its middle the own block of 40 x 40.
fn rim(radius: f64) -> Rim {
    let standing = Dexel::block(-30.0, -30.0, 30.0, 30.0, 58.0, radius * 0.125).expect("grid");
    let own = OwnBlock::Box { lo: Point2::new(-20.0, -20.0), hi: Point2::new(20.0, 20.0) };
    Rim::new(&standing, own, f64::INFINITY, radius).expect("lattice").expect("a rim stands")
}

fn pass(radius: f64, up: f64, ball: bool) -> RimPass {
    RimPass { radius, up, ball, cone: None, corner: None, drill: false }
}

fn mill(radius: f64, ball: bool) -> RimTool {
    RimTool { passes: vec![pass(radius, 0.0, ball)], radius, wide: false, bands: Vec::new() }
}

fn go(kind: MoveKind, from: (f64, f64, f64), to: (f64, f64, f64)) -> Move {
    let p = |(x, y, z)| Point3::new(x, y, z);
    Move::new(kind, p(from), p(to), (kind != MoveKind::Rapid).then_some(500.0))
}

#[test]
fn a_rapid_beside_the_block_meets_the_stock_and_one_in_the_block_does_not() {
    let t = mill(2.0, false);
    let met = |from, to| rim(2.0).take(&go(MoveKind::Rapid, from, to), &t).expect("judged").cut;
    assert_eq!(met((-22.0, -18.0, 60.0), (-22.0, -18.0, 17.0)), Some(58.0));
    assert_eq!(met((-22.0, -18.0, 60.0), (-22.0, -18.0, 58.0)), None, "on the top");
    assert_eq!(met((-18.0, -18.0, 60.0), (18.0, -18.0, 5.0)), None, "tangent to the edge, in the block");
    assert_eq!(met((-18.02, 0.0, 60.0), (-18.02, 0.0, 5.0)), Some(58.0), "a part of one column is stock");
    assert_eq!(met((-32.0, 0.0, 60.0), (-32.0, 0.0, 5.0)), None, "tangent to the outer face");
}

#[test]
fn a_move_back_over_an_own_cut_meets_nothing() {
    for ball in [false, true] {
        let (mut rim, t) = (rim(2.0), mill(2.0, ball));
        let (a, b) = ((-35.0, -25.0, 14.0), (35.0, -25.0, 14.0));
        assert_eq!(rim.take(&go(MoveKind::Feed, a, b), &t).expect("cut").cut, Some(58.0));
        assert_eq!(rim.take(&go(MoveKind::Rapid, b, a), &t).expect("back").cut, None, "ball {ball}");
        let deeper = ((-35.0, -25.0, 13.0), (35.0, -25.0, 13.0));
        assert!(rim.take(&go(MoveKind::Rapid, deeper.0, deeper.1), &t).expect("deeper").cut.is_some(), "ball {ball}");
    }
}

#[test]
fn the_holder_meets_the_stock_beside_a_deep_pocket_of_the_block() {
    let mut t = mill(2.0, false);
    t.bands = vec![HolderBand { above: 40.0, len: 30.0, r: 20.0 }];
    let down = |z| go(MoveKind::Feed, (0.0, -5.0, 60.0), (0.0, -5.0, z));
    assert_eq!(rim(2.0).take(&down(10.0), &t).expect("judged"), RimMet { cut: None, body: Some(58.0) });
    assert_eq!(rim(2.0).take(&down(18.0), &t).expect("judged"), RimMet::default(), "the holder rides on the top");
}

/// The tool leans by 30 degrees to +X. Its tip is in the block, 10 mm from the
/// stock at X20, and its shank is over that stock from 20 mm above the tip on.
#[test]
fn a_leaning_tool_meets_the_stock_only_where_it_comes_to_it() {
    let lean = |axis: [f64; 3], z: f64| {
        let m = Move { axis: Some(axis), ..go(MoveKind::Feed, (10.0, -5.0, z), (10.0, 5.0, z)) };
        let bands = [HolderBand { above: 0.0, len: 10.0, r: 2.0 }, HolderBand { above: 10.0, len: 40.0, r: 2.0 }];
        rim(2.0).leans_into(&Toolpath { moves: vec![m], ..Toolpath::default() }, &bands).expect("judged").map(|(_, top)| top)
    };
    let half = 3.0_f64.sqrt() * 0.5;
    assert_eq!(lean([0.5, 0.0, half], 10.0), Some(58.0));
    assert_eq!(lean([-0.5, 0.0, half], 10.0), None, "to the other side it ends in the block");
    assert_eq!(lean([0.5, 0.0, half], 51.0), None, "the shank passes over the top");
    assert_eq!(lean([0.0, 0.0, 1.0], 10.0), None, "upright in the block");
}

/// The clip reads the centre of a column. A coarse one across the edge of the
/// block lost its part outside.
#[test]
fn a_coarse_column_across_the_edge_loses_no_stock() {
    let mut standing = Dexel::block(-30.0, -30.0, 30.0, 30.0, 58.0, 3.0).expect("grid");
    let own = Dexel::block(-20.0, -20.0, 20.0, 20.0, 15.0, 0.25).expect("own");
    crate::stock_sim::clip_columns_under(&mut standing, &own);
    let own = OwnBlock::Box { lo: Point2::new(-20.0, -20.0), hi: Point2::new(20.0, 20.0) };
    let mut rim = Rim::new(&standing, own, f64::INFINITY, 0.5).expect("lattice").expect("a rim stands");
    let down = go(MoveKind::Rapid, (-20.3, 0.0, 60.0), (-20.3, 0.0, 17.0));
    assert_eq!(rim.take(&down, &mill(0.5, false)).expect("judged").cut, Some(58.0));
}

#[test]
fn no_stock_outside_the_block_gives_no_rim() {
    let standing = Dexel::block(-20.0, -20.0, 20.0, 20.0, 58.0, 0.25).expect("grid");
    let square = OwnBlock::Box { lo: Point2::new(-20.0, -20.0), hi: Point2::new(20.0, 20.0) };
    let round = OwnBlock::Round { center: Point2::new(0.0, 0.0), radius: 30.0 };
    for own in [square, round] {
        assert!(Rim::new(&standing, own, f64::INFINITY, 2.0).expect("lattice").is_none());
    }
}

/// The tip is at Z80 over the edge of the block, and under Z58 only in it.
#[test]
fn a_slope_is_read_where_the_tool_is_over_the_stock() {
    let mut t = mill(2.0, false);
    t.bands = vec![HolderBand { above: 5.0, len: 30.0, r: 6.0 }];
    let down = |kind, z| rim(2.0).take(&go(kind, (-60.0, 0.0, z), (10.0, 0.0, 20.0)), &t).expect("judged");
    for kind in [MoveKind::Rapid, MoveKind::Feed] {
        assert_eq!(down(kind, 160.0), RimMet::default());
        assert_eq!(down(kind, 80.0).cut, Some(58.0));
    }
    // The tip passes over the stock, and a wide band above it does not.
    t.bands = vec![HolderBand { above: 5.0, len: 30.0, r: 16.0 }];
    let met = rim(2.0).take(&go(MoveKind::Feed, (-60.0, 0.0, 160.0), (10.0, 0.0, 20.0)), &t).expect("judged");
    assert_eq!(met, RimMet { cut: None, body: Some(58.0) });
}

/// The tip is at Z58 over the edge of the block. It comes to each column of the
/// stock above that, and is under it only where it leaves the last ones (#9210).
#[test]
fn a_slope_that_goes_under_the_top_over_the_stock_meets_it() {
    let (high, low) = ((-32.0, 0.0, 62.0), (-8.0, 0.0, 54.0));
    for kind in [MoveKind::Rapid, MoveKind::Feed] {
        for (from, to) in [(high, low), (low, high)] {
            assert_eq!(rim(2.0).take(&go(kind, from, to), &mill(2.0, false)).expect("judged").cut, Some(58.0), "{kind:?}");
        }
    }
    // The same with a shank that starts 5 mm over the tip.
    let mut t = mill(1.0, false);
    t.bands = vec![HolderBand { above: 5.0, len: 30.0, r: 1.5 }];
    let down = go(MoveKind::Feed, (-32.0, 0.0, 57.0), (-8.0, 0.0, 49.0));
    assert_eq!(rim(1.0).take(&down, &t).expect("judged").body, Some(58.0));
}

/// Seen from above the tool points to Y+ at one end of the move and to Y- at
/// the other. Between the two it points to X+, through the stock at X20.
#[test]
fn a_tool_that_turns_is_read_at_the_poses_between() {
    let standing = Dexel::block(-30.0, -15.0, 30.0, 15.0, 58.0, 0.25).expect("grid");
    let own = OwnBlock::Box { lo: Point2::new(-20.0, -15.0), hi: Point2::new(20.0, 15.0) };
    let rim = Rim::new(&standing, own, f64::INFINITY, 2.0).expect("lattice").expect("a rim stands");
    let pose = |a: f64| crate::cl::angles_to_axis([a, 60.0, 0.0]);
    let (first, last) = ((8.0, 0.0, 10.0), (8.0, 1.0, 10.0));
    let stand = |at, axis| Move { axis, ..go(MoveKind::Feed, at, at) };
    let met = |moves: Vec<Move>| {
        rim.leans_into(&Toolpath { moves, ..Toolpath::default() }, &[HolderBand { above: 0.0, len: 60.0, r: 2.0 }]).expect("judged")
    };
    assert_eq!(met(vec![stand(first, pose(-60.0))]), None);
    assert_eq!(met(vec![stand(last, pose(60.0))]), None);
    let turn = Move { axis: pose(60.0), ..go(MoveKind::Feed, first, last) };
    assert_eq!(met(vec![stand(first, pose(-60.0)), turn]), Some((1, 58.0)));
    // A move that states no axis keeps the one that was held.
    let over = Move { axis: pose(0.0), ..go(MoveKind::Feed, (8.0, 0.0, 90.0), (8.0, 0.0, 90.0)) };
    assert_eq!(met(vec![over, go(MoveKind::Feed, (8.0, 0.0, 90.0), (8.0, 0.0, 10.0))]), Some((1, 58.0)));
}

/// On a large stock a small tool goes between two rows of centres.
#[test]
fn a_tool_smaller_than_a_column_meets_new_stock_and_not_its_own_cut() {
    let standing = Dexel::block(-300.0, -300.0, 300.0, 300.0, 58.0, 1.0).expect("grid");
    let own = OwnBlock::Box { lo: Point2::new(-20.0, -20.0), hi: Point2::new(20.0, 20.0) };
    let mut rim = Rim::new(&standing, own, f64::INFINITY, 0.25).expect("lattice").expect("a rim stands");
    let (cell, y0) = rim.grid().map(|g| (g.cell, g.y0)).expect("columns");
    assert!(cell > 0.5, "{cell}");
    let y = y0 + 100.0 * cell;
    let t = mill(0.25, false);
    let (a, b) = ((-100.0, y, 57.0), (-50.0, y, 57.0));
    assert_eq!(rim.take(&go(MoveKind::Feed, a, b), &t).expect("cut").cut, Some(58.0));
    assert_eq!(rim.take(&go(MoveKind::Rapid, b, a), &t).expect("back").cut, None);
    assert_eq!(rim.take(&go(MoveKind::Rapid, b, (-20.0, y, 57.0)), &t).expect("on").cut, Some(58.0), "past its cut");
    assert_eq!(rim.take(&go(MoveKind::Rapid, (a.0, y, 30.0), (b.0, y, 30.0)), &t).expect("deeper").cut, Some(58.0));
}

/// The tool goes through the columns between their centres and an edge, and is
/// further than its radius from the centres and from each corner (#9210).
#[test]
fn a_thin_tool_that_crosses_a_column_off_its_centre_meets_it() {
    let standing = Dexel::block(-600.0, -600.0, 600.0, 600.0, 58.0, 2.0).expect("grid");
    let own = OwnBlock::Box { lo: Point2::new(-20.0, -20.0), hi: Point2::new(20.0, 20.0) };
    let mut rim = Rim::new(&standing, own, f64::INFINITY, 0.25).expect("lattice").expect("a rim stands");
    let (cell, y0) = rim.grid().map(|g| (g.cell, g.y0)).expect("columns");
    assert!(cell * 0.25 > 0.25, "{cell}");
    let t = mill(0.25, false);
    for part in [0.25, 0.75] {
        let y = y0 + (100.0 + part) * cell;
        let (a, b) = ((-700.0, y, 57.0), (700.0, y, 57.0));
        assert_eq!(rim.take(&go(MoveKind::Rapid, a, b), &t).expect("judged").cut, Some(58.0), "{part}");
        assert_eq!(rim.take(&go(MoveKind::Rapid, b, a), &t).expect("back").cut, None, "{part}");
        rim = Rim::new(&standing, OwnBlock::Box { lo: Point2::new(-20.0, -20.0), hi: Point2::new(20.0, 20.0) }, f64::INFINITY, 0.25)
            .expect("lattice")
            .expect("a rim stands");
    }
}

#[test]
fn a_chord_is_no_distance_from_a_square_that_it_crosses() {
    let far = |a: (f64, f64), b: (f64, f64)| square_distance(Point2::new(0.0, 0.0), 1.0, Point2::new(a.0, a.1), Point2::new(b.0, b.1));
    assert_eq!((far((-5.0, 0.5), (5.0, 0.5)), far((0.2, 0.3), (0.2, 0.3)), far((-3.0, 1.5), (1.5, -3.0))), (0.0, 0.0, 0.0));
    assert_eq!((far((-5.0, 1.5), (5.0, 1.5)), far((3.0, 0.5), (5.0, 0.5))), (0.5, 2.0));
    assert!((far((0.0, 3.0), (3.0, 0.0)) - 0.5_f64.sqrt()).abs() < 1e-12, "past a corner");
}

/// After a turn of the part the stock can stand over the block too.
#[test]
fn stock_over_the_block_is_in_the_rim() {
    let standing = Dexel::block(-30.0, -30.0, 30.0, 30.0, 58.0, 0.25).expect("grid");
    let own = || OwnBlock::Box { lo: Point2::new(-30.0, -30.0), hi: Point2::new(30.0, 30.0) };
    assert!(Rim::new(&standing, own(), 58.0, 2.0).expect("lattice").is_none());
    let mut rim = Rim::new(&standing, own(), 15.0, 2.0).expect("lattice").expect("43 mm stand on it");
    let down = go(MoveKind::Rapid, (0.0, 0.0, 60.0), (0.0, 0.0, 17.0));
    assert_eq!(rim.take(&down, &mill(2.0, false)).expect("judged").cut, Some(58.0));
}

/// A counterbore of radius 4 with a pilot of radius 2 and length 5 leaves a ring
/// that is 5 mm higher than the pilot.
#[test]
fn a_piloted_counterbore_leaves_its_ring() {
    let after = |z| {
        let mut rim = rim(0.5);
        let bore = RimTool { passes: vec![pass(4.0, 5.0, false), pass(2.0, 0.0, false)], ..mill(4.0, false) };
        let down = go(MoveKind::Feed, (-25.0, 0.0, 60.0), (-25.0, 0.0, 14.0));
        assert_eq!(rim.take(&down, &bore).expect("cut").cut, Some(58.0));
        rim.take(&go(MoveKind::Rapid, (-22.0, 0.0, 60.0), (-22.0, 0.0, z)), &mill(0.5, false)).expect("judged").cut
    };
    assert_eq!((after(16.0), after(19.0)), (Some(19.0), None));
}

/// A thread is cut by its core. What the core leaves still stands for the tool
/// after it, and the full radius of the tap meets it.
#[test]
fn a_tap_is_met_by_its_full_radius_and_cuts_its_core() {
    let mut rim = rim(1.0);
    let tap = RimTool { passes: vec![pass(2.0, 0.0, false)], wide: true, ..mill(3.0, false) };
    let hole = |z| go(MoveKind::Feed, (-25.0, 0.0, 60.0), (-25.0, 0.0, z));
    assert_eq!(rim.take(&hole(14.0), &mill(2.0, false)).expect("hole").cut, Some(58.0));
    assert_eq!(rim.take(&hole(15.0), &tap).expect("tap").cut, Some(58.0));
    assert_eq!(rim.take(&hole(15.0), &mill(2.0, false)).expect("core").cut, None);
    assert_eq!(rim.take(&hole(15.0), &mill(3.0, false)).expect("wall").cut, Some(58.0));
}

/// Real distance to the stock: 6.3 mm, 5.6 mm, and 0.6 mm in it.
#[test]
fn a_leaning_tool_that_passes_clear_is_not_held() {
    let rim = rim(2.0);
    let met = |x: f64, z: f64, lean: f64| {
        let (sin, cos) = lean.to_radians().sin_cos();
        let m = Move { axis: Some([sin, 0.0, cos]), ..go(MoveKind::Feed, (x, -5.0, z), (x, 5.0, z)) };
        let bands = [HolderBand { above: 0.0, len: 10.0, r: 2.0 }, HolderBand { above: 10.0, len: 40.0, r: 2.0 }];
        rim.leans_into(&Toolpath { moves: vec![m], ..Toolpath::default() }, &bands).expect("judged")
    };
    assert_eq!((met(0.0, 40.0, 30.0), met(10.0, 45.0, 10.0)), (None, None));
    assert_eq!(met(0.0, 40.0, 45.0), Some((0, 58.0)));
}
