//! The posed stretches of one run of the multi-axis Deburr (#5636):
//! the run cut into its edge segments and stretches, the tips of a
//! stretch on each pass, and the mitre point where two tip lines meet.
//!
//! The law of the mitre. The tip line of a segment is its edge line
//! moved by the pose's tip offset. Two segments that meet at a vertex
//! with one axis have tip lines in one plane; where the run turns
//! toward the tool (#5636), the lines cross before the vertex on the
//! first and after it on the second. Where the run turns away from
//! the tool (#5943), they cross past the vertex on the first and
//! before it on the second (bounded by one tool diameter so sharp
//! reversals stay separate). The pass turns at that crossing. At the
//! vertex itself on an inward turn the cone would cut the next break
//! too deep by `d (1 - cos turn)`, with `d` the distance from the axis
//! to the wall.
//!
//! Provenance: mitred offset of a polyline (elementary line geometry)
//! and the cone tangency law of `deburr_pose`. Our own design notes;
//! no vendor material consulted.

use std::collections::HashMap;

use crate::finishing3d::{crease, DeburrParams};
use crate::geometry::Point3;

use super::deburr_clear;
use super::deburr_params::Steel;
use super::deburr_pose::{add, dot, scale, sub, unit, Cross, Lean, Pose};

/// The most posed stretches one edge segment is cut into.
const MAX_STRETCHES: usize = 256;
/// Two points nearer than this (squared, mm2) are one vertex. Matches
/// `cl::edge_volume::GAP` (1e-9 mm) so every seam joined by `deburr_ride`
/// receives seam corner credit in `EdgeBreakVolume`.
pub(super) const WELD2: f64 = 1e-18;
/// The tip lines of a joint meet within this distance, mm.
const MEET: f64 = 1e-9;

/// The kept edge segments by welded endpoint pair: plane, setback and
/// the whole (unclipped) edge.
pub(super) type Book = HashMap<((i64, i64, i64), (i64, i64, i64)), (Cross, f64, Point3, Point3)>;

pub(super) fn pair<K: Ord>(a: K, b: K) -> (K, K) {
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}

pub(super) fn dist2(a: Point3, b: Point3) -> f64 {
    dot(sub(a, b), sub(a, b))
}

/// How a joint turns from segment `a` into segment `b` relative to
/// the tool side of their chamfer planes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Turn {
    /// Straight or coplanar continuation.
    Straight,
    /// Turn toward the tool (concave inner corner, #5636).
    Toward,
    /// Turn away from the tool (convex outer corner, #5943).
    Away,
}

/// One side of a joint: the segment's plane, generatrix and travel.
#[derive(Clone, Copy)]
pub(super) struct Side {
    pub cr: Cross,
    pub g: Point3,
    pub t: Point3,
}

/// One posed stretch of a run: edge points, plane, setback, pose, the
/// whole edge of its segment in travel order, and its joints.
#[derive(Clone, Copy)]
pub(super) struct Station {
    pub p: Point3,
    pub q: Point3,
    pub cr: Cross,
    pub s: f64,
    pub pose: Pose,
    pub edge: (Point3, Point3),
    pub t: Point3,
    /// The index of its segment in the run.
    pub seg: usize,
    /// The segment before, when the stretch starts at a joint.
    pub from: Option<Side>,
    /// The segment after, when the stretch ends at a joint.
    pub to: Option<Side>,
}

impl Station {
    fn side(&self) -> Side {
        Side { cr: self.cr, g: self.pose.g, t: self.t }
    }

    /// The tips at the two ends of the stretch for the pass at setback
    /// `sk`: the mitre point at a joint, the plain tip elsewhere.
    /// `None` when a joint has no meeting point or leaves no travel.
    pub fn tips(&self, lean: &Lean, sk: f64) -> Option<(Point3, Point3)> {
        let own = self.side();
        let start = match &self.from {
            Some(o) => meet(lean, o, &own, self.p, sk)?.0,
            None => lean.tip(&self.cr, &self.pose, self.p, sk),
        };
        let end = match &self.to {
            Some(o) => meet(lean, &own, o, self.q, sk)?.0,
            None => lean.tip(&self.cr, &self.pose, self.q, sk),
        };
        let joined = self.from.is_some() || self.to.is_some();
        (!joined || dot(sub(end, start), self.t) > MEET).then_some((start, end))
    }
}

/// Classify the turn from `a` into `b` by how each segment's travel
/// leans relative to the other's outward chamfer normal. `None` for
/// an inconsistent twist or non-finite input.
pub(super) fn turn(a: &Side, b: &Side) -> Option<Turn> {
    let ba = dot(b.t, a.cr.n);
    let ab = dot(a.t, b.cr.n);
    if !ba.is_finite() || !ab.is_finite() {
        return None;
    }
    if ba.abs() <= MEET && ab.abs() <= MEET {
        let dn = sub(a.cr.n, b.cr.n);
        (dot(dn, dn) <= MEET * MEET).then_some(Turn::Straight)
    } else if ba > MEET && ab < -MEET {
        Some(Turn::Toward)
    } else if ba < -MEET && ab > MEET {
        Some(Turn::Away)
    } else {
        None
    }
}

/// The point where the tip line of `a` (which ends at vertex `v`) and
/// the tip line of `b` (which starts there) meet, together with the
/// turn direction. `None` for skew lines, reversals, twists, or an
/// outward mitre that extends past one tool diameter.
pub(super) fn meet(lean: &Lean, a: &Side, b: &Side, v: Point3, sk: f64) -> Option<(Point3, Turn)> {
    let kind = turn(a, b)?;
    let off = |s: &Side| sub(scale(s.cr.o1, sk), scale(s.g, 0.5 * lean.flank));
    let (da, db) = (off(a), off(b));
    let w = sub(db, da);
    let k = dot(a.t, b.t);
    let det = 1.0 - k * k;
    // Least squares of `da + la ta = db + mu tb`.
    let (la, mu) = if det > 1e-12 {
        let (p, q) = (dot(a.t, w), dot(b.t, w));
        ((p - k * q) / det, (k * p - q) / det)
    } else if k > 0.0 && kind == Turn::Straight {
        (0.0, 0.0)
    } else {
        return None;
    };
    let max_ext = 2.0 * lean.flank * lean.half.sin();
    let bounds = match kind {
        Turn::Straight => la.abs() <= MEET && mu.abs() <= MEET,
        Turn::Toward => la <= MEET && mu >= -MEET,
        Turn::Away => la >= -MEET && mu <= MEET && la <= max_ext && -mu <= max_ext,
    };
    let gap = sub(add(da, scale(a.t, la)), add(db, scale(b.t, mu)));
    let m = add(v, add(da, scale(a.t, la)));
    (bounds && dot(gap, gap) <= MEET * MEET && m.is_finite()).then_some((m, kind))
}

/// One edge segment of the run, in travel order.
pub(super) struct Seg {
    pub cr: Cross,
    pub s: f64,
    pub t: Point3,
    /// The whole edge, and the part of it inside the window.
    pub edge: (Point3, Point3),
    pub ends: (Point3, Point3),
    pub len: f64,
    /// Its place in the run's point list.
    pub win: usize,
    /// Its first and last stretch.
    pub first: usize,
    pub last: usize,
}

/// The run's segments and their stretches in travel order (the pose
/// left natural). A stretch is one tool diameter or less, so the axis
/// can turn near a local obstacle and back on one long edge segment.
pub(super) fn layout(run: &[Point3], book: &Book, w: f64, step: f64, lean: &Lean) -> (Vec<Seg>, Vec<Station>) {
    let (mut segs, mut out) = (Vec::new(), Vec::new());
    for (win, wnd) in run.windows(2).enumerate() {
        let (a0, b1) = (wnd[0], wnd[1]);
        let (Some(&(cr, s, e0, e1)), Some(t)) = (book.get(&pair(crease::vkey(a0, w), crease::vkey(b1, w))), unit(sub(b1, a0))) else {
            continue;
        };
        let edge = if dot(sub(e1, e0), t) >= 0.0 { (e0, e1) } else { (e1, e0) };
        let len = dist2(b1, a0).sqrt();
        let k = ((len / step).ceil() as usize).clamp(1, MAX_STRETCHES);
        let at = |i: usize| {
            if i == k {
                b1
            } else {
                add(a0, scale(sub(b1, a0), i as f64 / k as f64))
            }
        };
        let first = out.len();
        for i in 0..k {
            out.push(Station { p: at(i), q: at(i + 1), cr, s, pose: lean.natural(&cr, t), edge, t, seg: segs.len(), from: None, to: None });
        }
        segs.push(Seg { cr, s, t, edge, ends: (a0, b1), len, win, first, last: out.len() - 1 });
    }
    (segs, out)
}

/// Trim the edge itself along its line until the lowest tool point
/// (cone, shank and holder) stays above the bottom on every pass.
/// No endpoint is lowered.
pub(super) fn clipped(st: &Station, lean: &Lean, pose: &Pose, base: &DeburrParams, steel: Option<&Steel>) -> Option<Station> {
    let floor = deburr_clear::tool_floor(lean, pose, steel)?;
    let offset = base.sizing.pass_setbacks(st.s).map(|sk| lean.tip(&st.cr, pose, Point3::ZERO, sk).z + floor).fold(f64::INFINITY, f64::min);
    if !offset.is_finite() {
        return None;
    }
    let lo = base.bottom_z - offset;
    let mut out = Station { pose: *pose, ..*st };
    if st.p.z.min(st.q.z) < lo {
        if st.p.z.max(st.q.z) <= lo {
            return None;
        }
        let dz = st.q.z - st.p.z;
        let f = (lo - st.p.z) / dz;
        if !f.is_finite() || !(0.0..=1.0).contains(&f) {
            return None;
        }
        let at = add(st.p, scale(sub(st.q, st.p), f));
        if st.p.z < lo {
            out.p = at;
        } else {
            out.q = at;
        }
    }
    Some(out)
}
