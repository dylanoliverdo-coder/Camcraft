//! The names that the rows of the operation list show (#8984). A row is an
//! operation, a pattern folder or a Pause / Home entry. It shows its label,
//! or its key when it has no label. No two rows show one name, and no label
//! is the key of another row: a call by name must reach one row only.
//!
//! [`is_free`] is the door for the key of each new row, and [`is_taken`] is
//! the rule that a rename reads. The project load has the same rule for the
//! rows of a file (`project::row_labels`).
//!
//! Provenance: our own document model.

use flecs_ecs::prelude::World;

use crate::{model, program_entry};

/// Does a row other than `except` have `name` as its key or its label?
#[must_use]
pub fn is_taken(world: &World, name: &str, except: Option<&str>) -> bool {
    model::named_entities(world).into_iter().any(|(key, e)| {
        except != Some(key.as_str())
            && program_entry::is_sequenced(world, &e)
            && (key == name || model::operation_label(world, &key, &e) == name)
    })
}

/// Can a new row take `name` as its key? The key must be free among all
/// entities (`model::name_is_free`), and no row can show it already. A tool
/// or a model does not use this door: it is not a row, so it can have the
/// name that an operation shows.
#[must_use]
pub fn is_free(world: &World, name: &str) -> bool {
    model::name_is_free(world, name) && !is_taken(world, name, None)
}
