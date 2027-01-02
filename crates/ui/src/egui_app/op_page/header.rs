//! Provenance: original operation header controls from our own UI design.

use egui::Ui;
use camcraft_app::schema::Operation;
use crate::state::{CommandKind, State, ToolUse};
use super::super::fields::{combo_owned, combo_with_missing};
use super::super::issues_card::causes::TOOL_FIELD;
use super::super::layout::{self, field_find, field_mark, list_row, named_by, prop_grid};

/// The door from the Tool field to the tool library.
pub(crate) const CHOOSE: &str = "Choose from library\u{2026}";

/// Tool, Coolant, Source and Setup as label | control rows, in two grids:
/// the tool half and the link half (#5502: the plan-B page puts each half
/// in its own fold group).
pub(super) fn header_rows(ui: &mut Ui, state: &mut State, target: &str, live: Option<&Operation>, exists: bool) {
    prop_grid(ui, "op_header_tool", |ui| tool_rows(ui, state, live, exists));
    prop_grid(ui, "op_header_link", |ui| link_rows(ui, state, target, live));
}

/// One row of the header: a kit row in a card, else a cell pair of the
/// property grid.
fn labelled<R>(ui: &mut Ui, label: &str, help: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    if layout::in_card(ui) {
        return layout::prop_row_hint(ui, label, help, add);
    }
    let l = list_row(ui, label);
    let l = if help.is_empty() { l } else { l.on_hover_text(help) };
    named_by(ui, l.id, add)
}

/// The Tool and Coolant rows (call inside a property grid).
fn tool_rows(ui: &mut Ui, state: &mut State, live: Option<&Operation>, exists: bool) {
    tool_row(ui, state, exists);
    if state.op_ui.params.kind().info().mounts_tool() {
        ui.end_row();
        if let Some(words) = super::tool_card::tool_words(state, live.and_then(|op| op.setup.as_deref())) {
            labelled(ui, "", "", |ui| list_row(ui, egui::RichText::new(format!("= {words}")).weak()));
            ui.end_row();
        }
        if exists {
            labelled(ui, "", "", |ui| library_door(ui, state));
        }
        ui.end_row();
    }
    // It stands under the feed (`op_page`); a kind without feeds has it here.
    if !super::super::op_tabs::has_section(state.op_ui.params.kind(), super::super::op_tabs::SEC_FEEDS) {
        coolant_row(ui, state, live);
    }
}

/// The Tool row (call inside a property grid, or in a card).
pub(super) fn tool_row(ui: &mut Ui, state: &mut State, exists: bool) {
    // #535: a kind that mounts no library tool (the wire EDM's) has no
    // Tool row - and must not adopt the rack's first tool into its draft.
    let toolless = !state.op_ui.params.kind().info().mounts_tool();
    let mut tools = state.tool_names();
    if toolless {
        tools.clear();
    } else if ((exists && !tools.is_empty()) || !state.op_ui.tool.is_empty()) && !tools.contains(&state.op_ui.tool) {
        // A name that is gone, or none: shown as it is, never another tool.
        tools.push(state.op_ui.tool.clone());
    } else if state.op_ui.tool.is_empty()
        && let Some(first) = tools.first()
    {
        state.op_ui.tool = first.clone();
    }
    if toolless {
        // no row: the wire is the machine's
    } else if tools.is_empty() {
        labelled(ui, "Tool", "", |ui| list_row(ui, "none").on_hover_text("no tools in the document - the Tools page has a catalog"));
    } else {
        let mut t_idx = tools.iter().position(|t| *t == state.op_ui.tool).unwrap_or(0);
        let before = t_idx;
        // #1119: the combo is named by the row's label.
        let control = labelled(ui, "Tool", "The tool that cuts this operation, from the tools of the document.", |ui| ui.horizontal(|ui| { super::super::tool_icons::named_glyph(ui, &state.world, &state.op_ui.tool); super::super::tool_icons::tool_combo(ui, &state.world, "op_tool", &mut t_idx, &tools); }).response.rect);
        // An issue whose cause is the tool lands here (flow design 2.7).
        // A card's row does that itself.
        if !layout::in_card(ui) {
            if field_find::take(ui.ctx(), TOOL_FIELD) {
                ui.scroll_to_rect(control, Some(egui::Align::Center));
            }
            field_mark::paint(ui, TOOL_FIELD, control);
        }
        if t_idx != before
            && let Some(t) = tools.get(t_idx)
        {
            state.put_tool_in_draft(t);
        }
    }
}

/// Flow v2 slice 38: the tool can come from the library, on this page.
pub(super) fn library_door(ui: &mut Ui, state: &mut State) {
    if layout::button(ui, CHOOSE).on_hover_text("Pick a tool of the library for this operation; the document gets it when it does not have it").clicked() {
        let name = state.op_ui.name.clone();
        state.choose_tool_for(ToolUse::Operation(name));
    }
}

/// The Source and Setup rows (call inside a property grid).
pub(super) fn link_rows(ui: &mut Ui, state: &mut State, target: &str, live: Option<&Operation>) {
    // Source: the stock, one of the user's parts, or (for 2D milling,
    // plasma and wire EDM via `sketch_model::admits`) a placed DXF
    // profile in this operation's setup - never a work offset, setup or
    // fixture (user review 2026-11-06, #1863, #1864).
    let op_setup = match live {
        Some(o) => o.setup.clone(),
        None => camcraft_app::setup::active(&state.world),
    };
    let mut src_items = super::super::op_source::source_items(&state.world, op_setup.as_deref(), &state.op_ui.params);
    let models: Vec<String> = src_items.iter().skip(1).cloned().collect();
    let mut s_idx: usize = if state.op_ui.src_kind == 2 {
        src_items.push("Selection".to_owned());
        src_items.len() - 1
    } else if state.op_ui.src_kind != 0 && !state.op_ui.src_name.is_empty() {
        match models.iter().position(|m| *m == state.op_ui.src_name) {
            Some(p) => 1 + p,
            // A model that is gone stays the source until the user takes another.
            None => {
                src_items.push(state.op_ui.src_name.clone());
                src_items.len() - 1
            }
        }
    } else {
        0
    };
    // #7195: Engrave's list ends with "New text…", which opens the text
    // form under this row and leaves the Source as it is.
    let text_entry = super::super::engrave_text::offers_text(&state.op_ui.params).then(|| {
        src_items.push(super::super::engrave_text::NEW_TEXT.to_owned());
        src_items.len() - 1
    });
    let before = s_idx;
    labelled(ui, "Source", "", |ui| combo_owned(ui, "op_src", &mut s_idx, &src_items));
    if s_idx != before && Some(s_idx) == text_entry {
        state.start_engrave_text(target, op_setup.clone());
    } else if s_idx != before {
        match s_idx.checked_sub(1).and_then(|i| models.get(i)) {
            None => {
                state.op_ui.src_kind = 0;
                state.op_ui.src_name.clear();
                state.op_ui.geo.clear();
            }
            Some(m) => {
                state.op_ui.src_kind = 1;
                state.op_ui.src_name = m.clone();
                state.op_ui.geo.clear();
            }
        }
    }
    ui.end_row();

    // Setup membership (M3.2 A): moving is never a stamp edit -
    // SetOperationSetup keeps the stamp and lets the resolved-Z digest
    // say whether the op went Stale. An older project that names no
    // setup has one all the same, so there is nothing to choose.
    let setups = camcraft_app::setup::names(&state.world);
    if setups.is_empty() {
        return;
    }
    let cur = live.and_then(|o| o.setup.clone()).or_else(|| setups.first().cloned());
    let mut s_idx = setups.iter().position(|n| Some(n) == cur.as_ref()).unwrap_or(setups.len());
    let before = s_idx;
    let refs: Vec<&str> = setups.iter().map(String::as_str).collect();
    labelled(ui, "Setup", "", |ui| combo_with_missing(ui, "op_setup", &mut s_idx, &refs, cur.as_deref()));
    if s_idx != before
        && let Some(n) = setups.get(s_idx)
    {
        state.pending.push_back(CommandKind::SetOperationSetup { name: target.to_owned(), setup: Some(n.clone()) });
    }
    ui.end_row();
}

/// The Coolant row (#112), under the tool it feeds: the fluid the post
/// switches on for this operation. An edit of the draft, as each row here. A committed operation only - a draft
/// takes the default (Flood) at creation and offers the row once it
/// exists, so the row never edits a value no command would carry.
pub(super) fn coolant_row(ui: &mut Ui, state: &mut State, live: Option<&Operation>) {
    // #535: a wire EDM flushes with dielectric, which no coolant code
    // of the machine states - no coolant row (the post ignores it).
    if live.is_none() || state.op_ui.params.kind().info().family() == camcraft_app::operation::Family::WireEdm {
        return;
    }
    use camcraft_app::operation::CoolantMode;
    let help = "the cutting fluid the post switches on for this operation - the machine's own code for it; a choice the machine states no code for blocks the post by name";
    let labels: Vec<String> = CoolantMode::ALL.iter().map(|m| m.label().to_owned()).collect();
    let mut idx = CoolantMode::ALL.iter().position(|m| *m == state.op_ui.coolant).unwrap_or(1);
    let before = idx;
    labelled(ui, "Coolant", help, |ui| combo_owned(ui, "op_coolant", &mut idx, &labels));
    if idx != before
        && let Some(m) = CoolantMode::ALL.get(idx)
    {
        state.op_ui.coolant = *m;
    }
    ui.end_row();
}
