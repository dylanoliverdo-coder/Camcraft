//! Certified ramp entries for waterline rings (`finishing3d::rings`).
//!
//! M8.2 B: on tilted steep walls (`n.z > 0.25`), the ball enters one radius
//! out along the contact normal, down a certified vertical column, and in along
//! a certified diagonal.
//! #8417: on vertical or near-vertical walls (`-0.05 <= n.z <= 0.25`), the
//! contact normal is horizontal so no outward normal lift exists; instead the
//! ball ramps continuously along the ring polyline down to `z_tip` at
//! `min(ramp_angle, 45°)`, from the level already cut above it or from the
//! approach plane (#8583, `along`), with every 3D ramp move certified clear
//! of every model facet by exact swept-ball distance (`dist_seg_tri`).
//! Downward-facing contacts (`n.z < -0.05`) and obstructed ramps still refuse
//! by name.
//!
//! Provenance: standard helical/zig-zag contour ramp entry of published CAM
//! practice and exact segment-triangle swept-sphere clearance; no vendor
//! material consulted.

use crate::cl::{Move, MoveKind, PathBuilder};
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;
use crate::stock_sim::dist_seg_tri;

use super::super::params::{Finish3DParams, SPLIT_MZ};
use super::super::support::closest_pt_tri;

#[path = "rings_ramp_along.rs"]
mod along;

/// Contact normals below this Z face downward (overhang/undercut) and cannot
/// accept a vertical-wall ring ramp.
const DOWNWARD_NZ: f64 = -0.05;

/// Contact normals above this Z lift an outward normal ramp (M8.2 B).
const NORMAL_RAMP_NZ: f64 = 0.25;

/// Planned certified ramp entry for one ring.
pub(super) enum RampEntry {
    /// Gentle tangent (`tilt < SPLIT_MZ`): vertical plunge is the ramp.
    Gentle,
    /// Outward normal diagonal from `cs` down to `entry` (M8.2 B).
    Normal { cs: Point3, approach_z: f64 },
    /// Helical or zig-zag ramp along the ring polyline down to `z_tip`.
    AlongRing(along::RingRamp),
}

/// Minimum `|n · facet_normal|` for a vertical-wall contact (`0.25` covers flat
/// walls `1.0` and convex corners down to ~30°, while excluding open-sheet
/// knife-edge rims where the contact normal is orthogonal to the sheet).
const WALL_ALONG_MIN: f64 = 0.25;

/// The contact normal at a tangent center and the maximum `|n · facet_normal|`
/// across all facets tying for the closest distance (`d <= best_d + 1e-6`):
/// `Some((n, max_along))`, or `None` when degenerate. Checking every tied facet
/// handles edges shared by a horizontal shelf and a vertical wall.
fn contact_normal(facets: &[Triangle], c: Point3) -> Option<(Point3, f64)> {
    let mut best_q: Option<Point3> = None;
    let mut best_d2 = f64::INFINITY;
    for f in facets {
        let q = closest_pt_tri(c, &[f.a, f.b, f.c]);
        let dx = c.x - q.x;
        let dy = c.y - q.y;
        let dz = c.z - q.z;
        let d2 = dx * dx + dy * dy + dz * dz;
        if d2 < best_d2 {
            best_d2 = d2;
            best_q = Some(q);
        }
    }
    let q = best_q?;
    let (dx, dy, dz) = (c.x - q.x, c.y - q.y, c.z - q.z);
    let len = (dx * dx + dy * dy + dz * dz).sqrt();
    if !(len.is_finite() && len > 1e-12) {
        return None;
    }
    let n = Point3::new(dx / len, dy / len, dz / len);
    let tie_d2 = (len + 1e-6) * (len + 1e-6);
    let mut max_along = 0.0_f64;
    for f in facets {
        let fq = closest_pt_tri(c, &[f.a, f.b, f.c]);
        let (fx, fy, fz) = (c.x - fq.x, c.y - fq.y, c.z - fq.z);
        if fx * fx + fy * fy + fz * fz <= tie_d2 {
            let m = f.normal();
            let mlen = (m.x * m.x + m.y * m.y + m.z * m.z).sqrt();
            if mlen.is_finite() && mlen > 1e-12 {
                max_along = max_along.max((n.x * m.x + n.y * m.y + n.z * m.z).abs() / mlen);
            }
        }
    }
    Some((n, max_along))
}

fn facet_aabb_overlaps(f: &Triangle, bounds: [f64; 6]) -> bool {
    let [xlo, xhi, ylo, yhi, zlo, zhi] = bounds;
    f.a.x.min(f.b.x.min(f.c.x)) <= xhi
        && f.a.x.max(f.b.x.max(f.c.x)) >= xlo
        && f.a.y.min(f.b.y.min(f.c.y)) <= yhi
        && f.a.y.max(f.b.y.max(f.c.y)) >= ylo
        && f.a.z.min(f.b.z.min(f.c.z)) <= zhi
        && f.a.z.max(f.b.z.max(f.c.z)) >= zlo
}

/// Does a straight center move from `a` to `b` keep the ball clear of
/// every facet to within `tol` of its radius?
pub(in super::super) fn leg_clears(facets: &[Triangle], a: Point3, b: Point3, r: f64, tol: f64) -> bool {
    let limit = r - tol;
    let bounds = [
        a.x.min(b.x) - r,
        a.x.max(b.x) + r,
        a.y.min(b.y) - r,
        a.y.max(b.y) + r,
        a.z.min(b.z) - r,
        a.z.max(b.z) + r,
    ];
    let near: Vec<[Point3; 3]> = facets
        .iter()
        .filter(|f| facet_aabb_overlaps(f, bounds))
        .map(|f| [f.a, f.b, f.c])
        .collect();
    let steps = 8;
    for k in 0..=steps {
        let t = k as f64 / steps as f64;
        let p = Point3::new(
            a.x + (b.x - a.x) * t,
            a.y + (b.y - a.y) * t,
            a.z + (b.z - a.z) * t,
        );
        for tri in &near {
            let q = closest_pt_tri(p, tri);
            let (dx, dy, dz) = (p.x - q.x, p.y - q.y, p.z - q.z);
            if (dx * dx + dy * dy + dz * dz).sqrt() < limit {
                return false;
            }
        }
    }
    true
}

/// Exact swept-ball clearance along the 3D ball-center segment `a -> b`:
/// returns `true` iff every facet stays at least `r - tol` from the segment.
fn seg_clears_exact(facets: &[Triangle], a: Point3, b: Point3, r: f64, tol: f64) -> bool {
    let limit = r - tol;
    let bounds = [
        a.x.min(b.x) - r,
        a.x.max(b.x) + r,
        a.y.min(b.y) - r,
        a.y.max(b.y) + r,
        a.z.min(b.z) - r,
        a.z.max(b.z) + r,
    ];
    facets
        .iter()
        .filter(|f| facet_aabb_overlaps(f, bounds))
        .all(|f| dist_seg_tri(a, b, f) >= limit)
}

/// Reason a ring ramp entry could not be planned.
#[derive(Debug)]
pub(super) enum PlanError {
    /// An open run (after splitting/trimming) is too short for the lap cap;
    /// caller skips it and reports it as rest (#8584).
    RunTooShort,
    /// Any other refusal (overhang, open edge, wall collision, zero angle).
    Refused(String),
}

fn too_short(closed: bool, msg: &'static str) -> PlanError {
    if closed { PlanError::Refused(msg.into()) } else { PlanError::RunTooShort }
}

fn fmt_angle(a: f64) -> String {
    if a == 0.0 || a.abs() >= 0.1 {
        format!("{a:.1}")
    } else if a.abs() >= 0.001 {
        format!("{a:.4}").trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        format!("{a:.6}").trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn dist2_pt2(a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (a.x - b.x, a.y - b.y);
    dx * dx + dy * dy
}

fn dist2_pt_seg2(p: Point2, a: Point2, b: Point2) -> f64 {
    let (abx, aby) = (b.x - a.x, b.y - a.y);
    let len2 = abx * abx + aby * aby;
    if len2 <= 1e-18 {
        return dist2_pt2(p, a);
    }
    let t = (((p.x - a.x) * abx + (p.y - a.y) * aby) / len2).clamp(0.0, 1.0);
    dist2_pt2(p, Point2::new(a.x + abx * t, a.y + aby * t))
}

/// Short open runs skipped for the lap cap, tracked so a later straight plunge
/// below a skipped level near its remaining stock refuses like `main` (#8584).
#[derive(Default)]
pub(super) struct SkippedRuns {
    runs: Vec<(f64, Vec<Point2>)>,
}

impl SkippedRuns {
    pub(super) fn record(&mut self, z_tip: f64, poly: &[Point2]) {
        self.runs.push((z_tip, poly.to_vec()));
    }

    pub(super) fn first_z(&self) -> Option<f64> {
        self.runs.first().map(|(z, _)| *z)
    }

    pub(super) fn guard_plunge(&self, b: &mut PathBuilder, entry: Point2, z_tip: f64, margin: f64) -> bool {
        let m2 = margin * margin;
        let hit = self.runs.iter().find(|(skip_z, poly)| {
            z_tip < skip_z - 1e-6
                && (poly.windows(2).any(|w| dist2_pt_seg2(entry, w[0], w[1]) <= m2)
                    || poly.first().is_some_and(|p| dist2_pt2(entry, *p) <= m2))
        });
        if let Some((skip_z, _)) = hit {
            b.note(format!(
                "ramp entry at z {skip_z:.4} refused: straight plunge at z {z_tip:.4} crosses stock left by skipped short open run"
            ));
            return true;
        }
        false
    }

    pub(super) fn guard_normal(&self, b: &mut PathBuilder, plan: &RampEntry, r: f64, tol: f64) -> bool {
        match plan {
            RampEntry::Normal { cs, .. } => self.guard_plunge(b, Point2::new(cs.x, cs.y), cs.z - r, 2.0 * r + tol),
            _ => false,
        }
    }
}

/// Report refused plunge columns and skipped short open ring runs, or refuse
/// with the lap-cap reason when no move was emitted at all (#8584).
pub(super) fn finish_ring_notes(
    b: &mut PathBuilder,
    any: bool,
    refused: usize,
    skipped: &SkippedRuns,
    ramp_angle: f64,
) -> Result<(), GenError> {
    if refused > 0 {
        b.note_lost(format!(
            "rings: {refused} ring entries refused - their plunge column from the approach plane crosses the solid; what hides there stands as rest, reported not cut"
        ));
    }
    let skipped_short = skipped.runs.len();
    if skipped_short == 0 {
        return Ok(());
    }
    let z = skipped.runs.first().map_or(0.0, |(z, _)| *z);
    let angle = fmt_angle(ramp_angle);
    if !any && !b.moves().iter().any(|m| m.kind != MoveKind::Rapid) {
        if refused > 0 {
            return Err(GenError::Invalid(format!(
                "ramp entry at z {z:.4} refused: {refused} ring entries refused and all {skipped_short} short open ring runs exceed the lap cap (ramp angle {angle} deg); use a larger ramp angle or a lower clearance plane"
            )));
        }
        return Err(GenError::Invalid(format!(
            "ramp entry at z {z:.4} refused: all {skipped_short} short open ring runs exceed the lap cap (ramp angle {angle} deg); use a larger ramp angle or a lower clearance plane"
        )));
    }
    b.note_lost(format!(
        "rings: {skipped_short} short open ring runs skipped (from z {z:.4}, ramp angle {angle} deg) - too short for a certified ramp entry within the lap cap; a steeper ramp or lower clearance plane brings them back; what hides there stands as rest, reported not cut"
    ));
    Ok(())
}

/// Plan a certified ramp entry for `poly` at `z_tip`. `cut` is the path laid
/// down so far, or `None` when the tool tilts later ([`along::plan`]).
#[allow(clippy::too_many_arguments)]
pub(super) fn plan_entry(
    facets: &[Triangle],
    poly: &[Point2],
    closed: bool,
    z_tip: f64,
    r: f64,
    p: &Finish3DParams,
    approach_z_at: &impl Fn(f64, f64) -> f64,
    cut: Option<&[Move]>,
) -> Result<RampEntry, PlanError> {
    let entry = poly[0];
    let c = Point3::new(entry.x, entry.y, z_tip + r);
    let Some((n, along)) = contact_normal(facets, c) else {
        return Err(PlanError::Refused("no contact direction at the ring entry".into()));
    };
    let tilt = (n.x * n.x + n.y * n.y).sqrt();
    if n.z < DOWNWARD_NZ {
        return Err(PlanError::Refused(
            "the contact faces down; no ramp entry can lift clear of an overhang".into(),
        ));
    }
    if n.z <= NORMAL_RAMP_NZ {
        if along < WALL_ALONG_MIN {
            return Err(PlanError::Refused(
                "the contact sits on an open edge rather than a wall; no ramp entry can lift off it".into(),
            ));
        }
        return along::plan(facets, poly, closed, z_tip, r, p, approach_z_at, cut).map(RampEntry::AlongRing);
    }
    if tilt < SPLIT_MZ {
        return Ok(RampEntry::Gentle);
    }
    let cs = Point3::new(c.x + r * n.x, c.y + r * n.y, c.z + r * n.z);
    let approach_z = approach_z_at(cs.x, cs.y);
    if cs.z > approach_z + r {
        return Err(PlanError::Refused("the ramp start sits above the approach plane".into()));
    }
    if !leg_clears(facets, Point3::new(cs.x, cs.y, approach_z + r), cs, r, p.tolerance) {
        return Err(PlanError::Refused("the vertical approach bites the wall".into()));
    }
    if !leg_clears(facets, cs, c, r, p.tolerance) {
        return Err(PlanError::Refused("the diagonal bites the wall".into()));
    }
    Ok(RampEntry::Normal { cs, approach_z })
}

/// Emit the air approach and ramp descent moves for a certified `RampEntry`.
/// Returns `true` when the entry was emitted; `false` for `RampEntry::Gentle`
/// (caller emits the standard plunge).
pub(super) fn emit_entry(
    b: &mut PathBuilder,
    plan: RampEntry,
    entry: Point2,
    z_tip: f64,
    p: &Finish3DParams,
    last: Option<f64>,
) -> bool {
    let cur = b.at();
    let r = p.tool_diameter * 0.5;
    let push_air = |b: &mut PathBuilder, x: f64, y: f64, approach_z: f64| match last {
        None => b.push(MoveKind::Rapid, Point3::new(x, y, approach_z), None),
        Some(lz) if lz != z_tip => {
            b.push(MoveKind::Rapid, Point3::new(cur.x, cur.y, approach_z), None);
            b.push(MoveKind::Rapid, Point3::new(x, y, approach_z), None);
        }
        Some(_) => {
            b.push(MoveKind::Feed, Point3::new(cur.x, cur.y, approach_z), Some(p.feed));
            b.push(MoveKind::Rapid, Point3::new(x, y, approach_z), None);
        }
    };
    match plan {
        RampEntry::Gentle => false,
        RampEntry::Normal { cs, approach_z } => {
            push_air(b, cs.x, cs.y, approach_z);
            if b.at().z > cs.z - r + 1e-9 {
                b.push(
                    MoveKind::Plunge,
                    Point3::new(cs.x, cs.y, cs.z - r),
                    Some(p.plunge_feed),
                );
            }
            b.push(
                MoveKind::Feed,
                Point3::new(entry.x, entry.y, z_tip),
                Some(p.plunge_feed),
            );
            true
        }
        RampEntry::AlongRing(ramp) => {
            push_air(b, ramp.start.x, ramp.start.y, ramp.approach_z);
            ramp.emit(b, p.plunge_feed);
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_plunge_checks_margin_and_level_and_normal_entry() {
        let mut s = SkippedRuns::default();
        s.record(5.0, &[Point2::new(0.0, 0.0), Point2::new(10.0, 0.0)]);
        let (r, tol) = (2.0, 0.03);
        let margin = 2.0 * r + tol;
        let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 20.0));
        // Inside 2r + tol (at 1.5r): must refuse (kills margin = r mutation).
        assert!(s.guard_plunge(&mut b, Point2::new(5.0, 1.5 * r), 4.0, margin));
        // Outside 2r + tol: must allow (kills margin = 1e9 mutation).
        assert!(!s.guard_plunge(&mut b, Point2::new(5.0, margin + 0.1), 4.0, margin));
        // Above skipped level: must allow (kills removing z_tip < skip_z check).
        assert!(!s.guard_plunge(&mut b, Point2::new(5.0, 0.0), 5.1, margin));
        // Certified Normal entry whose vertical plunge lands below skip_z within margin.
        let plan = RampEntry::Normal { cs: Point3::new(5.0, 1.5 * r, 4.0 + r), approach_z: 10.0 };
        assert!(s.guard_normal(&mut b, &plan, r, tol));
    }
}
