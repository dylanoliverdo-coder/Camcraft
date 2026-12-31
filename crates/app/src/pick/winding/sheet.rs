//! A sheet between closed bodies (#9414, #9433, #9477). A body with two sides and a gap
//! has two facets on each edge of the gap. Where closed bodies stand against that
//! edge, the count of its facets is even and they are on different sides, so
//! the edge alone shows no gap (`open_edge`).
//!
//! Two laws, asked at places on each facet:
//!
//! - **A facet of a closed body has the solid on one side, so no way leaves from
//!   that side without a crossing**, with one leg or with two ([`Mesh::held`]).
//!   A facet with a free way to the outside from each of its two sides has no
//!   solid behind it.
//! - **Each way from a place to the outside gives the count of the closed bodies
//!   that hold the place** ([`Held`]). At each wall that the way passes, a body
//!   starts or ends for each facet there. When two ways have no count in common,
//!   or the two sides of a facet do not fit the facets between them, closed
//!   bodies do not give this mesh. This shows a sheet that lies directly on a
//!   closed body, also with more bodies on the same line.
//!
//! Each doubt counts as a crossing, or as a way that says nothing. So a mesh of
//! closed bodies is not called open, with one exception: at a place where a body
//! is not thicker than the tolerance, its two walls are the two sides of a sheet.
//!
//! The count along one way is in `camcraft_geometry::geometry::closed_count`. Here
//! are the places and the ways to ask, with the facets near a way (`ray_index`).
//!
//! Provenance: the crossing of a ray with a closed surface (Jordan-Brouwer
//! separation; textbook point-in-polyhedron test, O'Rourke, "Computational
//! Geometry in C", 1998, ch. 7). Our own code, no vendor material.

use std::collections::HashSet;
use std::sync::Arc;

use super::open_edge::{Key, is_needle, key};
use crate::geometry::closed_count::{Held, Meet, held_along, meet, parallel, square_to};
use crate::geometry::{Point3, Triangle};
use crate::pick::ray_index;

/// The least part of a way that goes square away from the facet. A way that is
/// flatter runs along the facet, and it shows nothing.
const AWAY: f64 = 0.2;

/// The area of a facet for each place that is asked on it, in mm2. The places
/// are some 5 mm apart, so the part under a gap for a small tool gets one.
const AREA_OF_A_PLACE: f64 = 12.0;

/// A facet with no side longer than this is asked at one place only, in mm: the
/// places of its neighbours are close enough.
const SMALL: f64 = 4.0;

/// The most parts of one side of a facet: the time for one facet has a limit.
const MOST_PARTS: f64 = 32.0;

/// A place on a facet of `tris` that is a sheet: one that is free on its two
/// sides if there is one, because it is under the gap. The facets are read from
/// the lowest middle on, so the answer does not change from run to run.
pub(super) fn free_on_both_sides(tris: Vec<Triangle>, tol: f64) -> Option<Point3> {
    let tris: Arc<[Triangle]> = tris.into();
    // Equal facets, and the two sides of one facet, have the same places.
    let mut seen: HashSet<[Key; 3]> = HashSet::new();
    let mut new = |t: &Triangle| {
        let mut corners = [t.a, t.b, t.c].map(key);
        corners.sort_unstable();
        seen.insert(corners)
    };
    let mut from: Vec<(Point3, Point3, &Triangle)> = tris
        .iter()
        .filter(|t| !is_needle(t, tol) && new(t))
        .map(|t| (at_part(t, 1.0 / 3.0, 1.0 / 3.0), t.normal(), t))
        .filter(|(_, n, _)| n.dot(*n) > 0.0)
        .collect();
    from.sort_by(|(a, ..), (b, ..)| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)).then(a.z.total_cmp(&b.z)));
    let mesh = Mesh { tris: Arc::clone(&tris), tol };
    let mut at = None;
    for (_, n, t) in &from {
        for o in places(t) {
            match mesh.reads(o, *n) {
                Reads::Free => return Some(o),
                Reads::NoCount => at = at.or(Some(o)),
                Reads::Closed => {}
            }
        }
    }
    at
}

/// The point of `t` at the part `u` of the way to `b` and `v` of the way to `c`.
fn at_part(t: &Triangle, u: f64, v: f64) -> Point3 {
    let mix = |a: f64, b: f64, c: f64| a + (b - a) * u + (c - a) * v;
    Point3::new(mix(t.a.x, t.b.x, t.c.x), mix(t.a.y, t.b.y, t.c.y), mix(t.a.z, t.b.z, t.c.z))
}

/// The places to ask on `t`: one close to its middle, and the middles of equal
/// parts of it. The exact middle can lie on the other diagonal of an equal wall
/// behind it, and a line through an edge says nothing.
fn places(t: &Triangle) -> Vec<Point3> {
    let mut out = vec![at_part(t, 0.27, 0.40)];
    let [e, f, g] = [t.b - t.a, t.c - t.a, t.c - t.b];
    if [e, f, g].iter().all(|v| v.dot(*v) <= SMALL * SMALL) {
        return out;
    }
    let across = e.cross(f);
    let area = 0.5 * across.dot(across).sqrt();
    let parts = (area / AREA_OF_A_PLACE).sqrt().ceil().clamp(2.0, MOST_PARTS);
    let n = parts as usize;
    let part = |k: usize, thirds: f64| (k as f64 + thirds / 3.0) / parts;
    for i in 0..n {
        for j in 0..n - i {
            out.push(at_part(t, part(i, 1.0), part(j, 1.0)));
            if i + j + 1 < n {
                out.push(at_part(t, part(i, 2.0), part(j, 2.0)));
            }
        }
    }
    out
}

/// The point at the distance `k` along `d` from `o`.
fn along(o: Point3, d: Point3, k: f64) -> Point3 {
    Point3::new(o.x + d.x * k, o.y + d.y * k, o.z + d.z * k)
}

/// The six axes.
fn axes() -> impl Iterator<Item = Point3> {
    [1.0, -1.0].into_iter().flat_map(|v| [Point3::new(0.0, 0.0, v), Point3::new(v, 0.0, 0.0), Point3::new(0.0, v, 0.0)])
}

/// How a facet reads at one place.
enum Reads {
    /// Closed bodies can give it, or it is in doubt.
    Closed,
    /// No body is on its two sides.
    Free,
    /// No count of closed bodies gives it.
    NoCount,
}

struct Mesh {
    tris: Arc<[Triangle]>,
    tol: f64,
}

impl Mesh {
    /// The facet with the unit normal `n` at its place `o`.
    fn reads(&self, o: Point3, n: Point3) -> Reads {
        let tol = self.tol;
        let here: Vec<(Meet, &Triangle)> = ray_index::facets_near(&self.tris, along(o, n, -2.0 * tol), n, 2.0 * tol)
            .filter_map(|(_, t)| meet(t, o, n, tol).map(|m| (m, t)))
            .filter(|(m, _)| if m.near { m.lo <= tol && m.hi >= -tol } else { m.at.abs() <= tol })
            .collect();
        // One facet alone is no sheet: each edge of the mesh has an even count,
        // so a loop through this one facet crosses the mesh at one more place.
        if here.len() < 2 {
            return Reads::Closed;
        }
        let [above, below] = [1.0, -1.0].map(|s| {
            let last = here.iter().map(|(m, _)| m.at * s).filter(|at| *at <= tol).fold(0.0, f64::max);
            self.held(o, n, s, last)
        });
        if above.into_iter().chain(below).any(Held::impossible) {
            return Reads::NoCount;
        }
        let (Some(above), Some(below)) = (above, below) else { return Reads::Closed };
        if above == Held::NONE && below == Held::NONE {
            return Reads::Free;
        }
        // The count of facets is in doubt at an edge, and at the sharp edge of a body.
        let sure = here.iter().all(|(m, t)| !m.near && parallel(t, n));
        let walls = here.iter().map(|(m, t)| (m.at, *t)).collect();
        if sure && above.past_all(walls, tol).and(below).is_some_and(Held::impossible) {
            return Reads::NoCount;
        }
        Reads::Closed
    }

    /// How many closed bodies can hold the place directly beside `o`, on the side
    /// `s` of the facet with the normal `n`? No body when a straight way leaves the
    /// mesh: the normal, the six axes, or one of four flat ways. If none leaves,
    /// ways are read from a place on the normal: along the facet, along the axes and
    /// on along the normal. That place is in the middle between the next facet and
    /// `last`, the last one of those at the start. `None` if that is in doubt.
    fn held(&self, o: Point3, n: Point3, s: f64, last: f64) -> Option<Held> {
        let (u, w) = square_to(n);
        let up = along(Point3::ZERO, n, s);
        let flat = [(u, 1.0), (u, -1.0), (w, 1.0), (w, -1.0)]
            .map(|(e, v)| along(along(Point3::ZERO, up, 0.25), e, v * (1.0_f64 - 0.25 * 0.25).sqrt()));
        let Some(free) = self.first(o, up, n) else { return Some(Held::NONE) };
        let mut straight = axes().chain(flat).filter(|d| d.dot(up) >= AWAY);
        if straight.any(|d| self.first(o, d, n).is_none()) {
            return Some(Held::NONE);
        }
        // A facet closer than this is at the start. The place needs room on its two sides.
        let room = free - last;
        if free <= self.tol || room <= 0.5 * self.tol {
            return None;
        }
        // These ways are clear of the facet at each end of the first. The corners
        // are on one point each, so a closed body has no gap for a thinner way.
        let tol = self.tol.min(0.25 * room);
        let turn = along(o, up, last + 0.5 * room);
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let around = [(1.0, 0.0), (half, half), (0.0, 1.0), (-half, half), (-1.0, 0.0), (-half, -half), (0.0, -1.0), (half, -half)]
            .map(|(a, b)| along(along(Point3::ZERO, u, a), w, b));
        let mut read: Vec<Held> = Vec::new();
        for one in around.into_iter().chain(axes()).chain([up]).filter_map(|d| self.held_along(turn, d, tol)) {
            if one == Held::NONE {
                return Some(one);
            }
            read.push(one);
        }
        let (first, rest) = read.split_first()?;
        rest.iter().try_fold(*first, |held, one| held.and(*one))
    }

    /// [`held_along`] with the facets of the mesh that are near the way.
    fn held_along(&self, o: Point3, d: Point3, tol: f64) -> Option<Held> {
        let near = ray_index::facets_near(&self.tris, o, d, 2.0 * tol).map(|(_, t)| t);
        held_along(near, o, d, tol, self.tol)
    }

    /// The distance from `o` along `d` that has no crossing; `None` if the way
    /// leaves the mesh. `n` is the normal of the facet that `o` is on: a facet in
    /// that plane is the start itself or its other side, and the way leaves that
    /// plane at once. A facet within the tolerance of the way is a crossing.
    fn first(&self, o: Point3, d: Point3, n: Point3) -> Option<f64> {
        let tol = self.tol;
        let in_start = |t: &Triangle| [t.a, t.b, t.c].iter().all(|p| (*p - o).dot(n).abs() <= tol);
        ray_index::facets_near(&self.tris, o, d, 2.0 * tol)
            .filter(|(_, t)| !in_start(t))
            .filter_map(|(_, t)| meet(t, o, d, tol))
            .filter(|m| m.at > 0.0)
            .map(|m| if m.near { m.lo.max(0.0) } else { m.at })
            .reduce(f64::min)
    }
}

#[cfg(test)]
#[path = "sheet_tests.rs"]
mod tests;
