//! Paste of a copied operation under a free name: the name skips each
//! document name, model group labels included (#4596), and each operation label.
//! Provenance: our own Browser copy/paste law; no vendor material consulted.

use camcraft_app::model;

use super::{CommandKind, State};

impl State {
    pub(crate) fn paste_operation(&mut self) {
        let Some(clip) = self.operation_clipboard.clone() else {
            *self.status = String::from("nothing to paste: copy an operation first");
            return;
        };
        let base = format!("{} Copy", clip.label);
        let mut suffix = 1usize;
        let name = loop {
            let candidate = if suffix == 1 { base.clone() } else { format!("{base} {suffix}") };
            let taken = !model::name_is_free(&self.world, &candidate)
                || camcraft_app::setup::operation_order(&self.world)
                    .into_iter()
                    .any(|(key, entity)| model::operation_label(&self.world, &key, &entity) == candidate);
            if !taken {
                break candidate;
            }
            let Some(next) = suffix.checked_add(1) else {
                *self.status = String::from("paste failed: too many copies of this operation");
                return;
            };
            suffix = next;
        };
        self.pending.push_back(CommandKind::PasteOperation { name, operation: clip.operation, needs_review: clip.needs_review });
    }
}
