//! The Stock page's single-line text form (#2679), over `InsertText`;
//! its fields are the Engrave page's too (#7195).
//! Provenance: our own UI for the repository's stock profile workflow.

use egui::Ui;

use crate::pick_collectors::{self, Collector};
use crate::state::{CommandKind, State};

use super::fields::{num_plain_valid, num_valid};
use super::layout::{CTRL_W, button, button_enabled, keep_scroll_gutter, note, prop_row, text_row};
use super::pick_button::collect_button;

pub(super) fn text_button(ui: &mut Ui, state: &mut State, disabled_help: Option<&str>) {
    if state.sketch_ui.text.is_none() {
        let add = button_enabled(ui, disabled_help.is_none(), "Add text…");
        if let Some(why) = disabled_help {
            add.on_disabled_hover_text(why);
        } else if add
            .on_hover_text("Make a single-line profile for Engrave")
            .clicked()
        {
            state.start_text_profile();
        }
    }
}

pub(super) fn text_form(ui: &mut Ui, state: &mut State, disabled_help: Option<&str>) {
    let _span = crate::frame_cost::span("ui/stock.text_form");
    let Some(can_insert) = text_fields(ui, state, disabled_help) else {
        return;
    };
    ui.horizontal(|ui| {
        if button_enabled(ui, can_insert, "Insert text").clicked() {
            let Some(draft) = state.sketch_ui.text.as_mut() else {
                return;
            };
            draft.picking = false;
            state.pending.push_back(CommandKind::InsertTextProfile {
                setup: draft.setup.clone(),
                options: draft.options.clone(),
            });
        }
        if button(ui, "Cancel").clicked() {
            state.sketch_ui.text = None;
        }
    });
}

/// The form's fields and its Pick on stock (#7195: the Stock page's and
/// the Engrave page's). `None` without a draft; else whether the draft can
/// be placed.
pub(super) fn text_fields(ui: &mut Ui, state: &mut State, disabled_help: Option<&str>) -> Option<bool> {
    let u = state.units();
    let draft = state.sketch_ui.text.as_mut()?;
    if disabled_help.is_some() {
        draft.picking = false;
    }
    let options = &mut draft.options;
    let valid = ui
        .scope(|ui| {
            // The scroll area can grow its content width beyond the visible pane.
            let visible_width = (ui.clip_rect().right() - ui.cursor().left()).max(0.0);
            ui.set_max_width(ui.available_width().min(visible_width));
            keep_scroll_gutter(ui, 0.0);
            text_row(ui, "Text", &mut options.text, "stock_text", CTRL_W)
                .on_hover_text("Capital letters, digits, spaces and - _ . : / # + = ( )");
            let mut valid = true;
            for (label, value) in [
                ("Cap height", &mut options.height),
                ("Letter spacing", &mut options.letter_spacing),
                ("Stock X", &mut options.x),
                ("Stock Y", &mut options.y),
            ] {
                valid &= prop_row(ui, label, |ui| num_valid(ui, u, value));
            }
            valid
                & prop_row(ui, "Angle (deg)", |ui| {
                    num_plain_valid(ui, &mut options.angle_deg)
                })
        })
        .inner;
    let picking = draft.picking;
    let can_insert = valid && disabled_help.is_none() && !options.text.trim().is_empty();
    if let Some(why) = disabled_help {
        note(ui, why);
    } else {
        if collect_button(ui, Collector::Text, picking, "Pick on stock")
            .on_hover_text("Pick the left end of the text baseline on the stock top")
            .clicked()
        {
            if !picking {
                pick_collectors::activate(state, Collector::Text);
                *state.status = "Click the top face of the stock to set X and Y.".into();
            } else {
                *state.status = "Stopped picking the text position.".into();
            }
            if let Some(draft) = state.sketch_ui.text.as_mut() {
                draft.picking = !picking;
            }
        }
        if state.text_pick_collecting() {
            note(ui, "Click the top face of the stock to set X and Y.");
        }
    }
    Some(can_insert)
}
