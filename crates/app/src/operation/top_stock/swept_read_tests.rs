//! #7370: pins of the capsules of one XY arc: they hold the whole sweep of
//! the disc, and they stay near it.

use super::*;
use crate::cl::MoveKind;

/// Each arc of a radius and a turn, in both directions: each point of the
/// arc is in a capsule with its whole disc, and no capsule is more than a
/// chord error wider than the disc.
#[test]
fn the_capsules_of_an_arc_hold_its_sweep_and_stay_near_it() {
    let r = 3.0;
    for (rad, turn) in [(59.33, 0.05), (59.33, 0.001), (59.33, 3.0), (2.0, 0.4), (2.0, 3.1), (2.0, 3.2), (10.0, 6.2), (0.5, 1.5), (5000.0, 0.002)] {
        for ccw in [true, false] {
            let dir = if ccw { 1.0 } else { -1.0 };
            let at = |t: f64| Point3::new(7.0 + rad * (0.7 + dir * t).cos(), -4.0 + rad * (0.7 + dir * t).sin(), 36.0);
            let mv = Move::new(MoveKind::Feed, at(0.0), at(turn), Some(100.0)).with_arc_in(Point2::new(7.0, -4.0), ccw, ArcPlane::Xy);
            assert!(mv.arc.is_some());
            assert!((arc_turn(&mv) - turn).abs() < 1e-6, "R{rad} turn {turn} ccw {ccw}: {}", arc_turn(&mv));
            let caps = chord_sweeps(&mv, r, arc_turn(&mv)).expect("capsules");
            assert!(caps.iter().all(|c| c.r < r + 0.02), "R{rad} turn {turn}: {:?}", caps[0]);
            for k in 0..=500 {
                let p = at(turn * f64::from(k) / 500.0);
                let held = caps.iter().any(|c| {
                    let (dx, dy) = (c.b.x - c.a.x, c.b.y - c.a.y);
                    let len2 = dx * dx + dy * dy;
                    let t = if len2 > 0.0 { (((p.x - c.a.x) * dx + (p.y - c.a.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
                    (p.x - c.a.x - dx * t).hypot(p.y - c.a.y - dy * t) + r <= c.r + 1e-9
                });
                assert!(held, "R{rad} turn {turn} ccw {ccw}: point {k} is out of the capsules");
            }
        }
    }
}

/// A path of more capsules than the bound is too long; at the bound it is
/// read.
#[test]
fn a_read_holds_no_more_capsules_than_its_bound() {
    let grid = crate::stock_sim::Dexel::block(-10.0, -10.0, 10.0, 10.0, 36.5, 0.5).expect("grid");
    let mut prior = PriorCell::of_grids(Some(grid), None);
    let step = |k: u32| Point3::new(f64::from(k), 0.0, 36.0);
    let path = Toolpath::new((0..5).map(|k| Move::new(MoveKind::Feed, step(k), step(k + 1), Some(100.0))).collect());
    assert_eq!(sweep_top_within(&path, 1.0, &mut prior, 5), SweptTop::Top(36.5));
    assert_eq!(sweep_top_within(&path, 1.0, &mut prior, 4), SweptTop::TooLong);
}

#[test]
fn an_arc_that_ends_where_it_starts_counts_a_full_turn() {
    let p = Point3::new(5.0, 0.0, 36.0);
    let mut mv = Move::new(MoveKind::Feed, p, p, Some(100.0));
    mv.arc = Some(crate::cl::ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: ArcPlane::Xy });
    assert_eq!(arc_turn(&mv), TAU);
    let caps = chord_sweeps(&mv, 3.0, arc_turn(&mv)).expect("capsules");
    assert!(caps.iter().map(|c| c.r).fold(0.0, f64::max) >= 13.0, "the whole circle is held: {caps:?}");
}
