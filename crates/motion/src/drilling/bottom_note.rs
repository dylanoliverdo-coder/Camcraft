//! Provenance: original bottom-face mouth test by point-in-triangle probes around the rim, for #6780; split from `hole.rs`.

use super::hole::{CrossHole, FIT_TOL};
use crate::geometry::Triangle;

/// A bore whose mouth is a hole in the part's bottom face and whose
/// other end closes inside the part. A cycle from the top would cut
/// the solid above that mouth. A side hole is not this, including one
/// a setup turn points down: that mouth sits on a curved wall, not in
/// a face that surrounds it. A through hole is not this either.
#[must_use]
pub fn bottom_opening_note(tris: &[Triangle], h: &CrossHole) -> Option<String> {
    if !mouth_in_bottom_face(tris, h) {
        return None;
    }
    let tidy = |v: f64| if v.abs() < 5e-4 { 0.0 } else { v };
    Some(format!(
        "the {:.3} mm bore at ({:.3}, {:.3}, {:.3}) opens on the bottom and ends inside the part; \
         a cycle from the top would cut solid above it; it is not a through hole from the top",
        h.radius * 2.0,
        tidy(h.origin.x),
        tidy(h.origin.y),
        tidy(h.origin.z),
    ))
}

/// Downward-facing face triangles surround the rim just outside the
/// bore, and the face stands at the mouth's height there. The height
/// is read on the triangle under each probe, not at its vertices: a
/// large face with far corners (a 4-corner rectangle) on a part that
/// leans by less than the fit accepts still surrounds the mouth. A
/// curved wall falls away from the mouth plane around the rim.
fn mouth_in_bottom_face(tris: &[Triangle], h: &CrossHole) -> bool {
    if !(h.origin.is_finite() && h.dir.is_finite() && h.radius.is_finite() && h.radius > 0.0) {
        return false;
    }
    let plus_z = h.dir.z > 0.5 && h.dir.x.abs() <= 0.5 && h.dir.y.abs() <= 0.5;
    if !plus_z || h.through {
        return false;
    }
    let bottom_tris: Vec<&Triangle> = tris
        .iter()
        .filter(|t| {
            t.a.is_finite() && t.b.is_finite() && t.c.is_finite() && face_is_bottom_horizontal(t)
        })
        .collect();
    const PROBES: usize = 8;
    let r = h.radius + 2.0 * FIT_TOL;
    let mut hits = 0usize;
    for k in 0..PROBES {
        let th = std::f64::consts::TAU * (k as f64) / (PROBES as f64) + 0.19;
        let (px, py) = (h.origin.x + r * th.cos(), h.origin.y + r * th.sin());
        let at_mouth = |t: &&Triangle| {
            z_under(px, py, t).is_some_and(|z| (z - h.origin.z).abs() <= FIT_TOL)
        };
        if bottom_tris.iter().any(at_mouth) {
            hits += 1;
        }
    }
    hits >= 6
}

/// A downward-facing face whose normal is within about 25° of -Z. A
/// plate's bottom is this; a cylinder's side is not, except the single
/// strip under the silhouette, which still fails the rim-surround test.
fn face_is_bottom_horizontal(t: &Triangle) -> bool {
    let (ax, ay, az) = (t.b.x - t.a.x, t.b.y - t.a.y, t.b.z - t.a.z);
    let (bx, by, bz) = (t.c.x - t.a.x, t.c.y - t.a.y, t.c.z - t.a.z);
    let nx = ay * bz - az * by;
    let ny = az * bx - ax * bz;
    let nz = ax * by - ay * bx;
    let n2 = nx * nx + ny * ny + nz * nz;
    n2 > 1e-18 && nz < 0.0 && nz * nz > 0.81 * n2
}

/// The Z of `t` at `(px, py)`, by barycentric weights, when the point
/// lies inside or on the XY projection of `t`. `None` outside it, and
/// for a triangle with no XY area.
fn z_under(px: f64, py: f64, t: &Triangle) -> Option<f64> {
    let (ax, ay) = (t.a.x, t.a.y);
    let (bx, by) = (t.b.x, t.b.y);
    let (cx, cy) = (t.c.x, t.c.y);
    // Edge functions: each is the weight of the vertex opposite its edge.
    let wc = (bx - ax) * (py - ay) - (by - ay) * (px - ax);
    let wa = (cx - bx) * (py - by) - (cy - by) * (px - bx);
    let wb = (ax - cx) * (py - cy) - (ay - cy) * (px - cx);
    let area2 = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
    let eps = area2.abs() * 1e-9 + 1e-12;
    let inside = (wa >= -eps && wb >= -eps && wc >= -eps) || (wa <= eps && wb <= eps && wc <= eps);
    if !inside || area2.abs() <= 1e-18 {
        return None;
    }
    let z = (wa * t.a.z + wb * t.b.z + wc * t.c.z) / area2;
    z.is_finite().then_some(z)
}
