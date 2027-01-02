//! The containment kinds' hole-wall excuse in the solid law (#1205): a
//! round hole imported as an inscribed n-gon stands inside its true
//! circle by each facet's sagitta, so a round tool finishing that circle
//! enters the facets by up to that much - the tessellation, not a cut.
//! The excuse is MEASURED, not assumed: a facet's sagitta about the
//! hole's own axis is its nearest vertex's radius less its nearest
//! approach to the axis (point-to-segment / point-in-triangle distance
//! in the plane square to the axis), and only a facet whose sagitta is
//! at most [`WALL_SAG`] reads as a round wall. A flat (a D-bore, a hex
//! or an octagon, a hole imported too coarse to be round) passes far
//! inside its corners' circle and is part steel like any other.
//!
//! Before #1205 the excuse was the dip of the facet's edges into the
//! TOOL's own disc, a bound that grows as the tool shrinks against the
//! hole; it let a thread mill cut 0.32 mm into an octagon's flats with no
//! warning. The excuse kept is never larger than that bound.
//!
//! A second excuse (#7027): an XY arc is swept as chords with the tool
//! widened by their sagitta, and a coarse vertex stands inside the
//! declared radius. Both are excused when every vertex the widened tool
//! reaches stands within [`WALL_SAG`] of that radius and on or above the
//! floor, and the facet's sagitta about the axis is at most [`WALL_SAG`].
//! A tool that passes the declared cylinder by more than the allowance
//! still holds the post, and so does a round wall further inside the
//! declared hole: that is a model hole narrower than the declared one,
//! and the tool cuts the steel behind it.
//!
//! Provenance: chord sagitta and point-to-segment distance from
//! elementary geometry; the cap is our own design (decision record
//! `docs/decisions/1205-hole-wall-nearest-point.md`). No vendor source.

use super::probe::Atom;
use super::swept::seg_dist;
use crate::geometry::{Point3, Triangle};

/// The deepest sagitta a facet may have about its hole's axis and still
/// be read as the tessellation of a round wall, mm: five gouge
/// tolerances - a 32-gon to r 10 mm, a 64-gon to r 41 mm - and
/// a tenth of what the flats of an octagon on r 5 mm stand inside it.
pub const WALL_SAG: f64 = 0.05;

/// One hole the operation declares: a point on its axis and the axis
/// direction (any length; a zero or non-finite one excuses nothing).
/// `radius` and `floor_z` name the hole the cutter is finishing: they
/// place the wall whose arc-sample widening is excused (#7027). The
/// sagitta excuse (#1205) does not read them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoleAxis {
    pub at: Point3,
    pub dir: [f64; 3],
    /// Declared radius, mm. Not positive: no arc-sample excuse.
    pub radius: f64,
    /// Floor of the declared hole, world Z, mm.
    pub floor_z: f64,
}

impl HoleAxis {
    /// A hole whose axis is the Z line through `(x, y)`. No radius, so
    /// the arc-sample widening is not excused.
    #[must_use]
    pub fn vertical(x: f64, y: f64) -> Self {
        Self { at: Point3::new(x, y, 0.0), dir: [0.0, 0.0, 1.0], radius: 0.0, floor_z: f64::NEG_INFINITY }
    }

    /// The hole a containment op finishes: axis, radius and floor.
    #[must_use]
    pub fn declared(x: f64, y: f64, radius: f64, floor_z: f64) -> Self {
        Self { radius, floor_z, ..Self::vertical(x, y) }
    }
}

/// One declared hole in the tool frame: axis XY, radius, floor height.
#[derive(Clone, Copy)]
pub(super) struct WallGrant {
    pub xy: [f64; 2],
    pub radius: f64,
    pub floor_z: f64,
}

/// The penetration excused on facet `t` (tool frame, the atom's axis
/// along +Z, the move `d`) for the hole axes `axes` (their XY in the
/// same frame, each parallel to the tool axis). Zero unless every
/// vertex stands outside the atom's reach along the move and the facet
/// is a round wall of one of the holes (sagitta at most [`WALL_SAG`]);
/// then the smaller of that sagitta and the facet edges' dip into the
/// atom's disc - never more than the pre-#1205 excuse. On top of that,
/// the arc-sample widening is excused on the declared wall
/// ([`arc_pad`], #7027).
pub(super) fn wall_excuse(t: &[[f64; 3]; 3], d: [f64; 3], atom: &Atom, allow: f64, grow: f64, axes: &[WallGrant]) -> f64 {
    if axes.is_empty() {
        return 0.0;
    }
    let grow = if grow.is_finite() { grow.max(0.0) } else { 0.0 };
    let rho = atom.rho_max() + grow;
    if !rho.is_finite() {
        return 0.0;
    }
    let pad = arc_pad(t, d, rho, grow, axes);
    let out = t.iter().all(|p| seg_dist([p[0], p[1]], [0.0, 0.0], [d[0], d[1]]) >= rho - allow);
    if !out {
        return pad;
    }
    let sag = axes.iter().filter_map(|ax| facet_sag(t, ax.xy)).filter(|&s| s <= WALL_SAG).fold(f64::NEG_INFINITY, f64::max);
    if !sag.is_finite() {
        return pad; // no axis reads the facet as its round wall
    }
    let mut dip = 0.0f64;
    for k in 0..3 {
        let (p, q) = (t[k], t[(k + 1) % 3]);
        let half = 0.5 * (q[0] - p[0]).hypot(q[1] - p[1]);
        if half < rho {
            dip = dip.max(rho - (rho * rho - half * half).sqrt());
        }
    }
    sag.min(dip).max(0.0).max(pad)
}

/// How far an arc sample may enter a declared wall without being a cut
/// (#7027). The tool is widened by `grow` so a chord encloses the arc,
/// and a coarse vertex stands inside the declared radius. The sum of
/// that widening and the deepest reached vertex's inset is tessellation
/// of the wall the bore is finishing. Zero when `grow` is not a positive
/// widening, when the tool reaches no vertex, or when a reached vertex
/// is off the wall band (a boss, the opening, a flat, a floor, the
/// annulus below the floor). The caller still adds the gouge allowance,
/// so a tool that passes the declared cylinder by more than that still
/// holds the post.
fn arc_pad(t: &[[f64; 3]; 3], d: [f64; 3], rho: f64, grow: f64, axes: &[WallGrant]) -> f64 {
    if grow.is_nan() || grow <= 0.0 {
        return 0.0;
    }
    let dist = |p: [f64; 3]| seg_dist([p[0], p[1]], [0.0, 0.0], [d[0], d[1]]);
    let hit: Vec<[f64; 3]> = t.iter().copied().filter(|p| dist(*p) < rho).collect();
    if hit.is_empty() {
        return 0.0;
    }
    let mut best = 0.0f64;
    for ax in axes {
        if !ax.radius.is_finite() || ax.radius <= WALL_SAG || !ax.floor_z.is_finite() {
            continue;
        }
        if facet_sag(t, ax.xy).is_none_or(|s| s > WALL_SAG) {
            continue;
        }
        let mut inset = 0.0f64;
        let mut on_wall = true;
        for p in &hit {
            let r = (p[0] - ax.xy[0]).hypot(p[1] - ax.xy[1]);
            if (r - ax.radius).abs() > WALL_SAG || p[2] < ax.floor_z {
                on_wall = false;
                break;
            }
            inset = inset.max(ax.radius - r);
        }
        if on_wall {
            best = best.max(inset.max(0.0) + grow);
        }
    }
    best
}

/// The facet's sagitta about the axis through `c` (square to the XY
/// plane of `t`'s frame): its nearest vertex's radius less its nearest
/// point's. `None` when anything is not finite - such a facet is never
/// excused.
pub(super) fn facet_sag(t: &[[f64; 3]; 3], c: [f64; 2]) -> Option<f64> {
    if !(c.iter().all(|v| v.is_finite()) && t.iter().flatten().all(|v| v.is_finite())) {
        return None;
    }
    let r = |p: [f64; 3]| (p[0] - c[0]).hypot(p[1] - c[1]);
    let vertex = r(t[0]).min(r(t[1])).min(r(t[2]));
    let s = vertex - nearest(t, c);
    s.is_finite().then_some(s.max(0.0))
}

/// Whether the part's wall about the vertical axis through `c` is a
/// tessellated circle wherever a tool reaching `reach` from that axis
/// could touch it between `z_lo` and `z_hi` (#894 x #1205): every wall
/// facet (normal square to the axis) standing nearer than `reach` to the
/// axis in that span has its sagitta about the axis at most [`WALL_SAG`].
/// A flat (an octagon, a D-bore) there, or anything not finite, answers
/// `false`; a thread mill's crests may pass only a round wall.
#[must_use]
pub fn hole_is_round(facets: &[Triangle], c: [f64; 2], reach: f64, z_lo: f64, z_hi: f64) -> bool {
    if !([c[0], c[1], reach, z_lo, z_hi].iter().all(|v| v.is_finite())) {
        return false;
    }
    facets.iter().all(|f| {
        let t = [[f.a.x, f.a.y, f.a.z], [f.b.x, f.b.y, f.b.z], [f.c.x, f.c.y, f.c.z]];
        if !t.iter().flatten().all(|v| v.is_finite()) {
            return false;
        }
        let (lo, hi) = t.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), p| (l.min(p[2]), h.max(p[2])));
        if hi < z_lo || lo > z_hi || nearest(&t, c) >= reach {
            return true; // out of the teeth's reach
        }
        let (u, v) = ([t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]], [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]]);
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len <= 1e-12 || n[2].abs() > 0.1 * len {
            return true; // a floor, a lid or a sliver: no wall to excuse
        }
        facet_sag(&t, c).is_some_and(|s| s <= WALL_SAG)
    })
}

/// The nearest distance from `c` to the facet's projection on the XY
/// plane: 0 when `c` lies inside it, else the nearest edge's.
pub(super) fn nearest(t: &[[f64; 3]; 3], c: [f64; 2]) -> f64 {
    let p = |k: usize| [t[k][0], t[k][1]];
    let o = |a: [f64; 2], b: [f64; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let (e1, e2, e3) = (o(p(0), p(1)), o(p(1), p(2)), o(p(2), p(0)));
    let inside = (e1 > 0.0 && e2 > 0.0 && e3 > 0.0) || (e1 < 0.0 && e2 < 0.0 && e3 < 0.0);
    if inside {
        return 0.0;
    }
    (0..3).map(|k| seg_dist(c, p(k), p((k + 1) % 3))).fold(f64::INFINITY, f64::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A vertical wall facet between the points at angles `a0`, `a1`
    /// (radians) on the circle of radius `r` about the origin.
    fn chord(r: f64, a0: f64, a1: f64) -> [[f64; 3]; 3] {
        let p = |a: f64, z: f64| [r * a.cos(), r * a.sin(), z];
        [p(a0, 0.0), p(a1, 0.0), p(a1, 5.0)]
    }

    #[test]
    fn a_chord_reads_its_own_sagitta_about_the_axis() {
        let half = std::f64::consts::PI / 8.0; // an octagon's side
        let s = facet_sag(&chord(5.0, -half, half), [0.0, 0.0]).expect("finite");
        assert!((s - 5.0 * (1.0 - half.cos())).abs() < 1e-12, "{s}");
        let fine = std::f64::consts::PI / 96.0;
        let s = facet_sag(&chord(5.0, -fine, fine), [0.0, 0.0]).expect("finite");
        assert!(s < 0.003, "a 96-gon on r 5 is round: {s}");
    }

    #[test]
    fn a_facet_over_the_axis_or_unreadable_is_never_round() {
        let floor = [[-1.0, -1.0, 0.0], [2.0, -1.0, 0.0], [-1.0, 2.0, 0.0]];
        assert!(facet_sag(&floor, [0.0, 0.0]).is_some_and(|s| s > WALL_SAG));
        let mut bad = chord(5.0, 0.0, 0.1);
        bad[1][0] = f64::NAN;
        assert_eq!(facet_sag(&bad, [0.0, 0.0]), None);
        assert_eq!(facet_sag(&chord(5.0, 0.0, 0.1), [f64::INFINITY, 0.0]), None);
    }

    #[test]
    fn a_hole_is_round_only_while_its_reachable_wall_is_a_fine_circle() {
        let ring = |r: f64, n: usize| -> Vec<Triangle> {
            let step = std::f64::consts::TAU / n as f64;
            (0..n)
                .map(|k| {
                    let w = chord(r, k as f64 * step, (k + 1) as f64 * step);
                    let p = |q: [f64; 3]| Point3::new(q[0], q[1], q[2]);
                    Triangle::new(p(w[0]), p(w[1]), p(w[2]))
                })
                .collect()
        };
        assert!(hole_is_round(&ring(5.0, 32), [0.0, 0.0], 5.0, 0.0, 5.0), "a 32-gon on r 5");
        assert!(!hole_is_round(&ring(5.0, 8), [0.0, 0.0], 5.0, 0.0, 5.0), "an octagon's flats");
        assert!(hole_is_round(&ring(5.0, 8), [0.0, 0.0], 4.5, 0.0, 5.0), "flats out of reach");
        assert!(hole_is_round(&ring(5.0, 8), [0.0, 0.0], 5.0, 6.0, 9.0), "flats out of the span");
        assert!(!hole_is_round(&ring(5.0, 32), [f64::NAN, 0.0], 5.0, 0.0, 5.0));
    }

    fn tri(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> Triangle {
        Triangle::new(Point3::new(a[0], a[1], a[2]), Point3::new(b[0], b[1], b[2]), Point3::new(c[0], c[1], c[2]))
    }

    /// A wall facet facing the axis, `r` from it, above the floor at z 10.
    fn inward(r: f64) -> Triangle {
        tri([r, -0.15, 10.2], [r, 0.0, 12.0], [r, 0.15, 10.2])
    }

    /// The review of #7073 (B1): the model hole is narrower than the
    /// declared one, and the bore to the declared radius cuts its wall.
    /// The declaration excuses none of it, near or deep.
    #[test]
    fn a_narrower_wall_inside_the_declared_hole_is_a_cut() {
        use super::super::probe::Cutter;
        use super::super::solid::{SolidLaw, solid_hits_walled};
        use super::super::types::{ToolGeom, Warning};
        use crate::cl::{Move, MoveKind, Toolpath};

        let geom = ToolGeom {
            radius: 3.0,
            nose_radius: 0.0,
            flute_len: 22.0,
            shank_radius: 4.0,
            shank_len: 20.0,
            holder_radius: 10.0,
            holder_len: 30.0,
        };
        let law = SolidLaw { step: 0.25, allow: 0.01, hole_walls: true };
        let hole = HoleAxis::declared(0.0, 0.0, 4.5, 10.0);
        let gouges = |x: f64, z: f64, mesh: &[Triangle]| {
            let feed = Move::new(MoveKind::Feed, Point3::new(x, -1.0, z), Point3::new(x, 1.0, z), Some(300.0));
            solid_hits_walled(&Toolpath::new(vec![feed]), mesh, &Cutter::flat(&geom), &law, &[hole])
                .iter()
                .any(|w| matches!(w, Warning::Gouge { .. }))
        };
        // The finish rides the declared wall and the step: no cut.
        let step = tri([3.2, -0.4, 10.0], [4.2, -0.4, 10.0], [3.6, 0.4, 10.0]);
        let own = [inward(4.5), step];
        assert!(!gouges(1.5, 10.0, &own), "the finish stays in the counterbore");
        assert!(gouges(1.5, 9.0, &own), "a tip through the step");
        assert!(gouges(2.2, 10.0, &own), "a cutter past the counterbore wall");
        for inset in [0.06, 0.1, 0.5, 0.75, 1.0, 1.75] {
            assert!(gouges(1.5, 10.0, &[inward(4.5 - inset)]), "a wall {inset} mm inside the declared radius");
        }
        let boss = tri([1.0, -0.15, 11.0], [1.0, 0.15, 11.0], [1.0, 0.0, 12.0]);
        assert!(gouges(1.5, 10.0, &[boss]), "a boss inside the hole");
    }

    /// The plate's move 42 (#7027): the widened flute meets coarse
    /// triangles whose reached vertices lie inside the 9 mm wall.
    /// Measured penetrations were 0.0069 and 0.0075 against an allowance
    /// of 0.005. The through-hole radius and a boss take nothing.
    #[test]
    fn an_arc_widened_flute_on_the_counterbore_wall_is_not_a_cut() {
        use super::super::probe::Prof;
        let d = [0.1501, -0.0132, 0.0];
        let atom = Atom { z0: 0.0, z1: 22.0, prof: Prof::Flat(3.0), cap: false, seat: false };
        let wall = WallGrant { xy: [0.206, 1.486], radius: 4.5, floor_z: 0.0 };
        let triangles = [
            (
                [
                    [0.04976418662655391, -3.007042283653284, 4.146653195532144],
                    [-0.019611507426368746, -3.1327193913689015, 4.220246892909861],
                    [-0.15307998254405675, -2.9966891237920734, 4.140695072428677],
                ],
                0.0069,
            ),
            (
                [
                    [0.25338180976703484, -3.008606311667343, 4.140324061093411],
                    [0.12715977499323827, -3.1225963687792913, 4.211582969497748],
                    [0.04976418662655391, -3.007042283653284, 4.146653195532144],
                ],
                0.0075,
            ),
        ];
        for (t, pen) in triangles {
            let ex = wall_excuse(&t, d, &atom, 0.005, 0.002, &[wall]);
            assert!(pen <= ex + 0.005, "pen {pen} stays inside the allowance, excuse {ex}");
        }
        let opening = WallGrant { xy: [0.206, 1.486], radius: 2.75, floor_z: 0.0 };
        assert_eq!(wall_excuse(&triangles[0].0, d, &atom, 0.005, 0.002, &[opening]), 0.0, "the through hole is not this wall");
        let boss = [[1.0, -0.15, 11.0], [1.0, 0.15, 11.0], [1.0, 0.0, 12.0]];
        assert_eq!(wall_excuse(&boss, d, &atom, 0.005, 0.002, &[wall]), 0.0, "a boss is not the wall");
        assert!(wall_excuse(&triangles[0].0, d, &atom, 0.005, 0.0, &[wall]) < 0.002, "a straight sweep widens nothing");
    }
}
