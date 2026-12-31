//! Pins for `rho_expanded` over the undercut heads (#1444 x #2055), and for the short
//! form of the depth search (#9421).
//! Provenance: our own brute-force Minkowski check; no vendor material.

use super::{Body, over_3d, pen, pen_3d, pen_over, rho_expanded};
use crate::verify::probe::{Atom, Prof};

/// The grown radius at `w` of `head` stretched up by `lift`, by brute
/// force over the stretch and the height.
fn brute(head: &Atom, lift: f64, w: f64, m: f64) -> f64 {
    let mut best: f64 = 0.0;
    for i in 0..=200 {
        let t = lift * i as f64 / 200.0;
        // The height level with `w` itself (the only one when m = 0).
        if (head.z0..=head.z1).contains(&(w - t)) {
            best = best.max(head.rho(w - t) + m);
        }
        for j in 0..=400 {
            let z = head.z0 + (head.z1 - head.z0) * j as f64 / 400.0;
            let dz = w - (z + t);
            if dz.abs() <= m {
                best = best.max(head.rho(z) + (m * m - dz * dz).sqrt());
            }
        }
    }
    best
}

fn never_below_the_solid(head: Atom) -> f64 {
    let mut worst_over: f64 = 0.0;
    for lift in [0.0, 1.5, 6.0] {
        for m in [0.0, 0.5, 2.0] {
            let swept = Atom { z0: head.z0, z1: head.z1 + lift, ..head };
            for k in 0..=80 {
                let w = head.z0 - m - 0.5 + (head.z1 + lift - head.z0 + 2.0 * m + 1.0) * k as f64 / 80.0;
                let got = rho_expanded(&swept, w, m);
                let want = brute(&head, lift, w, m);
                assert!(got >= want - 1e-3, "{:?} lift {lift} m {m} w {w}: {got} < {want}", head.prof);
                worst_over = worst_over.max(got - want);
            }
        }
    }
    worst_over
}

#[test]
fn a_lifted_dovetail_head_is_never_grown_smaller_than_its_solid() {
    let head = Atom { z0: 0.0, z1: 4.0, prof: Prof::Dove { r: 8.0, k: 0.577 }, cap: true, seat: false };
    never_below_the_solid(head);
}

#[test]
fn a_lifted_dovetail_corner_zone_is_never_grown_smaller_than_its_solid() {
    let head = Atom { z0: 0.0, z1: 4.5, prof: Prof::Zone { rc: 6.525, sc: 3.0, rad: 3.0 }, cap: false, seat: false };
    never_below_the_solid(head);
}

#[test]
fn a_lifted_lollipop_ball_is_never_grown_smaller_than_its_solid() {
    // Main's law reads the ball as its circumscribed cylinder: it may
    // over-report the keep-out, never under-report it.
    let head = Atom { z0: 0.0, z1: 6.0, prof: Prof::Ball(3.0), cap: false, seat: false };
    never_below_the_solid(head);
}

/// The search that ends at the first depth over the allowance gives the answer of the whole search, and the same
/// depth where that is not over it.
#[test]
fn the_short_search_gives_the_answer_of_the_whole_one() {
    let heads = [
        Atom { z0: 0.0, z1: 5.0, prof: Prof::Ball(5.0), cap: false, seat: false },
        Atom { z0: 0.0, z1: 20.0, prof: Prof::Bull { flat: 3.0, cr: 2.0 }, cap: false, seat: false },
        Atom { z0: 0.0, z1: 12.0, prof: Prof::Cone { k: 0.6, r: 6.0 }, cap: false, seat: false },
    ];
    let (mut pts, mut over, mut under) = (Vec::new(), 0, 0);
    for head in heads {
        for n in 0..4000_u32 {
            let at = |k: u32, span: f64| span * (f64::from((n * 7919 + k * 104_729) % 10_007) / 10_007.0 - 0.5);
            let edge = [[at(1, 16.0), at(2, 16.0), at(3, 16.0) + 4.0], [at(4, 16.0), at(5, 16.0), at(6, 16.0) + 4.0]];
            let way = if n % 5 == 0 { [0.0; 3] } else { [at(7, 30.0), at(8, 30.0), at(9, 10.0)] };
            let (b, allow) = (Body::from_edge(&edge, way), [0.0, 0.01, 0.5][n as usize % 3]);
            let (whole, short) = (pen(&b, &head, allow, allow, 0.0, &mut pts), pen_over(&b, &head, allow, allow, &mut pts));
            assert_eq!(short > allow, whole > allow, "{:?} {edge:?} {way:?}: {short} for {whole}", head.prof);
            assert!(whole > allow || short == whole, "{:?} {edge:?} {way:?}: {short} for {whole}", head.prof);
            let whole = pen_3d(&b, &head, 1.0, allow, &mut pts) > allow;
            assert_eq!(over_3d(&b, &head, 1.0, allow, &mut pts), whole, "{:?} {edge:?} {way:?}", head.prof);
            *(if whole { &mut over } else { &mut under }) += 1;
        }
    }
    assert!(over > 1000 && under > 1000, "{over} over, {under} under");
}
