//! The two ends of a thread candidate (#6374 S2, plan 6.3 step 9): which
//! faces close the thread at its bottom and at its top. Provenance: plain
//! plane, cone and cylinder tests against the thread axis.

use super::candidates::{Group, coaxial, face_points, neighbours, radius_at};
use super::vec3::{add, cross, dot, radial, scale, sub, unit};
use super::{END_BELOW_CREST_MM, END_SQUARE_DEG, EndKind, FaceKind, MeshIndex, ThreadInput};
use crate::P3;

/// The end at the bottom and at the top, and the sorted end faces.
pub(crate) fn classify(
    input: &ThreadInput<'_>,
    mesh: &MeshIndex,
    g: &Group,
    bottom: f64,
    top: f64,
    crest_r: f64,
) -> ([EndKind; 2], Vec<u32>) {
    let mut end_faces = std::collections::BTreeSet::new();
    for &f in g.lo.iter().chain(g.hi.iter()).chain(g.flanks.iter()) {
        end_faces.extend(neighbours(input, mesh, f).into_iter().filter(|&n| !g.holds(n)));
    }
    let mut ends: [Option<EndKind>; 2] = [None, None];
    for &e in &end_faces {
        let s: Vec<f64> = face_points(input, mesh, e).map(|p| radial(p, g.origin, g.dir).1).collect();
        if s.is_empty() {
            continue;
        }
        let mean = s.iter().sum::<f64>() / s.len() as f64;
        let side = usize::from((mean - bottom).abs() > (mean - top).abs());
        let kind = kind_of(input, mesh, g, e, crest_r);
        ends[side] = Some(ends[side].map_or(kind, |k| k.max(kind)));
    }
    (
        [ends[0].unwrap_or(EndKind::Missing), ends[1].unwrap_or(EndKind::Missing)],
        end_faces.into_iter().collect(),
    )
}

fn kind_of(input: &ThreadInput<'_>, mesh: &MeshIndex, g: &Group, e: u32, crest_r: f64) -> EndKind {
    let Some(face) = input.faces.get(e as usize) else { return EndKind::General };
    let below = crest_r - END_BELOW_CREST_MM;
    match face {
        FaceKind::Plane { origin, normal } => {
            let n = unit(*normal);
            let along = dot(n, g.dir);
            if along.abs() < END_SQUARE_DEG.to_radians().cos() {
                return EndKind::General;
            }
            // Where the axis pierces the plane.
            let q = add(g.origin, scale(g.dir, dot(sub(*origin, g.origin), n) / along));
            if covers(input, mesh, e, q) {
                return EndKind::Floor;
            }
            let narrower = neighbours(input, mesh, e).into_iter().any(|m| {
                input.faces.get(m as usize).is_some_and(|k| {
                    matches!(k, FaceKind::Cylinder { .. })
                        && coaxial(k, g.origin, g.dir)
                        && radius_at(k, g.origin, g.dir, 0.0).is_some_and(|r| r < below)
                })
            });
            if narrower { EndKind::StepToBore } else { EndKind::Open }
        }
        FaceKind::Cylinder { .. } if coaxial(face, g.origin, g.dir) => EndKind::Bore,
        FaceKind::Cone { .. } if coaxial(face, g.origin, g.dir) => {
            let inner = face_points(input, mesh, e).map(|p| radial(p, g.origin, g.dir).0).fold(f64::INFINITY, f64::min);
            if inner < below { EndKind::DrillPoint } else { EndKind::Chamfer }
        }
        _ => EndKind::General,
    }
}

/// Whether a triangle of face `e` holds the point `q` of its plane.
fn covers(input: &ThreadInput<'_>, mesh: &MeshIndex, e: u32, q: P3) -> bool {
    let Some(tris) = mesh.face_tris.get(e as usize) else { return false };
    tris.iter().filter_map(|&t| input.triangles.get(t as usize)).any(|tri| {
        let p: Vec<P3> = tri.iter().filter_map(|&v| input.positions.get(v as usize).copied()).collect();
        p.len() == 3 && inside(p[0], p[1], p[2], q)
    })
}

/// Barycentric test of `q` against the triangle `abc` (q in its plane).
fn inside(a: P3, b: P3, c: P3, q: P3) -> bool {
    let n = cross(sub(b, a), sub(c, a));
    let nn = dot(n, n);
    if nn.is_nan() || nn <= 1e-24 {
        return false;
    }
    let u = dot(cross(sub(c, b), sub(q, b)), n) / nn;
    let v = dot(cross(sub(a, c), sub(q, c)), n) / nn;
    let w = 1.0 - u - v;
    let eps = -1e-9;
    u >= eps && v >= eps && w >= eps
}

#[cfg(test)]
mod tests {
    use super::inside;

    #[test]
    fn inside_is_barycentric() {
        let (a, b, c) = ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        assert!(inside(a, b, c, [0.2, 0.2, 0.0]));
        assert!(!inside(a, b, c, [0.8, 0.8, 0.0]));
        assert!(!inside(a, b, c, [-0.1, 0.2, 0.0]));
        assert!(!inside(a, a, a, [0.0, 0.0, 0.0]), "a degenerate triangle holds nothing");
    }
}
