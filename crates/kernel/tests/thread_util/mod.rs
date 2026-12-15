//! Synthetic modeled-thread meshes for the thread detector tests (#6374 S2):
//! a thick tube with an internal thread on the z axis, cut flat at both
//! ends, as a closed mesh wound outward with the record face of each
//! triangle. Provenance: the ISO 68-1 basic profile (root flat, flank,
//! crest flat, flank) swept along a circular helix; our own generator.

#![allow(dead_code)]

pub mod clip;

use std::f64::consts::TAU;

use camcraft_kernel::P3;
use camcraft_kernel::thread_detect::{FaceKind, ThreadInput};

pub const BOTTOM: u32 = 0;
pub const TOP: u32 = 1;
pub const OUTER: u32 = 2;
pub const ROOT: u32 = 3;
pub const CREST: u32 = 4;
pub const FLANK_A: u32 = 5;
pub const FLANK_B: u32 = 6;

/// One synthetic thread.
#[derive(Debug, Clone)]
pub struct Spec {
    pub major: f64,
    pub minor: f64,
    pub pitch: f64,
    pub starts: usize,
    /// Axial widths of the root flat, the flank from root to crest, the
    /// crest flat and the flank from crest to root (their sum is `pitch`).
    pub root_w: f64,
    pub flank_a: f64,
    pub crest_w: f64,
    pub flank_b: f64,
    /// The thread runs from z = `z0` to z = `z0 + length`.
    pub z0: f64,
    pub length: f64,
    /// Mesh columns per turn.
    pub segs: usize,
    /// Radius of the outer wall of the tube.
    pub outer: f64,
    /// One crest face per turn instead of one crest face.
    pub crest_split: bool,
    /// dr/dz of crest and root (a tapered thread); 0 for a straight one.
    pub taper: f64,
    /// Material inside (a shaft with an external thread or groove).
    pub external: bool,
    /// A blind thread: a flat floor at `z0` closes the hole (the solid goes
    /// on 2 mm below it).
    pub floor: bool,
}

impl Spec {
    /// An ISO 68-1 internal thread: root flat P/8, crest flat P/4, 60 degree
    /// flanks, minor D - 1.0825 P.
    pub fn iso(major: f64, pitch: f64, length: f64) -> Spec {
        Spec {
            major,
            minor: major - 1.0825 * pitch,
            pitch,
            starts: 1,
            root_w: pitch / 8.0,
            flank_a: 5.0 * pitch / 16.0,
            crest_w: pitch / 4.0,
            flank_b: 5.0 * pitch / 16.0,
            z0: 0.0,
            length,
            segs: 96,
            outer: major,
            crest_split: false,
            taper: 0.0,
            external: false,
            floor: false,
        }
    }

    /// The same depth with another included flank angle; the root flat stays.
    pub fn with_flank_deg(mut self, deg: f64) -> Spec {
        let depth = (self.major - self.minor) / 2.0;
        let a = depth * (deg / 2.0).to_radians().tan();
        self.flank_a = a;
        self.flank_b = a;
        self.crest_w = self.pitch - self.root_w - 2.0 * a;
        assert!(self.crest_w > 0.0, "the flanks leave no crest");
        self
    }

    fn lead(&self) -> f64 {
        self.pitch * self.starts as f64
    }

    /// The radius at profile position `phi` (axial, one pitch period).
    fn radius(&self, phi: f64) -> f64 {
        let (hi, lo) = (self.major / 2.0, self.minor / 2.0);
        let p = phi.rem_euclid(self.pitch);
        let e = 1e-12;
        if p <= self.root_w + e {
            hi
        } else if p <= self.root_w + self.flank_a + e {
            hi - (p - self.root_w) / self.flank_a * (hi - lo)
        } else if p <= self.root_w + self.flank_a + self.crest_w + e {
            lo
        } else {
            lo + (p - self.root_w - self.flank_a - self.crest_w) / self.flank_b * (hi - lo)
        }
    }
}

/// A test model: faces, positions, triangles, the face of each triangle.
#[derive(Debug, Clone, Default)]
pub struct Model {
    pub faces: Vec<FaceKind>,
    pub positions: Vec<P3>,
    pub triangles: Vec<[u32; 3]>,
    pub tri_face: Vec<u32>,
}

impl Model {
    pub fn input(&self) -> ThreadInput<'_> {
        ThreadInput {
            faces: &self.faces,
            positions: &self.positions,
            triangles: &self.triangles,
            tri_face: &self.tri_face,
        }
    }

    fn push(&mut self, t: [u32; 3], face: u32) {
        self.triangles.push(t);
        self.tri_face.push(face);
    }

    /// The mirror image in x (a left-hand thread from a right-hand one).
    pub fn mirrored(&self) -> Model {
        let mut m = self.clone();
        for p in &mut m.positions {
            p[0] = -p[0];
        }
        for t in &mut m.triangles {
            t.swap(1, 2);
        }
        for f in &mut m.faces {
            match f {
                FaceKind::Plane { origin, normal } => {
                    origin[0] = -origin[0];
                    normal[0] = -normal[0];
                }
                FaceKind::Cylinder { origin, axis, .. } | FaceKind::Cone { origin, axis, .. } => {
                    origin[0] = -origin[0];
                    axis[0] = -axis[0];
                }
                _ => {}
            }
        }
        m
    }
}

fn round_face(spec: &Spec, r: f64) -> FaceKind {
    if spec.taper == 0.0 {
        FaceKind::Cylinder { origin: [0.0, 0.0, 0.0], axis: [0.0, 0.0, 1.0], radius: r }
    } else {
        FaceKind::Cone { origin: [0.0, 0.0, 0.0], axis: [0.0, 0.0, 1.0], radius_at_origin: r, half_angle: spec.taper.atan() }
    }
}

/// The strips of one lead: `(start phi, width, face)`, zero widths left out.
fn strips(spec: &Spec) -> Vec<(f64, f64, u32)> {
    let mut out = Vec::new();
    for s in 0..spec.starts {
        let mut at = s as f64 * spec.pitch;
        for (w, face) in [(spec.root_w, ROOT), (spec.flank_a, FLANK_A), (spec.crest_w, CREST), (spec.flank_b, FLANK_B)] {
            if w > 1e-12 {
                out.push((at, w, face));
            }
            at += w;
        }
    }
    out
}

/// The threaded tube (or the threaded shaft) of `spec`.
pub fn thread(spec: &Spec) -> Model {
    let mut m = Model::default();
    let (z0, z1) = (spec.z0, spec.z0 + spec.length);
    m.faces = vec![
        FaceKind::Plane { origin: [0.0, 0.0, z0], normal: [0.0, 0.0, -1.0] },
        FaceKind::Plane { origin: [0.0, 0.0, z1], normal: [0.0, 0.0, 1.0] },
        FaceKind::Cylinder { origin: [0.0, 0.0, 0.0], axis: [0.0, 0.0, 1.0], radius: spec.outer },
        round_face(spec, spec.major / 2.0),
        round_face(spec, spec.minor / 2.0),
        FaceKind::Spline,
        FaceKind::Spline,
    ];
    let rows = strips(spec);
    let nrow = rows.len();
    let k = spec.lead() / TAU;
    let d = TAU / spec.segs as f64;
    let i_min = (((z0 - spec.lead()) / k) / d).floor() as i64 - 2;
    let i_max = ((z1 / k) / d).ceil() as i64 + 2;
    let ncol = (i_max - i_min + 1) as usize + spec.segs;
    // Vertex (column, row); row `nrow` is row 0 one turn on.
    for c in 0..ncol {
        let psi = (i_min + c as i64) as f64 * d + 0.37 * d;
        for &(phi, _, _) in &rows {
            let z = k * psi + phi;
            let r = spec.radius(phi + 1e-9) + spec.taper * z;
            m.positions.push([r * psi.cos(), r * psi.sin(), z]);
        }
    }
    let vid = |c: usize, row: usize| -> u32 {
        if row == nrow { ((c + spec.segs) * nrow) as u32 } else { (c * nrow + row) as u32 }
    };
    let mut crest_faces = std::collections::BTreeMap::new();
    let mut raw = Vec::new();
    for c in 0..(i_max - i_min) as usize {
        let psi = (i_min + c as i64) as f64 * d + 0.37 * d;
        for (row, &(_, _, face)) in rows.iter().enumerate() {
            let face = if face == CREST && spec.crest_split {
                let turn = (psi / TAU).floor() as i64;
                let next = 7 + crest_faces.len() as u32;
                *crest_faces.entry(turn).or_insert(next)
            } else {
                face
            };
            let (a, b, cc, dd) = (vid(c, row), vid(c + 1, row), vid(c + 1, row + 1), vid(c, row + 1));
            // Wound so that the normal points to the axis (outward of the tube).
            if spec.external {
                raw.push(([a, b, cc], face));
                raw.push(([a, cc, dd], face));
            } else {
                raw.push(([a, cc, b], face));
                raw.push(([a, dd, cc], face));
            }
        }
    }
    for _ in 0..crest_faces.len() {
        m.faces.push(round_face(spec, spec.minor / 2.0));
    }
    let (lo, hi) = clip::clip_z(&mut m, raw, z0, z1);
    if spec.external {
        clip::disk(&mut m, &lo, z0, BOTTOM, false);
        clip::disk(&mut m, &hi, z1, TOP, true);
    } else if spec.floor {
        // The floor faces up into the hole; a cap closes the solid below.
        m.faces[BOTTOM as usize] = FaceKind::Plane { origin: [0.0, 0.0, z0], normal: [0.0, 0.0, 1.0] };
        let cap = m.faces.len() as u32;
        m.faces.push(FaceKind::Plane { origin: [0.0, 0.0, z0 - 2.0], normal: [0.0, 0.0, -1.0] });
        clip::disk(&mut m, &lo, z0, BOTTOM, true);
        let a = clip::ring(&mut m, spec.outer, spec.segs, z0 - 2.0);
        clip::disk(&mut m, &a, z0 - 2.0, cap, false);
        let b = clip::annulus(&mut m, &hi, spec.outer, spec.segs, z1, TOP, true);
        clip::outer_wall(&mut m, &a, &b, OUTER);
    } else {
        let a = clip::annulus(&mut m, &lo, spec.outer, spec.segs, z0, BOTTOM, false);
        let b = clip::annulus(&mut m, &hi, spec.outer, spec.segs, z1, TOP, true);
        clip::outer_wall(&mut m, &a, &b, OUTER);
    }
    m
}

/// A stepped bore (no flank faces): bore r1 from z 0 to 5, counterbore r2
/// from 5 to 10, in a tube of outer radius `outer`.
pub fn stepped_bore(r1: f64, r2: f64, outer: f64, segs: usize) -> Model {
    let z = [0.0, 5.0, 10.0];
    let cyl = |r: f64| FaceKind::Cylinder { origin: [0.0, 0.0, 0.0], axis: [0.0, 0.0, 1.0], radius: r };
    let plane = |h: f64, up: f64| FaceKind::Plane { origin: [0.0, 0.0, h], normal: [0.0, 0.0, up] };
    let faces = vec![plane(0.0, -1.0), cyl(r1), plane(5.0, 1.0), cyl(r2), plane(10.0, 1.0), cyl(outer)];
    // The closed profile in (r, z), one face per segment.
    let profile = [(r1, z[0]), (r1, z[1]), (r2, z[1]), (r2, z[2]), (outer, z[2]), (outer, z[0])];
    let seg_face = [1u32, 2, 3, 4, 5, 0];
    clip::revolve(faces, &profile, &seg_face, segs)
}
