//! Our own synthetic fixtures for [`super`]: what earlier cuts left of one column of a block that stands to Z40.

use super::*;
use crate::cl::MoveKind;
use crate::tools::ToolGeom;
use crate::verify::VerifyContext;

/// A cutter of radius 5 with 10 mm of flute.
const TOOL: ToolGeom = ToolGeom { radius: 5.0, nose_radius: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 35.0, holder_radius: 20.0, holder_len: 40.0 };

fn feed(a: (f64, f64, f64), b: (f64, f64, f64)) -> Move {
    Move::new(MoveKind::Feed, Point3::new(a.0, a.1, a.2), Point3::new(b.0, b.1, b.2), Some(500.0))
}

/// Whether the column at X0 Y0 stands over `limit` after `moves`.
fn stands(moves: &[Move], limit: f64) -> bool {
    stands_with(0.0, moves, limit)
}

/// [`stands`] with a corner of this radius on the cutter.
fn stands_with(corner_r: f64, moves: &[Move], limit: f64) -> bool {
    let cutter = Cutter { corner_r, ..Cutter::flat(&TOOL) };
    let cx = VerifyContext { stock_top_z: 40.0, gouge_tol: 0.01, z_tol: 0.05, tool: &TOOL, ..Default::default() };
    let path = Toolpath { moves: moves.to_vec(), ..Toolpath::default() };
    let rest = Rest::new(&path, &cx, 0.01, &[]);
    Left { rest: &rest, path: &path, cutter: &cutter, at: moves.len(), tol: 0.01 }.stands(Point2::new(0.0, 0.0), 40.0, limit)
}

fn level(z: f64) -> Move {
    feed((-20.0, 0.0, z), (20.0, 0.0, z))
}

#[test]
fn a_pass_takes_the_column_only_up_to_its_flutes() {
    assert!(stands(&[level(15.0)], 25.0), "Z25 to Z40 stands");
    assert!(stands(&[level(15.0)], 20.0), "and so does something over Z20");
    assert!(!stands(&[level(30.0)], 30.0), "the flutes reach the top");
    assert!(!stands(&[level(15.0)], 40.0), "nothing stands over the top");
}

#[test]
fn the_order_of_the_passes_does_not_matter_and_a_gap_between_them_stands() {
    for z in [[30.0, 20.0], [20.0, 30.0]] {
        assert!(!stands(&z.map(level), 20.0), "{z:?}");
    }
    assert!(stands(&[level(30.0), level(15.0)], 25.0), "Z25 to Z30 stands");
    assert!(!stands(&[level(30.0), level(15.0)], 30.0));
}

#[test]
fn a_move_down_cuts_from_its_high_end_and_only_in_reach() {
    assert!(!stands(&[feed((0.0, 0.0, 41.0), (0.0, 0.0, 5.0))], 5.0), "a plunge from over the block");
    assert!(stands(&[feed((0.0, 0.0, 25.0), (0.0, 0.0, 5.0))], 5.0), "one that starts 15 under the top");
    assert!(stands(&[feed((9.0, 0.0, 41.0), (9.0, 0.0, 5.0))], 5.0), "one that is out of reach");
    // A ramp down 20 in 20: the tip comes within the radius 15 along it, at Z26.
    assert!(stands(&[feed((-20.0, 0.0, 41.0), (0.0, 0.0, 21.0))], 21.0), "Z36 to Z40 stands");
    assert!(!stands(&[feed((-5.0, 0.0, 41.0), (0.0, 0.0, 21.0))], 21.0), "in reach from its start");
    // A ramp through the column, Z38 to Z20: the tip comes within the radius at Z31.25, so its flutes reach over the top.
    let through = [feed((-20.0, 0.0, 38.0), (20.0, 0.0, 20.0))];
    assert!(!stands(&through, 38.0), "nothing stands over its high end");
    assert!(stands(&through, 37.0), "under that the rest model decides, and it proves only the high end");
}

/// A run down and back over the column, 8 lower at each end. At the column the tip falls by 2, so each run takes 12 there. The
/// runs are 8 apart and leave nothing between them (a thread mill down a boss, one pitch at each turn).
#[test]
fn the_runs_of_a_falling_path_join_when_their_flutes_overlap() {
    let run = |k: usize, top: f64| {
        let (a, b) = if k.is_multiple_of(2) { (-20.0, 20.0) } else { (20.0, -20.0) };
        feed((a, 0.0, top), (b, 0.0, top - 8.0))
    };
    assert!(!stands(&[run(0, 40.0), run(1, 32.0), run(2, 24.0)], 24.0), "8 apart, 12 each");
    assert!(stands(&[run(0, 40.0), run(1, 24.0)], 24.0), "16 apart: Z31 to Z35 stands");
}

#[test]
fn an_arc_down_counts_only_the_stay_at_its_deep_end() {
    // Almost a full turn of radius 20 from the column's place, down 30: in reach at both ends, with the rest of the turn away.
    let (x, y) = (20.0 - 20.0 * 0.05_f64.cos(), 20.0 * 0.05_f64.sin());
    let turn = |z0: f64, z1: f64| feed((0.0, 0.0, z0), (x, y, z1)).with_arc(Point2::new(20.0, 0.0), true);
    assert!(stands(&[turn(35.0, 5.0)], 16.0), "the second stay is at the deep end: its flutes end near Z17");
    assert!(!stands(&[turn(40.0, 38.0)], 38.0), "a flat turn");
    assert!(stands(&[turn(5.0, 35.0)], 16.0), "the same turn going up");
}

/// The ball rises 1 at 3 from its axis, so the pass at Z30 starts at Z31 there and reaches the top. One at Z20 ends at Z30.
#[test]
fn a_round_corner_takes_the_column_from_its_own_height_up() {
    let left = |corner_r: f64, low: f64| {
        let pass = |z: f64| feed((-20.0, 3.0, z), (20.0, 3.0, z));
        stands_with(corner_r, &[pass(30.0), pass(low)], low + 1.5)
    };
    assert!(!left(0.0, 20.0), "a square end leaves nothing between them");
    assert!(left(5.0, 20.0), "Z30 to Z31 stands");
    assert!(!left(5.0, 21.0), "1 closer");
    assert!(!left(2.0, 20.0), "inside the flat of a corner of 2");
}

/// A ball down a slope of 1 in 2 that passes the column at 4 from its axis. Its edge is lowest there 1.646 over the tip at the
/// nearest place: 5 - 3 sqrt(1.25). The lowest tip in reach with the rise of the nearest place would say 0.5.
#[test]
fn on_a_slope_the_edge_is_read_where_the_tool_was() {
    let over = |z: f64| [level(22.0), feed((-20.0, 4.0, z + 10.0), (20.0, 4.0, z - 10.0))];
    assert!(!stands_with(5.0, &over(30.3), 22.0), "the edge starts at Z31.95, under the Z32 of the flutes of the level");
    assert!(stands_with(5.0, &over(30.6), 22.0), "at Z32.25: a ring stands");
    let back = |z: f64| [level(22.0), feed((20.0, 4.0, z - 10.0), (-20.0, 4.0, z + 10.0))];
    assert!(!stands_with(5.0, &back(30.3), 22.0) && stands_with(5.0, &back(30.6), 22.0), "the same slope going up");
}
