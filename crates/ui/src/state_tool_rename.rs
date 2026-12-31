//! #4370: the tool library editor's Name field and the views that follow
//! a renamed tool. The typed name is a draft of the window
//! ([`RenameDraft`]); the footer's Apply lands it as one `RenameTool`.
//! A rename keeps the tool's entity, so each view that shows a tool by
//! name (the library editor, the Properties subject and its draft, the
//! tool shape window) follows that entity to its new name - after the
//! editor's Apply, an undo, a redo or an agent's `rename_tool` alike.
//! Provenance: our own view state over the `RenameTool` command; no
//! HSMWorks material involved.

use camcraft_app::model;
pub(super) use flecs_ecs::prelude::Entity;

use super::{CommandKind, ErrorScope, State, UiTarget};

#[path = "state_tool_door.rs"]
mod door;

/// The new name typed for `tool` in the editor's Name field. It is not
/// applied until the footer's Apply.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RenameDraft {
    pub tool: String,
    pub text: String,
}

/// The tools (entity and name) that the views show before a command runs.
#[derive(Clone, Debug, Default)]
pub(crate) struct ToolViews {
    library: Option<(Entity, String)>,
    target: Option<(Entity, String)>,
    properties: Option<(Entity, String)>,
    shape: Option<(Entity, String)>,
}

impl State {
    /// The Name field's text for the open tool `name`: the typed draft,
    /// or the name itself.
    #[must_use]
    pub(crate) fn library_name_text(&self, name: &str) -> String {
        self.tool_library
            .as_ref()
            .and_then(|v| v.rename.as_ref())
            .filter(|r| r.tool == name)
            .map_or_else(|| name.to_owned(), |r| r.text.clone())
    }

    /// #4340: the editor's draft has edits that are not applied - its
    /// fields (`library_fields_changed`) or, #4370, a typed new name.
    /// Duplicate copies the applied tool, so the footer disables it while
    /// this holds (no edit is dropped silently).
    #[must_use]
    pub(crate) fn library_draft_changed(&self) -> bool {
        self.library_fields_changed() || self.library_rename().is_some()
    }

    /// Keep `text` as the typed new name of the open tool `name`.
    pub(crate) fn set_library_name_text(&mut self, name: &str, text: String) {
        if let Some(view) = self.tool_library.as_mut() {
            view.rename = Some(RenameDraft { tool: name.to_owned(), text });
        }
    }

    /// The rename that the editor's Apply lands: `(old, new)` when the
    /// typed name of the open tool differs from its name. An empty name is
    /// a rename too: `RenameTool` refuses it by name.
    #[must_use]
    pub(crate) fn library_rename(&self) -> Option<(String, String)> {
        let view = self.tool_library.as_ref()?;
        let open = view.open_tool()?;
        let draft = view.rename.as_ref().filter(|r| r.tool == open)?;
        let to = draft.text.trim();
        (to != open).then(|| (open.to_owned(), to.to_owned()))
    }

    /// The command handler: validate now; a refusal is said on the Tool
    /// pane by name and the typed name stays for correction.
    pub(crate) fn run_rename_tool(&mut self, from: &str, to: &str) {
        match camcraft_app::commands::RenameTool::new(&self.world, from, to) {
            Ok(command) => {
                let (to, ops) = (command.to().to_owned(), command.operations().len());
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = format!("tool {from} renamed to {to} ({ops} operation(s) follow)");
            }
            Err(err) => self.refuse(ErrorScope::Tool, format!("tool not renamed: {err}")),
        }
    }

    /// Every draft of the editor as one undo step (#8275). The first refusal
    /// takes the earlier steps back, so no half of an edit lands, and each
    /// draft stays for correction.
    pub(crate) fn run_library_tool_apply(&mut self, name: &str, steps: Vec<CommandKind>) {
        let before = self.doc_version;
        let entity = model::find_by_name(&self.world, name);
        let was = entity.as_ref().and_then(|e| self.standing(e));
        // `run` ends an open group (the AI chat's rule): inside this one each
        // step runs without it, and the caller's `run` applies it once.
        self.history.begin_group(format!("edit tool {name}"));
        for step in steps {
            // The machine can go in the frame of the click (`leave::unavailable`).
            match &step {
                CommandKind::AddTool { tool, .. } if !crate::machine_modes::tool_kind_offered(&self.world, tool.kind) => {
                    self.refuse(ErrorScope::Tool, format!("tool not added: {}", crate::egui_app::tool_library_dialog::leave::UNAVAILABLE_TYPE));
                }
                CommandKind::SetToolHolder { name, entry, .. } if was.as_ref().is_some_and(|w| w.keeps_assumed(self, &step)) => {
                    let command = camcraft_app::commands::SetToolBody::assumed(&self.world, name, entry);
                    self.land_tool_holder(name, entry, command);
                }
                _ => self.run_action(step),
            }
            if self.feedback.is_some() {
                self.history.rollback_group(&self.world);
                self.keep_library_drafts(name, before);
                return;
            }
        }
        if let (Some(e), Some(was)) = (entity, was)
            && let Some(why) = self.holder_left_behind(name, &was, &e)
        {
            self.history.rollback_group(&self.world);
            self.keep_library_drafts(name, before);
            self.refuse(ErrorScope::Tool, why);
            return;
        }
        self.history.commit_group();
        if self.doc_version == before {
            self.read_library_form_again(name);
        }
    }

    /// Every step ran and the tool is as it was: the typed text says the same
    /// numbers (a helix of 30.0 for 30). The form is read again at a new
    /// version, so it holds no edit and the way out that asked for this goes on.
    fn read_library_form_again(&mut self, name: &str) {
        self.doc_version += 1;
        let now = self.doc_version;
        if let Some(e) = self.tool_library.as_mut().and_then(|v| v.editor.as_mut()).filter(|e| e.draft.name == name) {
            // An empty name never matches: the next draw reads the tool.
            e.synced = (String::new(), now);
        }
    }

    /// The document is as the drafts of `name` were read, at a new version:
    /// the next draw must not read them again.
    pub(super) fn keep_library_drafts(&mut self, name: &str, before: u64) {
        let now = self.doc_version;
        let Some(view) = self.tool_library.as_mut() else { return };
        if let Some(e) = view.editor.as_mut().filter(|e| e.synced == (name.to_owned(), before)) {
            e.synced.1 = now;
        }
        if let Some(d) = view.stack.as_mut().filter(|d| d.tool == name && d.synced == before) {
            d.synced = now;
        }
    }

    /// The open tool has the name `new` now: its drafts and the way out that
    /// the user asked for stay, under that name.
    fn rename_library_drafts(&mut self, new: &str) {
        let Some(view) = self.tool_library.as_mut() else { return };
        let Some(e) = view.editor.as_mut() else { return };
        // The form as it was read, under the new name (it is a Debug text).
        let (was, now) = (format!("name: {:?}", e.draft.name), format!("name: {new:?}"));
        e.applied = e.applied.take().map(|a| a.replacen(&was, &now, 1));
        let old = e.draft.name.clone();
        for name in [&mut e.draft.name, &mut e.synced.0, &mut e.holder.tool, &mut e.body.tool] {
            new.clone_into(name);
        }
        if let Some(d) = view.stack.as_mut() {
            new.clone_into(&mut d.tool);
        }
        view.tool_delete_ask = None;
        if view.shelf.document.selected.as_deref() == Some(old.as_str()) {
            view.shelf.document.selected = Some(new.to_owned());
            view.shelf.document.reveal = Some(new.to_owned());
        }
        // Another name that was typed and not applied gives way to this one.
        if let Some(r) = view.rename.take().filter(|r| ![new, old.as_str()].contains(&r.text.trim())) {
            *self.status = format!("{} - it replaced the typed name '{}'", *self.status, r.text.trim());
        }
    }

    /// The tool entities the views show now (only views that show a tool
    /// cost a lookup).
    pub(crate) fn tool_views(&self) -> ToolViews {
        let tool = |name: &str| {
            (!name.is_empty())
                .then(|| model::find_by_name(&self.world, name))
                .flatten()
                .filter(|e| model::is_tool(&self.world, e))
                .map(|e| (e, name.to_owned()))
        };
        let target = match &self.ui_target {
            UiTarget::Tool(name) => tool(name),
            _ => None,
        };
        ToolViews {
            library: self.tool_library.as_ref().and_then(|v| v.open_tool()).and_then(tool),
            target,
            properties: tool(&self.tool_ui.name),
            shape: self.tool_shape_editor.as_deref().and_then(tool),
        }
    }

    /// Each view that still shows a tool's old name follows the tool when
    /// its entity stayed a tool under a new name. A view that moved to
    /// another tool (Duplicate opens the copy) stays; a deleted tool is not
    /// followed: its view closes as before.
    pub(crate) fn follow_renamed_tools(&mut self, before: ToolViews) {
        let renamed = |seen: Option<(Entity, String)>, shown: Option<&str>| -> Option<String> {
            let (e, old) = seen?;
            if shown != Some(old.as_str()) {
                return None;
            }
            model::live_tool_name(&self.world, &e).filter(|now| *now != old)
        };
        let target = match &self.ui_target {
            UiTarget::Tool(old) => Some(old.as_str()),
            _ => None,
        };
        let library = renamed(before.library, self.tool_library.as_ref().and_then(|v| v.open_tool()));
        let target = renamed(before.target, target);
        let properties = renamed(before.properties, Some(self.tool_ui.name.as_str()));
        let shape = renamed(before.shape, self.tool_shape_editor.as_deref());
        if let Some(new) = library {
            self.rename_library_drafts(&new);
        }
        if let Some(new) = target {
            self.follow_tool_name(new);
        }
        if let Some(new) = properties {
            self.tool_ui.name = new;
        }
        if let Some(new) = shape {
            self.tool_shape_editor = Some(new);
        }
    }
}
