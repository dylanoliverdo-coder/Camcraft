//! #1531: the links between contours, the travel margin and the public
//! entry, on the hand-worked pocket of `tests.rs`.
//!
//! Provenance: our own tests on synthetic parts.

use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::{Loop, Point2};

use super::tests::{near, pocketed, AREA_TOL, FLAT6};
use super::{emit, plan, shaped_waterline, work_top, Schedule, ShapedMotion, ShapedWaterline, TRAVEL_MARGIN};

fn motion(climb: bool) -> ShapedMotion {
    ShapedMotion { work_top_z: 10.0, clearance_z: 20.0, rapid_floor_z: 12.0, feed: 800.0, plunge_feed: 300.0, climb }
}

/// The signed area of each closed run of level feeds, in travel order.
fn cut_areas(path: &Toolpath) -> Vec<f64> {
    let mut runs: Vec<Vec<Point2>> = Vec::new();
    let mut open = false;
    for m in &path.moves {
        let cut = m.kind == MoveKind::Feed && m.from.z == m.to.z;
        if cut && !open {
            runs.push(Vec::new());
        }
        if let (true, Some(run)) = (cut, runs.last_mut()) {
            run.push(Point2::new(m.to.x, m.to.y));
        }
        open = cut;
    }
    runs.into_iter().map(|r| Loop::new(r).unwrap().area()).collect()
}

/// Two levels with two loops each. No rapid goes below z 12, and every
/// rapid across is at clearance. Each loop has one plunge, from 12 to
/// the level, so the depths are 6 + 6 + 8 + 8 = 28.
#[test]
fn links_are_straight_joined_and_closed() {
    let schedule = Schedule::new(6.0, 4.0, 2.0).unwrap();
    let levels = plan(&pocketed(20.0), &FLAT6, &schedule).unwrap();
    let path = emit(&levels, &motion(true)).unwrap();
    assert!(path.is_chained() && !path.has_arcs() && path.all_finite());
    assert_eq!((path.moves[0].kind, path.end().unwrap().z), (MoveKind::Rapid, 20.0));
    let plunges: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Plunge).collect();
    assert_eq!(plunges.len(), 4);
    assert!(plunges.iter().all(|m| m.from.x == m.to.x && m.from.y == m.to.y && m.to.z < m.from.z));
    near(plunges.iter().map(|m| m.from.z - m.to.z).sum(), 28.0, 1e-9, "plunge depth");
    let rapids: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Rapid).collect();
    assert!(rapids.iter().all(|m| m.from.z.min(m.to.z) >= 12.0));
    let across = |m: &&&crate::cl::Move| m.from.x != m.to.x || m.from.y != m.to.y;
    assert!(rapids.iter().filter(across).all(|m| m.from.z == 20.0 && m.to.z == 20.0));
}

/// Climb under M3 keeps the material on the right of travel. An outer
/// loop then runs clockwise (negative area), and a hole runs
/// counter-clockwise. Conventional is the other way round.
#[test]
fn climb_keeps_the_material_on_the_right() {
    let levels = plan(&pocketed(20.0), &FLAT6, &Schedule::new(6.0, 4.0, 2.0).unwrap()).unwrap();
    for (climb, sign) in [(true, 1.0), (false, -1.0)] {
        let areas = cut_areas(&emit(&levels, &motion(climb)).unwrap());
        assert_eq!(areas.len(), 4);
        for pair in areas.chunks(2) {
            assert!(pair[0] * sign < -196.0 && pair[1] * sign > 0.0, "{areas:?}");
            near(pair[1].abs(), 196.0, AREA_TOL, "inner loop");
        }
    }
}

#[test]
fn bad_heights_and_empty_plans_are_refused() {
    let levels = plan(&pocketed(20.0), &FLAT6, &Schedule::new(6.0, 4.0, 2.0).unwrap()).unwrap();
    let good = motion(true);
    assert!(emit(&levels, &good).is_ok());
    for bad in [
        ShapedMotion { rapid_floor_z: 5.0, ..good },
        ShapedMotion { clearance_z: 11.0, ..good },
        ShapedMotion { feed: 0.0, ..good },
        ShapedMotion { plunge_feed: f64::NAN, ..good },
    ] {
        assert!(emit(&levels, &bad).is_err(), "{bad:?}");
    }
    // Above the part there is nothing to cut, so there is no path.
    let above = plan(&pocketed(20.0), &FLAT6, &Schedule::new(12.0, 10.0, 1.0).unwrap()).unwrap();
    assert!(above.iter().all(|l| l.contours.is_empty()));
    assert!(emit(&above, &good).is_err());
}

/// The part's rim is at z 10, and the cut levels are 6 and 4. At a
/// clearance of 8 the tool would rapid through the rim from the outer
/// loop to the hole. Those heights pass every other rule: a wrong top
/// of 6 lets them through. The rapid floor must stand the margin over
/// the higher of the part and the stock.
#[test]
fn travel_below_the_margin_is_refused() {
    let part = pocketed(20.0);
    let levels = plan(&part, &FLAT6, &Schedule::new(6.0, 4.0, 2.0).unwrap()).unwrap();
    let heights =
        |work_top_z, clearance_z, rapid_floor_z| ShapedMotion { work_top_z, clearance_z, rapid_floor_z, ..motion(true) };
    assert_eq!(TRAVEL_MARGIN, 1.0);
    assert_eq!((work_top(&part, 5.0), work_top(&part, 12.0)), (10.0, 12.0));
    let top = work_top(&part, 5.0);
    assert!(emit(&levels, &heights(top, 8.0, 7.0)).is_err(), "through the rim");
    assert!(emit(&levels, &heights(6.0, 8.0, 7.0)).is_ok(), "only the top refuses it");
    assert!(emit(&levels, &heights(top, 20.0, 10.0)).is_err(), "rapid floor at the top");
    assert!(emit(&levels, &heights(top, 20.0, 10.999)).is_err(), "rapid floor inside the margin");
    assert!(emit(&levels, &heights(top, 20.0, 11.0)).is_ok(), "rapid floor at the margin");
    let stock = work_top(&part, 12.0);
    assert!(emit(&levels, &heights(stock, 20.0, 12.5)).is_err(), "rapid floor inside the stock's margin");
    assert!(emit(&levels, &heights(stock, 20.0, 13.0)).is_ok(), "rapid floor at the stock's margin");
    assert!(emit(&levels, &heights(work_top(&part, f64::NAN), 20.0, 12.0)).is_err(), "no stock top");
}

fn job(clearance_z: f64, retract_z: Option<f64>) -> ShapedWaterline {
    ShapedWaterline {
        diameter: 6.0,
        corner_radius: 0.0,
        flute_len: 30.0,
        top_z: 6.0,
        bottom_z: 4.0,
        stepdown: 2.0,
        clearance_z,
        retract_z,
        stock_top_z: 10.0,
        feed: 800.0,
        plunge_feed: 300.0,
        climb: true,
    }
}

fn lowest_rapid(path: &Toolpath) -> f64 {
    path.moves.iter().filter(|m| m.kind == MoveKind::Rapid).map(|m| m.from.z.min(m.to.z)).fold(f64::INFINITY, f64::min)
}

/// The public entry plans and cuts in one call. Its rapid floor is the
/// retract plane, raised to the margin over the work top (z 10) and
/// said in a note when it was raised. A clearance inside the margin is
/// refused by name.
#[test]
fn the_entry_keeps_the_margin_and_says_when_it_raised_the_retract() {
    let part = pocketed(20.0);
    let err = shaped_waterline(&part, &job(10.5, None)).unwrap_err().to_string();
    assert!(err.contains("Clearance Z") && err.contains("1 mm"), "{err}");
    let plain = shaped_waterline(&part, &job(20.0, None)).unwrap();
    assert_eq!((lowest_rapid(&plain), plain.notes.len()), (20.0, 0), "{:?}", plain.notes);
    let high = shaped_waterline(&part, &job(20.0, Some(15.0))).unwrap();
    assert_eq!((lowest_rapid(&high), high.notes.len()), (15.0, 0), "{:?}", high.notes);
    let low = shaped_waterline(&part, &job(20.0, Some(5.0))).unwrap();
    assert_eq!(lowest_rapid(&low), 11.0);
    assert!(low.notes.iter().any(|n| n.contains("raised to z 11.000")), "{:?}", low.notes);
    assert_eq!(cut_areas(&plain).len(), 4);
    assert!(shaped_waterline(&part, &ShapedWaterline { stepdown: 0.0, ..job(20.0, None) }).is_err());
    assert!(shaped_waterline(&part, &ShapedWaterline { corner_radius: 3.0, ..job(20.0, None) }).is_err());
}
