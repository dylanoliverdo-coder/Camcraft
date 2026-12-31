//! Intersection of two closed convex bodies given as triangles (#2586):
//! the bodies of the generated machine model are blocks and cylinders,
//! each convex. Two convex polyhedra are apart if and only if a face
//! normal of one or a cross product of two edge directions separates
//! them (the separating axis theorem). An axis that separates the
//! corners of two bodies proves them apart even when one is not convex;
//! the test is then on its convex hull, and an overlap proves nothing
//! (#3641: a URDF mesh need not be convex, [`is_convex`]).
//!
//! A body that translates along a straight line sweeps the Minkowski sum
//! of itself and the segment ([`Hull::swept`]): the hull of its two end
//! poses, whose faces are its own and those of each edge drawn along the
//! line, and whose edges are its own and the line.
//! Provenance: Gottschalk, Lin, Manocha, "OBBTree", SIGGRAPH 1996, and
//! Ericson, "Real-Time Collision Detection", 2005, ch. 4-5; the swept
//! body is the Minkowski sum of convex geometry. Our own code.

use camcraft_sim::geometry::Triangle;

type V = [f64; 3];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: V) -> Option<V> {
    let n = dot(a, a).sqrt();
    (n > 1e-12 && n.is_finite()).then(|| [a[0] / n, a[1] / n, a[2] / n])
}

/// A convex body: its corners, its face normals and its edge directions.
pub struct Hull {
    pub lo: V,
    pub hi: V,
    verts: Vec<V>,
    normals: Vec<V>,
    edges: Vec<V>,
}

/// Add `d` to `set` unless a parallel direction is in it.
fn push_dir(set: &mut Vec<V>, d: V) {
    if !set.iter().any(|s| dot(cross(*s, d), cross(*s, d)) < 1e-12) {
        set.push(d);
    }
}

impl Hull {
    /// The hull of `tris`. `None` for no triangle or a non-finite one.
    #[must_use]
    pub fn new(tris: &[Triangle]) -> Option<Self> {
        let mut h = Hull { lo: [f64::INFINITY; 3], hi: [f64::NEG_INFINITY; 3], verts: Vec::new(), normals: Vec::new(), edges: Vec::new() };
        for t in tris {
            let p = [[t.a.x, t.a.y, t.a.z], [t.b.x, t.b.y, t.b.z], [t.c.x, t.c.y, t.c.z]];
            if p.iter().flatten().any(|v| !v.is_finite()) {
                return None;
            }
            for v in p {
                for (k, c) in v.iter().enumerate() {
                    h.lo[k] = h.lo[k].min(*c);
                    h.hi[k] = h.hi[k].max(*c);
                }
                h.verts.push(v);
            }
            if let Some(n) = unit(cross(sub(p[1], p[0]), sub(p[2], p[0]))) {
                push_dir(&mut h.normals, n);
            }
            for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                if let Some(e) = unit(sub(p[b], p[a])) {
                    push_dir(&mut h.edges, e);
                }
            }
        }
        (!h.verts.is_empty()).then_some(h)
    }

    /// The body swept along the straight translation `d`: the hull of
    /// its pose at the start and its pose moved by `d`. Exact for a convex
    /// body; for one that is not, it holds the swept body.
    #[must_use]
    pub fn swept(&self, d: V) -> Self {
        let mut h = Hull { lo: self.lo, hi: self.hi, verts: self.verts.clone(), normals: self.normals.clone(), edges: self.edges.clone() };
        let Some(u) = unit(d) else { return h };
        for v in &self.verts {
            let w = [v[0] + d[0], v[1] + d[1], v[2] + d[2]];
            for (k, c) in w.iter().enumerate() {
                h.lo[k] = h.lo[k].min(*c);
                h.hi[k] = h.hi[k].max(*c);
            }
            h.verts.push(w);
        }
        for e in &self.edges {
            if let Some(n) = unit(cross(*e, u)) {
                push_dir(&mut h.normals, n);
            }
        }
        push_dir(&mut h.edges, u);
        h
    }

    fn range(&self, axis: V) -> (f64, f64) {
        self.verts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            let d = dot(*v, axis);
            (lo.min(d), hi.max(d))
        })
    }
}

/// Whether the bounding boxes of `a` and `b` overlap by more than `tol`.
#[must_use]
pub fn boxes_overlap(a: &Hull, b: &Hull, tol: f64) -> bool {
    (0..3).all(|k| a.lo[k] < b.hi[k] - tol && b.lo[k] < a.hi[k] - tol)
}

/// Whether `a` and `b` overlap by more than `tol` along every axis: a
/// touch (faces in contact) is not an overlap.
#[must_use]
pub fn overlap(a: &Hull, b: &Hull, tol: f64) -> bool {
    if !boxes_overlap(a, b, tol) {
        return false;
    }
    let apart = |axis: V| {
        let (alo, ahi) = a.range(axis);
        let (blo, bhi) = b.range(axis);
        ahi <= blo + tol || bhi <= alo + tol
    };
    if a.normals.iter().chain(&b.normals).any(|n| apart(*n)) {
        return false;
    }
    for ea in &a.edges {
        for eb in &b.edges {
            if let Some(axis) = unit(cross(*ea, *eb))
                && apart(axis)
            {
                return false;
            }
        }
    }
    true
}

/// Whether the closed body `tris` is convex: every corner on or behind
/// the plane of every face, to a millionth of its size. A face of no
/// area states no plane and is skipped.
#[must_use]
pub fn is_convex(tris: &[Triangle]) -> bool {
    let corners: Vec<V> = tris.iter().flat_map(|t| [[t.a.x, t.a.y, t.a.z], [t.b.x, t.b.y, t.b.z], [t.c.x, t.c.y, t.c.z]]).collect();
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for v in &corners {
        for k in 0..3 {
            lo[k] = lo[k].min(v[k]);
            hi[k] = hi[k].max(v[k]);
        }
    }
    let eps = 1e-6 * dot(sub(hi, lo), sub(hi, lo)).sqrt() + 1e-12;
    tris.iter().all(|t| {
        let p = [t.a.x, t.a.y, t.a.z];
        let Some(n) = unit(cross(sub([t.b.x, t.b.y, t.b.z], p), sub([t.c.x, t.c.y, t.c.z], p))) else { return true };
        let off = dot(n, p);
        corners.iter().all(|v| dot(n, *v) <= off + eps)
    })
}
