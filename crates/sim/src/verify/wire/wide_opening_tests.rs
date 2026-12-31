//! The hold law on a die-opening model that is wider than the stock
//! (#9035): the model is the void, only the stock is steel; and on a kerf
//! that ends exactly on the stock's edge.
//! Provenance: our own fixtures.

use super::super::hold_tests::{rect, square, tabbed_punch, walk, K, P};
use super::super::*;
use crate::geo2d::Loop;

/// The wire's offset from the middle of the 10 x 10 opening.
const H: f64 = 5.0 - K;

fn turn(x: f64, y: f64, deg: f64) -> Point2 {
    let a = deg.to_radians();
    Point2::new(x * a.cos() - y * a.sin(), x * a.sin() + y * a.cos())
}

fn turned(r: &Region, deg: f64) -> Region {
    let loops = r.loops().iter()
        .map(|l| Loop::new(l.points().iter().map(|p| turn(p.x, p.y, deg)).collect()).expect("loop"))
        .collect();
    Region::new(loops).expect("region")
}

fn turned_pts(pts: &[(f64, f64)], deg: f64) -> Vec<(f64, f64)> {
    pts.iter().map(|&(x, y)| turn(x, y, deg)).map(|p| (p.x, p.y)).collect()
}

/// The turned angles of each row (degrees).
fn angles() -> impl Iterator<Item = f64> {
    (0..45).map(|i| f64::from(i) * 4.0 + 1.0)
}

/// The tabbed die cut of the 10 x 10 opening, its one tab (Y-1..1) on the
/// side `s` (-1 left, 1 right), the whole job turned by `deg`.
fn die(part: &Region, stock: &Region, s: f64, deg: f64) -> WireVerdict {
    die_after(part, stock, s, deg, false)
}

/// [`die`]; `after`: the sections as `cut_sections` leaves them after an
/// earlier cut that took nothing here (#8510).
fn die_after(part: &Region, stock: &Region, s: f64, deg: f64, after: bool) -> WireVerdict {
    let main = [(-s * H, 0.0), (-s * H, H), (s * H, H), (s * H, 1.0), (s * H, H), (-s * H, H), (-s * H, -H), (s * H, -H), (s * H, -1.0)];
    let mut pts = turned_pts(&main, deg);
    pts.extend(turned_pts(&[(s * H, 1.0)], deg));
    let start = Point2::new(0.0, 0.0);
    let tp = walk(start, &pts);
    let (part, stock) = (turned(part, deg), turned(stock, deg));
    let material = after.then(|| part.union(&stock).expect("union"));
    let removed = after.then(Region::empty);
    let sections = [0.001, 6.0].iter()
        .map(|&z| WireSection { z, part: part.clone(), stock: Some(stock.clone()), material: material.clone(), removed: removed.clone() })
        .collect();
    judge(&WireJob {
        path: &tp,
        kerf_offset: K,
        skim_offsets: Vec::new(),
        side: CutSide::Die,
        start: Some(start),
        sections,
        cutoff_from: Some(main.len()),
        capture: false,
        taper: false,
        burnout: false,
        verify_tol: 0.0,
        taper_chord: false,
    })
}

fn assert_split(v: &WireVerdict, case: &str) {
    assert!(!v.held && matches!(v.findings[..], [WireFinding::HeldByCutOffSteel { .. }]), "{case}: {v:?}");
}

fn assert_loose(v: &WireVerdict, case: &str) {
    assert!(!v.held && matches!(v.findings[..], [WireFinding::TabsDoNotHold { .. }]), "{case}: {v:?}");
}

fn assert_held(v: &WireVerdict, case: &str) {
    assert!(v.held && v.findings.is_empty() && v.slugs.len() == 1, "{case}: {v:?}");
}

/// The matrix of #9035: a 10 x 10 opening on a bar 9.4 to 9.98 mm wide. The
/// kerf cuts the bar in two at each angle. The model as drawn and the model
/// clipped to the bar give the same hold verdict. Before, 417 of the 1080
/// cuts held with the model as drawn, and 0 with the clipped one.
#[test]
fn an_opening_wider_than_the_stock_is_judged_as_its_clip() {
    for half in [4.7, 4.8, 4.9, 4.95, 4.975, 4.99] {
        for x0 in [-15.0, -7.0] {
            let stock = rect(x0, -half, 20.0, half);
            let clip = square(5.0).intersect(&stock).expect("clip");
            for s in [-1.0, 1.0] {
                for deg in angles() {
                    let case = format!("half-width {half}, left end X{x0}, tab side {s}, turned by {deg}");
                    assert_split(&die(&square(5.0), &stock, s, deg), &format!("{case}, as drawn"));
                    // The clipped model's own edge lies in the kerf band: the
                    // kerf law can name it too. The hold verdict is the same.
                    let v = die(&clip, &stock, s, deg);
                    let split = v.findings.iter().any(|f| matches!(f, WireFinding::HeldByCutOffSteel { .. }));
                    assert!(!v.held && split, "{case}, clipped: {v:?}");
                }
            }
        }
    }
}

/// An opening model that reaches past the kerf too (a cut that leaves
/// stock on the wall): the void between the kerf and the model's edge is
/// not steel that joins the two ends. Before, each of these cuts held. An
/// earlier wire cut on the plate changes nothing: the material that it
/// leaves (#8510) has the void in it too.
#[test]
fn a_void_past_the_kerf_joins_nothing() {
    let stock = rect(-15.0, -4.9, 20.0, 4.9);
    for more in [0.001, 0.01, 0.05] {
        for deg in angles() {
            for after in [false, true] {
                let v = die_after(&square(5.0 + more), &stock, -1.0, deg, after);
                assert_split(&v, &format!("model {more} past the kerf, turned by {deg}, after an earlier cut: {after}"));
            }
        }
    }
}

/// A bar whose edge is exactly where the kerf ends: no steel is left
/// there, on a die cut and on a punch cut. Before, the rounding left a
/// strip that held 124 of 180 die cuts and 18 of 45 punch cuts.
#[test]
fn a_kerf_that_ends_on_the_stock_edge_leaves_no_steel() {
    let main = [(-P, 3.0), (-P, 1.0), (-P, 3.0), (-P, P), (P, P), (P, -P), (-P, -P), (-P, -1.0)];
    for deg in angles() {
        for x0 in [-15.0, -7.0] {
            for s in [-1.0, 1.0] {
                let v = die(&square(5.0), &rect(x0, -5.0, 20.0, 5.0), s, deg);
                assert_split(&v, &format!("die, left end X{x0}, tab side {s}, turned by {deg}"));
            }
        }
        let start = turn(-8.0, 3.0, deg);
        let (part, bar) = (turned(&square(5.0), deg), turned(&rect(-15.0, -5.4, 20.0, 5.4), deg));
        let v = tabbed_punch((start.x, start.y), &turned_pts(&main, deg), &turned_pts(&[(-P, 1.0)], deg), &part, &bar);
        assert_split(&v, &format!("punch, turned by {deg}"));
    }
}

/// The good cuts stay good at each angle: an opening inside a wide plate,
/// and an opening that runs off one edge of a plate that stays in one
/// piece. With its tab on the open side that second cut holds nothing. A
/// cut beside the stock is still refused.
#[test]
fn an_opening_off_one_edge_of_a_whole_plate_still_holds() {
    let edge = rect(-15.0, -15.0, 4.9, 15.0);
    for deg in angles() {
        assert_held(&die(&square(5.0), &square(15.0), 1.0, deg), &format!("inside the plate, turned by {deg}"));
        assert_held(&die(&square(5.0), &edge, -1.0, deg), &format!("off one edge, turned by {deg}"));
        assert_loose(&die(&square(5.0), &edge, 1.0, deg), &format!("tab on the open side, turned by {deg}"));
    }
    assert_loose(&die(&square(5.0), &rect(20.0, -15.0, 40.0, 15.0), 1.0, 0.0), "beside the stock");
}
