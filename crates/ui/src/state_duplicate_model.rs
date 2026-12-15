//! Browser Duplicate model dispatch (#5127): the app command changes the
//! document once; selection and Model Properties remain ephemeral view
//! state. Provenance: CamCraft's own command and UI state laws.

use camcraft_app::commands::{DuplicateModel, History, SelectEntity};

use super::{LayoutRequest, Panel, State, UiTarget};

impl State {
    pub(crate) fn run_duplicate_model(&mut self, source: &str) {
        match DuplicateModel::new(&self.world, source, None) {
            Ok(command) => {
                let copy = command.name().to_string();
                self.history.execute(&self.world, command);
                History::execute_ephemeral(
                    &self.world,
                    SelectEntity::new(&self.world, Some(&copy)),
                );
                self.selection_version = self.selection_version.wrapping_add(1);
                self.hidden_models.retain(|name| name != &copy);
                crate::actions::target(self, UiTarget::Model(copy.clone()));
                self.layout_request = Some(LayoutRequest::Show(Panel::Properties));
                self.doc_version += 1;
                *self.status = format!("duplicated model {source} as {copy}");
            }
            Err(error) => self.refuse(
                super::ErrorScope::Setup,
                format!("model not duplicated: {error}"),
            ),
        }
    }
}
