//! The die opening of a solid for the Agie Wire EDM job (#9435): its arcs go to the writer of the
//! DXF openings. An opening whose arcs that writer refuses keeps the straight walls of its
//! facets, and a refusal of those walls also says why the arcs were not written.
//! Provenance: CAMCraft's Wire Contour workflow.

use flecs_ecs::prelude::World;

use super::{AgieJob, AgieSide};
use crate::operation::{self, AgieSketch};
use crate::schema::Operation;

/// The opening with its arcs, or why the arcs of a solid are written as straight walls. Neither
/// for a job with no arc.
pub(super) fn opening(
    world: &World,
    operations: &[(&str, Operation)],
    jobs: &[AgieJob],
) -> (Option<(AgieJob, AgieSketch)>, Option<String>) {
    let read = |((_, op), job): (&(&str, Operation), &AgieJob)| {
        (job.side == AgieSide::Die).then(|| operation::agie_solid_walls(world, op, job)).flatten()
    };
    let mut walls: Vec<_> = operations.iter().zip(jobs).filter_map(read).collect();
    if jobs.len() > 1 {
        let why = "The arcs of a solid are written as arcs only in a job of one die opening. Import each opening as a DXF drawing and post one job for each";
        return (None, (!walls.is_empty()).then(|| why.to_owned()));
    }
    let (Some(walls), [job]) = (walls.pop(), jobs) else { return (None, None) };
    let AgieJob { side, start, stock_min, stock_max, .. } = *job;
    let bare = AgieJob { side, contour: Vec::new(), start, stock_min, stock_max };
    match camcraft_post::agie::AgieWork::Opening(&bare, &walls).check() {
        Ok(()) => (Some((bare, AgieSketch::Die(walls))), None),
        Err(why) => (None, Some(format!("The arcs of the solid cannot be written as arcs: {why}"))),
    }
}
