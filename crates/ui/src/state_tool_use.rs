//! Flow v2 slice 38 (#7636): the tool library opened for an operation. The
//! window's primary is "Use for <operation>": it adds the picked tool when the
//! document lacks it, and puts it on the operation. For an open operation page
//! the tool goes into the page's draft (flow v2 10.1); for an operation button
//! that found no tool that fits, the tool and the new operation are one undo
//! step. A refusal keeps the window open and leaves nothing behind.
//! Provenance: our own view state over our own commands; no HSMWorks material
//! involved.

use camcraft_app::operation::KindInfo;
use camcraft_app::{model, operation};

use super::{CommandKind, ErrorScope, State, ToolSource};

/// What the tool library was opened for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToolUse {
    /// The operation of the open page, by name.
    Operation(String),
    /// A new operation of this kind (its place in `KindInfo::ALL`).
    New(usize),
}

/// What the refused edits of the open page stop.
const NOT_ADDED: &str = "operation not added";

impl State {
    /// A separate copy carries the exact entry of the user's own library,
    /// with its holder, drawn cutter and component stack. It lands as "Add to
    /// document" lands it: held to the machine, with parts of its own.
    pub(super) fn add_library_copy(&mut self, copy: camcraft_app::tool_library::LibraryTool) {
        if !model::name_is_free(&self.world, &copy.name) {
            self.refuse(ErrorScope::Tool, format!("{} is already in the document. Choose the tool again.", copy.name));
            return;
        }
        self.land_own_tool(copy);
    }

    /// Choose a tool for `to` in the library. A window that is open with edits
    /// is left as by each other way out: they are applied, or the window stays
    /// and says why (`tool_library_dialog::leave`).
    ///
    /// A new operation leaves the open operation page, so the edits of that page
    /// go in first; no library opens while the document refuses them.
    pub(crate) fn choose_tool_for(&mut self, to: ToolUse) {
        if matches!(to, ToolUse::New(_)) && !self.flush_open_page(NOT_ADDED) {
            return;
        }
        crate::egui_app::tool_library_dialog::leave::choose(self, to);
    }

    /// Open the tool library on its Library page for `to`, with the check
    /// "Fits" on and the cursor in the search field.
    pub(crate) fn open_library_for(&mut self, to: ToolUse) {
        self.close_tool_library();
        self.open_tool_library();
        self.close_tool_in_library();
        self.tool_search.clear();
        if let Some(v) = self.tool_library.as_mut() {
            v.source = ToolSource::Catalog;
            v.shelf.fits = true;
            v.shelf.library.browse.focus = true;
            v.target = Some(to);
        }
    }

    /// The kind of the operation that the tool library is open for, and its
    /// name on the screen.
    pub(crate) fn tool_use(&self) -> Option<(&'static KindInfo, String)> {
        match self.tool_library.as_ref()?.target.as_ref()? {
            ToolUse::New(kind) => KindInfo::ALL.get(*kind).map(|k| (k, format!("a new {}", k.label))),
            ToolUse::Operation(name) => {
                let e = model::find_by_name(&self.world, name)?;
                let op = model::operation_of(&self.world, &e)?;
                Some((op.params.kind().info(), model::operation_label(&self.world, name, &e)))
            }
        }
    }

    /// How deep the operation that the library is open for cuts, mm. `None`
    /// when a height has no answer yet.
    pub(crate) fn tool_use_depth(&self) -> Option<f64> {
        let ToolUse::Operation(name) = self.tool_library.as_ref()?.target.as_ref()? else { return None };
        let op = model::find_by_name(&self.world, name).and_then(|e| model::operation_of(&self.world, &e))?;
        let op = self.drafted_operation(name, op);
        let h = operation::resolve_params(&self.world, op.setup.as_deref(), Some(&op.src), &op.params).ok()?;
        let depth = h.top.or(h.face_top)? - h.bottom?;
        (depth.is_finite() && depth > 0.0).then_some(depth)
    }

    /// The command handler of [`CommandKind::UseTool`].
    pub(crate) fn run_use_tool(&mut self, at: u64, to: &ToolUse, tool: &str, add: Option<CommandKind>) {
        if at != self.doc_version {
            self.refuse(ErrorScope::Tool, "The document changed. Choose the tool again.".to_owned());
            return;
        }
        let done = match to {
            ToolUse::Operation(name) => self.use_tool_on_page(name, tool, add),
            ToolUse::New(kind) => self.use_tool_for_new(*kind, tool, add),
        };
        if done {
            self.close_tool_library();
        }
    }

    fn use_tool_on_page(&mut self, name: &str, tool: &str, add: Option<CommandKind>) -> bool {
        if self.open_operation() != Some(name) {
            self.refuse(ErrorScope::Tool, format!("the page of {name} is not open: open the operation, then choose its tool"));
            return false;
        }
        if !self.land_tool(tool, add) {
            return false;
        }
        self.put_tool_in_draft(tool);
        true
    }

    /// The tool and the operation, as one undo step or not at all. An edit that
    /// was made on the open page beside the library is the step before it; while
    /// it is refused nothing is added, and the page and the window say why.
    fn use_tool_for_new(&mut self, kind: usize, tool: &str, add: Option<CommandKind>) -> bool {
        if !self.flush_open_page(NOT_ADDED) {
            let why = self.status.to_string();
            if let Some(v) = self.tool_library.as_mut() {
                v.shelf.note = Some(why);
            }
            return false;
        }
        let label = KindInfo::ALL.get(kind).map_or("Operation", |k| k.label);
        let subject = self.keep_subject();
        self.history.begin_group(format!("add {label} with {tool}"));
        let mut done = self.land_tool(tool, add);
        if done {
            let from = self.pending.len();
            crate::actions::add_operation_with(self, kind, tool);
            let queued: Vec<CommandKind> = self.pending.drain(from..).collect();
            done = !queued.is_empty();
            for command in queued {
                self.run_action(command);
                if self.feedback.is_some() {
                    done = false;
                    break;
                }
            }
        }
        if done {
            self.history.commit_group();
        } else {
            self.history.rollback_group(&self.world);
            self.doc_version += 1;
            self.put_subject_back(subject);
            // The window is where the user is: the reason of the operation is
            // said there, not on the page that did not open.
            if let Some((_, why)) = self.feedback.take() {
                self.refuse(ErrorScope::Tool, why);
            }
        }
        done
    }

    /// Whether the document has `tool`, after `add` ran.
    fn land_tool(&mut self, tool: &str, add: Option<CommandKind>) -> bool {
        if let Some(add) = add {
            self.run_action(add);
        }
        self.feedback.is_none() && model::find_by_name(&self.world, tool).is_some_and(|e| model::is_tool(&self.world, &e))
    }
}
