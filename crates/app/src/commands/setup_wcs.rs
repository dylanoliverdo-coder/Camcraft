//! `SetSetupWorkOffset` (#196, #342, #931): label a setup's one WCS with
//! the work offset (a 0-based pick, offset `pick + 1`) its post writes
//! for it, or clear the label back to offset 1. Only the offset changes -
//! the setup's WCS origin, and every height measured from it, stay where
//! they are. The limit is the setup's own post's (`setup_offsets::check`);
//! core keeps only a sanity bound.
//!
//! Provenance: our own design; RS-274 / ISO 6983 work-offset selection
//! (one of six controller zero registers per clamping) is general
//! machine-shop practice - no vendor implementation inspected. Like its
//! setup siblings, construction validates and snapshots both values;
//! `apply`/`invert` are pure writes of the snapshot.

use flecs_ecs::core::EntityViewGet; // try_get is not re-exported in prelude (0.2.2)
use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::model;
use crate::schema::SetupDef;
use crate::setup_offsets;

/// Write a setup's (or setup-free document's, #6132) work-offset word.
/// `None` clears the label back to offset 1.
pub struct SetSetupWorkOffset {
    setup: Option<String>,
    prev: Option<usize>,
    next: Option<usize>,
}

impl SetSetupWorkOffset {
    pub fn new(world: &World, setup: &str, slot: Option<usize>) -> Result<Self, CommandError> {
        Self::for_context(world, Some(setup), slot)
    }

    /// Set the work offset on a declared setup (`Some(name)`), or on the
    /// document when no setup is declared (`None`, #6132).
    pub fn for_context(
        world: &World,
        setup: Option<&str>,
        slot: Option<usize>,
    ) -> Result<Self, CommandError> {
        let target: Option<String> = match setup {
            Some(s) => Some(s.to_owned()),
            None => crate::setup::active(world),
        };
        let prev = match target.as_deref() {
            Some(s) => {
                let entity = model::find_by_name(world, s)
                    .ok_or_else(|| CommandError::NotFound(s.to_string()))?;
                entity
                    .entity_view(world)
                    .try_get::<&SetupDef>(|d| d.work_offset)
                    .ok_or_else(|| CommandError::Invalid(format!("'{s}' is not a setup")))?
            }
            None => crate::setup::document_work_offset(world),
        };
        if let Some(i) = slot {
            if i > setup_offsets::MAX_SLOT {
                return Err(CommandError::Invalid(format!(
                    "work offset {} does not exist - offsets run 1 to {}",
                    i.saturating_add(1),
                    setup_offsets::MAX_SLOT + 1
                )));
            }
            // #931: the setup's (or document's) own post bounds the offset, by name.
            let n = u32::try_from(i).map_or(u32::MAX, |i| i.saturating_add(1));
            setup_offsets::check_context(world, target.as_deref(), n)
                .map_err(CommandError::Invalid)?;
        }
        if prev == slot {
            let n = u32::try_from(slot.unwrap_or(0)).map_or(u32::MAX, |i| i.saturating_add(1));
            let who = match target.as_deref() {
                Some(s) => format!("setup '{s}'"),
                None => "the document".to_owned(),
            };
            return Err(CommandError::Invalid(format!(
                "{who} already posts at {}",
                setup_offsets::offset_name(world, target.as_deref(), n)
            )));
        }
        Ok(SetSetupWorkOffset {
            setup: target,
            prev,
            next: slot,
        })
    }

    fn write(&self, world: &World, slot: Option<usize>) {
        let Some(setup) = self.setup.as_deref() else {
            crate::setup::set_document_work_offset(world, slot);
            return;
        };
        let Some(entity) = model::find_by_name(world, setup) else {
            return;
        };
        let view = entity.entity_view(world);
        if let Some(mut def) = view.try_get::<&SetupDef>(|d| d.clone()) {
            def.work_offset = slot;
            view.set(def);
        }
    }
}

impl Command for SetSetupWorkOffset {
    fn apply(&self, world: &World) {
        self.write(world, self.next);
    }

    fn invert(&self, world: &World) {
        self.write(world, self.prev);
    }
}
