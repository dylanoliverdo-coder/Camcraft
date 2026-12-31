//! The page of an operation fits its card: when a group opens and the open
//! groups do not fit, the ones that were opened before it fold. Never a group
//! that holds the focus, never while a pick is armed (its button would leave
//! the page, and the pick with it), and never while the page holds an edit
//! that is not applied (the fold would hide what Apply lands).
//! Provenance: our own page law; no vendor material.

use camcraft_app::operation::OpType;
use egui::Ui;

use crate::state::State;

/// After the groups are drawn, with the span of each open one.
pub(super) fn fold_to_fit(ui: &Ui, state: &mut State, kind: OpType, spans: &[(usize, std::ops::Range<f32>)]) {
    let fits = ui.min_rect().bottom() <= ui.clip_rect().bottom() + 0.5;
    if spans.len() < 2 || fits || state.has_page_edits() || crate::pick_collectors::current(state).is_some() {
        return;
    }
    let focus = ui.memory(|m| m.focused()).and_then(|id| ui.ctx().read_response(id)).map(|r| r.rect.center().y);
    let keep = focus.and_then(|y| spans.iter().find(|(_, s)| s.contains(&y)).map(|(g, _)| *g));
    if state.op_groups.fold_to_last(kind, keep) {
        ui.ctx().request_repaint();
    }
}
