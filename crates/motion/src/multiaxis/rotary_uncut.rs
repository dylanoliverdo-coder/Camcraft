//! #6168: a Rotary Offset that cut only above the model, while stock
//! stands in an interior recess, refuses by name. The ladder names the
//! fact (`NO_LEVEL_ON_MODEL`). A sleeve around a constant-radius bar is
//! stock above the skin, not beside it: the levels above clear that
//! sleeve, and the note stays.
//! Provenance: the same refusal words as the 3D Pocket app arm
//! (`open_side::uncut_beside`); no vendor material.

use std::collections::HashMap;

use crate::cl::{MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;
use crate::machining3d::NO_LEVEL_ON_MODEL;

use super::axis;
use super::rotary_uncut_surface as surface;
use super::tilt::AxisControl;
use super::wrap_exit;

/// The stock (mm) past the part's own radius that counts as standing
/// beside it. The app's wall margin is the same 0.05 mm.
const STOCK_BESIDE_MM: f64 = 0.05;

/// What the world exit needs of the development, plus whether the
/// stock stands outside a run that cut no level beside the model.
pub(super) struct Exit {
    pub ax: axis::Axis,
    pub e1: Point3,
    pub e2: Point3,
    pub rho_ref: f64,
    pub r: f64,
    pub uncut: bool,
}

/// An interior station of the OUTER skin sits more than
/// [`STOCK_BESIDE_MM`] under `rho_max`. End-cap vertices lie on the
/// station ends, so a plain bar's caps are not a recess. A vertex counts
/// only when nothing of the part lies past it on its own radial ray at or
/// above that floor: a bore step or an inner groove sits under the outer
/// wall, so it is not stock beside the model (#6381 review).
pub(super) fn recess(
    facets: &[Triangle],
    origin: Point3,
    axis_dir: Point3,
    rho_max: f64,
    v_lo: f64,
    v_hi: f64,
) -> bool {
    let Some((lo, hi)) = surface::interior(v_lo, v_hi) else {
        return false;
    };
    let span = v_hi - v_lo;
    // The largest station offset of the cover ray: far past `ray_hit`'s
    // edge tolerance. The offset of each vertex is also at most a quarter
    // of the station extent of its own facets, so the ray stays inside
    // the feature of that vertex, however long the bar, and its own walls
    // keep it under the floor ([`local_side`], #6381 review).
    let side_max = (span * 1e-6).max(1e-6);
    let floor = rho_max - STOCK_BESIDE_MM;
    let local = |q: Point3| {
        let d = q - origin;
        let v = d.dot(axis_dir);
        let w = Point3::new(
            d.x - axis_dir.x * v,
            d.y - axis_dir.y * v,
            d.z - axis_dir.z * v,
        );
        (v, w)
    };
    let bins = Bins::new(facets, &local);
    let tol = surface::flat_tol(facets, &local, span);
    let local_side = local_side(facets, &local, axis_dir, floor, tol);
    let point_open = |q: Point3, v: f64, w: Point3, side: f64| -> bool {
        let rho = w.dot(w).sqrt();
        if rho.is_nan() || rho >= floor || rho <= 1e-12 {
            return false;
        }
        // A feature too small to put a ray beside it cannot be judged:
        // it counts as open, so the stock refuses by name. Only a facet
        // that reaches the floor can bound a ray this far ([`local_side`]).
        if !(side.is_finite() && side > tol) {
            return true;
        }
        // The ray straight out from the axis. A facet it meets covers `q`
        // when the facet's radius AT THE HIT reaches the floor. That
        // radius is the facet's vertex radii blended by the hit's
        // barycentric weights: a chord of a coarse outer wall still reads
        // as that wall (no chord sag), while a sloping wall of a V-groove
        // reads its own depth at the floor station, not the outer radius
        // of its far vertex (#6381 review). The ray starts a hair to each side
        // of `q`'s station, never on it: a square-walled groove's floor
        // vertex sits on the rim station, where the outer wall's top edge
        // runs along the ray and would cover the groove (#6381 review).
        // `q` is open when either side is open.
        let dir = Point3::new(w.x / rho, w.y / rho, w.z / rho);
        let covered = |dv: f64| {
            let vs = v + dv;
            if vs <= v_lo || vs >= v_hi {
                return true;
            }
            let o = Point3::new(
                q.x + axis_dir.x * dv,
                q.y + axis_dir.y * dv,
                q.z + axis_dir.z * dv,
            );
            let radius = |p: Point3| {
                let (_, pw) = local(p);
                pw.dot(pw).sqrt()
            };
            bins.near(vs).iter().any(|&i| {
                let t = &facets[i];
                ray_hit(o, dir, t).is_some_and(|(_, u, w)| {
                    let at = (1.0 - u - w) * radius(t.a) + u * radius(t.b) + w * radius(t.c);
                    at >= floor
                })
            })
        };
        !covered(-side) || !covered(side)
    };
    if facets.iter().flat_map(|t| [t.a, t.b, t.c]).any(|q| {
        let (v, w) = local(q);
        if v <= lo || v >= hi {
            return false;
        }
        let side = local_side
            .get(&key(q))
            .map_or(side_max, |&s| s.min(side_max));
        point_open(q, v, w, side)
    }) {
        return true;
    }
    // Also judge the interior of each facet that dips under `floor` inside
    // `(v_lo, v_hi)`, so a full-length slot or keyway with vertices only at
    // the end stations is judged by its surface, not its tessellation.
    facets.iter().any(|t| {
        surface::facet_sample(t, &local, axis_dir, floor, (lo, hi), side_max, tol)
            .is_some_and(|(q, v, w, side)| point_open(q, v, w, side))
    })
}

/// The exact position of a vertex, as a map key.
fn key(q: Point3) -> [u64; 3] {
    [q.x.to_bits(), q.y.to_bits(), q.z.to_bits()]
}

/// For each vertex under `floor`, the largest station offset of its cover
/// ray that its own facets allow: a quarter of each facet's station
/// extent, so the ray stays inside the feature, and half of the vertex's
/// clearance under the floor over the facet's rise per station on the
/// vertex's meridian, so a sloping wall at the ray still reads under the
/// floor however shallow or narrow the groove (#6381 review). The slope
/// bounds the ray only for a facet that can cover: one that reaches the
/// floor. A vertex whose facets all lie in one station, by the part's
/// own rounding (`tol`, a shoulder face in any placement), has no entry.
fn local_side(
    facets: &[Triangle],
    local: &dyn Fn(Point3) -> (f64, Point3),
    axis_dir: Point3,
    floor: f64,
    tol: f64,
) -> HashMap<[u64; 3], f64> {
    let mut out: HashMap<[u64; 3], f64> = HashMap::new();
    for t in facets {
        let at = [local(t.a), local(t.b), local(t.c)];
        let vs = at.map(|(v, _)| v);
        let e = vs[0].max(vs[1]).max(vs[2]) - vs[0].min(vs[1]).min(vs[2]);
        let covers = at.iter().any(|(_, w)| w.dot(*w).sqrt() >= floor);
        if !(e.is_finite() && surface::flat_extent(covers, e, 0.25 * e) > tol) {
            continue;
        }
        let n = (t.b - t.a).cross(t.c - t.a);
        let nn = n.dot(n).sqrt();
        if !(nn.is_finite() && nn > 0.0) {
            continue;
        }
        let along = n.dot(axis_dir).abs() / nn;
        for q in [t.a, t.b, t.c] {
            let (_, w) = local(q);
            let rho = w.dot(w).sqrt();
            let clear = floor - rho;
            if !(clear.is_finite() && clear > 0.0 && rho > 1e-12) {
                continue;
            }
            // The facet's rise per station on q's meridian plane is
            // |n.axis| / |n.dir|. A facet flat along the axis does not rise.
            let across = (n.dot(w) / (nn * rho)).abs();
            let s = if !covers || along <= 1e-12 {
                0.25 * e
            } else if across <= 1e-12 {
                0.0
            } else {
                (0.25 * e).min(0.5 * clear * across / along)
            };
            out.entry(key(q)).and_modify(|m| *m = m.min(s)).or_insert(s);
        }
    }
    out
}

/// The facets sorted into station bins, so each ray reads only its own.
struct Bins {
    lo: f64,
    step: f64,
    cells: Vec<Vec<usize>>,
}

impl Bins {
    fn new(facets: &[Triangle], local: &dyn Fn(Point3) -> (f64, Point3)) -> Self {
        let vs: Vec<[f64; 3]> = facets
            .iter()
            .map(|t| [local(t.a).0, local(t.b).0, local(t.c).0])
            .collect();
        let lo = vs.iter().flatten().copied().fold(f64::INFINITY, f64::min);
        let hi = vs
            .iter()
            .flatten()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        let n = ((facets.len() as f64).sqrt() as usize).clamp(1, 512);
        let span = hi - lo;
        let step = if span.is_finite() && span > 0.0 {
            span / n as f64
        } else {
            1.0
        };
        let mut cells = vec![Vec::new(); n];
        let cell = |v: f64| (((v - lo) / step).floor().max(0.0) as usize).min(n - 1);
        for (i, v) in vs.iter().enumerate() {
            let (a, b) = (v[0].min(v[1]).min(v[2]), v[0].max(v[1]).max(v[2]));
            if !(a.is_finite() && b.is_finite()) {
                continue;
            }
            for c in cells.iter_mut().take(cell(b) + 1).skip(cell(a)) {
                c.push(i);
            }
        }
        Bins { lo, step, cells }
    }

    fn near(&self, v: f64) -> &[usize] {
        let n = self.cells.len();
        let c = (((v - self.lo) / self.step).floor().max(0.0) as usize).min(n - 1);
        &self.cells[c]
    }
}

/// Moller-Trumbore ray-triangle hit: the distance and the barycentric
/// weights `u` (of `b`) and `w` (of `c`). Edges inclusive, so a ray along
/// a shared edge still hits. `None` for a parallel facet or a hit behind
/// the start.
fn ray_hit(o: Point3, d: Point3, t: &Triangle) -> Option<(f64, f64, f64)> {
    const EPS: f64 = 1e-9;
    let e1 = t.b - t.a;
    let e2 = t.c - t.a;
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-14 {
        return None;
    }
    let inv = 1.0 / det;
    let s = o - t.a;
    let u = s.dot(p) * inv;
    if !(-EPS..=1.0 + EPS).contains(&u) {
        return None;
    }
    let qv = s.cross(e1);
    let w = d.dot(qv) * inv;
    if w < -EPS || u + w > 1.0 + EPS {
        return None;
    }
    let dist = e2.dot(qv) * inv;
    (dist.is_finite() && dist > EPS).then_some((dist, u, w))
}

/// A developed feed went below the part's max radius, so a recess was cut.
fn cut_below(path: &Toolpath, rho_max: f64) -> bool {
    let floor = rho_max - STOCK_BESIDE_MM;
    path.moves
        .iter()
        .any(|m| m.kind != MoveKind::Rapid && (m.from.z < floor || m.to.z < floor))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn pack(
    base: Toolpath,
    ax: axis::Axis,
    e1: Point3,
    e2: Point3,
    rho_ref: f64,
    r: f64,
    rho_stock: f64,
    rho_max: f64,
    facets: &[Triangle],
    v_lo: f64,
    v_hi: f64,
) -> Result<(Toolpath, Exit), GenError> {
    // The window's own max radius decides whether a recess sits under
    // the skin in `[v_lo, v_hi]` (a stepped shaft windowed strictly to
    // its smaller-diameter section has no recess there).
    let uncut = base.notes.iter().any(|n| n.starts_with(NO_LEVEL_ON_MODEL)) && {
        let rho_win =
            surface::window_rho_max(facets, ax.origin, ax.dir, v_lo, v_hi).unwrap_or(rho_max);
        rho_stock > rho_win + STOCK_BESIDE_MM
            && !cut_below(&base, rho_win)
            && recess(facets, ax.origin, ax.dir, rho_win, v_lo, v_hi)
    };
    Ok((
        base,
        Exit {
            ax,
            e1,
            e2,
            rho_ref,
            r,
            uncut,
        },
    ))
}

/// The world exit, then the refusal. The ghost is the wrapped path.
pub(super) fn exit(
    base: &Toolpath,
    d: &Exit,
    c: &AxisControl,
    cap: Option<f64>,
) -> Result<Toolpath, GenError> {
    keep(
        wrap_exit::wrap_exit(base, &d.ax, &d.e1, &d.e2, d.rho_ref, d.r, c, cap)?,
        d.uncut,
    )
}

/// Refuse when `uncut` (the stock stands, and the ladder cut no level
/// beside the model). The note stays on the path when the stock does not.
/// The refusal names Rotary Offset, not the 3D Pocket ladder under it,
/// as the skipped-levels note does (#4967).
pub(super) fn keep(path: Toolpath, uncut: bool) -> Result<Toolpath, GenError> {
    if !uncut {
        return Ok(path);
    }
    let note = path
        .notes
        .iter()
        .find(|n| n.starts_with(NO_LEVEL_ON_MODEL))
        .map(String::as_str)
        .unwrap_or(NO_LEVEL_ON_MODEL);
    let tail = note.strip_prefix("3D Pocket").unwrap_or(note);
    Err(GenError::Invalid(format!(
        "Rotary Offset{tail}, so the stock beside the model stays standing - use a smaller tool, or pick the area to clear"
    ))
    .with_ghost(&path))
}
