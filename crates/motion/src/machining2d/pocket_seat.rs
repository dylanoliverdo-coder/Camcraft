//! The 2D pocket entry points that take a start side and a level seam
//! (#3316, #3325); split from `pocket.rs` to keep it under 400 lines.
//! Provenance: our own design notes (ring order and seat picks).

use crate::cl::Toolpath;
use crate::geo2d::{Point2, Region};
use crate::machining3d::LevelSeam;
use camcraft_sim::verify::AvoidSpec;

use super::corner_relief::{CornerRelief, plan_corner_reliefs};
use super::face::GenError;
use super::pass_start::StartSide;
use super::pocket::{PocketParams, non_sliver_center, pocket_over_with_relief};
use super::predrilled::PreHole;

/// The note of a pick whose Z the 2D Pocket does not read.
pub const POCKET_PICK_Z_UNREAD: &str =
    "start / exit point: the 2D Pocket reads the X and Y of a pick - each level descends at the start point and leaves at the exit point, so the pick's Z is not read";

/// [`super::pocket_started`] with the stock known: Inside and Outside walk
/// the level curves of one side (`level_rings`), each full-width cut named.
/// The Adaptive plan reads `side.stock` and `side.start` through
/// `pocket_hsm_start::adaptive_passes_from` (#3355).
pub fn pocket_started_on(
    region: &Region,
    p: &PocketParams,
    holes: &[PreHole],
    relief: &CornerRelief,
    side: &StartSide,
) -> Result<Toolpath, GenError> {
    pocket_seated_on(region, p, holes, relief, side, &LevelSeam::default())
}

/// [`pocket_started_on`] with the Adaptive entry at the user's start point
/// (#3327, `adaptive_pick`). `None` is [`pocket_started_on`], byte for
/// byte; a point that the entry or the plan cannot hold is refused by name.
pub fn pocket_started_picked_on(
    region: &Region,
    p: &PocketParams,
    holes: &[PreHole],
    relief: &CornerRelief,
    side: &StartSide,
    start_pick: Option<Point2>,
) -> Result<Toolpath, GenError> {
    pocket_seated_picked(region, p, holes, relief, side, &LevelSeam::default(), start_pick)
}

/// The 2D Pocket with the user's start and exit points (#3325,
/// `offset_picks`): the plain rings, the rings round "Do not touch" parts
/// when `avoid` is given, with the carried-stock `holes`. The emitter
/// holds the picks to the posted path (`offset_picks::held`). No pick is
/// [`pocket_started_on`], byte for byte.
///
/// # Errors
/// The pocket planner's own refusals, and a pick that the path cannot
/// hold, by name.
pub fn pocket_picked_on(
    region: &Region,
    p: &PocketParams,
    holes: &[PreHole],
    avoid: Option<&AvoidSpec>,
    relief: &CornerRelief,
    side: &StartSide,
    seam: &LevelSeam,
) -> Result<Toolpath, GenError> {
    let mut path = match avoid {
        Some(spec) => pocket_avoid_seated_on(region, p, holes, spec, relief, side, seam)?,
        None => pocket_seated_on(region, p, holes, relief, side, seam)?,
    };
    if seam.is_empty() {
        return Ok(path);
    }
    if seam.z_unread {
        path.notes.push(POCKET_PICK_Z_UNREAD.to_owned());
    }
    Ok(path)
}

/// [`pocket_started_on`] with each level's rings seated under the picks
/// of the 2D Offset and the 2D Pocket (#3325, `offset_picks`); an empty
/// seam changes nothing.
pub(super) fn pocket_seated_on(
    region: &Region,
    p: &PocketParams,
    holes: &[PreHole],
    relief: &CornerRelief,
    side: &StartSide,
    seam: &LevelSeam,
) -> Result<Toolpath, GenError> {
    pocket_seated_picked(region, p, holes, relief, side, seam, None)
}

/// [`pocket_seated_on`] round the "Do not touch" parts of `avoid`.
pub(super) fn pocket_avoid_seated_on(
    region: &Region,
    p: &PocketParams,
    holes: &[PreHole],
    avoid: &AvoidSpec,
    relief: &CornerRelief,
    side: &StartSide,
    seam: &LevelSeam,
) -> Result<Toolpath, GenError> {
    if avoid.is_empty() {
        return pocket_seated_on(region, p, holes, relief, side, seam);
    }
    p.validate()?;
    relief.validate()?;
    if region.is_empty() {
        return Err(GenError::Empty("empty pocket region".into()));
    }
    let off = p.tool_diameter * 0.5 + p.stock_to_leave;
    let base_center = non_sliver_center(region, off)?;
    if base_center.is_empty() {
        return Err(GenError::Invalid("pocket is narrower than the tool".into()));
    }
    let relief_plan = plan_corner_reliefs(region, &base_center, off, relief)?;
    super::pocket_avoid::pocket_avoid_over(
        &base_center,
        p,
        super::pocket_plan::narrow_piece_notes(region, off)?,
        false,
        &relief_plan.reliefs,
        avoid,
        super::pocket_avoid::AvoidSource::Plain { region, side, holes, seam: *seam },
    )
}

fn pocket_seated_picked(
    region: &Region,
    p: &PocketParams,
    holes: &[PreHole],
    relief: &CornerRelief,
    side: &StartSide,
    seam: &LevelSeam,
    start_pick: Option<Point2>,
) -> Result<Toolpath, GenError> {
    p.validate()?;
    relief.validate()?;
    if region.is_empty() {
        return Err(GenError::Empty("empty pocket region".into()));
    }
    let off = p.tool_diameter * 0.5 + p.stock_to_leave;
    let center = non_sliver_center(region, off)?;
    if center.is_empty() {
        // Material exists that no legal tool position can reach.
        return Err(GenError::Invalid("pocket is narrower than the tool".into()));
    }
    let notes = super::pocket_plan::narrow_piece_notes(region, off)?;
    let plan = plan_corner_reliefs(region, &center, off, relief)?;
    pocket_over_with_relief(region, &center, p, notes, false, holes, &plan.reliefs, side, seam, start_pick)
}
