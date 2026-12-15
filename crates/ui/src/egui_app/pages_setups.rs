//! #2501: the Setups page and the setup-sheet export row, moved verbatim out of `pages` at the 400-line law; our own port, specced from imgui setup.rs (our code), no HSMWorks material involved.

use super::*;

// --------------------------------------------------------------- setups page

/// The setups list (M3.2 A): the contexts a clamping creates. Clicking a
/// row activates it (undoable - it is the ActiveSetup command), New
/// creates the next named setup, optionally carrying the current one's
/// stock and placed offsets across (the shop's datum transfer, the
/// re-clamp law). The Stock and Work-offset pages always edit the ACTIVE
/// row's furniture, so this page manages context, never geometry.
pub(super) fn setups_page(ui: &mut Ui, state: &mut State) {
    let names = camcraft_app::setup::names(&state.world);
    let active = camcraft_app::setup::active(&state.world);
    if names.is_empty() {
        ui.label(
            "No setups in this document: the one global stock and the \
             G54 WCS act as the first setup.",
        );
        ui.add_space(6.0);
        if ui.button("Create first setup").clicked() {
            state.pending.push_back(CommandKind::CreateSetup {
                name: None,
                datum_from: None,
            });
        }
        super::super::guided_setup::entry(ui, state);
        ui.separator();
        // Workholding and the tool list of the implicit first setup live
        // under its Fixtures and Tool list nodes in the browser (#1197),
        // the same place as in a document with setups.
        ui.label(super::super::setup_pages::WORKHOLDING_POINTER);
        sheet_footer(ui, state);
        return;
    }
    for name in &names {
        let is_active = active.as_deref() == Some(name.as_str());
        ui.horizontal(|ui| {
            if ui.selectable_label(is_active, name).clicked() && !is_active {
                state
                    .pending
                    .push_back(CommandKind::ActivateSetup(Some(name.clone())));
            }
            if is_active {
                ui.label("(active)");
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Delete").clicked() {
                    state
                        .pending
                        .push_back(CommandKind::DeleteSetup(name.clone()));
                }
                // Alignment, work offset, workholding and tools live on
                // the setup's own page: one click from here (#1104).
                if ui.small_button("Open page").clicked() {
                    // Activate it too, as the browser's Stock row does: the
                    // fixture and tool pages edit only the active setup.
                    super::super::browser_pane::focus(state, name);
                    actions::target(
                        state,
                        UiTarget::SetupNode(name.clone(), crate::state::SetupPage::Settings),
                    );
                }
            });
        });
        if let Some(def) = camcraft_app::setup::def_of(&state.world, name) {
            let placed = if camcraft_app::setup::wcs_entity(&state.world, Some(name.as_str())).is_some() {
                "placed"
            } else {
                "not placed"
            };
            let mut line = format!("    stock {}, WCS {placed}", def.stock);
            if !def.datum_from.is_empty() {
                line.push_str(&format!(", datum from {}", def.datum_from));
            }
            ui.label(line);
        }
    }
    ui.separator();
    ui.horizontal(|ui| {
        ui.checkbox(&mut state.setups_ui.datum, "Carry stock and WCS over");
        if ui.button("New setup").clicked() {
            let datum_from = if state.setups_ui.datum {
                active.clone()
            } else {
                None
            };
            state.pending.push_back(CommandKind::CreateSetup {
                name: None,
                datum_from,
            });
            state.setups_ui.datum = false;
        }
    });
    super::super::guided_setup::entry(ui, state);
    ui.separator();
    sheet_footer(ui, state);
    ui.label(
        "Each setup's alignment, work offset, fixtures and tool list are on its own          Setup page in the browser (Open page).",
    );
}

/// The setup-sheet export row (M3.2 stage D). Writing a sheet is a
/// read of the document plus a file write - like posting - so the
/// button queues the dialog arm and nothing touches the history.
pub(in crate::egui_app) fn sheet_footer(ui: &mut Ui, state: &mut State) {
    ui.horizontal(|ui| {
        if crate::browser_files::button(ui, state.browser_refusal_of(&CommandKind::SetupSheetDialog), "Export setup sheets…", "") {
            state.pending.push_back(CommandKind::SetupSheetDialog);
        }
        ui.label("(one page per setup, text)");
    });
}
