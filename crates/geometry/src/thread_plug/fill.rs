//! End-face fill of the thread plug (#6374 S5): the loops of one flat end
//! face, with each replaced thread loop swapped for its bore circle, are
//! laid into the face plane, checked for clearance and nesting, and filled
//! again with no new vertex (so no T-junction can appear). Provenance: our
//! own design notes (plan 6.6 steps 2 and 4); even-odd point-in-polygon.

use super::earcut::{self, P2};
use super::loops::{unit, Thr};
use super::{PlugCause, PlugError, PLUG_CIRCLE_CLEARANCE_MM};
use crate::geometry::Point3;

/// One boundary loop of an end face: vertex ids along the facet winding,
/// and the thread (index in the set) when it is a bore circle.
pub(crate) struct FaceLoop {
    pub ids: Vec<usize>,
    pub circle: Option<usize>,
}

/// Fill one end face of outward normal `n`; returns triangles of vertex ids
/// wound along `n`. `id` names the thread in a refusal of the whole face.
pub(crate) fn fill(pos: &[Point3], n: Point3, mut loops: Vec<FaceLoop>, set: &[Thr<'_>], id: u32, max_vertices: usize) -> Result<Vec<[usize; 3]>, PlugError> {
    let refuse = |c: PlugCause| PlugError::of(id, c);
    let total: usize = loops.iter().map(|l| l.ids.len()).sum();
    if total > max_vertices {
        return Err(refuse(PlugCause::FaceTooLarge));
    }
    let seed = if n.x.abs() < 0.9 { Point3::new(1.0, 0.0, 0.0) } else { Point3::new(0.0, 1.0, 0.0) };
    // A zero normal gives a zero frame, so every loop area is zero and the
    // area check below refuses it.
    let e1 = unit(n.cross(seed)).unwrap_or(Point3::ZERO);
    let e2 = n.cross(e1);
    let to2 = |v: usize| -> P2 { [pos[v].dot(e1), pos[v].dot(e2)] };
    // A bore circle is a hole of the face: clockwise about `n`.
    for l in loops.iter_mut() {
        let pts: Vec<P2> = l.ids.iter().map(|&v| to2(v)).collect();
        if l.circle.is_some() && earcut::area(&pts) > 0.0 {
            l.ids.reverse();
        }
    }
    let poly: Vec<Vec<P2>> = loops.iter().map(|l| l.ids.iter().map(|&v| to2(v)).collect()).collect();
    let areas: Vec<f64> = poly.iter().map(|p| earcut::area(p)).collect();
    if areas.iter().any(|a| !a.is_finite() || *a == 0.0) {
        return Err(refuse(PlugCause::FillFailed));
    }
    // Each circle keeps its clearance and nests nothing; no circle sits in
    // another hole.
    for (ci, l) in loops.iter().enumerate() {
        let Some(t) = l.circle else { continue };
        let tid = set.get(t).map_or(id, |s| s.t.id);
        for (oi, other) in poly.iter().enumerate() {
            if oi == ci {
                continue;
            }
            let near = earcut::loop_distance(&poly[ci], other) < PLUG_CIRCLE_CLEARANCE_MM;
            let nests = earcut::inside(&poly[ci], other[0]);
            let held = areas[oi] < 0.0 && earcut::inside(other, poly[ci][0]);
            if near || nests || held {
                return Err(PlugError::of(tid, PlugCause::CircleNearLoop));
            }
        }
    }
    // Each hole goes to the smallest outer loop that holds it.
    let outers: Vec<usize> = (0..loops.len()).filter(|&i| areas[i] > 0.0).collect();
    let mut holes_of: Vec<Vec<usize>> = vec![Vec::new(); loops.len()];
    for h in (0..loops.len()).filter(|&i| areas[i] < 0.0) {
        let host = outers
            .iter()
            .copied()
            .filter(|&o| earcut::inside(&poly[o], poly[h][0]))
            .min_by(|&a, &b| areas[a].total_cmp(&areas[b]))
            .ok_or(refuse(PlugCause::FillFailed))?;
        holes_of[host].push(h);
    }
    let mut out = Vec::new();
    for &o in &outers {
        let mut pts: Vec<P2> = poly[o].clone();
        let mut gid: Vec<usize> = loops[o].ids.clone();
        let mut holes: Vec<Vec<usize>> = Vec::new();
        for &h in &holes_of[o] {
            let start = pts.len();
            pts.extend_from_slice(&poly[h]);
            gid.extend_from_slice(&loops[h].ids);
            holes.push((start..pts.len()).collect());
        }
        let outer: Vec<usize> = (0..poly[o].len()).collect();
        let tris = earcut::triangulate(&pts, outer, holes).ok_or(refuse(PlugCause::FillFailed))?;
        out.extend(tris.into_iter().map(|t| t.map(|k| gid[k])));
    }
    Ok(out)
}

#[cfg(test)]
#[path = "fill_tests.rs"]
mod tests;
