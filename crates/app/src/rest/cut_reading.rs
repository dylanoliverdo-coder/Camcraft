//! What an earlier operation can have cut away, for the proof that two places are on one part (#9377).
//!
//! The proof lays the part over itself, so it needs at least all that each earlier cut took. Most readers of the program ahead need the
//! other side: what a cut surely took (`rest::credit`). So this proof has its own list, and only what is on it counts:
//!
//! - Columns: an upright cut of a tool whose sweep in the columns is its whole outline.
//! - Reach: the box round all that the tool can reach ([`reach_box`]). For a tilted tool, for a cutter with a head wider than its neck, and
//!   for a tool that the columns take thinner or shorter than it is: a thread tool, a reamer, a counterbore.
//! - None: each other cut, as a turning tool, a jet, a wire, or a cut that turns the work. After one there is no proof.
//!
//! Thus a new kind of operation or of tool is no proof until its author puts it here.
//!
//! Provenance: our own design.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::ahead::Ahead;
use super::one_part::{at_all_copies, followed};
use super::reach_box;
use crate::multiaxis::DeburrAxisMode;
use crate::operation::OpParams;
use crate::tools::{Tool, ToolKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Reading {
    None,
    Reach,
    Columns,
}

/// The weaker of what the kind of the operation and the tool permit.
pub(super) fn reading(world: &World, a: &Ahead) -> Reading {
    let op = crate::model::find_by_name(world, &a.name).and_then(|e| crate::model::operation_of(world, &e));
    let tool = op.as_ref().and_then(|op| crate::model::find_by_name(world, &op.tool)).and_then(|t| crate::model::tool_of(world, &t));
    op.zip(tool).map_or(Reading::None, |(op, tool)| of_kind(&op.params).min(of_tool(&tool)))
}

fn of_kind(params: &OpParams) -> Reading {
    use OpParams as P;
    match params {
        P::Face { .. } | P::Contour { .. } | P::Pocket { .. } | P::Slot { .. } | P::TrochoidalSlot { .. } | P::Trace { .. } => Reading::Columns,
        P::Adaptive2D { .. } | P::Offset2D { .. } | P::Engrave { .. } | P::VCarve { .. } | P::Chamfer2D { .. } | P::Circular { .. } => Reading::Columns,
        P::Drill { .. } | P::Bore { .. } | P::Pocket3D { .. } | P::Finish3D { .. } | P::Deburr { .. } => Reading::Columns,
        P::Thread { .. } | P::SlotUndercut(_) | P::Contour5D { .. } | P::Parallel5D { .. } | P::Swarf { .. } => Reading::Reach,
        P::AdvancedSwarf { .. } | P::MultiAxisRough { .. } | P::Flow5D { .. } | P::MultiAxisContour { .. } => Reading::Reach,
        P::MultiAxisDeburr { axis_mode: DeburrAxisMode::Axis5, .. } => Reading::Reach,
        _ => Reading::None,
    }
}

fn of_tool(tool: &Tool) -> Reading {
    use ToolKind as K;
    match tool.kind {
        // The columns take a taper whose tip they cannot read as one with a point, which is thinner.
        K::Taper if camcraft_tools::taper::is_unread_tip(tool) => Reading::Reach,
        K::EndMill | K::BallNose | K::BullNose | K::Taper | K::Drill | K::SpotDrill => Reading::Columns,
        K::TSlot | K::Keyseat | K::Dovetail | K::Lollipop | K::CenterDrill | K::FormMill | K::Counterbore | K::Reamer => Reading::Reach,
        K::Tap | K::ThreadMill | K::ThreadMillSingle | K::Bore => Reading::Reach,
        _ => Reading::None,
    }
}

/// `a` as the columns follow it, at all its copies.
pub(super) fn by_columns(world: &World, a: &Ahead, work: &mut usize) -> Option<Vec<Ahead>> {
    // The columns do not turn the work.
    let turned = a.moves.iter().any(|m| m.rotary.is_some());
    if turned || reading(world, a) != Reading::Columns {
        return None;
    }
    followed(world, a, work)
}

/// At least all that `a` cuts, at all its copies: by the columns, or all that it can reach. None where neither is known.
pub(super) fn taken(world: &World, a: &Ahead, work: &mut usize) -> Option<Vec<Ahead>> {
    if reading(world, a) == Reading::None {
        return None;
    }
    by_columns(world, a, work).or_else(|| at_all_copies(world, &reach_box::bound(world, a)?))
}

/// [`taken`] in a stock that is carried on: only where the columns gave a proof before #9809 too, so no job that was held gets free. They take
/// a reamer or a tap a little thinner than it is, so its reach counts. Its moves stay in `work`: with too many in all, there was no proof.
pub(super) fn taken_in_chain(world: &World, a: &Ahead, work: &mut usize) -> Option<Vec<Ahead>> {
    by_columns(world, a, work).or_else(|| followed(world, a, work).and_then(|_| taken(world, a, work)))
}

/// For a stamp: how `a` is read, and the outline of the tool with its holder, that the reach box has. A cut on the list of the columns can be
/// read by its reach too: a tilted one, and one with too many moves.
pub(super) fn write(world: &World, a: &Ahead, h: &mut std::hash::DefaultHasher) {
    let reading = reading(world, a);
    h.write_u8(reading as u8);
    if reading == Reading::None {
        return;
    }
    match crate::sim_tool_body::for_operation(world, &a.name) {
        Ok(Some(outline)) => [outline.max_radius(), outline.top()].iter().for_each(|v| h.write_u64(v.to_bits())),
        _ => h.write_u8(0xfe),
    }
}

#[cfg(test)]
#[path = "cut_reading_tests.rs"]
mod tests;
