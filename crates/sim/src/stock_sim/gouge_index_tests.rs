//! #7090: the indexed gouge walk gives the exact check's answer. Seeded
//! models and paths (height fields, triangle soups with slivers, flat
//! plates ridden at exact contact, XY arcs with a wide chord tolerance)
//! compare three readings: the indexed walk, the unpruned walk of before
//! #7090, and every facet against every segment. Our own fixtures.

use super::super::scan::center_segments_tagged;
use super::*;
use crate::cl::{Move, MoveKind};

/// xorshift64*: a seeded, dependency-free sequence.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }
}

const BIG: GougeBudget = GougeBudget { exact: usize::MAX, tests: usize::MAX };

/// `envelope_scan_lift`'s lattice for `facets` and `r`.
fn lattice(facets: &[Triangle], r: f64) -> GougeLattice {
    let (mut bx0, mut by0, mut bx1, mut by1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for v in facets.iter().flat_map(|t| [t.a, t.b, t.c]) {
        (bx0, bx1, by0, by1) = (bx0.min(v.x), bx1.max(v.x), by0.min(v.y), by1.max(v.y));
    }
    let cell = (r * 0.125).max(1e-4).max((bx1 - bx0) / 1023.0).max((by1 - by0) / 1023.0);
    let margin = r + cell;
    let nx = (((bx1 - bx0 + 2.0 * margin) / cell).ceil() as usize).max(1);
    let ny = (((by1 - by0 + 2.0 * margin) / cell).ceil() as usize).max(1);
    GougeLattice { x0: bx0 - margin, y0: by0 - margin, cell, nx, ny }
}

/// Every facet against every segment, by the scan's own distance rule.
fn all_pairs(facets: &[Triangle], segs: &[(Point3, Point3)], arcs: &[Option<ScanArc>], r: f64) -> (f64, Vec<Vec<f64>>) {
    let mut best = 0.0f64;
    let mut devs = vec![vec![f64::NEG_INFINITY; facets.len()]; segs.len()];
    for (si, (sa, sb)) in segs.iter().enumerate() {
        let arc = arcs.get(si).copied().flatten();
        let bulge = arc.map_or(0.0, |a| a.bulge());
        for (fi, t) in facets.iter().enumerate() {
            let dc = dist_seg_tri(*sa, *sb, t);
            let d = match arc {
                Some(a) if dc - bulge < r => a.dist_tri(t),
                _ => dc,
            };
            devs[si][fi] = r - d;
            best = best.max(r - d);
        }
    }
    (best.max(0.0), devs)
}

/// The three readings agree; returns the indexed and unpruned work.
fn agree(facets: &[Triangle], moves: &[Move], r: f64, chord_tol: f64) -> (GougeWork, GougeWork) {
    let (segs, arcs, _) = center_segments_tagged(moves, r, chord_tol);
    let lat = lattice(facets, r);
    let fast = facet_gouge_within(facets, &segs, &arcs, r, lat, BIG, true);
    let slow = facet_gouge_within(facets, &segs, &arcs, r, lat, BIG, false);
    let (Ok((g, at, work)), Ok((g0, at0, work0))) = (fast, slow) else {
        panic!("an unbounded budget never refuses");
    };
    assert_eq!((g.to_bits(), at.x.to_bits(), at.y.to_bits()), (g0.to_bits(), at0.x.to_bits(), at0.y.to_bits()), "indexed {g} at {at:?}, unpruned {g0} at {at0:?}");
    let (gp, devs) = all_pairs(facets, &segs, &arcs, r);
    assert_eq!(g.to_bits(), gp.to_bits(), "indexed {g}, all pairs {gp}");
    if g > 0.0 {
        let witness = facets.iter().enumerate().any(|(fi, t)| {
            let c = ((t.a.x + t.b.x + t.c.x) / 3.0, (t.a.y + t.b.y + t.c.y) / 3.0);
            c == (at.x, at.y) && devs.iter().any(|row| row[fi] == g)
        });
        assert!(witness, "`at` names a facet that stands {g} deep");
    }
    (work, work0)
}

fn tri(a: (f64, f64, f64), b: (f64, f64, f64), c: (f64, f64, f64)) -> Triangle {
    Triangle::new(Point3::new(a.0, a.1, a.2), Point3::new(b.0, b.1, b.2), Point3::new(c.0, c.1, c.2))
}

/// A square grid of `n` x `n` cells over `side` mm, heights from `z`.
fn grid(n: usize, side: f64, z: &dyn Fn(usize, usize) -> f64) -> Vec<Triangle> {
    let s = side / n as f64;
    let p = |i: usize, j: usize| (s * i as f64, s * j as f64, z(i, j));
    let mut f = Vec::new();
    for i in 0..n {
        for j in 0..n {
            f.push(tri(p(i, j), p(i + 1, j), p(i + 1, j + 1)));
            f.push(tri(p(i, j), p(i + 1, j + 1), p(i, j + 1)));
        }
    }
    f
}

fn feed(a: (f64, f64, f64), b: (f64, f64, f64)) -> Move {
    Move::new(MoveKind::Feed, Point3::new(a.0, a.1, a.2), Point3::new(b.0, b.1, b.2), Some(1000.0))
}

/// A random path over the `side` square: feeds and XY arcs, tips around `z`.
///
/// With `ramps`, an arc ends on another radius than it starts on (a radius
/// ramp); without, only an arc whose ends sit on one circle stays.
fn path(rng: &mut Rng, side: f64, z: (f64, f64), n: usize, ramps: bool) -> Vec<Move> {
    let mut moves = Vec::new();
    let mut p = (rng.range(0.0, side), rng.range(0.0, side), rng.range(z.0, z.1));
    for _ in 0..n {
        if rng.next() < 0.35 {
            let (rad, b0) = (rng.range(0.5, side / 3.0), rng.range(0.0, std::f64::consts::TAU));
            let sweep = rng.range(0.2, 4.0) * if rng.next() < 0.5 { 1.0 } else { -1.0 };
            let c = (p.0 - rad * b0.cos(), p.1 - rad * b0.sin());
            // With `ramps` the end sits on another radius: a real ramp.
            let rq = if ramps { rad * rng.range(0.6, 1.4) } else { rad };
            let q = (c.0 + rq * (b0 + sweep).cos(), c.1 + rq * (b0 + sweep).sin(), rng.range(z.0, z.1));
            let m = feed(p, q).with_arc(crate::geo2d::Point2::new(c.0, c.1), sweep > 0.0);
            // The door snaps the centre to the micron lattice; without
            // `ramps`, keep the move only when its ends still sit on the
            // circle. With `ramps`, the end radii may differ (a ramp).
            let arc_c = m.arc.map(|a| a.center);
            let one_circle = |a: crate::geo2d::Point2| ((p.0 - a.x).hypot(p.1 - a.y) - (q.0 - a.x).hypot(q.1 - a.y)).abs() < 1e-5;
            if arc_c.is_some_and(|a| ramps || one_circle(a)) {
                moves.push(m);
                p = q;
            }
        } else {
            let q = (rng.range(0.0, side), rng.range(0.0, side), rng.range(z.0, z.1));
            moves.push(feed(p, q));
            p = q;
        }
    }
    moves
}

#[test]
fn the_indexed_walk_equals_the_exact_check_on_seeded_cases() {
    let (mut gouging, mut ramp_gap) = (0, 0.0f64);
    for seed in 1..=240u64 {
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ seed.wrapping_mul(0xD1B5_4A32_D192_ED03));
        let side = rng.range(4.0, 20.0);
        let r = rng.range(0.3, 3.0);
        let chord_tol = if rng.next() < 0.5 { 1e-3 } else { 0.3 };
        let facets = match seed % 3 {
            0 => {
                let n = 2 + (rng.next() * 14.0) as usize;
                let h: Vec<f64> = (0..(n + 1) * (n + 1)).map(|_| rng.range(0.0, 2.0)).collect();
                grid(n, side, &|i, j| h[i + j * (n + 1)])
            }
            1 => (0..40)
                .map(|_| {
                    let a = (rng.range(0.0, side), rng.range(0.0, side), rng.range(-1.0, 2.0));
                    // Every fifth is a sliver: its third vertex near the first edge.
                    let b = (rng.range(0.0, side), rng.range(0.0, side), rng.range(-1.0, 2.0));
                    let c = if rng.next() < 0.2 {
                        let t = rng.next();
                        (a.0 + (b.0 - a.0) * t + 1e-9, a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t)
                    } else {
                        (rng.range(0.0, side), rng.range(0.0, side), rng.range(-1.0, 2.0))
                    };
                    tri(a, b, c)
                })
                .collect(),
            _ => grid(1 + (rng.next() * 20.0) as usize, side, &|_, _| 0.0),
        };
        // Plates are ridden at exact contact or a little under it: ties.
        let z = if seed % 3 == 2 { if rng.next() < 0.5 { (0.0, 0.0) } else { (-0.2, 0.0) } } else { (-1.0, 3.0) };
        let n = 3 + (rng.next() * 12.0) as usize;
        // Every fourth seed keeps ramp arcs (end radii differ, #7090 review).
        let ramps = seed % 4 == 1;
        let moves = path(&mut rng, side, z, n, ramps);
        for a in moves.iter().filter_map(|m| m.arc.map(|a| (m, a))).filter(|_| ramps) {
            let (m, c) = (a.0, a.1.center);
            ramp_gap = ramp_gap.max(((m.from.x - c.x).hypot(m.from.y - c.y) - (m.to.x - c.x).hypot(m.to.y - c.y)).abs());
        }
        let (segs, arcs, _) = center_segments_tagged(&moves, r, chord_tol);
        if facet_gouge_within(&facets, &segs, &arcs, r, lattice(&facets, r), BIG, true).is_ok_and(|g| g.0 > 0.0) {
            gouging += 1;
        }
        agree(&facets, &moves, r, chord_tol);
    }
    assert!(ramp_gap > 1e-3, "the ramp seeds must hold an arc whose end radii differ: {ramp_gap}");
    assert!(gouging > 60, "the seeds must hold real gouges, not only clean rides: {gouging}");
}

#[test]
fn a_dense_plate_ride_pays_few_exact_distances() {
    // 20 000 facets ridden at contact by a 3 mm ball: the unpruned walk
    // pays an exact distance for every facet in the band.
    let facets = grid(100, 20.0, &|_, _| 0.0);
    let moves: Vec<Move> = (0..40).map(|i| feed((2.0 + 0.1 * i as f64, 10.0, 0.0), (2.1 + 0.1 * i as f64, 10.0, 0.0))).collect();
    let (work, work0) = agree(&facets, &moves, 3.0, 1e-3);
    assert!(work.exact * 50 < work0.exact, "indexed {work:?}, unpruned {work0:?}");
}

#[test]
fn a_bound_keeps_its_margin_for_the_face_test_slop() {
    // The face test accepts a crossing 5e-10 (barycentric) outside the
    // big facet: distance 0 as computed, 5e-7 mm as true. A first segment
    // sets best to r - 2^-23, so a bound with no margin (5e-7 > 2^-23)
    // would skip the big facet and miss the computed full-depth reading.
    let r = 3.0;
    let h = 2f64.powi(-23);
    let delta = 5e-7;
    let facets = vec![
        tri((-101.0, 499.0, 4.0 - h), (-99.0, 499.0, 4.0 - h), (-100.0, 502.0, 4.0 - h)),
        tri((0.0, 0.0, 0.0), (1000.0, 0.0, 0.0), (0.0, 1000.0, 0.0)),
    ];
    let segs = [
        (Point3::new(-100.0, 500.0, 5.0), Point3::new(-100.0, 500.0, 4.0)),
        (Point3::new(500.0, -delta, 1.0), Point3::new(500.0, -delta, -1.0)),
    ];
    let lat = lattice(&facets, r);
    let fast = facet_gouge_within(&facets, &segs, &[], r, lat, BIG, true).map(|g| g.0);
    let slow = facet_gouge_within(&facets, &segs, &[], r, lat, BIG, false).map(|g| g.0);
    assert_eq!(slow.as_ref().ok(), Some(&r), "the exact check reads the slop crossing as full depth");
    assert_eq!(fast.ok(), slow.ok());
}

#[test]
fn the_budget_refuses_one_unit_past_the_work_done() {
    let facets = grid(30, 10.0, &|i, j| 0.05 * (i + j) as f64);
    let moves = vec![feed((1.0, 1.0, 0.5), (9.0, 8.0, 0.2)), feed((9.0, 8.0, 0.2), (2.0, 9.0, 1.5))];
    let (segs, arcs, _) = center_segments_tagged(&moves, 1.0, 1e-3);
    let lat = lattice(&facets, 1.0);
    let run = |budget| facet_gouge_within(&facets, &segs, &arcs, 1.0, lat, budget, true);
    let Ok((g, _, work)) = run(BIG) else { panic!("an unbounded budget never refuses") };
    assert!(g > 0.0 && work.exact > 0 && work.tests > work.exact, "{g} {work:?}");
    assert!(run(GougeBudget { exact: work.exact, tests: work.tests }).is_ok_and(|r| r.0 == g), "the exact work is within budget");
    let short_exact = run(GougeBudget { exact: work.exact - 1, tests: usize::MAX });
    assert!(matches!(&short_exact, Err(StockError::Invalid(m)) if m.contains("exact facet/path distances")), "{short_exact:?}");
    let short_tests = run(GougeBudget { exact: usize::MAX, tests: work.tests - 1 });
    assert!(matches!(&short_tests, Err(StockError::Invalid(m)) if m.contains("box tests")), "{short_tests:?}");
}

#[test]
fn a_sliver_gets_an_unbounded_box() {
    let sliver = tri((0.0, 0.0, 0.0), (10.0, 0.0, 0.0), (5.0, 1e-9, 0.0));
    let b = facet_box(&sliver);
    assert!(b.lo.iter().all(|v| *v == f64::NEG_INFINITY) && b.hi.iter().all(|v| *v == f64::INFINITY), "{b:?}");
    let plain = facet_box(&tri((0.0, 0.0, 0.0), (10.0, 0.0, 0.0), (5.0, 3.0, 1.0)));
    assert_eq!((plain.lo, plain.hi), ([0.0, 0.0, 0.0], [10.0, 3.0, 1.0]));
}

#[test]
fn an_arc_piece_box_grows_by_its_bulge() {
    // A level XY arc of radius 10 about the origin, swept from -0.5 to
    // +0.5 rad at a wide chord tolerance: its chords stand at x 8.78 or
    // more inside, the arc reaches x 10. A wall at x 10.9 stands 0.9 from
    // the 1 mm ball's arc (a 0.1 mm gouge) but more than 2 mm from every
    // chord's box: only the bulge-grown box keeps it in reach.
    let r = 1.0;
    let (a, b) = (-0.5f64, 0.5f64);
    let m = feed((10.0 * a.cos(), 10.0 * a.sin(), 0.0), (10.0 * b.cos(), 10.0 * b.sin(), 0.0))
        .with_arc(crate::geo2d::Point2::new(0.0, 0.0), true);
    let wall = vec![tri((10.9, -2.0, -5.0), (10.9, 2.0, -5.0), (10.9, 0.0, 5.0))];
    agree(&wall, &[m], r, 2.0);
    let (segs, arcs, _) = center_segments_tagged(&[m], r, 2.0);
    assert!(segs.iter().all(|(p, q)| p.x.max(q.x) < 10.9 - r - 1.0), "every chord stands well inside: {segs:?}");
    let g = facet_gouge_within(&wall, &segs, &arcs, r, lattice(&wall, r), BIG, true).map(|g| g.0);
    assert!(g.as_ref().is_ok_and(|g| (g - 0.1).abs() < 1e-6), "the arc's 0.1 mm gouge is measured: {g:?}");
}

#[test]
fn a_radius_ramp_arc_piece_keeps_its_wall_in_reach() {
    // Ball r = 1. An earlier feed leaves best = 0.001. Then G3 from
    // (10, 0) to (0, 11) about (0, 0): end radii 10 and 11, so the piece
    // stands on the circle of radius 11 and starts at (11, 0), past the
    // wall at x 10.9995. A fine chord tolerance makes the first chord
    // tiny: its box sits at x 10.0002, so a box built from the chord
    // alone skips the wall, yet the piece (one circle, radius 11) reads
    // about 1.0 mm there.
    let r = 1.0;
    let ramp = feed((10.0, 0.0, 0.0), (0.0, 11.0, 0.0)).with_arc(crate::geo2d::Point2::new(0.0, 0.0), true);
    // A feed far from the wall that sits 0.001 into a floor facet first.
    let floor = tri((-30.0, -30.0, -0.999), (-20.0, -30.0, -0.999), (-30.0, -20.0, -0.999));
    let first = feed((-28.0, -28.0, 0.0), (-27.0, -28.0, 0.0));
    let wall = tri((10.9995, -0.5, -5.0), (10.9995, 0.5, -5.0), (10.9995, 0.0, 5.0));
    let moves = [first, ramp];
    let facets = vec![floor, wall];
    agree(&facets, &moves, r, 1e-7);
    let (segs, arcs, _) = center_segments_tagged(&moves, r, 1e-7);
    let g = facet_gouge_within(&facets, &segs, &arcs, r, lattice(&facets, r), BIG, true).map(|g| g.0);
    assert!(g.as_ref().is_ok_and(|g| *g > 0.99), "the piece's gouge of about 1.0 mm is read: {g:?}");
}
