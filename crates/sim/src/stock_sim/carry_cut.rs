//! One retained cut of a carried stock's history (#1805): its swept solid,
//! the columns it can reach and what it leaves of a vertical span.
//! Provenance: interval subtraction and the existing field sweep distance laws.

use std::sync::Arc;

use super::carry_exact::Frame;
use super::carry_history::{RAY_SPENT, Span};
use super::carry_profile::Profile;
use super::carry_spans::minus;
use super::field_sweep::Sweep;
use crate::geometry::Point3;

pub(super) const RAY_EPS: f64 = 0.0001;

#[derive(Clone)]
pub(super) enum Shape {
    Sweep(Arc<Sweep>),
    Cone(f64),
}

#[derive(Clone)]
pub(super) struct Cut {
    pub(super) frame: Frame,
    pub(super) shape: Shape,
    pub(super) profile: Arc<Profile>,
}

impl std::fmt::Debug for Cut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cut").field("frame", &self.frame).finish_non_exhaustive()
    }
}

/// Padding on a cut's reach, mm: a column on the box's edge is read.
const REACH_PAD: f64 = 1e-6;

impl Frame {
    /// Does the object's own +Z point along the reader's axis `i`, to the side `sign`?
    pub(super) fn open_to(&self, i: usize, sign: f64) -> bool {
        self.q[i][2] * sign > 0.0 && self.q[i][0] == 0.0 && self.q[i][1] == 0.0
    }
}

impl Cut {
    /// The reach of a cut whose bounds cannot be read: every column.
    pub(super) const OPEN: [f64; 4] = [f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY];

    /// The reader's columns this cut can reach, as `[x0, x1, y0, y1]`,
    /// never smaller than the cut: its move's box (an arc's whole circle
    /// in its plane, the helix's travel along the normal), widened by the
    /// tool's radius and lowered by it (a ball rides its centre path),
    /// open up its own tool axis (the tool reaches past the stock top:
    /// `Profile::floor` takes the whole column above the floor), through
    /// the cut's signed permutation. Unbounded where it cannot be read.
    pub(super) fn reach(&self) -> [f64; 4] {
        let m = &self.profile.motion;
        let (a, b) = (m.from, m.to);
        let mut lo = [a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)];
        let mut hi = [a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)];
        if let Some(arc) = m.arc {
            let (cu, cv) = arc.plane.center_uv(arc.center);
            let ((au, av, aw), (bu, bv, bw)) = (arc.plane.uvw(a), arc.plane.uvw(b));
            let rad = (au - cu).hypot(av - cv).max((bu - cu).hypot(bv - cv));
            let (p, q) = (arc.plane.point(cu - rad, cv - rad, aw.min(bw)), arc.plane.point(cu + rad, cv + rad, aw.max(bw)));
            for (i, (l, h)) in [(p.x, q.x), (p.y, q.y), (p.z, q.z)].into_iter().enumerate() {
                lo[i] = lo[i].min(l);
                hi[i] = hi[i].max(h);
            }
        }
        let r = self.profile.radius.max(0.0) + REACH_PAD;
        let lo = [lo[0] - r, lo[1] - r, lo[2] - r];
        let hi = [hi[0] + r, hi[1] + r, f64::INFINITY];
        let mut out = Self::OPEN;
        for i in 0..2 {
            let row = self.frame.q[i];
            let mut axes = (0..3).filter(|&j| row[j] != 0.0);
            let (Some(j), None) = (axes.next(), axes.next()) else {
                return Self::OPEN;
            };
            let t = if i == 0 { self.frame.t.x } else { self.frame.t.y };
            let (l, h) = if row[j] > 0.0 { (row[j] * lo[j], row[j] * hi[j]) } else { (row[j] * hi[j], row[j] * lo[j]) };
            out[2 * i] = l + t;
            out[2 * i + 1] = h + t;
        }
        if out.iter().any(|v| v.is_nan()) {
            return Self::OPEN;
        }
        out
    }

    /// Where this cut can leave a flank, along the reader's axis `i` (0 or 1, #9392).
    /// Nowhere for a flat tool on one level with its axis along the reader's X or Y:
    /// each face is level or upright. For a straight level move along `i`, only at its
    /// two ends: between them the section is the same at each place.
    pub(super) fn flanks(&self, i: usize) -> Vec<(f64, f64)> {
        let (m, reach) = (&self.profile.motion, self.reach());
        let (from, to) = (reach[2 * i], reach[2 * i + 1]);
        if reach == Self::OPEN || m.from.z != m.to.z || m.arc.is_some_and(|a| !a.plane.is_xy()) {
            return vec![(from, to)];
        }
        if self.profile.flat_endmill() && self.frame.q[2][2] == 0.0 {
            let q = self.frame.q;
            let axis_aligned = (0..2).all(|r| q[r].iter().filter(|v| v.abs() > 1e-6).count() <= 1);
            let straight_ortho = m.arc.is_none() && (m.from.x == m.to.x || m.from.y == m.to.y);
            if axis_aligned && straight_ortho {
                return Vec::new();
            }
            return vec![(from, to)];
        }
        let row = self.frame.q[i];
        let along = row[0] != 0.0 && m.from.y == m.to.y || row[1] != 0.0 && m.from.x == m.to.x;
        if m.arc.is_none() && along {
            let end = self.profile.radius.max(0.0) + REACH_PAD;
            return vec![(from, from + end), (to - end, to)];
        }
        vec![(from, to)]
    }

    /// The level floor that this cut leaves for sure, for a tool that comes in against
    /// the reader's axis `i` (0 or 1) from the side `sign`: two corners of a rectangle
    /// above which nothing stands. Only a straight level move along an axis has one
    /// here, under the level part of its tip.
    pub(super) fn floor_rect(&self, i: usize, sign: f64) -> Option<(Point3, Point3)> {
        let (m, core) = (&self.profile.motion, self.profile.core());
        let (a, b) = (m.from, m.to);
        if !self.open_to(i, sign) || m.arc.is_some() || a.z != b.z || core <= 0.0 || self.reach() == Self::OPEN {
            return None;
        }
        let (dx, dy) = match (a.x == b.x, a.y == b.y) {
            (true, false) => (core, 0.0),
            (false, true) => (0.0, core),
            _ => return None,
        };
        let (x0, x1, y0, y1) = (a.x.min(b.x) - dx, a.x.max(b.x) + dx, a.y.min(b.y) - dy, a.y.max(b.y) + dy);
        Some((self.frame.apply(Point3::new(x0, y0, a.z)), self.frame.apply(Point3::new(x1, y1, a.z))))
    }

    /// Does the tool come in against the reader's axis `i` (0 or 1), from the side
    /// `sign`? Then all that it cuts is open on that side.
    pub(super) fn open_to(&self, i: usize, sign: f64) -> bool {
        self.frame.open_to(i, sign)
    }

    /// Where an upright wall of this cut can stand along the reader's axis `i` (0 or
    /// 1): the ends of its reach, the inner side of an arc (a contour round a boss),
    /// and the two ends of an arc or a slanted move.
    pub(super) fn walls(&self, i: usize) -> Vec<f64> {
        let reach = self.reach();
        let mut out = vec![reach[2 * i], reach[2 * i + 1]];
        let row = self.frame.q[i];
        let row_norm = (row[0] * row[0] + row[1] * row[1] + row[2] * row[2]).sqrt();
        if reach == Self::OPEN || row_norm == 0.0 {
            return out;
        }
        let (m, r) = (&self.profile.motion, self.profile.radius.max(0.0));
        let slanted = m.arc.is_some() || m.from.x != m.to.x && m.from.y != m.to.y || row.iter().filter(|v| v.abs() > 1e-6).count() > 1;
        let xy_proj = row[0].hypot(row[1]);
        let shift = if i == 0 { self.frame.t.x } else { self.frame.t.y };
        let mut add_coord = |p: Point3, radius: f64| {
            let v = row[0] * p.x + row[1] * p.y + row[2] * p.z + shift;
            out.push(v - radius);
            out.push(v + radius);
        };
        if slanted {
            let r_here = r * xy_proj;
            for end in [m.from, m.to] {
                add_coord(end, r_here);
            }
        }
        if let Some(arc) = m.arc.filter(|a| a.plane.is_xy())
            && let Some(j) = (0..2).find(|&j| row[j].abs() > 1e-6)
        {
            let to = |p: Point3| (p.x - arc.center.x).hypot(p.y - arc.center.y);
            let rad = to(m.from).max(to(m.to));
            if rad > r {
                let center = if j == 0 { arc.center.x } else { arc.center.y };
                let r_here = (rad - r) * xy_proj;
                let v = row[j] * center + shift;
                out.push(v - r_here);
                out.push(v + r_here);
            }
        }
        out
    }

    /// What one piece of a ray costs beside this cut, as a number of pieces beside a
    /// level one (#9408): the distance to a cone, to a helix and to a slope with a corner
    /// radius is searched, not computed.
    pub(super) fn price(&self) -> usize {
        let m = &self.profile.motion;
        let slope = m.from.z != m.to.z;
        match &self.shape {
            Shape::Cone(_) if slope && m.arc.is_some() => 48,
            Shape::Cone(_) => 16,
            Shape::Sweep(_) if slope && (m.arc.is_some() || self.profile.corner.is_some()) => 16,
            Shape::Sweep(_) => 1,
        }
    }

    /// How far [`Cut::keep`] can leave stock that this cut takes, on a ray that
    /// is not along its axis: a helix is sampled (#9432).
    pub(super) fn residual(&self) -> f64 {
        self.distance(self.profile.motion.from).1
    }

    fn distance(&self, p: Point3) -> (f64, f64) {
        match &self.shape {
            Shape::Sweep(s) => (s.dist([0.0, 0.0, 1.0], p), s.residual()),
            Shape::Cone(cot) => self.profile.cone_distance(p, *cot),
        }
    }

    /// Only an interval proven wholly inside the swept tool is removed.
    /// Ambiguous surface intervals remain material, including sub-cell skins.
    /// `eps`: the shortest interval that is read. A read coarser than
    /// [`RAY_EPS`] also ends early beside a convex solid (#9392).
    pub(super) fn keep(&self, x: f64, y: f64, span: Span, eps: f64, budget: &mut usize, out: &mut Vec<Span>) -> Result<(), String> {
        let (p, direction) = self.frame.ray(x, y);
        // Along the cutter's own axis: its floor. A slanted ray (#5435)
        // takes the subdivision below, a level one the flat span.
        if direction[0] == 0.0 && direction[1] == 0.0 {
            let floor = self.profile.floor(p.x, p.y);
            if floor == f64::INFINITY {
                out.push(span);
                return Ok(());
            }
            if !floor.is_finite() {
                return Err("exact side-on carry read a non-finite tool floor".into());
            }
            let z = self.frame.apply(Point3::new(p.x, p.y, floor)).z;
            let kept = if direction[2] > 0.0 { (span.0, span.1.min(z)) } else { (span.0.max(z), span.1) };
            if kept.0 <= kept.1 {
                out.push(kept);
            }
            return Ok(());
        }
        if direction[2] == 0.0 && self.profile.straight_flat() {
            match self.profile.flat_span(p, direction) {
                Some(removed) => out.extend(minus(vec![span], removed)),
                None => out.push(span),
            }
            return Ok(());
        }
        // The section's chord holds along a level ray only: a slanted one
        // leaves the section's band, so it takes the subdivision (#5435).
        if direction[2] == 0.0
            && let Some(kept) = self
                .level_flat_keep(span, p, direction)
                .or_else(|| self.helical_flat_keep(span, p, direction))
        {
            out.extend(kept);
            return Ok(());
        }
        let mut pending = vec![span];
        while let Some((lo, hi)) = pending.pop() {
            if *budget == 0 {
                return Err(RAY_SPENT.into());
            }
            *budget -= 1;
            let mid = lo + (hi - lo) * 0.5;
            let half = (hi - lo) * 0.5;
            let p = self.frame.back(Point3::new(x, y, mid));
            let (d, residual) = self.distance(p);
            if !d.is_finite() {
                return Err("exact side-on carry read a non-finite tool distance".into());
            }
            let convex = match &self.shape {
                Shape::Sweep(s) => !matches!(s.as_ref(), Sweep::Arc(_) | Sweep::Lathe(_)),
                Shape::Cone(_) => self.profile.motion.arc.is_none(),
            };
            if convex {
                let a = self.distance(self.frame.back(Point3::new(x, y, lo))).0;
                let b = self.distance(self.frame.back(Point3::new(x, y, hi))).0;
                // A convex swept solid contains the whole segment between
                // two proven-inside endpoints, including a stock-edge tie.
                if a <= 0.0 && b <= 0.0 {
                    continue;
                }
                // The distance to a convex solid is convex along the ray, so
                // the middle and the ends bound it from below: a ray beside a
                // groove, in parallel with it, is settled at once.
                if eps > RAY_EPS && d.min(2.0 * d - a.max(b)) > residual {
                    out.push((lo, hi));
                    continue;
                }
            }
            if d + half < -1e-9 {
                continue;
            }
            if d - residual > half || hi - lo <= eps || mid == lo || mid == hi {
                out.push((lo, hi));
            } else {
                pending.push((mid, hi));
                pending.push((lo, mid));
            }
        }
        Ok(())
    }
}
