//! Tests for [`super::StairRun`] (#8729): stair of tiny descending feeds and
//! level treads, micron steps, slot floors, tread resets, and `main` parity.
//! Provenance: our own programs, from issue #8729 and PR #9628 review cases.

use super::super::nc_plunge::tests::{path as nc_path, run, run_at};
use super::super::{Move, Point2, Warning};
use crate::cl::{ArcMove, ArcPlane, MoveKind};
use crate::geometry::Point3;

/// `n` pairs of a straight feed down `dz` and a level feed of `dx`, from `Z = 20.0`.
fn stair_at(x0: f64, z0: f64, dz: f64, dx: f64, n: u32) -> Vec<(bool, f64, f64)> {
    let mut points = Vec::with_capacity(1 + 2 * n as usize);
    let (mut x, mut z) = (x0, z0);
    for _ in 0..n {
        z -= dz;
        points.push((true, x, z));
        x += dx;
        points.push((true, x, z));
    }
    points
}

fn stair(dz: f64, dx: f64, n: u32) -> Vec<Move> {
    let mut points = vec![(false, 0.0, 20.0)];
    points.extend(stair_at(0.0, 20.0, dz, dx, n));
    nc_path(&points)
}

#[test]
fn a_stair_of_level_and_straight_feeds_is_named_once() {
    // #8729: 1400 feeds by turns, Z -0.009 then X +0.012 (6.3 mm down at ~37 deg).
    let steep = stair(0.009, 0.012, 700);
    let warns = run(&steep, false);
    assert!(matches!(warns[..], [Warning::PlungeNotJudged { .. }]), "{warns:?}");
    assert_eq!(run(&steep, true), vec![]);
    assert!(matches!(run_at(&steep, false, 0.01)[..], [Warning::PlungeNotJudged { .. }]), "tol 0.01");
    // 26.6 degrees (Z -0.006, X +0.012) stays a ramp when the same stair is used.
    let ramp = stair(0.006, 0.012, 700);
    assert_eq!(run(&ramp, false), vec![]);
}

#[test]
fn level_treads_do_not_hide_later_steep_feeds_or_plunges() {
    // #9628 review BLOCKER 1: two steep feeds separated by a level cut.
    let two_steep = nc_path(&[
        (false, -12.0, 21.0),
        (true, -11.5, 15.0),
        (true, -8.5, 15.0),
        (true, -8.0, 10.0),
        (true, -6.0, 10.0),
    ]);
    assert_eq!(run(&two_steep, false), vec![Warning::PlungeNotJudged { at: 1 }, Warning::PlungeNotJudged { at: 3 }]);

    // #9628 review BLOCKER 2: steep feed, level cut, then straight plunge steps.
    let mut plunge_after_level = vec![(false, -12.0, 21.0), (true, -11.0, 15.0), (true, -7.0, 15.0)];
    for k in 1..=5 {
        plunge_after_level.push((true, -7.0 + 0.003 * f64::from(k), 15.0 - 0.009 * f64::from(k)));
    }
    let warns = run(&nc_path(&plunge_after_level), false);
    assert!(warns.contains(&Warning::PlungeNotJudged { at: 1 }), "{warns:?}");
    assert!(warns.iter().any(|w| matches!(w, Warning::CenterCutPlunge { at } if *at >= 3)), "{warns:?}");

    // #9628 review BLOCKER 3: three tiny feeds at tol = 0.01 (Z -0.007, X +0.009, X +0.009 Z -0.009).
    let three = nc_path(&[(false, 0.0, 20.0), (true, 0.0, 19.993), (true, 0.009, 19.993), (true, 0.018, 19.984)]);
    assert!(run_at(&three, false, 0.01).contains(&Warning::CenterCutPlunge { at: 3 }));
}

#[test]
fn micron_step_stairs_and_slot_floors_are_judged_accurately() {
    // #9628 review SHOULD-FIX 1: 1-3 um steps into solid stock at tol = 0.01 and tol = 0.02.
    for (dz, dx, n, tol) in [(0.001, 0.0013, 6000, 0.01), (0.001, 0.0013, 6000, 0.02), (0.003, 0.0039, 2000, 0.02)] {
        let mvs = stair(dz, dx, n);
        let warns = run_at(&mvs, false, tol);
        assert!(
            matches!(warns[..], [Warning::PlungeNotJudged { at }] if mvs[at].from.z > mvs[at].to.z),
            "dz={dz} dx={dx} tol={tol}: {warns:?}"
        );
        assert_eq!(run_at(&mvs, true, tol), vec![], "dz={dz} tol={tol}");
    }

    // #9628 review NIT 1: stair finding never lands on a level tread (Z -0.009, X +0.008 at tol = 0.01).
    let mvs = stair(0.009, 0.008, 300);
    let warns = run_at(&mvs, false, 0.01);
    assert!(!warns.is_empty(), "{warns:?}");
    for w in &warns {
        if let Warning::PlungeNotJudged { at } = *w {
            assert!(mvs[at].from.z > mvs[at].to.z, "finding on level tread {at}: {:?}", mvs[at]);
        }
    }

    // Micron stair descending in a pre-cut 2 mm slot down to its floor stays clean; below the floor warns.
    let slot = [(true, -15.0, 18.0), (true, 9.0, 18.0), (true, 9.0, 21.0), (true, -5.0, 21.0)];
    let mut clean_in_slot: Vec<_> = slot.into_iter().collect();
    clean_in_slot.extend(stair_at(-5.0, 21.0, 0.001, 0.0013, 3000));
    assert_eq!(run(&nc_path(&clean_in_slot), false), vec![]);
    let mut past_floor: Vec<_> = slot.into_iter().collect();
    past_floor.extend(stair_at(-5.0, 21.0, 0.001, 0.0013, 3100));
    assert!(matches!(run(&nc_path(&past_floor), false)[..], [Warning::PlungeNotJudged { .. }]));
}

#[test]
fn tread_resets_pin_every_boundary_condition() {
    // Two 100-pair stairs (0.9 mm down each) separated by a break must emit two PlungeNotJudged warnings.
    let two_stairs_with = |brk: fn(&mut Vec<Move>, Point3)| {
        let mut pts = vec![(false, -5.0, 20.0)];
        pts.extend(stair_at(-5.0, 20.0, 0.009, 0.012, 100));
        let mut mvs = nc_path(&pts);
        let end = mvs.last().unwrap().to;
        brk(&mut mvs, end);
        let start2 = mvs.last().unwrap().to;
        let mut pts2 = Vec::new();
        let (mut x, mut z) = (start2.x, start2.z);
        for _ in 0..100 {
            z -= 0.009;
            pts2.push((true, x, z));
            x += 0.012;
            pts2.push((true, x, z));
        }
        let mut cur = start2;
        for (feed, tx, tz) in pts2 {
            let to = Point3::new(tx, start2.y, tz);
            mvs.push(Move::new(if feed { MoveKind::Feed } else { MoveKind::Rapid }, cur, to, Some(300.0)));
            cur = to;
        }
        mvs
    };

    // 1. Long level cut (nl >= STEEP * nd): #9628 SHOULD-FIX 2.
    let count_unjudged = |mvs: &[Move]| run(mvs, false).iter().filter(|w| matches!(w, Warning::PlungeNotJudged { .. })).count();
    assert_eq!(count_unjudged(&two_stairs_with(|mvs, e| mvs.push(Move::new(MoveKind::Feed, e, Point3::new(e.x + 2.0, e.y, e.z), Some(300.0))))), 2);
    // 2. Rising tread (Z +0.001).
    assert_eq!(count_unjudged(&two_stairs_with(|mvs, e| mvs.push(Move::new(MoveKind::Feed, e, Point3::new(e.x + 0.012, e.y, e.z + 0.001), Some(300.0))))), 2);
    // 3. Zero-length move (lat == 0, down == 0).
    assert_eq!(count_unjudged(&two_stairs_with(|mvs, e| mvs.push(Move::new(MoveKind::Feed, e, e, Some(300.0))))), 2);
    // 4. Rapid level move (stays inside cut slot so rim is clear; pins `m.kind != MoveKind::Rapid`).
    assert_eq!(count_unjudged(&two_stairs_with(|mvs, e| mvs.push(Move::new(MoveKind::Rapid, e, Point3::new(e.x - 0.012, e.y, e.z), None)))), 2);
    // 5. Arc level tread.
    assert_eq!(
        count_unjudged(&two_stairs_with(|mvs, e| {
            let mut m = Move::new(MoveKind::Feed, e, Point3::new(e.x + 0.012, e.y, e.z), Some(300.0));
            m.arc = Some(ArcMove { center: Point2::new(e.x + 0.006, e.y + 1.0), ccw: true, plane: ArcPlane::Xy });
            mvs.push(m);
        })),
        2
    );
}
