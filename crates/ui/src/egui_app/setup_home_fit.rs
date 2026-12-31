//! Flow v1 design 2.4 on the Setup page: the page never scrolls at the
//! default sizes - when two open groups do not fit the card, the group
//! opened first folds, unless it holds the focus (a value being typed), and
//! never while a pick is armed (its button would leave the page).
//! Provenance: our own page law; no vendor material.

use egui::Ui;

use crate::setup_groups::HomeGroup;
use crate::state::State;

/// After the groups are drawn: fold the first-opened group when the page
/// runs past the card's end, and bring the group that stays into view.
pub(super) fn fold_to_fit(ui: &mut Ui, state: &mut State, spans: &[(HomeGroup, std::ops::Range<f32>)]) {
    if spans.len() < 2 || ui.min_rect().bottom() <= ui.clip_rect().bottom() + 0.5 {
        return;
    }
    if crate::pick_collectors::current(state).is_some() {
        return;
    }
    // The group whose rows hold the focus stays open.
    let focus = ui.ctx().memory(|m| m.focused()).and_then(|id| ui.ctx().read_response(id)).map(|r| r.rect.center().y);
    let keep = focus.and_then(|y| spans.iter().find(|(_, s)| s.contains(&y)).map(|(g, _)| *g));
    if let Some(stays) = state.setup_groups.fold_first_opened(keep) {
        state.setup_groups.reveal = Some(stays);
        ui.ctx().request_repaint();
    }
}
