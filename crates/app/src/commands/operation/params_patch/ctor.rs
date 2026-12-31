//! The patch constructors of the operation commands (#6883): a new or an
//! edited operation from a JSON params patch. The patch is read and checked
//! here, so that each front end gets the same refusals by name: an unknown
//! key (the typed round trip) and a stepover that the strategy never reads
//! (#5619). The refusal text is the patch reader's own, with no prefix.
//! `spindle_rpm` (#5172) is split off the patch here: it is the operation's
//! spindle speed override, not a field of the kind's parameters.
//!
//! Provenance: our own command doors over this project's params patch.

use flecs_ecs::prelude::World;
use serde_json::Value;

use super::fields::split_spindle_rpm;
use crate::commands::{CommandError, CreateOperation, EditOperationParams};
use crate::model;
use crate::operation::{OpParams, SrcRef};

/// Does the patch name an entry (#3863)?
fn names_entry(patch: &Value) -> bool {
    patch.as_object().is_some_and(|p| p.contains_key("entry"))
}

/// The diameter (mm) of the library tool `tool`, if there is one.
fn tool_diameter(world: &World, tool: &str) -> Option<f64> {
    model::find_by_name(world, tool)
        .and_then(|e| model::tool_of(world, &e))
        .map(|t| t.diameter)
}

/// Does the patch state no parameter field?
fn states_nothing(patch: &Value) -> bool {
    patch.as_object().is_some_and(|p| p.is_empty())
}

/// `patch` over `base`, then the stepover law: both refusals as plain text.
fn read_patch(
    base: &OpParams,
    patch: &Value,
    tool_d: Option<f64>,
) -> Result<OpParams, CommandError> {
    let next = super::patched_with(base, patch, tool_d).map_err(CommandError::Needs)?;
    super::stepover_unread::refuse_unread(&next, patch).map_err(CommandError::Needs)?;
    Ok(next)
}

impl CreateOperation {
    /// A new operation from the draft `seed` and an optional params patch
    /// over it. The patch's tool diameter seeds a rest group that is turned
    /// on; a patch that names `entry` keeps it as stated (#3863).
    pub fn with_params_patch(
        world: &World,
        name: &str,
        tool: &str,
        src: SrcRef,
        seed: OpParams,
        patch: Option<&Value>,
    ) -> Result<Self, CommandError> {
        let Some(patch) = patch else {
            return Self::with_named_entry(world, name, tool, src, seed, false);
        };
        let (rpm, rest) = split_spindle_rpm(patch).map_err(CommandError::Needs)?;
        // #9631: a turning seed feeds per turn, at the speed that the patch states.
        let seed = match rpm.flatten() {
            Some(own) => crate::turn_feed::at_own_speed(world, seed, tool, own),
            None => seed,
        };
        let params = if states_nothing(&rest) { seed } else { read_patch(&seed, &rest, tool_diameter(world, tool))? };
        Self::with_spindle_rpm(world, name, tool, src, params, rpm.flatten(), names_entry(&rest))
    }
}

impl EditOperationParams {
    /// Edit the operation `key` by a params patch over its current
    /// parameters. Its own tool seeds a rest group that is turned on (#5857).
    pub fn with_params_patch(
        world: &World,
        key: &str,
        patch: &Value,
    ) -> Result<Self, CommandError> {
        let op = model::find_by_name(world, key)
            .and_then(|e| model::operation_of(world, &e))
            .ok_or_else(|| CommandError::NotFound(key.to_owned()))?;
        let (rpm, rest) = split_spindle_rpm(patch).map_err(CommandError::Needs)?;
        // #5172: a patch of only `spindle_rpm` keeps the stamp; any other
        // field goes through the params edit with the override beside it.
        if let Some(next_rpm) = rpm
            && states_nothing(&rest)
        {
            return Self::with_spindle_rpm(world, key, next_rpm);
        }
        let next = read_patch(&op.params, &rest, tool_diameter(world, &op.tool))?;
        let cmd = match rpm {
            Some(next_rpm) => Self::with_params_and_spindle_rpm(world, key, next, next_rpm, names_entry(&rest)),
            None => Self::with_named_entry(world, key, next, names_entry(&rest)),
        }?;
        // #9636: a feed that the patch names is given, also with the number that runs.
        Ok(cmd.giving(crate::open_feeds::named(&rest)))
    }
}
