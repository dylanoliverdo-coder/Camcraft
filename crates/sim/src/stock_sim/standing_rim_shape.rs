//! The shapes that [`super::standing_rim`] reads from above: the block of a
//! setup, and the distances of a column from a chord and from a strip (#9175).
//!
//! Provenance: plain plane geometry, our own.

use super::Dexel;
use crate::geo2d::Point2;
use crate::geometry::Point3;

/// The block that a setup is planned on, seen from above.
#[derive(Clone, Debug)]
pub enum OwnBlock {
    Box { lo: Point2, hi: Point2 },
    Round { center: Point2, radius: f64 },
    /// A block with no closed form: the columns of its grid, and `slack` round
    /// each of them.
    Grid { grid: Dexel, slack: f64 },
}

impl OwnBlock {
    pub(super) fn holds(&self, q: Point2) -> bool {
        match self {
            OwnBlock::Grid { grid, slack } => {
                let stands = |p: Point2| grid.col(p).is_some_and(|k| grid.top_at(k).is_finite());
                stands(q) || (*slack > 0.0 && round(q, *slack).into_iter().any(stands))
            }
            _ => self.holds_disc(q, 0.0),
        }
    }

    /// Whether the block goes on for `d` on each side of `q`.
    pub(super) fn holds_deep(&self, q: Point2, d: f64) -> bool {
        round(q, d).into_iter().all(|p| self.holds(p))
    }

    /// Whether a disc is all in the block. A grid cannot say it.
    pub(super) fn holds_disc(&self, q: Point2, r: f64) -> bool {
        const E: f64 = 1e-6;
        match self {
            OwnBlock::Box { lo, hi } => q.x - r >= lo.x - E && q.y - r >= lo.y - E && q.x + r <= hi.x + E && q.y + r <= hi.y + E,
            OwnBlock::Round { center, radius } => (q.x - center.x).hypot(q.y - center.y) + r <= radius + E,
            OwnBlock::Grid { .. } => false,
        }
    }
}

/// Eight points at `d` from `q`.
fn round(q: Point2, d: f64) -> [Point2; 8] {
    let s = d * std::f64::consts::FRAC_1_SQRT_2;
    [(d, 0.0), (-d, 0.0), (0.0, d), (0.0, -d), (s, s), (s, -s), (-s, s), (-s, -s)].map(|(x, y)| Point2::new(q.x + x, q.y + y))
}

pub(super) fn distance(q: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (q.x - a.x - t * dx).hypot(q.y - a.y - t * dy)
}

/// The lowest height of the tip on the part of the chord where `q` is within
/// `r` of it; `None` when it never is.
pub(super) fn low_over(q: Point2, a: Point3, b: Point3, r: f64) -> Option<f64> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (ex, ey) = (a.x - q.x, a.y - q.y);
    let l2 = dx * dx + dy * dy;
    let c = ex * ex + ey * ey - r * r;
    if l2 <= 1e-18 {
        return (c <= 0.0).then_some(a.z.min(b.z));
    }
    let half = ex * dx + ey * dy;
    let root = (half * half - l2 * c).max(0.0).sqrt();
    if half * half - l2 * c < 0.0 {
        return None;
    }
    let (t0, t1) = (((-half - root) / l2).max(0.0), ((-half + root) / l2).min(1.0));
    let z = |t: f64| a.z + t * (b.z - a.z);
    (t0 <= t1).then(|| z(t0).min(z(t1)))
}

/// From `q` to a parallelogram, 0 in it.
pub(super) fn strip_distance(q: Point2, strip: &[Point2; 4]) -> f64 {
    let edges = [(0, 1), (1, 2), (2, 3), (3, 0)].map(|(i, k)| (strip[i], strip[k]));
    let side = edges.map(|(a, b)| (b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x));
    // With no area each side is 0 or has two signs: the edges answer.
    if side.iter().all(|s| *s > 0.0) || side.iter().all(|s| *s < 0.0) {
        return 0.0;
    }
    edges.iter().map(|(a, b)| distance(q, *a, *b)).fold(f64::INFINITY, f64::min)
}

/// From the chord to the square of half edge `h` round `c`; 0 for a chord that
/// comes into it. A thin tool can go through a square and stay further than its
/// radius from the centre and from each corner (#9210).
pub(super) fn square_distance(c: Point2, h: f64, a: Point2, b: Point2) -> f64 {
    let apart = |p: f64, q: f64, m: f64| p.min(q) > m + h || p.max(q) < m - h;
    // How far the square reaches along the normal of the chord, times its length.
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let off = (dx * (c.y - a.y) - dy * (c.x - a.x)).abs() > h * (dx.abs() + dy.abs());
    if !apart(a.x, b.x, c.x) && !apart(a.y, b.y, c.y) && !off {
        return 0.0;
    }
    let end = |p: Point2| ((p.x - c.x).abs() - h).max(0.0).hypot(((p.y - c.y).abs() - h).max(0.0));
    let corners = [(-h, -h), (-h, h), (h, -h), (h, h)];
    corners.iter().map(|(x, y)| distance(Point2::new(c.x + x, c.y + y), a, b)).fold(end(a).min(end(b)), f64::min)
}
