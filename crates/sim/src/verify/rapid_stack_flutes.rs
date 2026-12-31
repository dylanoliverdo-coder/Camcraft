//! The flutes of law (d7) ([`super`], #9395): the cutter of a leaning tool as one solid of revolution with its real tip, the space that it sweeps on a straight cut, and the wall of the cut that a rapid comes out of. Our own reading: a vertical line against a convex body, by bisection (textbook convexity), with the tip shapes of [`super::super::probe`]; no vendor material consulted.

use super::super::midpose;
use super::super::probe::{Atom, Cutter};
use super::super::tilt_band::{line_meets, LineMeet};
use super::super::types::VerifyContext;
use super::super::upright::is_upright;
use super::meets::Rapid;
use super::{At, Pose, SCRAPE};

use crate::cl::{normalize_axis, MoveKind};
use crate::geo2d::Point2;
use crate::geometry::Point3;

/// Halvings of a bracket: a flute of 100 mm to less than 1e-6 mm.
const HALVINGS: usize = 30;
/// The most poses of the cut before one rapid; past it the rapid may not scrape,
/// so it can only be named.
const MAX_POSES: usize = 2_000_000;

/// The cutter from the tip to the top of the flutes. Its profile is concave, so
/// it is one convex solid, except over a pilot.
#[derive(Clone, Debug)]
pub(in crate::verify) struct Flutes {
    atoms: Vec<Atom>,
    /// What each radius is grown by.
    grow: f64,
    /// The largest radius, grown.
    pub(super) r: f64,
    pub(super) len: f64,
}

impl Flutes {
    /// The flutes of the judged cutter, each radius grown by `grow`. A pilot
    /// (a step in the profile) reads as the plain cylinder, which holds it.
    /// `None` is a tool with no flutes.
    pub(in crate::verify) fn of(cutter: &Cutter, grow: f64) -> Option<Self> {
        let len = cutter.flute_len;
        if len <= 0.0 {
            return None;
        }
        let atoms = if cutter.read_pilot().is_some() { Vec::new() } else { cutter.atoms() };
        let atoms = atoms.into_iter().filter(|a| a.z1 <= len + 1e-9).collect();
        // A radius that is no number can not be read, and the rapid is named.
        let r = if cutter.radius.is_finite() { (cutter.radius + grow).max(0.0) } else { f64::INFINITY };
        Some(Self { atoms, grow, r, len })
    }

    /// The radius at the height `s` over the tip, along the axis.
    fn rho(&self, s: f64) -> f64 {
        let at = self.atoms.iter().find(|a| s <= a.z1).or_else(|| self.atoms.last());
        at.map_or(self.r, |a| (a.rho(s) + self.grow).clamp(0.0, self.r))
    }

    /// The same flutes, each radius less by `by`.
    pub(super) fn less(&self, by: f64) -> Self {
        Self { atoms: self.atoms.clone(), grow: self.grow - by, r: (self.r - by).max(0.0), len: self.len }
    }

    /// Whether `p` is in the space that the flutes, each radius grown by `more`,
    /// sweep from the tip `p0` to `p1` on the unit axis `a`. How far the point
    /// stands out of a convex solid is convex along the way.
    pub(in crate::verify) fn sweep_holds(&self, (p0, p1): (Point3, Point3), a: &[f64; 3], p: Point3, more: f64) -> bool {
        let dot = |u: &[f64; 3], v: &[f64; 3]| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
        let d = [p.x - p0.x, p.y - p0.y, p.z - p0.z];
        let v = [p1.x - p0.x, p1.y - p0.y, p1.z - p0.z];
        // The part of the way on which the point is between the end faces.
        let (s, vs) = (dot(&d, a), dot(&v, a));
        let (lo, hi) = if vs == 0.0 {
            if s >= 0.0 && s <= self.len { (0.0, 1.0) } else { return false }
        } else {
            let (x, y) = (s / vs, (s - self.len) / vs);
            (x.min(y).max(0.0), x.max(y).min(1.0))
        };
        let out = |t: f64| {
            let w = [d[0] - t * v[0], d[1] - t * v[1], d[2] - t * v[2]];
            let s = dot(&w, a);
            (dot(&w, &w) - s * s).max(0.0).sqrt() - self.rho(s.clamp(0.0, self.len)) - more
        };
        lo <= hi && out(lowest_of(lo, hi, out)) <= 0.0
    }

    /// Whether the line `(dx, dy)` off the tip can meet the cylinder about the
    /// flutes: it stands no more than the radius beside the axis in plan. A
    /// place that is no number can not.
    fn near(&self, a: &[f64; 3], dx: f64, dy: f64) -> bool {
        let h2 = a[0] * a[0] + a[1] * a[1];
        let s = if h2 > 0.0 { ((dx * a[0] + dy * a[1]) / h2).max(0.0).min(self.len) } else { 0.0 };
        (dx - s * a[0]).hypot(dy - s * a[1]) <= self.r + 1e-9
    }

    /// [`Self::span`] of the cylinder about the flutes.
    fn cylinder(&self, a: &[f64; 3], dx: f64, dy: f64) -> Option<(f64, f64)> {
        let end = |a: &[f64; 3]| match line_meets(a, 0.0, self.r, self.len, dx, dy) {
            LineMeet::Miss => None,
            LineMeet::Hit { z_min } => Some(z_min),
            LineMeet::Enclosure { .. } => Some(f64::NAN),
        };
        // Upside down for its high end.
        Some((end(a)?, -end(&[a[0], a[1], -a[2]])?))
    }

    /// The heights over the tip at which the vertical line `(dx, dy)` off the
    /// tip is in the flutes on the unit axis `a`; `None` where it misses them.
    /// An axis that is no direction gives NaN, which is in stock.
    pub(super) fn span(&self, a: &[f64; 3], dx: f64, dy: f64) -> Option<(f64, f64)> {
        let (lo, hi) = self.cylinder(a, dx, dy)?;
        if self.atoms.iter().all(Atom::is_flat) || !(lo.is_finite() && hi.is_finite()) {
            return Some((lo, hi));
        }
        // How far the line stands out of the profile at a height: convex.
        let out = |u: f64| {
            let s = dx * a[0] + dy * a[1] + u * a[2];
            (dx * dx + dy * dy + u * u - s * s).max(0.0).sqrt() - self.rho(s.clamp(0.0, self.len))
        };
        let inside = lowest_of(lo, hi, out);
        if out(inside) > 0.0 {
            return None;
        }
        let border = |mut air: f64| {
            if out(air) <= 0.0 {
                return air;
            }
            let mut metal = inside;
            for _ in 0..HALVINGS {
                let mid = 0.5 * (air + metal);
                if out(mid) <= 0.0 { metal = mid } else { air = mid }
            }
            metal
        };
        Some((border(lo), border(hi)))
    }

    /// The lowest point of the flutes with the tip at `tip`; `None` upright.
    pub(super) fn lowest(&self, (tip, a): At) -> Option<Point3> {
        let h = a[0].hypot(a[1]);
        // The rim toward the lean's low side, at each height: convex.
        let s = lowest_of(0.0, self.len, |s| s * a[2] - self.rho(s) * h);
        let out = s + self.rho(s) * a[2] / h;
        let p = Point3::new(tip.x + a[0] * out, tip.y + a[1] * out, tip.z + s * a[2] - self.rho(s) * h);
        (h > 0.0 && p.is_finite()).then_some(p)
    }
}

/// Where the convex `f` is lowest on `lo..=hi`, the ends included.
fn lowest_of(lo: f64, hi: f64, f: impl Fn(f64) -> f64) -> f64 {
    let (mut a, mut b) = (lo, hi);
    for _ in 0..2 * HALVINGS {
        let third = (b - a) / 3.0;
        if f(a + third) <= f(b - third) { b -= third } else { a += third }
    }
    [lo, hi, 0.5 * (a + b)].into_iter().min_by(|x, y| f(*x).total_cmp(&f(*y))).unwrap_or(lo)
}

/// The cut that ends where a rapid starts, back to the rapid before it, as poses
/// of the flutes wider by [`SCRAPE`].
pub(super) struct Wall {
    wide: Flutes,
    at: Vec<At>,
}

impl Wall {
    /// The leaning feeds of the run of cuts just before `rapid`, those alone that
    /// come into the plan box `lo..hi`.
    pub(super) fn before(rapid: &Rapid<'_>, cx: &VerifyContext, (lo, hi): (Point2, Point2)) -> Option<Self> {
        let cutter = Cutter::judged(cx.tool, cx.cutter);
        // A pilot is read larger than it is, and that is no proof of a cut.
        if cutter.read_pilot().is_some() {
            return None;
        }
        // Grown by the model excess, as the rapid is read too.
        let wide = Flutes::of(&cutter, cx.model_excess.max(0.0) + SCRAPE)?;
        let reach = wide.len.hypot(wide.r);
        if !reach.is_finite() {
            return None;
        }
        let unit = |a: Pose| a.map_or(Some([0.0, 0.0, 1.0]), normalize_axis);
        // Between two places the cut is short by step^2 / 8 r: under 0.002 r.
        let fine = (wide.r / 8.0).clamp(0.02, 0.25);
        // Whether the box about `p` and `q` comes near the plan box.
        let near = |p: Point3, q: Point3| {
            p.x.max(q.x) >= lo.x - reach && p.x.min(q.x) <= hi.x + reach && p.y.max(q.y) >= lo.y - reach && p.y.min(q.y) <= hi.y + reach
        };
        let ahead = rapid.path.moves.get(..rapid.at)?;
        let run = ahead.iter().rposition(|m| m.kind == MoveKind::Rapid).map_or(0, |i| i + 1);
        let mut at: Vec<At> = Vec::new();
        for (m, pose) in ahead.iter().zip(rapid.poses).skip(run) {
            // An arc can leave the box of its two ends.
            if m.arc.is_none() && !near(m.from, m.to) {
                continue;
            }
            let (Some(a), Some(b)) = (unit(pose.0), unit(pose.1)) else { continue };
            if is_upright(&a) && is_upright(&b) {
                continue;
            }
            for iv in midpose::intervals(m, a, b, reach, cx.gouge_tol) {
                if !near(iv.p0, iv.p1) {
                    continue;
                }
                at.push((iv.p0, iv.a0));
                if iv.a0 == iv.a1 {
                    let (p, q) = (iv.p0, iv.p1);
                    let run = (q.x - p.x).hypot(q.y - p.y).hypot(q.z - p.z);
                    let n = (run / fine).ceil().clamp(1.0, 32.0);
                    let mid = |t: f64| Point3::new(p.x + (q.x - p.x) * t, p.y + (q.y - p.y) * t, p.z + (q.z - p.z) * t);
                    at.extend((1..n as usize).map(|k| (mid(k as f64 / n), iv.a0)));
                } else {
                    at.push((iv.pm, iv.am));
                }
                at.push((iv.p1, iv.a1));
                if at.len() > MAX_POSES {
                    return None;
                }
            }
        }
        (!at.is_empty()).then_some(Self { wide, at })
    }

    /// Whether the cut came within [`SCRAPE`] of the metal at `q` from `low` to
    /// `high`: that metal is its own wall.
    pub(super) fn scrapes(&self, q: Point2, (low, high): (f64, f64)) -> bool {
        self.at.iter().rev().any(|(tip, a)| {
            let (dx, dy) = (q.x - tip.x, q.y - tip.y);
            let span = if self.wide.near(a, dx, dy) { self.wide.span(a, dx, dy) } else { None };
            span.is_some_and(|(lo, hi)| tip.z + lo <= high && tip.z + hi >= low)
        })
    }
}

#[cfg(test)]
#[path = "rapid_stack_flutes_tests.rs"]
mod tests;
