//! Obstacle clearance for Multi-Axis Deburr: workholding fixtures and
//! the machine table checked against cone, flute, shank, holder, and
//! spindle bands with no chamfer exemption.
//! Provenance: elementary convex geometry (`deburr_clear`) applied to
//! workholding meshes and boxes; no vendor material consulted.

use std::collections::BTreeSet;

use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::avoid::Shank;
use super::deburr_clear::{above, band_planes, planes};
use super::deburr_pose::{add, scale, unit, Cross, Lean, Pose};
use super::facet_clip::intersection;

/// One physical obstacle (a workholding fixture or machine table) in the
/// facets frame that Multi-Axis Deburr must never touch or break.
#[derive(Clone, Copy, Debug)]
pub struct DeburrObstacle<'a> {
    /// Human-readable name (fixture tag or `Machine/Table`) included in
    /// skip notes and refusal errors when this obstacle blocks a cut.
    pub name: &'a str,
    /// Triangle mesh enclosing the obstacle in the facets frame.
    pub facets: &'a [Triangle],
}

/// One coaxial body band above the cutter tip for obstacle checks.
#[derive(Clone, Copy, Debug)]
pub struct DeburrBand {
    /// Distance from tool tip to the band's lower rim, mm.
    pub z: f64,
    /// Band radius from the tool axis, mm.
    pub radius: f64,
    /// Axial band length, mm.
    pub length: f64,
}

/// Precomputed axis-aligned bounding box for one physical obstacle.
pub(super) struct Obstacle<'a> {
    pub name: &'a str,
    pub facets: &'a [Triangle],
    pub bbox: [f64; 6],
}

/// Validate bands and precompute obstacle AABBs.
pub(super) fn prepare<'a>(
    obstacles: &[DeburrObstacle<'a>],
    extra_bands: &[DeburrBand],
) -> Result<Vec<Obstacle<'a>>, GenError> {
    for band in extra_bands {
        if ![band.z, band.radius, band.length].iter().all(|v| v.is_finite() && *v >= 0.0) {
            return Err(GenError::Invalid("multi-axis deburr obstacle band dimensions must be finite and non-negative".into()));
        }
    }
    let mut obs_boxes = Vec::with_capacity(obstacles.len());
    for obs in obstacles {
        if obs.facets.is_empty() {
            continue;
        }
        let Some(bbox) = bbox_of(obs.facets) else {
            return Err(GenError::Invalid(format!("multi-axis deburr obstacle '{}' has non-finite geometry", obs.name)));
        };
        obs_boxes.push(Obstacle { name: obs.name, facets: obs.facets, bbox });
    }
    Ok(obs_boxes)
}

/// Comma-separated deduplicated obstacle names flagged in `blocked`.
pub(super) fn blocked_names(obs_boxes: &[Obstacle<'_>], blocked: &[bool]) -> String {
    blocked
        .iter()
        .enumerate()
        .filter_map(|(i, hit)| hit.then_some(obs_boxes[i].name))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>()
        .join(", ")
}

/// Return indices into `obstacles` struck by the swept tool (cutter,
/// shank, holder, and any extra bands) without chamfer exemption: the
/// cut from tip to tip, and the plunge and exit along the axis between
/// each tip and the clearance plane.
#[allow(clippy::too_many_arguments)]
pub(super) fn blocking(
    lean: &Lean,
    pose: &Pose,
    cr: &Cross,
    tips: (Point3, Point3),
    clearance: f64,
    shank: Option<&Shank>,
    extra_bands: &[DeburrBand],
    obstacles: &[Obstacle<'_>],
) -> Vec<usize> {
    if obstacles.is_empty() {
        return Vec::new();
    }
    let diameter = 2.0 * lean.flank * lean.half.sin();
    let (Some(start), Some(end)) = (above(tips.0, pose.a, clearance, diameter), above(tips.1, pose.a, clearance, diameter)) else {
        return (0..obstacles.len()).collect();
    };
    let sweeps = [((tips.0, tips.1), pose.a), ((start, tips.0), pose.a), ((tips.1, end), pose.a)];
    strikes(lean, cr.n, &sweeps, shank, extra_bands, obstacles)
}

/// Return indices into `obstacles` struck by the rapid from the
/// clearance point `from` (with its axis) to the clearance point `to`
/// (with its axis), checked at the two axes and at their mean, as the
/// emitter turns the axis in air. `cr_n` is the chamfer normal of the
/// stretch that the rapid enters.
#[allow(clippy::too_many_arguments)]
pub(super) fn rapid(
    lean: &Lean,
    cr_n: Point3,
    from: (Point3, [f64; 3]),
    to: (Point3, [f64; 3]),
    shank: Option<&Shank>,
    extra_bands: &[DeburrBand],
    obstacles: &[Obstacle<'_>],
) -> Vec<usize> {
    if obstacles.is_empty() {
        return Vec::new();
    }
    let ((p0, a0), (p1, a1)) = (from, to);
    let mut sweeps = vec![((p0, p1), a1)];
    if a0 != a1 {
        sweeps.push(((p0, p1), a0));
        if let Some(mid) = unit(Point3::new(a0[0] + a1[0], a0[1] + a1[1], a0[2] + a1[2])) {
            sweeps.push(((p0, p1), [mid.x, mid.y, mid.z]));
        }
    }
    strikes(lean, cr_n, &sweeps, shank, extra_bands, obstacles)
}

/// The obstacles that any of `sweeps` (a translation and a fixed axis)
/// strikes with the whole tool.
fn strikes(
    lean: &Lean,
    cr_n: Point3,
    sweeps: &[((Point3, Point3), [f64; 3])],
    shank: Option<&Shank>,
    extra_bands: &[DeburrBand],
    obstacles: &[Obstacle<'_>],
) -> Vec<usize> {
    let bands = obstacle_bands(lean, shank, extra_bands);
    let h = lean.flank * lean.half.cos();
    let r = lean.flank * lean.half.sin();
    let max_z = bands.iter().fold(h, |acc, &(z, _, l)| acc.max(z + l));
    let max_r = bands.iter().fold(r, |acc, &(_, br, _)| acc.max(br));

    let mut blocked = vec![false; obstacles.len()];
    for &(sweep, axis_arr) in sweeps {
        let a = Point3::new(axis_arr[0], axis_arr[1], axis_arr[2]);
        let s_box = sweep_aabb(sweep, a, max_z, max_r);
        let hits: Vec<usize> = (0..obstacles.len())
            .filter(|&idx| !blocked[idx] && aabbs_overlap(&s_box, &obstacles[idx].bbox))
            .collect();
        if hits.is_empty() {
            continue;
        }
        let Some((v, side)) = basis_for_axis(a, cr_n, lean.half.sin()) else {
            return (0..obstacles.len()).collect();
        };
        let mut solids = Vec::with_capacity(1 + bands.len());
        solids.push(planes(sweep, a, v, side, 0.0, h, 0.0, lean.half.tan()));
        for &(z, radius, length) in &bands {
            if length > 0.0 && radius > 0.0 && [z, radius, length].iter().all(|v| v.is_finite()) {
                solids.push(band_planes(sweep, a, v, side, cr_n, z, radius, length));
            }
        }
        for idx in hits {
            if solids_hit_facets(&solids, obstacles[idx].facets, &s_box) {
                blocked[idx] = true;
            }
        }
    }
    blocked.into_iter().enumerate().filter_map(|(i, h)| h.then_some(i)).collect()
}

fn bbox_of(facets: &[Triangle]) -> Option<[f64; 6]> {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for f in facets {
        for p in [f.a, f.b, f.c] {
            if !p.is_finite() {
                return None;
            }
            b[0] = b[0].min(p.x);
            b[1] = b[1].min(p.y);
            b[2] = b[2].min(p.z);
            b[3] = b[3].max(p.x);
            b[4] = b[4].max(p.y);
            b[5] = b[5].max(p.z);
        }
    }
    b.iter().all(|v| v.is_finite()).then_some(b)
}

fn obstacle_bands(lean: &Lean, shank: Option<&Shank>, extra_bands: &[DeburrBand]) -> Vec<(f64, f64, f64)> {
    let h = lean.flank * lean.half.cos();
    let r = lean.flank * lean.half.sin();
    let mut out = Vec::new();
    if let Some(sh) = shank {
        if sh.flute_len > h {
            out.push((h, r, sh.flute_len - h));
        }
        if extra_bands.is_empty() {
            out.push((sh.flute_len, sh.shank_r, sh.shank_len));
            out.push((sh.flute_len + sh.shank_len, sh.holder_r, sh.holder_len));
        }
    }
    for b in extra_bands {
        out.push((b.z, b.radius, b.length));
    }
    out
}

fn basis_for_axis(a: Point3, cr_n: Point3, sin_half: f64) -> Option<(Point3, Point3)> {
    let v = unit(add(scale(cr_n, -1.0), scale(a, sin_half))).or_else(|| {
        let seed = if a.x.abs() < 0.9 { Point3::new(1.0, 0.0, 0.0) } else { Point3::new(0.0, 1.0, 0.0) };
        unit(a.cross(seed))
    })?;
    Some((v, a.cross(v)))
}

fn sweep_aabb(sweep: (Point3, Point3), a: Point3, max_z: f64, max_r: f64) -> [f64; 6] {
    let pad = max_r * 1.01 + 1e-2;
    [
        sweep.0.x.min(sweep.1.x) + (max_z * a.x).min(0.0) - pad,
        sweep.0.y.min(sweep.1.y) + (max_z * a.y).min(0.0) - pad,
        sweep.0.z.min(sweep.1.z) + (max_z * a.z).min(0.0) - pad,
        sweep.0.x.max(sweep.1.x) + (max_z * a.x).max(0.0) + pad,
        sweep.0.y.max(sweep.1.y) + (max_z * a.y).max(0.0) + pad,
        sweep.0.z.max(sweep.1.z) + (max_z * a.z).max(0.0) + pad,
    ]
}

fn aabbs_overlap(a: &[f64; 6], b: &[f64; 6]) -> bool {
    a[0] <= b[3] && a[3] >= b[0] && a[1] <= b[4] && a[4] >= b[1] && a[2] <= b[5] && a[5] >= b[2]
}

fn solids_hit_facets(solids: &[Vec<super::facet_clip::Plane>], facets: &[Triangle], s_box: &[f64; 6]) -> bool {
    facets.iter().any(|f| {
        let tb = [
            f.a.x.min(f.b.x.min(f.c.x)),
            f.a.y.min(f.b.y.min(f.c.y)),
            f.a.z.min(f.b.z.min(f.c.z)),
            f.a.x.max(f.b.x.max(f.c.x)),
            f.a.y.max(f.b.y.max(f.c.y)),
            f.a.z.max(f.b.z.max(f.c.z)),
        ];
        aabbs_overlap(&tb, s_box)
            && solids.iter().any(|solid| !intersection(f, solid).is_some_and(|poly| poly.is_empty()))
    })
}
