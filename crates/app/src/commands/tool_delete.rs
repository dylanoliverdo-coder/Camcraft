//! DeleteTool: delete a tool entity with every record it carries, and
//! restore it identically on undo. Our own command model; the snapshot-
//! and-restore inverse every sibling uses.

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::{Entity, World};

use crate::commands::{Command, CommandError};
use crate::model;
use crate::schema::{Location, ToolBody, ToolDef};
use crate::tools::Tool;

/// Every persistent record a tool entity carries. Each delete path that
/// can remove a tool (`DeleteTool`, the generic `DeleteEntity`) snapshots
/// and lands this one list, so a new tool record is added here once and
/// no undo path drops it (#4201 review: the generic delete lost the
/// component stack).
#[derive(Clone)]
pub(crate) struct ToolRecords {
    tool: Tool,
    /// #221: the tool's number.
    number: Option<u32>,
    /// #368: its modelled body.
    body: Option<ToolBody>,
    /// #93: its drawn cutter.
    cutter: Option<camcraft_tools::spun::SpunProfile>,
    /// #3644: its component stack.
    assembly: Option<crate::schema::ToolAssembly>,
}

impl ToolRecords {
    /// The records of `entity`, or `None` when it is not a tool.
    pub(crate) fn of(world: &World, entity: &Entity) -> Option<Self> {
        Some(ToolRecords {
            tool: model::tool_of(world, entity)?,
            number: model::tool_number_of(world, entity),
            body: crate::tool_body::body_of(world, entity),
            cutter: crate::tool_cutter::cutter_of(world, entity),
            assembly: crate::tool_assembly::assembly_of(world, entity),
        })
    }

    /// Snapshot a tool for deletion after checking its table stations.
    pub(crate) fn for_delete(
        world: &World,
        entity: &Entity,
        name: &str,
    ) -> Result<Option<Self>, CommandError> {
        let Some(records) = Self::of(world, entity) else {
            return Ok(None);
        };
        for (setup, entity) in crate::setup::setups(world) {
            let used = entity.entity_view(world).try_get::<&crate::schema::SetupDef>(|def| {
                def.part_in_spindle.as_ref().is_some_and(|mode| {
                    mode.stations.iter().any(|station| station.tool == name)
                })
            });
            if used == Some(true) {
                return Err(CommandError::Invalid(format!(
                    "tool '{name}' has a table station in setup '{setup}' - remove the station before deleting the tool"
                )));
            }
        }
        Ok(Some(records))
    }

    /// The same records under another tool number (#4340: a copy's own).
    pub(crate) fn renumbered(mut self, number: u32) -> Self {
        self.number = Some(number);
        self
    }

    /// Writes every record back onto a respawned `entity`.
    pub(crate) fn land(&self, world: &World, entity: &Entity) {
        entity
            .entity_view(world)
            .set(ToolDef { tool: self.tool.clone(), number: self.number });
        crate::tool_body::set_body(world, entity, self.body.as_ref());
        crate::tool_cutter::set_cutter(world, entity, self.cutter.as_ref());
        crate::tool_assembly::set_assembly(world, entity, self.assembly.as_ref());
    }
}

/// Delete a tool entity; the snapshot restores it identically, undoable
/// like every other persistent object.
pub struct DeleteTool {
    name: String,
    records: ToolRecords,
    location: Location,
}

impl DeleteTool {
    pub fn new(world: &World, name: &str) -> Result<Self, CommandError> {
        let Some(entity) = model::find_by_name(world, name) else {
            return Err(CommandError::NotFound(name.to_string()));
        };
        let records = ToolRecords::for_delete(world, &entity, name)?
            .ok_or_else(|| CommandError::Invalid(format!("'{name}' is not a tool")))?;
        Ok(DeleteTool {
            name: name.to_string(),
            records,
            location: model::transform_of(world, &entity).unwrap_or_default(),
        })
    }
}

impl Command for DeleteTool {
    fn apply(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.name) {
            model::remove(world, &entity);
        }
    }

    fn invert(&self, world: &World) {
        if model::find_by_name(world, &self.name).is_some() {
            return; // already restored (idempotent redo path)
        }
        let entity = model::spawn(world, &self.name);
        model::set_transform(world, &entity, self.location);
        self.records.land(world, &entity);
    }
}
