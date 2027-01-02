//! The radial field law's geometry ([`super::rotary`]): the tool
//! assembly as convex solids at a pose (finite cylinders, the ball's
//! sphere and its part in the flute), their intervals along a ray out of the work's axis,
//! and the ray-triangle hit the field is cast with.
//! Provenance: ray-cylinder, ray-sphere and ray-half-space intervals are
//! textbook algebra; ray-triangle after Möller and Trumbore, "Fast, Minimum
//! Storage Ray/Triangle Intersection" (JGT 1997, public). Our own code.

use crate::geometry::{Point3, Triangle};

use super::probe::{Atom, Prof};

pub(super) type V3 = [f64; 3];

pub(super) fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub(super) fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(super) fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub(super) fn add_s(a: V3, d: V3, s: f64) -> V3 {
    [a[0] + d[0] * s, a[1] + d[1] * s, a[2] + d[2] * s]
}
pub(super) fn unit(a: V3) -> Option<V3> {
    let l = dot(a, a).sqrt();
    (l.is_finite() && l > 1e-12).then(|| [a[0] / l, a[1] / l, a[2] / l])
}
pub(super) fn p3(p: Point3) -> V3 {
    [p.x, p.y, p.z]
}

/// One convex piece of the tool: a finite cylinder from `p0` along
/// `ax` for `len`, a sphere about `c`, or the part of that sphere that
/// is not more than `top` over `c` along the unit `ax`.
#[derive(Clone, Copy)]
pub(super) enum Shape {
    Cyl { p0: V3, ax: V3, len: f64, r: f64 },
    Sph { c: V3, r: f64 },
    Nose { c: V3, r: f64, ax: V3, top: f64 },
}

impl Shape {
    pub(super) fn ends(&self) -> (V3, V3, f64) {
        match *self {
            Shape::Cyl { p0, ax, len, r } => (p0, add_s(p0, ax, len), r),
            Shape::Sph { c, r } | Shape::Nose { c, r, .. } => (c, c, r),
        }
    }

    /// The ray `o + t·d` (unit d, t >= 0) inside this solid, if any.
    pub(super) fn interval(&self, o: V3, d: V3) -> Option<(f64, f64)> {
        match *self {
            Shape::Sph { c, r } => {
                let (lo, hi) = sphere(o, d, c, r)?;
                clip(lo, hi)
            }
            Shape::Nose { c, r, ax, top } => {
                let (lo, hi) = sphere(o, d, c, r)?;
                // The half space wa + t·da <= top.
                let (wa, da) = (dot(sub(o, c), ax), dot(d, ax));
                if da.abs() <= 1e-14 {
                    return if wa > top { None } else { clip(lo, hi) };
                }
                let t = (top - wa) / da;
                if da > 0.0 { clip(lo, hi.min(t)) } else { clip(lo.max(t), hi) }
            }
            Shape::Cyl { p0, ax, len, r } => {
                let w = sub(o, p0);
                let (wa, da) = (dot(w, ax), dot(d, ax));
                let wp = add_s(w, ax, -wa);
                let dp = add_s(d, ax, -da);
                let qa = dot(dp, dp);
                let qc = dot(wp, wp) - r * r;
                let (mut lo, mut hi) = if qa <= 1e-14 {
                    if qc > 0.0 {
                        return None;
                    }
                    (f64::NEG_INFINITY, f64::INFINITY)
                } else {
                    let qb = dot(wp, dp);
                    let disc = qb * qb - qa * qc;
                    if disc < 0.0 {
                        return None;
                    }
                    let q = disc.sqrt();
                    ((-qb - q) / qa, (-qb + q) / qa)
                };
                // The slab 0 <= wa + t·da <= len.
                if da.abs() <= 1e-14 {
                    if wa < 0.0 || wa > len {
                        return None;
                    }
                } else {
                    let (t0, t1) = ((-wa) / da, (len - wa) / da);
                    lo = lo.max(t0.min(t1));
                    hi = hi.min(t0.max(t1));
                }
                clip(lo, hi)
            }
        }
    }
}

impl Shape {
    /// The height of the piece's lowest point along the tool axis `a`.
    pub(super) fn foot(&self, a: V3) -> f64 {
        match *self {
            Shape::Cyl { p0, .. } => dot(p0, a),
            Shape::Sph { c, r } | Shape::Nose { c, r, .. } => dot(c, a) - r,
        }
    }

    /// #7575: the piece shrunk by `by` - the points that stand `by` or
    /// more inside it: a ball's radius less `by`, a cylinder's radius
    /// less `by` and, where its foot is a free face (`free_foot`, the
    /// flat bottom of a flat or bull core), the foot raised by `by`. A
    /// foot that joins the piece below (the flute cylinder on the ball's
    /// centre) and the top (the shank goes on there, also where the flute
    /// ends in the ball) stay: the union of the shrunk pieces is the
    /// shrunk flute, or holds it. `None` when nothing that deep is left.
    pub(super) fn shrunk(&self, by: f64, free_foot: bool) -> Option<Shape> {
        match *self {
            Shape::Sph { c, r } => (r > by).then_some(Shape::Sph { c, r: r - by }),
            Shape::Nose { c, r, ax, top } => (r > by && top > by - r).then_some(Shape::Nose { c, r: r - by, ax, top }),
            Shape::Cyl { p0, ax, len, r } => {
                let lift = if free_foot { by } else { 0.0 };
                (r > by && len > lift).then_some(Shape::Cyl { p0: add_s(p0, ax, lift), ax, len: len - lift, r: r - by })
            }
        }
    }
}

/// Where the line `o + t·d` (unit d) is in the sphere of radius `r` about `c`.
fn sphere(o: V3, d: V3, c: V3, r: f64) -> Option<(f64, f64)> {
    let w = sub(o, c);
    let b = dot(w, d);
    let disc = b * b - (dot(w, w) - r * r);
    if disc < 0.0 {
        return None;
    }
    let q = disc.sqrt();
    Some((-b - q, -b + q))
}

fn clip(lo: f64, hi: f64) -> Option<(f64, f64)> {
    let lo = lo.max(0.0);
    (hi > lo && lo.is_finite() && hi.is_finite()).then_some((lo, hi))
}

/// The assembly's solids at a pose: (shape, is_flute, for_carving).
/// The atoms of the pilot band up to `pilot` (#3370 review) are steel
/// that does not cut: never flute, never carved.
/// #9852: only the part of a ball that is in the flute cuts, so a flute
/// that ends inside the ball ends its cut there. The shank over it is the
/// band that the tool states. With no flute (`fl` near 0: a rapid) the
/// ball is no flute and is read whole.
pub(super) fn shapes(atoms: &[Atom], tip: Point3, a: V3, fl: f64, pilot: f64) -> Vec<(Shape, bool, bool)> {
    let t = p3(tip);
    let mut v = Vec::with_capacity(atoms.len() + 1);
    for at in atoms {
        let flute = at.z0 < fl - 1e-12 && !(pilot > 0.0 && at.z1 <= pilot + 1e-9);
        let cyl = |r: f64, z0: f64, z1: f64| Shape::Cyl { p0: add_s(t, a, z0), ax: a, len: (z1 - z0).max(0.0), r };
        match at.prof {
            Prof::Flat(r) => v.push((cyl(r, at.z0, at.z1), flute, flute)),
            Prof::Bull { flat, cr } if flat <= 1e-12 => {
                // A ball: the sphere about its center is the corner
                // exactly below the center, and it is inside the flute
                // above the center where the flute is that long.
                let (c, top) = (add_s(t, a, at.z0 + cr), fl - (at.z0 + cr));
                let ball = if flute && top < cr { Shape::Nose { c, r: cr, ax: a, top } } else { Shape::Sph { c, r: cr } };
                v.push((ball, flute, flute));
            }
            Prof::Bull { flat, .. } => {
                v.push((cyl(at.rho_max(), at.z0, at.z1), flute, false));
                v.push((cyl(flat, at.z0, at.z1), flute, flute));
            }
            // #3370 review: an outline frustum carves with its narrowest
            // circle (exact for a cylinder), as a bull nose carves with
            // its flat: never more than it cut, so it can only over-report.
            Prof::Frus { r0, k } => {
                v.push((cyl(at.rho_max(), at.z0, at.z1), flute, false));
                v.push((cyl(r0.min(r0 + k * (at.z1 - at.z0)).max(0.0), at.z0, at.z1), flute, flute));
            }
            Prof::Cone { .. } | Prof::Dove { .. } | Prof::Zone { .. } => v.push((cyl(at.rho_max(), at.z0, at.z1), flute, false)),
            Prof::Ball(r) => v.push((Shape::Sph { c: add_s(t, a, at.z0 + r), r }, flute, flute)),
        }
    }
    v.retain(|(s, _, carve)| match *s {
        Shape::Cyl { len, .. } => len > 0.0 || *carve,
        Shape::Sph { .. } | Shape::Nose { .. } => true,
    });
    v
}

/// The ray parameter of a front-or-back hit, t > 0.
pub(super) fn ray_tri(o: V3, d: V3, t: &Triangle) -> Option<f64> {
    ray_hit(o, d, t).map(|(tt, _)| tt).filter(|tt| *tt > 1e-12)
}

/// Möller-Trumbore: the parameter of the line's hit, behind the origin
/// too, and how far inside the facet's rim it stands (barycentric).
pub(super) fn ray_hit(o: V3, d: V3, t: &Triangle) -> Option<(f64, f64)> {
    let (a, b, c) = (p3(t.a), p3(t.b), p3(t.c));
    let (e1, e2) = (sub(b, a), sub(c, a));
    let h = cross(d, e2);
    let det = dot(e1, h);
    if det.abs() < 1e-14 {
        return None;
    }
    let inv = 1.0 / det;
    let s = sub(o, a);
    let uu = inv * dot(s, h);
    if !(-1e-12..=1.0 + 1e-12).contains(&uu) {
        return None;
    }
    let q = cross(s, e1);
    let vv = inv * dot(d, q);
    if vv < -1e-12 || uu + vv > 1.0 + 1e-12 {
        return None;
    }
    let tt = inv * dot(e2, q);
    tt.is_finite().then(|| (tt, uu.min(vv).min(1.0 - uu - vv)))
}
