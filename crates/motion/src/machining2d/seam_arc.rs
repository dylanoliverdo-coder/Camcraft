//! #7026: a closed ring whose seam lands inside an arc run. The arc fit
//! walks the ring from its seam, so the vertices on each side of the seam
//! can be a window too short to fit, and they stayed one or more chords.
//! A chord of a convex corner arc sits inside the circle by its sagitta,
//! so the cutter passed that far into the wall at the corner. Here the
//! run is read across the seam (the chords before and after it, and the
//! arc piece next to them), and when one circle holds that window the
//! chords on each side of the seam become one arc each. Every new arc
//! takes its centre on its own chord's perpendicular bisector, so both of
//! its ends are on its circle. Provenance: first principles - the sagitta
//! of a chord, `r - sqrt(r^2 - c^2 / 4)`, the circle through two points,
//! and the same both-direction circle test as `arcs::arc_over`; no vendor
//! material consulted.

use std::f64::consts::PI;

use crate::geo2d::Point2;

use super::arc_side::one_sided;
use super::arcs::{ARC_FIT_VERTEX_SHARE, Over, Seg, arc_over};
use super::ring::dist;

/// How near the two ends of a walk must be for it to be a closed ring, mm.
const CLOSED: f64 = 1e-9;
/// How far an end of a new arc may stand off that arc's own circle, mm.
pub(super) const ON_CIRCLE: f64 = 1e-6;

/// `walk` (the arc fit of `poly`, a whole closed ring from its seam) with
/// the single chords on each side of the seam replaced by one arc each
/// when one circle holds them together with the arc piece next to them.
/// Any other walk comes back unchanged: an open keep, a walk with no
/// chord at the seam, a walk with no arc, and chords that no circle
/// within `tol` holds (a real corner or a facet's flat stays lines).
pub(super) fn wrap_seam(poly: &[Point2], walk: Vec<Seg>, tol: f64, air_left: Option<bool>) -> Vec<Seg> {
    let n = poly.len();
    if n < 4 || walk.len() < 2 || dist(poly[0], poly[n - 1]) > CLOSED || !(tol.is_finite() && tol > 0.0) {
        return walk;
    }
    // The fit's single chords at the head (chord k ends on poly[k]) and at
    // the tail (chord k from the end starts on poly[n - 1 - k]).
    let single = |s: &&Seg| matches!(s, Seg::Line(v) if v.len() == 1);
    let lead = walk.iter().take_while(single).count();
    let trail = walk.iter().rev().take_while(single).count();
    if (lead == 0 && trail == 0) || lead + trail >= walk.len() {
        return walk;
    }
    // The arc piece next to the chords, when one side has none: its
    // vertices anchor the circle, and it stays as it is.
    let tail_arc = if trail == 0 { last_arc_start(poly, &walk) } else { None };
    let head_arc = if lead == 0 { first_arc_end(poly, &walk) } else { None };
    if (trail == 0 && tail_arc.is_none()) || (lead == 0 && head_arc.is_none()) {
        return walk;
    }
    let window = |i: usize, j: usize| -> Vec<Point2> {
        let t = if i > 0 { n - 1 - i } else { tail_arc.unwrap_or(n - 1) };
        let h = if j > 0 { j } else { head_arc.unwrap_or(0) };
        poly[t..n].iter().chain(&poly[1..=h]).copied().collect()
    };
    // Grow the window one chord at a time on each side while the circle
    // test does not refuse it (a short window may still read straight).
    let (mut i, mut j) = (0, 0);
    loop {
        let mut grew = false;
        if j < lead && !matches!(arc_over(&window(i, j + 1), tol, air_left), Over::Fail) {
            j += 1;
            grew = true;
        }
        if i < trail && !matches!(arc_over(&window(i + 1, j), tol, air_left), Over::Fail) {
            i += 1;
            grew = true;
        }
        if !grew {
            break;
        }
    }
    if i == 0 && j == 0 {
        return walk;
    }
    let Over::Fit(c, ccw, _) = arc_over(&window(i, j), tol, air_left) else {
        return walk;
    };
    let head = if j > 0 { piece(&poly[0..=j], c, ccw, tol, air_left) } else { None };
    let tail = if i > 0 { piece(&poly[n - 1 - i..n], c, ccw, tol, air_left) } else { None };
    if head.is_none() && tail.is_none() {
        return walk;
    }
    // A side whose arc does not hold keeps its chords.
    let j = if head.is_some() { j } else { 0 };
    let i = if tail.is_some() { i } else { 0 };
    let keep = walk.len() - j - i;
    let mut out = Vec::with_capacity(keep + 2);
    out.extend(head.map(|center| Seg::Arc { center, ccw, to: poly[j] }));
    out.extend(walk.into_iter().skip(j).take(keep));
    out.extend(tail.map(|center| Seg::Arc { center, ccw, to: poly[n - 1] }));
    out
}

/// The centre of one new arc over `run` (its first and last points are
/// the arc's ends), on the window's circle about `c`: the point of the
/// ends' perpendicular bisector nearest `c` that keeps every interior
/// vertex on the air side (`arc_side::one_sided`). `None` (the chords
/// stay) unless both ends stand on the new circle within [`ON_CIRCLE`],
/// the centre is within `tol` of `c`, every vertex is within the fit's
/// vertex share of `tol` of the new circle, and the arc sweeps forward
/// less than half a turn in the ring's sense.
fn piece(run: &[Point2], c: Point2, ccw: bool, tol: f64, air_left: Option<bool>) -> Option<Point2> {
    let (a, b) = (*run.first()?, *run.last()?);
    // Two-sided: no interior bound, the bisector point nearest `c`.
    let part_in = air_left.map(|al| al != ccw);
    let bound: &[Point2] = if part_in.is_some() { run } else { &[a, b] };
    let (cc, r) = one_sided(bound, a, b, c, part_in.unwrap_or(true))?;
    let on = |p: Point2| (dist(p, cc) - r).abs();
    let s = sweep(a, b, cc, ccw);
    (on(a) <= ON_CIRCLE
        && on(b) <= ON_CIRCLE
        && dist(cc, c) <= tol
        && r > tol
        && run.iter().all(|&p| on(p) <= tol * ARC_FIT_VERTEX_SHARE)
        && s > 0.0
        && s < PI)
        .then_some(cc)
}

/// Where the walk's last arc piece starts on `poly`: the end of the piece
/// before it.
fn last_arc_start(poly: &[Point2], walk: &[Seg]) -> Option<usize> {
    let [.., before, Seg::Arc { .. }] = walk else {
        return None;
    };
    let q = match before {
        Seg::Line(v) => v.last().copied()?,
        Seg::Arc { to, .. } => *to,
    };
    (1..poly.len() - 1).rev().find(|&i| poly[i] == q)
}

/// Where the walk's first arc piece ends on `poly`.
fn first_arc_end(poly: &[Point2], walk: &[Seg]) -> Option<usize> {
    let Some(Seg::Arc { to, .. }) = walk.first() else {
        return None;
    };
    (1..poly.len() - 1).find(|&i| poly[i] == *to)
}

/// The sweep from `a` to `b` about `c` in the arc's sense, radians in `[0, 2 pi)`.
fn sweep(a: Point2, b: Point2, c: Point2, ccw: bool) -> f64 {
    let (aa, ab) = ((a.y - c.y).atan2(a.x - c.x), (b.y - c.y).atan2(b.x - c.x));
    let d = if ccw { ab - aa } else { aa - ab };
    let s = d.rem_euclid(2.0 * PI);
    if s.is_finite() { s } else { 2.0 * PI }
}

#[cfg(test)]
#[path = "seam_arc_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "seam_arc_prop_tests.rs"]
mod prop_tests;
