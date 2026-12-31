//! The 2D pocket entry points that take a start side and a level seam
//! (#3316, #3325); split from `pocket.rs` to keep it under 400 lines.
//! Provenance: our own design notes (ring order and seat picks).

use crate::cl::Toolpath;
use crate::geo2d::{Point2, Region};
use crate::machining3d::LevelSeam;

use super::corner_relief::{CornerRelief, plan_corner_reliefs};
use super::face::GenError;
use super::pass_start::StartSide;
use super::pocket::{PocketParams, non_sliver_center, pocket_over_with_relief};
use super::predrilled::PreHole;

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

/// [`pocket_started_on`] with each level's rings seated under the 2D
/// Offset's picks (#3325, `offset_picks`); an empty seam changes nothing.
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
