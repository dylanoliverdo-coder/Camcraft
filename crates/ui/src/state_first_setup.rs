//! A new document in the window has a real setup from its first second
//! (flow slice 5): `Setup1`, on the user's default machine. It is the state
//! that the document starts in, not an edit: no undo step, no unsaved
//! change.
//!
//! A saved project that names no setup stays as it was saved: its one stock
//! and its one work zero are its setup (`camcraft_app::setup`, the
//! implicit-setup law), and it posts the same bytes. Some posts write the
//! name of a setup in the program, so to give it one would change the
//! program. MCP, the CLI and scripts are not touched.
//!
//! Provenance: our own document law; no vendor material.

use camcraft_app::commands::{CreateSetup, DeleteSetup, ImportModel};
use camcraft_app::{setup, setup_mount, stock_proposal};

use crate::state::{ErrorScope, SetupPage, State, UiTarget};

impl State {
    /// The first setup of the blank document that File > New shows
    /// (`new_document`), and the status line that says it.
    pub(crate) fn start_new_document(&mut self) {
        self.start_with_setup();
        let refused = self.status.contains("See Issues");
        *self.status = match (setup::first(&self.world), refused) {
            (Some(name), true) => format!("new document - {name} has no machine. See Issues."),
            (Some(name), false) => match setup_mount::machine_of(&self.world, Some(&name)) {
                (path, None) if path.is_empty() => format!("new document - {name}, no machine yet"),
                machine => format!("new document - {name} on {}", setup_mount::machine_label(&machine)),
            },
            (None, _) => String::from("new document"),
        };
    }

    /// Give a blank document its first setup, on the default machine of the
    /// user when there is one (`create_setup`: a default that cannot be used
    /// is an Issues row, and the setup has no machine).
    pub(crate) fn start_with_setup(&mut self) {
        if !setup::names(&self.world).is_empty() || !self.history.is_empty() {
            return;
        }
        self.create_setup(None, None);
        // D38: a new project counts in the unit of the preferences.
        if self.session_prefs.library.new_project_inch {
            self.run(crate::state::CommandKind::SetUnits(camcraft_app::units::Unit::Inches));
        }
        self.history.clear();
        self.setups_ui.started = Some(self.history.identity());
    }

    /// [`Self::start_with_setup`] of the document that the window opens with:
    /// the status line keeps what the start said (the theme folder), except
    /// for a default machine that was refused.
    pub(crate) fn start_with_setup_quietly(&mut self) {
        let said = self.status.to_string();
        self.start_with_setup();
        if !self.status.contains("See Issues") {
            *self.status = said;
        }
    }

    /// "New setup": one more setup, with the stock and the work zero of the
    /// active one when `carry` is on. A project that names no setup has one
    /// all the same: it gets its name first (`CreateSetup`'s
    /// materialization, no default machine), in the same undo step.
    pub(crate) fn add_setup(&mut self, carry: bool) {
        self.add_setup_on(carry, None);
    }

    /// "New setup with this stock and work zero" of the setup `on`: it becomes active and the
    /// copy is made, in ONE step (a refused copy changes nothing, and one undo takes both back).
    pub(crate) fn add_setup_from(&mut self, on: &str) {
        self.add_setup_on(true, Some(on));
    }

    fn add_setup_on(&mut self, carry: bool, on: Option<&str>) {
        // Text that is typed and not placed is a draft of the page, as the edits of an operation
        // page are, but it cannot be applied by itself: the setup waits, and says why. Never a
        // silent loss of what was typed (#9962).
        if self.sketch_ui.text.as_ref().is_some_and(|d| !d.options.text.trim().is_empty() || d.edits.is_some()) {
            return self.refuse(ErrorScope::Setup, "setup not created: the text on this page is not placed yet - place it or close it first".into());
        }
        let unnamed = setup::names(&self.world).is_empty();
        self.history.begin_group("New setup");
        if let Some(on) = on.filter(|on| setup::active(&self.world).as_deref() != Some(*on)) {
            match camcraft_app::commands::ActivateSetup::new(&self.world, Some(on)) {
                Ok(activate) => self.history.execute(&self.world, activate),
                Err(err) => {
                    self.history.rollback_group(&self.world);
                    return self.refuse(ErrorScope::Setup, format!("setup not created: {err}"));
                }
            }
        }
        if setup::names(&self.world).is_empty() {
            match CreateSetup::new(&self.world, None, None) {
                Ok(first) => self.history.execute(&self.world, first),
                Err(err) => {
                    self.history.rollback_group(&self.world);
                    return self.refuse(ErrorScope::Setup, format!("setup not created: {err}"));
                }
            }
        }
        let from = setup::active(&self.world).filter(|_| carry);
        let had = setup::names(&self.world).len();
        let said = self.status.to_string();
        self.create_setup(None, from.as_deref());
        if setup::names(&self.world).len() <= had {
            // Refused: nothing of this step stays (not the activation either), and the word
            // of the refusal stays on the status line.
            let word = std::mem::replace(&mut *self.status, said);
            self.history.rollback_group(&self.world);
            self.doc_version += 1;
            *self.status = word;
            return;
        }
        self.history.commit_group();
        self.doc_version += 1;
        if let Some(first) = setup::first(&self.world).filter(|_| unnamed) {
            self.adopt_unnamed_owners(&first);
        }
        // The page of the new setup opens from any page, the way a click on the setup does
        // (`show`: a typed number ends first, and the edits of the page that is left are
        // applied), and Properties comes to the front, which may hold another tab.
        if let Some(new) = setup::active(&self.world) {
            self.show(UiTarget::SetupNode(new, SetupPage::Settings));
            self.layout_request = Some(crate::state::LayoutRequest::Show(crate::state::Panel::Properties));
        }
    }

    /// The word for a fixture dialog that a change of document ends (the same words as the sweep
    /// of `library_menu::close_gone_owners`): its draft is dropped, never silently. `None`: no dialog.
    pub(crate) fn dialog_dropped_note(&self) -> Option<String> {
        let d = self.fixture_lib.as_ref()?;
        let of = if d.setup().is_empty() { "the unnamed setup" } else { d.setup() };
        Some(format!("Fixtures: the window of {of} closed, the document changed - its draft is dropped"))
    }

    /// Add `note` (of [`Self::dialog_dropped_note`], taken before the change) to the status that
    /// the step wrote.
    pub(crate) fn add_dropped_note(&mut self, note: Option<String>) {
        if let Some(note) = note {
            let said = self.status.to_string();
            *self.status = format!("{said}; {note}");
        }
    }

    /// A document that names setups has no unnamed one: what stood open for the unnamed setup
    /// (`""`, `None`) belongs to `first` from now on, never to the setup that is active (the owner
    /// rule, #9962). Run by the Setup step and, for each other way that a first setup appears
    /// (redo, an agent), by the sweep of each frame.
    pub(crate) fn adopt_unnamed_owners(&mut self, first: &str) {
        for owner in [&mut self.machines_pane.window, &mut self.post_window] {
            if let Some(o) = owner.as_mut().filter(|o| o.is_empty()) {
                *o = first.to_owned();
            }
        }
        if let Some(editor) = self.machine_editor.as_mut().filter(|e| e.setup.is_none()) {
            editor.setup = Some(first.to_owned());
        }
        if let Some(d) = self.fixture_lib.as_mut().filter(|d| d.setup().is_empty()) {
            *d.setup_mut() = first.to_owned();
        }
    }

    /// Land the import `command`, and put a proposed stock around the first
    /// model of a new job (`stock_proposal`), in the same undo step. Returns
    /// what the status line says about it.
    pub(crate) fn import_with_stock(&mut self, command: ImportModel, first: bool) -> &'static str {
        self.history.begin_group("Import model");
        self.history.execute(&self.world, command);
        // A project that names no setup keeps its shape: nothing is added to it.
        let new_job = first && setup::active(&self.world).is_some();
        let proposal = new_job.then(|| stock_proposal::propose(&self.world, self.stock_ui.fit_margin)).flatten();
        let proposed = proposal.is_some();
        if let Some(stock) = proposal {
            self.history.execute(&self.world, stock);
            self.history.commit_group();
        } else {
            self.history.cancel_group(); // the import alone is its own step
        }
        self.doc_version += 1;
        if proposed { " - stock proposed around the model" } else { "" }
    }

    /// Delete the setup `name` as one undo step, or say why not.
    pub(crate) fn delete_setup_named(&mut self, name: &str) {
        if let Some(why) = self.only_setup_refusal(name) {
            return self.refuse(ErrorScope::Setup, format!("setup not deleted: {why}"));
        }
        match DeleteSetup::new(&self.world, name) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = format!("deleted setup {name}");
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("setup not deleted: {err}")),
        }
    }

    /// Why `name` cannot be deleted: it is the one setup of the document, and
    /// something of the document would go with it. An older project, whose
    /// setup only names what the document has, goes back to the unnamed one.
    pub(crate) fn only_setup_refusal(&self, name: &str) -> Option<String> {
        if setup::names(&self.world) != [name] {
            return None;
        }
        let lost = camcraft_app::commands::setup_delete::only_setup_holds(&self.world, name);
        (!lost.is_empty()).then(|| format!("{name} is the only setup, and {} would go with it", lost.join(" and ")))
    }
}

#[cfg(test)]
#[path = "state_first_setup_tests.rs"]
mod tests;
