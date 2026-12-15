//! #6301: the one test pin of a decision prompt's button order. Every prompt
//! test calls it, so the kit order (OK / Cancel / Apply) is checked in one
//! place, the same way `kit_prompt::ask` sets it in one place.
//! Provenance: our own test glue over egui_kittest; no vendor material.

use egui::Rect;
use egui_kittest::kittest::NodeT;

/// Assert that the buttons of the prompt laid out in `modal` stand in the kit
/// order. `order` is the confirm, Cancel and (if any) the left action. In
/// the reading and Tab order they come in that order; on the screen the
/// confirm is rightmost, Cancel stands at its left and the left action is
/// leftmost. `buttons` is every button of the harness, for example
/// `h.get_all_by_role(Role::Button)`; those outside the prompt do not count.
pub(crate) fn assert_kit_order<'t>(modal: Rect, buttons: impl IntoIterator<Item = egui_kittest::Node<'t>>, order: &[&str]) {
    let drawn: Vec<(String, f32)> = buttons
        .into_iter()
        .filter(|b| modal.contains_rect(b.rect()))
        .filter_map(|b| b.accesskit_node().label().map(|label| (label, b.rect().center().x)))
        .filter(|(label, _)| order.contains(&label.as_str()))
        .collect();
    let labels: Vec<&str> = drawn.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(labels, order, "reading and Tab order: the confirm, Cancel, then the left action");
    let x: Vec<f32> = drawn.iter().map(|(_, x)| *x).collect();
    assert!(x.windows(2).all(|w| w[1] < w[0]), "on screen right to left: the confirm, Cancel, the left action ({labels:?} at {x:?})");
}

/// The rect of the prompt drawn with `id` (the id given to `kit_prompt::ask`).
pub(crate) fn prompt_rect(ctx: &egui::Context, id: &str) -> Rect {
    let rect = ctx.memory(|m| m.area_rect(egui::Id::unique(id)));
    assert!(rect.is_some(), "the prompt {id:?} is laid out");
    rect.unwrap_or(Rect::NOTHING)
}
