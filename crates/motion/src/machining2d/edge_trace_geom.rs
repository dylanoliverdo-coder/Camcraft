//! The geometry of the edge-follow trace (#6509): a picked 3D edge chain
//! read in plan view, trimmed to a kept run, offset sideways by the
//! control point's radius, and lifted back to the edge's own height.
//!
//! Provenance: the offset of a plane curve (Tiller and Hanson, "Offsets
//! of two-dimensional profiles", IEEE CG&A 4, 1984), here the plan view
//! of a space curve, through `camcraft-geometry`'s region and side
//! offsets; each offset point takes the height of its nearest foot on
//! the curve (elementary point-to-segment distance). Our own design; no
//! vendor material consulted.

use crate::geo2d::{offset_side, Loop, Point2, Region};
use crate::geometry::Point3;

use super::face::GenError;

/// Two points nearer than this (mm) are one point.
pub(super) const SAME: f64 = 1e-6;
/// A chain whose ends are nearer than this (mm, in 3D) is a closed loop.
pub(super) const CLOSE: f64 = 1e-3;
/// The longest step (mm) between two lifted points: the path's height
/// follows the edge at least this finely.
pub(super) const SAMPLE: f64 = 0.5;
/// Two feet whose plan distances differ by less than this (mm) are a tie;
/// the higher one sets the height, so the tip never rides under either.
const TIE: f64 = 1e-3;

/// Which side of the edge the tool axis stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeSide {
    /// On the edge itself (the radius is not read).
    On,
    /// Left of an open chain, in its drawn direction.
    Left,
    /// Right of an open chain, in its drawn direction.
    Right,
    /// Outside a closed loop, seen from above.
    Outside,
    /// Inside a closed loop, seen from above.
    Inside,
}

/// A picked chain read for the trace: its points in 3D, and whether it
/// closes on itself (the closing point is not repeated).
#[derive(Clone, Debug)]
pub(super) struct Edge {
    pub pts: Vec<Point3>,
    pub closed: bool,
}

fn flat(p: Point3) -> Point2 {
    Point2 { x: p.x, y: p.y }
}

/// Read one picked chain: drop repeated points, find whether it closes,
/// and refuse a stretch that runs straight up or down (it has no plan-view
/// direction to offset from).
pub(super) fn edge_of(chain: &[Point3]) -> Result<Edge, GenError> {
    let mut pts: Vec<Point3> = Vec::with_capacity(chain.len());
    for p in chain {
        if !(p.x.is_finite() && p.y.is_finite() && p.z.is_finite()) {
            return Err(GenError::Invalid("edge follow: a picked edge has a point that is not finite".into()));
        }
        if pts.last().is_none_or(|q| (p.x - q.x).hypot(p.y - q.y).hypot(p.z - q.z) > SAME) {
            pts.push(*p);
        }
    }
    let closed = pts.len() >= 4 && {
        let (a, b) = (pts[0], pts[pts.len() - 1]);
        (a.x - b.x).hypot(a.y - b.y).hypot(a.z - b.z) <= CLOSE
    };
    if closed {
        pts.pop();
    }
    if pts.len() < 2 {
        return Err(GenError::Invalid("edge follow: a picked edge has no length".into()));
    }
    let n = if closed { pts.len() } else { pts.len() - 1 };
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        if (a.x - b.x).hypot(a.y - b.y) <= SAME {
            return Err(GenError::At {
                msg: format!(
                    "edge follow: the picked edge runs straight up or down at ({:.3}, {:.3}); seen from above it has no direction to offset from - pick edges that do not run vertical",
                    a.x, a.y
                ),
                at: a,
            });
        }
    }
    Ok(Edge { pts, closed })
}

/// The signed plan area of a closed ring (counter-clockwise positive).
fn plan_area(pts: &[Point3]) -> f64 {
    let n = pts.len();
    (0..n).map(|i| { let (a, b) = (pts[i], pts[(i + 1) % n]); a.x * b.y - b.x * a.y }).sum::<f64>() * 0.5
}

/// Turn a closed edge so it runs clockwise seen from above (`cw`) or
/// counter-clockwise.
pub(super) fn orient(e: &mut Edge, cw: bool) {
    if e.closed && (plan_area(&e.pts) < 0.0) != cw {
        e.pts.reverse();
    }
}

/// The nearest place of `q` (plan view) on the polyline `pts`: the
/// distance, the segment and the parameter on it.
fn foot(pts: &[Point3], q: Point2) -> (f64, usize, f64) {
    let mut best = (f64::INFINITY, 0, 0.0);
    for (i, w) in pts.windows(2).enumerate() {
        let (dx, dy) = (w[1].x - w[0].x, w[1].y - w[0].y);
        let l2 = dx * dx + dy * dy;
        let t = if l2 > 0.0 { (((q.x - w[0].x) * dx + (q.y - w[0].y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
        let d = (q.x - w[0].x - t * dx).hypot(q.y - w[0].y - t * dy);
        if d < best.0 {
            best = (d, i, t);
        }
    }
    best
}

fn lerp(a: Point3, b: Point3, t: f64) -> Point3 {
    Point3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)
}

/// The polyline of an edge, with a closed loop's closing point repeated.
pub(super) fn walk(e: &Edge) -> Vec<Point3> {
    let mut w = e.pts.clone();
    if e.closed {
        w.push(e.pts[0]);
    }
    w
}

/// Keep the run of `e` from the foot of `from` to the foot of `to`. A
/// closed loop runs forward from `from` (in its present sense) round to
/// `to`; an open chain keeps the stretch between the two feet in its
/// drawn direction (so its left and right do not change). The run is an
/// open chain.
pub(super) fn keep_run(e: &Edge, from: Point2, to: Point2) -> Result<Edge, GenError> {
    let w = walk(e);
    let (_, mut i0, mut t0) = foot(&w, from);
    let (_, mut i1, mut t1) = foot(&w, to);
    if !e.closed && (i1 as f64 + t1) < (i0 as f64 + t0) {
        (i0, t0, i1, t1) = (i1, t1, i0, t0);
    }
    let (s0, s1) = (i0 as f64 + t0, i1 as f64 + t1);
    let (p0, p1) = (lerp(w[i0], w[i0 + 1], t0), lerp(w[i1], w[i1 + 1], t1));
    if (p0.x - p1.x).hypot(p0.y - p1.y) <= CLOSE {
        return Err(GenError::At {
            msg: "edge follow: the two points of the kept run meet the edge at the same place - pick two points apart".into(),
            at: p0,
        });
    }
    // Forward from i0; a closed loop wraps past its seam.
    let mut run = vec![p0];
    let segs = w.len() - 1;
    let mut i = i0;
    let stop = if s0 < s1 { i1 } else { i1 + segs };
    while i < stop {
        i += 1;
        run.push(w[i % segs]);
    }
    run.push(p1);
    run.dedup_by(|a, b| (a.x - b.x).hypot(a.y - b.y).hypot(a.z - b.z) <= SAME);
    if run.len() < 2 {
        return Err(GenError::At { msg: "edge follow: the kept run has no length".into(), at: p0 });
    }
    Ok(Edge { pts: run, closed: false })
}

/// The plan-view paths of the tool axis: `e` offset by `d` (mm; the
/// side is the sign: left or outside positive). A closed loop's offset
/// loops are closed (first point repeated) and run in the loop's sense.
pub(super) fn offset_plan(e: &Edge, d: f64) -> Result<Vec<Vec<Point2>>, GenError> {
    let plan: Vec<Point2> = e.pts.iter().map(|p| flat(*p)).collect();
    if d.abs() <= SAME {
        let mut p = plan;
        if e.closed {
            p.push(p[0]);
        }
        return Ok(vec![p]);
    }
    if !e.closed {
        return Ok(offset_side(&plan, d)?.into_iter().map(|s| s.points).collect());
    }
    let ccw = plan_area(&e.pts) > 0.0;
    let grown = Region::from_slices(vec![Loop::new(plan)?])?.offset(d)?;
    let mut out = Vec::new();
    for l in grown.loops() {
        let mut p: Vec<Point2> = l.points().to_vec();
        if l.is_ccw() != ccw {
            p.reverse();
        }
        if let Some(&f) = p.first() {
            p.push(f);
        }
        out.push(p);
    }
    Ok(out)
}

/// Most height samples one edge follow may take, over all its picked
/// edges (500 m of edge at [`SAMPLE`]). A long edge sampled every
/// [`SAMPLE`] could otherwise fill memory before the move bound is read;
/// the trace is refused by name before any edge is lifted (#6509 review).
pub const MAX_EDGE_SAMPLES: usize = 1_000_000;

/// Most foot tests (a sample against one edge segment) one edge follow
/// may make, over all its picked edges: each sample reads every segment
/// of its edge, so a long fine edge could otherwise run for hours.
pub const MAX_EDGE_FOOT_TESTS: usize = 500_000_000;

/// What is left of the sample and foot-test bounds while the picked
/// edges are lifted one by one.
pub(super) struct LiftBudget {
    samples: usize,
    tests: usize,
}

impl LiftBudget {
    pub(super) fn new() -> Self {
        Self { samples: MAX_EDGE_SAMPLES, tests: MAX_EDGE_FOOT_TESTS }
    }

    /// Take the cost of lifting `path` against `src` from the budget, or
    /// refuse by name; returns the sample count of each segment.
    pub(super) fn take(&mut self, path: &[Point2], src: &[Point3]) -> Result<Vec<usize>, GenError> {
        let over = || {
            GenError::Invalid(format!(
                "edge follow: the picked edges need more than {MAX_EDGE_SAMPLES} height samples or {MAX_EDGE_FOOT_TESTS} edge tests - pick less edge"
            ))
        };
        let mut counts = Vec::with_capacity(path.len().saturating_sub(1));
        let mut total = 0usize;
        for w in path.windows(2) {
            let len = (w[1].x - w[0].x).hypot(w[1].y - w[0].y);
            let f = (len / SAMPLE).ceil();
            if !f.is_finite() || f > self.samples as f64 {
                return Err(over());
            }
            // In range: finite, not negative, and at most `self.samples`.
            let n = (f as usize).max(1);
            total = total.checked_add(n).filter(|t| *t <= self.samples).ok_or_else(over)?;
            counts.push(n);
        }
        let tests = total.checked_mul(src.len()).filter(|t| *t <= self.tests).ok_or_else(over)?;
        self.samples -= total;
        self.tests -= tests;
        Ok(counts)
    }
}

/// Lift a plan-view path to the edge's height: each point (sampled at
/// most [`SAMPLE`] apart; `counts` from [`LiftBudget::take`]) takes the
/// height of its nearest foot on `src` (the higher foot of a tie).
/// Samples that lie on one straight line in 3D (within [`STRAIGHT`]) are
/// merged, so a straight run at one slope posts as one move.
pub(super) fn lift(path: &[Point2], src: &[Point3], counts: &[usize]) -> Vec<Point3> {
    let mut out = Vec::with_capacity(counts.iter().fold(1usize, |a, n| a.saturating_add(*n)));
    for (k, (w, &n)) in path.windows(2).zip(counts).enumerate() {
        let first = if k == 0 { 0 } else { 1 };
        for j in first..=n {
            let t = j as f64 / n as f64;
            let q = Point2 { x: w[0].x + (w[1].x - w[0].x) * t, y: w[0].y + (w[1].y - w[0].y) * t };
            out.push(Point3::new(q.x, q.y, height_at(src, q)));
        }
    }
    straighten(&out)
}

/// A sample nearer than this (mm) to the straight move that skips it is
/// dropped: the move then passes through it.
const STRAIGHT: f64 = 1e-4;

/// Most samples one merged move may skip (512 mm of edge at [`SAMPLE`]).
/// Each step of a run re-checks every sample it skips, so a run without
/// a cap costs the square of its length; a longer straight run posts as
/// more than one move on the same line (#6509 review).
pub(super) const MAX_RUN: usize = 1024;

/// Drop the samples that lie on the straight 3D move from the last kept
/// point to a later one; every dropped sample is checked, not only one.
/// One move skips at most [`MAX_RUN`] samples.
fn straighten(pts: &[Point3]) -> Vec<Point3> {
    let Some(&first) = pts.first() else {
        return Vec::new();
    };
    let mut out = vec![first];
    let mut a = 0;
    let mut j = 1;
    while j < pts.len() {
        let next = j + 1;
        let on = next < pts.len() && next - a <= MAX_RUN && pts[a + 1..next].iter().all(|q| off_line(pts[a], pts[next], *q) <= STRAIGHT);
        if !on {
            out.push(pts[j]);
            a = j;
        }
        j = next;
    }
    out
}

/// The distance (mm) of `q` from the segment `a`-`b`.
fn off_line(a: Point3, b: Point3, q: Point3) -> f64 {
    let (dx, dy, dz) = (b.x - a.x, b.y - a.y, b.z - a.z);
    let l2 = dx * dx + dy * dy + dz * dz;
    let t = if l2 > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy + (q.z - a.z) * dz) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (q.x - a.x - t * dx).hypot(q.y - a.y - t * dy).hypot(q.z - a.z - t * dz)
}

/// The edge height under `q`: the height at its nearest foot on `src`,
/// the highest of the feet within [`TIE`] of the nearest.
fn height_at(src: &[Point3], q: Point2) -> f64 {
    let near = foot(src, q).0;
    let mut z = f64::NEG_INFINITY;
    for w in src.windows(2) {
        let (dx, dy) = (w[1].x - w[0].x, w[1].y - w[0].y);
        let l2 = dx * dx + dy * dy;
        let t = if l2 > 0.0 { (((q.x - w[0].x) * dx + (q.y - w[0].y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
        let d = (q.x - w[0].x - t * dx).hypot(q.y - w[0].y - t * dy);
        if d <= near + TIE {
            z = z.max(w[0].z + (w[1].z - w[0].z) * t);
        }
    }
    z
}
