//! How the facets of a body stand to the bed of a vise (#10164, `seat_check_real_bed`): each one is cut
//! at the sides of the bed, so steel beside the bed is clear, and no box stands for the shape.
//!
//! Provenance: our own geometry; the cut at a plane is the one of `seat_check_bed`, and the side
//! of a face that has steel is the parity of the faces on a vertical line.

use super::bed::{bed, cut};
use crate::geometry::{Point3, Triangle, transform_inverse_point, transform_point};
use crate::held_stock::TOL;
use crate::schema::Location;
use crate::vise::ViseParams;

/// How near to [`TOL`] a share is still a touch, mm: the rounding of the numbers.
const ROUNDING: f64 = 1e-6;

/// How little of its area a facet shows from above and is still a wall: a wall of a turned body
/// is not upright to the last digit.
const FLAT: f64 = 1e-9;

/// How a body stands to the bed of a vise.
pub(super) enum Read {
    /// No more than a touch.
    Clear,
    /// So much of its height is in the bed, mm.
    Deep(f64),
    /// It has no face in the bed, and nothing tells if the bed is in it: an open mesh round the
    /// bed, or bodies in one mesh that go into each other.
    Open,
}

/// How a body stands to the bed of the vise `p` at `at`.
///
/// Its surface in the bed gives the heights. Where the lowest or the highest of it is a face
/// with steel on its far side, the steel goes on to the next face, or out of the bed. A body
/// with no surface in the bed is clear of it, or has all of it inside.
pub(super) fn read(p: &ViseParams, at: &Location, facets: &[Triangle], stands: &Location) -> Read {
    let [along, across, up] = bed(p);
    let seen = |q: Point3| {
        let q = transform_inverse_point(transform_point(q, stands.pos, stands.rot), at.pos, at.rot);
        [q.x, q.y, q.z]
    };
    let facets: Vec<[[f64; 3]; 3]> = facets.iter().map(|t| [seen(t.a), seen(t.b), seen(t.c)]).collect();
    // The lowest and the highest surface in the bed, each with a point of a face at that height. The
    // highest one is read upside down.
    let (mut low, mut high): (End, End) = ((f64::INFINITY, None), (f64::INFINITY, None));
    for f in &facets {
        let mut poly = f.to_vec();
        for (axis, r) in [(0, along), (1, across), (2, up)] {
            poly = cut(&poly, axis, r.0 + TOL + ROUNDING, 1.0);
            poly = cut(&poly, axis, r.1 - TOL - ROUNDING, -1.0);
        }
        if poly.is_empty() {
            continue;
        }
        let z = poly.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |z, q| (z.0.min(q[2]), z.1.max(q[2])));
        let n = poly.len() as f64;
        let mid = [0, 1].map(|k| poly.iter().map(|q| q[k]).sum::<f64>() / n);
        // A wall has no steel over it or under it to ask for.
        let face = (seen_from_above(f).abs() > FLAT * area(f)).then_some(mid);
        lower(&mut low, z.0, face);
        lower(&mut high, -z.1, face);
    }
    let middle = 0.5 * (up.0 + up.1);
    if low.0.is_infinite() {
        // A body round the bed is wider than the bed on each axis, also where its mesh is open.
        let past = |(axis, r): (usize, &(f64, f64))| {
            let on = facets.iter().flatten().map(|q| q[axis]);
            let (lo, hi) = on.fold((f64::INFINITY, f64::NEG_INFINITY), |on, v| (on.0.min(v), on.1.max(v)));
            lo > r.0 + 2.0 * TOL || hi < r.1 - 2.0 * TOL
        };
        if [along, across, up].iter().enumerate().any(past) {
            return Read::Clear;
        }
        let mid = [0.5 * (along.0 + along.1), 0.5 * (across.0 + across.1)];
        let (under, over) = faces_at(&facets, mid, middle);
        // Bodies that are each closed have as many faces up as down on each side of the bed, unless
        // the bed is in one of them.
        let even = |faces: &[Face]| faces.iter().map(|f| f.up).sum::<f64>() == 0.0;
        return match (under.len() % 2, over.len() % 2) {
            (1, 1) => Read::Deep(up.1 - up.0),
            (0, 0) if even(&under) && even(&over) => Read::Clear,
            _ => Read::Open,
        };
    }
    let (mut z0, mut z1) = (low.0, -high.0);
    if let Some(mid) = low.1 {
        let (under, _) = faces_at(&facets, mid, z0 - TOL);
        if under.len() % 2 == 1 {
            z0 = under.iter().fold(f64::NEG_INFINITY, |z, f| z.max(f.z));
        }
    }
    if let Some(mid) = high.1 {
        let (_, over) = faces_at(&facets, mid, z1 + TOL);
        if over.len() % 2 == 1 {
            z1 = over.iter().fold(f64::INFINITY, |z, f| z.min(f.z));
        }
    }
    // What was cut at the touch goes on to the end of the bed.
    let z0 = if z0 <= up.0 + TOL + 2.0 * ROUNDING { up.0 } else { z0 };
    let z1 = if z1 >= up.1 - TOL - 2.0 * ROUNDING { up.1 } else { z1 };
    // A sheet, or a face of an open mesh with no other face behind it: steel is there all the
    // same, and what is known of it is how far it is under the floor.
    Read::Deep(if z1 - z0 > TOL { z1 - z0 } else { up.1 - z0 })
}

/// A height, and a point of a face there; no point for the edge of a wall.
type End = (f64, Option<[f64; 2]>);

/// `end`, or `z` with its `face` where that is lower. At one height, as far as the numbers of a
/// turned body tell, a face goes before the edge of a wall.
fn lower(end: &mut End, z: f64, face: Option<[f64; 2]>) {
    if z < end.0 - ROUNDING {
        *end = (z, face);
    } else if z <= end.0 + ROUNDING {
        *end = (z.min(end.0), end.1.or(face));
    }
}

/// The normal of a facet, two times its area long.
fn normal([a, b, c]: &[[f64; 3]; 3]) -> [f64; 3] {
    let (u, v) = ([0, 1, 2].map(|k| b[k] - a[k]), [0, 1, 2].map(|k| c[k] - a[k]));
    [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
}

/// Two times the area of a facet.
fn area(f: &[[f64; 3]; 3]) -> f64 {
    normal(f).iter().map(|n| n * n).sum::<f64>().sqrt()
}

/// Two times its area as it is seen from above, less than zero for one that faces down.
fn seen_from_above(f: &[[f64; 3]; 3]) -> f64 {
    normal(f)[2]
}

/// A facet on a vertical line: its height there, and 1 for one that faces up, -1 for down.
struct Face {
    z: f64,
    up: f64,
}

/// The facets on the vertical line at `at`: those under `z`, and those over it.
/// A line through the common edge of two facets meets one of them.
fn faces_at(facets: &[[[f64; 3]; 3]], at: [f64; 2], z: f64) -> (Vec<Face>, Vec<Face>) {
    let meets = |f: &&[[f64; 3]; 3]| {
        let right = |a: usize, b: usize| {
            // The same order for the two facets of an edge, so that the two agree.
            let (p, q) = if (f[a][1], f[a][0]) <= (f[b][1], f[b][0]) { (f[a], f[b]) } else { (f[b], f[a]) };
            (p[1] > at[1]) != (q[1] > at[1]) && at[0] < p[0] + (q[0] - p[0]) * (at[1] - p[1]) / (q[1] - p[1])
        };
        right(0, 1) ^ right(1, 2) ^ right(2, 0)
    };
    let height = |f: &[[f64; 3]; 3]| {
        let (a, n) = (f[0], normal(f));
        Face { z: a[2] - (n[0] * (at[0] - a[0]) + n[1] * (at[1] - a[1])) / n[2], up: n[2].signum() }
    };
    facets.iter().filter(meets).map(height).filter(|f| f.z.is_finite()).partition(|f| f.z < z)
}
