//! Fixtures of the thread plug pins (#6374 S5): the S2 synthetic thread
//! tubes, and a flat plate with two threaded through holes that share both
//! end faces (the plan's blocker-1 case). Provenance: our own generator on
//! top of the S2 one (fan and zipper triangulations).

use std::collections::HashMap;
use std::f64::consts::TAU;

use camcraft_geometry::geometry::{Point3, Triangle};
use camcraft_geometry::thread_plug::{from_find, PlugThread};
use camcraft_kernel::thread_detect::{detect, DetectLimits, Detection, FaceKind, ThreadFind};
use camcraft_kernel::CancelToken;

use crate::thread_util::{thread, Model, Spec, BOTTOM, OUTER, TOP};

/// Half the side of one plate cell.
pub const CELL: f64 = 8.0;

/// The facets of a model, in triangle order (facet i is triangle i).
pub fn facets(m: &Model) -> Vec<Triangle> {
    let p = |v: u32| {
        let q = m.positions[v as usize];
        Point3::new(q[0], q[1], q[2])
    };
    m.triangles.iter().map(|t| Triangle::new(p(t[0]), p(t[1]), p(t[2]))).collect()
}

/// The finds of a model that must detect completely, sorted along x.
pub fn finds(m: &Model) -> Vec<ThreadFind> {
    match detect(&m.input(), DetectLimits::default(), &CancelToken::new()) {
        Ok(Detection::Complete(mut f)) => {
            f.sort_by(|a, b| a.axis_origin[0].total_cmp(&b.axis_origin[0]));
            f
        }
        other => panic!("expected a complete detection, got {other:?}"),
    }
}

/// The facets of the given record faces.
pub fn facets_of(m: &Model, faces: &[u32]) -> Vec<usize> {
    (0..m.triangles.len()).filter(|&t| faces.contains(&m.tri_face[t])).collect()
}

/// The plug thread of `find` with bore radius `bore`.
pub fn plug_thread(m: &Model, find: &ThreadFind, id: u32, bore: f64) -> PlugThread {
    from_find(id, find, bore, facets_of(m, &find.thread_faces), facets_of(m, &find.end_faces)).expect("a clean through thread")
}

/// An ISO internal thread in a tube of outer radius `outer`.
pub fn tube(major: f64, pitch: f64, length: f64, outer: f64) -> Model {
    let mut s = Spec::iso(major, pitch, length);
    s.outer = outer;
    thread(&s)
}

/// The signed volume of a facet soup (positive when wound outward).
pub fn volume(f: &[Triangle]) -> f64 {
    f.iter().map(|t| t.a.dot(t.b.cross(t.c)) / 6.0).sum()
}

/// The area of a regular polygon of `n` sides on radius `r`.
pub fn polygon_area(n: usize, r: f64) -> f64 {
    n as f64 / 2.0 * r * r * (TAU / n as f64).sin()
}

/// Every directed edge of the welded facets has exactly one reverse, no
/// facet repeats a vertex: closed, manifold, consistently wound, and so
/// free of T-junctions.
pub fn assert_watertight(f: &[Triangle]) {
    let key = |p: Point3| [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()];
    let mut ids: HashMap<[u64; 3], usize> = HashMap::new();
    let mut edges: HashMap<(usize, usize), usize> = HashMap::new();
    for (i, t) in f.iter().enumerate() {
        let v: Vec<usize> = [t.a, t.b, t.c].iter().map(|&p| {
            let n = ids.len();
            *ids.entry(key(p)).or_insert(n)
        }).collect();
        assert!(v[0] != v[1] && v[1] != v[2] && v[0] != v[2], "facet {i} is degenerate");
        let n = (t.b - t.a).cross(t.c - t.a);
        assert!(n.dot(n) > 1e-24, "facet {i} has no area");
        for k in 0..3 {
            assert!(edges.insert((v[k], v[(k + 1) % 3]), i).is_none(), "directed edge used twice at facet {i}");
        }
    }
    for &(a, b) in edges.keys() {
        assert!(edges.contains_key(&(b, a)), "open edge {a}->{b}");
    }
}

/// Bit equality of two facet lists.
pub fn same_bits(a: &[Triangle], b: &[Triangle]) -> bool {
    let bits = |t: &Triangle| [t.a, t.b, t.c].map(|p| [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()]);
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| bits(x) == bits(y))
}

fn push_z(m: &mut Model, t: [u32; 3], face: u32, up: bool) {
    let (a, b, c) = (m.positions[t[0] as usize], m.positions[t[1] as usize], m.positions[t[2] as usize]);
    let nz = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    m.triangles.push(if (nz > 0.0) == up { t } else { [t[0], t[2], t[1]] });
    m.tri_face.push(face);
}

/// The square boundary of a cell centred at `cx`, counter-clockwise, at `z`;
/// `segs / 8` points per half side, symmetric so that two cells meet on
/// bit-equal vertices.
fn square(cx: f64, segs: usize) -> Vec<[f64; 2]> {
    let h = segs / 8;
    let side: Vec<f64> = (0..2 * h)
        .map(|m| {
            let k = m as f64 - h as f64 + 0.5;
            let t = CELL * (k.abs() * TAU / segs as f64).tan();
            if k < 0.0 { -t } else { t }
        })
        .collect();
    let mut out = Vec::new();
    out.extend(side.iter().map(|&y| [cx + CELL, y]));
    out.push([cx + CELL, CELL]);
    out.extend(side.iter().map(|&x| [cx - x, CELL]));
    out.push([cx - CELL, CELL]);
    out.extend(side.iter().map(|&y| [cx - CELL, -y]));
    out.push([cx - CELL, -CELL]);
    out.extend(side.iter().map(|&x| [cx + x, -CELL]));
    out.push([cx + CELL, -CELL]);
    out
}

/// A plate of two square cells side by side, each with one threaded
/// through hole of `specs[i]`; both holes share the bottom and top faces.
/// Every spec has the same z0, length and segs, and outer < CELL.
pub fn plate(specs: [Spec; 2]) -> Model {
    let mut m = Model::default();
    let (z0, z1) = (specs[0].z0, specs[0].z0 + specs[0].length);
    m.faces = vec![
        FaceKind::Plane { origin: [0.0, 0.0, z0], normal: [0.0, 0.0, -1.0] },
        FaceKind::Plane { origin: [0.0, 0.0, z1], normal: [0.0, 0.0, 1.0] },
    ];
    let mut at: HashMap<[u64; 3], u32> = HashMap::new();
    let mut squares: Vec<[Vec<u32>; 2]> = Vec::new();
    for (ci, spec) in specs.iter().enumerate() {
        let cx = 2.0 * CELL * ci as f64;
        let tube = thread(spec);
        let base = m.positions.len() as u32;
        m.positions.extend(tube.positions.iter().map(|p| [p[0] + cx, p[1], p[2]]));
        let face0 = m.faces.len() as u32 - 2;
        for f in &tube.faces[2..] {
            m.faces.push(match f.clone() {
                FaceKind::Cylinder { origin, axis, radius } => FaceKind::Cylinder { origin: [origin[0] + cx, origin[1], origin[2]], axis, radius },
                other => other,
            });
        }
        let outer_face = face0 + OUTER;
        m.faces[outer_face as usize] = FaceKind::Other;
        let mut rings: [Vec<u32>; 2] = [Vec::new(), Vec::new()];
        for (t, &f) in tube.triangles.iter().zip(&tube.tri_face) {
            if f == OUTER {
                for &v in t {
                    let z = tube.positions[v as usize][2];
                    let e = usize::from(z == z1);
                    if (z == z0 || z == z1) && !rings[e].contains(&(v + base)) {
                        rings[e].push(v + base);
                    }
                }
                continue;
            }
            let face = if f == BOTTOM || f == TOP { f } else { face0 + f };
            m.triangles.push(t.map(|v| v + base));
            m.tri_face.push(face);
        }
        let ang = |m: &Model, v: u32| {
            let p = m.positions[v as usize];
            p[1].atan2(p[0] - cx)
        };
        let mut sq: [Vec<u32>; 2] = [Vec::new(), Vec::new()];
        for (e, z) in [(0usize, z0), (1usize, z1)] {
            rings[e].sort_by(|&a, &b| ang(&m, a).total_cmp(&ang(&m, b)));
            for p in square(cx, spec.segs) {
                let key = [p[0].to_bits(), p[1].to_bits(), z.to_bits()];
                let n = m.positions.len() as u32;
                let id = *at.entry(key).or_insert(n);
                if id == n {
                    m.positions.push([p[0], p[1], z]);
                }
                sq[e].push(id);
            }
            let mut all: Vec<(f64, bool, u32)> = rings[e].iter().map(|&v| (ang(&m, v), true, v)).collect();
            all.extend(sq[e].iter().map(|&v| (ang(&m, v), false, v)));
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            let last_sq = *sq[e].iter().max_by(|&&p, &&q| ang(&m, p).total_cmp(&ang(&m, q))).unwrap();
            let (mut a, mut b) = (rings[e][rings[e].len() - 1], last_sq);
            let up = e == 1;
            let face = if up { TOP } else { BOTTOM };
            for (_, is_ring, p) in all {
                push_z(&mut m, [a, b, p], face, up);
                if is_ring { a = p } else { b = p }
            }
        }
        squares.push(sq);
    }
    // The side walls: square edges used by one cell only.
    let wall = m.faces.len() as u32;
    m.faces.push(FaceKind::Other);
    let mut count: HashMap<(u32, u32), u32> = HashMap::new();
    for sq in &squares {
        let s = &sq[1];
        for i in 0..s.len() {
            let (a, b) = (s[i], s[(i + 1) % s.len()]);
            *count.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    let below = |m: &Model, v: u32| -> u32 {
        let p = m.positions[v as usize];
        let key = [p[0].to_bits(), p[1].to_bits(), z0.to_bits()];
        at[&key]
    };
    for sq in &squares {
        let s = &sq[1];
        for i in 0..s.len() {
            let (a, b) = (s[i], s[(i + 1) % s.len()]);
            if count[&(a.min(b), a.max(b))] != 1 {
                continue;
            }
            let (c, d) = (below(&m, a), below(&m, b));
            // Counter-clockwise from above: the outside is on the right.
            m.triangles.push([a, c, d]);
            m.triangles.push([a, d, b]);
            m.tri_face.push(wall);
            m.tri_face.push(wall);
        }
    }
    m
}
