//! Pending operation edits travel with the history step that deletes them.
//! Provenance: our own operation page and history model.

use camcraft_app::{commands::Command, model};

use crate::state::{OpUi, State, UiTarget};

impl State {
    /// A delete can come from the page, the browser or a selected entity.
    pub(crate) fn execute_delete(&mut self, command: impl Command + 'static) {
        let pending = self.pending_delete_draft();
        self.history.execute(&self.world, command);
        self.keep_deleted_draft(pending);
    }

    /// The operation that the draft was read from. Another one that was made
    /// under the name of a deleted one is not it: the old edits do not land.
    pub(super) fn entity_of_draft(&self, draft: &OpUi) -> Option<flecs_ecs::prelude::Entity> {
        let found = model::find_by_name(&self.world, &draft.name)?;
        draft.entity.is_none_or(|e| e == found).then_some(found)
    }

    pub(crate) fn pending_delete_draft(&self) -> Option<OpUi> {
        self.has_page_edits().then(|| self.op_ui.clone())
    }

    /// Keep a draft only if this step actually removed its operation. Redo
    /// uses the current draft, so a newer edit or discard is respected.
    pub(crate) fn keep_deleted_draft(&mut self, draft: Option<OpUi>) {
        if let Some(draft) = draft
            && model::find_by_name(&self.world, &draft.name).is_none()
            && let Some(id) = self.history.top_id()
        {
            self.op_page.deleted.insert(id, draft);
            self.op_ui.base = None;
        }
        if !self.history.can_redo() && !self.op_page.deleted.is_empty() {
            let entries = self.history.done_entry_ids();
            self.op_page.deleted.retain(|id, _| entries.contains(id));
        }
    }

    /// Reopening the restored page would leave the current one. An invalid
    /// edit must be refused before the delete is undone, so neither draft
    /// gets lost on that page change.
    pub(crate) fn can_restore_deleted_draft(&mut self, id: Option<u64>) -> bool {
        let restores_another = id.and_then(|id| self.op_page.deleted.get(&id))
            .is_some_and(|draft| draft.name != self.op_ui.name);
        if !restores_another || !self.has_page_edits() {
            return true;
        }
        let mut draft = self.op_ui.clone();
        let Some((edit, _)) = self.edit_of_draft(&mut draft) else { return true };
        if let Err(why) = camcraft_app::commands::EditOperationPage::new(&self.world, &draft.name, &edit) {
            self.refuse_page("undo", draft, &edit, &why);
            return false;
        }
        true
    }

    /// The inverse of that exact delete restores the live operation first.
    /// Reopen its page with the pending fields over that restored operation.
    pub(crate) fn restore_deleted_draft(&mut self, id: Option<u64>) -> bool {
        let Some(mut draft) = id.and_then(|id| self.op_page.deleted.remove(&id)) else { return false };
        let name = draft.name.clone();
        let Some(entity) = model::find_by_name(&self.world, &name) else { return false };
        self.land_on(UiTarget::Operation(name.clone()));
        self.park_left_page();
        draft.entity = Some(entity);
        draft.picks = Default::default();
        draft.start_exit_pick = None;
        self.op_ui = draft;
        self.op_synced = (String::new(), self.doc_version);
        self.sync_ops_ui();
        true
    }
}
