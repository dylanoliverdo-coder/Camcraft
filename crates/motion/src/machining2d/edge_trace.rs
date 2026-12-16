//! Edge-follow trace (#6509): the tool rides picked 3D model edges, its
//! axis set sideways by a control point's radius and its tip set under
//! the edge by the control point's height, so a point on the cutter that
//! is not its tip follows the edge.
//!
//! Provenance: the control point of a form tool and a trace along an
//! edge are general machining practice (machine-tool handbooks); the
//! plan-view offset and the height law are `edge_trace_geom`'s. Our own
//! design; no vendor material consulted.
//!
//! ## The laws here
//!
//! - **Vertical axis.** The tool stays vertical. Its axis stands
//!   `radial` from the edge in plan view, on the stated side; its tip
//!   stands `depth` under the edge's height at the nearest point.
//! - **Climb.** With the spindle turning clockwise, the material is on
//!   the right of the travel: outside a closed loop the travel is
//!   clockwise, inside it counter-clockwise; left of an open chain the
//!   travel follows the drawn direction, right of it the travel runs
//!   back. Conventional reverses each pass. A kept run of a closed loop
//!   runs in the loop's travel sense from its first point to its second.
//! - **Depth passes.** `depth` is reached in steps of `stepdown` at
//!   most: `stepdown, 2 stepdown, ..., depth`. A depth at or under one
//!   stepdown, or at or above the edge (zero or less), is one pass.
//! - **Refusals by name.** A tip under `floor_z`, a retract or clearance
//!   plane under the edge, a vertical edge, a side that does not fit
//!   the chain, an inside offset wider than the loop, a stepdown that
//!   needs more than `MAX_PASSES` passes, picked edges that need more
//!   than `MAX_EDGE_SAMPLES` height samples or `MAX_EDGE_FOOT_TESTS`
//!   edge tests (read over all picked edges before any is lifted), and a path of
//!   more than [`MAX_EDGE_MOVES`] moves.
//! - **No mark credit.** The caller judges this path with the full solid
//!   law: a cut into the part is a gouge unless the model shows it.

use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Point3;

use super::edge_trace_geom::{edge_of, keep_run, lift, offset_plan, orient, walk, Edge, LiftBudget, SAME};
use super::face::GenError;

pub use super::edge_trace_geom::EdgeSide;

/// The control point and the passes of an edge-follow trace (mm, mm/min).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeTraceParams {
    pub clearance_z: f64,
    /// Hop plane between passes; `None` hops at `clearance_z`.
    pub retract_z: Option<f64>,
    /// The top of the material: the rapid descent stops `plunge_height`
    /// over it (or over the pass start, if that is higher).
    pub top_z: f64,
    pub plunge_height: f64,
    /// No tip goes under this height.
    pub floor_z: f64,
    /// The control point's distance from the tool axis.
    pub radial: f64,
    /// The control point's height above the tool tip: the tip rides this
    /// far under the edge on the last pass.
    pub depth: f64,
    pub side: EdgeSide,
    pub stepdown: f64,
    pub feed: f64,
    pub plunge_feed: f64,
    pub climb: bool,
}

/// The kept run of a picked chain: from the foot of `from` to the foot of
/// `to`, both read in plan view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeKeep {
    pub from: Point2,
    pub to: Point2,
}

impl EdgeTraceParams {
    fn validate(&self) -> Result<(), GenError> {
        let nums = [self.clearance_z, self.top_z, self.plunge_height, self.floor_z, self.radial, self.depth, self.stepdown, self.feed, self.plunge_feed];
        if !nums.iter().all(|v| v.is_finite()) || self.retract_z.is_some_and(|r| !r.is_finite()) {
            return Err(GenError::Invalid("edge follow: the parameters must be finite".into()));
        }
        if self.radial < 0.0 {
            return Err(GenError::Invalid(format!("edge follow: the control point radius {} mm must be 0 or more", self.radial)));
        }
        if self.stepdown <= 0.0 {
            return Err(GenError::Invalid("edge follow: the stepdown must be positive".into()));
        }
        if self.feed <= 0.0 || self.plunge_feed <= 0.0 {
            return Err(GenError::Invalid("edge follow: the feeds must be positive".into()));
        }
        if self.plunge_height < 0.0 {
            return Err(GenError::Invalid("edge follow: the plunge height must be 0 or more".into()));
        }
        Ok(())
    }

    /// The tip depths under the edge, first pass first. A stepdown that
    /// would need more than [`MAX_PASSES`](super::face::MAX_PASSES) passes is
    /// refused by name before the ladder is built (#6509 review).
    fn depths(&self) -> Result<Vec<f64>, GenError> {
        if self.depth <= self.stepdown {
            return Ok(vec![self.depth]);
        }
        super::face::pass_budget("stepdown", self.depth, self.stepdown)?;
        let mut out = Vec::new();
        let mut d = self.stepdown;
        while d < self.depth - SAME {
            out.push(d);
            d += self.stepdown;
        }
        out.push(self.depth);
        Ok(out)
    }
}

/// Most moves one edge follow may lay. Many passes over long, finely
/// sampled edges could otherwise build a path of gigabytes; the path is
/// refused by name before it is built.
pub const MAX_EDGE_MOVES: usize = 5_000_000;

/// Plan the edge-follow trace over `chains` (3D points in the generator's
/// frame), each cut whole or, with `keep`, only its kept run. One `keep`
/// is for one chain: with `keep`, `chains` must hold exactly one.
pub fn edge_trace(chains: &[Vec<Point3>], keep: Option<EdgeKeep>, p: &EdgeTraceParams) -> Result<Toolpath, GenError> {
    p.validate()?;
    if chains.is_empty() {
        return Err(GenError::Empty("edge follow: pick one or more model edges".into()));
    }
    if keep.is_some() && chains.len() != 1 {
        return Err(GenError::Invalid(format!(
            "edge follow: a kept run is for one picked edge, but {} are picked - pick one edge, or clear the kept run",
            chains.len()
        )));
    }
    let mut plans: Vec<AxisPlan> = Vec::new();
    for c in chains {
        plans.extend(axis_plans(edge_of(c)?, keep, p)?);
    }
    // The sample bounds hold over all picked edges, read before any edge
    // is lifted (#6509 review).
    let mut budget = LiftBudget::new();
    let counts = plans.iter().map(|a| budget.take(&a.plan, &a.src)).collect::<Result<Vec<_>, _>>()?;
    let paths: Vec<Vec<Point3>> = plans
        .iter()
        .zip(&counts)
        .map(|(a, n)| {
            let mut l = lift(&a.plan, &a.src, n);
            if a.back {
                l.reverse();
            }
            l
        })
        .collect();
    let top = paths.iter().flatten().fold(f64::NEG_INFINITY, |m, q| m.max(q.z));
    let hop = p.retract_z.unwrap_or(p.clearance_z).min(p.clearance_z);
    if hop <= top {
        return Err(GenError::Invalid(format!(
            "edge follow: the retract plane {hop:.3} mm is not over the highest edge point {top:.3} mm - raise the retract and clearance heights"
        )));
    }
    let depths = p.depths()?;
    let points: usize = paths.iter().map(|l| l.len().saturating_add(4)).fold(0usize, |a, n| a.saturating_add(n));
    let moves = points.saturating_mul(depths.len());
    if moves > MAX_EDGE_MOVES {
        return Err(GenError::Invalid(format!(
            "edge follow: {} passes over the picked edges need about {moves} moves, more than {MAX_EDGE_MOVES} - raise the stepdown or pick less edge",
            depths.len()
        )));
    }
    let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, p.clearance_z));
    for path in &paths {
        for &d in &depths {
            pass(&mut b, path, d, hop, p)?;
        }
    }
    let cur = b.at();
    b.push(MoveKind::Rapid, Point3::new(cur.x, cur.y, p.clearance_z), None);
    b.note(format!(
        "edge follow: the tool axis stands {:.3} mm from the edge and its tip {:.3} mm under it on the last pass",
        p.radial, p.depth
    ));
    let path = b.finish();
    if let Some(why) = crate::approach::refusal(&path) {
        return Err(GenError::Invalid(why).with_ghost(&path));
    }
    if !path.all_finite() {
        return Err(GenError::Invalid("edge follow: the path left the finite horizon".into()));
    }
    Ok(path)
}

/// One plan-view path of the tool axis, before it is lifted: the edge
/// whose heights it takes, and whether it travels back.
struct AxisPlan {
    plan: Vec<Point2>,
    src: Vec<Point3>,
    back: bool,
}

/// The plan-view tool-axis paths of one edge, in travel order; each is
/// lifted to the edge's own height once all are bounded.
fn axis_plans(mut e: Edge, keep: Option<EdgeKeep>, p: &EdgeTraceParams) -> Result<Vec<AxisPlan>, GenError> {
    let on = p.side == EdgeSide::On || p.radial <= SAME;
    match (e.closed, p.side) {
        (true, EdgeSide::Left | EdgeSide::Right) => {
            return Err(GenError::Invalid("edge follow: the picked edge is a closed loop - set the side to outside or inside".into()));
        }
        (false, EdgeSide::Outside | EdgeSide::Inside) => {
            return Err(GenError::Invalid("edge follow: the picked edge is an open chain - set the side to left or right".into()));
        }
        _ => {}
    }
    // The travel sense of a closed loop (climb: material on the right).
    let cw = (p.side != EdgeSide::Inside) == p.climb;
    orient(&mut e, cw);
    // The side as a signed offset: an open chain's left is positive; a
    // closed loop's region offset grows outward, whatever its sense.
    let mut d = match p.side {
        EdgeSide::On => 0.0,
        EdgeSide::Left | EdgeSide::Outside => p.radial,
        EdgeSide::Right | EdgeSide::Inside => -p.radial,
    };
    if on {
        d = 0.0;
    }
    // An open chain travels its drawn way with the tool on its left when
    // climbing; on its right it travels back. A kept run of a closed loop
    // already runs in the loop's travel sense.
    let back = !e.closed && !on && ((d > 0.0) != p.climb);
    let e = match keep {
        Some(k) => {
            // A kept run of a closed loop is offset as an open chain (left
            // positive) in the loop's travel sense. Outside is the left of
            // a clockwise travel and the right of a counter-clockwise one,
            // so the region sign turns with the sense (#6509 review).
            if e.closed && !cw {
                d = -d;
            }
            keep_run(&e, k.from, k.to)?
        }
        None => e,
    };
    let src = walk(&e);
    let plans = offset_plan(&e, d)?;
    if plans.is_empty() {
        return Err(GenError::Invalid(format!(
            "edge follow: the offset of {:.3} mm leaves nothing of the picked loop - the control point radius is wider than the loop",
            p.radial
        )));
    }
    Ok(plans.into_iter().map(|plan| AxisPlan { plan, src: src.clone(), back }).collect())
}

/// One pass over `path` (axis at edge height) with the tip `d` under it.
fn pass(b: &mut PathBuilder, path: &[Point3], d: f64, hop: f64, p: &EdgeTraceParams) -> Result<(), GenError> {
    let Some(&first) = path.first() else {
        return Ok(());
    };
    for q in path {
        if q.z - d < p.floor_z - SAME {
            return Err(GenError::At {
                msg: format!(
                    "edge follow: the tip goes to {:.3} mm, under Bottom Z {:.3} mm - lower Bottom Z or reduce the control point height",
                    q.z - d,
                    p.floor_z
                ),
                at: Point3::new(q.x, q.y, q.z - d),
            });
        }
    }
    let start = Point3::new(first.x, first.y, first.z - d);
    let cur = b.at();
    if cur.z < hop {
        b.push(MoveKind::Rapid, Point3::new(cur.x, cur.y, hop), None);
    }
    b.push(MoveKind::Rapid, Point3::new(start.x, start.y, hop), None);
    let over = (p.top_z.max(start.z) + p.plunge_height).min(hop);
    if over < hop - SAME && over > start.z + SAME {
        b.push(MoveKind::Rapid, Point3::new(start.x, start.y, over), None);
    }
    b.push(MoveKind::Plunge, start, Some(p.plunge_feed));
    for q in &path[1..] {
        b.push(MoveKind::Feed, Point3::new(q.x, q.y, q.z - d), Some(p.feed));
    }
    let end = b.at();
    b.push(MoveKind::Rapid, Point3::new(end.x, end.y, hop), None);
    Ok(())
}

#[cfg(test)]
#[path = "edge_trace_tests.rs"]
mod tests;
