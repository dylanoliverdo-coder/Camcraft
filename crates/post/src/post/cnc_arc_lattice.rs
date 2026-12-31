//! The stream writer's arc law on the micrometre lattice (issue #3442).
//!
//! Provenance: original. The `.cnc` stream writes every position as
//! whole micrometres (`cnc::serialize`), and its reader takes an arc
//! record whose end equals its start as a full turn (the
//! `full_circle_raw` form; RS-274 / ISO 6983 read such a block the same
//! way). A short arc whose chord is under the lattice step would round to
//! that form and be read as a full circle. Only the writer still knows
//! the true sweep, so the writer decides:
//! - the rounded in-plane ends differ, and they are not on one ray from
//!   the rounded centre: the arc record, as before;
//! - they differ on one ray from the rounded centre (the same angle about
//!   it, or one of them on it; issue #3474,
//!   `docs/decisions/3474-same-angle-arc.md`) and the true sweep is half
//!   a turn or less: the record is written as a `Feed` to its rounded
//!   end. The reader sees no sweep in such a record and takes it as a
//!   full turn, and a post that writes the lattice numbers (mm, three
//!   decimals) cannot tell the short arc from a turn of nearly a circle;
//! - they differ on one ray and the arc turns more than half a circle:
//!   the full turn within the lattice, the arc record as before;
//! - they are equal and the arc turns more than half a circle (or its
//!   true ends are equal): the full turn within one micrometre, the arc
//!   record as before;
//! - they are equal on a short arc: the record is written as a `Feed` to
//!   its rounded end. The tool moves less than one micrometre in the
//!   plane, and the normal axis (a helix) still moves as written. The
//!   record stays (a zero-length `Feed` when nothing moves) so the
//!   stream keeps one record for each toolpath move.
//!
//! The law itself lives in the cl crate (`cl::short_arc_on_lattice`,
//! #4675), where the `.cl` writer and the path builder's arc floor share
//! it (#3491, #3463). This module reads a stream record into it.

use super::cnc::MoveRec;

/// True when the arc record `m`, which starts at `from`, must be written
/// as a straight `Feed`: its true sweep is half a turn or less, and its
/// in-plane ends round to the same micrometre, or (#3474) to two points on
/// one ray from the rounded centre. A record with no arc, no known start,
/// or a non-finite value is never changed.
pub fn short_arc_on_lattice(from: Option<[f64; 3]>, m: &MoveRec) -> bool {
    let (Some(center), Some(s)) = (m.center, from) else {
        return false;
    };
    crate::cl::short_arc_on_lattice(s, [m.x, m.y, m.z], center, m.ccw, m.plane)
}
