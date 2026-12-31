//! The menu of an operation's Browser row (flow slice 10): the daily actions -
//! edit, generate, simulate from here, duplicate, suppress, rename, change
//! kind, move, delete - with the rest behind "More"; and the rows that a setup's
//! menu adds at the end of its program. Each verb is one undoable command, or
//! view state. The kit's Browser draws the menu (`NodeMenu::Items`,
//! `browser_menu`); this file only says which rows there are and what each one
//! queues.
//! Provenance: our own port of the imgui tree menu (our code); no HSMWorks
//! material consulted.

use solidcraft_ui_kit::menu::Item;

use camcraft_app::{model, operation, program_entry};

use crate::actions;
use crate::op_draft::Mode;
use crate::state::{CommandKind, State, TreeMenuTarget, UiTarget};

use super::panes::{Cmd, table};
use super::{browser_menu, sim_steps, tree_entry};

/// The tree menu's verbs, keyed past every kind ordinal (`tree_entry` has
/// `MAX - 16` to `MAX - 21`).
const MENU_EDIT: usize = usize::MAX - 32;
const MENU_GENERATE: usize = usize::MAX - 33;
const MENU_SIMULATE: usize = usize::MAX - 34;
pub(super) const MENU_DUPLICATE: usize = usize::MAX - 35;
const MENU_UP: usize = usize::MAX - 36;
const MENU_DOWN: usize = usize::MAX - 37;
const MENU_CLEAR: usize = usize::MAX;
pub(super) const MENU_DELETE: usize = usize::MAX - 1;
const MENU_RENAME: usize = usize::MAX - 2;
const MENU_COPY: usize = usize::MAX - 3;
pub(super) const MENU_PASTE: usize = usize::MAX - 4;
/// #110: suppress / unsuppress, and the after-action row that steps
/// through `AfterOperation::ALL`.
const MENU_SUPPRESS: usize = usize::MAX - 5;
const MENU_AFTER: usize = usize::MAX - 6;
const MENU_SAVE_RECIPE: usize = usize::MAX - 7;
const MENU_APPLY_RECIPE: usize = usize::MAX - 8;
/// Item codes at or past this are verbs, below it are kind ordinals.
const FIRST_VERB: usize = usize::MAX / 2;

/// One menu row: a heading (`code` is `None`) or an item.
pub(super) struct Line {
    pub text: String,
    pub on: bool,
    pub code: Option<usize>,
}

impl Line {
    fn head(text: &str) -> Self {
        Self { text: text.to_owned(), on: false, code: None }
    }
    fn item(text: &str, on: bool, code: usize) -> Self {
        Self { text: text.to_owned(), on, code: Some(code) }
    }
}

/// The after-action row's text: what happens now; a click steps on.
fn after_row_label(a: operation::AfterOperation) -> &'static str {
    match a {
        operation::AfterOperation::None => "After: continue (click to change)",
        operation::AfterOperation::OptionalStop => "After: optional stop (M1)",
        operation::AfterOperation::ProgramStop => "After: program stop (M0)",
        operation::AfterOperation::GoHome => "After: go home",
    }
}

/// The operation named by an operation target, if it still stands.
fn op_of(state: &State, target: &TreeMenuTarget) -> Option<(String, camcraft_app::schema::Operation)> {
    let TreeMenuTarget::Operation(name) = target else { return None };
    let entity = model::find_by_name(&state.world, name)?;
    Some((name.clone(), model::operation_of(&state.world, &entity)?))
}

/// The entry named by an entry target, if it still stands.
fn entry_of(state: &State, target: &TreeMenuTarget) -> Option<(String, camcraft_app::schema::ProgramEntry)> {
    let TreeMenuTarget::Entry(n) = target else { return None };
    let entity = model::find_by_name(&state.world, n)?;
    Some((n.clone(), camcraft_app::program_entry::entry_of(&state.world, &entity)?))
}

/// The rows of an entry's menu, or of what a setup's menu adds at the end of
/// its program. Empty when the target no longer stands (the menu then closes).
pub(super) fn lines(state: &State, target: &TreeMenuTarget) -> Vec<Line> {
    if let Some((_, e)) = entry_of(state, target) {
        return tree_entry::entry_lines(&e).into_iter().map(|(text, on, code)| Line { text: text.to_owned(), on, code }).collect();
    }
    if *target != TreeMenuTarget::Operations {
        return Vec::new();
    }
    let mut lines = vec![
        Line::head("Operation"),
        Line::item("Paste operation", state.operation_clipboard.is_some(), MENU_PASTE),
        Line::item("Apply Cut Recipe…", true, MENU_APPLY_RECIPE),
    ];
    // #155: a Pause / Home entry at the end of the setup.
    lines.extend(tree_entry::add_lines().into_iter().filter_map(|(text, on, code)| code.map(|code| Line::item(text, on, code))));
    lines
}

/// The menu of the operation `name` (flow design 2.3). The shortcuts are the
/// ones that work on the selected row. Empty when the operation is gone.
pub(super) fn op_items(state: &State, name: &str) -> Vec<Item> {
    let Some((_, op)) = op_of(state, &TreeMenuTarget::Operation(name.to_owned())) else { return Vec::new() };
    let item = |code: usize, text: &str| Item::action(&code.to_string(), text, "");
    let keyed = |code: usize, text: &str, cmd: Cmd| item(code, text).key(&table::key_hint(cmd).unwrap_or_default());
    let (above, below) = neighbours(state, name);
    let because = |on: bool, why: &str| (!on).then(|| why.to_owned());
    let has_path = model::find_by_name(&state.world, name).is_some_and(|e| model::has_toolpath(&state.world, &e));
    let more = [
        keyed(MENU_COPY, "Copy operation", Cmd::Copy),
        keyed(MENU_PASTE, "Paste operation", Cmd::Paste).off_because(because(state.operation_clipboard.is_some(), "Copy an operation first")),
        item(MENU_SAVE_RECIPE, "Save as Cut Recipe"),
        item(MENU_CLEAR, "Clear toolpath").off_because(because(has_path, "Nothing generated yet")),
        Item::sep(),
        // #110: one row that steps through the after-actions.
        item(MENU_AFTER, after_row_label(op.after)),
    ];
    // #155: a Pause / Home entry after this row.
    let adds = tree_entry::add_lines().into_iter().filter_map(|(text, on, code)| Some(item(code?, text).on(on)));
    vec![
        item(MENU_EDIT, "Edit").key("Enter"),
        keyed(MENU_GENERATE, "Generate", Cmd::Run),
        item(MENU_SIMULATE, "Simulate from here").off_because(simulate_refusal(op.suppressed, has_path)),
        Item::sep(),
        item(MENU_DUPLICATE, "Duplicate"),
        item(MENU_SUPPRESS, if op.suppressed { "Unsuppress" } else { "Suppress" }),
        item(MENU_RENAME, "Rename").key("F2"),
        Item::submenu("kinds", "Change kind…", "", kind_items(state, &op)),
        Item::sep(),
        item(MENU_UP, "Move up").off_because(because(above.is_some(), "This is the first row of the setup")),
        item(MENU_DOWN, "Move down").off_because(because(below.is_some(), "This is the last row of the setup")),
        Item::submenu("more", "More", "", more.into_iter().chain(adds).collect()),
        Item::sep(),
        Item { danger: true, ..keyed(MENU_DELETE, "Delete", Cmd::Delete) },
    ]
}

/// Why the simulation cannot start at an operation.
fn simulate_refusal(suppressed: bool, has_path: bool) -> Option<String> {
    match (suppressed, has_path) {
        (true, _) => Some("A suppressed operation is not in the program".to_owned()),
        (false, false) => Some("Generate it first".to_owned()),
        (false, true) => None,
    }
}

/// The kinds that the operation can change to (M9.1), grouped by section
/// (`Section::ORDER`; `KindInfo::admits` hides a section none of whose kinds
/// the machine can run). The current kind's own section keeps every row, dark
/// where the machine says no, so a machine swap never erases the operation's
/// own name. A kind is a submenu whose confirming child queues
/// `ChangeOperationKind` - one undo unit, the numbers carried by the one retype
/// law. The command door (`family_gate`) still refuses what the machine does
/// not admit, for any other path.
fn kind_items(state: &State, op: &camcraft_app::schema::Operation) -> Vec<Item> {
    // #388, #4487: the rows read the work kind of the operation's own setup,
    // the one that the retype gate judges.
    let machine = camcraft_app::part_in_spindle::work_kind(&state.world, op.setup.as_deref());
    let here = op.params.kind().ordinal();
    let here_section = operation::KindInfo::ALL.get(here).map(|k| k.section);
    let mut out = Vec::new();
    for s in operation::Section::ORDER {
        let rows = if here_section == Some(s) { s.kinds() } else { s.kinds_for(machine) };
        if rows.is_empty() {
            continue;
        }
        out.push(Item::heading(s.label()));
        for i in rows {
            let Some(k) = operation::KindInfo::ALL.get(i) else { continue };
            out.push(if i == here {
                Item::action(&i.to_string(), &format!("{} (current)", k.label), "").on(false)
            } else {
                browser_menu::decision_item(&i.to_string(), k.label, &format!("Confirm change to {}", k.label), k.admits(machine), None)
            });
        }
    }
    out
}

/// The rows before and after `name` in the program of its setup.
fn neighbours(state: &State, name: &str) -> (Option<String>, Option<String>) {
    let w = &state.world;
    let Some(setup) = model::find_by_name(w, name).map(|e| program_entry::effective_setup(w, &e)) else { return (None, None) };
    let row: Vec<String> = program_entry::sequence(w).into_iter().filter(|(_, e)| program_entry::effective_setup(w, e) == setup).map(|(n, _)| n).collect();
    let Some(at) = row.iter().position(|n| n == name) else { return (None, None) };
    (at.checked_sub(1).and_then(|i| row.get(i)).cloned(), row.get(at.saturating_add(1)).cloned())
}

/// Start the rename of `name`: its page opens with the name in a field.
pub(super) fn rename(state: &mut State, name: &str) {
    let label = model::find_by_name(&state.world, name).map_or_else(|| name.to_owned(), |e| model::operation_label(&state.world, name, &e));
    state.rename_draft = Some((name.to_owned(), label));
    actions::target(state, UiTarget::Operation(name.to_owned()));
}

/// The simulation from the start of `name`, by the way of the ribbon's Simulate:
/// a typed number ends first, the edits of the page are applied, and no path of
/// older numbers plays.
fn simulate_from(state: &mut State, name: &str) {
    let again = name.to_owned();
    if state.hold_for_typing(move |s| simulate_from(s, &again)) {
        return;
    }
    if state.page_before_mode(Mode::Simulate) {
        play_from(state, name);
    } else if state.op_page.then.is_some() {
        state.op_page.from = Some(name.to_owned());
    }
}

/// Open the simulation at the start of `name`, playing. View state.
pub(crate) fn play_from(state: &mut State, name: &str) {
    let label = model::find_by_name(&state.world, name).map(|e| model::operation_label(&state.world, name, &e));
    let script = super::shell::cached_script(state);
    let starts = sim_steps::cached_op_starts(state);
    let named = |op: usize| script.op_name(op).is_some_and(|n| n == name || Some(n) == label.as_deref());
    match starts.as_slice().iter().find(|(op, _)| named(*op)) {
        Some(&(_, t)) => state.sim = Some(crate::state::Sim { t, ..crate::state::Sim::new() }),
        None => *state.status = format!("{} is not in the simulation: it has no timed moves", label.as_deref().unwrap_or(name)),
    }
}

/// A copy of `name` at the end of its setup, one undo step. The clipboard
/// keeps what the user copied. The status line has the reason of Copy when it
/// makes no copy.
fn duplicate(state: &mut State, name: &str) {
    let kept = state.operation_clipboard.take();
    actions::copy_operation(state, name);
    if state.operation_clipboard.is_some() {
        actions::paste_operation(state);
    }
    state.operation_clipboard = kept;
}

/// Act on the item `code` of an operation, setup-Operations or entry menu:
/// one undoable command.
pub(super) fn act(ctx: &egui::Context, state: &mut State, target: &TreeMenuTarget, code: usize) {
    if let Some((n, e)) = entry_of(state, target) {
        tree_entry::act(state, code, &n, &e);
        return;
    }
    let op = op_of(state, target);
    if matches!(target, TreeMenuTarget::Operation(_) | TreeMenuTarget::Entry(_)) && op.is_none() {
        return;
    }
    let name = op.as_ref().map(|(n, _)| n.as_str());
    if tree_entry::add(state, code, name) {
        // queued: the add rows of an operation or a setup's list
    } else if code == MENU_PASTE {
        // A dark Paste (nothing copied) queues nothing.
        if state.operation_clipboard.is_some() {
            actions::paste_operation(state);
        }
    } else if code == MENU_APPLY_RECIPE {
        super::browser_pane::cut_recipe_dialog::open_apply(ctx, state);
    } else if let Some((name, o)) = &op {
        let name = name.clone();
        match code {
            // As a click on the row: its page, and the row selected.
            MENU_EDIT => super::browser_pane::click(state, super::browser_tree::Leaf::Op(name)),
            // The way of the page's own button: its unapplied edits go first.
            MENU_GENERATE => state.pending.push_back(CommandKind::GenerateOperationDraft(name)),
            MENU_SIMULATE => simulate_from(state, &name),
            MENU_DUPLICATE => duplicate(state, &name),
            MENU_UP | MENU_DOWN => {
                let (above, below) = neighbours(state, &name);
                let after = code == MENU_DOWN;
                if let Some(target) = if after { below } else { above } {
                    state.pending.push_back(CommandKind::ReorderOperation { name, target, after });
                }
            }
            MENU_RENAME => rename(state, &name),
            MENU_COPY => actions::copy_operation(state, &name),
            MENU_SAVE_RECIPE => super::browser_pane::cut_recipe_dialog::open_save(ctx, &name),
            MENU_CLEAR => state.pending.push_back(CommandKind::ClearToolpath(name)),
            MENU_DELETE => state.queue(CommandKind::DeleteOperation(name)),
            MENU_SUPPRESS => state.pending.push_back(CommandKind::SuppressOperation { name, suppressed: !o.suppressed }),
            MENU_AFTER => {
                let all = operation::AfterOperation::ALL;
                let k = all.iter().position(|a| *a == o.after).unwrap_or(0);
                let after = all.get((k + 1) % all.len()).copied().unwrap_or_default();
                state.pending.push_back(CommandKind::EditOperationAfter { name, after });
            }
            // The kit item is a submenu whose child confirms (`Line::confirm`).
            kind if kind < FIRST_VERB && kind != o.params.kind().ordinal() => {
                state.pending.push_back(CommandKind::ChangeOperationKind { name, kind });
            }
            _ => {}
        }
    }
}
