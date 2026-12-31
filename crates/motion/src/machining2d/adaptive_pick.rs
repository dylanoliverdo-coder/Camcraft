//! The 2D Adaptive's start point (#3327, the Adaptive slice of #1448): the
//! entry of the first pass - the helix or the dive - stands at the user's
//! point. A pick is a wish, never an override: the point must lie in the
//! area the tool centre can reach (so a "Do not touch" keep-out, already
//! cut from that area, refuses it), the entry must fit about it, and the
//! HSM plan must grow from it as a plan (no crossing, no budget breach,
//! no rest above the limit). A point that fails any of these is refused
//! by name, never moved and never replaced by the Offset rings. No pick is
//! the automatic path, byte for byte.
//!
//! Provenance: our own law from general machining practice (the entry spot
//! is the cutter-centre point that the plan grows its rings from) and the
//! plan's own entry room (`pocket_hsm::choose_entry`, the pre-drilled seat
//! of `adaptive_predrilled`); no vendor material consulted.

use crate::entry::{Entry3D, dive_room};
use crate::geo2d::{Point2, Region};

use super::adaptive::boundary_dist;
use super::face::GenError;
use super::pass_start::{PassStart, StartSide};
use super::pocket::{PocketParams, PocketStrategy};
use super::pocket_hsm::{EntryRoom, Planned, RINGS_FALLBACK, adaptive_ordered, triangle_about};

/// The room (mm) that the entry keeps about the point, past the helix
/// orbit: the same slack as the plan's own entry (`choose_entry`).
const ROOM_SLACK: f64 = 0.01;

/// How far (mm) the room's spot may sit from the point: a rounding of the
/// triangle's centroid, nothing more.
const SPOT_TOL: f64 = 1e-6;

fn named(at: Point2) -> String {
    format!("start point ({:.3}, {:.3})", at.x, at.y)
}

/// The entry room at `at`, or why the entry does not fit there. The
/// helix keeps its asked radius: a start point never narrows it (the plan
/// does, for its own spot, and says so).
fn room(center: &Region, p: &PocketParams, at: Point2) -> Result<EntryRoom, GenError> {
    if !(at.x.is_finite() && at.y.is_finite()) {
        return Err(GenError::Invalid(format!("2D Adaptive: the {} is not a finite point - clear it or state a number", named(at))));
    }
    let helix = match p.entry {
        Entry3D::Helix => true,
        Entry3D::Plunge => false,
        other => {
            return Err(GenError::Invalid(format!(
                "2D Adaptive: the {} is seated by the Helix and Plunge entries; the {other:?} entry descends elsewhere - change the entry or clear the start point",
                named(at)
            )));
        }
    };
    if !center.contains(at) {
        return Err(GenError::Invalid(format!(
            "2D Adaptive: the {} is outside the area that the tool centre can reach (the region less the tool radius, the stock to leave and any \"Do not touch\" keep-out) - pick inside it or clear the start point",
            named(at)
        )));
    }
    let clear = boundary_dist(center, at);
    let hr = if helix { p.helix_radius } else { 0.0 };
    if !clear.is_finite() || clear < hr + ROOM_SLACK {
        return Err(GenError::Invalid(format!(
            "2D Adaptive: the {} has {clear:.3} mm of room to the wall of the area that the tool centre can reach, and the {} needs {:.3} mm - pick where it fits, lower the helix radius or clear the start point",
            named(at),
            if helix { format!("helix of radius {hr:.3}") } else { "dive".to_owned() },
            hr + ROOM_SLACK
        )));
    }
    let tess = triangle_about(at, hr + ROOM_SLACK)?;
    let spot = dive_room(&tess, if helix { hr + 1e-3 } else { 0.0 });
    match spot {
        Some(s) if (s.x - at.x).hypot(s.y - at.y) <= SPOT_TOL => Ok(EntryRoom { seed: s, clear: clear - 1e-6, helix_r: hr, tess }),
        _ => Err(GenError::Invalid(format!("2D Adaptive: the entry finds no room at the {} - pick another place or clear it", named(at)))),
    }
}

/// The Adaptive passes with the entry at `at`: the HSM plan grown from
/// it, or a refusal by name. `side` must be Auto: the entry of Inside and
/// Outside is the plan's own (the start side law), so a pick with either
/// is refused.
///
/// # Errors
/// The plan's own refusals, and a point that the entry or the plan cannot
/// hold, by name.
pub(super) fn passes_at(center: &Region, p: &PocketParams, what: &str, side: &StartSide, at: Point2) -> Result<Planned, GenError> {
    if side.start != PassStart::Auto {
        return Err(GenError::Invalid(format!(
            "2D Adaptive: the {} is read with Pass starts at Auto only - {} has its own start; change Pass starts at or clear the start point",
            named(at),
            side.start.label()
        )));
    }
    let seat = room(center, p, at)?;
    let (passes, notes, strategy, room, joins) = adaptive_ordered(None, center, p, what, false, None, PassStart::Auto, side.around_part, Some(seat))?;
    let held = room.as_ref().is_some_and(|r| (r.seed.x - at.x).hypot(r.seed.y - at.y) <= SPOT_TOL);
    if strategy != PocketStrategy::Adaptive || !held {
        let why = notes.iter().find(|n| n.contains(RINGS_FALLBACK)).map_or("the plan does not start there".to_owned(), |n| n.clone());
        return Err(GenError::Invalid(format!(
            "2D Adaptive: the {} cannot hold the HSM plan - {why}; pick another place, or clear the start point (a pick never changes what the plan cuts)",
            named(at)
        )));
    }
    Ok((passes, notes, strategy, room, joins))
}
