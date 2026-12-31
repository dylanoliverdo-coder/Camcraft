//! The document's tools that nothing uses, and their removal as one undo step
//! (flow v2 2.3, "Remove unused" of the tool library).
//!
//! A document names a tool in two places: an operation (`Operation::tool`, of
//! each setup, generated or not) and a table station of a setup
//! (`SetupDef::part_in_spindle`, whether or not the mode is on). These are the
//! two that `RenameTool` moves. Provenance: our own rule over our own model;
//! no HSMWorks material involved.

use std::collections::HashSet;

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::World;

use crate::commands::{BatchCommand, Command, CommandError, DeleteTool};
use crate::model;
use crate::schema::SetupDef;

/// The names of the document's tools that no operation and no table station
/// names, in name order.
#[must_use]
pub fn unused(world: &World) -> Vec<String> {
    let named = model::named_entities(world);
    let mut used: HashSet<String> = named.iter().filter_map(|(_, e)| model::operation_of(world, e)).map(|op| op.tool).collect();
    for (_, setup) in crate::setup::setups(world) {
        let stations = setup.entity_view(world).try_get::<&SetupDef>(|def| {
            def.part_in_spindle.iter().flat_map(|mode| mode.stations.iter().map(|s| s.tool.clone())).collect::<Vec<_>>()
        });
        used.extend(stations.unwrap_or_default());
    }
    let mut out: Vec<String> = named.into_iter().filter(|(name, e)| model::is_tool(world, e) && !used.contains(name)).map(|(name, _)| name).collect();
    out.sort();
    out
}

/// The removal of `names` as one undo step. A name that is used by now is
/// refused, and then none is removed.
pub fn remove(world: &World, names: &[String]) -> Result<BatchCommand, CommandError> {
    let free: HashSet<String> = unused(world).into_iter().collect();
    let mut commands: Vec<Box<dyn Command>> = Vec::with_capacity(names.len());
    for name in names {
        if !free.contains(name) {
            return Err(CommandError::Invalid(format!("tool '{name}' is used by the job, or it is gone: nothing was removed")));
        }
        commands.push(Box::new(DeleteTool::new(world, name)?));
    }
    if commands.is_empty() {
        return Err(CommandError::Invalid("no tool to remove".to_owned()));
    }
    Ok(BatchCommand::new(format!("remove {} unused tools", commands.len()), commands))
}

#[cfg(test)]
#[path = "tool_unused_tests.rs"]
mod tests;
