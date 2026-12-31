//! Provenance: hand-computable turned obround and arc strips (#7170).
//! A flat that is not on an axis is one face, whatever its mesh and the weld.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use camcraft_geometry::brep_faces::FaceSurface;
use camcraft_geometry::geometry::feature::{self, Features, LoopKind};
use camcraft_geometry::geometry::{Point3, Triangle};
use camcraft_geometry::step;

/// Turn about x, then about z: no flat of the part stays on an axis.
fn turned(p: [f64; 3]) -> Point3 {
    let (s, c) = 2.3_f64.to_radians().sin_cos();
    let p = [p[0], c * p[1] - s * p[2], s * p[1] + c * p[2]];
    let (s, c) = 13.9_f64.to_radians().sin_cos();
    Point3::new(c * p[0] - s * p[1], s * p[0] + c * p[1], p[2])
}

/// Rows of points to facets: `at(i, j)` for i in 0..=nu, j in 0..=nv.
fn sheet(nu: usize, nv: usize, at: impl Fn(usize, usize) -> [f64; 3]) -> Vec<Triangle> {
    let mut out = Vec::new();
    for i in 0..nu {
        for j in 0..nv {
            let q = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)].map(turned);
            out.push(Triangle::new(q[0], q[1], q[2]));
            out.push(Triangle::new(q[0], q[2], q[3]));
        }
    }
    out
}

const LONG: usize = 13;
const ARC: usize = 24;
const TALL: usize = 7;

/// The outline of an obround 30 between centres, radius 8, counter-clockwise,
/// each flat in [`LONG`] steps.
fn outline() -> Vec<[f64; 2]> {
    let mut p = Vec::new();
    for k in 0..LONG {
        p.push([-15.0 + 30.0 * k as f64 / LONG as f64, -8.0]);
    }
    for (x, from) in [(15.0, -90.0), (-15.0, 90.0)] {
        for k in 0..=ARC {
            let a = (from + 180.0 * k as f64 / ARC as f64).to_radians();
            p.push([x + 8.0 * a.cos(), 8.0 * a.sin()]);
        }
        if x > 0.0 {
            for k in 1..LONG {
                p.push([15.0 - 30.0 * k as f64 / LONG as f64, 8.0]);
            }
        }
    }
    p.pop(); // the last arc point is the first point
    p
}

fn obround() -> Vec<Triangle> {
    let p = outline();
    let n = p.len();
    let z = |j: usize| 20.0 * j as f64 / TALL as f64;
    let mut out = sheet(n, TALL, |i, j| [p[i % n][0], p[i % n][1], z(j)]);
    for k in 0..n {
        let (a, b) = (p[k], p[(k + 1) % n]);
        let at = |q: [f64; 2], z: f64| turned([q[0], q[1], z]);
        out.push(Triangle::new(at([0.0, 0.0], 0.0), at(b, 0.0), at(a, 0.0)));
        out.push(Triangle::new(at([0.0, 0.0], 20.0), at(a, 20.0), at(b, 20.0)));
    }
    out
}

fn pick_faces(f: &Features) -> usize {
    feature::weld_keys(f).into_iter().collect::<BTreeSet<_>>().len()
}

fn ids(f: &Features) -> Vec<u64> {
    let mut v: Vec<u64> = f.faces.iter().map(|f| f.id).collect();
    v.extend(feature::patches(f).iter().map(|p| p.id));
    v.sort_unstable();
    v
}

#[test]
fn each_flat_of_a_turned_obround_is_one_pick_face() {
    let f = feature::features_of_facets(&obround());
    assert_eq!(pick_faces(&f), 6, "two flats, two round ends, two caps");
    let mut areas: Vec<f64> = f.faces.iter().filter(|f| f.area > 100.0).map(|f| f.area).collect();
    areas.sort_by(f64::total_cmp);
    assert_eq!(areas.len(), 4, "the flats and the caps are whole faces: {areas:?}");
    assert!((areas[0] - 600.0).abs() < 1e-3 && (areas[1] - 600.0).abs() < 1e-3, "30 x 20 flats: {areas:?}");
    for face in f.faces.iter().filter(|f| f.area > 100.0) {
        assert_eq!(face.loops.len(), 1, "one outline, no seam of the mesh left in it");
        assert_eq!(face.loops[0].kind, LoopKind::Outer);
    }
}

#[test]
fn the_ids_of_a_joined_flat_do_not_depend_on_the_facet_order() {
    let t = obround();
    let a = ids(&feature::features_of_facets(&t));
    let back: Vec<Triangle> = t.iter().rev().copied().collect();
    assert_eq!(a, ids(&feature::features_of_facets(&back)));
    let mixed: Vec<Triangle> = (0..t.len()).map(|i| t[(i * 7 + 3) % t.len()]).collect();
    assert_ne!(t.len() % 7, 0, "the step visits each facet");
    assert_eq!(a, ids(&feature::features_of_facets(&mixed)));
}

/// A wall bent to radius `r` in `n` strips of width `w`.
fn arc_wall(r: f64, w: f64, n: usize) -> Vec<Triangle> {
    sheet(n, 1, |i, j| {
        let a = w * i as f64 / r;
        [r * a.sin(), r - r * a.cos(), 10.0 * j as f64]
    })
}

#[test]
fn a_real_bend_stays_a_bend() {
    // Each strip of a 1 mm wide, r 10 000 wall stands 1e-4 mm off its neighbour.
    let t = arc_wall(10_000.0, 1.0, 12);
    let f = feature::features_of_facets(&t);
    assert!(f.faces.len() >= 12, "no strip joins its neighbour: {} faces", f.faces.len());
    assert!(f.faces.iter().all(|f| f.facets.len() <= 2), "a face is a strip or half of one");
    assert_eq!(pick_faces(&f), 1, "the wall is one pick");
}

#[test]
fn a_slow_curve_does_not_creep_into_one_flat() {
    // Neighbours bend 1e-6 mm, less than the bound, but the wall as a whole
    // stands 2e-4 mm off a plane: no face can hold it.
    let t = arc_wall(1e6, 1.0, 40);
    let f = feature::features_of_facets(&t);
    assert!(f.faces.len() > 4, "{} faces", f.faces.len());
    for face in &f.faces {
        for &i in &face.facets {
            for c in [t[i as usize].a, t[i as usize].b, t[i as usize].c] {
                let d = c.x * face.normal[0] + c.y * face.normal[1] + c.z * face.normal[2] - face.offset;
                assert!(d.abs() < 3e-6, "a corner is {d} mm off its face");
            }
        }
    }
}

#[test]
fn each_planar_face_of_a_step_file_is_one_face_and_one_pick_of_its_own() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models");
    let bytes = std::fs::read(dir.join("fig8.step")).expect("the fixture");
    let read = step::parse_open(&bytes, 30_000_000, 0.005).expect("it reads");
    let table = read.faces.expect("a B-rep table");
    let f = feature::features_of_facets(&read.mesh.facets);
    let keys = feature::weld_keys(&f);
    let mut faces: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    let mut sources: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    for (i, &face) in f.facet_face.iter().enumerate() {
        let Some(id) = table.face_of(i) else { continue };
        faces.entry(id).or_default().insert(face);
        sources.entry(keys[face as usize]).or_default().insert(id);
    }
    let mut planes = 0;
    for (id, on) in &faces {
        if !matches!(table.faces[*id as usize].surface, FaceSurface::Plane { .. }) {
            continue;
        }
        planes += 1;
        assert_eq!(on.len(), 1, "source plane {id} is one face");
        for face in on {
            assert_eq!(sources[&keys[*face as usize]].len(), 1, "a click on plane {id} picks it alone");
        }
    }
    assert_eq!(planes, 10, "the planes of the part");
}
