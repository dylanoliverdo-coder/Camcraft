//! Provenance: original floor and mouth classification by segment-triangle intersections, for #2601.

use super::cylinder::{coord, hypot, ray_hit, vkey};
use super::recognize::{set, Found, FIT_TOL};
use crate::geometry::{Point3, Triangle};
use std::collections::{HashMap, HashSet};

/// `(reverse, through)` from the floor evidence of `caps`. Wall-only
/// legacy meshes have no floor evidence, so they keep the existing
/// through verdict.
pub(super) fn ends((low, high): (bool, bool), through: bool) -> (bool, bool) {
    (high && !low, !low && !high && through)
}

/// Floor evidence at each wall end: (low end capped, high end capped).
/// A segment from inside the bore to just beyond each wall end can
/// meet a floor joined to that end's rim, but never a distant face or
/// an unrelated surface crossing the bore.
/// The transverse offset avoids floor fan seams.
/// Both capped is a sealed void (#5186): no straight tool reaches it.
pub(super) fn caps(
    tris: &[Triangle],
    (along, u, v): (usize, usize, usize),
    f: Found,
) -> (bool, bool) {
    let mut inside = Point3::new(0.0, 0.0, 0.0);
    set(&mut inside, along, (f.smin + f.smax) * 0.5);
    set(&mut inside, u, f.cu + f.rad * 0.4);
    set(&mut inside, v, f.cv + f.rad * 0.3);
    let capped = |end: f64, sign: f64| {
        let on_rim = |p: Point3| {
            (coord(p, along) - end).abs() <= 1e-6
                && (hypot(coord(p, u) - f.cu, coord(p, v) - f.cv) - f.rad).abs() <= FIT_TOL
        };
        let mut beyond = inside;
        set(&mut beyond, along, end + sign * 1e-6);
        let mut dir = Point3::new(0.0, 0.0, 0.0);
        set(&mut dir, along, sign);
        // Only floor patches inside this end's disc participate. Exterior
        // annuli and surfaces crossing the bore cannot connect a false cap.
        let floor_vertex = |p: Point3| {
            (coord(p, along) - end).abs() <= 1e-6
                && hypot(coord(p, u) - f.cu, coord(p, v) - f.cv) <= f.rad + FIT_TOL
        };
        let edges = |t: &Triangle| {
            [(t.a, t.b), (t.b, t.c), (t.c, t.a)].map(|(a, b)| {
                let (a, b) = (vkey(&a), vkey(&b));
                if a <= b {
                    (a, b)
                } else {
                    (b, a)
                }
            })
        };
        let mut by_edge: HashMap<_, Vec<usize>> = HashMap::new();
        let mut pending = Vec::new();
        for (i, t) in tris.iter().enumerate() {
            let vertices = [t.a, t.b, t.c];
            if !vertices.into_iter().all(floor_vertex) {
                continue;
            }
            for edge in edges(t) {
                by_edge.entry(edge).or_default().push(i);
            }
            if vertices.into_iter().filter(|&p| on_rim(p)).count() >= 2 {
                pending.push(i);
            }
        }
        // The hit facet can be wholly inside a subdivided floor. It must
        // belong to a patch connected by full edges to the bore rim.
        let mut visited = HashSet::new();
        while let Some(i) = pending.pop() {
            if !visited.insert(i) {
                continue;
            }
            let t = &tris[i];
            if ray_hit(inside, dir, t) && !ray_hit(beyond, dir, t) {
                return true;
            }
            for edge in edges(t) {
                if let Some(neighbors) = by_edge.get(&edge) {
                    pending.extend(neighbors.iter().copied().filter(|j| !visited.contains(j)));
                }
            }
        }
        // A drill point is not a planar patch: its facets leave the
        // end plane and stay inside the bore. An open mouth and a
        // countersink that flares outward do not.
        point_closes(tris, (along, u, v), f, end, sign)
    };
    (capped(f.smin, -1.0), capped(f.smax, 1.0))
}

/// Bearings of the cap probes, as fractions of the radius. All sit
/// half a radius off the axis, where the planar floor probe sits, on
/// the 3-4-5 bearing and its quarter turns. None is a rational
/// fraction of the turn, so no probe rides a fan seam.
const CAP_PROBES: [(f64, f64); 4] = [(0.4, 0.3), (-0.3, 0.4), (-0.4, -0.3), (0.3, -0.4)];

/// One cap rule for a floor that leaves the end plane: a drill
/// point, a dome, a frustum. It reads the surface, not the mesh. A
/// probe along the axis from inside the bore meets, past this end, a
/// facet that lies wholly inside the bore's own cylinder. How the
/// surface is cut into facets, and which facets touch the rim, does
/// not change the verdict. One probe that hits is enough: an uneven
/// or partial cap reads closed, the side that never drills through
/// it. There is no axial limit (#6789 rework 4): a point of any
/// included angle is closed however far its tip lies, and a facet
/// wholly inside the cylinder far past the end stands in the drill's
/// path, so closed is the safe verdict for it too.
/// A facet with a vertex outside the cylinder is a surface that
/// crosses the bore or flares out of it, as before.
fn point_closes(
    tris: &[Triangle],
    (along, u, v): (usize, usize, usize),
    f: Found,
    end: f64,
    sign: f64,
) -> bool {
    let past = |p: Point3| (coord(p, along) - end) * sign;
    // A cap starts at the rim, and the rim of a leaning bore lies behind `end`.
    let back = FIT_TOL + rim_spread(f.smax - f.smin, f.rad);
    let in_cap = |p: Point3| {
        let radial = hypot(coord(p, u) - f.cu, coord(p, v) - f.cv);
        past(p) >= -back && radial <= f.rad + FIT_TOL
    };
    let cap: Vec<&Triangle> = tris
        .iter()
        .filter(|t| {
            let vs = [t.a, t.b, t.c];
            vs.into_iter().all(in_cap) && vs.into_iter().any(|p| past(p) > 1e-6)
        })
        .collect();
    let mut dir = Point3::new(0.0, 0.0, 0.0);
    set(&mut dir, along, sign);
    CAP_PROBES.iter().any(|&(pu, pv)| {
        let mut o = Point3::new(0.0, 0.0, 0.0);
        set(&mut o, along, (f.smin + f.smax) * 0.5);
        set(&mut o, u, f.cu + f.rad * pu);
        set(&mut o, v, f.cv + f.rad * pv);
        cap.iter().any(|t| ray_hit(o, dir, t))
    })
}

/// How far (mm) behind a wall end the end's own rim can lie, for a
/// wall of axial `span` and radius `rad` that `classify` accepted.
/// The fit takes a lean of `sin <= 2 * FIT_TOL / H` over a wall of
/// length `H`. The rim then spreads `s = 2 * rad * sin` along the
/// axis, and `H = span - s`, so `s * (span - s) <= 4 * FIT_TOL * rad`:
/// `s` is under the low root, or the wall is thin and `s` is over the
/// high root. The leaning rim is an ellipse the same fit holds to
/// `s <= e = 4 * sqrt(FIT_TOL * rad)`, and the high root is under `e`
/// only while `span <= 1.25 * e`. There the whole span is the answer.
fn rim_spread(span: f64, rad: f64) -> f64 {
    let e2 = 16.0 * FIT_TOL * rad;
    let disc = span * span - e2;
    let spread = if e2 >= 0.0 && disc.is_finite() && span * span > 1.5625 * e2 {
        (span - disc.sqrt()) * 0.5
    } else {
        span
    };
    spread.max(0.0)
}

/// Parity ray for the radial through-law: from a point halfway
/// between the hole's floor and the mesh's far extreme, offset
/// half a radius off the axis (so it rides the tunnel, never the
/// wall), shoot along +axis and count mesh crossings. A solid
/// floor ahead makes the point's side material (an odd count to
/// infinity); an open exit - the tunnel continuous through faces
/// whose patches the hole itself removed - reads even. Tangencies
/// double-count here, which is why the offset rides the 3-4-5
/// bearing, not an axis: the floor's fan seams and the wall's rim
/// meridians stand at `k * 360/N` degrees, and atan2(3, 4) is no
/// rational fraction of the turn, so the ray can never land on two
/// facets of one surface at once. A misread reads blind, and a
/// blind through-hole's floor sits at the wall's own deepest
/// vertex - tangent, complete, just short of the exit allowance.
#[allow(clippy::too_many_arguments)] // flat geometry reads for one parity vote, like the doors' frames
pub(super) fn ray_open(
    tris: &[Triangle],
    along: usize,
    u: usize,
    v: usize,
    cu: f64,
    cv: f64,
    rad: f64,
    smin: f64,
    mesh_min: f64,
) -> bool {
    let mut o = Point3::new(0.0, 0.0, 0.0);
    set(&mut o, along, (smin + mesh_min) * 0.5);
    set(&mut o, u, cu + rad * 0.4);
    set(&mut o, v, cv + rad * 0.3);
    let mut d = Point3::new(0.0, 0.0, 0.0);
    set(&mut d, along, 1.0);
    let mut hits = 0usize;
    for t in tris {
        if ray_hit(o, d, t) {
            hits += 1;
        }
    }
    hits.is_multiple_of(2)
}
