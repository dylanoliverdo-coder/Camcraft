//! Thread candidates (#6374 S2, plan 6.2): coaxial concave crest and root
//! faces with B-spline flank faces between them. Provenance: plain
//! coaxiality and radius tests on the B-rep surfaces; no vendor material.

use std::collections::BTreeSet;

use super::vec3::{canonical_line, cross, dot, norm, radial, scale, sub, unit};
use super::{
    AXIS_ANGLE_DEG, AXIS_OFFSET_MM, CLUSTER_GAP_MM, FaceKind, MeshIndex, RADIUS_TOL_MM,
    TAPER_HALF_ANGLE_DEG, ThreadInput,
};
use crate::P3;

/// The share of a crest or root face's area that may face away from the
/// axis (slivers and vertex noise) while the face still reads as concave.
const CONCAVE_SLACK: f64 = 0.05;

/// One candidate thread: its axis, its crest (`lo`) and root (`hi`) faces
/// and its flank faces.
pub(crate) struct Group {
    pub origin: P3,
    pub dir: P3,
    pub lo: Vec<u32>,
    pub hi: Vec<u32>,
    pub flanks: Vec<u32>,
}

impl Group {
    /// The faces that enter the helix fit.
    pub fn fit_faces(&self) -> usize {
        self.lo.len() + self.hi.len() + self.flanks.len()
    }

    /// Whether `f` is a crest, root or flank face of this thread.
    pub fn holds(&self, f: u32) -> bool {
        self.lo.contains(&f) || self.hi.contains(&f) || self.flanks.contains(&f)
    }
}

/// The axis line of a face that can be a crest or a root.
fn axis_of(face: &FaceKind) -> Option<(P3, P3)> {
    match face {
        FaceKind::Cylinder { origin, axis, .. } => Some(canonical_line(*origin, *axis)),
        FaceKind::Cone { origin, axis, half_angle, .. }
            if half_angle.abs() < TAPER_HALF_ANGLE_DEG.to_radians() =>
        {
            Some(canonical_line(*origin, *axis))
        }
        _ => None,
    }
}

/// Whether the line `(o, d)` is the line `(go, gd)` (all unit, canonical).
pub(crate) fn same_line(o: P3, d: P3, go: P3, gd: P3) -> bool {
    norm(cross(d, gd)) <= AXIS_ANGLE_DEG.to_radians().sin() && radial(o, go, gd).0 <= AXIS_OFFSET_MM
}

/// Whether a cylinder or cone face is coaxial with the line `(go, gd)`.
pub(crate) fn coaxial(face: &FaceKind, go: P3, gd: P3) -> bool {
    match face {
        FaceKind::Cylinder { origin, axis, .. } | FaceKind::Cone { origin, axis, .. } => {
            let (o, d) = canonical_line(*origin, *axis);
            same_line(o, d, go, gd)
        }
        _ => false,
    }
}

/// The radius of a cylinder or cone face at axial position `s` of the line
/// `(go, gd)`; `None` for any other face.
pub(crate) fn radius_at(face: &FaceKind, go: P3, gd: P3, s: f64) -> Option<f64> {
    match face {
        FaceKind::Cylinder { radius, .. } => Some(*radius),
        FaceKind::Cone { origin, axis, radius_at_origin, half_angle } => {
            let p = [go[0] + gd[0] * s, go[1] + gd[1] * s, go[2] + gd[2] * s];
            let v = dot(sub(p, *origin), unit(*axis));
            Some(radius_at_origin + v * half_angle.tan())
        }
        _ => None,
    }
}

/// The faces that share a mesh side with a triangle of `f`.
pub(crate) fn neighbours(input: &ThreadInput<'_>, mesh: &MeshIndex, f: u32) -> BTreeSet<u32> {
    let mut out = BTreeSet::new();
    let Some(tris) = mesh.face_tris.get(f as usize) else { return out };
    for &t in tris {
        let Some(tri) = input.triangles.get(t as usize) else { continue };
        for k in 0..3 {
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            if let Some(pair) = mesh.sides.get(&(a.min(b), a.max(b))) {
                let other = if pair[0] == t { pair[1] } else { pair[0] };
                let g = MeshIndex::face_of(input, other);
                if g != f && g != u32::MAX {
                    out.insert(g);
                }
            }
        }
    }
    out
}

/// The mesh sides that face `f` shares with B-spline faces, and those faces.
fn spline_sides(input: &ThreadInput<'_>, mesh: &MeshIndex, f: u32) -> (usize, BTreeSet<u32>) {
    let (mut count, mut out) = (0usize, BTreeSet::new());
    let Some(tris) = mesh.face_tris.get(f as usize) else { return (0, out) };
    for &t in tris {
        let Some(tri) = input.triangles.get(t as usize) else { continue };
        for k in 0..3 {
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            let Some(pair) = mesh.sides.get(&(a.min(b), a.max(b))) else { continue };
            let g = MeshIndex::face_of(input, if pair[0] == t { pair[1] } else { pair[0] });
            if matches!(input.faces.get(g as usize), Some(FaceKind::Spline)) {
                count += 1;
                out.insert(g);
            }
        }
    }
    (count, out)
}

/// The vertices of the triangles of face `f`.
pub(crate) fn face_points<'a>(
    input: &'a ThreadInput<'_>,
    mesh: &'a MeshIndex,
    f: u32,
) -> impl Iterator<Item = P3> + 'a {
    let tris = mesh.face_tris.get(f as usize).map(|v| v.as_slice()).unwrap_or(&[]);
    tris.iter()
        .filter_map(|&t| input.triangles.get(t as usize))
        .flat_map(|tri| tri.iter())
        .filter_map(|&v| input.positions.get(v as usize).copied())
}

/// Whether every triangle of `f` faces the axis `(go, gd)` (the solid's
/// mesh is wound outward, so an internal thread's faces point inward).
fn concave(input: &ThreadInput<'_>, mesh: &MeshIndex, f: u32, go: P3, gd: P3) -> bool {
    let Some(tris) = mesh.face_tris.get(f as usize) else { return false };
    // Area-weighted, so that a sliver triangle at a cut end cannot decide.
    let (mut inward, mut outward) = (0.0f64, 0.0f64);
    for &t in tris {
        let Some(tri) = input.triangles.get(t as usize) else { continue };
        let p: Vec<P3> = tri.iter().filter_map(|&v| input.positions.get(v as usize).copied()).collect();
        if p.len() != 3 {
            continue;
        }
        let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        let c = scale([p[0][0] + p[1][0] + p[2][0], p[0][1] + p[1][1] + p[2][1], p[0][2] + p[1][2] + p[2][2]], 1.0 / 3.0);
        let v = sub(c, go);
        let r = sub(v, scale(gd, dot(v, gd)));
        let rn = norm(r);
        if rn > 0.0 {
            let x = dot(n, r) / rn;
            if x < 0.0 { inward -= x } else { outward += x }
        }
    }
    inward > 0.0 && outward <= CONCAVE_SLACK * inward
}

/// The thread candidates of a closed mesh.
pub(crate) fn find(input: &ThreadInput<'_>, mesh: &MeshIndex) -> Vec<Group> {
    // Group the crest and root faces by axis line, in one pass.
    let mut lines: Vec<(P3, P3, Vec<u32>)> = Vec::new();
    for (f, face) in input.faces.iter().enumerate() {
        let Some((o, d)) = axis_of(face) else { continue };
        match lines.iter_mut().find(|(go, gd, _)| same_line(o, d, *go, *gd)) {
            Some(line) => line.2.push(f as u32),
            None => lines.push((o, d, vec![f as u32])),
        }
    }
    lines.into_iter().filter_map(|(o, d, members)| group_of(input, mesh, o, d, &members)).collect()
}

fn group_of(input: &ThreadInput<'_>, mesh: &MeshIndex, o: P3, d: P3, members: &[u32]) -> Option<Group> {
    // The concave members that share mesh sides with a B-spline face, with
    // the count of those sides and the B-spline faces. A convex member is an
    // external thread or a groove on a shaft (#3023): it takes no part.
    let mut touching: Vec<(f64, u32, usize, BTreeSet<u32>)> = Vec::new();
    for &m in members {
        let (sides, splines) = spline_sides(input, mesh, m);
        if sides == 0 || !concave(input, mesh, m, o, d) {
            continue;
        }
        if let Some(r) = input.faces.get(m as usize).and_then(|f| radius_at(f, o, d, 0.0)) {
            touching.push((r, m, sides, splines));
        }
    }
    // Radius clusters; the crest (lo) and the root (hi) are the two that
    // share the most sides with the flanks. Another cluster (a coaxial bore
    // where a flank ends) stays an end face.
    touching.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut clusters: Vec<(f64, Vec<u32>, usize, BTreeSet<u32>)> = Vec::new();
    for (r, m, sides, splines) in touching {
        match clusters.last_mut() {
            Some(c) if r - c.0 <= CLUSTER_GAP_MM => {
                c.0 = r;
                c.1.push(m);
                c.2 += sides;
                c.3.extend(splines);
            }
            _ => clusters.push((r, vec![m], sides, splines)),
        }
    }
    if clusters.len() < 2 {
        return None; // a plain or stepped bore, or no crest-root pair
    }
    clusters.sort_by_key(|c| std::cmp::Reverse(c.2));
    clusters.truncate(2);
    clusters.sort_by(|a, b| a.0.total_cmp(&b.0));
    let splines: BTreeSet<u32> = clusters.iter().flat_map(|c| c.3.iter().copied()).collect();
    let lo = clusters[0].1.clone();
    let hi = clusters[1].1.clone();
    let band = |faces: &[u32], s: f64, pick: fn(f64, f64) -> f64, start: f64| {
        faces
            .iter()
            .filter_map(|&f| input.faces.get(f as usize).and_then(|k| radius_at(k, o, d, s)))
            .fold(start, pick)
    };
    let flanks: Vec<u32> = splines
        .into_iter()
        .filter(|&f| {
            face_points(input, mesh, f).all(|p| {
                let (r, s) = radial(p, o, d);
                let low = band(&lo, s, f64::min, f64::INFINITY);
                let high = band(&hi, s, f64::max, f64::NEG_INFINITY);
                r >= low - RADIUS_TOL_MM && r <= high + RADIUS_TOL_MM
            })
        })
        .collect();
    if flanks.is_empty() {
        return None;
    }
    Some(Group { origin: o, dir: d, lo, hi, flanks })
}
