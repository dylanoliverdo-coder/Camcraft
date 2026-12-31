//! #7370: pins of the capsule read against the region read it replaces.

use super::*;
use crate::geo2d::{Loop, Region};
use crate::stock_sim::{Dexel, region_top};

const CAP: Capsule = Capsule { a: Point2 { x: -8.0, y: -5.0 }, b: Point2 { x: 9.0, y: 7.0 }, r: 3.0 };

fn grid() -> Dexel {
    Dexel::block(-20.0, -20.0, 20.0, 20.0, 10.0, 0.5).expect("grid")
}

fn distance(c: &Capsule, q: Point2) -> f64 {
    let (dx, dy) = (c.b.x - c.a.x, c.b.y - c.a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((q.x - c.a.x) * dx + (q.y - c.a.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (q.x - c.a.x - dx * t).hypot(q.y - c.a.y - dy * t)
}

/// One standing column at a time, over the whole grid: the read finds it
/// exactly when its centre is within one cell diagonal of the capsule.
#[test]
fn each_standing_column_near_the_capsule_is_read_and_no_other() {
    let p = |x, y| Point2::new(x, y);
    // Slopes of each sign, steep and flat, long, short and with no length.
    let ends = [
        (CAP.a, CAP.b), (CAP.b, CAP.a), (p(-8.03, 5.01), p(9.07, -7.02)), (p(3.01, -15.02), p(4.03, 14.04)), (p(-15.01, 3.02), p(14.03, 2.04)),
        (p(-9.03, 1.02), p(9.01, 1.02)), (p(1.02, -9.03), p(1.02, 9.01)), (p(0.13, 0.21), p(0.13, 0.21)), (p(0.13, 0.21), p(0.14, 0.22)),
        (p(-30.1, -30.2), p(5.1, 5.3)), (p(18.9, 18.7), p(18.9, -18.7)),
    ];
    let mut g = grid();
    for ((a, b), r) in ends.into_iter().flat_map(|e| [0.0, 0.31, 3.0, 9.13].map(|r| (e, r))) {
        let cap = Capsule { a, b, r };
        let reach = r + 0.5 * std::f64::consts::SQRT_2;
        for k in 0..80 * 80 {
            let away = distance(&cap, g.center(k % 80, k / 80));
            g.set(k, 25.0);
            let found = swept_top(&[cap], &Columns::of_grid(&g)) == SweptTop::Top(25.0);
            assert!(found == (away <= reach) || (away - reach).abs() < 1e-5, "{cap:?}, column {k}, {away} mm away: {found}");
            g.set(k, 10.0);
        }
    }
}

/// A flat, an upright, a reversed and a point capsule read as the region of
/// the same box or disc does at its extremes.
#[test]
fn axis_aligned_and_point_capsules_read_their_ends() {
    let p = Point2::new;
    for (a, b) in [(p(-5.0, 0.0), p(5.0, 0.0)), (p(5.0, 0.0), p(-5.0, 0.0)), (p(0.0, -5.0), p(0.0, 5.0)), (p(0.0, 5.0), p(0.0, -5.0)), (p(1.0, 1.0), p(1.0, 1.0))] {
        for end in [a, b] {
            for (ox, oy) in [(2.6, 0.0), (-2.6, 0.0), (0.0, 2.6), (0.0, -2.6)] {
                let mut g = grid();
                let k = g.col(p(end.x + ox, end.y + oy)).expect("a cell");
                g.set(k, 25.0);
                assert_eq!(swept_top(&[Capsule { a, b, r: 3.0 }], &Columns::of_grid(&g)), SweptTop::Top(25.0), "{a:?} {b:?} at {end:?} + {ox},{oy}");
            }
        }
    }
}

#[test]
fn no_verdict_no_column_and_a_bad_capsule_are_no_reading() {
    let mut g = grid();
    let k = g.col(Point2::new(0.25, 0.75)).expect("a cell");
    g.set(k, f64::NAN);
    assert_eq!(swept_top(&[CAP], &Columns::of_grid(&g)), SweptTop::NoReading, "a cell with no verdict");
    let g = grid();
    let far = Capsule { a: Point2::new(100.0, 0.0), b: Point2::new(110.0, 0.0), r: 3.0 };
    assert_eq!(swept_top(&[far], &Columns::of_grid(&g)), SweptTop::NoReading, "off the grid");
    assert_eq!(swept_top(&[], &Columns::of_grid(&g)), SweptTop::NoReading, "no capsule");
    for bad in [Capsule { a: Point2::new(f64::NAN, 0.0), ..CAP }, Capsule { b: Point2::new(0.0, f64::INFINITY), ..CAP }, Capsule { r: f64::NAN, ..CAP }] {
        assert_eq!(swept_top(&[CAP, bad], &Columns::of_grid(&g)), SweptTop::NoReading, "{bad:?}");
    }
}

/// The limit counts rows: a read at the limit stands, one row less is
/// refused, never cut short to a lower top.
#[test]
fn the_limit_refuses_the_read_and_never_shortens_it() {
    let g = grid();
    let dex = Columns::of_grid(&g);
    let least = (1..20_000).find(|n| swept_top_within(&[CAP], &dex, *n) != SweptTop::TooLong).expect("a limit that holds the read");
    // The capsule spans 18 mm in Y and one cell diagonal at each end.
    assert!((36..=42).contains(&least), "the capsule covers {least} rows");
    assert_eq!(swept_top_within(&[CAP], &dex, least), SweptTop::Top(10.0));
    assert_eq!(swept_top_within(&[CAP], &dex, least - 1), SweptTop::TooLong);
}

/// Never lower than the region read of the box inscribed in a capsule.
#[test]
fn a_wide_capsule_reads_at_least_the_region_inside_it() {
    let mut g = grid();
    let k = g.col(Point2::new(4.9, 2.9)).expect("a cell");
    g.set(k, 25.0);
    let p = Point2::new;
    let inside = Region::new(vec![Loop::new(vec![p(-5.0, -3.0), p(5.0, -3.0), p(5.0, 3.0), p(-5.0, 3.0)]).expect("loop")]).expect("region");
    let dex = Columns::of_grid(&g);
    assert_eq!(region_top(&inside, &dex), Some(25.0));
    assert_eq!(swept_top(&[Capsule { a: p(-5.0, 0.0), b: p(5.0, 0.0), r: 3.0 }], &dex), SweptTop::Top(25.0));
}
