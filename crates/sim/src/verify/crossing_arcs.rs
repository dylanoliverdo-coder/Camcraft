//! Exact planar circular arc non-crossing guard for Law (a) (#5872):
//! two distinct constant-radius planar XY arcs in the same continuous planar
//! feed run whose true circles are wholly disjoint or internally/externally
//! tangent cannot cross transversely; any secant-chord crossing between them
//! is a polygonalization artifact near tangency (e.g. a tangent link arc
//! meeting its ring at tight stepover).
//!
//! Provenance: elementary Euclidean circle tangency; no vendor material
//! consulted.

use super::laws::CROSSING_TOUCH;
use crate::cl::{ArcPlane, Move, MoveKind, Toolpath};

/// Lattice rounding slack for exact-circle tangency checks (3 nm = 3 lattice
/// quanta): absorbs 1 nm snapping on endpoints and arc centers while still
/// rejecting any real transverse overlap (>= 4 nm).
const CIRCLE_TANGENT_EPS: f64 = 3e-6;

/// Assign each move a continuous planar-feed run id: two moves share a run iff
/// every move between them is a planar `Feed` at the same finite depth `z`
/// with continuous XY endpoints within [`CROSSING_TOUCH`].
///
/// Separate rapid-lifted passes (such as two distinct closed chamfer loops
/// touching at an internal tangency point) receive distinct run ids so Law (a)
/// keeps judging them by the chord predicate.
pub(super) fn planar_feed_runs(path: &Toolpath) -> Vec<usize> {
    let mut runs = Vec::with_capacity(path.moves.len());
    let mut run = 0usize;
    for (i, m) in path.moves.iter().enumerate() {
        let planar = m.kind == MoveKind::Feed && m.from.z.is_finite() && m.from.z == m.to.z;
        if i > 0 {
            let prev = &path.moves[i - 1];
            let prev_planar =
                prev.kind == MoveKind::Feed && prev.from.z.is_finite() && prev.from.z == prev.to.z;
            let linked = planar
                && prev_planar
                && prev.to.z == m.from.z
                && (prev.to.x - m.from.x).hypot(prev.to.y - m.from.y) <= CROSSING_TOUCH;
            if !linked {
                run += 1;
            }
        }
        runs.push(run);
    }
    runs
}

/// True when `a` and `b` are constant-radius planar XY circular arcs on two
/// strictly distinct circles (not coincident within `chord_tol`) whose true
/// circles are wholly disjoint or internally/externally tangent within lattice
/// rounding. Non-finite inputs, coincident circles, spirals, and descending
/// helices fail closed (`false`).
pub(super) fn planar_circles_non_crossing(a: &Move, b: &Move, chord_tol: f64) -> bool {
    if !(chord_tol.is_finite() && chord_tol >= 0.0) {
        return false;
    }
    if !(a.from.z.is_finite() && b.from.z.is_finite() && a.from.z == a.to.z && b.from.z == b.to.z) {
        return false;
    }
    let (Some(aa), Some(ab)) = (a.arc, b.arc) else {
        return false;
    };
    if aa.plane != ArcPlane::Xy || ab.plane != ArcPlane::Xy {
        return false;
    }
    let ra0 = (a.from.x - aa.center.x).hypot(a.from.y - aa.center.y);
    let ra1 = (a.to.x - aa.center.x).hypot(a.to.y - aa.center.y);
    let rb0 = (b.from.x - ab.center.x).hypot(b.from.y - ab.center.y);
    let rb1 = (b.to.x - ab.center.x).hypot(b.to.y - ab.center.y);
    let d = (aa.center.x - ab.center.x).hypot(aa.center.y - ab.center.y);
    if ![ra0, ra1, rb0, rb1, d].into_iter().all(f64::is_finite) {
        return false;
    }
    if (ra0 - ra1).abs() > CIRCLE_TANGENT_EPS || (rb0 - rb1).abs() > CIRCLE_TANGENT_EPS {
        return false;
    }
    let (ra_min, ra_max) = (ra0.min(ra1), ra0.max(ra1));
    let (rb_min, rb_max) = (rb0.min(rb1), rb0.max(rb1));
    if ra_min <= 0.0 || rb_min <= 0.0 || !(d + ra_max + rb_max).is_finite() {
        return false;
    }
    // Coincident or near-coincident circles (within `chord_tol`, such as a
    // lead-in/lead-out arc riding on the ring's own circle) must never be
    // acquitted as tangent non-crossing curves.
    let coinc_tol = chord_tol.max(CIRCLE_TANGENT_EPS);
    if d <= coinc_tol && ra_min <= rb_max + coinc_tol && rb_min <= ra_max + coinc_tol {
        return false;
    }
    d >= ra_max + rb_max - CIRCLE_TANGENT_EPS
        || d + ra_max <= rb_min + CIRCLE_TANGENT_EPS
        || d + rb_max <= ra_min + CIRCLE_TANGENT_EPS
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::ArcMove;
    use crate::geo2d::Point2;
    use crate::geometry::Point3;
    use crate::verify::crossing::{crossed_pairs, crossed_pairs_all};

    fn xy_arc(from: (f64, f64), to: (f64, f64), center: (f64, f64), ccw: bool) -> Move {
        Move {
            arc: Some(ArcMove {
                center: Point2::new(center.0, center.1),
                ccw,
                plane: ArcPlane::Xy,
            }),
            ..Move::new(
                MoveKind::Feed,
                Point3::new(from.0, from.1, 0.0),
                Point3::new(to.0, to.1, 0.0),
                Some(500.0),
            )
        }
    }

    /// #5872: exact internally tangent planar circular arcs in one continuous
    /// planar feed run must not produce a chord-secant false crossing, while a
    /// genuine overlap of 0.02 mm is still convicted in both grid and all-pairs.
    #[test]
    fn tangent_planar_circles_do_not_false_cross_but_overlapping_circles_do() {
        for (r1, r2) in [(5.0, 4.5), (10.0, 9.75), (100.0, 99.5)] {
            let cx = 0.5 * (r1 - r2);
            let path = Toolpath::new(vec![
                xy_arc((r1, 0.0), (-r1, 0.0), (0.0, 0.0), true),
                xy_arc((-r1, 0.0), (r1, 0.0), (0.0, 0.0), true),
                xy_arc((r1, 0.0), (-r2, 0.0), (cx, 0.0), true),
                xy_arc((-r2, 0.0), (r2, 0.0), (0.0, 0.0), true),
                xy_arc((r2, 0.0), (-r2, 0.0), (0.0, 0.0), true),
            ]);
            for tol in [0.01, 0.001] {
                assert_eq!(crossed_pairs(&path, tol), Vec::<[usize; 2]>::new(), "r1={r1} r2={r2} tol={tol}");
                assert_eq!(crossed_pairs_all(&path, tol), Vec::<[usize; 2]>::new(), "all r1={r1} r2={r2} tol={tol}");
            }
        }
        // Real transverse overlap: second circle extends 0.02 mm past first.
        let bad = Toolpath::new(vec![
            xy_arc((5.0, 0.0), (-5.0, 0.0), (0.0, 0.0), true),
            xy_arc((-5.0, 0.0), (5.02, 0.0), (0.01, 0.0), true),
            xy_arc((5.02, 0.0), (-4.5, 0.0), (0.26, 0.0), true),
        ]);
        assert!(crossed_pairs(&bad, 0.01).contains(&[0, 2]));
        assert_eq!(crossed_pairs(&bad, 0.01), crossed_pairs_all(&bad, 0.01));
    }

    /// #5872 quick-pass fix: the coincident-circle guard must be symmetric in
    /// `(a, b)` when snapped endpoint radii straddle `CIRCLE_TANGENT_EPS`, and
    /// near-coincident circles within `chord_tol` (e.g. a lead on a ring's own
    /// circle) must also return `false`, while distinct concentric rings stay
    /// non-crossing in either order.
    #[test]
    fn planar_circles_coincident_guard_is_symmetric() {
        let a = xy_arc((5.000_000, 0.0), (-5.000_002, 0.0), (0.0, 0.0), true);
        let b = xy_arc((4.999_998, 0.0), (-5.000_000, 0.0), (0.0, 0.0), true);
        for tol in [0.0, 0.01] {
            assert!(!planar_circles_non_crossing(&a, &b, tol));
            assert!(!planar_circles_non_crossing(&b, &a, tol));
        }

        // Near-coincident within chord_tol = 0.01 (d = 0.0014, r = 2.9986 vs 3.0).
        let ring = xy_arc((2.9986, 0.0), (-2.9986, 0.0), (0.0, 0.0), true);
        let lead = xy_arc((2.9986, 0.0), (-3.0014, 0.0), (-0.0014, 0.0), true);
        assert!(!planar_circles_non_crossing(&ring, &lead, 0.01));
        assert!(!planar_circles_non_crossing(&lead, &ring, 0.01));

        let outer = xy_arc((5.0, 0.0), (-5.0, 0.0), (0.0, 0.0), true);
        let inner = xy_arc((4.5, 0.0), (-4.5, 0.0), (0.0, 0.0), true);
        assert!(planar_circles_non_crossing(&outer, &inner, 0.01));
        assert!(planar_circles_non_crossing(&inner, &outer, 0.01));
    }

    /// Separate rapid-lifted passes that touch internally (e.g. two distinct
    /// closed chamfer loops) must NOT share a planar feed run and must still be
    /// judged by Law (a).
    #[test]
    fn rapid_separated_internally_tangent_circles_still_convict() {
        let (r1, r2) = (100.0, 99.75);
        let cx = r1 - r2;
        let path = Toolpath::new(vec![
            xy_arc((r1, 0.0), (cx - r2, 0.0), (cx, 0.0), true),
            xy_arc((cx - r2, 0.0), (r1, 0.0), (cx, 0.0), true),
            Move::new(MoveKind::Rapid, Point3::new(r1, 0.0, 0.0), Point3::new(r1, 0.0, 5.0), None),
            Move::new(MoveKind::Plunge, Point3::new(r1, 0.0, 5.0), Point3::new(r1, 0.0, 0.0), Some(100.0)),
            xy_arc((r1, 0.0), (-r1, 0.0), (0.0, 0.0), true),
            xy_arc((-r1, 0.0), (r1, 0.0), (0.0, 0.0), true),
        ]);
        let grid = crossed_pairs(&path, 0.01);
        assert!(!grid.is_empty(), "separate touching passes must still convict");
        assert_eq!(grid, crossed_pairs_all(&path, 0.01));
    }

    /// #5872 quick-pass fix (Prime Directive): non-finite coordinates, radii,
    /// chord tolerances, or overflowing sums must fail closed (`false`).
    #[test]
    fn planar_circles_rejects_non_finite_inputs() {
        let good = xy_arc((5.0, 0.0), (-5.0, 0.0), (0.0, 0.0), true);
        let inf_xy = xy_arc((f64::INFINITY, 0.0), (-5.0, 0.0), (0.0, 0.0), true);
        let inf_center = xy_arc((5.0, 0.0), (-5.0, 0.0), (f64::INFINITY, 0.0), true);
        let neg_inf = xy_arc((5.0, 0.0), (-5.0, 0.0), (f64::NEG_INFINITY, 0.0), true);
        let nan_xy = xy_arc((f64::NAN, 0.0), (-5.0, 0.0), (0.0, 0.0), true);
        let mut inf_z = good;
        inf_z.from.z = f64::INFINITY;
        inf_z.to.z = f64::INFINITY;

        for bad in [&inf_xy, &inf_center, &neg_inf, &nan_xy, &inf_z] {
            assert!(!planar_circles_non_crossing(&good, bad, 0.01));
            assert!(!planar_circles_non_crossing(bad, &good, 0.01));
            assert!(!planar_circles_non_crossing(bad, bad, 0.01));
        }
        let inner = xy_arc((4.5, 0.0), (-4.5, 0.0), (0.0, 0.0), true);
        for bad_tol in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.01] {
            assert!(!planar_circles_non_crossing(&good, &inner, bad_tol));
        }

        // Finite radii whose sum overflows f64::MAX must also fail closed.
        let huge = xy_arc((f64::MAX * 0.6, 0.0), (-f64::MAX * 0.6, 0.0), (0.0, 0.0), true);
        assert!(!planar_circles_non_crossing(&huge, &huge, 0.01));
    }
}
