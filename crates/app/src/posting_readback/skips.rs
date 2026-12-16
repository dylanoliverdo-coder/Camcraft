//! Say why a read-back rule did not run (#7029): the stock rule and the travel rule are not given
//! the setup stock or the machine travel (`CheckInput` gets none), so their reasons must not read as
//! missing job data when the job has them. Provenance: CamCraft's own read-back report; it changes
//! only the words of a row that is already "not checked", never which rules run or what they decide.

use camcraft_gcode::readback::RuleId;
use flecs_ecs::prelude::World;

use super::{ReadbackView, Severity};
use crate::{model, posting, setup_mount};

/// What the gcode rule says when it is given no stock.
const GCODE_NO_STOCK: &str = "the setup states no stock";
/// What the gcode rule says when it is given no travel.
const GCODE_NO_TRAVEL: &str = "the machine states no travel";

/// Stock check skipped: the job has no stock.
pub const STOCK_NOT_DEFINED: &str = "stock check skipped: no stock is defined for the setup";
/// Stock check skipped: the job has stock, the read-back does not take it yet.
pub const STOCK_NOT_GIVEN: &str =
    "stock check skipped: the setup defines stock, but the read-back is not given it; the stock is not the cause";
/// Travel check skipped: the machine states no limits.
pub const TRAVEL_NOT_DEFINED: &str = "travel check skipped: the machine has no limits (no axis states a travel)";
/// Travel check skipped: the machine has limits, the read-back does not take them yet.
pub const TRAVEL_NOT_GIVEN: &str =
    "travel check skipped: the machine states travel, but the read-back is not given it; the machine is not the cause";

/// What the job holds that the read-back is not given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct JobData {
    /// An active operation stands in a setup that defines stock.
    pub stock: bool,
    /// The machine of an active operation states a travel on a linear axis.
    pub travel: bool,
}

/// The stock and travel facts of the active operations of the world.
pub(super) fn job_data(world: &World) -> JobData {
    let mut data = JobData { stock: false, travel: false };
    let Ok(active) = posting::program_ops(world) else { return data };
    for (_, e) in active {
        let setup = model::operation_of(world, &e).and_then(|op| op.setup);
        let setup = setup.as_deref();
        data.stock |= model::stock_world_aabb_for(world, setup).is_some();
        data.travel |= setup_mount::machine_of(world, setup)
            .1
            .is_some_and(|m| m.axes.iter().any(|a| !a.rotary && a.travel.is_some()));
    }
    data
}

/// Replace the reason of a skipped stock or travel row by one that says which case it is.
pub(super) fn explain(view: &mut ReadbackView, data: JobData) {
    for row in &mut view.rows {
        if row.severity != Severity::NotChecked {
            continue;
        }
        let reason = match (row.rule.as_str(), row.message.as_str()) {
            (r, GCODE_NO_STOCK) if r == RuleId::RapidInStock.id() => if data.stock { STOCK_NOT_GIVEN } else { STOCK_NOT_DEFINED },
            (r, GCODE_NO_TRAVEL) if r == RuleId::TravelLimits.id() => if data.travel { TRAVEL_NOT_GIVEN } else { TRAVEL_NOT_DEFINED },
            _ => continue,
        };
        row.message = reason.to_owned();
    }
}

#[cfg(test)]
mod tests;
