//! Shared operation naming and application of saved cut recipes.
//! Provenance: our own UI adapter for CamCraft's ApplyCutRecipe command.

use camcraft_app::commands::ApplyCutRecipe;
use camcraft_app::cut_recipe::CutRecipe;
use camcraft_app::model;
use camcraft_app::operation::SrcRef;

use super::{ErrorScope, State};

impl State {
    /// The first free `<label><n>` name, by the same door as each fresh
    /// name (`model::name_is_free`: entities, model groups and shared
    /// geometry). `None` only when no serial is free: the caller refuses
    /// and never reuses a taken name.
    pub(crate) fn next_operation_name(&self, label: &str) -> Option<String> {
        (1..=u32::MAX)
            .map(|serial| format!("{label}{serial}"))
            .find(|candidate| model::name_is_free(&self.world, candidate))
    }

    pub(super) fn apply_cut_recipe(&mut self, recipe: &CutRecipe, src: SrcRef) {
        let label = recipe.params.kind().info().label;
        let Some(name) = self.next_operation_name(label) else {
            self.refuse(ErrorScope::Operation, format!("cannot apply cut recipe '{}': no free name for {label}", recipe.name));
            return;
        };
        match ApplyCutRecipe::new(&self.world, recipe, &name, src) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = format!("operation {name} created from cut recipe '{}'", recipe.name);
            }
            Err(err) => self.refuse(ErrorScope::Operation, err.to_string()),
        }
    }
}
