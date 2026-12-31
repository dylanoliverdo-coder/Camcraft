//! What the flutes left of a column (#9716), for law (c4) and its re-reads. Our own reading of the shop rule that the axial depth
//! of cut stays within the flute length (machine-tool handbooks), on the verifier's rest model; no vendor source consulted.
//!
//! [`Rest::surface_before`] reads a column that the cutter passed as cleared from the tip to the sky. The flutes clear it only
//! from the tip up to their own length. In stock that stands higher, the rest of the column stays over them, and a neck thinner
//! than the cutter meets it one move later: the edge of the cutter passes a column first, and the neck comes to it only when the
//! path has gone on by the gap between the two. In a path of moves shorter than that gap no move met both, and none was named.
//!
//! Here each earlier cut takes one span out of the column: from the lowest point of the cutting edge over it to the highest point
//! of the tip while the column was within its radius, and the flute length over that. The edge of a square end is at the tip. A
//! round corner or a point stands higher out from the axis ([`Cutter::lift_at`]), and the ring of stock under it stays. A plunge
//! or a ramp from over the stock thus clears the column whole, and the turns of a helix join when each falls by less than the
//! flutes. What no span takes still stands. The spans do not depend on the order of the cuts, and a path gives the same answer in
//! long moves and in short ones. Under the first span `surface_before` decides as it did: a column can only stand higher than it
//! reads, so a verdict can gain a conviction, never lose one.

use super::super::laws::dist2_seg;
use super::super::probe::Cutter;
use super::super::rest::{Cut, Rest};
use crate::cl::{Move, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Point3;

/// The cuts of `path` before the move `at`, with the length of their flutes.
pub(in crate::verify) struct Left<'r, 'c, 'a> {
    pub rest: &'r Rest<'c, 'a>,
    pub path: &'r Toolpath,
    /// The cutter whose edge made them ([`Cutter::judged`]).
    pub cutter: &'r Cutter,
    pub at: usize,
    pub tol: f64,
}

impl Left<'_, '_, '_> {
    /// Whether material stands in q's column more than the tolerance over `limit`, with `cap` the top of the column before the
    /// first cut.
    pub(in crate::verify) fn stands(&self, q: Point2, cap: f64, limit: f64) -> bool {
        let tool = self.rest.cx().tool;
        let more = tool.flute_len + self.tol;
        // The column is clear from the limit up to here.
        let mut clear = limit + self.tol;
        if cap <= clear || cap.is_nan() {
            return false; // no cut is read: over air no section of the part is asked
        }
        let (cuts, floor) = (self.rest.cut(), self.rest.island_threshold(q));
        // Each step looks for a cut that starts under `clear` and ends over it: first those proved under it, from the highest
        // down (in a ladder of levels the one next under it), then the sloped ones that were under it only in a part of their
        // run. When there is none, what is over `clear` stands.
        while cap > clear {
            let end = cuts.partition_point(|c| c.2 <= clear);
            let top = |k: usize| {
                let c = cuts.get(k)?;
                let m = self.path.moves.get(c.3).filter(|_| c.3 < self.at)?;
                // The ends hold each point of a move: no reading of the column for a cut that is too low or too high.
                let near = m.from.z.min(m.to.z) <= clear && m.from.z.max(m.to.z) + more > clear;
                (near && self.rest.clears(c, q)).then(|| self.high_over(m, c, q, clear))?.filter(|high| high + more > clear)
            };
            let next = self.rest.index.near_down(q, floor, end).find_map(top);
            let next = next.or_else(|| (!self.stands_if_cut_whole(q, limit)).then(|| self.rest.index.near(q, end).find_map(top))?);
            match next {
                Some(high) => clear = high + more,
                None => return true,
            }
        }
        false
    }

    /// The reading before #9716, each cut column cleared whole: whether law (c4) named a move without the length of the flutes.
    pub(in crate::verify) fn stands_if_cut_whole(&self, q: Point2, limit: f64) -> bool {
        self.rest.surface_before(q, self.at) > limit + self.tol
    }

    /// How high over the tip the edge stands at `d` from the axis.
    fn lift(&self, d: f64) -> f64 {
        self.cutter.lift_at(d.min(self.cutter.radius))
    }

    /// The highest point of the tip with q in reach, on the pieces of the move `m` of the cut `c` whose edge starts at `clear` or
    /// under it: the flutes took the column from there up with no gap. `None` when no piece does.
    fn high_over(&self, m: &Move, c: &Cut, q: Point2, clear: f64) -> Option<f64> {
        let (z0, z1) = (m.from.z, m.to.z);
        // At its nearest point to q the tip is at the plane of the cut or under it.
        let proved = c.2 <= clear && c.2 + self.lift(dist2_seg(q, c.0, c.1).sqrt()) <= clear;
        if z0 == z1 || !(z0.is_finite() && z1.is_finite()) {
            return proved.then_some(c.2);
        }
        let r = self.rest.cx().tool.radius + 1e-9;
        let chords = if m.arc.is_some() { m.segments3(self.tol) } else { vec![(m.from, m.to)] };
        let pieces = chords.iter().filter_map(|&(a, b)| stay(a, b, q, r)).filter(|&(a, b)| self.starts_under(a, b, q, clear));
        pieces.map(|(a, b)| a.z.max(b.z)).chain(proved.then_some(z0.min(z1))).reduce(f64::max)
    }

    /// Whether the edge over q comes down to `clear` on the way from `a` to `b`. On a slope the lowest tip and the nearest one are
    /// two places, so the height is read at places where the tool was. A place that is not found holds the stock.
    fn starts_under(&self, a: Point3, b: Point3, q: Point2, clear: f64) -> bool {
        let low = a.z.min(b.z);
        if low > clear {
            return false;
        }
        if self.lift(self.cutter.radius) <= 0.0 {
            return true; // a square end
        }
        let edge = |t: f64| {
            let p = along(a, b, t);
            p.z + self.lift((p.x - q.x).hypot(p.y - q.y))
        };
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let l2 = dx * dx + dy * dy;
        let near = if l2 > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
        if [0.0, near, 1.0].into_iter().any(|t| edge(t) <= clear) {
            return true;
        }
        let p = along(a, b, near);
        if low + self.lift((p.x - q.x).hypot(p.y - q.y)) > clear {
            return false; // the lowest tip at the nearest place would not do
        }
        // Between the nearest place and the low end the height falls, then rises.
        let (mut lo, mut hi) = if a.z < b.z { (0.0, near) } else { (near, 1.0) };
        for _ in 0..STEPS {
            let (s, t) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
            let (es, et) = (edge(s), edge(t));
            if es <= clear || et <= clear {
                return true;
            }
            if es < et { hi = t } else { lo = s }
        }
        false
    }
}

/// The steps of the search for the lowest edge on a slope: the last one is under a thousandth of the way.
const STEPS: usize = 20;

/// The part of the chord `a` to `b` with q within `r`, as its two ends.
fn stay(a: Point3, b: Point3, q: Point2, r: f64) -> Option<(Point3, Point3)> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (wx, wy) = (a.x - q.x, a.y - q.y);
    let (l2, half, c) = (dx * dx + dy * dy, wx * dx + wy * dy, wx * wx + wy * wy - r * r);
    let (t0, t1) = if l2 > 0.0 {
        let disc = half * half - l2 * c;
        if disc < 0.0 || disc.is_nan() {
            return None;
        }
        let root = disc.sqrt();
        (((-half - root) / l2).max(0.0), ((-half + root) / l2).min(1.0))
    } else {
        // Straight down or up: the whole chord or nothing.
        if c > 0.0 || c.is_nan() {
            return None;
        }
        (0.0, 1.0)
    };
    (t0 <= t1).then(|| (along(a, b, t0), along(a, b, t1)))
}

/// The point at the share `t` of the way from `a` to `b`.
fn along(a: Point3, b: Point3, t: f64) -> Point3 {
    Point3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)
}

#[cfg(test)]
#[path = "kerf_left_tests.rs"]
mod tests;
