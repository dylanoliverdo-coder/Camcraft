//! Flow v2 slice 36 (design 2.4, V13): what happens to the draft when the
//! user leaves the tool editor - by Close editor, another row, another page
//! or the window's close. The edits that Apply lands are applied first, then
//! the editor closes; a refused edit keeps the editor open with its reason,
//! and nothing of it lands (#8275: a picked holder was lost here, because it
//! had an Apply of its own). "Revert" drops every draft. A new
//! tool is added only by "Add tool": leaving its typed draft another way is
//! stopped, and Cancel drops it.
//! Provenance: our own view state over our own commands; no HSMWorks material
//! involved.

use crate::state::{CommandKind, ComponentAction, ErrorScope, LibraryPage, State, ToolLeave};
use camcraft_app::tools::ToolKind;

/// #8275: external doors use the same leave check as a click in the list.
/// Opening the same tool reveals the existing draft without resetting it.
pub(crate) fn open_tool(state: &mut State, name: &str) {
    state.show_library_page(LibraryPage::Tools);
    if state.tool_library.as_ref().and_then(|v| v.open_tool()) != Some(name) {
        ask(state, ToolLeave::Tool(name.to_owned()));
    }
}

/// The library is asked for a tool of an operation. A draft of a holder is
/// neither lost nor written on the way there.
pub(crate) fn choose(state: &mut State, to: crate::state::ToolUse) {
    if state.tool_library.as_ref().is_some_and(|v| v.component_edit.is_some()) && super::component_edit::changed(state) {
        state.refuse(ErrorScope::Tool, "the holder or component has changes that are not applied: Apply or drop them first".to_owned());
        return;
    }
    ask(state, ToolLeave::Choose(to));
}

/// Leave the open editor for `to`, or stay and say why.
pub(super) fn ask(state: &mut State, to: ToolLeave) {
    if state.tool_library.as_ref().and_then(|v| v.open_tool()).is_none() {
        go(state, to);
        return;
    }
    if let Some(e) = state.tool_library.as_ref().and_then(|v| v.editor.as_ref())
        && e.fresh.is_some()
    {
        if new_tool_typed(state) {
            state.show_library_page(LibraryPage::Tools);
            state.refuse(ErrorScope::Tool, NEW_TOOL_WAITS.to_owned());
        } else {
            go(state, to);
        }
        return;
    }
    settle_holder(state);
    if state.unapplied_drafts().is_empty() {
        go(state, to);
        return;
    }
    if let Some(why) = tool_refusal(state) {
        state.show_library_page(LibraryPage::Tools);
        state.refuse(ErrorScope::Tool, why);
        return;
    }
    clear_refusal(state);
    let at = state.doc_version;
    if let Some(v) = state.tool_library.as_mut() {
        v.leave = Some((to, at));
    }
    apply(state);
}

/// The commands of an [`ask`] ran: leave when they landed, stay when one was
/// refused or when nothing landed, so that a later command of the user never
/// ends the window. Called once a frame, before the window draws.
pub(super) fn settle(state: &mut State) {
    let Some(at) = state.tool_library.as_ref().and_then(|v| v.leave.as_ref()).map(|(_, at)| *at) else { return };
    let refused = state.error_for(ErrorScope::Tool).is_some();
    let landed = state.doc_version != at;
    if !refused && !landed && !state.pending.is_empty() {
        return;
    }
    let to = state.tool_library.as_mut().and_then(|v| v.leave.take());
    if refused || !landed {
        // The editor stays, and with it the page that shows the reason.
        state.show_library_page(LibraryPage::Tools);
    } else if let Some((to, _)) = to {
        go(state, to);
    }
}

fn go(state: &mut State, to: ToolLeave) {
    match to {
        ToolLeave::Editor => state.close_tool_in_library(),
        ToolLeave::Tool(name) => state.open_tool_in_library(&name),
        ToolLeave::Page(page) => {
            state.close_tool_in_library();
            state.show_library_page(page);
        }
        ToolLeave::Source(source) => {
            state.close_tool_in_library();
            state.show_library_page(LibraryPage::Tools);
            if let Some(v) = state.tool_library.as_mut() {
                v.convert = None;
                v.source = source;
            }
        }
        ToolLeave::Window => state.close_tool_library(),
        ToolLeave::Choose(to) => state.open_library_for(to),
    }
}

/// Drop each draft of the open tool; the editor stays on it.
pub(super) fn revert(state: &mut State) {
    clear_refusal(state);
    let Some(name) = state.tool_library.as_ref().and_then(|v| v.open_tool()).map(str::to_owned) else { return };
    if let Some(v) = state.tool_library.as_mut() {
        v.stack = None;
    }
    state.open_tool_in_library(&name);
}

fn clear_refusal(state: &mut State) {
    if state.error_for(ErrorScope::Tool).is_some() {
        state.feedback = None;
    }
}

/// The stick-out follows a length that was typed in this very frame, after the
/// holder rows were read: the click that leaves must see it.
fn settle_holder(state: &mut State) {
    state.with_library_draft(|state, _| {
        if state.tool_ui.exists && crate::state::is_spun_kind(state.tool_ui.tool_kind()) {
            state.sync_tool_profile_ui();
        }
    });
}

/// Queue every draft of the editor as one command, which is one undo step
/// (#8275): the numbers (`ChangeTool`, or `ReshapeTool` when a drawn cutter
/// rides them) and the tool number, then the holder, the body or the component
/// stack, then a typed name. Each is the command of its own; the holder is
/// judged against the new numbers.
pub(super) fn apply(state: &mut State) {
    apply_with(state, Vec::new());
}

/// [`apply`] with edits of the open tool that a button queued: they land after
/// the numbers, and a draft of the same record is theirs.
pub(crate) fn apply_with(state: &mut State, extra: Vec<CommandKind>) {
    if let Some(edits) = edits(state, extra) {
        state.pending.push_back(edits);
    }
}

/// The one command of [`apply_with`]; `None` when the draft is refused, with
/// the reason.
fn edits(state: &mut State, extra: Vec<CommandKind>) -> Option<CommandKind> {
    settle_holder(state);
    if let Some(why) = tool_refusal(state).or_else(|| kept_holder_refusal(state)) {
        state.refuse(ErrorScope::Tool, why);
        return None;
    }
    let rename = state.library_rename();
    let holder = state.holder_step();
    let bodies = extra.iter().any(|c| matches!(c, CommandKind::SetToolBody { .. } | CommandKind::SetLatheToolBody { .. }));
    let stacks = extra.iter().any(|c| matches!(c, CommandKind::Component(ComponentAction::SetStack { .. })));
    let body = !bodies && state.body_draft_changed();
    let stack = (!stacks && state.stack_draft_changed()).then(|| state.tool_library.as_ref().and_then(|v| v.stack.clone())).flatten();
    let fields = state.library_fields_changed() || !(holder.is_some() || body || stack.is_some() || rename.is_some() || !extra.is_empty());
    let from = state.pending.len();
    let name = state.with_library_draft(|state, _| {
        let name = state.tool_ui.name.clone();
        if fields {
            // The new numbers are judged with the holder or the body that lands
            // with them, not with the outgoing one: that one goes first. The
            // group rolls this back too when a later step is refused.
            if (holder.is_some() || body) && state.editor_tool_body().is_some() {
                state.pending.push_back(CommandKind::SetToolBody { name: name.clone(), body: None });
            }
            let numbers = state.apply_tool_numbers(&name);
            state.pending.push_back(numbers);
            let number = super::super::tool_settings::number_if_changed(state, &name);
            state.pending.extend(number);
        }
        state.pending.extend(extra);
        state.pending.extend(holder);
        if body {
            state.queue_apply_tool_body();
        }
        name
    })?;
    if let Some(d) = stack {
        // A stack without a part is no stack: the tool keeps its record.
        let links = Some(d.links).filter(|l| !l.is_empty());
        state.queue_component(ComponentAction::SetStack { tool: name.clone(), links });
    }
    if let Some((from, to)) = rename {
        state.pending.push_back(CommandKind::RenameTool { from, to });
    }
    let steps: Vec<CommandKind> = state.pending.drain(from..).collect();
    Some(CommandKind::ApplyLibraryTool { name, steps })
}

/// The tool keeps its holder, and that holder does not take the new numbers of
/// the form: the page marks it refused, so it does not land. (A holder that is
/// picked or moved now is judged by its own command.)
fn kept_holder_refusal(state: &State) -> Option<String> {
    let e = state.tool_library.as_ref()?.editor.as_ref()?;
    let name = &e.draft.name;
    let was = camcraft_app::model::find_by_name(&state.world, name).and_then(|x| camcraft_app::model::tool_of(&state.world, &x))?;
    let now = e.draft.to_tool();
    let sizes = |t: &camcraft_app::tools::Tool| (t.kind, t.diameter, t.shank_d, t.flute_len, t.shank_len);
    if state.holder_step().is_some() || state.body_draft_changed() || state.stack_draft_changed() || sizes(&was) == sizes(&now) {
        return None;
    }
    let why = super::model::of_draft(state, &e.draft, &e.holder).holder_err.clone()?;
    Some(format!("the holder of {name} does not take these numbers: {why}. Choose another holder, or Revert"))
}

/// The edits of the open editor go into the document before a command that
/// reads the document, or leaves it, runs. Returns whether it can run: not
/// while an edit is refused, or cannot land; `what` says what did not happen.
pub(crate) fn land_first(state: &mut State, what: &str, leaves: bool) -> bool {
    let stay = |state: &mut State, why: String| {
        state.refuse(ErrorScope::Tool, format!("{what}: {why}"));
        false
    };
    if state.tool_library.as_ref().is_some_and(|v| v.component_edit.is_some()) && super::component_edit::changed(state) {
        return stay(state, "the holder or the component in the tool library has changes that are not applied. Apply them, or drop them, first".to_owned());
    }
    if state.tool_library.as_ref().and_then(|v| v.open_tool()).is_none() {
        return true;
    }
    if state.library_draft_is_new() {
        // It is in the editor only, and the page says so. A document that is
        // left behind in its tab keeps it.
        if !(leaves && new_tool_typed(state)) {
            return true;
        }
        state.show_library_page(LibraryPage::Tools);
        return stay(state, NEW_TOOL_WAITS.to_owned());
    }
    settle_holder(state);
    if state.unapplied_drafts().is_empty() {
        return true;
    }
    clear_refusal(state);
    if let Some(edits) = edits(state, Vec::new()) {
        state.run_action_with_model_groups(edits);
    }
    match state.error_for(ErrorScope::Tool).map(str::to_owned) {
        Some(why) => {
            state.show_library_page(LibraryPage::Tools);
            stay(state, why)
        }
        None => true,
    }
}

/// A new tool that the user typed something in.
pub(crate) fn new_tool_typed(state: &State) -> bool {
    let editor = state.tool_library.as_ref().and_then(|v| v.editor.as_ref());
    editor.is_some_and(|e| e.fresh.as_ref().is_some_and(|start| *start != format!("{:?}", e.draft)))
}

/// Why a typed new tool stops a way out.
const NEW_TOOL_WAITS: &str = "the new tool is not in the document yet: Add tool or Cancel first";

/// What the draft of a new tool says when no mounted machine takes its kind.
pub(crate) const UNAVAILABLE_TYPE: &str = "This tool type is not available for the mounted machines. Choose a supported type or restore a compatible machine";

/// No mounted machine takes the kind of the new tool. The machine can change
/// while the draft is open: the kind stays, until the user chooses another one.
/// The page says it, because the footer has no room for the sentence.
pub(super) fn unavailable(state: &State) -> Option<&'static str> {
    let d = &state.tool_library.as_ref()?.editor.as_ref()?.draft;
    (state.library_draft_is_new() && !crate::machine_modes::tool_kind_offered(&state.world, d.tool_kind())).then_some(UNAVAILABLE_TYPE)
}

/// Why the draft of a new tool cannot be added.
pub(crate) fn new_refusal(state: &State) -> Option<String> {
    let d = &state.tool_library.as_ref()?.editor.as_ref()?.draft;
    let kind = unavailable(state).map(str::to_owned);
    super::super::tool_settings::new_name_refusal(state, &d.name).map(str::to_owned).or(kind).or_else(|| tool_refusal(state)).or_else(|| add_refusal(state, &d.name, d.to_tool()))
}

/// Why `AddTool` itself would refuse the draft. Judged again only when the
/// draft or the document changes: a still frame reads the last answer.
fn add_refusal(state: &State, name: &str, tool: camcraft_app::tools::Tool) -> Option<String> {
    type Judged = ((crate::state::DocumentId, u64, String, camcraft_app::tools::Tool), Option<String>);
    thread_local! {
        static LAST: std::cell::RefCell<Option<Judged>> = const { std::cell::RefCell::new(None) };
    }
    let key = (state.document_id(), state.doc_version, name.trim().to_owned(), tool);
    LAST.with(|last| {
        let mut last = last.borrow_mut();
        if let Some((k, why)) = last.as_ref()
            && *k == key
        {
            return why.clone();
        }
        let why = camcraft_app::commands::AddTool::new(&state.world, &key.2, key.3.clone()).err().map(|e| e.to_string());
        *last = Some((key, why.clone()));
        why
    })
}

/// Add the drafted tool to the document, with its number when the user typed
/// one; then the editor shows the tool of the document, where it takes a holder.
pub(super) fn add(state: &mut State) {
    if new_refusal(state).is_some() {
        return;
    }
    clear_refusal(state);
    let at = state.doc_version;
    let name = state.with_library_draft(|state, _| {
        let name = state.tool_ui.name.trim().to_owned();
        let mut steps = vec![CommandKind::AddTool { name: name.clone(), tool: state.tool_ui.to_tool() }];
        steps.extend(super::super::tool_settings::number_if_changed(state, &name));
        state.pending.push_back(CommandKind::ApplyLibraryTool { name: name.clone(), steps });
        name
    });
    if let Some(v) = state.tool_library.as_mut()
        && let Some(name) = name
    {
        v.leave = Some((ToolLeave::Tool(name), at));
    }
}

/// Why the tool editor's draft cannot be applied: a torch that states a spindle
/// speed, a stick-out longer than the tool, or two drafts that each give the
/// tool its holder. (Numbers that make no tool are refused by `ChangeTool`.)
pub(in crate::egui_app) fn tool_refusal(state: &State) -> Option<String> {
    let d = &state.tool_library.as_ref()?.editor.as_ref()?.draft;
    if let Some(why) = (d.tool_kind() == ToolKind::Waterjet).then(|| d.to_tool().torch_refusal()).flatten() {
        return Some(why);
    }
    if let Some(why) = state.stick_out_refusal() {
        return Some(why);
    }
    // Detach writes no holder body (#8275).
    let detaching = state.tool_library.as_ref()?.stack.as_ref().is_some_and(|s| s.links.is_empty());
    let holders: Vec<&str> = state.unapplied_drafts().into_iter()
        .filter(|w| *w != "the tool form" && !(detaching && *w == "the component stack")).collect();
    (holders.len() > 1).then(|| format!("A tool has one holder: {} are changed. Revert, then change one", holders.join(" and ")))
}
