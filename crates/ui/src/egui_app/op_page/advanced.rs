//! The third level of a group of the operation page (ops proposal 3.1):
//! rows that most jobs leave as they are - entry feeds, retract, corner
//! options, the order of cuts, lead sizes - stand behind one "Advanced"
//! fold at the end of their group, folded by default. They edit the same
//! data; a fix or a search that names one of them opens the fold
//! (`field_mark`, `field_find`), and so does a post that waits for one.
//!
//! Kit gap: the kit has no plain disclosure row; this one is composed of
//! the kit's `disclosure` chevron and a caption, as the group header is.
//!
//! Provenance: our own page design over the ops proposal; behaviour of
//! folded advanced settings is common UI practice, no vendor material.

use egui::{Align2, FontId, Id, Sense, Ui, Vec2};

use camcraft_app::operation::OpType;

use crate::state::State;

use super::super::op_tabs::{SEC_FEEDS, SEC_HEIGHTS, SEC_PASSES, adv};

/// The accessible name of the fold row.
pub(crate) const ADVANCED: &str = "Advanced";

/// The rows each kind keeps behind "Advanced", by group (the section of its
/// tab page), as the labels the rows carry. A kind or group not listed has
/// no Advanced fold.
const ROWS: &[(OpType, usize, &[&str])] = &[
    (OpType::Face, SEC_FEEDS, &["Plunge feed"]),
    (OpType::Contour, SEC_FEEDS, &["Plunge feed"]),
    (OpType::Contour, SEC_HEIGHTS, &["Retract"]),
    (OpType::Contour, SEC_PASSES, &["Arc turns at corners"]),
    (OpType::Pocket, SEC_FEEDS, &["Plunge feed"]),
    (OpType::Pocket, SEC_PASSES, &["Arc turns at corners and links", "Pass starts at"]),
];

/// The labels of the Advanced rows of `kind` in section `sec`.
#[must_use]
pub(crate) fn rows(kind: OpType, sec: usize) -> &'static [&'static str] {
    ROWS.iter().find(|(k, s, _)| *k == kind && *s == sec).map_or(&[], |(_, _, l)| l)
}

fn key(sec: usize) -> Id {
    Id::unique("op_page_advanced").with(sec)
}

/// The fold of section `sec` at the end of its group: a row that opens and
/// folds it, then (open) the section's Advanced rows through `draw`.
/// Nothing for an Advanced pass itself, or a group with no Advanced rows.
pub(in crate::egui_app) fn fold(ui: &mut Ui, state: &mut State, sec: usize, draw: fn(&mut Ui, &mut State, usize)) {
    let labels = rows(state.op_ui.params.kind(), sec);
    if labels.is_empty() {
        return;
    }
    let ctx = ui.ctx().clone();
    // A search for one of its rows, or a fix that marks one, opens the fold.
    let wanted = super::super::layout::field_find::pending(&ctx).is_some_and(|l| labels.contains(&l))
        || labels.iter().any(|l| super::super::layout::field_mark::is(&ctx, l) || super::super::layout::field_mark::is(&ctx, &format!("{l} Z")));
    // The post waits for the plunge feed of a slow tool (#9497): its row is not hidden then.
    let wanted = wanted || (sec == SEC_FEEDS && waits_for_plunge(state));
    let mut open = wanted || ui.ctx().data(|d| d.get_temp::<bool>(key(sec))).unwrap_or(false);
    if header(ui, open).on_hover_text(labels.join(", ")).clicked() {
        open = !open;
    }
    ui.ctx().data_mut(|d| d.insert_temp(key(sec), open));
    if open {
        draw(ui, state, adv(sec));
    }
}

/// Does the post wait for the plunge feed of the operation that is open?
fn waits_for_plunge(state: &State) -> bool {
    let open = state.op_ui.to_store().1;
    let find = |name: &str| camcraft_app::model::find_by_name(&state.world, name);
    let op = find(&state.op_ui.name).filter(|_| open.plunge_feed).and_then(|e| camcraft_app::model::operation_of(&state.world, &e));
    op.and_then(|op| Some((find(&op.tool).and_then(|e| camcraft_app::model::tool_of(&state.world, &e))?, op)))
        .is_some_and(|(tool, op)| camcraft_app::open_feeds::held(&state.world, &op, open, &tool).is_some())
}

/// The row of the fold: its chevron and its word. The setup page has the same one.
pub(in crate::egui_app) fn header(ui: &mut Ui, open: bool) -> egui::Response {
    let h = ui.spacing().interact_size.y;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::click());
    let painter = ui.painter_at(rect);
    let ink = if resp.hovered() { ui.visuals().strong_text_color() } else { ui.visuals().weak_text_color() };
    super::super::icons::ensure_kit_icons();
    solidcraft_ui_kit::disclosure(&painter, egui::pos2(rect.left() + 8.0, rect.center().y), open, ink);
    let font = FontId::proportional(solidcraft_theme::Tokens::get().font_caption);
    painter.text(egui::pos2(rect.left() + 18.0, rect.center().y), Align2::LEFT_CENTER, ADVANCED, font, ink);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ADVANCED));
    ui.ctx().accesskit_node_builder(resp.id, |b| b.set_expanded(open));
    resp
}

/// Open the Advanced fold of every group (tests that read every row).
#[cfg(test)]
pub(crate) fn open_all(ctx: &egui::Context) {
    ctx.data_mut(|d| (0..8).for_each(|sec| { d.insert_temp(key(sec), true); }));
}

#[cfg(test)]
#[path = "advanced_tests.rs"]
mod tests;
