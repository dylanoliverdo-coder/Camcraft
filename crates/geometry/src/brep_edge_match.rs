//! Which exact B-rep edges a chain of feature edges lies on (#6594 S3a):
//! every segment of the chain's polyline must lie on exactly one line or
//! circle edge of the face table, within that edge's measured gap (the
//! stated tolerance where the import did not measure one), and the chain
//! must pass from edge to edge only at their ends and cover whole edges.
//! Anything else keeps the mesh chain, with the reason: a partial or
//! ambiguous match is never taken as exact. Read-only; no output changes.
//! Provenance: our own design (#6594); point-to-segment and point-to-arc
//! distances from plain analytic geometry. No HSMWorks material consulted.

use crate::brep_faces::{BrepEdge, BrepFaces, EdgeCurve};
use crate::brep_faces_check::VERTEX_SLACK_MM;

/// The most point-to-edge tests (segments times edges) that one call may
/// do over all its chains together ([`EdgeMatcher`]). A chain past it keeps
/// the mesh, so a hostile file cannot make a readout or a pick hang.
pub const WORK_MAX: usize = 50_000_000;

/// A chain that alone needs more tests than the whole budget.
pub const TOO_LARGE: &str = "the chain and the face table are too large to match";
/// A chain that comes after the budget of the call is spent.
pub const BUDGET_SPENT: &str = "the match budget of this call is used up";

/// Where the chain's exact curve comes from.
#[derive(Debug, Clone, PartialEq)]
pub enum ChainEdges {
    /// The table-wide ids of the edges the chain covers, in walk order.
    Exact { edges: Vec<u32> },
    /// The chain stays the mesh polyline, for this reason.
    Mesh { why: &'static str },
}

/// The B-rep edges that the chain `points` (in the table's frame, a closed
/// chain without its closing point) lies on. See the module doc. For many
/// chains of one table, use one [`EdgeMatcher`]: it shares one budget.
#[must_use]
pub fn chain_edges(table: &BrepFaces, points: &[[f64; 3]], closed: bool) -> ChainEdges {
    EdgeMatcher::new(table, WORK_MAX).chain(points, closed)
}

/// Matches the chains of one call against one table: the edge curves are
/// built one time, and all chains share one budget of point-to-edge tests.
pub struct EdgeMatcher<'a> {
    table: &'a BrepFaces,
    curves: Vec<Option<Curve>>,
    budget: usize,
    left: usize,
}

impl<'a> EdgeMatcher<'a> {
    /// A matcher for `table` with `budget` tests for all its chains.
    #[must_use]
    pub fn new(table: &'a BrepFaces, budget: usize) -> Self {
        Self { table, curves: table.edges.iter().map(Curve::of).collect(), budget, left: budget }
    }

    /// [`chain_edges`] of one chain, paid from the shared budget. A chain
    /// that costs more than the budget left keeps the mesh, with
    /// [`TOO_LARGE`] or [`BUDGET_SPENT`], and costs nothing.
    pub fn chain(&mut self, points: &[[f64; 3]], closed: bool) -> ChainEdges {
        let segs = if closed { points.len() } else { points.len().saturating_sub(1) };
        let cost = segs.saturating_mul(self.curves.len());
        if cost > self.budget {
            return mesh(TOO_LARGE);
        }
        if cost > self.left {
            return mesh(BUDGET_SPENT);
        }
        self.left -= cost;
        chain_in(self.table, &self.curves, points, closed)
    }
}

fn mesh(why: &'static str) -> ChainEdges {
    ChainEdges::Mesh { why }
}

fn chain_in(table: &BrepFaces, curves: &[Option<Curve>], points: &[[f64; 3]], closed: bool) -> ChainEdges {
    if points.len() < 2 {
        return mesh("the chain has fewer than two points");
    }
    if !points.iter().all(|p| p.iter().all(|v| v.is_finite())) {
        return mesh("a point of the chain is not finite");
    }
    let chord = table.chord_mm;
    if !(chord.is_finite() && chord >= 0.0) {
        return mesh("the face table's chord tolerance is not a length");
    }
    let segs = if closed { points.len() } else { points.len() - 1 };
    let mut run: Vec<u32> = Vec::new();
    for i in 0..segs {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0];
        let mut hit = None;
        for (id, c) in curves.iter().enumerate() {
            let Some(c) = c else { continue };
            let on = c.dist(a) <= c.budget && c.dist(b) <= c.budget && c.dist(mid) <= c.budget + chord;
            if on {
                if hit.is_some() {
                    return mesh("a segment of the chain lies on two exact edges");
                }
                hit = Some(id);
            }
        }
        let Some(id) = hit.and_then(|id| u32::try_from(id).ok()) else {
            return mesh("a segment of the chain lies on no exact line or circle edge");
        };
        if run.last() != Some(&id) {
            run.push(id);
        }
    }
    if closed && run.len() > 1 && run.first() == run.last() {
        run.pop();
    }
    let mut seen = run.clone();
    seen.sort_unstable();
    seen.dedup();
    if seen.len() != run.len() {
        return mesh("the chain comes back to an exact edge it left");
    }
    // Where the chain passes from one edge to the next, the point must be an
    // end of both; an open chain must start and stop at edge ends.
    let near_end = |id: u32, p: [f64; 3]| {
        let i = id as usize;
        match (table.edges.get(i), curves.get(i).and_then(Option::as_ref)) {
            (Some(e), Some(c)) => e.ends.iter().any(|q| dist(*q, p) <= c.budget),
            _ => false,
        }
    };
    let mut prev = None;
    let mut pass = Vec::new();
    for i in 0..segs {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        let id = run.iter().copied().find(|&id| curves[id as usize].as_ref().is_some_and(|c| c.dist(a) <= c.budget && c.dist(b) <= c.budget));
        if let (Some(p), Some(id)) = (prev, id)
            && p != id
        {
            pass.push((p, id, a));
        }
        prev = id;
    }
    if closed
        && run.len() > 1
        && let (Some(last), Some(first)) = (prev, run.first().copied())
        && last != first
    {
        pass.push((last, first, points[0]));
    }
    if !pass.iter().all(|&(p, q, at)| near_end(p, at) && near_end(q, at)) {
        return mesh("the chain passes between exact edges away from their ends");
    }
    if !closed {
        let (first, last) = (points[0], points[points.len() - 1]);
        let ok = run.first().is_some_and(|&id| near_end(id, first)) && run.last().is_some_and(|&id| near_end(id, last));
        if !ok {
            return mesh("the chain ends inside an exact edge");
        }
    }
    ChainEdges::Exact { edges: run }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = sub(a, b);
    dot(d, d).sqrt()
}

fn unit(a: [f64; 3]) -> Option<[f64; 3]> {
    let l = dot(a, a).sqrt();
    (l.is_finite() && l > 1e-12).then(|| [a[0] / l, a[1] / l, a[2] / l])
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// An edge curve made ready for distance tests, with its budget (mm).
enum Shape {
    Line { a: [f64; 3], b: [f64; 3] },
    /// `lo` and `span` are the arc's start and sweep, with `span >= 0`.
    Arc { center: [f64; 3], axis: [f64; 3], x: [f64; 3], y: [f64; 3], radius: f64, lo: f64, span: f64 },
}

struct Curve {
    shape: Shape,
    budget: f64,
}

impl Curve {
    /// `None` for an edge that is not an exact line or circle, or whose
    /// numbers do not describe one: such an edge never matches.
    fn of(e: &BrepEdge) -> Option<Self> {
        let gap = e.gap_mm.unwrap_or(e.tolerance);
        if !(gap.is_finite() && gap >= 0.0) {
            return None;
        }
        let budget = gap + VERTEX_SLACK_MM;
        let shape = match e.curve {
            EdgeCurve::Line { a, b } => {
                let ok = a.iter().chain(&b).all(|v| v.is_finite()) && dist(a, b) > VERTEX_SLACK_MM;
                ok.then_some(Shape::Line { a, b })?
            }
            EdgeCurve::Circle { center, axis, x, radius, start, sweep } => {
                let axis = unit(axis)?;
                let x = unit(sub(x, scale(axis, dot(x, axis))))?;
                let y = cross(axis, x);
                let tau = std::f64::consts::TAU;
                let ok = center.iter().all(|v| v.is_finite())
                    && radius.is_finite()
                    && radius > VERTEX_SLACK_MM
                    && start.is_finite()
                    && sweep.is_finite()
                    && sweep.abs() <= tau + 1e-9
                    && sweep != 0.0;
                if !ok {
                    return None;
                }
                let (lo, span) = if sweep < 0.0 { (start + sweep, -sweep) } else { (start, sweep) };
                Shape::Arc { center, axis, x, y, radius, lo, span }
            }
            EdgeCurve::Other | EdgeCurve::Unread => return None,
        };
        Some(Self { shape, budget })
    }

    fn dist(&self, p: [f64; 3]) -> f64 {
        match self.shape {
            Shape::Line { a, b } => {
                let ab = sub(b, a);
                let t = (dot(sub(p, a), ab) / dot(ab, ab)).clamp(0.0, 1.0);
                dist(p, [a[0] + t * ab[0], a[1] + t * ab[1], a[2] + t * ab[2]])
            }
            Shape::Arc { center, axis, x, y, radius, lo, span } => {
                let d = sub(p, center);
                let h = dot(d, axis);
                let (u, v) = (dot(d, x), dot(d, y));
                let tau = std::f64::consts::TAU;
                let slack = self.budget / radius;
                let t = (v.atan2(u) - lo).rem_euclid(tau);
                let on_arc = span >= tau - slack || t <= span + slack || t >= tau - slack;
                if on_arc {
                    h.hypot(u.hypot(v) - radius)
                } else {
                    let at = |w: f64| {
                        let (c, s) = (w.cos(), w.sin());
                        [center[0] + radius * (c * x[0] + s * y[0]), center[1] + radius * (c * x[1] + s * y[1]), center[2] + radius * (c * x[2] + s * y[2])]
                    };
                    dist(p, at(lo)).min(dist(p, at(lo + span)))
                }
            }
        }
    }
}

fn scale(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

#[cfg(test)]
#[path = "brep_edge_match_tests.rs"]
mod tests;
