//! A read-only view of a B-rep record (#6594): what the thread detector
//! (#6374) and the face table of the STEP import read of one face or one
//! edge, as plain values. The record is only read: nothing here changes it,
//! meshes it or reads a file. `thread_detect` re-exports the face half.
//!
//! Provenance: our own adapter over the reader's record type
//! (`solidcore_record::brep`, Apache-2.0). The circle angles are the
//! definition of a circle in a frame (`origin + r (cos t x + sin t y)`) and
//! the line checks are point-to-line distance, as any geometry text gives
//! them. No HSMWorks material consulted.

use solidcore_record::brep::{Brep, Curve, Edge, Loop, Shell, Surface};

use crate::P3;
use crate::thread_detect::vec3::{cross, dot, norm, scale, sub, unit};

/// What the detector needs to know of one B-rep face.
#[derive(Debug, Clone, PartialEq)]
pub enum FaceKind {
    /// A plane: a point on it and its normal (any length, not zero).
    Plane { origin: P3, normal: P3 },
    /// A cylinder: a point on its axis, the axis direction, the radius.
    Cylinder { origin: P3, axis: P3, radius: f64 },
    /// A cone: `radius(v) = radius_at_origin + v tan(half_angle)`, with `v`
    /// measured from `origin` along `axis`.
    Cone { origin: P3, axis: P3, radius_at_origin: f64, half_angle: f64 },
    /// A B-spline face (plain or rational): a flank candidate.
    Spline,
    /// Any other surface.
    Other,
}

/// The detector view of one record face (`Plane` and `PlaneThrough` are both
/// planes). A face whose frame is degenerate reads as `Other`.
pub fn face_kind(surface: &Surface) -> FaceKind {
    let kind = match surface {
        Surface::Plane { origin, u_axis, v_axis } => FaceKind::Plane { origin: *origin, normal: cross(*u_axis, *v_axis) },
        Surface::PlaneThrough { origin, u_point, v_point } => FaceKind::Plane {
            origin: *origin,
            normal: cross(sub(*u_point, *origin), sub(*v_point, *origin)),
        },
        Surface::Cylinder { frame, radius } => FaceKind::Cylinder {
            origin: frame.origin,
            axis: cross(frame.x_axis, frame.y_axis),
            radius: *radius,
        },
        Surface::Cone { frame, radius_at_origin, half_angle } => FaceKind::Cone {
            origin: frame.origin,
            axis: cross(frame.x_axis, frame.y_axis),
            radius_at_origin: *radius_at_origin,
            half_angle: *half_angle,
        },
        Surface::Spline { .. } | Surface::RationalSpline { .. } => FaceKind::Spline,
        _ => FaceKind::Other,
    };
    let direction = match &kind {
        FaceKind::Plane { normal, .. } => Some(*normal),
        FaceKind::Cylinder { axis, .. } | FaceKind::Cone { axis, .. } => Some(*axis),
        _ => None,
    };
    match direction {
        Some(d) if norm(d).is_nan() || norm(d) <= 1e-12 => FaceKind::Other,
        _ => kind,
    }
}

/// The detector view of each face of a record, in record order.
pub fn faces_of(record: &Brep) -> Vec<FaceKind> {
    record.faces.iter().map(|f| face_kind(&f.surface)).collect()
}

/// What a face table needs to know of one B-rep edge: its curve, bounded by
/// its two vertices.
#[derive(Debug, Clone, PartialEq)]
pub enum EdgeKind {
    /// The straight segment from `start` to `end` (the edge's vertices).
    Line { start: P3, end: P3 },
    /// An arc of a circle: `center + radius (cos t x_axis + sin t y)` for t
    /// from `start` to `start + sweep` (radians, `0 < sweep <= 2 pi`), where
    /// `y = axis x x_axis`. A closed edge has `sweep = 2 pi`.
    Circle { center: P3, axis: P3, x_axis: P3, radius: f64, start: f64, sweep: f64 },
    /// Any other curve (an ellipse, a spline, an intersection curve).
    Other,
    /// A line or circle that cannot be read with confidence: a degenerate
    /// frame, a vertex off the curve, or an interval that disagrees with the
    /// vertices. Never used as exact.
    Unread,
}

/// Slack on top of the stated tolerances, for the digits of the file (mm).
const READ_SLACK_MM: f64 = 1e-6;

/// The table view of one record edge. The vertices of the edge give the
/// ends and the arc angles; the edge's `interval` is cross-checked against
/// them only when the edge has no NURBS form (with one the interval is in
/// the NURBS parameter). A vertex farther from the curve than the edge's and
/// the vertices' tolerances gives [`EdgeKind::Unread`].
pub fn edge_kind(record: &Brep, edge: &Edge) -> EdgeKind {
    let vertex = |i: u32| usize::try_from(i).ok().and_then(|i| record.vertices.get(i));
    let (Some(v0), Some(v1)) = (vertex(edge.vertices[0]), vertex(edge.vertices[1])) else {
        return EdgeKind::Unread;
    };
    let tol = edge.tolerance.max(v0.tolerance).max(v1.tolerance);
    if !tol.is_finite() || !v0.point.iter().chain(v1.point.iter()).all(|c| c.is_finite()) {
        return EdgeKind::Unread;
    }
    let tol = tol + READ_SLACK_MM;
    let closed = edge.vertices[0] == edge.vertices[1];
    let [t0, t1] = edge.interval;
    let own_parameter = edge.nurbs.is_none();
    match &edge.curve {
        Curve::Line { start, end } => line(*start, *end, [v0.point, v1.point], closed, own_parameter.then_some([t0, t1]), tol),
        Curve::Circle { frame, radius } => circle(
            [frame.origin, frame.x_axis, frame.y_axis],
            *radius,
            [v0.point, v1.point],
            closed,
            own_parameter.then_some([t0, t1]),
            tol,
        ),
        _ => EdgeKind::Other,
    }
}

/// The table view of each edge of a record, in record order.
pub fn edges_of(record: &Brep) -> Vec<EdgeKind> {
    record.edges.iter().map(|e| edge_kind(record, e)).collect()
}

/// The distance of `p` from the infinite line through `a` with unit `d`.
fn off_line(p: P3, a: P3, d: P3) -> f64 {
    let v = sub(p, a);
    norm(sub(v, scale(d, dot(v, d))))
}

fn line(start: P3, end: P3, ends: [P3; 2], closed: bool, interval: Option<[f64; 2]>, tol: f64) -> EdgeKind {
    let d = sub(end, start);
    let len = norm(d);
    if closed || !len.is_finite() || len <= 1e-12 {
        return EdgeKind::Unread;
    }
    let d = scale(d, 1.0 / len);
    if ends.iter().any(|p| off_line(*p, start, d) > tol) {
        return EdgeKind::Unread;
    }
    if let Some([t0, t1]) = interval {
        // `start + t (end - start)`: the interval ends sit at the vertices.
        let at = |t: f64| [start[0] + t * (end[0] - start[0]), start[1] + t * (end[1] - start[1]), start[2] + t * (end[2] - start[2])];
        if norm(sub(at(t0), ends[0])) > tol || norm(sub(at(t1), ends[1])) > tol {
            return EdgeKind::Unread;
        }
    }
    EdgeKind::Line { start: ends[0], end: ends[1] }
}

/// The angle of `p` about the circle `(c, x, y)` and whether `p` lies on it
/// within `tol` (radially and out of its plane).
fn on_circle(p: P3, c: P3, x: P3, y: P3, z: P3, radius: f64, tol: f64) -> Option<f64> {
    let q = sub(p, c);
    let (qx, qy) = (dot(q, x), dot(q, y));
    let off_plane = dot(q, z).abs();
    let off_circle = (qx.hypot(qy) - radius).abs();
    (off_plane <= tol && off_circle <= tol).then(|| qy.atan2(qx))
}

/// The smallest turn between two angles (radians, 0 to pi).
fn turn_between(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(std::f64::consts::TAU);
    d.min(std::f64::consts::TAU - d)
}

fn circle(frame: [P3; 3], radius: f64, ends: [P3; 2], closed: bool, interval: Option<[f64; 2]>, tol: f64) -> EdgeKind {
    let [c, fx, fy] = frame;
    let (x, z) = (unit(fx), unit(cross(fx, fy)));
    if !(radius.is_finite() && radius > tol) || norm(fx) <= 1e-12 || norm(z) <= 1e-12 || [x, z].iter().flatten().any(|v| !v.is_finite()) {
        return EdgeKind::Unread;
    }
    let y = cross(z, x);
    let (Some(a0), Some(a1)) = (
        on_circle(ends[0], c, x, y, z, radius, tol),
        on_circle(ends[1], c, x, y, z, radius, tol),
    ) else {
        return EdgeKind::Unread;
    };
    let turn_tol = tol / radius + 1e-9;
    let sweep = match interval {
        Some([t0, t1]) => {
            let s = t1 - t0;
            let tau = std::f64::consts::TAU;
            if !(s > 0.0 && s <= tau + 1e-9) || turn_between(a0, t0) > turn_tol || turn_between(a1, t1) > turn_tol {
                return EdgeKind::Unread;
            }
            if closed { tau } else { s.min(tau) }
        }
        None if closed => std::f64::consts::TAU,
        None => (a1 - a0).rem_euclid(std::f64::consts::TAU),
    };
    if sweep.is_nan() || sweep <= 0.0 {
        return EdgeKind::Unread;
    }
    EdgeKind::Circle { center: c, axis: z, x_axis: x, radius, start: a0, sweep }
}

/// One record edge as a face table keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeView {
    pub kind: EdgeKind,
    /// The faces that use the edge, sorted, without repeats.
    pub faces: Vec<u32>,
    /// One face uses the edge twice (a seam): never a crease.
    pub seam: bool,
    /// The edge's stated tolerance (mm).
    pub tolerance: f64,
    /// The points of the edge's two vertices.
    pub ends: [P3; 2],
}

/// A record read for a face table: for each face its kind, whether the shell
/// that lists it uses its natural normal (`forward`) and the edges of its
/// loops, and each edge as [`EdgeView`]. Indexes are record-local.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordView {
    pub faces: Vec<FaceKind>,
    pub forward: Vec<bool>,
    pub face_edges: Vec<Vec<u32>>,
    pub edges: Vec<EdgeView>,
}

/// Read `record` for a face table. An index that is out of range is an
/// error, never read past the end. A face that no shell lists reads
/// `forward = true`; the first shell that lists a face sets it.
pub fn record_view(record: &Brep) -> Result<RecordView, String> {
    let (nf, ne, nv) = (record.faces.len(), record.edges.len(), record.vertices.len());
    let mut forward: Vec<Option<bool>> = vec![None; nf];
    for shell in &record.shells {
        if let Shell::Faces { faces, .. } = shell {
            for of in faces {
                let slot = usize::try_from(of.face).ok().and_then(|i| forward.get_mut(i));
                let slot = slot.ok_or_else(|| format!("a shell lists face {}, the record has {nf}", of.face))?;
                slot.get_or_insert(of.forward);
            }
        }
    }
    let mut face_edges = Vec::with_capacity(nf);
    for face in &record.faces {
        let mut list: Vec<u32> = Vec::new();
        for lp in &face.loops {
            if let Loop::Edges { edges } = lp {
                for oe in edges {
                    if !usize::try_from(oe.edge).is_ok_and(|i| i < ne) {
                        return Err(format!("a face loop names edge {}, the record has {ne}", oe.edge));
                    }
                    list.push(oe.edge);
                }
            }
        }
        list.sort_unstable();
        list.dedup();
        face_edges.push(list);
    }
    let mut edges = Vec::with_capacity(ne);
    for edge in &record.edges {
        let ends = edge.vertices.map(|v| usize::try_from(v).ok().and_then(|i| record.vertices.get(i)).map(|p| p.point));
        let [Some(a), Some(b)] = ends else {
            return Err(format!("an edge names a vertex past the record's {nv}"));
        };
        let mut faces: Vec<u32> = Vec::with_capacity(edge.uses.len());
        for u in &edge.uses {
            if !usize::try_from(u.face).is_ok_and(|i| i < nf) {
                return Err(format!("an edge is used by face {}, the record has {nf}", u.face));
            }
            faces.push(u.face);
        }
        faces.sort_unstable();
        let before = faces.len();
        faces.dedup();
        edges.push(EdgeView {
            kind: edge_kind(record, edge),
            seam: faces.len() < before,
            faces,
            tolerance: edge.tolerance,
            ends: [a, b],
        });
    }
    Ok(RecordView {
        faces: faces_of(record),
        forward: forward.into_iter().map(|f| f.unwrap_or(true)).collect(),
        face_edges,
        edges,
    })
}
