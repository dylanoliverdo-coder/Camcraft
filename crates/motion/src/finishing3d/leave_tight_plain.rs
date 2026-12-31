//! #8072: the two plain checks of a place before `leave_tight` names it.
//! The place lies on the model's own facets, not on a lid over an opening.
//! And a plain search of where the grown ball can stand, with no push-out in
//! it, finds no stand nearer than the gate either.
//!
//! Provenance: our own; the drop of a ball down a column onto the faces,
//! edges and corners of facets is the textbook drop-cutter. No vendor
//! material consulted.

use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::{closest_pt_tri, dist, Ground, TOUCH};

/// The plain search reads a square of this many steps to each side of its
/// middle, `ROUNDS` times, each time about the best stand and `FINER` as wide.
const HALF: i32 = 40;
const ROUNDS: usize = 5;
const FINER: f64 = 0.15;

/// Whether `at` lies on a facet of `model`.
pub(super) fn on(model: &[Triangle], at: Point3) -> bool {
    let off = |v: f64, a: f64, b: f64, c: f64| v < a.min(b).min(c) - TOUCH || v > a.max(b).max(c) + TOUCH;
    model
        .iter()
        .filter(|t| !(off(at.x, t.a.x, t.b.x, t.c.x) || off(at.y, t.a.y, t.b.y, t.c.y) || off(at.z, t.a.z, t.b.z, t.c.z)))
        .any(|t| dist(closest_pt_tri(at, &[t.a, t.b, t.c]), at) <= TOUCH)
}

impl Ground<'_> {
    /// The centre height of a ball of radius `rho` that comes down the
    /// column at `(x, y)` until it meets a face, an edge or a corner of the
    /// model, or the bottom.
    pub(super) fn drop(&self, x: f64, y: f64, rho: f64) -> f64 {
        let mut z = self.bottom;
        for f in self.near(Point3::new(x, y, 0.0)) {
            let [a, b, c] = f.tri;
            // A facet whose box is farther than `rho` in plan is not met, and
            // one whose highest point holds the ball no higher than `z` adds
            // nothing: both are left out, and the height is the same.
            let out = |v: f64, a: f64, b: f64, c: f64| (a.min(b).min(c) - v).max(v - a.max(b).max(c)).max(0.0);
            let d2 = out(x, a.x, b.x, c.x).powi(2) + out(y, a.y, b.y, c.y).powi(2);
            if d2 > rho * rho * (1.0 + 1.0e-9) || a.z.max(b.z).max(c.z) + (rho * rho - d2).max(0.0).sqrt() + 1.0e-9 <= z {
                continue;
            }
            for (a, b) in [(a, b), (b, c), (c, a)] {
                let d2 = (a.x - x) * (a.x - x) + (a.y - y) * (a.y - y);
                if d2 <= rho * rho {
                    z = z.max(a.z + (rho * rho - d2).sqrt());
                }
                let (dx, dy, dz) = (b.x - a.x, b.y - a.y, b.z - a.z);
                let h = dx.hypot(dy);
                let (run, off) = (((x - a.x) * dx + (y - a.y) * dy) / h, ((x - a.x) * dy - (y - a.y) * dx) / h);
                if h < 1.0e-9 || off.abs() > rho {
                    continue; // an upright edge is met at its upper corner
                }
                // The ball's circle in the upright plane of the edge.
                let (w, l) = ((rho * rho - off * off).sqrt(), h.hypot(dz));
                if (0.0..=h).contains(&(run + w * dz / l)) {
                    z = z.max(a.z + dz * run / h + w * l / h);
                }
            }
            if f.m.is_finite() && f.m.z > 1.0e-9 {
                // The point of the facet's plane that the ball touches.
                let (px, py) = (x - rho * f.m.x, y - rho * f.m.y);
                let side = |p: Point3, q: Point3| (q.x - p.x) * (py - p.y) - (q.y - p.y) * (px - p.x);
                let (s0, s1, s2) = (side(a, b), side(b, c), side(c, a));
                if (s0 >= 0.0 && s1 >= 0.0 && s2 >= 0.0) || (s0 <= 0.0 && s1 <= 0.0 && s2 <= 0.0) {
                    z = z.max(a.z - (f.m.x * (px - a.x) + f.m.y * (py - a.y)) / f.m.z + rho * f.m.z);
                }
            }
        }
        z
    }

    /// How near a ball of radius `rho` that comes from above gets to `p`: the
    /// least over a square of stands about `p`, read again about the best one
    /// more closely. A gap of `fits` or less ends the search. The answer is
    /// the gap and the centre of the ball at that stand: the first stand, row
    /// by row, with the least gap. `tick` is asked before each row of stands
    /// and ends the search. The rows of one square are read as parts; a stand
    /// that is farther off in plan than the least gap so far is not read,
    /// which changes no answer.
    pub(super) fn plain(&self, p: Point3, rho: f64, fits: f64, tick: &(dyn Fn() -> Result<(), GenError> + Sync)) -> Result<(f64, Point3), GenError> {
        let stand = |x: f64, y: f64| Point3::new(x, y, self.drop(x, y, rho).max(p.z));
        let gap = |x: f64, y: f64| {
            if self.area.is_some_and(|a| !a.contains(Point2::new(x, y))) {
                return f64::INFINITY;
            }
            (dist(stand(x, y), p) - rho).max(0.0)
        };
        let steps: Vec<i32> = (-HALF..=HALF).collect();
        let (mut c, mut half, mut best) = ((p.x, p.y), rho + 0.5, f64::INFINITY);
        for _ in 0..ROUNDS {
            let (o, step, was) = (c, half / f64::from(HALF), best);
            // The least gap of each row under the least so far, at its first stand.
            let rows = crate::parallel::map_parts(&steps, |&i| {
                tick()?;
                let mut least = (was, o);
                for &j in &steps {
                    let (x, y) = (o.0 + step * f64::from(i), o.1 + step * f64::from(j));
                    if dist(Point3::new(x, y, p.z), p) - rho >= least.0 {
                        continue;
                    }
                    let v = gap(x, y);
                    if v < least.0 {
                        least = (v, (x, y));
                    }
                }
                Ok(least)
            })?;
            for (v, at) in rows {
                if v < best {
                    (best, c) = (v, at);
                }
            }
            if best <= fits {
                break;
            }
            half *= FINER;
        }
        Ok((best, stand(c.0, c.1)))
    }
}
