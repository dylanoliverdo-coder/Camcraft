//! #7026: the seam of a closed ring inside a corner arc run. Provenance:
//! analytic fixtures - a 44 x 20 rectangle grown by a 6 mm cutter radius,
//! its corners cut into chords whose vertices lie on the true circle.

use super::*;
use crate::machining2d::arcs::fit_arcs_sided;

const R: f64 = 6.0;
const TOL: f64 = 0.01;
/// Chords per quarter corner: a 6.43 degree chord, sagitta 0.0094 mm (under `TOL`).
const K: usize = 14;
/// A climb outside ring walks clockwise: the air is left of travel.
const AIR_LEFT: Option<bool> = Some(true);

/// The vertices of corner `c` from angle `a0` a quarter turn clockwise, both ends included.
fn corner(c: Point2, a0: f64) -> Vec<Point2> {
    (0..=K)
        .map(|i| {
            let a = a0 - std::f64::consts::FRAC_PI_2 * i as f64 / K as f64;
            Point2::new(c.x + R * a.cos(), c.y + R * a.sin())
        })
        .collect()
}

/// The grown ring, clockwise, without its closing vertex; the corner at
/// (44, 0) is last, so `ring()[len - 2]` is the vertex one chord before (44, -6).
fn ring() -> Vec<Point2> {
    use std::f64::consts::{FRAC_PI_2, PI};
    let mut v = corner(Point2::new(0.0, 0.0), -FRAC_PI_2); // (0,-6) .. (-6,0)
    v.extend(corner(Point2::new(0.0, 20.0), PI)); // (-6,20) .. (0,26)
    v.extend(corner(Point2::new(44.0, 20.0), FRAC_PI_2)); // (44,26) .. (50,20)
    v.extend(corner(Point2::new(44.0, 0.0), 0.0)); // (50,0) .. (44,-6)
    v
}

/// `pts` as a closed walk from vertex `s`: the seam repeated at the end.
fn from(pts: &[Point2], s: usize) -> Vec<Point2> {
    let n = pts.len();
    (0..=n).map(|k| pts[(s + k) % n]).collect()
}

/// How far a straight chord from `a` to `b` comes inside the circle of
/// radius `R` about `c`: `R` less the distance of `c` to the chord.
fn sink(a: Point2, b: Point2, c: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let t = (((c.x - a.x) * dx + (c.y - a.y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    R - (c.x - a.x - dx * t).hypot(c.y - a.y - dy * t)
}

#[test]
fn a_seam_one_chord_before_a_corner_arc_ends_cuts_that_chord_as_the_arc() {
    let pts = ring();
    let seam = pts.len() - 2;
    let poly = from(&pts, seam);
    let fit = fit_arcs_sided(&poly, TOL, AIR_LEFT);
    // The defect: the fit leaves the corner's last chord a line, 9.4 um inside the circle.
    let c = Point2::new(44.0, 0.0);
    assert!(dist(poly[1], Point2::new(44.0, -6.0)) < 1e-9);
    assert_eq!(fit[0], Seg::Line(vec![poly[1]]));
    let before = sink(poly[0], poly[1], c);
    assert!((before - 0.009_438).abs() < 1e-5, "the old chord sank {before}");
    let walk = wrap_seam(&poly, fit.clone(), TOL, AIR_LEFT);
    let Seg::Arc { center, ccw, to } = walk[0] else {
        panic!("the seam's first move is an arc: {:?}", walk[0]);
    };
    assert!(dist(center, c) < 1e-6, "the arc keeps the corner's circle: {center:?}");
    assert!(!ccw, "the arc runs clockwise with the ring");
    assert_eq!(to, poly[1]);
    assert!((dist(poly[0], center) - R).abs() < 1e-6, "the arc stands on the circle, it sinks nothing");
    assert_eq!(&walk[1..], &fit[1..], "the rest of the walk is unchanged");
}

#[test]
fn a_seam_at_the_end_of_a_corner_arc_keeps_its_straight_first_move() {
    // Hostile: the first chord is the straight wall; no circle holds it.
    let pts = ring();
    let poly = from(&pts, pts.len() - 1);
    let fit = fit_arcs_sided(&poly, TOL, AIR_LEFT);
    assert!(dist(poly[1], Point2::new(0.0, -6.0)) < 1e-9);
    assert_eq!(fit[0], Seg::Line(vec![poly[1]]));
    assert_eq!(wrap_seam(&poly, fit.clone(), TOL, AIR_LEFT), fit);
}

#[test]
fn a_first_vertex_off_the_corner_circle_stays_a_chord() {
    // Hostile: the vertex after the seam stands 0.02 mm off the circle,
    // toward the part and toward the air; an arc there would lie about
    // a vertex the plan verified, so both stay chords.
    for off in [-0.02, 0.02] {
        let mut pts = ring();
        let n = pts.len();
        let c = Point2::new(44.0, 0.0);
        pts[n - 1] = Point2::new(44.0, -R - off);
        let poly = from(&pts, n - 2);
        let fit = fit_arcs_sided(&poly, TOL, AIR_LEFT);
        assert!(matches!(fit[0], Seg::Line(_)), "off {off}: {:?}", fit[0]);
        let walk = wrap_seam(&poly, fit.clone(), TOL, AIR_LEFT);
        assert_eq!(walk, fit, "off {off}: the chord stays, {:.4} mm inside", sink(poly[0], poly[1], c));
    }
}

#[test]
fn an_open_keep_is_unchanged() {
    // A tab window's keep is not a closed ring: its first chord is the
    // keep's own, also when the keep stops 1 um short of its start on
    // the same circle (a closed ring would wrap here, see the first test).
    let pts = ring();
    let mut poly = from(&pts, pts.len() - 2);
    let c = Point2::new(44.0, 0.0);
    let last = poly.len() - 1;
    let a = (poly[last].y - c.y).atan2(poly[last].x - c.x) + 1e-3 / R;
    poly[last] = Point2::new(c.x + R * a.cos(), c.y + R * a.sin());
    let fit = fit_arcs_sided(&poly, TOL, AIR_LEFT);
    assert!(matches!(fit.last(), Some(Seg::Arc { .. })) && matches!(fit[0], Seg::Line(_)), "{fit:?}");
    assert_eq!(wrap_seam(&poly, fit.clone(), TOL, AIR_LEFT), fit);
}

#[test]
fn the_sweep_reads_the_arc_sense() {
    let (o, a, b) = (Point2::new(0.0, 0.0), Point2::new(1.0, 0.0), Point2::new(0.0, 1.0));
    assert!((sweep(a, b, o, true) - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    assert!((sweep(a, b, o, false) - 3.0 * std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    assert_eq!(sweep(a, a, o, true), 0.0);
}

/// The new arc at the walk's head (`front`) or tail stands with both ends
/// on its own circle: from `a` to the arc's `to`.
fn ends_on_circle(a: Point2, seg: &Seg) -> bool {
    let Seg::Arc { center, to, .. } = seg else {
        return false;
    };
    (dist(a, *center) - dist(*to, *center)).abs() <= ON_CIRCLE
}

#[test]
fn a_seam_one_chord_after_a_corner_arc_starts_cuts_that_chord_as_the_arc() {
    // The tail side: the corner at (44, 0) starts at (50, 0); the seam is
    // its first chord's end, so the walk ends on that one chord.
    let pts = ring();
    let s = 3 * (K + 1) + 1;
    assert!(dist(pts[s - 1], Point2::new(50.0, 0.0)) < 1e-9);
    let poly = from(&pts, s);
    let fit = fit_arcs_sided(&poly, TOL, AIR_LEFT);
    let last = fit.len() - 1;
    assert_eq!(fit[last], Seg::Line(vec![poly[poly.len() - 1]]), "the defect: the tail is a chord");
    assert!(matches!(fit[0], Seg::Arc { .. }));
    let walk = wrap_seam(&poly, fit.clone(), TOL, AIR_LEFT);
    let Seg::Arc { center, ccw, to } = walk[last] else {
        panic!("the seam's last move is an arc: {:?}", walk[last]);
    };
    assert!(dist(center, Point2::new(44.0, 0.0)) < 1e-6, "{center:?}");
    assert!(!ccw);
    assert_eq!(to, poly[0]);
    assert!(ends_on_circle(poly[poly.len() - 2], &walk[last]));
    assert_eq!(&walk[..last], &fit[..last], "the rest of the walk is unchanged");
}

#[test]
fn a_seam_inside_a_two_chord_corner_cuts_both_chords_as_arcs() {
    // Both sides: a corner of two chords of 6 degrees each (sagitta
    // 0.0082 mm, under `TOL`), the seam on its middle vertex. Neither side
    // alone is a window the fit can read.
    use std::f64::consts::FRAC_PI_4;
    let step = 6f64.to_radians();
    let mut pts = ring();
    let n = pts.len();
    let c = Point2::new(44.0, 0.0);
    pts.truncate(n - (K + 1));
    pts.extend((0..=2).map(|i| {
        let a = -FRAC_PI_4 + step * (1.0 - i as f64);
        Point2::new(c.x + R * a.cos(), c.y + R * a.sin())
    }));
    let s = pts.len() - 2;
    let poly = from(&pts, s);
    let fit = fit_arcs_sided(&poly, TOL, AIR_LEFT);
    let last = fit.len() - 1;
    assert!(matches!(fit[0], Seg::Line(_)) && matches!(fit[last], Seg::Line(_)), "{fit:?}");
    let walk = wrap_seam(&poly, fit.clone(), TOL, AIR_LEFT);
    assert_eq!(walk.len(), fit.len());
    for (k, from_pt) in [(0, poly[0]), (last, poly[poly.len() - 2])] {
        let Seg::Arc { center, .. } = walk[k] else {
            panic!("move {k} is an arc: {:?}", walk[k]);
        };
        assert!(dist(center, c) < 1e-6, "move {k}: {center:?}");
        assert!(ends_on_circle(from_pt, &walk[k]), "move {k}");
    }
}

#[test]
fn a_coarse_fit_keeps_both_ends_of_the_seam_arc_on_its_circle() {
    // Hostile: vertices off the true circle by up to 4 um each way, and a
    // coarse tolerance. The window's circle then misses some vertices; the
    // new arc still takes a centre with both of its ends on its circle.
    let tol = 0.1;
    let c = Point2::new(44.0, 0.0);
    let mut pts = ring();
    let n = pts.len();
    for (k, p) in pts.iter_mut().enumerate().skip(n - (K + 1)) {
        let off = if k % 2 == 0 { 0.004 } else { -0.004 };
        let a = (p.y - c.y).atan2(p.x - c.x);
        *p = Point2::new(c.x + (R + off) * a.cos(), c.y + (R + off) * a.sin());
    }
    let mut wrapped = 0;
    for s in [n - 2, n - 3, 3 * (K + 1) + 1, 3 * (K + 1) + 2] {
        let poly = from(&pts, s);
        let fit = fit_arcs_sided(&poly, tol, AIR_LEFT);
        let walk = wrap_seam(&poly, fit.clone(), tol, AIR_LEFT);
        if walk[0] != fit[0] {
            assert!(ends_on_circle(poly[0], &walk[0]), "seam {s}: {:?}", walk[0]);
            wrapped += 1;
        }
        let (lw, lf) = (walk.len() - 1, fit.len() - 1);
        if walk[lw] != fit[lf] {
            let start = match &walk[lw - 1] {
                Seg::Line(v) => *v.last().unwrap(),
                Seg::Arc { to, .. } => *to,
            };
            assert!(ends_on_circle(start, &walk[lw]), "seam {s}: {:?}", walk[lw]);
            wrapped += 1;
        }
    }
    assert!(wrapped > 0, "no seam was wrapped: the check above read nothing");
}

/// `n + 1` points on the circle of radius `R` about the origin, clockwise
/// from angle 0 over `span` radians.
fn arc_pts(span: f64, n: usize) -> Vec<Point2> {
    (0..=n)
        .map(|i| {
            let a = -span * i as f64 / n as f64;
            Point2::new(R * a.cos(), R * a.sin())
        })
        .collect()
}

#[test]
fn a_piece_takes_the_short_way_in_the_ring_sense_only() {
    // The sweep guard: a piece of a quarter turn in the ring's sense
    // holds; the same chords read in the other sense (the long way
    // round) and a piece of three quarters of a turn do not.
    let o = Point2::new(0.0, 0.0);
    let quarter = arc_pts(std::f64::consts::FRAC_PI_2, 6);
    let c = piece(&quarter, o, false, TOL, AIR_LEFT).expect("a quarter turn clockwise holds");
    assert!(dist(c, o) < 1e-9);
    assert_eq!(piece(&quarter, o, true, TOL, None), None, "the other sense is the long way");
    let most = arc_pts(1.5 * std::f64::consts::PI, 18);
    assert_eq!(piece(&most, o, false, TOL, AIR_LEFT), None, "a piece stays under half a turn");
    assert_eq!(piece(&most, o, false, TOL, None), None);
}

#[test]
fn a_piece_keeps_its_centre_on_the_window_circle() {
    // Hostile: a window centre 0.05 mm off the piece's own circle is more
    // than the tolerance allows; the chords stay.
    let quarter = arc_pts(std::f64::consts::FRAC_PI_2, 6);
    let off = Point2::new(0.05, 0.05);
    assert_eq!(piece(&quarter, off, false, TOL, AIR_LEFT), None);
    assert_eq!(piece(&quarter, off, false, TOL, None), None);
}

/// The three vertices of a two-chord seam arc on the circle of radius `R`
/// about the origin, clockwise from 0 to -4 degrees, the middle one `off`
/// mm off the circle (positive: toward the air of an outside corner).
fn two_chords(off: f64) -> [Point2; 3] {
    let at = |deg: f64, rad: f64| {
        let a = deg.to_radians();
        Point2::new(rad * a.cos(), rad * a.sin())
    };
    [at(0.0, R), at(-2.0, R + off), at(-4.0, R)]
}

#[test]
fn a_seam_arc_over_two_chords_keeps_its_middle_vertex_on_the_air_side() {
    // The middle vertex 0.004 mm toward the part (inside the vertex share
    // of `TOL`, past ARC_SIDE_SLACK): the arc holds, on the corner's
    // circle, and its circle keeps that vertex inside it - the arc passes
    // on the air side of the vertex, never between the vertex and the wall.
    let run = two_chords(-0.004);
    let o = Point2::new(0.0, 0.0);
    let cc = piece(&run, o, false, TOL, AIR_LEFT).expect("the arc holds");
    let r = dist(run[0], cc);
    assert!(dist(run[1], cc) <= r + 1e-9, "the middle vertex is on the air side: {} > {r}", dist(run[1], cc));
    assert!(dist(cc, o) <= TOL, "{cc:?}");
}

#[test]
fn a_seam_arc_never_passes_between_a_vertex_and_the_wall() {
    // Hostile: the middle vertex 0.004 mm toward the air. An arc on the
    // corner's circle would pass 0.004 mm inside that vertex, toward the
    // part. The arc's circle must hold the vertex, or no arc is made.
    let run = two_chords(0.004);
    if let Some(cc) = piece(&run, Point2::new(0.0, 0.0), false, TOL, AIR_LEFT) {
        let r = dist(run[0], cc);
        assert!(dist(run[1], cc) <= r + 1e-9, "the arc passes inside the vertex: {} > {r}", dist(run[1], cc));
    }
}
