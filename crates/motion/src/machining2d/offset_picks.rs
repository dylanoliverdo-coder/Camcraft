//! The user's start and exit points on the 2D Offset and the 2D Pocket
//! (#3325, the Offset and Pocket slices of #1448). The seat and the held
//! check serve both kinds: the refusal texts name the seam's kind
//! (`seam.kind`), which the entry of each kind sets. The level plan stays
//! the plan's: a pick never re-orders the rings (their order is the Pass
//! starts at law). It only seats what the plan has, as `level_seam` does
//! for the 3D Pocket:
//!
//! - **Start:** on each level, the first ring of the first pass starts at
//!   its point nearest the start pick, cuts its whole lap, runs back along
//!   its own cut to its old start, and the level goes on unchanged. Under
//!   a zigzag plan the first pass is an open row: the seat flips it to
//!   its nearer end, the 3D Pocket's law. The descent onto the level is
//!   the entry rule's, from the new start.
//! - **Exit:** on each level, the last ring of the last pass runs on along
//!   its own cut to its point nearest the exit pick. A zigzag plan closes
//!   with the rings of the area's boundary, so its last pass is a ring too.
//!
//! What a pick cannot keep is refused by name, never moved: a first or
//! last pass that closes no ring there (a ring plan only - an open row
//! seats at its ends), a start farther than the reach from the first
//! ring, an entry that begins farther than the reach from the start, an
//! operation that ends farther than the reach from the exit.
//! One entry is the exception on the third law: the air entry of a
//! start-side pass (`air_entry`) goes down in air, off the stock box, and
//! the pick holds the point where its arc meets the ring. That exception
//! reads the entry's own record (`air_entry::AirMeet`), which is written
//! where the entry is posted. It is never inferred from the asked entry
//! or from the shape of the moves: an Arc entry that finds no room dives
//! into the stock, and that dive can look the same.
//! The last two laws read the posted moves, so no entry rule or link can
//! move a pick unseen.
//!
//! Provenance: first principles - the closest point on a segment and the
//! rotation of a closed polyline's vertex list, as `level_seam`. The
//! chosen entry and exit position is the common vocabulary of published CAM
//! practice. No vendor material consulted.

use crate::cl::Toolpath;
use crate::geo2d::{Point2, Region};
use crate::machining3d::{LevelSeam, first_ring_end, last_ring_start, seam_reach, seat_level};
use crate::path_picks::PickRole;
use camcraft_sim::verify::AvoidSpec;

use super::air_entry::AirMeet;
use super::corner_relief::CornerRelief;
use super::equal_steps::cut_levels_for;
use super::face::GenError;
use super::pass_start::StartSide;
use super::pocket::PocketParams;

/// The note of a pick whose Z the Offset does not read.
pub const OFFSET_PICK_Z_UNREAD: &str =
    "start / exit point: the 2D Offset reads the X and Y of a pick - each level descends at the start point and leaves at the exit point, so the pick's Z is not read";

/// Room for lattice rounding when a move's Z is compared with a level.
const Z_EPS: f64 = 1e-6;

/// The 2D Offset with the user's picks: the plain rings, or the rings
/// round "Do not touch" parts when `avoid` is given. No pick is the
/// automatic path, byte for byte.
///
/// # Errors
/// The ring planner's own refusals, and a pick that the path cannot hold,
/// by name.
pub fn offset_picked_on(
    region: &Region,
    p: &PocketParams,
    avoid: Option<&AvoidSpec>,
    relief: &CornerRelief,
    side: &StartSide,
    seam: &LevelSeam,
) -> Result<Toolpath, GenError> {
    let mut path = match avoid {
        Some(spec) => super::pocket_seat::pocket_avoid_seated_on(region, p, &[], spec, relief, side, seam)?,
        None => super::pocket::pocket_seated_on(region, p, &[], relief, side, seam)?,
    };
    if seam.is_empty() {
        return Ok(path);
    }
    if seam.z_unread {
        path.notes.push(OFFSET_PICK_Z_UNREAD.to_owned());
    }
    Ok(path)
}

/// Seat one level's passes (cutter-centre XY walks, first to last) under
/// the picks. An empty seam leaves them as they are. `zigzag` marks the
/// plans whose first pass is an open row (the Zigzag and Auto
/// strategies): a row seats at its nearer end instead of the ring plan's
/// refusal, the 3D Pocket's law (`seat_plan` in `level_seam`). The
/// refusals name the seam's kind (#3325: "2D Offset" or "2D Pocket").
pub(super) fn seat(seam: &LevelSeam, passes: &mut [Vec<Point2>], z: f64, d: f64, zigzag: bool) -> Result<(), GenError> {
    if seam.is_empty() || passes.is_empty() {
        return Ok(());
    }
    if !zigzag {
        let open = |role: PickRole, q: Point2, which: &str| {
            GenError::Invalid(format!(
                "{}: the {which} pass of the {} at Z {z:.3} closes no ring there, so the point cannot be seated on it - \
                 change Pass starts at, or clear the {} point",
                named(role, q),
                kind(seam),
                role.word()
            ))
        };
        if let Some(s) = seam.start
            && passes.first().and_then(|p| first_ring_end(p)).is_none()
        {
            return Err(open(PickRole::Start, s, "first"));
        }
        if let Some(e) = seam.exit
            && passes.last().and_then(|p| last_ring_start(p)).is_none()
        {
            return Err(open(PickRole::Exit, e, "last"));
        }
    }
    // The only refusal of `seat_level` is the start's reach. Under a
    // zigzag plan the open rows seat at their nearer ends first.
    if seat_level(seam, passes, zigzag, z, d).is_err() {
        let s = seam.start.unwrap_or_default();
        let at = passes.first().and_then(|p| p.first()).copied().unwrap_or(s);
        let (what, law) = if zigzag {
            (
                "row",
                "each level descends at the end of its first zigzag rows nearest the pick; pick on or beside that end \
                 or clear the start point (Pass starts at does not move the rows)",
            )
        } else {
            (
                "ring",
                "each level descends on its first ring (the core ring under Pass starts at Auto in a pocket, the \
                 island ring under Inside, the outer ring under Outside); pick on or beside that ring, change Pass \
                 starts at, or clear the start point",
            )
        };
        return Err(GenError::Invalid(format!(
            "{}: the first {what} of the {} at Z {z:.3} starts at ({:.3}, {:.3}), {:.3} mm from it, farther than the \
             {:.3} mm a start point may sit from it - {law}",
            named(PickRole::Start, s),
            kind(seam),
            at.x,
            at.y,
            dist(at, s),
            seam_reach(d)
        )));
    }
    Ok(())
}

/// The posted path keeps each pick: every level's entry begins within the
/// reach of the start, and the last cut ends within the reach of the exit.
/// `meets` is the record of the air entries that the ladder posted: an
/// entry on that record goes down off the stock, and the pick holds the
/// point where its arc meets the ring. Every other entry, a dive that
/// stands in for an Arc too, is measured where it begins. The 2D Offset
/// and the 2D Pocket both read it; the refusals name the seam's kind.
pub(super) fn held(path: &Toolpath, p: &PocketParams, seam: &LevelSeam, meets: &[AirMeet]) -> Result<(), GenError> {
    let lim = seam_reach(p.tool_diameter);
    if let Some(s) = seam.start {
        for z in cut_levels_for(p.top_z, &p.links.approach, p.bottom_z, p.stepdown)? {
            // A level that "Do not touch" blocks whole has no entry.
            let Some((at, lands)) = entry_of(path, z) else { continue };
            let in_air = |a: &AirMeet| (a.z - z).abs() <= Z_EPS && dist(a.plunge, lands) <= Z_EPS && dist(a.meet, s) <= lim;
            if dist(at, s) > lim && !meets.iter().any(in_air) {
                return Err(GenError::Invalid(format!(
                    "{}: the entry rule at Z {z:.3} begins its motion at ({:.3}, {:.3}), {:.3} mm from it, farther than \
                     the {lim:.3} mm a start point may sit from the entry - pick where the entry fits, change the entry, \
                     or clear the start point",
                    named(PickRole::Start, s),
                    at.x,
                    at.y,
                    dist(at, s)
                )));
            }
        }
    }
    if let Some(e) = seam.exit
        && let Some(end) = path.moves.iter().rev().find(|m| m.feed.is_some() && (m.from.z - m.to.z).abs() <= Z_EPS)
    {
        let at = Point2::new(end.to.x, end.to.y);
        if dist(at, e) > lim {
            return Err(GenError::Invalid(format!(
                "{}: the last pass of the {} ends at ({:.3}, {:.3}), {:.3} mm from it, farther than the {lim:.3} mm \
                 an exit point may sit from it - pick on or beside the last pass or clear the exit point",
                named(PickRole::Exit, e),
                kind(seam),
                at.x,
                at.y,
                dist(at, e)
            )));
        }
    }
    Ok(())
}

/// The descent that first reaches the plane `z`, in XY: where the unbroken
/// run of falling moves that arrives there begins, and where it lands.
fn entry_of(path: &Toolpath, z: f64) -> Option<(Point2, Point2)> {
    let falls = |k: usize| path.moves.get(k).is_some_and(|m| m.to.z < m.from.z - Z_EPS);
    let last = path.moves.iter().position(|m| m.to.z <= z + Z_EPS && m.from.z > z + Z_EPS)?;
    let mut k = last;
    while k > 0 && falls(k - 1) {
        k -= 1;
    }
    let (first, last) = (path.moves.get(k)?, path.moves.get(last)?);
    Some((Point2::new(first.from.x, first.from.y), Point2::new(last.to.x, last.to.y)))
}

/// The seam's kind in a refusal: a seam without a name is "operation".
fn kind(seam: &LevelSeam) -> &'static str {
    if seam.kind.is_empty() { "operation" } else { seam.kind }
}

fn named(role: PickRole, q: Point2) -> String {
    format!("{} point ({:.3}, {:.3})", role.word(), q.x, q.y)
}

fn dist(a: Point2, b: Point2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

#[cfg(test)]
#[path = "offset_picks_tests.rs"]
mod tests;
