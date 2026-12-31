#![cfg(test)]
//! A tool of radius 3 comes down at the origin to Z 8, in stock to Z 10.

use super::*;
use crate::cl::{ArcMove, ArcPlane, Move};

const TOOL: Lifts = Lifts { clearance: 20.0, stock_top: 10.0, radius: 3.0, corner: 0.0 };
const BULL: Lifts = Lifts { corner: 1.0, ..TOOL };

fn mv(rapid: bool, a: (f64, f64, f64), b: (f64, f64, f64)) -> Move {
    let (kind, feed) = if rapid { (MoveKind::Rapid, None) } else { (MoveKind::Feed, Some(600.0)) };
    Move::new(kind, Point3::new(a.0, a.1, a.2), Point3::new(b.0, b.1, b.2), feed)
}

/// A cut from `a` to `b` at the height `z`.
fn cut(a: (f64, f64), b: (f64, f64), z: f64) -> Move {
    mv(false, (a.0, a.1, z), (b.0, b.1, z))
}

/// The way down to `(x, y, 8)` after `cuts`.
fn down(cuts: &[Move], x: f64, y: f64) -> Toolpath {
    let mut path = Toolpath::default();
    path.moves.extend(cuts.iter().cloned());
    path.moves.push(mv(true, (x, y, 20.0), (x, y, 8.0)));
    path
}

fn open(cuts: &[Move], tool: &Lifts, ahead: Option<&Dexel>) -> bool {
    all_open(&down(cuts, 0.0, 0.0), tool, ahead)
}

#[test]
fn the_tool_comes_down_where_it_stood_at_that_height_or_lower() {
    for z in [8.0, 7.0] {
        assert!(open(&[cut((-9.0, 0.0), (9.0, 0.0), z)], &TOOL, None), "through the place at Z {z}");
        assert!(open(&[cut((-9.0, 0.0), (0.0, 0.0), z)], &BULL, None), "to the place at Z {z}");
    }
    assert!(!open(&[cut((-9.0, 0.0), (9.0, 0.0), 8.01)], &TOOL, None), "0.01 mm over it");
    let beside = cut((9.0, 0.0), (9.0, 9.0), 8.0);
    let over = mv(true, (-9.0, 0.0, 8.0), (9.0, 0.0, 8.0));
    assert!(!open(&[beside, over, beside], &TOOL, None), "a rapid cuts nothing");
    assert!(!open(&[mv(false, (-9.0, 0.0, 7.0), (9.0, 0.0, 9.0))], &TOOL, None), "a ramp is read at its higher end");
    assert!(!open(&[], &TOOL, None));
}

#[test]
fn a_cut_after_the_way_down_does_not_open_it() {
    let mut path = down(&[], 0.0, 0.0);
    path.moves.push(cut((0.0, 0.0), (9.0, 0.0), 8.0));
    assert!(!all_open(&path, &TOOL, None));
}

#[test]
fn a_way_that_ends_on_the_top_of_the_stock_is_open() {
    assert!(open(&[], &Lifts { stock_top: 8.0, ..TOOL }, None));
}

/// Two passes beside the place take the whole disc only where they overlap at its rim.
#[test]
fn two_passes_open_the_disc_only_together_and_a_hair_closes_it() {
    let pass = |y: f64| cut((-9.0, y), (9.0, y), 8.0);
    assert!(!open(&[pass(1.0)], &TOOL, None), "one pass leaves the far side");
    assert!(open(&[pass(1.0), pass(-1.0)], &TOOL, None));
    let noise = |y: f64| cut((-9.0, y), (9.0, y), 8.0 + SAME / 2.0);
    assert!(open(&[noise(1.0), noise(-1.0)], &TOOL, None), "the same height but for the rounding");
    assert!(open(&[pass(3.5), pass(-1.0)], &TOOL, None), "one of them runs beside the disc");
    // The passes end short of each other: a strip 0.004 mm wide stands between them, through the axis.
    assert!(!open(&[pass(3.002), pass(-3.002)], &TOOL, None));
    // One pass is 0.005 mm beside the place: a hair stands at the rim.
    assert!(!open(&[pass(0.005)], &TOOL, None));
}

/// Three passes round the place leave a sliver about 0.2 mm wide between them.
#[test]
fn a_sliver_inside_the_disc_closes_the_way() {
    let round = |r: f64| -> Vec<Move> {
        let at = |k: i32| (f64::from(k) * std::f64::consts::TAU / 3.0).sin_cos();
        (0..3).map(at).map(|(s, c)| cut((r * c - 9.0 * s, r * s + 9.0 * c), (r * c + 9.0 * s, r * s - 9.0 * c), 8.0)).collect()
    };
    assert!(open(&round(2.95), &TOOL, None));
    assert!(!open(&round(3.05), &TOOL, None));
}

/// The corner of a bull-nose stands over the floor at its rim: two passes at the height of the way leave a ridge between them.
#[test]
fn a_bull_nose_is_read_with_its_corner() {
    let passes = |z: f64| [cut((-9.0, 2.2), (9.0, 2.2), z), cut((-9.0, -2.2), (9.0, -2.2), z)];
    assert!(open(&passes(8.0), &TOOL, None), "a flat end leaves none");
    assert!(!open(&passes(8.0), &BULL, None));
    assert!(open(&passes(7.0), &BULL, None), "a corner radius lower");
    // A cut a little over the tip takes what stands under the corner at the rim.
    let (low, high) = (cut((-9.0, -0.2), (9.0, -0.2), 7.9), cut((-9.0, 1.0), (9.0, 1.0), 8.04));
    assert!(!open(std::slice::from_ref(&low), &BULL, None));
    assert!(open(&[low, high], &BULL, None));
    // 0.03 mm stand at (0, -2), where the end of the tool is still flat.
    let ridge = [cut((-9.0, 0.5), (9.0, 0.5), 7.9), cut((-9.0, -1.5), (9.0, -1.5), 8.05)];
    assert!(!open(&ridge, &BULL, None));
    assert!(!open(&[cut((-9.0, 0.0), (9.0, 0.0), 8.5)], &BULL, None), "through the place, 0.5 mm over it");
}

#[test]
fn the_place_on_an_arc_is_open_at_its_ends() {
    let mut arc = cut((5.0, 0.0), (0.0, 5.0), 8.0);
    arc.arc = Some(ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: ArcPlane::Xy });
    assert!(all_open(&down(std::slice::from_ref(&arc), 0.0, 5.0), &TOOL, None));
    assert!(all_open(&down(std::slice::from_ref(&arc), 5.0, 0.0), &TOOL, None));
    // On a chord of the arc and not on the arc: a hair of 0.001 mm stands at the rim.
    let (a, b) = arc.segments3(SAG)[2];
    assert!(!all_open(&down(&[arc], (a.x + b.x) / 2.0, (a.y + b.y) / 2.0), &TOOL, None));
}

/// The program ahead cut a 40 x 40 stock to Z 7 where `x` says so; `z` is what stands elsewhere.
fn ahead(cut: impl Fn(f64) -> bool, z: f64) -> Dexel {
    let mut grid = Dexel::block(-20.0, -20.0, 20.0, 20.0, 10.0, 0.25).expect("grid");
    for k in 0..grid.nx * grid.ny {
        let at = grid.center(k % grid.nx, k / grid.nx);
        grid.set(k, if cut(at.x) { 7.0 } else { z });
    }
    grid
}

/// The program ahead cut the half X < 0. A pass at X 1 cuts the other half of the disc.
#[test]
fn the_program_ahead_opens_the_cells_that_it_surely_cut() {
    let half = ahead(|x| x < 0.0, 10.0);
    let pass = [cut((1.0, -9.0), (1.0, 9.0), 8.0)];
    assert!(open(&pass, &TOOL, Some(&half)));
    assert!(!open(&[], &TOOL, Some(&half)), "the program ahead alone");
    assert!(all_open(&down(&[], -5.0, 0.0), &TOOL, Some(&half)), "inside the cut half");
    assert!(all_open(&down(&[], -20.0, 0.0), &TOOL, Some(&half)), "over the side of the stock");
    assert!(!all_open(&down(&[], 20.0, 0.0), &TOOL, Some(&half)), "over the uncut side");
    assert!(!open(&[], &TOOL, Some(&ahead(|x| x < 2.5, 10.0))), "a strip stands at the rim");
    assert!(!all_open(&down(&[], 0.1, 0.0), &TOOL, Some(&ahead(|x| x < 3.0, 10.0))), "the rim ends in the last cell");
    assert!(!open(&[], &TOOL, Some(&ahead(|x| x < 2.5, f64::NAN))), "a column that cannot be read is no air");
}
