//! What the earlier cuts of a LEANING tool took from a bar that lies (#9421).
//!
//! The rest model reads each cut as that of an upright tool, so the metal that the
//! flank of a leaning tool took is still there in it. A rapid that leaves such a cut
//! starts in that place. Here a piece of a column is gone only where one earlier cut
//! went through all of it, at a pose that the tool had.
//!
//! - Only the cutting part gives credit: no pilot, no shank, no holder, and no
//!   undercut tool.
//! - The depth is the one that the contact of the rapid is read with
//!   ([`super::swept::pen`]), and it has to be over the same allowance. So a rapid that
//!   starts at the pose where the cut ended has no contact in what that cut took.
//! - Where the pose changes along the cut, a piece of the way is read at the pose of
//!   its middle, and it needs more depth by the most that the pose strays from it. The
//!   pose at the end of each piece is exact. A turn from or to a tool that is level or
//!   points up can go either way round (#9729): only the pose at its end gives credit.
//! - That stray (and the one of a chord of an arc) can move the tool along its axis
//!   too. So a point is read that much lower on the tool, where it is thinner, and the
//!   cutting part ends that much lower.
//! - The set of points that deep in one convex atom along one straight way is convex:
//!   a segment, or a box, with its corners in it is all in it.
//! - Bounded: past a limit the metal stands.
//!
//! Provenance: our own rest-model geometry; the sweep is that of [`super::swept`]
//! (Minkowski sweep, textbook).

use super::midpose::{self, Pose};
use super::probe::{Atom, Cutter, Frame};
use super::rest::Rest;
use super::swept::{Body, pen_over};
use super::upright::is_upright;

use crate::cl::{Move, Toolpath, normalize_axis};
use crate::geo2d::Point2;
use crate::geometry::Point3;

/// The most pieces of ways that one rapid reads, from the last cut before it back.
const MOST_SWEEPS: usize = 1 << 15;
/// The most reads of a piece that one rapid may need.
const MOST_READS: usize = 1 << 25;
/// Two depths nearer than this (mm) are one.
const SAME: f64 = 1e-6;
/// The least Z of a pose over the level: between two of those a machine has one way round.
const OVER_LEVEL: f64 = 1e-6;

/// The tool along one straight piece of a cut, in one pose.
struct Sweep {
    frame: Frame,
    way: [f64; 3],
    /// How far the real tool can stray from this one, mm.
    stray: f64,
    /// The depth that a point needs to be gone: over the allowance and the stray.
    need: f64,
    lo: Point3,
    hi: Point3,
}

/// The cuts of a leaning tool near one rapid.
pub(super) struct PosedCuts {
    atoms: Vec<Atom>,
    sweeps: Vec<Sweep>,
    /// The sweep that took the last piece: the next one is most often in it too.
    last: usize,
    reads: usize,
    pts: Vec<[f64; 2]>,
}

impl PosedCuts {
    /// The cuts before move `upto` that can reach the footprint `d` along `a -> b`.
    /// A contact not deeper than `allow` is none.
    pub(super) fn near(rest: &Rest, (path, poses): (&Toolpath, &[(Pose, Pose)]), cutter: &Cutter, (a, b, d): (Point2, Point2, f64), upto: usize, allow: f64) -> Self {
        let mut out = Self { atoms: Vec::new(), sweeps: Vec::new(), last: 0, reads: 0, pts: Vec::with_capacity(16) };
        let (from, top) = (cutter.pilot_band() - 1e-9, cutter.flute_len + 1e-9);
        if cutter.undercut.is_none() {
            out.atoms = cutter.atoms().into_iter().filter(|x| x.z0 >= from && x.z1 <= top).collect();
        }
        if out.atoms.is_empty() {
            return out;
        }
        let mut at: Vec<usize> = rest.near_capsule(a, b, d + cutter.radius + cutter.flute_len).into_iter().filter_map(|k| rest.cut().get(k)).map(|c| c.3).filter(|&i| i < upto).collect();
        at.sort_unstable_by(|a, b| b.cmp(a));
        at.dedup();
        for i in at {
            let Some(m) = path.moves.get(i) else { continue };
            out.add(m, poses.get(i).copied().unwrap_or((m.axis, m.axis)), cutter, (rest.cx().gouge_tol, allow));
            if out.sweeps.len() >= MOST_SWEEPS {
                break;
            }
        }
        out
    }

    /// The pieces of the way of one cut. An upright cut is in the rest model already.
    fn add(&mut self, m: &Move, (from, to): (Pose, Pose), cutter: &Cutter, (tol, allow): (f64, f64)) {
        let up = [0.0, 0.0, 1.0];
        // A pose that is no direction gives no credit.
        let axis = |p: Pose| p.map_or(Some(up), normalize_axis);
        let (Some(a0), Some(a1)) = (axis(from), axis(to)) else { return };
        if is_upright(&a0) && is_upright(&a1) {
            return;
        }
        // The chords of an arc stray from it by up to the tolerance of the chords.
        let tol = if tol.is_finite() && tol > 0.0 { tol } else { 0.01 };
        let chord = if m.arc.is_some() { tol } else { 0.0 };
        // The farthest point of the cutting part from the tip.
        let far = cutter.flute_len.hypot(cutter.radius);
        if midpose::change(from, to).is_none() {
            for (p, q) in m.segments3(tol) {
                self.push((p, q), a1, (allow, chord), cutter);
            }
        } else if a0[2] > OVER_LEVEL && a1[2] > OVER_LEVEL {
            for iv in midpose::intervals(m, a0, a1, cutter.flute_len, tol) {
                self.push((iv.p0, iv.p1), iv.am, (allow, chord + iv.swing * far), cutter);
                self.push((iv.p1, iv.p1), iv.a1, (allow, chord), cutter);
            }
        }
        self.push((m.to, m.to), a1, (allow, 0.0), cutter);
    }

    fn push(&mut self, (p, q): (Point3, Point3), axis: [f64; 3], (allow, stray): (f64, f64), cutter: &Cutter) {
        let need = allow + stray;
        if !(p.is_finite() && q.is_finite() && need.is_finite()) {
            return;
        }
        let frame = Frame::new(p, Some(axis).filter(|a| !is_upright(a)));
        let (r, l) = (cutter.radius, cutter.flute_len);
        let end = |k: usize, p: f64, q: f64| (p.min(q) + (axis[k] * l).min(0.0) - r, p.max(q) + (axis[k] * l).max(0.0) + r);
        let (x, y, z) = (end(0, p.x, q.x), end(1, p.y, q.y), end(2, p.z, q.z));
        self.sweeps.push(Sweep { frame, way: frame.local(q), stray, need, lo: Point3::new(x.0, y.0, z.0), hi: Point3::new(x.1, y.1, z.1) });
    }

    /// Whether one cut took all of the convex piece with these corners.
    pub(super) fn took(&mut self, corners: &[Point3]) -> bool {
        if self.last_took(corners) {
            return true;
        }
        for k in 0..self.sweeps.len() {
            if self.reads > MOST_READS {
                return false;
            }
            if self.took_by(k, corners) {
                self.last = k;
                return true;
            }
        }
        false
    }

    /// [`Self::took`] by the cut that took the last piece only.
    pub(super) fn last_took(&mut self, corners: &[Point3]) -> bool {
        self.reads <= MOST_READS && self.took_by(self.last, corners)
    }

    fn took_by(&mut self, k: usize, corners: &[Point3]) -> bool {
        let Self { atoms, sweeps, reads, pts, .. } = self;
        let Some(s) = sweeps.get(k) else { return false };
        *reads += 1;
        let inside = |p: &Point3| p.x >= s.lo.x && p.x <= s.hi.x && p.y >= s.lo.y && p.y <= s.hi.y && p.z >= s.lo.z && p.z <= s.hi.z;
        if !corners.iter().all(inside) {
            return false;
        }
        // The point is read lower by the stray, so the top comes down by two of them.
        let top = atoms.iter().map(|a| a.z1).fold(0.0, f64::max) - 2.0 * s.stray;
        atoms.iter().any(|a| {
            let a = Atom { z1: a.z1.min(top), ..*a };
            corners.iter().all(|&p| {
                let at = s.frame.seg(p, p).map(|[x, y, z]| [x, y, z - s.stray]);
                pen_over(&Body::from_edge(&at, s.way), &a, s.need, s.need, pts) >= s.need - SAME
            })
        })
    }
}

#[cfg(test)]
#[path = "posed_cuts_tests.rs"]
mod tests;
