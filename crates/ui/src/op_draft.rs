//! The edits of an operation page (flow slice 19; design v1 2.6 and v2 10.1).
//! A page shows a draft of its operation. An edit stays in the draft until it
//! is applied, and no way out of the page drops it without a word:
//!
//! - Apply, Generate, Simulate, Post, Save, a click on another row, Close and
//!   the close of the document apply the edits, as one undo step.
//! - An edit that the document refuses keeps the user on the page, with the
//!   field marked. What the user asked for does not run.
//! - When the document changes under an open draft, the edits stay and each
//!   other field takes the new value.
//! - Esc drops the edits; Undo brings them back.
//!
//! Provenance: our own page law; the three-way merge is the textbook one.

use camcraft_app::commands::{CommandError, EditOperationPage, PageEdit, turn_places::Lost};
use camcraft_app::operation::{AreaControls, CoolantMode, OpParams, SrcRef};
use camcraft_app::{model, open_feeds::OpenFeeds, schema::Operation};

use crate::state::{CommandKind, ErrorScope, OpUi, State, UiTarget};

#[path = "op_draft_merge.rs"]
mod merge;
#[path = "op_draft_pose.rs"]
mod pose;
#[path = "op_draft_esc.rs"]
mod esc;
#[path = "op_draft_delete.rs"]
mod delete;
#[path = "op_draft_ways.rs"]
mod ways;
#[path = "op_draft_runs.rs"]
mod runs;
pub(crate) use runs::Mode;
pub(crate) use esc::NextEsc;
use esc::Discarded;
#[path = "op_draft_names.rs"]
mod names;
#[path = "op_draft_open.rs"] mod open;
#[path = "op_draft_hold.rs"]
mod hold;
pub(crate) use hold::{leaves_the_caret, needs_the_page};
pub(crate) use names::Mark; pub use open::Shown;

/// Fields edited on the operation page.
#[derive(Clone, Debug, PartialEq)]
pub struct Fields {
    pub tool: String,
    pub src: SrcRef,
    pub params: OpParams,
    pub area: AreaControls,
    pub coolant: CoolantMode,
    pub spindle_rpm: Option<f64>,
    /// The feeds of `params` that nobody gave: `params` has the stored numbers (`op_draft_open`).
    pub open: OpenFeeds,
    /// A pending place was dropped: an edit too, so no way out goes past it.
    pub lost: Lost,
}

impl Fields {
    /// The stored operation `op`, with the feeds `open` that nobody gave.
    #[must_use]
    pub fn of(op: &Operation, open: OpenFeeds) -> Self {
        Fields {
            tool: op.tool.clone(),
            src: op.src.clone(),
            params: op.params.clone(),
            area: op.area.clone(),
            coolant: op.coolant,
            spindle_rpm: op.spindle_rpm, lost: Lost::default(), open,
        }
    }

    #[must_use]
    pub fn of_draft(ui: &OpUi) -> Self {
        let (params, open) = ui.to_store();
        Fields {
            tool: ui.tool.clone(),
            src: ui.src(),
            params, open, area: ui.area.clone(),
            coolant: ui.coolant,
            spindle_rpm: ui.spindle_rpm, lost: ui.lost,
        }
    }

    /// What turns `from` into this one.
    fn edit_of(&self, from: &Fields) -> PageEdit {
        let tool = (self.tool != from.tool).then(|| self.tool.clone());
        let numbers = tool.is_some() || self.params != from.params || self.open != from.open;
        PageEdit {
            src: (self.src != from.src).then(|| self.src.clone()),
            // A new tool seeds its own feeds: the numbers of the page go with it.
            params: numbers.then(|| self.params.clone()), open: numbers.then_some(self.open),
            area: (self.area != from.area).then(|| self.area.clone()),
            coolant: (self.coolant != from.coolant).then_some(self.coolant),
            spindle_rpm: (self.spindle_rpm != from.spindle_rpm).then_some(self.spindle_rpm),
            // The same thing given again is the answer to a lost one.
            lost: self.lost.without(Lost::again(&from.params, &self.params)),
            tool, made_on: None,
        }
    }
}

/// A door of the window that waits for the typed number.
pub(crate) type HeldDoor = Box<dyn FnOnce(&mut State) + Send>;

/// What the operation page keeps from one frame to the next. View state: never
/// saved, never a command.
#[derive(Default)]
pub(crate) struct PageState {
    /// Pages that the user left with edits: the command queue applies them first.
    pub left: Vec<OpUi>,
    /// Edits that Esc dropped, for the next Undo.
    pub discarded: Option<Discarded>,
    pub speed_held: Option<(f64, String)>, // a speed held to the machine's maximum, and its note
    /// Unapplied fields held by the exact delete history entry.
    pub deleted: std::collections::HashMap<u64, OpUi>,
    /// Simulate or Deviate, waiting for the new paths of these operations.
    pub then: Option<(Vec<String>, Mode)>,
    pub from: Option<String>, // the operation that the waiting simulation starts at
    /// "Pocket big: 2 edits applied", until the frame's commands have run.
    pub note: Option<String>,
    pub dropped_places: Option<String>, // pending places that did not follow the part, until then too
    #[cfg(test)] pub late: usize, // doors that moved the part outside the commands
    /// The operation and the field that the document refused, until its page
    /// marks it.
    pub mark: Option<(String, Mark)>,
    /// A text field of the page has the keys, as the last frame drew it: a
    /// typed number is not in the draft yet.
    pub typing: bool,
    /// That field is one of the page, and not of a window over it.
    pub typing_here: bool,
    /// The next frame takes the keys from that field, so that its number gets
    /// to the draft before the command that waits for it.
    pub end_typing: bool,
    /// Doors of the window (a ribbon cell, a menu row, a click on another
    /// page) that were pressed while a number was typed: they run in the frame
    /// after the field gave its number to the draft.
    pub held: Vec<HeldDoor>,
    /// The row whose text is no number, while its refusal line stands.
    pub refused_text: Option<String>,
    /// "Discard edits" or Esc: the next frame takes the refusals of the page back.
    pub refusals_dropped: bool,
    /// The page of the last frame (`page_id`), and whether a press that waited
    /// for its field ran in that frame.
    pub page: String,
    pub given: bool,
    /// Calls of an agent that wait for that number too.
    pub held_calls: Vec<(camcraft_app::mcp::Request, bool)>,
    /// The page drew this frame, so Esc is its key.
    pub drawn: bool,
    /// What takes the next Esc in place of the page, as the last frame saw it:
    /// "closes the open window first".
    pub esc_above: Option<&'static str>,
}

fn op_of(state: &State, name: &str) -> Option<Operation> {
    model::find_by_name(&state.world, name).filter(|_| !name.is_empty()).and_then(|e| model::operation_of(&state.world, &e))
}

/// "2 edits", "1 edit".
fn count(n: usize) -> String {
    if n == 1 { "1 edit".to_owned() } else { format!("{n} edits") }
}

impl State {
    fn history_stamp(&self) -> (u64, Option<u64>, usize) {
        (self.history.identity(), self.history.top_id(), self.history.done_len())
    }

    /// The label of the operation `name`, as the Browser shows it.
    pub(crate) fn op_label(&self, name: &str) -> String {
        model::find_by_name(&self.world, name).map_or_else(|| name.to_owned(), |e| model::operation_label(&self.world, name, &e))
    }

    /// Another tool on the open page, on its stored numbers: the tool's own feeds, and
    /// no speed for a tool that does not spin (`EditOperationLinks` seeds the same).
    fn seed_tool_in_draft(&mut self, tool: &str) {
        let old = std::mem::replace(&mut self.op_ui.tool, tool.to_owned());
        let Some(t) = model::find_by_name(&self.world, tool).and_then(|e| model::tool_of(&self.world, &e)) else { return };
        if !camcraft_app::posting::spins_spindle(t.kind) {
            self.op_ui.spindle_rpm = None;
        }
        let setup = op_of(self, &self.op_ui.name).and_then(|op| op.setup);
        let material = camcraft_app::stock_material::in_force(&self.world, setup.as_deref());
        let document = camcraft_app::cutting::material_of(&self.world);
        if let Some(params) = camcraft_app::cutting_rows::retargeted_params(&self.op_ui.params, &t, material, document).or_else(|| camcraft_app::turn_feed::on_tool_change(&self.world, setup.as_deref(), &self.op_ui.params, self.op_ui.spindle_rpm, &old, &t)) {
            self.op_ui.params = params;
        }
    }

    /// The document changed under the draft: the edits stay, and each field
    /// that the user did not touch takes the new value. A draft without edits
    /// is the operation as it stands.
    pub(crate) fn mirror_operation(&mut self, name: &str, op: &Operation) {
        let now = self.stored_fields(name).unwrap_or_else(|| Fields::of(op, OpenFeeds::default()));
        let same = self.op_ui.name == name;
        if same {
            self.follow_open_page(op);
        }
        let armed = if same { self.op_ui.picks } else { Default::default() };
        let role = self.op_ui.start_exit_pick.filter(|_| same);
        let kept = self.op_ui.base.as_deref().filter(|_| same).and_then(|base| merge::onto(base, &Fields::of_draft(&self.op_ui), &now));
        let edited = kept.is_some();
        if same && !edited && self.op_ui.base.is_some() && self.has_page_edits_over(&now) {
            *self.status = format!("the edits of {} are dropped: its kind changed", self.op_label(name));
        }
        let old = std::mem::replace(&mut self.op_ui, OpUi::from_op(name, op));
        self.op_ui.picks = armed;
        self.op_ui.base = Some(Box::new(now.clone()));
        self.op_ui.take_fields(kept.unwrap_or(now));
        if edited {
            (self.op_ui.places, self.op_ui.stood) = (old.places, old.stood);
        } else {
            self.op_ui.read_places(&self.world, op);
        }
        self.show_running_feeds();
        // A start or exit pick writes into the draft only, so it goes on while
        // the draft does.
        self.op_ui.start_exit_pick = role.filter(|_| edited);
    }

    /// What the page of the open draft changes: the paths of the changed
    /// fields, one for each control. Empty without edits.
    pub(crate) fn page_edits(&self) -> Vec<Mark> {
        let (Some(base), true) = (self.op_ui.base.as_deref(), self.has_page_edits()) else { return Vec::new() };
        names::changed(base, &Fields::of_draft(&self.op_ui))
    }

    /// Does the open page hold edits that are not in the document?
    pub(crate) fn has_page_edits(&self) -> bool {
        let ui = &self.op_ui;
        // A draft that was never read from its operation holds no edit.
        let Some(base) = ui.base.as_deref() else { return false };
        // The page cannot edit an absent operation, another one of its name, or another kind.
        let kind = self.entity_of_draft(ui).and_then(|e| model::operation_of(&self.world, &e)).map(|op| op.params.kind());
        kind == Some(ui.params.kind()) && Fields::of_draft(ui) != *base
    }

    /// The page shows the operation as it is stored, in each field: a pick in the
    /// viewport builds on the stored operation, so it waits until this holds.
    /// A pick that is queued and has not run yet makes it false too.
    pub(crate) fn page_is_stored(&self) -> bool {
        self.stored_fields(&self.op_ui.name) == Some(Fields::of_draft(&self.op_ui))
    }

    /// The draft has edits, and they are for another kind of operation.
    fn has_page_edits_over(&self, now: &Fields) -> bool {
        let mine = Fields::of_draft(&self.op_ui);
        mine.params.kind() != now.params.kind() && self.op_ui.base.as_deref().is_some_and(|base| *base != mine)
    }

    /// The edits of `draft` over the document as it is now, and how many
    /// controls they are. `None` when there is nothing to apply.
    fn edit_of_draft(&mut self, draft: &mut OpUi) -> Option<(PageEdit, usize)> {
        let entity = self.entity_of_draft(draft)?;
        self.follow_draft(draft, &model::operation_of(&self.world, &entity)?);
        let (now, mine) = (self.fields_of(&entity)?, Fields::of_draft(draft));
        let base = draft.base.as_deref()?;
        let target = if *base == now { mine } else { merge::onto(base, &mine, &now)? };
        let edit = target.edit_of(&now);
        let made_on = draft.places.as_ref().map(|p| p.src().clone());
        (!edit.is_empty()).then(|| (PageEdit { made_on, ..edit }, names::changed(&now, &target).len().max(1)))
    }

    /// Queue the edits of the open page before a run that was asked for from a
    /// page or a menu. False when the document refuses them: the run does not
    /// start, and the page says why.
    pub(crate) fn apply_open_page(&mut self, what: &str) -> bool {
        let mut draft = self.op_ui.clone();
        let Some((edit, n)) = self.edit_of_draft(&mut draft) else { return true };
        match EditOperationPage::new(&self.world, &draft.name, &edit) {
            Ok(_) => {
                self.pending.push_back(CommandKind::EditOperationPage { name: draft.name.clone(), edit: Box::new(edit), count: n, draft: Box::new(draft) });
                true
            }
            Err(why) => {
                self.refuse_page(what, draft, &edit, &why);
                false
            }
        }
    }

    /// The same inside the command queue: the edits land now, before the
    /// command that reads the document.
    pub(crate) fn flush_open_page(&mut self, what: &str) -> bool {
        self.settle_left_pages() && self.land_draft(what, self.op_ui.clone())
    }

    fn land_draft(&mut self, what: &str, mut draft: OpUi) -> bool {
        let Some((edit, n)) = self.edit_of_draft(&mut draft) else { return true };
        match EditOperationPage::new(&self.world, &draft.name, &edit) {
            Ok(command) => {
                self.land_page_edit(&draft.name, command, &edit, n);
                true
            }
            Err(why) => {
                self.refuse_page(what, draft, &edit, &why);
                false
            }
        }
    }

    /// Land a checked page edit as one undo step.
    fn land_page_edit(&mut self, name: &str, command: EditOperationPage, edit: &PageEdit, n: usize) {
        let before = self.stored_fields(name);
        if let Some(note) = command.asks() {
            self.op_page.dropped_places = Some(format!("{}: {note}", self.op_label(name)));
        }
        self.execute_edit(command);
        // What the draft holds is in the document now: nothing to apply twice,
        // also when an undo takes it back later. The page shows what the
        // document wrote, also where its door rewrote the edit (#2599, #3843).
        if self.op_ui.name == name
            && let Some(now) = self.stored_fields(name) {
            if let Some(before) = before {
                let mine = Fields::of_draft(&self.op_ui);
                self.op_ui.take_fields(merge::landed(self.op_ui.base.as_deref(), &before, edit, &mine, &now));
            }
            self.op_ui.base = Some(Box::new(now));
            self.show_running_feeds();
        }
        let line = self.applied_line(name, n, edit);
        self.op_page.note = Some(line.clone());
        *self.status = line;
    }

    /// The document refuses the edits: the user is on their page, the field is
    /// marked, and one line says why.
    fn refuse_page(&mut self, what: &str, draft: OpUi, edit: &PageEdit, why: &CommandError) {
        let name = draft.name.clone();
        self.op_page.mark = self.culprit(&draft, edit, why).map(|mark| (name.clone(), mark));
        if self.op_ui.name != name || self.pane_target() != UiTarget::Operation(name.clone()) {
            self.op_ui = draft;
            self.land_on(UiTarget::Operation(name.clone()));
            // Not in step with the document: the next look takes in what
            // changed beside the edits.
            self.op_synced = (String::new(), self.doc_version);
        }
        let label = self.op_label(&name);
        let reason = self.refusal_words(&name, why);
        let what = if what.is_empty() { String::new() } else { format!("{what}: ") };
        self.refuse(ErrorScope::Operation, format!("{what}the edits of {label} are not applied - {reason}"));
    }

    /// The control that the document refuses: the one that the refusal names,
    /// the only one that changed, or the one without which the rest passes.
    fn culprit(&self, draft: &OpUi, edit: &PageEdit, why: &CommandError) -> Option<Mark> {
        let (now, mine) = (self.stored_fields(&draft.name)?, Fields::of_draft(draft));
        let changed = names::changed(&now, &mine);
        if let Some(mark) = why.field().and_then(|label| changed.iter().find(|m| m.label == Some(label))) {
            return Some(mark.clone());
        }
        if changed.len() > 1 {
            for mark in &changed {
                let Some(without) = merge::without(&now, &mine, &mark.paths) else { continue };
                let rest = without.edit_of(&now);
                if rest != *edit && EditOperationPage::new(&self.world, &draft.name, &rest).is_ok() {
                    return Some(mark.clone());
                }
            }
        }
        changed.into_iter().next()
    }

    /// The page that the draft belongs to is not the open one any more: its
    /// edits go to the command queue, which applies them. The draft stays as
    /// the last mirror of its operation (the view reads it), with nothing
    /// left in it to apply.
    pub(crate) fn park_left_page(&mut self) {
        let name = &self.op_ui.name;
        if name.is_empty() || self.pane_target() == UiTarget::Operation(name.clone()) || !self.has_page_edits() {
            return;
        }
        // The edits are queued already (Apply, then a click away): they land
        // once, as the queued command.
        if self.pending.iter().any(|c| matches!(c, CommandKind::EditOperationPage { name: n, .. } if n == name)) {
            return;
        }
        self.op_page.left.push(self.op_ui.clone());
        self.op_ui.base = Some(Box::new(Fields::of_draft(&self.op_ui)));
    }

    /// Apply the edits of the pages that the user left. A refusal takes the
    /// user back to the page, and what is queued does not run: it came from
    /// the click that left.
    pub(crate) fn settle_left_pages(&mut self) -> bool {
        self.park_left_page();
        for draft in std::mem::take(&mut self.op_page.left) {
            if !self.land_draft("you are still on the page", draft) {
                self.pending.clear();
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
#[path = "op_draft_tests.rs"]
pub(crate) mod tests;
