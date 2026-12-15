//! #4457: holder navigation in the edit form, in the Holders page's
//! taper order. Provenance: our own layout over the existing holder list.

use egui::{Button, Ui};

use super::super::holders;
use crate::state::State;

pub(in crate::egui_app) const HEADING: &str = "Holders by taper";

pub(super) enum Pick {
    User(String),
    BuiltIn(String),
}

/// The editable document rows lead their taper group. Built-in rows
/// open the existing read-only view.
pub(super) fn draw(ui: &mut Ui, state: &mut State, selected: &str, height: f32) -> Option<Pick> {
    let _span = crate::frame_cost::span("ui/tool_library.holder_rail");
    let rows = holders::rows();
    let machine = holders::machine_taper(state);
    let tapers = holders::tapers(&rows, machine.as_deref());
    let user = state.document_holders_by_taper();
    let mut pick = None;
    ui.weak(HEADING);
    egui::ScrollArea::vertical()
        .id_salt("tool_library_holder_rail")
        .auto_shrink([false, false])
        .max_height((height - 24.0).max(80.0))
        .show(ui, |ui| {
            for taper in tapers.iter().copied().chain(user.keys().map(String::as_str).filter(|t| !tapers.contains(t))) {
                ui.strong(holders::group_name(taper));
                if let Some(group) = user.get(taper) {
                    for holder in group {
                        let active = holder.id() == selected;
                        let row = Button::selectable(active, holder.name()).truncate();
                        if ui.add(row).on_hover_text(format!("Edit {}", holder.name())).clicked() && !active {
                            pick = Some(Pick::User(holder.id().to_owned()));
                        }
                    }
                }
                for holder in rows.iter().filter(|r| r.taper == taper) {
                    let row = Button::selectable(false, format!("{} (built-in)", holder.name)).truncate();
                    if ui.add(row).on_hover_text(format!("Open {} (read-only)", holder.name)).clicked() {
                        pick = Some(Pick::BuiltIn(holder.name.clone()));
                    }
                }
            }
        });
    pick
}
