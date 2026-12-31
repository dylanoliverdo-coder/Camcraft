//! The window's selection (#6894): `State` owns a session
//! [`camcraft_app::selection::Selection`]; the document world carries no
//! selection tag. A change is view state - no history step, no dirty flag.
//! Provenance: CamCraft's own command and view-state laws; no outside source.

use camcraft_app::commands::SelectEntity;
use camcraft_app::model;

use crate::state::State;

impl State {
    /// Select the entity named `name`, or clear with `None`. A name that is
    /// not in the document clears the selection.
    pub(crate) fn select(&mut self, name: Option<&str>) {
        SelectEntity::new(name).select(&self.world, &mut self.selection);
        self.selection_version = self.selection_version.wrapping_add(1);
    }

    /// Names of the selected entities that the document still has.
    #[must_use]
    pub fn selected_names(&self) -> Vec<String> {
        self.selection.names(&self.world)
    }

    /// Name of the selected entity if it is an operation (single selection
    /// in practice; the first one wins).
    #[must_use]
    pub fn selected_operation(&self) -> Option<String> {
        self.selected_names().into_iter().find(|name| {
            model::find_by_name(&self.world, name)
                .is_some_and(|e| model::is_operation(&self.world, &e))
        })
    }

    #[must_use]
    pub fn has_selection(&self) -> bool {
        !self.selection.is_empty(&self.world)
    }

    /// Drop picks whose entity the last document change removed (a delete,
    /// an undo of a create), so no later read names a gone entity.
    pub(crate) fn drop_gone_picks(&mut self) {
        let before = self.selection.clone();
        self.selection.retain_live(&self.world);
        if self.selection != before {
            self.selection_version = self.selection_version.wrapping_add(1);
        }
    }
}

#[cfg(test)]
#[path = "state_selection_tests.rs"]
mod tests;
