//! The frames of `camcraft-sim check` (#2586): a section's moves are in
//! its work offset; the stock and the fixtures are in the first
//! section's. A machine position is the work position plus the origin.
//! A move cut at an A index is in the part frame (#5091); turned back about
//! X by its own tool axis it is in the work frame again (#5120).
//! Provenance: the RS-274/NGC work offset rule (NISTIR 6556, G54..G59); the
//! rotation about X is the textbook one, with the `cl::pose` axis `Rx(A) z`.

use camcraft_sim::cl::Move;
use camcraft_sim::geo2d::Point2;
use camcraft_sim::geometry::Point3;

/// The shift from the frame of `to` into the frame of `base`, each an
/// (offset, origin) pair: the difference of the origins where both are
/// given, zero for the same offset with no origin given, else `None`.
/// A program `G10 L2` can give one offset two origins (#4722): then the
/// offset number alone does not give the frame.
#[must_use]
pub fn shift(base: (u8, Option<[f64; 3]>), to: (u8, Option<[f64; 3]>)) -> Option<[f64; 3]> {
    match (base.1, to.1) {
        (Some(b), Some(t)) => Some([t[0] - b[0], t[1] - b[1], t[2] - b[2]]),
        (None, None) if base.0 == to.0 => Some([0.0; 3]),
        _ => None,
    }
}

/// `mv` moved by `d`.
#[must_use]
pub fn shifted(mv: &Move, d: [f64; 3]) -> Move {
    let at = |p: Point3| Point3::new(p.x + d[0], p.y + d[1], p.z + d[2]);
    let mut out = *mv;
    out.from = at(mv.from);
    out.to = at(mv.to);
    if let Some(arc) = out.arc.as_mut() {
        // The centre is the plane's word-order pair (`ArcPlane::words`).
        let dd = arc.plane.words(Point3::new(d[0], d[1], d[2]));
        arc.center = Point2::new(arc.center.x + dd.x, arc.center.y + dd.y);
    }
    out
}

/// The first and last NC line of the moves that are not skipped.
#[must_use]
pub fn span(lines: &[usize], skip: &[bool]) -> Option<(usize, usize)> {
    let mut it = lines.iter().zip(skip).filter(|(_, k)| !**k).map(|(l, _)| *l);
    let first = it.next()?;
    Some((first, it.next_back().unwrap_or(first)))
}

/// A part-frame move of an indexed A section (#5091) in its work frame: turned back about X
/// by its tool axis `(0, -sin A, cos A)`, with no axis. The coordinates are rounded to 1e-9 mm
/// so that the turn and its inverse do not move a program word off a stroke end. A move with
/// no axis is returned as it is.
#[must_use]
pub fn unturned(mv: &Move) -> Move {
    let Some(a) = mv.axis else { return *mv };
    let (s, c) = (-a[1], a[2]);
    let snap = |v: f64| (v * 1e9).round() / 1e9;
    let back = |p: Point3| Point3::new(p.x, snap(p.y * c + p.z * s), snap(p.z * c - p.y * s));
    let mut out = *mv;
    out.from = back(mv.from);
    out.to = back(mv.to);
    out.axis = None;
    out
}
