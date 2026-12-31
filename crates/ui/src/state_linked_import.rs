//! GUI landing for one parsed file linked to one or more models (#5127).
//! Provenance: CamCraft's own app command and UI status laws.

use std::path::Path;

use camcraft_app::commands::{CommandError, ImportModel, LinkedModelUpdate};
use camcraft_app::model;

use super::{State, timed_import_status};

impl State {
    pub(super) fn finish_linked_import(
        &mut self,
        command: &ImportModel,
        path: &Path,
        secs: f64,
        changed: &str,
    ) -> Result<bool, CommandError> {
        let Some(plan) =
            LinkedModelUpdate::new(&self.world, command, path, self.project_path.as_deref())?
        else {
            return Ok(false);
        };
        let names = plan.names().to_vec();
        let summary = plan.summary();
        self.history.execute(&self.world, plan.into_command());
        self.doc_version += 1;
        self.note_recent_model(Some(path));
        let verb = if let [name] = names.as_slice() {
            format!("updated {name}")
        } else {
            format!("updated linked models {}", names.join(", "))
        };
        *self.status = if summary.is_empty() {
            format!("{}{changed}", timed_import_status(secs, &verb, ""))
        } else {
            format!(
                "{}{changed}",
                timed_import_status(secs, &verb, &format!(" ({summary})"))
            )
        };
        for name in names {
            if let Some((entity, chord)) =
                model::find_by_name(&self.world, &name).and_then(|entity| {
                    camcraft_app::model_fidelity::chord_of(&self.world, &entity)
                        .map(|chord| (entity, chord))
                })
            {
                let said = camcraft_app::mesh_open::summary(&self.world, &entity, chord);
                *self.status = format!("{} - {said}", self.status);
            }
        }
        Ok(true)
    }
}
