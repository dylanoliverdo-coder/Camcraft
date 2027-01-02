//! A closed polygon of a HATCH boundary or of a sketch chain, and what the HATCH reading asks of it
//! (#10168).
//!
//! Provenance: our own code over elementary plane geometry: the winding number, the distance of a
//! point from a line segment, and the part of a line that is near a segment.
//!
//! Each loop over the vertices is paid from [`Work`] before it runs, so a damaged file ends with an
//! answer and not with a hang.

use super::pieces;
use crate::drawing::{Entity2D, HatchVertex};
use crate::geo2d::Point2;

pub(super) type Edge = (Point2, Point2);

/// What one vertex of a boundary costs when it is made: it stays in memory.
const VERTEX_COST: usize = 40;

/// The work that is left; `None` when the drawing went past the limit.
pub(super) struct Work(pub usize);

impl Work {
    pub fn spend(&mut self, a: usize, b: usize) -> Option<()> {
        self.0 = self.0.checked_sub(a.checked_mul(b)?)?;
        Some(())
    }
}

/// A closed polygon with its extents.
pub(super) struct Ring {
    pub points: Vec<Point2>,
    pub lo: Point2,
    pub hi: Point2,
    /// How far the polygon can stand from its curve.
    pub error: f64,
}

impl Ring {
    pub fn new(points: Vec<Point2>, error: f64) -> Option<Ring> {
        let first = *points.first()?;
        let (lo, hi) = points.iter().fold((first, first), |(lo, hi), p| {
            (Point2::new(lo.x.min(p.x), lo.y.min(p.y)), Point2::new(hi.x.max(p.x), hi.y.max(p.y)))
        });
        Some(Ring { points, lo, hi, error })
    }

    /// The polygon of a boundary path, with a sagitta of at most `sag`.
    pub fn of_path(path: &[HatchVertex], sag: f64, work: &mut Work) -> Option<Ring> {
        let mut points = Vec::new();
        for (piece, v) in pieces(path)?.iter().zip(path) {
            work.spend(1, VERTEX_COST)?;
            points.push(v.at);
            if let Entity2D::Arc { center, radius, start_angle, sweep_angle } = *piece {
                let step = 2.0 * (1.0 - (sag / radius).min(0.5)).acos();
                let steps = (sweep_angle.abs() / step.max(1e-4)).ceil().clamp(4.0, 4096.0) as usize;
                work.spend(steps, VERTEX_COST)?;
                points.extend((1..steps).map(|k| {
                    let a = start_angle + sweep_angle * k as f64 / steps as f64;
                    Point2::new(center.x + radius * a.cos(), center.y + radius * a.sin())
                }));
            }
        }
        Ring::new(points, sag)
    }

    pub fn size(&self) -> usize {
        self.points.len()
    }

    pub fn edges(&self) -> impl Iterator<Item = Edge> {
        self.points.iter().copied().zip(self.points.iter().copied().cycle().skip(1))
    }

    pub fn distance(&self, p: Point2) -> f64 {
        self.edges().map(|e| distance(p, e)).fold(f64::INFINITY, f64::min)
    }

    /// Whether the path winds round `p`.
    pub fn holds(&self, p: Point2) -> bool {
        let winding = self.edges().fold(0_i64, |n, (a, b)| {
            let left = (b.x - a.x) * (p.y - a.y) - (p.x - a.x) * (b.y - a.y);
            match (a.y <= p.y, b.y <= p.y) {
                (true, false) if left > 0.0 => n + 1,
                (false, true) if left < 0.0 => n - 1,
                _ => n,
            }
        });
        winding != 0
    }

    /// The two polygons have the same course within `tol`: each point of each edge, not only each
    /// vertex. Two outlines can go through the same vertices and hold different places.
    pub fn same(&self, other: &Ring, tol: f64, work: &mut Work) -> Option<bool> {
        Some(self.follows(other, tol, work)? && other.follows(self, tol, work)?)
    }

    fn follows(&self, other: &Ring, tol: f64, work: &mut Work) -> Option<bool> {
        for edge in self.edges() {
            work.spend(other.size(), 1)?;
            let mut near: Vec<(f64, f64)> = other.edges().filter_map(|with| near_part(edge, with, tol)).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            let end = near.iter().fold(0.0_f64, |end, (from, to)| if *from <= end + 1e-9 { end.max(*to) } else { end });
            if end < 1.0 - 1e-9 {
                return Some(false);
            }
        }
        Some(true)
    }

    /// Some part of the edge `a`-`b` is deeper than `tol` in this polygon, or outside it with
    /// `inside` false.
    pub fn takes(&self, (a, b): Edge, inside: bool, tol: f64, work: &mut Work) -> Option<bool> {
        work.spend(self.size(), 1)?;
        let mut cuts = vec![0.0, 1.0];
        cuts.extend(self.edges().filter_map(|e| crossing((a, b), e)));
        cuts.sort_by(f64::total_cmp);
        let length = (b.x - a.x).hypot(b.y - a.y);
        let at = |t: f64| Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
        let last = cuts.len() - 2;
        for (i, w) in cuts.windows(2).enumerate() {
            // Between two crossings, each point of a short piece is near one of them.
            let short = i > 0 && i < last && (w[1] - w[0]) * length <= 2.0 * tol;
            if w[1] <= w[0] || short {
                continue;
            }
            let on = |k: u32| at(w[0] + (w[1] - w[0]) * f64::from(k) / 8.0);
            work.spend(self.size(), 3)?;
            if [4, 1, 7].iter().all(|k| self.holds(on(*k)) != inside) {
                continue;
            }
            work.spend(self.size(), 18)?;
            if (0..=8).any(|k| self.distance(on(k)) > tol && self.holds(on(k)) == inside) {
                return Some(true);
            }
        }
        Some(false)
    }

    /// Some part of the course of `other` is deeper than `tol` in this polygon, or outside it.
    pub fn takes_of(&self, other: &Ring, inside: bool, tol: f64, work: &mut Work) -> Option<bool> {
        for edge in other.edges() {
            if self.takes(edge, inside, tol, work)? {
                return Some(true);
            }
        }
        Some(false)
    }

    /// The parts of the ray from `from` along `(dx, dy)` that are in this polygon, as distances.
    pub fn on_ray(&self, from: Point2, (dx, dy): (f64, f64)) -> Vec<(f64, f64)> {
        let mut turns: Vec<(f64, i64)> = Vec::new();
        for (a, b) in self.edges() {
            let side = |p: Point2| dx * (p.y - from.y) - dy * (p.x - from.x);
            let along = |p: Point2| dx * (p.x - from.x) + dy * (p.y - from.y);
            let (sa, sb) = (side(a), side(b));
            if (sa <= 0.0) != (sb <= 0.0) {
                let t = along(a) + (along(b) - along(a)) * sa / (sa - sb);
                if t > 0.0 {
                    turns.push((t, if sb > sa { 1 } else { -1 }));
                }
            }
        }
        turns.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Far out the winding is 0, so at `from` it is the sum of all the turns.
        let mut winding: i64 = turns.iter().map(|t| t.1).sum();
        let (mut at, mut out) = (0.0, Vec::new());
        for (t, turn) in turns {
            if winding != 0 {
                out.push((at, t));
            }
            winding -= turn;
            at = t;
        }
        out
    }

    /// A point well in this polygon: the middle of the widest part of seven level lines.
    pub fn middle(&self) -> Option<Point2> {
        let mut best: Option<(f64, Point2)> = None;
        for k in 1..8 {
            // A little off the even parts, where drawings have their corners.
            let y = self.lo.y + (self.hi.y - self.lo.y) * (f64::from(k) + 0.013) / 8.0;
            let from = Point2::new(self.lo.x - 1.0, y);
            for (a, b) in self.on_ray(from, (1.0, 0.0)) {
                if best.is_none_or(|(width, _)| b - a > width) {
                    best = Some((b - a, Point2::new(from.x + (a + b) / 2.0, y)));
                }
            }
        }
        best.map(|(_, p)| p)
    }
}

fn distance(p: Point2, (a, b): Edge) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let square = dx * dx + dy * dy;
    let t = if square > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / square).clamp(0.0, 1.0) } else { 0.0 };
    (a.x + t * dx - p.x).hypot(a.y + t * dy - p.y)
}

/// Where the edge `e` meets the edge `with`, as a part of `e`.
fn crossing((a, b): Edge, (c, d): Edge) -> Option<f64> {
    let (ux, uy, vx, vy) = (b.x - a.x, b.y - a.y, d.x - c.x, d.y - c.y);
    let cross = ux * vy - uy * vx;
    let (t, s) = (((c.x - a.x) * vy - (c.y - a.y) * vx) / cross, ((c.x - a.x) * uy - (c.y - a.y) * ux) / cross);
    // Parallel edges give no finite value.
    ((0.0..=1.0).contains(&t) && (-1e-9..=1.0 + 1e-9).contains(&s)).then_some(t)
}

/// The part of the edge `e` that is within `tol` of the edge `with`. The distance from a segment
/// is convex along a line, so it is one part: the hull of the parts near the two ends of `with`
/// and beside it.
fn near_part((a, b): Edge, (c, d): Edge, tol: f64) -> Option<(f64, f64)> {
    let (ux, uy) = (b.x - a.x, b.y - a.y);
    let length = ux.hypot(uy);
    if length <= 0.0 {
        return (distance(a, (c, d)) <= tol).then_some((0.0, 1.0));
    }
    let round = |p: Point2| {
        let (px, py) = (p.x - a.x, p.y - a.y);
        let off = (ux * py - uy * px) / length;
        let half = (tol * tol - off * off).max(0.0).sqrt() / length;
        let mid = (ux * px + uy * py) / (length * length);
        (off.abs() <= tol).then_some((mid - half, mid + half))
    };
    let (vx, vy) = (d.x - c.x, d.y - c.y);
    let width = vx.hypot(vy);
    let beside = (width > 0.0).then(|| {
        let (px, py) = (a.x - c.x, a.y - c.y);
        let across = ((vx * py - vy * px) / width, (vx * uy - vy * ux) / width);
        let along = ((vx * px + vy * py) / width, (vx * ux + vy * uy) / width);
        clip(clip((0.0, 1.0), across, (-tol, tol))?, along, (0.0, width))
    });
    let hull = [round(c), round(d), beside.flatten()].into_iter().flatten().reduce(|p, q| (p.0.min(q.0), p.1.max(q.1)))?;
    let part = (hull.0.max(0.0), hull.1.min(1.0));
    (part.0 <= part.1).then_some(part)
}

/// The part of `(from, to)` where `start + slope * t` is in `(lo, hi)`.
fn clip((from, to): (f64, f64), (start, slope): (f64, f64), (lo, hi): (f64, f64)) -> Option<(f64, f64)> {
    if slope == 0.0 {
        return (lo..=hi).contains(&start).then_some((from, to));
    }
    let (p, q) = ((lo - start) / slope, (hi - start) / slope);
    let part = (from.max(p.min(q)), to.min(p.max(q)));
    (part.0 <= part.1).then_some(part)
}
