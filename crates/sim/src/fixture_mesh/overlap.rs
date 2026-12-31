//! Do two closed solids share volume (#9034)? Two bars that cross have
//! no facet centre of the one inside the other, so a test of facet
//! centres alone calls them clear. This one starts where the two
//! surfaces cross, which does not depend on the number of facets.
//!
//! Provenance: the triangle-triangle crossing segment is the plane-interval
//! method of Moller, "A Fast Triangle-Triangle Intersection Test",
//! J. Graphics Tools 2(2), 1997; the pair search is the BVH query of
//! Ericson, "Real-Time Collision Detection", 2005, ch. 6. The witness
//! point is our own design. No vendor material.
//!
//! ## The laws here
//!
//! - **A hit has a witness.** A crossing alone proves nothing: mated
//!   faces cross in float dust. Each hit is a point that stands inside
//!   the two solids and clear of the two surfaces.
//! - **`depth` is the thickness that counts.** The witness is sought
//!   [`STEP`] of the depth under each of the two facets, and it keeps
//!   [`CLEAR`] of the depth to every facet. The two add up to one, so an
//!   overlap between two parallel faces counts from `depth` on.
//! - **The winding is not trusted.** A closed mesh can hold bodies that
//!   wind in different ways, so no one sign tells which side of a facet is
//!   solid. The witness is sought on each side of the two facets. It is
//!   proven by itself, so a wrong side gives no false hit.
//! - **A body wholly inside the other has no crossing.** The caller asks
//!   that question with a point of the body ([`FixtureMesh::contains`]).

use super::bvh::{boxes_meet, tri_box};
use super::gjk::{add, cross, dot, on_triangle, scale, sub, V};
use super::FixtureMesh;
use crate::geometry::Point3;

/// How far under the two crossing facets the witness is sought, as a
/// share of the depth.
const STEP: f64 = 0.6;
/// The distance the witness keeps to every facet, as a share of the
/// depth. Less than [`STEP`]: beside a facet edge of a round face the
/// neighbour facet is a little nearer than the facet itself.
const CLEAR: f64 = 0.4;
/// Where along a crossing segment a witness is sought.
const ALONG: [f64; 3] = [0.5, 0.25, 0.75];
/// The sides of two crossing facets, as signs of their normals. First the
/// one that is right for two solids that wind outward.
const SIDES: [(f64, f64); 4] = [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)];

/// The unit normal of `t`; None when it is collapsed.
fn normal(t: &[V; 3]) -> Option<V> {
    let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
    let l = dot(n, n).sqrt();
    (l.is_finite() && l > 1e-12).then(|| scale(n, 1.0 / l))
}

/// The segment in which `b` crosses the facet `a` with the unit normal
/// `na`. None when they are apart, coplanar, or meet in one point only.
fn crossing(a: &[V; 3], na: V, b: &[V; 3], tol: f64) -> Option<(V, V)> {
    let d = b.map(|p| dot(na, sub(p, a[0])));
    if d.iter().all(|&x| x > tol) || d.iter().all(|&x| x < -tol) || d.iter().all(|x| x.abs() <= tol) {
        return None;
    }
    let mut ends: [Option<V>; 2] = [None; 2];
    let mut put = |p: V| {
        if let Some(slot) = ends.iter_mut().find(|e| e.is_none()) {
            *slot = Some(p);
        }
    };
    for (i, j) in [(0, 1), (1, 2), (2, 0)] {
        if d[i].abs() <= tol {
            put(b[i]);
        } else if d[j].abs() > tol && (d[i] > 0.0) != (d[j] > 0.0) {
            put(add(b[i], scale(sub(b[j], b[i]), d[i] / (d[i] - d[j]))));
        }
    }
    let [Some(p), Some(q)] = ends else { return None };
    // Cut the segment to the facet `a`, edge by edge.
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (i, j) in [(0, 1), (1, 2), (2, 0)] {
        let e = sub(a[j], a[i]);
        let l = dot(e, e).sqrt();
        if l <= 0.0 {
            return None;
        }
        let m = scale(cross(na, e), 1.0 / l);
        let (f0, f1) = (dot(m, sub(p, a[i])) + tol, dot(m, sub(q, a[i])) + tol);
        if f0 < 0.0 && f1 < 0.0 {
            return None;
        }
        if f0 < 0.0 {
            t0 = t0.max(f0 / (f0 - f1));
        } else if f1 < 0.0 {
            t1 = t1.min(f0 / (f0 - f1));
        }
    }
    let run = sub(q, p);
    ((t1 - t0) * dot(run, run).sqrt() > tol).then(|| (add(p, scale(run, t0)), add(p, scale(run, t1))))
}

impl FixtureMesh {
    /// A point inside this solid and `other`, where the two surfaces
    /// cross and the overlap is at least `depth` thick, if any. A depth
    /// that is not a positive number finds nothing.
    #[must_use]
    pub fn overlap(&self, other: &Self, depth: f64) -> Option<Point3> {
        if !(depth.is_finite() && depth > 0.0) {
            return None;
        }
        // The search runs over the smaller mesh and asks the larger one's tree.
        let (few, many) = if self.len() <= other.len() { (self, other) } else { (other, self) };
        let tol = few.pad.max(many.pad);
        let mut hit = None;
        for a in &few.tris {
            let Some(na) = normal(a) else { continue };
            let (lo, hi) = tri_box(a);
            many.bvh.walk(
                |n| boxes_meet(n.lo, n.hi, lo, hi, tol),
                |t| {
                    let Some(b) = many.tris.get(t) else { return false };
                    let (blo, bhi) = tri_box(b);
                    if !boxes_meet(blo, bhi, lo, hi, tol) {
                        return false;
                    }
                    let Some(nb) = normal(b) else { return false };
                    let Some((p, q)) = crossing(a, na, b, tol) else { return false };
                    // The point under the two facets by the same distance:
                    // against the sum of the normals out of the two solids.
                    hit = SIDES.iter().find_map(|&(sa, sb)| {
                        let (oa, ob) = (scale(na, sa), scale(nb, sb));
                        let open = 1.0 + dot(oa, ob);
                        let back = scale(add(oa, ob), -STEP * depth / open);
                        ALONG.iter().find_map(|&s| {
                            let w = add(add(p, scale(sub(q, p), s)), back);
                            (w.iter().all(|c| c.is_finite()) && few.holds(w, CLEAR * depth) && many.holds(w, CLEAR * depth))
                                .then(|| Point3::new(w[0], w[1], w[2]))
                        })
                    });
                    hit.is_some()
                },
            );
            if hit.is_some() {
                break;
            }
        }
        hit
    }

    /// Is `p` inside the solid and at least `r` from its surface?
    fn holds(&self, p: V, r: f64) -> bool {
        let near = self.bvh.walk(
            |n| boxes_meet(n.lo, n.hi, p, p, r),
            |t| {
                // A collapsed facet lies on the edges of its neighbours.
                let Some(tri) = self.tris.get(t).filter(|_| !self.flat.get(t).copied().unwrap_or(true)) else {
                    return false;
                };
                let (c, _) = on_triangle(sub(tri[0], p), sub(tri[1], p), sub(tri[2], p));
                dot(c, c) < r * r
            },
        );
        !near && super::ray::inside(self, p)
    }
}
