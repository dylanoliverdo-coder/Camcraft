//! Undoable persistent model groups (#4596).
//!
//! Provenance: our own document model and ordinary Browser organisation.

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::model;
use crate::model_group;
use crate::schema::ModelGroupDef;

#[derive(Debug, Clone)]
struct GroupChange {
    key: String,
    before: ModelGroupDef,
    after: ModelGroupDef,
}

fn write_changes(world: &World, changes: &[GroupChange], forward: bool) {
    for change in changes {
        if let Some(entity) = model::find_by_name(world, &change.key) {
            entity.entity_view(world).set(if forward {
                change.after.clone()
            } else {
                change.before.clone()
            });
        }
    }
}

fn label(world: &World, own_key: Option<&str>, input: &str) -> Result<String, CommandError> {
    let label = input.trim();
    let length = label.chars().count();
    if label.is_empty() || length > 120 || label.chars().any(char::is_control) {
        return Err(CommandError::Invalid(
            "model group name must be 1-120 printable characters".into(),
        ));
    }
    let key_taken = model::named_entities(world)
        .iter()
        .any(|(key, _)| Some(key.as_str()) != own_key && key == label);
    if key_taken {
        return Err(CommandError::NameConflict(label.to_owned()));
    }
    if model_group::groups(world)
        .iter()
        .any(|(key, def)| Some(key.as_str()) != own_key && (def.label == label || key == label))
    {
        return Err(CommandError::NameConflict(label.to_owned()));
    }
    Ok(label.to_owned())
}

fn checked_members(world: &World, members: &[String]) -> Result<(), CommandError> {
    for (index, name) in members.iter().enumerate() {
        if members[..index].contains(name) {
            return Err(CommandError::Invalid(format!(
                "'{name}' is named twice in the model group member list"
            )));
        }
        if !model_group::groupable_model(world, name) {
            let why = if model::find_by_name(world, name).is_some() {
                "is not an ordinary part model; fixtures are not group members"
            } else {
                "does not exist"
            };
            return Err(CommandError::Invalid(format!("'{name}' {why}")));
        }
    }
    Ok(())
}

fn without_new_members(
    world: &World,
    target: Option<&str>,
    members: &[String],
) -> Vec<GroupChange> {
    model_group::groups(world)
        .into_iter()
        .filter_map(|(key, before)| {
            if Some(key.as_str()) == target {
                return None;
            }
            let remaining: Vec<String> = before
                .members
                .iter()
                .filter(|name| !members.iter().any(|new| new == *name))
                .cloned()
                .collect();
            if remaining == before.members {
                return None;
            }
            let after = ModelGroupDef {
                members: remaining,
                ..before.clone()
            };
            Some(GroupChange { key, before, after })
        })
        .collect()
}

/// Create one persistent group and move all named members in one undo step.
pub struct CreateModelGroup {
    key: String,
    def: ModelGroupDef,
    changed: Vec<GroupChange>,
}

impl CreateModelGroup {
    pub fn new(
        world: &World,
        input_label: Option<&str>,
        members: &[String],
    ) -> Result<Self, CommandError> {
        let key = model_group::next_group_key(world)
            .ok_or_else(|| CommandError::Invalid("no free model group key".into()))?;
        let label = label(world, Some(&key), input_label.unwrap_or(&key))?;
        checked_members(world, members)?;
        let groups = model_group::groups(world);
        let order = match groups.iter().map(|(_, def)| def.order).max() {
            Some(last) => last
                .checked_add(1)
                .ok_or_else(|| CommandError::Invalid("no free model group order".into()))?,
            None => 0,
        };
        let changed = without_new_members(world, None, members);
        let def = ModelGroupDef {
            label,
            order,
            members: members.to_vec(),
        };
        Ok(Self { key, def, changed })
    }

    /// The allocated stable group key.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.key
    }
}

impl Command for CreateModelGroup {
    fn apply(&self, world: &World) {
        write_changes(world, &self.changed, true);
        let entity =
            model::find_by_name(world, &self.key).unwrap_or_else(|| model::spawn(world, &self.key));
        entity.entity_view(world).set(self.def.clone());
    }

    fn invert(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.key) {
            model::remove(world, &entity);
        }
        write_changes(world, &self.changed, false);
    }
}

/// Rename a group without changing its stable key.
pub struct RenameModelGroup {
    key: String,
    before: ModelGroupDef,
    after: ModelGroupDef,
}

impl RenameModelGroup {
    pub fn new(world: &World, key: &str, input: &str) -> Result<Self, CommandError> {
        let entity = model::find_by_name(world, key)
            .ok_or_else(|| CommandError::NotFound(key.to_owned()))?;
        let before = model_group::definition_of(world, &entity)
            .ok_or_else(|| CommandError::Invalid(format!("'{key}' is not a model group")))?;
        let name = label(world, Some(key), input)?;
        let after = ModelGroupDef {
            label: name,
            ..before.clone()
        };
        if after == before {
            return Err(CommandError::Invalid(format!(
                "model group '{key}' already has that name"
            )));
        }
        Ok(Self {
            key: key.to_owned(),
            before,
            after,
        })
    }
}

impl Command for RenameModelGroup {
    fn apply(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.key) {
            entity.entity_view(world).set(self.after.clone());
        }
    }

    fn invert(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.key) {
            entity.entity_view(world).set(self.before.clone());
        }
    }
}

/// Replace one group's complete ordered membership. Members moved here
/// leave every previous group in the same history entry.
pub struct SetModelGroupMembers {
    changes: Vec<GroupChange>,
}

impl SetModelGroupMembers {
    pub fn new(world: &World, key: &str, members: &[String]) -> Result<Self, CommandError> {
        let entity = model::find_by_name(world, key)
            .ok_or_else(|| CommandError::NotFound(key.to_owned()))?;
        let before = model_group::definition_of(world, &entity)
            .ok_or_else(|| CommandError::Invalid(format!("'{key}' is not a model group")))?;
        checked_members(world, members)?;
        let mut changes = without_new_members(world, Some(key), members);
        let after = ModelGroupDef {
            members: members.to_vec(),
            ..before.clone()
        };
        if after == before && changes.is_empty() {
            return Err(CommandError::Invalid(format!(
                "model group '{key}' already has that member list"
            )));
        }
        if after != before {
            changes.push(GroupChange {
                key: key.to_owned(),
                before,
                after,
            });
        }
        Ok(Self { changes })
    }
}

impl Command for SetModelGroupMembers {
    fn apply(&self, world: &World) {
        write_changes(world, &self.changes, true);
    }

    fn invert(&self, world: &World) {
        write_changes(world, &self.changes, false);
    }
}

/// Delete a group container. The member models are not deleted.
pub struct DeleteModelGroup {
    key: String,
    def: ModelGroupDef,
}

impl DeleteModelGroup {
    pub fn new(world: &World, key: &str) -> Result<Self, CommandError> {
        let entity = model::find_by_name(world, key)
            .ok_or_else(|| CommandError::NotFound(key.to_owned()))?;
        let def = model_group::definition_of(world, &entity)
            .ok_or_else(|| CommandError::Invalid(format!("'{key}' is not a model group")))?;
        Ok(Self {
            key: key.to_owned(),
            def,
        })
    }
}

impl Command for DeleteModelGroup {
    fn apply(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.key) {
            model::remove(world, &entity);
        }
    }

    fn invert(&self, world: &World) {
        let entity =
            model::find_by_name(world, &self.key).unwrap_or_else(|| model::spawn(world, &self.key));
        entity.entity_view(world).set(self.def.clone());
    }
}

/// Exact group membership change paired with `DeleteEntity` for a member.
pub(crate) struct MemberDrop {
    key: String,
    before: ModelGroupDef,
    after: ModelGroupDef,
}

impl MemberDrop {
    pub(crate) fn of(world: &World, member: &str) -> Option<Self> {
        let (key, before) = model_group::group_of_model(world, member)?;
        let after = ModelGroupDef {
            members: before
                .members
                .iter()
                .filter(|name| *name != member)
                .cloned()
                .collect(),
            ..before.clone()
        };
        Some(Self { key, before, after })
    }

    pub(crate) fn write(&self, world: &World, forward: bool) {
        if let Some(entity) = model::find_by_name(world, &self.key) {
            entity.entity_view(world).set(if forward {
                self.after.clone()
            } else {
                self.before.clone()
            });
        }
    }
}
