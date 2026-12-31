//! Through wire-insert bore floor extension (`reach_through_bores`, #9908).
//!
//! When a through wire-insert (STI) thread's paired tap drill breaks out past
//! the thread's own exit run-out into clear air (or waste stock under the part),
//! that reach belongs to the same open bore. The floor is extended ONLY when:
//! - the drill's true physical radius reaches the insert ring `(nominal, major]`,
//! - the drill is an upright, non-rapid, on-axis cut in the same setup, and
//! - the model solid has no material in the ring `(nominal, major]` between the
//!   thread's exit face and the deeper drill floor (so a lower ear of a fork
//!   keeps the model verdict).
//!
//! Provenance: our own design over CamCraft's carried-body insert bore credit
//! (`credit_insert_bores`, #7297, #9908); no vendor material consulted.

use std::collections::HashMap;

use flecs_ecs::prelude::World;

use super::Planned;
use crate::cl::MoveKind;
use crate::geometry::Triangle;
use camcraft_sim::stock_sim::InsertBore;

/// Z margin (mm) below the thread exit face so the upper ear's own exit cap
/// does not register as material below the exit.
const Z_EPS: f64 = 1e-3;
/// Radial margin (mm) added around the insert ring when checking model clearance.
const R_TOL: f64 = 0.01;

/// Build the planned `(InsertBore, Option<exit_z>)` entries for one operation (#9908).
pub(crate) fn planned_inserts(
    tool: &crate::tools::Tool,
    params: &crate::operation::OpParams,
) -> Vec<(InsertBore, Option<f64>)> {
    let crate::operation::OpParams::Thread { holes, .. } = params else { return Vec::new() };
    let bores = crate::operation::thread_op::insert_bores(tool, params);
    let exit = |j: usize| holes.get(j).filter(|h| h.through).map(|h| h.floor_z);
    bores.into_iter().enumerate().map(|(j, b)| (b, exit(j))).collect()
}

/// Extend each through insert bore's `floor` to the deepest upright on-axis
/// non-rapid drill move in the same setup whose true physical radius reaches
/// `(b.nominal, b.major]`, provided the model has no material in that ring
/// between the thread's exit face and the deeper floor (#9908). Blind bores
/// (`exit_z == None`) keep their thread floor.
pub(crate) fn reach_through_bores(world: &World, planned: &mut [Planned], drill_radius: &[Option<f64>]) {
    let mut facets_by_setup: HashMap<Option<String>, Vec<Triangle>> = HashMap::new();
    for i in 0..planned.len() {
        if !planned[i].insert_bores.iter().any(|(_, exit_z)| exit_z.is_some()) {
            continue;
        }
        let setup = crate::setup::effective(world, planned[i].setup.as_deref());
        for j in 0..planned[i].insert_bores.len() {
            let (b, Some(exit_z)) = planned[i].insert_bores[j] else {
                continue;
            };
            if !b.is_sane() || !exit_z.is_finite() {
                continue;
            }
            let deepest = planned[..i]
                .iter()
                .zip(drill_radius[..i].iter().copied())
                .filter(|(p, r)| {
                    r.is_some_and(|rad| rad.is_finite() && rad > b.nominal && rad <= b.major)
                        && crate::setup::effective(world, p.setup.as_deref()) == setup
                })
                .flat_map(|(p, _)| p.moves.iter())
                .filter(|m| {
                    m.kind != MoveKind::Rapid
                        && m.arc.is_none()
                        && m.rotary.is_none()
                        && m.axis.is_none_or(|a| a.iter().all(|c| c.is_finite()) && a[2] > 1.0 - 1e-12)
                })
                .flat_map(|m| [m.from, m.to])
                .filter(|q| {
                    q.x.is_finite()
                        && q.y.is_finite()
                        && q.z.is_finite()
                        && (q.x - b.x).hypot(q.y - b.y) <= 1e-6
                })
                .map(|q| q.z)
                .fold(f64::INFINITY, f64::min);
            if !(deepest.is_finite() && deepest < b.floor) {
                continue;
            }
            let facets = facets_by_setup
                .entry(setup.clone())
                .or_insert_with(|| crate::setup_align::parts_facets_in(world, setup.as_deref()));
            if ring_clear_below(facets, &b, exit_z, deepest) {
                planned[i].insert_bores[j].0.floor = deepest;
            }
        }
    }
}

/// True when `facets` is non-empty and contains no solid material in the
/// annular cylinder `r in [b.nominal, b.major]`, `z in [deepest, exit_z - Z_EPS]`.
/// Checks both triangle overlap with the annular cylinder and vertical ray
/// parity at `z_mid` (catching solids spanning across `[deepest, exit_z]` with
/// no horizontal cap inside the interval).
fn ring_clear_below(facets: &[Triangle], b: &InsertBore, exit_z: f64, deepest: f64) -> bool {
    if facets.is_empty() || !exit_z.is_finite() || !deepest.is_finite() || deepest >= exit_z {
        return false;
    }
    let z_hi = exit_z - Z_EPS;
    let z_lo = deepest - Z_EPS;
    if z_lo >= z_hi {
        return true;
    }
    let r_out = b.major + R_TOL;
    let r_in = (b.nominal - R_TOL).max(0.0);
    let near: Vec<&Triangle> = facets
        .iter()
        .filter(|t| {
            let xmin = t.a.x.min(t.b.x).min(t.c.x);
            let xmax = t.a.x.max(t.b.x).max(t.c.x);
            let ymin = t.a.y.min(t.b.y).min(t.c.y);
            let ymax = t.a.y.max(t.b.y).max(t.c.y);
            xmax >= b.x - r_out && xmin <= b.x + r_out && ymax >= b.y - r_out && ymin <= b.y + r_out
        })
        .collect();

    // 1. Reject any model triangle overlapping the Z span inside the ring's XY footprint.
    for t in &near {
        let tz_min = t.a.z.min(t.b.z).min(t.c.z);
        let tz_max = t.a.z.max(t.b.z).max(t.c.z);
        if tz_min <= z_hi && tz_max >= z_lo {
            let d_min = tri_xy_dist(t, b.x, b.y);
            let d_max = [t.a, t.b, t.c]
                .into_iter()
                .map(|p| (p.x - b.x).hypot(p.y - b.y))
                .fold(0.0_f64, f64::max);
            if d_min <= r_out && d_max >= r_in {
                return false;
            }
        }
    }

    // 2. Reject a solid spanning across [z_lo, z_hi] with caps outside the interval.
    let z_mid = 0.5 * (z_lo + z_hi);
    let radii = [
        (b.nominal + 0.01).min(b.major),
        0.5 * (b.nominal + b.major),
        b.major,
    ];
    let n_ang = 16usize;
    for r in radii {
        for k in 0..n_ang {
            let ang = std::f64::consts::TAU * (k as f64 + 0.25) / n_ang as f64;
            let (px, py) = (b.x + r * ang.cos(), b.y + r * ang.sin());
            if point_inside_mesh_z(&near, px, py, z_mid) {
                return false;
            }
        }
    }
    true
}

/// Minimum XY distance from `(px, py)` to triangle `t` (0 if inside its XY projection).
fn tri_xy_dist(t: &Triangle, px: f64, py: f64) -> f64 {
    let a = (t.a.x, t.a.y);
    let b = (t.b.x, t.b.y);
    let c = (t.c.x, t.c.y);
    if point_in_tri_xy(a, b, c, (px, py)).is_some() {
        return 0.0;
    }
    seg_dist(a, b, (px, py))
        .min(seg_dist(b, c, (px, py)))
        .min(seg_dist(c, a, (px, py)))
}

fn seg_dist(a: (f64, f64), b: (f64, f64), p: (f64, f64)) -> f64 {
    let (ux, uy) = (b.0 - a.0, b.1 - a.1);
    let len2 = ux * ux + uy * uy;
    if len2 <= 0.0 {
        return (p.0 - a.0).hypot(p.1 - a.1);
    }
    let t = (((p.0 - a.0) * ux + (p.1 - a.1) * uy) / len2).clamp(0.0, 1.0);
    (a.0 + t * ux - p.0).hypot(a.1 + t * uy - p.1)
}

/// Returns `(u, v, w, signed_2x_area)` when `p` lies in or on the XY projection
/// of triangle `(a, b, c)` with non-zero XY area.
fn point_in_tri_xy(a: (f64, f64), b: (f64, f64), c: (f64, f64), p: (f64, f64)) -> Option<(f64, f64, f64, f64)> {
    let area = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    if area.abs() <= 1e-12 {
        return None;
    }
    let inv = 1.0 / area;
    let u = ((b.0 - p.0) * (c.1 - p.1) - (b.1 - p.1) * (c.0 - p.0)) * inv;
    let v = ((c.0 - p.0) * (a.1 - p.1) - (c.1 - p.1) * (a.0 - p.0)) * inv;
    let w = 1.0 - u - v;
    const EPS: f64 = -1e-9;
    (u >= EPS && v >= EPS && w >= EPS).then_some((u, v, w, area))
}

/// Vertical ray test at `(px, py, z_mid)` against outward-wound triangles.
/// Returns true if odd crossing count or positive net outward-Z crossings lie above `z_mid`.
fn point_inside_mesh_z(tris: &[&Triangle], px: f64, py: f64, z_mid: f64) -> bool {
    let mut above = 0usize;
    let mut net: i32 = 0;
    for t in tris {
        if let Some((u, v, w, area)) = point_in_tri_xy((t.a.x, t.a.y), (t.b.x, t.b.y), (t.c.x, t.c.y), (px, py)) {
            let z = u * t.a.z + v * t.b.z + w * t.c.z;
            if z > z_mid {
                above += 1;
                net += if area > 0.0 { 1 } else { -1 };
            }
        }
    }
    above % 2 == 1 || net > 0
}
