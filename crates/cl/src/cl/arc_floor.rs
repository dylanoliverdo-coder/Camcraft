//! The one floor under an arc (issues #3463, #3491; the lattice law of
//! #3442 and #3474, `docs/decisions/4675-arc-floor.md`).
//!
//! Provenance: original. The `.cnc` stream and the `.cl` dump both write
//! each position as whole micrometres, and both readers take an arc
//! record whose end equals its start as a full turn (RS-274 / ISO 6983
//! read such a block the same way). A short arc that rounds to that form,
//! or to two ends on one ray from the rounded centre (#3474), would be
//! read back as a full circle. Two rules, one module:
//! - [`short_arc_on_lattice`]: the writers' law, moved here from the post
//!   (`post::cnc_arc_lattice`) so the stream writer and the `.cl` writer
//!   share it. The true sweep is half a turn or less, and the rounded
//!   in-plane ends coincide, or (#3474) differ on one ray from the
//!   rounded centre with some true sweep.
//! - [`arc_under_floor`]: that law plus the chord floor
//!   [`ARC_FLOOR_CHORD`]: a short arc (half a turn or less) whose true
//!   chord is under one micrometre. The path builder and the `.cl` writer
//!   take it; such an arc becomes the straight move to its end.
//!
//! An arc whose true in-plane ends are equal is a full turn stated as one
//! record: neither rule touches it. A generator writes a full turn as two
//! halves (`docs/decisions/4675-arc-floor.md`), so float noise
//! cannot make it a short arc.

use crate::geo2d::Point2;
use crate::geometry::Point3;

use super::moves::Move;
use super::plane::ArcPlane;

/// The shortest chord (mm) an arc may have: one micrometre, the lattice
/// step of the `.cnc` stream and the `.cl` dump. A shorter arc that turns
/// half a circle or less is the straight move to its end.
pub const ARC_FLOOR_CHORD: f64 = 0.001;

/// The lattice word of a length: micrometres, nearest.
fn um(v: f64) -> i64 {
    (v * 1000.0).round() as i64
}

/// True when the rounded points `s` and `e` differ only along one ray from
/// the rounded centre `c` (the same angle about it), or one of them is on
/// it. Exact on the lattice: the zero of the cross product and the sign of
/// the dot product, in integers. An overflow reads as "not on one ray".
fn on_one_ray(s: (i64, i64), e: (i64, i64), c: (i64, i64)) -> bool {
    let d = |a: i64, b: i64| i128::from(a) - i128::from(b);
    let (su, sv, eu, ev) = (d(s.0, c.0), d(s.1, c.1), d(e.0, c.0), d(e.1, c.1));
    if (su == 0 && sv == 0) || (eu == 0 && ev == 0) {
        return true;
    }
    let (Some(a), Some(b), Some(p), Some(q)) =
        (su.checked_mul(ev), sv.checked_mul(eu), su.checked_mul(eu), sv.checked_mul(ev))
    else {
        return false;
    };
    a == b && p.checked_add(q).is_some_and(|dot| dot > 0)
}

/// An arc in its right-handed in-plane frame (u, v), u x v = +normal:
/// start, end and centre, and the true sweep in `[0, 2 pi)` in the sense
/// of travel. `None` for a non-finite value, or for a full turn stated as
/// one record (equal true in-plane ends).
struct InPlane {
    s: (f64, f64),
    e: (f64, f64),
    c: (f64, f64),
    sweep: f64,
}

fn in_plane(from: [f64; 3], to: [f64; 3], center: (f64, f64), ccw: bool, plane: ArcPlane) -> Option<InPlane> {
    // The centre pair is in word order: I J, I K, J K.
    let (u, v, cu, cv) = match plane {
        ArcPlane::Xy => (0, 1, center.0, center.1),
        ArcPlane::Xz => (2, 0, center.1, center.0),
        ArcPlane::Yz => (1, 2, center.0, center.1),
    };
    let vals = [from[u], from[v], to[u], to[v], cu, cv];
    if vals.iter().any(|x| !x.is_finite()) || (from[u] == to[u] && from[v] == to[v]) {
        return None;
    }
    let a0 = (from[v] - cv).atan2(from[u] - cu);
    let a1 = (to[v] - cv).atan2(to[u] - cu);
    let mut sweep = if ccw { a1 - a0 } else { a0 - a1 };
    if sweep < 0.0 {
        sweep += std::f64::consts::TAU;
    }
    Some(InPlane { s: (from[u], from[v]), e: (to[u], to[v]), c: (cu, cv), sweep })
}

fn lattice_short(a: &InPlane) -> bool {
    let (rs, re) = ((um(a.s.0), um(a.s.1)), (um(a.e.0), um(a.e.1)));
    let coincide = rs == re;
    if !coincide && !on_one_ray(rs, re, (um(a.c.0), um(a.c.1))) {
        return false;
    }
    // #3474: ends that differ on one ray with no true sweep at all are no
    // short arc that this rule can read: the record stays as it is.
    a.sweep <= std::f64::consts::PI && (coincide || a.sweep > 0.0)
}

/// The writers' lattice law (#3442, #3474): true when the arc from `from`
/// to `to` about `center` (word order of `plane`) must be written as a
/// straight move, because its true sweep is half a turn or less and its
/// in-plane ends round to the same micrometre, or to two points on one
/// ray from the rounded centre. A non-finite value or a full turn stated
/// as one record is never changed.
pub fn short_arc_on_lattice(from: [f64; 3], to: [f64; 3], center: (f64, f64), ccw: bool, plane: ArcPlane) -> bool {
    in_plane(from, to, center, ccw, plane).is_some_and(|a| lattice_short(&a))
}

/// The arc floor (#3463): [`short_arc_on_lattice`], or a true sweep of
/// half a turn or less over a true in-plane chord under [`ARC_FLOOR_CHORD`].
/// Such an arc is the straight move to its end: no output format can show
/// it, and the `.cl` and `.cnc` readers would read its rounded record as a
/// full turn. `center` is in the word order of `plane`.
pub fn arc_under_floor(from: Point3, to: Point3, center: Point2, ccw: bool, plane: ArcPlane) -> bool {
    let p = |q: Point3| [q.x, q.y, q.z];
    let Some(a) = in_plane(p(from), p(to), (center.x, center.y), ccw, plane) else {
        return false;
    };
    // The true chord against the floor, with a margin for the float noise
    // of a chord of exactly one lattice step (1 um read as 0.999999999 um).
    let chord = (a.e.0 - a.s.0).hypot(a.e.1 - a.s.1);
    let short = a.sweep <= std::f64::consts::PI && chord < ARC_FLOOR_CHORD * (1.0 - 1e-6);
    short || lattice_short(&a)
}

/// [`arc_under_floor`] for a move: false for a move with no arc.
pub fn move_under_floor(m: &Move) -> bool {
    m.arc.is_some_and(|a| arc_under_floor(m.from, m.to, a.center, a.ccw, a.plane))
}
