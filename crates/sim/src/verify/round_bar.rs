//! Issue #9335: the true round of a declared bar that does not stand upright, for the cutter's rapid law. Provenance: the standard section of a vertical line and a cylinder, and the circumscribed regular polygon; our own reading of the shop rule "never rapid into uncut stock"; no vendor material consulted.
//!
//! The mesh of a round stock stands inside its circle
//! ([`super::round_stock`]). On a bar that lies on its side the error has two
//! more parts. The outline of the stock is a union of slices, and no slice is
//! at the widest line, so the outline is narrower than the mesh too. And with a
//! side of the mesh on top, the bar is higher than its mesh. A cutter that goes
//! through that metal read as air: 0.3 mm deep on a 100 mm bar, 0.5 mm on 300 mm.
//!
//! The mesh itself says if it is such a bar: two hubs on the axis, and two rings
//! of points at one distance from it. The bar then has an exact height over each
//! point, so law (d) holds a tip that is under that height, and a tip that is
//! beside the bar or over it stays clear. The tool's radius does not grow.

use std::collections::HashMap;

use super::rapids::RINGS;
use super::rotary_geom::{Shape, V3, dot, p3, sub};
use crate::geo2d::Point2;
use crate::geometry::{Aabb, Point3, Triangle};

/// The fewest sides of a mesh that is read as a round.
const LEAST_SIDES: usize = 16;

/// The sides of [`RoundBar::solid`]. It stands 0.003 mm out of a 300 mm bar.
const SOLID_SIDES: usize = 512;

/// The points of [`RoundBar::rims`] on each end. The top between two of them is
/// 0.0002 mm under that of a 300 mm bar.
const RIM_POINTS: usize = 2048;

/// An axis nearer to level (or to upright) than this is level (or upright).
const LEVEL: f64 = 1e-9;

/// How far in from the end of the bar the march has its station there, mm.
const END: f64 = 1e-6;

/// A round bar: its axis from `start` over `length`, and its radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoundBar {
    start: Point3,
    axis: Point3,
    length: f64,
    radius: f64,
    /// The sides of its mesh.
    sides: usize,
}

/// `p + d * t`.
fn along(p: Point3, d: Point3, t: f64) -> Point3 {
    Point3::new(p.x + d.x * t, p.y + d.y * t, p.z + d.z * t)
}

/// Point `k` of `n` on the circle of radius `r` about `hub`, in the plane of `u` and `v`.
fn rim_point(hub: Point3, (u, v): (Point3, Point3), r: f64, k: usize, n: usize) -> Point3 {
    let (s, c) = (std::f64::consts::TAU * (k % n) as f64 / n as f64).sin_cos();
    along(along(hub, u, r * c), v, r * s)
}

impl RoundBar {
    /// The bar that `facets` are the mesh of: the declared round stock in any
    /// rigid place. `None` for each other mesh. The caller asks only for a
    /// declared shape: a model that is a polygon is exact.
    #[must_use]
    pub fn of(facets: &[Triangle]) -> Option<Self> {
        let sides = facets.len() / 4;
        if sides < LEAST_SIDES || !facets.len().is_multiple_of(4) {
            return None;
        }
        // `+ 0.0` makes one key of the two zeros.
        let key = |p: &Point3| [p.x + 0.0, p.y + 0.0, p.z + 0.0].map(f64::to_bits);
        let mut uses: HashMap<[u64; 3], usize> = HashMap::new();
        let points = || facets.iter().flat_map(|t| [t.a, t.b, t.c]);
        for p in points() {
            *uses.entry(key(&p)).or_default() += 1;
        }
        let is_hub = |p: &Point3| uses.get(&key(p)) == Some(&sides);
        let start = points().find(is_hub)?;
        let end = points().find(|p| is_hub(p) && *p != start)?;
        if uses.len() != 2 * sides + 2 {
            return None;
        }
        let run = end - start;
        let length = run.dot(run).sqrt();
        if !(length.is_finite() && length > 0.0) {
            return None;
        }
        let axis = Point3::new(run.x / length, run.y / length, run.z / length);
        // The place of a point: along the axis, and its distance from it.
        let place = |p: Point3| {
            let t = (p - start).dot(axis);
            let off = p - along(start, axis, t);
            (t, off.dot(off).sqrt())
        };
        let radius = points().map(|p| place(p).1).fold(0.0, f64::max);
        let tol = 1e-6 * (radius + length);
        let ring = |p: Point3| {
            let (t, r) = place(p);
            (t.abs() <= tol || (t - length).abs() <= tol) && (r - radius).abs() <= tol
        };
        let round = radius.is_finite() && radius > tol && points().all(|p| is_hub(&p) || ring(p));
        round.then_some(Self { start, axis, length, radius, sides })
    }

    /// The bar in another frame: `to` moves a point there and keeps each length.
    #[must_use]
    pub fn moved(&self, to: impl Fn(Point3) -> Point3) -> Self {
        let start = to(self.start);
        let run = to(along(self.start, self.axis, self.length)) - start;
        let axis = Point3::new(run.x / self.length, run.y / self.length, run.z / self.length);
        Self { start, axis, ..*self }
    }

    /// The size of the axis seen from +Z: 1 for a bar that lies, 0 for one that stands.
    fn lying(&self) -> f64 {
        self.axis.x.hypot(self.axis.y)
    }

    /// Whether the bar stands upright. Its top is then flat and exact.
    #[must_use]
    pub fn is_upright(&self) -> bool {
        self.lying() <= LEVEL
    }

    /// The highest point of the bar.
    #[must_use]
    pub fn top(&self) -> f64 {
        self.start.z.max(self.start.z + self.axis.z * self.length) + self.radius * self.lying()
    }

    /// The box round the bar, along the axes of its frame (#9404, #9412).
    #[must_use]
    pub fn bounds(&self) -> Aabb {
        let (a, u) = (self.start, self.axis);
        let b = along(a, u, self.length);
        // A disc square to the axis goes out along X by the part of the axis across X.
        let half = Point3::new(u.y.hypot(u.z), u.x.hypot(u.z), u.x.hypot(u.y));
        let far = |low: f64, high: f64, half: f64| (low.min(high) - self.radius * half, low.max(high) + self.radius * half);
        let (x, y, z) = (far(a.x, b.x, half.x), far(a.y, b.y, half.y), far(a.z, b.z, half.z));
        Aabb { min: Point3::new(x.0, y.0, z.0), max: Point3::new(x.1, y.1, z.1) }
    }

    /// The round inside of the mesh, that touches the middle of each side (#9921).
    pub(super) fn inside(&self) -> Self {
        Self { radius: self.radius * (std::f64::consts::PI / self.sides as f64).cos(), ..*self }
    }

    /// The bar as one solid of the rotary law (#9852).
    pub(super) fn shape(&self) -> Shape {
        Shape::Cyl { p0: p3(self.start), ax: p3(self.axis), len: self.length, r: self.radius }
    }

    /// From where to where the bar goes along the unit `u`, from `o` (#9852).
    pub(super) fn along(&self, o: V3, u: V3) -> (f64, f64) {
        let (from, lean) = (dot(sub(p3(self.start), o), u), dot(p3(self.axis), u));
        // A disc square to the axis goes out along `u` by the part of `u` across the axis.
        let half = self.radius * (1.0 - lean * lean).max(0.0).sqrt();
        let to = from + lean * self.length;
        (from.min(to) - half, from.max(to) + half)
    }

    /// A way that no point of the bar is farther than, from the line or the
    /// point that `off` measures to (#9914).
    pub(super) fn farthest(&self, off: impl Fn(Point3) -> f64) -> f64 {
        off(self.start).max(off(along(self.start, self.axis, self.length))) + self.radius
    }

    /// The top of the bar over `q`; `None` where no metal is.
    pub(super) fn top_at(&self, q: Point2) -> Option<f64> {
        let (dx, dy) = (q.x - self.start.x, q.y - self.start.y);
        let k = dx * self.axis.x + dy * self.axis.y;
        // The round: a z^2 + 2 b z + c < 0, with z from the start of the axis.
        let (a, b, c) = (1.0 - self.axis.z * self.axis.z, -k * self.axis.z, dx * dx + dy * dy - k * k - self.radius * self.radius);
        let (mut lo, mut hi) = if a <= LEVEL * LEVEL {
            (c < 0.0).then_some((f64::NEG_INFINITY, f64::INFINITY))?
        } else {
            let root = b * b - a * c;
            let half = (root > 0.0).then(|| root.sqrt())?;
            ((-b - half) / a, (-b + half) / a)
        };
        // Its two ends: 0 <= k + z axis.z <= length.
        if self.axis.z.abs() <= LEVEL {
            if !(0.0..=self.length).contains(&k) {
                return None;
            }
        } else {
            let (u, v) = (-k / self.axis.z, (self.length - k) / self.axis.z);
            (lo, hi) = (lo.max(u.min(v)), hi.min(u.max(v)));
        }
        (lo < hi).then_some(self.start.z + hi)
    }

    /// The bar mirrored in the plane Z0: its top there is the underside here, less
    /// the sign.
    pub(super) fn upside_down(&self) -> Self {
        let turn = |p: Point3| Point3::new(p.x, p.y, -p.z);
        Self { start: turn(self.start), axis: turn(self.axis), ..*self }
    }

    /// The direction of the axis seen from +Z, and how far `c` is on its left.
    fn aside(&self, c: Point2) -> Option<((f64, f64), f64)> {
        let h = self.lying();
        let (ux, uy) = (self.axis.x / h, self.axis.y / h);
        let left = (c.y - self.start.y) * ux - (c.x - self.start.x) * uy;
        (h > LEVEL).then_some(((ux, uy), left))
    }

    /// The samples of the tool's footprint of radius `d` about `c` on the line
    /// to the axis, seen from +Z: one on each ring of
    /// [`super::rapids::footprint`], with the radius its lift is read at there,
    /// and the last one on the axis where the tool covers it.
    pub(super) fn toward(self, c: Point2, d: f64) -> impl Iterator<Item = (Point2, f64)> {
        let ring = move |k: usize| d * k as f64 / RINGS as f64;
        self.aside(c).into_iter().flat_map(move |((ux, uy), aside)| {
            let (far, side) = (aside.abs(), aside.signum());
            (1..=RINGS).filter(move |k| ring(*k) > 0.0 && ring(k - 1) < far).map(move |k| {
                let s = side * ring(k).min(far);
                (Point2::new(c.x + uy * s, c.y - ux * s), ring(k - 1))
            })
        })
    }

    /// The points of the line from `a` to `b` where it goes past an end of the bar.
    pub(super) fn ends_on(self, a: Point2, b: Point2) -> impl Iterator<Item = Point2> {
        let at = move |p: Point2| (p.x - self.start.x) * self.axis.x + (p.y - self.start.y) * self.axis.y;
        let (from, to) = (at(a), at(b));
        [END, self.length - END].into_iter().filter_map(move |end| {
            let t = (end - from) / (to - from);
            (0.0..=1.0).contains(&t).then(|| Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t))
        })
    }

    /// The box around the bar, seen from +Z.
    pub(super) fn shadow(&self) -> (Point2, Point2) {
        let end = along(self.start, self.axis, self.length);
        let wide = |axis: f64| self.radius * (1.0 - axis * axis).max(0.0).sqrt();
        let (x, y) = (wide(self.axis.x), wide(self.axis.y));
        (
            Point2::new(self.start.x.min(end.x) - x, self.start.y.min(end.y) - y),
            Point2::new(self.start.x.max(end.x) + x, self.start.y.max(end.y) + y),
        )
    }

    /// An upper bound of [`Self::top_at`] for each point nearer to `q` than `r`,
    /// on a bar in any place (#9421). `None` where the bar has no metal there.
    pub(super) fn top_near(&self, q: Point2, r: f64) -> Option<f64> {
        let (dx, dy) = (q.x - self.start.x, q.y - self.start.y);
        let Some(((ux, uy), aside)) = self.aside(q) else {
            return (dx.hypot(dy) - r < self.radius).then(|| self.top()); // it stands
        };
        let near = (aside.abs() - r).max(0.0);
        let half = (near < self.radius).then(|| (self.radius * self.radius - near * near).sqrt())?;
        // Along the bar, seen from +Z: an end face that leans reaches out by `out`.
        let (t, flat) = (dx * ux + dy * uy, self.lying());
        let out = half * self.axis.z.abs();
        if t + r < -out || t - r > self.length * flat + out {
            return None;
        }
        let slope = self.axis.z / flat;
        Some((self.start.z + t * slope + r * slope.abs() + half / flat).min(self.top()))
    }

    /// A closed solid of many sides that holds the bar, for the re-reads that
    /// clear a rapid. Its ends are the ends of the bar.
    #[must_use]
    pub fn solid(&self) -> Vec<Triangle> {
        let far = self.radius / (std::f64::consts::PI / SOLID_SIDES as f64).cos();
        let (u, v) = self.across();
        let end = along(self.start, self.axis, self.length);
        let at = |hub: Point3, k: usize| rim_point(hub, (u, v), far, k, SOLID_SIDES);
        (0..SOLID_SIDES)
            .flat_map(|k| {
                let (a, b, c, d) = (at(self.start, k), at(self.start, k + 1), at(end, k + 1), at(end, k));
                [Triangle::new(a, b, c), Triangle::new(a, c, d), Triangle::new(self.start, b, a), Triangle::new(end, d, c)]
            })
            .collect()
    }

    /// Points on the true round at the two ends of the bar: what a turn of the
    /// work, or a tool from any side, meets as its highest metal (#9400).
    #[must_use]
    pub fn rims(&self) -> Vec<Point3> {
        let across = self.across();
        let end = along(self.start, self.axis, self.length);
        [self.start, end].into_iter().flat_map(|hub| (0..RIM_POINTS).map(move |k| rim_point(hub, across, self.radius, k, RIM_POINTS))).collect()
    }

    /// Two directions of size 1 across the axis, square to each other.
    fn across(&self) -> (Point3, Point3) {
        // The world axis that is farthest from the bar's own gives the frame.
        let (x, y, z) = (self.axis.x.abs(), self.axis.y.abs(), self.axis.z.abs());
        let other = if z <= x && z <= y {
            Point3::new(0.0, 0.0, 1.0)
        } else if x <= y {
            Point3::new(1.0, 0.0, 0.0)
        } else {
            Point3::new(0.0, 1.0, 0.0)
        };
        let raw = self.axis.cross(other);
        let size = raw.dot(raw).sqrt();
        let u = Point3::new(raw.x / size, raw.y / size, raw.z / size);
        (u, self.axis.cross(u))
    }
}

#[cfg(test)]
#[path = "round_bar_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "bar_core_tests.rs"]
mod core_tests;
