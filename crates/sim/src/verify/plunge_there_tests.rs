//! Pins of the plunge at a copy (#9347). Our own fixtures: made-up blocks and one feed straight down.

use super::*;
use crate::geometry::{Point3, cube};
use crate::tools::ToolGeom;

const TOOL: ToolGeom = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 20.0, shank_radius: 3.0, shank_len: 4.0, holder_radius: 10.0, holder_len: 25.0 };

fn to(kind: MoveKind, a: [f64; 3], b: [f64; 3]) -> Move {
    let p = |v: [f64; 3]| Point3::new(v[0], v[1], v[2]);
    Move { rotary: None, kind, from: p(a), to: p(b), feed: (kind != MoveKind::Rapid).then_some(80.0), arc: None, axis: None }
}

/// Down at rapid to Z32, and by feed to `z`; then a cut along X at that height, and the same dive again.
fn dive(z: f64) -> Toolpath {
    Toolpath::new(vec![
        to(MoveKind::Rapid, [0.0, 0.0, 55.0], [0.0, 0.0, 32.0]),
        to(MoveKind::Plunge, [0.0, 0.0, 32.0], [0.0, 0.0, z]),
        to(MoveKind::Feed, [0.0, 0.0, z], [20.0, 0.0, z]),
        to(MoveKind::Rapid, [20.0, 0.0, z], [20.0, 0.0, 32.0]),
        to(MoveKind::Rapid, [20.0, 0.0, 32.0], [0.0, 0.0, 32.0]),
        to(MoveKind::Plunge, [0.0, 0.0, 32.0], [0.0, 0.0, z]),
    ])
}

fn block(x: [f64; 2], y: [f64; 2], z: [f64; 2]) -> Vec<Triangle> {
    cube(Point3::new(x[0], y[0], z[0]), Point3::new(x[1], y[1], z[1])).facets.to_vec()
}

/// Does feed 1, and feed 5, of `path` go into the solids?
fn read(path: &Toolpath, solids: &[&[Triangle]], (error, before, ahead): (f64, &[[f64; 3]], Option<&Dexel>)) -> [bool; 2] {
    let cx = VerifyContext { stock_top_z: 30.0 + error, gouge_tol: 0.01, z_tol: 1e-6, tool: &TOOL, ..Default::default() };
    let reader = PlungesThere::new(path, &cx, &[]);
    [1, 5].map(|at| reader.into_stock(at, &StockThere { solids, error, before, ahead }))
}

const RAW: (f64, &[[f64; 3]], Option<&Dexel>) = (0.0, &[], None);

#[test]
fn a_feed_into_the_block_is_named_and_its_own_kerf_is_air() {
    let b = block([-50.0, 50.0], [-20.0, 20.0], [0.0, 30.0]);
    assert_eq!(read(&dive(27.0), &[&b], RAW), [true, false]);
    assert_eq!(read(&dive(30.0), &[&b], RAW), [false, false], "on the top");
    assert_eq!(read(&dive(27.0), &[], RAW), [false, false], "no stock there");
}

/// Beside the block by a hair and in it by 0.1 mm: no grid is in this reading.
#[test]
fn the_side_of_the_block_is_read_with_no_grid() {
    let at = |edge: f64| read(&dive(27.0), &[&block([-50.0, 50.0], [edge, 40.0], [0.0, 30.0])], RAW)[0];
    assert!(at(2.9), "0.1 mm in the block");
    assert!(!at(3.001), "beside it");
}

/// A rib that is thinner than a grid cell, and an arm over the end of the feed.
#[test]
fn a_thin_rib_is_seen_and_stock_under_the_end_is_not_met() {
    assert!(read(&dive(27.0), &[&block([-50.0, 50.0], [-0.1, 0.1], [0.0, 30.0])], RAW)[0]);
    assert!(!read(&dive(27.0), &[&block([-50.0, 50.0], [-20.0, 20.0], [0.0, 26.0])], RAW)[0]);
    assert!(read(&dive(10.0), &[&block([-50.0, 50.0], [-20.0, 20.0], [20.0, 25.0])], RAW)[0], "an arm on the way down");
}

/// The mesh of a round ends inside of it: the error grows the stock, to the side and up, and never what the path itself cut.
#[test]
fn the_mesh_error_grows_the_stock_and_not_the_tool() {
    let side = block([-50.0, 50.0], [3.1, 40.0], [0.0, 30.0]);
    assert!(!read(&dive(27.0), &[&side], RAW)[0]);
    assert_eq!(read(&dive(27.0), &[&side], (0.24, &[], None)), [true, false]);
    let low = block([-50.0, 50.0], [-20.0, 20.0], [0.0, 26.9]);
    assert_eq!(read(&dive(27.0), &[&low], (0.24, &[], None)), [true, false]);
}

/// The kerf runs from X0 to X20. A copy 10 mm to the right goes down in the one that the copy before it cut.
#[test]
fn what_a_copy_before_cut_is_air() {
    let b = block([-50.0, 50.0], [-20.0, 20.0], [0.0, 30.0]);
    let at = |v: [f64; 3]| read(&dive(27.0), &[&b], (0.0, &[v], None))[0];
    assert!(!at([10.0, 0.0, 0.0]));
    assert!(at([-10.0, 0.0, 0.0]), "the kerf does not go to the left");
    assert!(at([10.0, 0.0, -1.0]), "the copy before was 1 mm higher: 1 mm is left");
    assert!(!at([10.0, 0.0, 1.0]), "it was 1 mm lower");
}

/// What the program ahead left is read at the point itself; past its grid nothing is known to be cut.
#[test]
fn the_program_ahead_takes_stock_away_where_its_grid_says_so() {
    let b = block([-50.0, 50.0], [-20.0, 20.0], [0.0, 30.0]);
    let grid = |half: f64, z: f64| {
        let d = Dexel::block(-half, -half, half, half, 30.0, 0.05).expect("grid");
        d.with_tops(&vec![z; d.nx * d.ny])
    };
    let at = |d: &Dexel| read(&dive(27.0), &[&b], (0.0, &[], Some(d)))[0];
    assert!(!at(&grid(4.0, 27.0)));
    assert!(at(&grid(4.0, 27.5)), "0.5 mm is left");
    assert!(at(&grid(2.0, 27.0)), "the rim is not on the grid");
    assert!(at(&grid(4.0, f64::NAN)), "no number");
}

/// A feed that leans by less than 30 degrees drives the part with no edge into the block. One that leans more is a ramp. The side of the
/// cutter can cut, so a leaning feed is read under half of the radius only.
#[test]
fn a_feed_that_leans_a_little_is_a_plunge_too() {
    let b = block([-50.0, 50.0], [-20.0, 20.0], [0.0, 30.0]);
    let lean = |run: f64| {
        let mut p = dive(27.0);
        p.moves[0].to.x = -run;
        p.moves[1].from.x = -run;
        p
    };
    assert!(read(&lean(2.8), &[&b], RAW)[0], "29 degrees: 2.8 over 5 mm");
    let cx = VerifyContext { stock_top_z: 30.0, gouge_tol: 0.01, z_tol: 1e-6, tool: &TOOL, ..Default::default() };
    assert_eq!(feeds_straight_down(&lean(2.8), &cx), [1, 5]);
    assert_eq!(feeds_straight_down(&lean(3.0), &cx), [5], "31 degrees");
    let beside = |edge: f64| block([-50.0, 50.0], [edge, 40.0], [0.0, 30.0]);
    assert!(read(&lean(2.8), &[&beside(1.4)], RAW)[0], "under the part with no edge");
    assert!(!read(&lean(2.8), &[&beside(1.6)], RAW)[0], "under the rim only");
    assert!(read(&dive(27.0), &[&beside(1.6)], RAW)[0], "straight down the rim counts");
}

#[test]
fn only_a_feed_straight_down_under_the_top_is_read() {
    let cx = VerifyContext { stock_top_z: 30.0, gouge_tol: 0.01, z_tol: 1e-6, tool: &TOOL, ..Default::default() };
    assert_eq!(feeds_straight_down(&dive(27.0), &cx), [1, 5]);
    assert!(feeds_straight_down(&dive(30.0), &cx).is_empty());
    let mut bad = dive(27.0);
    bad.moves[1].to.z = f64::NAN;
    assert_eq!(feeds_straight_down(&bad, &cx), [1, 5], "no number is a feed into stock");
    let b = block([-50.0, 50.0], [-20.0, 20.0], [0.0, 30.0]);
    assert!(read(&bad, &[&b], RAW)[0]);
}
