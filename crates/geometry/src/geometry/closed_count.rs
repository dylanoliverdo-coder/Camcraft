//! How many closed bodies can hold a place (#9477)? Read from the outside along
//! one way to the place: at each wall that the way passes, a body starts or ends
//! for each facet there. When two ways to one place have no count in common, no
//! set of closed bodies gives the mesh.
//!
//! The caller finds the facets near a way and passes them in, so this module has
//! no index of a mesh.
//!
//! Provenance: the crossing of a ray with a closed surface (Jordan-Brouwer
//! separation; textbook point-in-polyhedron test, O'Rourke, "Computational
//! Geometry in C", 1998, ch. 7). Our own code, no vendor material.

use super::{Point3, Triangle};

/// Two facets with an angle below this between them are parallel (a sine). The
/// rounding of an STL turns a facet of 1 mm by less.
const PARALLEL: f64 = 1e-4;

/// How many closed bodies can hold a place: `lo`, `lo + 2`, and so on to `hi`.
/// No count is possible when `lo` is more than `hi`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    lo: usize,
    hi: usize,
}

impl Held {
    /// The outside: no body is there.
    pub const NONE: Self = Self { lo: 0, hi: 0 };

    /// The counts behind a wall with `facets` facets at one place. Each facet is
    /// the wall of one body, and that body starts there or ends there.
    fn past(self, facets: usize) -> Self {
        let lo = if facets < self.lo {
            self.lo - facets
        } else if facets > self.hi {
            facets - self.hi
        } else {
            (facets - self.lo) % 2
        };
        Self { lo, hi: self.hi + facets }
    }

    /// The counts behind all of `walls`, from the one with the largest distance on.
    /// Facets at one place are counted together only if they are parallel: counted
    /// one by one they permit more, so a doubt here permits more too. A body that is
    /// thicker than `tol` never has its two walls at one place.
    #[must_use]
    pub fn past_all(self, mut walls: Vec<(f64, &Triangle)>, tol: f64) -> Self {
        walls.sort_by(|(a, _), (b, _)| b.total_cmp(a));
        let same = |(a, t): &(f64, &Triangle), (b, u): &(f64, &Triangle)| a - b <= tol && parallel(u, t.normal());
        let mut held = self;
        let mut rest = walls.as_slice();
        while let Some(wall) = rest.first() {
            let facets = rest.iter().take_while(|w| same(wall, w)).count().max(1);
            held = held.past(facets);
            rest = rest.get(facets..).unwrap_or_default();
        }
        held
    }

    /// The counts that are in the two. One of them is odd and the other is even
    /// only when a way missed a facet, and then the two say nothing.
    #[must_use]
    pub fn and(self, other: Self) -> Option<Self> {
        (self.lo % 2 == other.lo % 2).then(|| Self { lo: self.lo.max(other.lo), hi: self.hi.min(other.hi) })
    }

    #[must_use]
    pub fn impossible(self) -> bool {
        self.lo > self.hi
    }
}

/// How many closed bodies can hold `o`, read from the outside along the way
/// `d` from `o`? `o` is on no facet. `facets` has each facet of the mesh that is
/// within `tol` of the way; more facets do not change the answer. Facets not more
/// than `one_place` apart are at one place. `None` if the way passes within `tol`
/// of an edge.
pub fn held_along<'a>(facets: impl Iterator<Item = &'a Triangle>, o: Point3, d: Point3, tol: f64, one_place: f64) -> Option<Held> {
    let mut walls: Vec<(f64, &Triangle)> = Vec::new();
    for t in facets {
        match meet(t, o, d, tol) {
            Some(m) if m.near && m.hi > 0.0 => return None,
            Some(m) if !m.near && m.at > 0.0 => walls.push((m.at, t)),
            _ => {}
        }
    }
    Some(Held::NONE.past_all(walls, one_place))
}

/// Is `t` parallel to the facet with the unit normal `n`?
#[must_use]
pub fn parallel(t: &Triangle, n: Point3) -> bool {
    let off = n.cross(t.normal());
    off.dot(off) <= PARALLEL * PARALLEL
}

/// Two unit vectors square to the unit vector `d` and to each other.
#[must_use]
pub fn square_to(d: Point3) -> (Point3, Point3) {
    let flat = if d.x.abs() < 0.6 { Point3::new(1.0, 0.0, 0.0) } else { Point3::new(0.0, 1.0, 0.0) };
    let u = d.cross(flat);
    let len = u.dot(u).sqrt();
    let u = Point3::new(u.x / len, u.y / len, u.z / len);
    (u, d.cross(u))
}

/// Where a line meets a facet, as distances along the line.
pub struct Meet {
    pub at: f64,
    /// The first and the last corner of the facet.
    pub lo: f64,
    pub hi: f64,
    /// The line passes within the tolerance of a side of the facet.
    pub near: bool,
}

/// Does the line through `o` along the unit vector `d` cross `t`, or pass it
/// within `tol`?
#[must_use]
pub fn meet(t: &Triangle, o: Point3, d: Point3, tol: f64) -> Option<Meet> {
    let v = [t.a - o, t.b - o, t.c - o];
    // Seen along the line: the line is the point 0, 0.
    let (u, w) = square_to(d);
    let near = holds_zero(v.map(|q| (q.dot(u), q.dot(w))), tol)?;
    // The place on the line, kept between the corners: a steep facet that the
    // line passes beside has its plane far off.
    let ends = v.map(|q| q.dot(d));
    let (lo, hi) = ends.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), a| (lo.min(*a), hi.max(*a)));
    let plane = (v[1] - v[0]).cross(v[2] - v[0]);
    let at = plane.dot(v[0]) / plane.dot(d);
    let at = if at.is_finite() { at.max(lo).min(hi) } else { hi };
    Some(Meet { at, lo, hi, near })
}

/// Is the point 0, 0 in the triangle `p`, or within `tol` of it? The answer says
/// if it is within `tol` of a side.
fn holds_zero(p: [(f64, f64); 3], tol: f64) -> Option<bool> {
    let sides = [(p[0], p[1]), (p[1], p[2]), (p[2], p[0])];
    let turn = sides.map(|(a, b)| a.0 * b.1 - a.1 * b.0);
    let within = turn.iter().all(|c| *c >= 0.0) || turn.iter().all(|c| *c <= 0.0);
    // A triangle seen on its edge has no inside: only its sides count.
    let near = sides.iter().any(|(a, b)| {
        let e = (b.0 - a.0, b.1 - a.1);
        let len2 = e.0 * e.0 + e.1 * e.1;
        let k = if len2 > 0.0 { (-(a.0 * e.0 + a.1 * e.1) / len2).clamp(0.0, 1.0) } else { 0.0 };
        let off = (a.0 + e.0 * k, a.1 + e.1 * k);
        off.0 * off.0 + off.1 * off.1 <= tol * tol
    });
    let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[1].1 - p[0].1) * (p[2].0 - p[0].0);
    (near || (within && area != 0.0)).then_some(near)
}

#[cfg(test)]
#[path = "closed_count_tests.rs"]
mod tests;
