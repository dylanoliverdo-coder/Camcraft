//! The Auto row over the app's one seed law (#6888): `auto_opt` draws a
//! field whose `None` is the derived figure, seeds it from the app law
//! (`operation::auto_seed`) when Auto turns off, and holds the toggle off
//! where that law refuses. Split from `form` - the row and the law it
//! asks, not the property grid - because `form` is at the 400-line law.
//! `mod.rs` re-exports it, so every page keeps calling `layout::auto_opt`.
//! Provenance: our own layout code over egui's checkbox and label (the
//! vendored egui 0.36 docs); no vendor material or text.

use egui::{Checkbox, Label, RichText, Ui};

use camcraft_app::operation::Seed;

use super::form::{CTRL_W, prop_row};
use super::kit_button;

/// [`auto_value`](super::form::auto_value) for a field the model keeps as an `Option`: `None` is
/// the derived figure. Auto on writes `None`; off seeds `Some(seed)` for
/// `edit` to draw. Returns whether the value moved this frame.
///
/// `seed` is the app's own law (`operation::auto_seed`, #6888): the page
/// never holds a number of its own. Where the law refuses - a kind without
/// the field, or a seed whose datum this operation does not state - a row
/// on Auto keeps its toggle disabled and says why, so no row ever starts
/// from a stand-in figure. A stated row can always go back to Auto.
pub fn auto_opt(
    ui: &mut Ui,
    label: &str,
    toggle: &str,
    v: &mut Option<f64>,
    derived: &str,
    seed: Seed,
    edit: impl FnOnce(&mut Ui, &mut f64),
) -> bool {
    let before = *v;
    #[cfg(test)]
    super::auto_probe::record(label, &seed);
    // In a card the automatic value stands in the field's place. A law that
    // refuses keeps the row below, which says why.
    if super::in_card(ui) && (v.is_some() || seed.refusal().is_none()) {
        match v {
            Some(x) => {
                if typed_row(ui, label, toggle, derived, |ui| edit(ui, x)).0 {
                    *v = None;
                }
            }
            None => {
                if automatic_row(ui, label, toggle, derived) {
                    *v = seed.number().ok();
                }
            }
        }
        return *v != before;
    }
    prop_row(ui, label, |ui| {
        let mut auto = v.is_none();
        // A refusal stops only Auto -> stated (no number to seed), and the
        // note below says why. Back to Auto writes `None`: no seed needed.
        let locked = auto && seed.refusal().is_some();
        let toggle_box = ui.add_enabled(!locked, Checkbox::new(&mut auto, toggle));
        if auto && !locked {
            // #6443: on Auto the toggle is the row's only control.
            super::field_ring::claim_focus(ui, toggle_box.id);
        }
        if toggle_box.changed() {
            *v = if auto { None } else { seed.number().ok() };
        }
        match v {
            Some(x) => edit(ui, x),
            None => {
                let note = match seed.refusal() {
                    Some(why) => why.to_string(),
                    None => derived.to_owned(),
                };
                ui.add_enabled(false, Label::new(RichText::new(note).weak()));
            }
        }
    });
    *v != before
}

/// The row of an automatic value in a card: one kit button in the field's
/// place says what is worked out, and a click makes the value the user's. A
/// screen reader reads the switch `toggle`, on.
fn automatic_row(ui: &mut Ui, label: &str, toggle: &str, derived: &str) -> bool {
    prop_row(ui, label, |ui| {
        let size = egui::vec2(super::field_width(ui, CTRL_W), solidcraft_ui_kit::row_height());
        let r = ui
            .allocate_ui_with_layout(size, egui::Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                kit_button(ui, true, true, format!("{toggle} \u{b7} {derived}"))
            })
            .inner
            .on_hover_text(format!("{toggle}: {derived}. Click to type your own value."));
        // #6443: it is the row's only control.
        super::field_ring::claim_focus(ui, r.id);
        switch(ui, r.id, toggle, derived, true);
        r.clicked()
    })
}

/// The row of a typed value in a card: the way back to the automatic value (the
/// switch `toggle`, off), then the field, each in its own space. Gives whether
/// the way back was clicked, and the place of the field.
fn typed_row(ui: &mut Ui, label: &str, toggle: &str, derived: &str, edit: impl FnOnce(&mut Ui)) -> (bool, egui::Rect) {
    prop_row(ui, label, |ui| {
        // Before the field: the field stays the last control of the row.
        let r = solidcraft_ui_kit::text_button(ui, toggle, true).on_hover_text(format!("Back to automatic: {derived}"));
        switch(ui, r.id, toggle, derived, false);
        let left = ui.cursor().left();
        edit(ui);
        let row = ui.min_rect();
        (r.clicked(), egui::Rect::from_min_max(egui::pos2(left, row.top()), row.max))
    })
}

/// The node of the automatic value: a switch, as its check box is elsewhere.
fn switch(ui: &Ui, id: egui::Id, toggle: &str, derived: &str, on: bool) {
    ui.ctx().accesskit_node_builder(id, |b| {
        b.set_role(egui::accesskit::Role::CheckBox);
        b.set_label(toggle);
        b.set_description(derived);
        b.set_toggled(if on { egui::accesskit::Toggled::True } else { egui::accesskit::Toggled::False });
    });
}

/// [`super::form::auto_value`] in a card: the model's 0 is automatic.
pub(super) fn card_value(ui: &mut Ui, label: &str, toggle: &str, v: &mut f64, derived: &str, seed: f64, edit: impl FnOnce(&mut Ui, &mut f64)) -> bool {
    let before = *v;
    // #2178: a 0 on the way to a value stays the user's while the field has
    // the focus.
    let hold = ui.make_persistent_id(("camcraft.auto_value_hold", label));
    let held: bool = ui.data(|d| d.get_temp(hold)).unwrap_or(false);
    let mut editing = false;
    if *v == 0.0 && !held {
        if automatic_row(ui, label, toggle, derived) {
            *v = seed;
        }
    } else {
        let (back, field) = typed_row(ui, label, toggle, derived, |ui| edit(ui, v));
        // The focus of this field, and of no other one of the page.
        let focus = ui.memory(|m| m.focused()).and_then(|id| ui.ctx().read_response(id));
        editing = !back && focus.is_some_and(|r| field.contains(r.rect.center()));
        if back {
            *v = 0.0;
        }
    }
    ui.data_mut(|d| {
        if editing {
            d.insert_temp(hold, true);
        } else {
            d.remove::<bool>(hold);
        }
    });
    *v != before
}
