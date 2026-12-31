//! #5860: the two GUI deletes (Delete Selected, delete by name). Each
//! builds its command through `DeleteEntity::unreferenced`, the check that
//! the MCP `delete_model` runs: a model that an operation or a from-model
//! stock still uses stays, and the status line names that user.
//! Provenance: our own code over our own command layer; no vendor material.

use camcraft_app::commands::DeleteEntity;
use camcraft_app::commands::delete_entity::{last_part_loss, user_of};

use crate::state::{ErrorScope, State};

#[cfg(test)]
#[path = "state_delete_tests.rs"]
mod tests;

impl State {
    /// Delete each selected entity, one undo step for each. A refused one
    /// stays: the status line names its user, and the reason with the way
    /// out is the "Delete" row of the Issues card.
    pub(crate) fn delete_selected_entities(&mut self) {
        self.delete_things(&self.selected_names());
    }

    pub(crate) fn delete_things(&mut self, names: &[String]) {
        let mut done: Vec<String> = Vec::new();
        let mut kept = None;
        let mut lost = None;
        for name in names.iter().cloned() {
            let loss = last_part_loss(&self.world, &name);
            match DeleteEntity::unreferenced(&self.world, &name) {
                Ok(command) => {
                    self.execute_delete(command);
                    done.push(name);
                    if loss.is_some() {
                        lost = loss;
                    }
                }
                Err(err) => {
                    let word = match user_of(&self.world, &name) {
                        Some(user) => format!("{name} is used by {user}: not deleted"),
                        None => "delete failed".to_owned(),
                    };
                    kept = Some((word, err.to_string()));
                }
            }
        }
        if !done.is_empty() {
            self.doc_version += 1;
            self.drop_gone_picks();
            *self.status = match lost {
                Some(line) => format!("deleted {}: {line}", done.join(", ")),
                None => format!("deleted {}", done.join(", ")),
            };
        }
        match kept {
            Some((word, reason)) => self.fail("Delete", &word, reason),
            None if !done.is_empty() => self.clear_reason("Delete"),
            None => {}
        }
    }

    /// Delete the entity named `name` (a Browser or page action), or refuse
    /// with the command's own words on the status line.
    pub(crate) fn delete_by_name(&mut self, name: &str) {
        let loss = last_part_loss(&self.world, name);
        match DeleteEntity::unreferenced(&self.world, name) {
            Ok(command) => {
                self.execute_delete(command);
                self.doc_version += 1;
                *self.status = match loss {
                    Some(line) => format!("deleted {name}: {line}"),
                    None => format!("deleted {name}"),
                };
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("delete failed: {err}")),
        }
    }
}
