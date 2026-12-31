//! Issue #8351 kernel laws: a nose ride cuts the way the insert leads.
//! Toward the chuck, every feed of the profile, contour and bore rides
//! runs toward the chuck or radially; where the part ends at the
//! window's top, the nose comes down in free air in front of the part
//! and the bar, and where the part runs on past the window it leads in
//! radially. Away from the chuck, the ride is the M5.2 walk unchanged.
//! The ride itself - the stations and radii the nose cuts - is the same
//! either way.
//!
//! Gate map (M4.4): covers camcraft_motion::turning (cut_way, prof,
//! contour, bore) with this crate's own revolve fixture.
//! Lane shape (M4.4): all tests here run in seconds.

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::turning::profile::Frame;
use camcraft_motion::turning::{
    bore, bore_way, multi_pass_way, profile_finish_way, profile_rough_in, profile_rough_way, BoreParams, CutWay,
    MultiPassParams, ProfileFinishParams, ProfileRoughParams, StockEnv,
};

const TAU: f64 = std::f64::consts::TAU;
const NOSE: f64 = 0.8;
const TOL: f64 = 0.05;
/// Float slack of the direction tests (mm).
const EPS: f64 = 1e-6;

fn revolve(meridian: &[(f64, f64)]) -> Vec<Triangle> {
    let v = |j: usize, r: f64, z: f64| {
        let th = TAU * j as f64 / 24.0;
        Point3::new(r * th.cos(), r * th.sin(), z)
    };
    let mut t = Vec::new();
    for seg in meridian.windows(2) {
        let ((ra, za), (rb, zb)) = (seg[0], seg[1]);
        for j in 0..24 {
            let (a1, a2, b1, b2) = (v(j, ra, za), v(j + 1, ra, za), v(j, rb, zb), v(j + 1, rb, zb));
            if ra <= 1e-12 {
                t.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                t.push(Triangle::new(a1, a2, b2));
            } else {
                t.push(Triangle::new(a1, a2, b2));
                t.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    t
}

/// The part of the issue: Ø40 over Z -40 .. -20, Ø30 over Z -20 .. 0.
fn part() -> Vec<Triangle> {
    revolve(&[(0.0, -40.0), (20.0, -40.0), (20.0, -20.0), (15.0, -20.0), (15.0, 0.0), (0.0, 0.0)])
}

/// The issue's bar: Ø44 over Z -42 .. +2.
fn bar() -> Option<StockEnv> {
    let f = Frame::about(&part()).expect("the part revolves");
    Some(StockEnv { r_out: 22.0, clearance: 1.0, s_top: f.station_of(2.0), s_bot: f.station_of(-42.0) })
}

fn rough(top_z: f64) -> ProfileRoughParams {
    ProfileRoughParams {
        clearance_z: 25.0,
        top_z,
        bottom_z: -40.0,
        stepdown: 0.5,
        stock_to_leave: 0.25,
        feed: 0.48,
        plunge_feed: 0.12,
        nose_radius: NOSE,
        tolerance: TOL,
    }
}

fn feeds(path: &Toolpath) -> impl Iterator<Item = &Move> {
    path.moves.iter().filter(|m| m.kind != MoveKind::Rapid)
}

/// The total feed travel toward the free end (+Z) and toward the chuck.
fn travel(path: &Toolpath) -> (f64, f64) {
    feeds(path).fold((0.0, 0.0), |(up, down), m| {
        let dz = m.to.z - m.from.z;
        (up + dz.max(0.0), down + (-dz).max(0.0))
    })
}

fn rho(q: Point3) -> f64 {
    q.x.hypot(q.y)
}

/// The cut points of every ride: each feed end that is not a lead to or
/// from the rapids radius, rounded to a micron and sorted.
fn ride_points(path: &Toolpath, clear: f64) -> Vec<(i64, i64)> {
    let mut out: Vec<(i64, i64)> = feeds(path)
        .map(|m| m.to)
        .filter(|q| rho(*q) < clear - 1e-6)
        .map(|q| ((q.z * 1e3).round() as i64, (rho(q) * 1e3).round() as i64))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

#[test]
fn a_rough_toward_the_chuck_feeds_only_toward_the_chuck_and_starts_in_front_of_the_bar() {
    let path = profile_rough_way(&part(), &rough(0.0), bar(), CutWay::TowardChuck).expect("rough");
    let (up, down) = travel(&path);
    assert!(up <= EPS, "a feed toward the free end: {up:.3} mm (toward the chuck {down:.3} mm)");
    assert!(down > 100.0, "the rungs ride toward the chuck: {down:.3} mm");
    // The first move rapids in front of the bar's free end (Z +2), the
    // nose clear of it.
    let first = path.moves[0];
    assert_eq!(first.kind, MoveKind::Rapid);
    assert!(first.to.z >= 2.0 + NOSE - EPS, "the first rapid ends at Z {:.3}, behind the bar's end", first.to.z);
    // Each rung comes down in free air there and feeds along its radius.
    for w in path.moves.windows(2) {
        if w[0].kind == MoveKind::Rapid && w[1].kind != MoveKind::Rapid {
            assert!(w[0].to.z >= 2.0 + NOSE - EPS || (w[0].to.z - w[1].to.z).abs() <= EPS, "a lead that is not in free air: {w:?}");
        }
    }
}

#[test]
fn a_rough_away_from_the_chuck_is_the_m5_2_walk_and_cuts_the_same_rungs() {
    let away = profile_rough_way(&part(), &rough(0.0), bar(), CutWay::AwayFromChuck).expect("rough");
    let old = profile_rough_in(&part(), &rough(0.0), bar()).expect("rough");
    assert_eq!(away.moves.len(), old.moves.len());
    assert!(away.moves.iter().zip(&old.moves).all(|(a, b)| a.kind == b.kind && (a.to - b.to).dot(a.to - b.to) < 1e-18));
    let (up, down) = travel(&away);
    assert!(down <= EPS && up > 100.0, "away from the chuck: up {up:.3}, down {down:.3}");
    let toward = profile_rough_way(&part(), &rough(0.0), bar(), CutWay::TowardChuck).expect("rough");
    let clear = toward.moves.iter().map(|m| rho(m.to)).fold(0.0f64, f64::max);
    assert_eq!(ride_points(&toward, clear), ride_points(&away, clear), "the two ways cut different rungs");
}

#[test]
fn a_window_below_the_part_end_leads_in_radially() {
    // The part runs on past Z -5: no free air in front of the window.
    let p = ProfileFinishParams {
        clearance_z: 25.0,
        top_z: -5.0,
        bottom_z: -40.0,
        feed: 0.48,
        plunge_feed: 0.12,
        nose_radius: NOSE,
        tolerance: TOL,
    };
    let path = profile_finish_way(&part(), &p, bar(), CutWay::TowardChuck).expect("finish");
    let (up, _) = travel(&path);
    assert!(up <= EPS, "a feed toward the free end: {up:.3}");
    let lead = path.moves.iter().find(|m| m.kind != MoveKind::Rapid).expect("a feed");
    assert!((lead.from.z - lead.to.z).abs() <= EPS && (lead.to.z + 5.0).abs() < 1e-3, "not a radial lead at Z -5: {lead:?}");
    assert!(path.moves.iter().all(|m| m.to.z <= 25.0 + EPS && (m.kind != MoveKind::Rapid || m.to.z <= -5.0 + EPS || rho(m.to) >= 22.0)),
        "a rapid past the window inside the bar");
}

#[test]
fn a_multi_pass_toward_the_chuck_feeds_only_toward_the_chuck() {
    let p = MultiPassParams {
        clearance_z: 25.0,
        top_z: 0.0,
        bottom_z: -40.0,
        stepdown: 1.0,
        stock_to_leave: 0.3,
        passes: 2,
        feed: 0.4,
        plunge_feed: 0.1,
        nose_radius: NOSE,
        tolerance: TOL,
    };
    let path = multi_pass_way(&part(), &p, bar(), CutWay::TowardChuck).expect("multi-pass");
    let (up, down) = travel(&path);
    assert!(up <= EPS && down > 100.0, "multi-pass toward the chuck: up {up:.3}, down {down:.3}");
}

/// A tube: Ø20 outside, Ø12 bore, Z -50 .. 50.
fn tube() -> Vec<Triangle> {
    revolve(&[(10.0, -50.0), (10.0, 50.0), (6.0, 50.0), (6.0, -50.0), (10.0, -50.0)])
}

fn bore_params() -> BoreParams {
    BoreParams {
        tolerance: TOL,
        clearance_z: 70.0,
        top_z: 40.0,
        bottom_z: -10.0,
        feed: 120.0,
        plunge_feed: 40.0,
        nose_radius: 0.4,
        head_d: 0.0,
        shank_d: 0.0,
    }
}

#[test]
fn a_bore_toward_the_chuck_descends_and_away_from_it_is_the_old_ride() {
    let toward = bore_way(&tube(), &bore_params(), CutWay::TowardChuck).expect("bores");
    let (up, down) = travel(&toward);
    assert!(up <= EPS && down > 49.0, "the bar rides toward the chuck: up {up:.3}, down {down:.3}");
    // In along the axis to the window's top only, off the wall at its
    // bottom by a radial rapid, out along the axis.
    let n = toward.moves.len();
    assert!((toward.moves[0].to.z - 40.0).abs() < 1e-6, "the bar rapids past the window's top: {:?}", toward.moves[0]);
    assert_eq!(toward.moves[n - 2].kind, MoveKind::Rapid);
    assert!((toward.moves[n - 2].to.z + 10.0).abs() < 1e-6 && rho(toward.moves[n - 2].to) < 1e-6);
    let away = bore_way(&tube(), &bore_params(), CutWay::AwayFromChuck).expect("bores");
    let old = bore(&tube(), &bore_params()).expect("bores");
    assert!(away.moves.iter().zip(&old.moves).all(|(a, b)| a.kind == b.kind && (a.to - b.to).dot(a.to - b.to) < 1e-18));
    assert_eq!(away.moves.len(), old.moves.len());
    let (up, down) = travel(&away);
    assert!(down <= EPS && up > 49.0, "away from the chuck: up {up:.3}, down {down:.3}");
}
