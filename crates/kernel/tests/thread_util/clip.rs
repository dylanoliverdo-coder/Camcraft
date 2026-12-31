//! Mesh helpers of the synthetic thread generator (#6374 S2): clipping of
//! a triangle strip at two z planes, the end faces (annulus or disk), the
//! outer wall and a surface of revolution. Provenance: Sutherland-Hodgman
//! polygon clipping and plain fan and zipper triangulations.

use std::collections::{BTreeSet, HashMap};
use std::f64::consts::TAU;

use super::Model;

/// Clip the triangles to z0 <= z <= z1 and add them to the model; returns
/// the boundary vertices on z0 and on z1, each sorted by angle.
pub fn clip_z(m: &mut Model, raw: Vec<([u32; 3], u32)>, z0: f64, z1: f64) -> (Vec<u32>, Vec<u32>) {
    let mut cache: HashMap<(u32, u32, u8), u32> = HashMap::new();
    let mut on: [BTreeSet<u32>; 2] = [BTreeSet::new(), BTreeSet::new()];
    let first = m.triangles.len();
    for (tri, face) in raw {
        let mut poly = tri.to_vec();
        for (tag, plane) in [(0u8, z0), (1u8, z1)] {
            let keep = |z: f64| if tag == 0 { z >= plane } else { z <= plane };
            let mut out = Vec::new();
            let n = poly.len();
            for i in 0..n {
                let (prev, cur) = (poly[(i + n - 1) % n], poly[i]);
                let (pin, cin) = (keep(m.positions[prev as usize][2]), keep(m.positions[cur as usize][2]));
                if cin != pin {
                    let (a, b) = (prev.min(cur), prev.max(cur));
                    let v = *cache.entry((a, b, tag)).or_insert_with(|| {
                        let (pa, pb) = (m.positions[a as usize], m.positions[b as usize]);
                        let t = (plane - pa[2]) / (pb[2] - pa[2]);
                        m.positions.push([pa[0] + t * (pb[0] - pa[0]), pa[1] + t * (pb[1] - pa[1]), plane]);
                        (m.positions.len() - 1) as u32
                    });
                    on[tag as usize].insert(v);
                    out.push(v);
                }
                if cin {
                    out.push(cur);
                }
            }
            poly = out;
            if poly.len() < 3 {
                break;
            }
        }
        for i in 1..poly.len().saturating_sub(1) {
            let t = [poly[0], poly[i], poly[i + 1]];
            if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
                m.push(t, face);
            }
        }
    }
    // The open sides of the clipped strip lie on the two planes.
    let mut count: HashMap<(u32, u32), u32> = HashMap::new();
    for t in &m.triangles[first..] {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            *count.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    let mut rings = [BTreeSet::new(), BTreeSet::new()];
    for ((a, b), n) in count {
        if n == 1 {
            for (i, set) in on.iter().enumerate() {
                if set.contains(&a) && set.contains(&b) {
                    rings[i].insert(a);
                    rings[i].insert(b);
                }
            }
        }
    }
    let sorted = |set: &BTreeSet<u32>, m: &Model| {
        let mut v: Vec<u32> = set.iter().copied().collect();
        v.sort_by(|&a, &b| angle(m, a).total_cmp(&angle(m, b)));
        v
    };
    (sorted(&rings[0], m), sorted(&rings[1], m))
}

fn angle(m: &Model, v: u32) -> f64 {
    let p = m.positions[v as usize];
    p[1].atan2(p[0])
}

/// Push `t` wound so that its normal has the sign `up` in z.
fn push_z(m: &mut Model, t: [u32; 3], face: u32, up: bool) {
    let (a, b, c) = (m.positions[t[0] as usize], m.positions[t[1] as usize], m.positions[t[2] as usize]);
    let nz = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if (nz > 0.0) == up { m.push(t, face) } else { m.push([t[0], t[2], t[1]], face) }
}

/// A ring of `segs` vertices at radius `r` and height `z`.
pub fn ring(m: &mut Model, r: f64, segs: usize, z: f64) -> Vec<u32> {
    (0..segs)
        .map(|j| {
            let a = (j as f64 + 0.5) * TAU / segs as f64 - std::f64::consts::PI;
            m.positions.push([r * a.cos(), r * a.sin(), z]);
            (m.positions.len() - 1) as u32
        })
        .collect()
}

/// The flat ring between the sorted `inner` loop and a new outer ring;
/// returns the outer ring.
pub fn annulus(m: &mut Model, inner: &[u32], r: f64, segs: usize, z: f64, face: u32, up: bool) -> Vec<u32> {
    let outer = ring(m, r, segs, z);
    let mut all: Vec<(f64, bool, u32)> = inner.iter().map(|&v| (angle(m, v), true, v)).collect();
    all.extend(outer.iter().map(|&v| (angle(m, v), false, v)));
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut a, mut b) = (*inner.last().unwrap(), *outer.last().unwrap());
    for (_, is_inner, p) in all {
        push_z(m, [a, b, p], face, up);
        if is_inner { a = p } else { b = p }
    }
    outer
}

/// A fan from the axis point to the sorted loop.
pub fn disk(m: &mut Model, rim: &[u32], z: f64, face: u32, up: bool) {
    m.positions.push([0.0, 0.0, z]);
    let c = (m.positions.len() - 1) as u32;
    for i in 0..rim.len() {
        push_z(m, [c, rim[i], rim[(i + 1) % rim.len()]], face, up);
    }
}

/// The outer wall between two rings of the same size, wound outward.
pub fn outer_wall(m: &mut Model, lo: &[u32], hi: &[u32], face: u32) {
    let n = lo.len();
    for j in 0..n {
        let k = (j + 1) % n;
        for t in [[lo[j], lo[k], hi[k]], [lo[j], hi[k], hi[j]]] {
            let p: Vec<[f64; 3]> = t.iter().map(|&v| m.positions[v as usize]).collect();
            let u = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
            let w = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
            let n3 = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2]];
            let (cx, cy) = (p[0][0] + p[1][0] + p[2][0], p[0][1] + p[1][1] + p[2][1]);
            if n3[0] * cx + n3[1] * cy > 0.0 { m.push(t, face) } else { m.push([t[0], t[2], t[1]], face) }
        }
    }
}

/// The signed volume of the closed mesh (positive when wound outward).
pub fn volume(m: &Model) -> f64 {
    m.triangles
        .iter()
        .map(|t| {
            let (a, b, c) = (m.positions[t[0] as usize], m.positions[t[1] as usize], m.positions[t[2] as usize]);
            a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
        })
        .sum::<f64>()
        / 6.0
}

/// A closed surface of revolution about z of the closed `(r, z)` profile;
/// segment i (from point i to point i + 1) is face `seg_face[i]`.
pub fn revolve(faces: Vec<super::FaceKind>, profile: &[(f64, f64)], seg_face: &[u32], segs: usize) -> Model {
    let mut m = Model { faces, ..Model::default() };
    let rings: Vec<Vec<u32>> = profile.iter().map(|&(r, z)| ring(&mut m, r, segs, z)).collect();
    for i in 0..profile.len() {
        let (a, b) = (&rings[i], &rings[(i + 1) % profile.len()]);
        for j in 0..segs {
            let k = (j + 1) % segs;
            m.push([a[j], a[k], b[k]], seg_face[i]);
            m.push([a[j], b[k], b[j]], seg_face[i]);
        }
    }
    if volume(&m) < 0.0 {
        for t in &mut m.triangles {
            t.swap(1, 2);
        }
    }
    m
}
