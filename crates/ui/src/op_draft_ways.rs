//! The ways off an operation page (`op_draft`): Close, and Copy, which takes
//! what the page shows; the line that says what was applied.
//! Provenance: our own page law; no vendor material.

use camcraft_app::model;

use crate::state::{CommandKind, OperationClipboard, State, UiTarget};

impl State {
    /// The operation whose page is open. `op_ui` alone does not say it: after
    /// its page was left it stays as the last mirror of its operation, for the
    /// view.
    pub(crate) fn open_operation(&self) -> Option<&str> {
        let name = self.op_ui.name.as_str();
        (!name.is_empty() && matches!(self.pane_target(), UiTarget::Operation(open) if open == name)).then_some(name)
    }

    /// The name that a click in the view edits; empty without an open page.
    pub(crate) fn picked_operation(&self) -> String {
        self.open_operation().unwrap_or_default().to_owned()
    }

    /// Behind another page the mirror follows the document too: an undo there
    /// must not leave the old values to its readers.
    pub(crate) fn mirror_left_page(&mut self) {
        let name = self.op_ui.name.clone();
        // Edits on their way into the document land in the mirror by themselves.
        let lands = |c: &CommandKind| matches!(c, CommandKind::EditOperationPage { name: n, .. } if *n == name);
        if name.is_empty() || self.has_page_edits() || self.op_page.left.iter().any(|d| d.name == name) || self.pending.iter().any(lands) {
            return;
        }
        let found = model::find_by_name(&self.world, &name);
        match found.as_ref().and_then(|e| model::operation_of(&self.world, e)) {
            Some(op) => {
                self.op_ui.base = None;
                self.mirror_operation(&name, &op);
                self.op_ui.entity = found;
            }
            None => self.op_ui.base = None,
        }
    }

    /// Dismiss the current properties page without changing the document.
    /// Clear selection so pane_target cannot reopen a selected operation.
    pub(crate) fn close_property_editor(&mut self) {
        self.land_on(UiTarget::None);
        // The edits of an operation page are applied, not dropped. A selected
        // operation would still be the page here: the draft knows its own.
        if self.has_page_edits() {
            self.op_page.left.push(self.op_ui.clone());
        }
        self.op_ui.name.clear();
        self.op_ui.base = None;
        self.op_synced = (String::new(), self.doc_version);
        self.boundary_pick = None;
        self.boundary_view.shown = false;
        crate::start_exit_pick::disarm(self);
        crate::hole_pick::disarm(self);
        self.op_ui.picks = Default::default();
        self.rename_draft = None;
        self.close_model_group_editors();
    }

    pub(crate) fn close_operation_editor(&mut self, name: &str) {
        self.close_property_editor();
        *self.status = format!("closed operation {name}");
    }

    pub(crate) fn copy_operation(&mut self, name: &str) {
        // The copy is what the page shows.
        if self.op_ui.name == name && !self.flush_open_page("not copied") {
            return;
        }
        let Some(entity) = model::find_by_name(&self.world, name) else {
            *self.status = format!("copy failed: operation '{name}' was not found");
            return;
        };
        let Some(operation) = model::stored_operation_of(&self.world, &entity) else {
            *self.status = format!("copy failed: '{name}' is not an operation");
            return;
        };
        let meta = model::operation_meta_of(&self.world, &entity);
        if meta.setup_work_offset_probe {
            *self.status = format!("copy refused: '{name}' is managed by Setup 'Probe work offset'");
            return;
        }
        let label = model::operation_label(&self.world, name, &entity);
        self.operation_clipboard = Some(OperationClipboard {
            places: camcraft_app::commands::turn_places::Places::copy(&self.world, &operation), label: label.clone(), operation,
            needs_review: meta.needs_review, open: camcraft_app::open_feeds::of(&self.world, &entity),
        });
        *self.status = format!("copied operation {label}");
    }

    /// At the end of a frame's commands: what was applied is said, also when a
    /// later command had a line of its own.
    pub(crate) fn say_applied_edits(&mut self) {
        if let Some(line) = self.op_page.dropped_places.take().filter(|line| !self.status.contains(line)) {
            *self.status = format!("{line} - {}", self.status.as_str());
        }
        let Some(note) = self.op_page.note.take() else { return };
        if self.feedback.is_none() && !self.status.contains(&note) {
            *self.status = format!("{note} - {}", self.status.as_str());
        }
    }

    /// The edits of the page of `name` go in before something is read from it;
    /// the words of a refusal stop the reader.
    pub(crate) fn flush_page_of(&mut self, name: &str, what: &str) -> Result<(), String> {
        if self.op_ui.name == name && !self.flush_open_page(what) {
            return Err(self.status.to_string());
        }
        Ok(())
    }

    /// Why the document refuses the edits of the open page, in the numbers of
    /// the page where its own sentence has others.
    pub(super) fn refusal_words(&self, name: &str, why: &camcraft_app::commands::CommandError) -> String {
        let live = model::find_by_name(&self.world, name).and_then(|e| model::operation_of(&self.world, &e));
        let words = crate::feedback::apply_refusal(live.as_ref().map(|op| &op.params), &self.op_ui.params)
            .or_else(|| crate::feedback::face_order(&self.world, live.as_ref()?.setup.as_deref(), &self.op_ui))
            .unwrap_or_else(|| why.to_string());
        words.trim_end_matches('.').to_owned()
    }

    /// The line of an applied edit. A speed that was held to the machine's
    /// maximum stays said after the apply, while it is the speed applied.
    pub(super) fn applied_line(&mut self, name: &str, n: usize, edit: &camcraft_app::commands::PageEdit) -> String {
        let line = format!("{}: {} applied", self.op_label(name), super::count(n));
        match self.op_page.speed_held.take() {
            Some((rpm, note)) if edit.spindle_rpm == Some(Some(rpm)) => format!("{line} - {note}"),
            _ => line,
        }
    }

    /// One edit of the document, from the page or the command queue: one
    /// undo step.
    pub(crate) fn execute_edit(&mut self, command: impl camcraft_app::commands::Command + 'static) {
        self.history.execute(&self.world, command);
        self.doc_version += 1;
    }
}
