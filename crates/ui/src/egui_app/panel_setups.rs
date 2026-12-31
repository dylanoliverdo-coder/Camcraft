//! The small dialog that asks for the name of a panel setup (#2339, #9758).
//! Everything else of the old Panel setups window is in the View menu now:
//! each saved setup by name (a click loads it), Delete setup, the auto-load
//! switch and Reset to default. The dialog is the kit's window over the dock
//! (#5958), closed by default (`state.panel_setups_open` is false on a fresh
//! State) and opened by View > Save current setup.
//!
//! The dock belongs to the shell, so this dialog never reads or swaps it: Save
//! files one `PanelSetupAsk`, and `workspace::setups` answers it on the same
//! frame.
//! Provenance: our own layout, specced from the egui docs; no HSMWorks
//! material involved.

use egui::{Button, Context, Id, TextEdit};

use crate::state::{PanelSetupAsk, State};

/// The title of the dialog.
pub(crate) const TITLE: &str = "Save current setup";
/// The button of the dialog: "Replace" while the typed name is saved already.
pub(crate) const SAVE: &str = "Save";
pub(crate) const REPLACE: &str = "Replace";

pub(crate) fn window(ctx: &Context, state: &mut State) {
    if !state.panel_setups_open {
        return;
    }
    // The answer of the save that the dialog asked for comes before the window is drawn: a save
    // that worked leaves no frame of an empty dialog.
    if saved(ctx, state) {
        return;
    }
    // #5958: the kit's window; its title row and Escape close it.
    let closed = super::kit_window::closable(ctx, Id::unique("panel-setups"), ("settings", TITLE), 320.0, |ui| body(ui, state));
    if closed {
        state.panel_setups_open = false;
        let (waits, refused) = ids();
        ctx.data_mut(|d| {
            d.remove::<bool>(waits);
            d.remove::<String>(refused);
        });
    }
}

/// The Issues row of a save that was refused (the file did not write); the dialog shows it.
pub(crate) const SAVE_AREA: &str = "Panel setup save";

/// The memory of the dialog: a save waits for its answer, and the reason of a refusal.
fn ids() -> (Id, Id) {
    (Id::unique("camcraft-panel-setup-waits"), Id::unique("camcraft-panel-setup-refused"))
}

/// The answer of the save that this dialog asked for (the shell took the ask in a frame): a refusal
/// is kept for the field, a save that worked closes the dialog with an empty name. Returns whether
/// the dialog closed.
fn saved(ctx: &Context, state: &mut State) -> bool {
    let (waits, refused) = ids();
    if state.panel_setup_ask.is_some() || ctx.data(|d| d.get_temp::<bool>(waits)).is_none() {
        return false;
    }
    ctx.data_mut(|d| d.remove::<bool>(waits));
    match state.issues_view.reasons.get(SAVE_AREA).map(str::to_owned) {
        Some(why) => {
            ctx.data_mut(|d| d.insert_temp(refused, why));
            false
        }
        None => {
            state.setup_name_draft.clear();
            state.panel_setups_open = false;
            true
        }
    }
}

/// The dialog does not close before the save is known: a refusal stays under the field.
fn body(ui: &mut egui::Ui, state: &mut State) {
    let (waits, refused) = ids();
    ui.label("Save the open panels with their sides, sizes and tab order, under a name.");
    ui.add_space(6.0);
    let typed = state.setup_name_draft.trim().to_owned();
    // A name that the save would refuse says why while it is typed.
    let bad = if typed.is_empty() { None } else { camcraft_app::prefs::setup_name(&typed).err() };
    let named = !typed.is_empty() && bad.is_none();
    let asked = state.panel_setup_ask.is_some();
    ui.horizontal(|ui| {
        let lab = ui.label("Name");
        ui.add(TextEdit::singleline(&mut state.setup_name_draft).hint_text("My setup").desired_width(180.0)).labelled_by(lab.id);
        // A saved setup of this name is replaced with no question: the button says so.
        let replaces = state.panel_setups.find(&typed).is_some();
        let (word, hint) = match (named, replaces) {
            (false, _) => (SAVE, "Type a name for the setup first"),
            (true, false) => (SAVE, "Save the open panels under this name"),
            (true, true) => (REPLACE, "A saved setup has this name: replace it with the open panels"),
        };
        if ui.add_enabled(named && !asked, Button::new(word)).on_hover_text(hint).clicked() {
            ui.data_mut(|d| {
                d.insert_temp(waits, true);
                d.remove::<String>(refused);
            });
            state.panel_setup_ask = Some(PanelSetupAsk::Save(typed.clone()));
        }
    });
    let why = bad.or_else(|| ui.data(|d| d.get_temp::<String>(refused)));
    if let Some(why) = why {
        super::error_text::error_text(ui, ui.visuals().error_fg_color, &why);
    }
}
