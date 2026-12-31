//! The row of the WCS page with the work zero that a lathe setup proposes.
//! Provenance: our own page design; no vendor material.

use egui::Ui;

use camcraft_app::units::{self, Unit};

use crate::state::State;

/// The work zero that a lathe setup proposes, and the button that places it.
pub(super) fn proposal_row(ui: &mut Ui, state: &mut State, u: Unit, active: Option<&str>) {
    let Some(p) = crate::lathe_zero::proposal(state, active) else { return };
    let at = [p.x, p.y, p.z].map(|v| units::len(v, u, 3));
    ui.label(format!("{}: X {} \u{b7} Y {} \u{b7} Z {} {}", crate::lathe_zero::PROPOSED, at[0], at[1], at[2], u.suffix()));
    let hover = "Put the work zero on the part's axis at its front face. The turning operations need it there";
    if super::layout::kit_primary(ui, true, crate::lathe_zero::USE).on_hover_text(hover).clicked() {
        crate::lathe_zero::place(state, p);
    }
}
