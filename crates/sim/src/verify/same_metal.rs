//! Whether a copy of a path enters only metal that is also there at the
//! place where the path was planned (#9434).
//!
//! Provenance: our own law. The clip of a polygon by half-spaces is the
//! textbook Sutherland-Hodgman walk, the inside test is a ray count, and a
//! convex solid is bounded by its support planes. No vendor material.
//!
//! A chamfer, a mark or a thread goes into the model by design, so a depth
//! cannot say if its copy stands at the right place: the least way out of an
//! edge is up, and it is the same beside the edge. So the metal is compared.
//! With the tool of the copy moved back to copy 1, the metal that it enters
//! must be metal there too, to the tolerance:
//!
//! 1. each facet of the copy's model that is in the tool lies in the metal at
//!    copy 1 or on its surface;
//! 2. no facet at copy 1 that is in the tool lies inside the copy's model;
//! 3. where no facet is in the tool, one point of the tool tells all of it.
//!
//! The facets are cut to the tool, and a facet is split at the planes that
//! cross it until each piece is proved or a point of it is out of the metal.
//! What cannot be proved in [`SPLITS`] steps is a hit, never a pass.

use super::midpose;
use super::probe::{Atom, Cutter, Frame, Prof};
use super::solid::{pieces, ARC_SAG};
use super::solid_index::SolidIndex;
use super::upright::is_upright;
use crate::cl::{normalize_axis, Move, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::stock_sim::dist_pt_tri;

/// Sample spacing on an arc in a vertical plane, mm ([`super::SolidLaw::step`]).
const STEP: f64 = 0.25;
/// The sides of the prism that stands for a round tool: 0.12 % over its radius.
const SIDES: usize = 64;
/// The most splits for one band of the tool on one piece of a move.
const SPLITS: usize = 20_000;
/// With more facets than this beside a piece, it is halved and not split at one of them.
const MANY: usize = 64;
/// Nearer than this, mm, a point is on a plane.
const ON: f64 = 1e-9;

type V = [f64; 3];

/// `n . x <= at`.
struct Side {
    n: V,
    at: f64,
}

/// A model, read at `by` from where a copy stands.
struct Solid<'a> {
    index: SolidIndex<'a>,
    by: V,
}

impl Solid<'_> {
    /// The facets whose boxes meet the box of `q`, grown by `tol`.
    fn near(&mut self, q: &[V], tol: f64) -> Vec<Triangle> {
        let by = self.by;
        let lo = [0, 1, 2].map(|k| q.iter().map(|v| v[k]).fold(f64::INFINITY, f64::min) - tol + by[k]);
        let hi = [0, 1, 2].map(|k| q.iter().map(|v| v[k]).fold(f64::NEG_INFINITY, f64::max) + tol + by[k]);
        let back = |p: Point3| Point3::new(p.x - by[0], p.y - by[1], p.z - by[2]);
        let found = self.index.near(lo, hi);
        found.into_iter().filter_map(|f| self.index.facet(f)).map(|t| Triangle { a: back(t.a), b: back(t.b), c: back(t.c) }).collect()
    }

    /// Whether `p` is in the metal; `None` where each ray grazes an edge.
    /// Bodies that overlap read as one, for either sense of the facets.
    fn inside(&mut self, p: V) -> Option<bool> {
        let p = [0, 1, 2].map(|k| p[k] + self.by[k]);
        [(0.0, 0.0), (1.37e-7, 0.71e-7), (-0.93e-7, 1.73e-7), (2.11e-7, -1.31e-7)].into_iter().find_map(|(dx, dy)| {
            let column = self.index.column(p[0] + dx, p[1] + dy)?;
            Some(column.iter().filter(|(z, _)| *z > p[2]).map(|(_, up)| if *up { 1 } else { -1 }).sum::<i32>() != 0)
        })
    }
}

/// The model at the copies and the model at copy 1, with the tool.
pub struct SameMetal<'a> {
    there: Solid<'a>,
    home: Solid<'a>,
    atoms: Vec<Atom>,
    tol: f64,
}

impl<'a> SameMetal<'a> {
    /// `there` is the model that a copy can meet, `home` the metal at copy 1.
    /// `None` when a mesh, the tool or `tol` cannot be read.
    pub fn new(there: &'a [Triangle], home: &'a [Triangle], cutter: &Cutter, tol: f64) -> Option<Self> {
        let solid = |f| Some(Solid { index: SolidIndex::build(f)?, by: [0.0; 3] });
        let atoms = cutter.atoms();
        (!atoms.is_empty() && tol.is_finite() && tol > 0.0).then_some(())?;
        Some(Self { there: solid(there)?, home: solid(home)?, atoms, tol })
    }

    /// The moves of `path` that, moved by `by`, enter metal which is not there
    /// at the place of `path` itself. `None` when a move cannot be read.
    pub fn extra(&mut self, path: &Toolpath, by: [f64; 3]) -> Option<Vec<usize>> {
        let whole = path.moves.iter().all(|m| m.from.is_finite() && m.to.is_finite()) && by.iter().all(|v| v.is_finite());
        whole.then_some(())?;
        self.there.by = by;
        let reach = self.atoms.iter().map(|a| a.z1).fold(0.0, f64::max);
        let poses = midpose::poses(path);
        let mut out = Vec::new();
        for (i, m) in path.moves.iter().enumerate() {
            if swept(m, poses.get(i).copied(), reach).into_iter().any(|(a, b, axis, grow)| self.enters(a, b, axis, grow)) {
                out.push(i);
            }
        }
        Some(out)
    }

    fn enters(&mut self, a: Point3, b: Point3, axis: Option<V>, grow: f64) -> bool {
        let (by, tol) = (self.there.by, self.tol);
        let fr = Frame::new(a, axis);
        let d = fr.local(b);
        let copy = Frame::new(Point3::new(a.x + by[0], a.y + by[1], a.z + by[2]), axis);
        (0..self.atoms.len()).any(|k| {
            let Some(atom) = self.atoms.get(k).copied() else { return true };
            self.there.index.hits_lo(&copy, d, &[atom], tol, tol, grow, &[], &[], false, &[]) && self.differs(&fr, d, &atom, grow)
        })
    }

    /// The three questions of the module text, for one band of the tool.
    fn differs(&mut self, fr: &Frame, d: V, atom: &Atom, grow: f64) -> bool {
        let tol = self.tol;
        let sides = sides(fr, d, atom, grow, tol);
        let room = room(fr, d, atom, grow);
        let mut left = SPLITS;
        let there = clipped(self.there.near(&room, 0.0), &sides);
        if !there.into_iter().all(|q| lies(q, &mut self.home, true, tol, &mut left)) {
            return true;
        }
        let home = clipped(self.home.near(&room, 0.0), &sides);
        if !home.into_iter().all(|q| lies(q, &mut self.there, false, tol, &mut left)) {
            return true;
        }
        let (o, s) = (fr.up(0.5 * (atom.z0 + atom.z1)), fr.end([0.5 * d[0], 0.5 * d[1], 0.5 * d[2]]));
        let p = [o.x + s.x, o.y + s.y, o.z + s.z];
        self.there.inside(p) != Some(false) && self.home.inside(p) != Some(true) && !close(&self.home.near(&[p], tol), p, tol)
    }
}

/// The pieces of a move: start, end, tool axis and how much wider the tool is
/// read. A pose that turns is read at its end and at the poses between.
fn swept(m: &Move, pose: Option<(midpose::Pose, midpose::Pose)>, reach: f64) -> Vec<(Point3, Point3, Option<V>, f64)> {
    let lean = |a: Option<V>| a.and_then(normalize_axis).filter(|a| !is_upright(a));
    let mut out: Vec<_> = pieces(m, STEP).into_iter().map(|(a, b, grow)| (a, b, lean(m.axis), grow)).collect();
    if let Some((a, b)) = pose.and_then(|(f, t)| midpose::change(f, t)) {
        let grow = if m.arc.is_some() { ARC_SAG } else { 0.0 };
        out.extend(midpose::intervals(m, a, b, reach, ARC_SAG).iter().map(|iv| (iv.p0, iv.p1, lean(Some(iv.am)), grow)));
    }
    out
}

/// The corners of a box round the swept band.
fn room(fr: &Frame, d: V, atom: &Atom, grow: f64) -> Vec<V> {
    let (o, r) = (fr.up(0.0), atom.rho_max() + grow);
    let ends = |k: usize, lo: f64, hi: f64| [lo + d[k].min(0.0), hi + d[k].max(0.0)];
    let (xs, ys, zs) = (ends(0, -r, r), ends(1, -r, r), ends(2, atom.z0, atom.z1));
    let at = |x: f64, y: f64, z: f64| {
        let e = fr.end([x, y, z]);
        [o.x + e.x, o.y + e.y, o.z + e.z]
    };
    xs.into_iter().flat_map(|x| ys.into_iter().flat_map(move |y| zs.into_iter().map(move |z| (x, y, z)))).map(|(x, y, z)| at(x, y, z)).collect()
}

/// Support planes of the swept band. They hold all of it, less `tol` at its
/// flank and its bottom: a cut no deeper than that is not a gouge.
fn sides(fr: &Frame, d: V, atom: &Atom, grow: f64, tol: f64) -> Vec<Side> {
    // The slopes of the flank, as (out, up).
    let slopes: Vec<(f64, f64)> = match atom.prof {
        Prof::Flat(_) => Vec::new(),
        Prof::Cone { k, .. } | Prof::Frus { k, .. } => vec![(1.0, -k)],
        Prof::Dove { k, .. } => vec![(1.0, k)],
        Prof::Bull { .. } | Prof::Zone { .. } | Prof::Ball(_) => [22.5_f64, 45.0, 67.5].iter().flat_map(|a| [-1.0, 1.0].map(|s| (a.to_radians().cos(), s * a.to_radians().sin()))).collect(),
    };
    let bands = 64;
    let height = |i: usize| atom.z0 + (atom.z1 - atom.z0) * i as f64 / bands as f64;
    let support = |n: V| {
        let out = n[0].hypot(n[1]);
        let own = (0..bands).map(|i| (height(i), height(i + 1))).map(|(lo, hi)| (atom.rho_peak(lo, hi) + grow) * out + (n[2] * lo).max(n[2] * hi));
        own.fold(f64::NEG_INFINITY, f64::max) + (n[0] * d[0] + n[1] * d[1] + n[2] * d[2]).max(0.0)
    };
    let o = fr.up(0.0);
    let side = |n: V, less: f64| {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let n = n.map(|v| v / len);
        let w = fr.end(n);
        Side { n: [w.x, w.y, w.z], at: support(n) - less + w.x * o.x + w.y * o.y + w.z * o.z }
    };
    // The first direction is that of the move, so its two flanks are exact.
    let flat = d[0].hypot(d[1]);
    let start = if flat > ON { d[1].atan2(d[0]) } else { 0.0 };
    let mut out = vec![side([0.0, 0.0, -1.0], tol), side([0.0, 0.0, 1.0], 0.0)];
    if flat > ON && d[2].abs() > ON {
        let n = [-d[2] * d[0] / flat, -d[2] * d[1] / flat, flat];
        out.extend([side(n, 0.0), side(n.map(|v| -v), tol)]);
    }
    for i in 0..SIDES {
        let (s, c) = (start + std::f64::consts::TAU * i as f64 / SIDES as f64).sin_cos();
        out.push(side([c, s, 0.0], tol));
        out.extend(slopes.iter().map(|(r, z)| side([c * r, s * r, *z], tol)));
    }
    out
}

fn minus(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn corners(t: &Triangle) -> [V; 3] {
    [t.a, t.b, t.c].map(|p| [p.x, p.y, p.z])
}

/// The part of the convex polygon `q` where `n . x <= at`.
fn cut(q: &[V], n: V, at: f64) -> Vec<V> {
    let mut out = Vec::with_capacity(q.len() + 1);
    for (a, b) in q.iter().zip(q.iter().cycle().skip(1)) {
        let (da, db) = (dot(n, *a) - at, dot(n, *b) - at);
        if da <= 0.0 {
            out.push(*a);
        }
        if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
            let t = da / (da - db);
            out.push([0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t));
        }
    }
    out
}

/// What of `facets` is in the tool.
fn clipped(facets: Vec<Triangle>, sides: &[Side]) -> Vec<Vec<V>> {
    let in_tool = |t: &Triangle| {
        let mut q = corners(t).to_vec();
        for s in sides {
            q = cut(&q, s.n, s.at);
            if q.len() < 3 {
                return None;
            }
        }
        Some(q)
    };
    facets.iter().filter_map(in_tool).collect()
}

fn point(v: V) -> Point3 {
    Point3::new(v[0], v[1], v[2])
}

fn close(facets: &[Triangle], p: V, tol: f64) -> bool {
    facets.iter().any(|t| dist_pt_tri(point(p), t) <= tol)
}

/// The plane of a facet: `None` for one with no area, whose neighbours carry it.
fn plane(t: &Triangle) -> Option<Side> {
    let [a, b, c] = corners(t);
    let (u, v) = (minus(b, a), minus(c, a));
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let len = dot(n, n).sqrt();
    let n = n.map(|v| v / len);
    (len > 1e-12 && n.iter().all(|v| v.is_finite())).then(|| Side { n, at: dot(n, a) })
}

/// Whether each point of `q` is in the metal of `solid` (`metal`) or out of it
/// (not `metal`), or no more than `tol` (1.5 x at a last small piece) from its surface.
fn lies(q: Vec<V>, solid: &mut Solid<'_>, metal: bool, tol: f64, left: &mut usize) -> bool {
    let mut todo = vec![q];
    while let Some(q) = todo.pop() {
        if q.len() < 3 {
            continue;
        }
        let near = solid.near(&q, tol);
        // The distance to a triangle is convex: its corners tell a polygon.
        if near.iter().any(|t| q.iter().all(|v| dist_pt_tri(point(*v), t) <= tol)) {
            continue;
        }
        let mid = [0, 1, 2].map(|k| q.iter().map(|v| v[k]).sum::<f64>() / q.len() as f64);
        if !close(&near, mid, tol) && solid.inside(mid) != Some(metal) {
            return false;
        }
        // A plane that `q` passes through: how far on its two sides, the less of them.
        let across = |s: &Side| {
            let (lo, hi) = q.iter().map(|v| dot(s.n, *v) - s.at).fold((0.0_f64, 0.0_f64), |(l, h), d| (l.min(d), h.max(d)));
            let m = dot(s.n, mid) - s.at;
            let stays = (lo >= -tol && hi <= tol) || lo >= -ON || hi <= ON || (m > tol && lo >= -tol) || (m < -tol && hi <= tol);
            (!stays).then_some((-lo).min(hi))
        };
        let worst = near.iter().filter_map(plane).filter_map(|s| Some((across(&s)?, s))).max_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, s)) = worst else { continue };
        let (from, wide) = q.iter().map(|v| (*v, dot(minus(*v, mid), minus(*v, mid)).sqrt())).fold((mid, 0.0), |a, b| if b.1 > a.1 { b } else { a });
        if wide <= 0.5 * tol {
            continue;
        }
        let Some(less) = left.checked_sub(1) else { return false };
        *left = less;
        let s = if near.len() > MANY {
            let n = minus(from, mid);
            Side { n, at: dot(n, mid) }
        } else {
            s
        };
        todo.push(cut(&q, s.n, s.at));
        todo.push(cut(&q, s.n.map(|v| -v), -s.at));
    }
    true
}
