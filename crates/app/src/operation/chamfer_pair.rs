//! Private sampled-boundary witnesses for sketch Chamfer (#4649).
//! Provenance: line/capsule intersection (two discs and a rectangular strip).

use crate::geo2d::{Point2, point_segment_distance};

#[path = "chamfer_pair_exact.rs"]
mod exact;
#[path = "chamfer_pair_index.rs"]
mod index;
pub(super) use index::Prepared;
use exact::Boundary;

pub(super) fn grid_winding(points: &[Point2]) -> Option<bool> { exact::grid_winding(points) }

#[derive(Clone, Copy)]
#[repr(usize)]
enum Kind { Build, Box, Capsule, Recheck, Exact, Pip, Walk, Sort, Join }

#[cfg(test)]
thread_local! { static COUNTS: std::cell::RefCell<[u64; 9]> = const { std::cell::RefCell::new([0; 9]) }; }

#[inline]
fn work(kind: Kind) {
    #[cfg(test)]
    COUNTS.with(|counts| counts.borrow_mut()[kind as usize] += 1);
    #[cfg(not(test))]
    let _ = kind;
}

type Interval = (f64, f64);

fn dot(a: Point2, b: Point2) -> f64 { a.x * b.x + a.y * b.y }
fn cross(a: Point2, b: Point2) -> f64 { a.x * b.y - a.y * b.x }
fn sub(a: Point2, b: Point2) -> Point2 { Point2::new(a.x - b.x, a.y - b.y) }

// Intersect a parameter interval with lo <= base + slope*t <= hi.
fn linear(span: Interval, base: f64, slope: f64, lo: f64, hi: f64) -> Option<Interval> {
    if slope == 0.0 { return (lo <= base && base <= hi).then_some(span); }
    let (a, b) = ((lo - base) / slope, (hi - base) / slope);
    let result = (span.0.max(a.min(b)), span.1.min(a.max(b)));
    (result.0 <= result.1).then_some(result)
}

// Parameters of t*d within E of [u,v]. All coordinates are relative to
// the tested segment's first point, avoiding products of world positions.
fn capsule(d: Point2, u: Point2, v: Point2, e: f64, intervals: &mut Vec<Interval>) {
    work(Kind::Capsule);
    let len2 = dot(d, d);
    let len = len2.sqrt();
    for center in [u, v] {
        let distance = cross(center, d).abs() / len;
        if distance <= e {
            let t = dot(center, d) / len2;
            let half = ((e - distance) * (e + distance) / len2).sqrt();
            let span = ((t - half).max(0.0), (t + half).min(1.0));
            if span.0 <= span.1 { intervals.push(span); }
        }
    }
    let edge = sub(v, u);
    let edge2 = dot(edge, edge);
    if edge2 > 0.0 {
        let span = linear((0.0, 1.0), -dot(u, edge), dot(d, edge), 0.0, edge2);
        if let Some(span) = span.and_then(|s| linear(s, -cross(edge, u),
            cross(edge, d), -e * edge2.sqrt(), e * edge2.sqrt())) {
            intervals.push(span);
        }
    }
}

fn deep_inside(ring: &[exact::GridPoint], b: &Prepared, e: f64) -> Result<bool, ()> {
    let mut clear_state = None;
    for (&a, &end) in ring.iter().zip(ring.iter().cycle().skip(1)).take(ring.len()) {
        work(Kind::Walk);
        let (origin, end_point) = (Prepared::point(a), Prepared::point(end));
        let mut candidates = Vec::new();
        b.near(a, end, e, &mut candidates)?;
        let d = sub(end_point, origin);
        if dot(d, d) == 0.0 { continue; }
        let local = candidates.iter().map(|&id| {
            let edge = &b.edges()[id];
            (sub(Prepared::point(edge.a), origin), sub(Prepared::point(edge.b), origin))
        })
            .collect::<Vec<_>>();
        // A clear connected stretch cannot change sides without meeting B.
        // Classify its first midpoint once, then carry that state to the next
        // clear edge. Candidate interactions break this cache conservatively.
        let carried = if candidates.is_empty() { clear_state } else { None };
        clear_state = None;
        let mut intervals = Vec::new();
        for &(u, v) in &local { capsule(d, u, v, e, &mut intervals); }
        intervals.sort_by(|a, b| { work(Kind::Sort); a.0.total_cmp(&b.0) });
        let mut start = 0.0;
        // The final sentinel also tests a remaining tail. Unioning capsule
        // intervals removes every portion within E of any boundary segment.
        for (lo, hi) in intervals.into_iter().chain(std::iter::once((1.0, 1.0))) {
            work(Kind::Join);
            if lo > start {
                let t = start + (lo - start) / 2.0;
                let p = Point2::new(origin.x + t * d.x, origin.y + t * d.y);
                let relative = sub(p, origin);
                // Check the actual rounded midpoint, not only the analytic
                // interval endpoints. Ambiguous points earn no witness.
                if local.iter().all(|&(u, v)| {
                    work(Kind::Recheck);
                    point_segment_distance(relative, u, v) > e
                }) {
                    let inside = if let Some(state) = carried { state } else { b.contains_clear(p)? };
                    if inside { return Ok(true); }
                    if candidates.is_empty() { clear_state = Some(false); }
                }
            }
            start = start.max(hi);
        }
    }
    Ok(false)
}

pub(super) fn boundary_conflict(a: &Prepared, b: &Prepared, e: f64) -> Result<bool, ()> {
    if !e.is_finite() || e < 0.0 { return Err(()); }
    for (a, b) in [(a, b), (b, a)] {
        for ring in a.rings() {
            // Witnesses belong to the SAME connected ring. A disconnected
            // interior component cannot combine with an exterior component.
            if exact::strictly_outside(ring, b)? && deep_inside(ring, b, e)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

#[cfg(test)]
#[path = "chamfer_pair_index_tests.rs"]
mod index_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn area_of_one_grid_unit_has_the_exact_sign_from_every_start() {
        let p = [Point2::new(0.0, 0.0), Point2::new(1000.0, 999.999999),
            Point2::new(2000.000001, 1999.999999)];
        for start in 0..3 {
            let ring = p.iter().copied().cycle().skip(start).take(3).collect::<Vec<_>>();
            assert_eq!(grid_winding(&ring), Some(true));
            assert_eq!(grid_winding(&ring.into_iter().rev().collect::<Vec<_>>()), Some(false));
        }
    }

    #[test]
    fn zero_or_unconvertible_area_is_neither_shell_nor_hole() {
        assert_eq!(grid_winding(&[Point2::new(0.0, 0.0), Point2::new(1.0, 1.0),
            Point2::new(2.0, 2.0)]), None);
        assert_eq!(grid_winding(&[Point2::new(f64::NAN, 0.0)]), None);
        assert_eq!(grid_winding(&[Point2::new(f64::INFINITY, 0.0)]), None);
    }

    #[test]
    fn capsule_intervals_cover_strip_and_both_round_ends() {
        let mut spans = Vec::new();
        capsule(Point2::new(10.0, 0.0), Point2::new(3.0, 0.0),
            Point2::new(7.0, 0.0), 1.0, &mut spans);
        let merged = merge(spans);
        assert_eq!(merged.len(), 1);
        assert!((merged[0].0 - 0.2).abs() < 1e-12 && (merged[0].1 - 0.8).abs() < 1e-12);
        // Removing the strip leaves these two exact endpoint-disc intervals,
        // so the connected-coverage assertion above then fails.
        let discs_only = merge(vec![(0.2, 0.4), (0.6, 0.8)]);
        assert_eq!(discs_only.len(), 2);
        assert!(!discs_only.iter().any(|s| s.0 <= 0.5 && 0.5 <= s.1));
    }

    fn merge(mut spans: Vec<Interval>) -> Vec<Interval> {
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut result: Vec<Interval> = Vec::new();
        for span in spans {
            if let Some(last) = result.last_mut() && span.0 <= last.1 {
                last.1 = last.1.max(span.1);
            } else { result.push(span); }
        }
        result
    }

    #[test]
    fn capsule_transverse_contact_needs_strip_and_no_end_disc_reaches() {
        let mut spans = Vec::new();
        capsule(Point2::new(0.0, 10.0), Point2::new(-5.0, 5.0),
            Point2::new(5.0, 5.0), 1.0, &mut spans);
        let merged = merge(spans);
        assert_eq!(merged.len(), 1);
        assert!((merged[0].0 - 0.4).abs() < 1e-12 && (merged[0].1 - 0.6).abs() < 1e-12);
        // Each disc centre is 5 mm from the tested line, greater than E=1:
        // the disc distance condition is false, leaving no intervals at all.
        for center in [Point2::new(-5.0, 5.0), Point2::new(5.0, 5.0)] {
            assert!(cross(center, Point2::new(0.0, 10.0)).abs() / 10.0 > 1.0);
        }
    }
}
