//! How the part lies, before any vise: "Part turned 0° / 90° / 180° / 270°" and
//! "Turn over" in the Stock group. A choice turns the part, and the stock that
//! follows it, about its middle from where it lies. Each built-in vise that holds
//! the stock closes on it again (`TurnInVise`): one undo step. A part at another
//! angle says so in words, and is turned under Work zero > Advanced.
//! Provenance: our own rows over this repo's part turn; turning a part to suit the
//! vise is public shop practice.

use egui::Ui;

use camcraft_app::commands::vise_turn_place::{part_angles, part_lies};

use crate::state::{CommandKind, HoldingCmd, State};

use super::super::layout::{Look, Seg, button, kit_segments, note, prop_row};

/// The rows' labels.
pub(in crate::egui_app) const PART_TURNED: &str = "Part turned";
pub(in crate::egui_app) const TURN_OVER: &str = "Turn over";
/// The two buttons of the second row: the words, the accessible name, the turn.
const OVERS: [(&str, &str, [f64; 3]); 2] = [("Over X", "Turn over X", [180.0, 0.0, 0.0]), ("Over Y", "Turn over Y", [0.0, 180.0, 0.0])];
/// What the row says of a part that lies on its top.
const UPSIDE_DOWN: &str = "The part lies upside down.";

/// How the part of `setup` lies, in words: "90°", "upside down, 0°". Each other turn
/// is three angles, and a small one is not zero.
pub(in crate::egui_app) fn words(state: &State, setup: &str) -> String {
    match part_lies(&state.world, setup) {
        Some((false, deg)) => format!("{deg}\u{b0}"),
        Some((true, deg)) => format!("upside down, {deg}\u{b0}"),
        None => part_angles(&state.world, setup),
    }
}

/// The two rows in the Stock group of `setup`.
pub(super) fn rows(ui: &mut Ui, state: &mut State, setup: &str) {
    let lies = part_lies(&state.world, setup);
    let mut by = None;
    match lies {
        Some((down, now)) => {
            let mut want = now;
            let opts = [Seg::new(0_u16, "0°"), Seg::new(90, "90°"), Seg::new(180, "180°"), Seg::new(270, "270°")];
            if prop_row(ui, PART_TURNED, |ui| kit_segments(ui, PART_TURNED, &mut want, &opts, Look::Inline)) && want != now {
                let deg = f64::from((want + 360 - now) % 360);
                by = Some([0.0, 0.0, if deg > 180.0 { deg - 360.0 } else { deg }]);
            }
            if down {
                note(ui, UPSIDE_DOWN);
            }
        }
        None => {
            prop_row(ui, PART_TURNED, |ui| ui.add(egui::Label::new(words(state, setup)).wrap()));
        }
    }
    prop_row(ui, TURN_OVER, |ui| {
        ui.horizontal(|ui| {
            for (label, name, angles) in OVERS {
                let r = button(ui, label).on_hover_text(format!("{name}: the part turns by 180\u{b0} about its middle, from where it lies"));
                if super::super::fields::named(r, name).clicked() {
                    by = Some(angles);
                }
            }
        });
    });
    if let Some(angles) = by {
        state.pending.push_back(CommandKind::Holding(HoldingCmd::Turn { setup: setup.to_owned(), angles }));
    }
}

#[cfg(test)]
#[path = "part_turn_tests.rs"]
mod tests;
