//! The user's start and exit points on the 2D Offset (#3325, the Offset
//! slice of #1448). The level plan stays the ring plan's: a pick never
//! re-orders the rings (their order is the Pass starts at law). It only
//! seats the rings that the plan has, as `level_seam` does for the 3D
//! Pocket:
//!
//! - **Start:** on each level, the first ring of the first pass starts at
//!   its point nearest the start pick, cuts its whole lap, runs back along
//!   its own cut to its old start, and the level goes on unchanged. The
//!   descent onto the level is the entry rule's, from the new start.
//! - **Exit:** on each level, the last ring of the last pass runs on along
//!   its own cut to its point nearest the exit pick.
//!
//! What a pick cannot keep is refused by name, never moved: a first or
//! last pass that closes no ring there, a start farther than the reach
//! from the first ring, an entry that begins farther than the reach from
//! the start, an operation that ends farther than the reach from the exit.
//! The Arc entry is the exception on the third law: it plunges in air, off
//! the stock, and the pick holds the point where its arc meets the ring.
//! The last two laws read the posted moves, so no entry rule or link can
//! move a pick unseen.
//!
//! Provenance: first principles - the closest point on a segment and the
//! rotation of a closed polyline's vertex list, as `level_seam`. The
//! chosen entry and exit position is the common vocabulary of published CAM
//! practice. No vendor material consulted.

use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::{Point2, Region};
use crate::machining3d::{LevelSeam, first_ring_end, last_ring_start, seam_reach, seat_level};
use crate::path_picks::PickRole;
use camcraft_sim::verify::AvoidSpec;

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
        Some(spec) => super::pocket_avoid::pocket_avoid_seated_on(region, p, &[], spec, relief, side, seam)?,
        None => super::pocket::pocket_seated_on(region, p, &[], relief, side, seam)?,
    };
    if seam.is_empty() {
        return Ok(path);
    }
    held(&path, p, seam).map_err(|e| e.with_ghost(&path))?;
    if seam.z_unread {
        path.notes.push(OFFSET_PICK_Z_UNREAD.to_owned());
    }
    Ok(path)
}

/// Seat one level's passes (cutter-centre XY walks, first to last) under
/// the picks. An empty seam leaves them as they are.
pub(super) fn seat(seam: &LevelSeam, passes: &mut [Vec<Point2>], z: f64, d: f64) -> Result<(), GenError> {
    if seam.is_empty() || passes.is_empty() {
        return Ok(());
    }
    let open = |role: PickRole, q: Point2, which: &str| {
        GenError::Invalid(format!(
            "{}: the {which} pass of the 2D Offset at Z {z:.3} closes no ring there, so the point cannot be seated on it - \
             change Pass starts at, or clear the {} point",
            named(role, q),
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
    // The only refusal of `seat_level` is the start's reach.
    if seat_level(seam, passes, false, z, d).is_err() {
        let s = seam.start.unwrap_or_default();
        let at = passes.first().and_then(|p| p.first()).copied().unwrap_or(s);
        return Err(GenError::Invalid(format!(
            "{}: the first ring of the 2D Offset at Z {z:.3} starts at ({:.3}, {:.3}), {:.3} mm from it, farther than the \
             {:.3} mm a start point may sit from it - each level descends on its first ring (the core ring under Pass \
             starts at Auto in a pocket, the island ring under Inside, the outer ring under Outside); pick on or beside \
             that ring, change Pass starts at, or clear the start point",
            named(PickRole::Start, s),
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
fn held(path: &Toolpath, p: &PocketParams, seam: &LevelSeam) -> Result<(), GenError> {
    let lim = seam_reach(p.tool_diameter);
    if let Some(s) = seam.start {
        for z in cut_levels_for(p.top_z, &p.links.approach, p.bottom_z, p.stepdown)? {
            // A level that "Do not touch" blocks whole has no entry.
            let Some(at) = entry_of(path, z) else { continue };
            // The Arc entry's plunge stands in air. The pick holds the
            // point where the flat arc meets the ring, not that plunge.
            if dist(at, s) > lim && arc_meet(path, z).is_none_or(|j| dist(j, s) > lim) {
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
                "{}: the last ring of the 2D Offset ends at ({:.3}, {:.3}), {:.3} mm from it, farther than the {lim:.3} mm \
                 an exit point may sit from it - pick on or beside the last ring or clear the exit point",
                named(PickRole::Exit, e),
                at.x,
                at.y,
                dist(at, e)
            )));
        }
    }
    Ok(())
}

/// Where the descent that first reaches the plane `z` begins in XY: the
/// start of the unbroken run of falling moves that arrives there.
fn entry_of(path: &Toolpath, z: f64) -> Option<Point2> {
    let falls = |k: usize| path.moves.get(k).is_some_and(|m| m.to.z < m.from.z - Z_EPS);
    let mut k = path.moves.iter().position(|m| m.to.z <= z + Z_EPS && m.from.z > z + Z_EPS)?;
    while k > 0 && falls(k - 1) {
        k -= 1;
    }
    path.moves.get(k).map(|m| Point2::new(m.from.x, m.from.y))
}

/// Where an Arc entry's flat arc meets the ring at level `z`.
///
/// The posted shape is one vertical plunge (in air), an optional straight
/// lead at the plane, then one flat arc onto the pass start. Later arcs
/// are the ring. `None` for a plunge, a helix or a ramp: those begin at
/// the descent [`entry_of`] reads.
fn arc_meet(path: &Toolpath, z: f64) -> Option<Point2> {
    let k = path.moves.iter().position(|m| {
        m.kind == MoveKind::Plunge
            && (m.to.z - z).abs() <= Z_EPS
            && m.from.z > z + Z_EPS
            && (m.from.x - m.to.x).abs() <= Z_EPS
            && (m.from.y - m.to.y).abs() <= Z_EPS
    })?;
    let mut n = k + 1;
    let lead = path.moves.get(n).is_some_and(|m| {
        m.arc.is_none() && (m.from.z - m.to.z).abs() <= Z_EPS && (m.to.z - z).abs() <= Z_EPS
    });
    if lead {
        n += 1;
    }
    let m = path.moves.get(n)?;
    (m.arc.is_some() && (m.from.z - m.to.z).abs() <= Z_EPS && (m.to.z - z).abs() <= Z_EPS)
        .then_some(Point2::new(m.to.x, m.to.y))
}

fn named(role: PickRole, q: Point2) -> String {
    format!("{} point ({:.3}, {:.3})", role.word(), q.x, q.y)
}

fn dist(a: Point2, b: Point2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}
