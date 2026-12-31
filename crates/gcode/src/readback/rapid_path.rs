//! The planned rapids of all operations as one ordered chain split into runs (the rapids between two planned cuts), the forward-only on-plan test of a read rapid (direction and skipped corners included), and the XY clearance of a segment from a stock rectangle.
//! Provenance: clean-room, CamCraft's own read-back contract (plan of #5761); point-to-segment and segment-to-segment distance from computational geometry.

use std::collections::HashMap;

use super::flatten::seg_dist;
use super::plan::{ExpectedPlan, PlanKind};
use super::space::{window_end, Ctx};

/// One planned rapid, in the work frame.
#[derive(Clone, Copy, Debug)]
struct Seg {
    op: usize,
    mi: usize,
    /// The run: rapids with no planned cut between them share it.
    run: usize,
    from: [f64; 3],
    to: [f64; 3],
}

/// A place on the chain: the rapid, then the fraction along it.
pub(crate) type RapidAt = (usize, f64);

/// The planned rapids of every operation, in plan order.
pub(crate) struct RapidPath {
    segs: Vec<Seg>,
    /// For (op, cycle): the index in `OpPlan::moves` of the last planned cut of that hole.
    hole_end: HashMap<(usize, usize), usize>,
}

impl RapidPath {
    pub fn new(plan: &ExpectedPlan) -> Self {
        let mut segs = Vec::new();
        let mut hole_end = HashMap::new();
        let mut run = 0usize;
        for (op, p) in plan.ops.iter().enumerate() {
            let mut from = p.start;
            for (mi, m) in p.moves.iter().enumerate() {
                match m.kind {
                    PlanKind::Rapid => segs.push(Seg { op, mi, run, from, to: m.to }),
                    PlanKind::Cut => run = run.saturating_add(1),
                    PlanKind::HoleCut(ci) => {
                        run = run.saturating_add(1);
                        hole_end.insert((op, ci), mi);
                    }
                }
                from = m.to;
            }
        }
        RapidPath { segs, hole_end }
    }

    /// The place of the first planned rapid after the last planned cut of hole `ci` of op `op`.
    pub fn after_hole(&self, op: usize, ci: usize, at: RapidAt) -> RapidAt {
        self.hole_end.get(&(op, ci)).map_or(at, |&mi| self.after_cut(op, mi, at))
    }

    /// The place of the first planned rapid after cut `mi` of op `op`, when it is ahead of `at`.
    pub fn after_cut(&self, op: usize, mi: usize, at: RapidAt) -> RapidAt {
        let j = self.segs.partition_point(|s| (s.op, s.mi) < (op, mi));
        if j > at.0 { (j, 0.0) } else { at }
    }

    /// Every point of `pts`, in travel order, lies on a planned rapid of the run that `at` is in
    /// (the rapids up to the next planned cut, inside the window), never behind the point before it:
    /// a rapid that runs a planned leg backwards is not on the plan. Between two points of the read
    /// move `a`..`b`, every planned corner that the second point skips must lie on the read move:
    /// one straight rapid does not stand for a climb over and a drop back. On success `at` moves to
    /// the place of the last point.
    pub fn on_plan(&self, ctx: &mut Ctx<'_>, at: &mut RapidAt, pts: &[[f64; 3]], a: [f64; 3], b: [f64; 3]) -> bool {
        let mut local = *at;
        for (i, p) in pts.iter().enumerate() {
            let read = (i > 0).then_some((a, b));
            match self.find(ctx, local, *p, read) {
                Some(next) => local = next,
                None => return false,
            }
        }
        *at = local;
        true
    }

    fn find(&self, ctx: &mut Ctx<'_>, at: RapidAt, p: [f64; 3], read: Option<([f64; 3], [f64; 3])>) -> Option<RapidAt> {
        let n = self.segs.len();
        let run = self.segs.get(at.0)?.run;
        (at.0..=window_end(at.0, n)).take_while(|&j| self.segs.get(j).is_some_and(|s| s.run == run)).find_map(|j| {
            let s = self.segs.get(j)?;
            ctx.work = ctx.work.saturating_add(1);
            if seg_dist(p, s.from, s.to) > ctx.tol {
                return None;
            }
            let (t, len) = along(p, s.from, s.to);
            let back = if len > 0.0 { ctx.tol / len } else { f64::INFINITY };
            let ahead = j > at.0 || t >= at.1 - back;
            (ahead && self.corners_on(ctx, at.0, j, read)).then_some((j, t))
        })
    }

    /// The planned corners between rapid `from` and rapid `to` lie on the read move (no read move:
    /// the point is the first of its move, and skips no corner of that move).
    fn corners_on(&self, ctx: &mut Ctx<'_>, from: usize, to: usize, read: Option<([f64; 3], [f64; 3])>) -> bool {
        let Some((a, b)) = read else { return true };
        (from..to).all(|k| {
            ctx.work = ctx.work.saturating_add(2);
            let end = self.segs.get(k).map(|s| s.to);
            let next = self.segs.get(k.saturating_add(1)).map(|s| s.from);
            [end, next].into_iter().all(|c| c.is_some_and(|c| seg_dist(c, a, b) <= ctx.tol))
        })
    }
}

/// The fraction of `p` along `a`..`b` (clamped to 0..=1) and the length of the segment.
fn along(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> (f64, f64) {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let len2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    if !(len2 > 0.0 && len2.is_finite()) {
        return (0.0, 0.0);
    }
    let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1] + (p[2] - a[2]) * d[2]) / len2;
    (t.clamp(0.0, 1.0), len2.sqrt())
}

/// The XY distance of the segment `a`..`b` from the rectangle `min`..`max` (0 when they touch).
pub(crate) fn seg_rect_dist_xy(a: [f64; 3], b: [f64; 3], min: [f64; 3], max: [f64; 3]) -> f64 {
    let inside = |p: [f64; 3]| p[0] >= min[0] && p[0] <= max[0] && p[1] >= min[1] && p[1] <= max[1];
    if inside(a) || inside(b) {
        return 0.0;
    }
    let c = [[min[0], min[1]], [max[0], min[1]], [max[0], max[1]], [min[0], max[1]]];
    (0..4)
        .map(|i| {
            let (p, q) = (c[i], c[(i + 1) % 4]);
            seg_seg_dist_xy([a[0], a[1]], [b[0], b[1]], p, q)
        })
        .fold(f64::INFINITY, f64::min)
}

fn seg_seg_dist_xy(a: [f64; 2], b: [f64; 2], p: [f64; 2], q: [f64; 2]) -> f64 {
    let cross = |o: [f64; 2], u: [f64; 2], v: [f64; 2]| (u[0] - o[0]) * (v[1] - o[1]) - (u[1] - o[1]) * (v[0] - o[0]);
    let (d1, d2) = (cross(p, q, a), cross(p, q, b));
    let (d3, d4) = (cross(a, b, p), cross(a, b, q));
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0)) {
        return 0.0;
    }
    let z = |v: [f64; 2]| [v[0], v[1], 0.0];
    seg_dist(z(a), z(p), z(q)).min(seg_dist(z(b), z(p), z(q))).min(seg_dist(z(p), z(a), z(b))).min(seg_dist(z(q), z(a), z(b)))
}
