//! Rest-machining ring clipping (#1816): trims the shared waterline rings
//! to the cutter reach of the rest material so cleared-floor inner legs and
//! hole laps are omitted while preserving interior-out ordering and
//! crossing-free chains (both from `ring_chain.rs`, #3753).
//!
//! Provenance: geometric polyline clipping against the morphological rest zone
//! (O'Rourke, "Computational Geometry in C", ch. 7); clean-room, no vendor material consulted.

use crate::geo2d::{Point2, Region};

use super::face::GenError;
use super::rest2d::{REST_REACH, RestPlan};
use super::ring::{BOUNDARY_TOL, dist, on_boundary};
use super::ring_chain::{Piece, chain_pass, chain_pieces, interior_out, ring_family};

/// Parameter slack along a clipped edge.
const EPS: f64 = 1e-9;

/// Minimum length (mm) for a surviving clipped open pass.
const MIN_PIECE_LEN: f64 = 1e-6;

/// Plan concentric waterline passes over `plan.center`, clipped to the
/// cutter's reach around `plan.rest` (`r + REST_REACH * 0.5`), chained
/// interior-out within the clipped center area. Returns `(passes, cut_center)`.
pub(super) fn rest_passes(
    plan: &RestPlan,
    tool_diameter: f64,
    stepover: f64,
    climb: bool,
) -> Result<(Vec<Vec<Point2>>, Region), GenError> {
    let r = tool_diameter * 0.5;
    let raw_zone = plan.rest.offset(r + REST_REACH * 0.5)?;
    let cut_zone = if raw_zone.is_empty() { plan.center.clone() } else { raw_zone };
    let cut_center_raw = cut_zone.intersect(&plan.center)?;
    let cut_center = if cut_center_raw.is_empty() {
        plan.center.clone()
    } else {
        cut_center_raw
    };

    let mut pieces: Vec<Piece> = Vec::new();
    for (k, pts) in ring_family(&plan.center, stepover, climb)? {
        for (clipped, closed) in clip_loop(&pts, &cut_zone) {
            pieces.push(Piece { k, pts: clipped, closed });
        }
    }
    if pieces.is_empty() {
        return Err(GenError::Empty("no reachable rest material".into()));
    }

    interior_out(&mut pieces);
    // No homes: every pair within one ring step gets the full chord test.
    let passes = chain_pieces(&pieces, &cut_center, &[])
        .iter()
        .map(|chain| {
            // Two clipped pieces can meet in one point: feed it one time.
            let mut pass = chain_pass(&pieces, chain);
            pass.dedup();
            pass
        })
        .filter(|pass| pass.len() >= 2)
        .collect();
    Ok((passes, cut_center))
}

/// Clip a closed polyline `pts` against `zone`, returning `(points, closed)`
/// pieces in travel order.
fn clip_loop(pts: &[Point2], zone: &Region) -> Vec<(Vec<Point2>, bool)> {
    if zone.is_empty() || pts.len() < 3 {
        return Vec::new();
    }
    let n = pts.len();
    let mut runs: Vec<Vec<Point2>> = Vec::new();
    let mut cur: Vec<Point2> = Vec::new();
    let mut dropped_any = false;

    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        let d = Point2::new(b.x - a.x, b.y - a.y);
        let cuts = edge_cuts(a, d, zone);
        for w in cuts.windows(2) {
            let p0 = point_on_edge(a, b, d, w[0]);
            let p1 = point_on_edge(a, b, d, w[1]);
            if dist(p0, p1) <= EPS {
                continue;
            }
            let mid = Point2::new((p0.x + p1.x) * 0.5, (p0.y + p1.y) * 0.5);
            if zone.contains(mid) || on_boundary(zone, mid) {
                if cur.last().is_some_and(|&prev| dist(prev, p0) <= EPS) {
                    if cur.last().is_some_and(|&prev| dist(prev, p1) > EPS) {
                        cur.push(p1);
                    }
                } else {
                    if cur.len() >= 2 {
                        runs.push(std::mem::take(&mut cur));
                    }
                    cur = vec![p0, p1];
                }
            } else {
                dropped_any = true;
                if cur.len() >= 2 {
                    runs.push(std::mem::take(&mut cur));
                } else {
                    cur.clear();
                }
            }
        }
    }
    if cur.len() >= 2 {
        runs.push(cur);
    }
    if !dropped_any && !runs.is_empty() {
        return vec![(pts.to_vec(), true)];
    }
    if runs.len() >= 2
        && let Some(last_end) = runs.last().and_then(|r| r.last().copied())
        && dist(runs[0][0], last_end) <= EPS
        && let Some(mut tail) = runs.pop()
    {
        tail.pop();
        tail.extend_from_slice(&runs[0]);
        runs[0] = tail;
    }
    runs.into_iter()
        .filter_map(|mut r| {
            if r.len() >= 4
                && let Some(&end) = r.last()
                && dist(r[0], end) <= EPS
            {
                r.pop();
                return (polyline_len(&r) > MIN_PIECE_LEN).then_some((r, true));
            }
            (r.len() >= 2 && polyline_len(&r) > MIN_PIECE_LEN).then_some((r, false))
        })
        .collect()
}

fn point_on_edge(a: Point2, b: Point2, d: Point2, t: f64) -> Point2 {
    if t == 0.0 {
        a
    } else if t == 1.0 {
        b
    } else {
        Point2::new(a.x + d.x * t, a.y + d.y * t)
    }
}

fn edge_cuts(a: Point2, d: Point2, zone: &Region) -> Vec<f64> {
    let mut cuts = vec![0.0, 1.0];
    let dd = d.x * d.x + d.y * d.y;
    if !dd.is_finite() || dd <= 0.0 {
        return cuts;
    }
    for l in zone.loops() {
        let zpts = l.points();
        let zn = zpts.len();
        for j in 0..zn {
            let c = zpts[j];
            let (vx, vy) = (c.x - a.x, c.y - a.y);
            let h = vx * d.y - vy * d.x;
            let tv = (vx * d.x + vy * d.y) / dd;
            if h * h <= BOUNDARY_TOL * BOUNDARY_TOL * dd && tv > EPS && tv < 1.0 - EPS {
                cuts.push(tv);
            }
            let e = zpts[(j + 1) % zn];
            let g = Point2::new(e.x - c.x, e.y - c.y);
            let den = d.x * g.y - d.y * g.x;
            if den == 0.0 {
                continue;
            }
            let ca = Point2::new(c.x - a.x, c.y - a.y);
            let t = (ca.x * g.y - ca.y * g.x) / den;
            let u = (ca.x * d.y - ca.y * d.x) / den;
            if t > EPS && t < 1.0 - EPS && (-EPS..=1.0 + EPS).contains(&u) {
                cuts.push(t);
            }
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|x, y| (*x - *y).abs() <= EPS);
    cuts
}

fn polyline_len(pts: &[Point2]) -> f64 {
    pts.windows(2).map(|w| dist(w[0], w[1])).sum()
}
