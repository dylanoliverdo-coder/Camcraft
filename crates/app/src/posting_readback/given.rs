//! The job facts that the stock rule and the travel rule of the read-back judge with (#7070): the
//! setup stock box, the tool radius and the machine travel, each in the posted work frame of its
//! operation. Provenance: CamCraft's own read-back contract (`camcraft_gcode::readback`); the work
//! frame is the plan's `work = world - origin` (`PlanFrame` with sign +1, the only frame that
//! `qualify_source` lets through), and the machine file states travel in program coordinates.

use camcraft_gcode::readback::StockBox;
use flecs_ecs::prelude::World;

use crate::{model, posting, setup_mount};

/// The axis travel of the read-back: X, Y, Z in program coordinates, mm.
pub(super) type Travel = [Option<(f64, f64)>; 3];

/// The stock box of `setup` in the work frame whose zero is the world point `origin`.
/// `None` when the setup states no stock: the rule then says so by name.
pub(super) fn stock_in_work(world: &World, setup: Option<&str>, origin: [f64; 3]) -> Option<StockBox> {
    let b = model::stock_world_aabb_for(world, setup)?;
    let (lo, hi) = ([b.min.x, b.min.y, b.min.z], [b.max.x, b.max.y, b.max.z]);
    Some(StockBox { min: std::array::from_fn(|k| lo[k] - origin[k]), max: std::array::from_fn(|k| hi[k] - origin[k]) })
}

/// The radius of the named tool. Not a number when the tool is unknown, so that the stock rule
/// says "the tool radius is not a length" and never judges with a radius of zero.
pub(super) fn tool_radius(world: &World, tool: &str) -> f64 {
    model::find_by_name(world, tool)
        .and_then(|e| model::tool_of(world, &e))
        .map_or(f64::NAN, |t| t.diameter / 2.0)
}

/// The X, Y, Z travel of the machine that `setup` mounts; `None` for an axis the file does not state.
pub(super) fn travel_of_setup(world: &World, setup: Option<&str>) -> Travel {
    let Some(machine) = setup_mount::machine_of(world, setup).1 else { return [None; 3] };
    ["X", "Y", "Z"].map(|name| {
        machine.axes.iter().find(|a| !a.rotary && a.name.eq_ignore_ascii_case(name)).and_then(|a| a.travel)
    })
}

/// The travel of the program of the world's active operations (see [`common_travel`]).
pub(super) fn program_travel(world: &World) -> Travel {
    let Ok(active) = posting::program_ops(world) else { return [None; 3] };
    let each: Vec<Travel> = active
        .iter()
        .map(|(_, e)| travel_of_setup(world, model::operation_of(world, e).and_then(|op| op.setup).as_deref()))
        .collect();
    common_travel(&each)
}

/// The one travel of a program over all its operations. Operations on machines that state a
/// different travel give no travel: the rule then is not judged, and says so.
pub(super) fn common_travel(each: &[Travel]) -> Travel {
    match each.split_first() {
        Some((first, rest)) if rest.iter().all(|t| t == first) => *first,
        _ => [None; 3],
    }
}

#[cfg(test)]
mod tests;
