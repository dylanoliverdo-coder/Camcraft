//! A "Fixed value" height is a plane in the part (flow slice 2b): it is typed
//! and shown as a program Z, and the document keeps its model Z. When the work
//! zero is placed or moved, the plane stays in the part and the number on the
//! screen changes. The status line says so, once, with the numbers of the
//! first height, so that no typed number changes without a word.
//!
//! Provenance: our own page law; no vendor material.

use camcraft_app::operation::{self, HeightReference, OpParams};
use camcraft_app::schema::Operation;
use camcraft_app::{model, setup, units};

use crate::egui_app::heights_row::{field_shift, program_z};
use crate::state::State;

/// Where the Z of each work zero was at the last look, for one document.
#[derive(Default)]
pub(crate) struct ZeroSeen {
    document: u64,
    version: Option<u64>,
    zeros: Vec<(String, f64)>,
}

/// The setups that heights resolve in; `""` is the unnamed one.
fn contexts(state: &State) -> Vec<String> {
    let names = setup::names(&state.world);
    if names.is_empty() { vec![String::new()] } else { names }
}

fn ctx(name: &str) -> Option<&str> {
    Some(name).filter(|n| !n.is_empty())
}

impl State {
    /// After the commands of a frame: say it when a work zero moved under
    /// fixed heights. Runs only when the document changed.
    pub(crate) fn note_moved_zero(&mut self) {
        let document = self.history.identity();
        if self.follow.zeros.version == Some(self.doc_version) && self.follow.zeros.document == document {
            return;
        }
        let zeros: Vec<(String, f64)> = contexts(self)
            .into_iter()
            .filter_map(|n| program_z(&self.world, ctx(&n), 0.0).map(|z| (n, -z)))
            .collect();
        let before = std::mem::replace(&mut self.follow.zeros, ZeroSeen { document, version: Some(self.doc_version), zeros });
        if before.document != document || before.version.is_none() {
            return;
        }
        let moved = self.follow.zeros.zeros.iter().filter_map(|(name, now)| {
            let was = before.zeros.iter().find(|(n, _)| n == name)?.1;
            ((was - now).abs() > 1e-9).then(|| self.fixed_heights_note(name, was, *now)).flatten()
        });
        if let Some(note) = moved.collect::<Vec<_>>().into_iter().reduce(|a, b| format!("{a}; {b}")) {
            *self.status = if self.status.is_empty() { note } else { format!("{} - {note}", self.status.as_str()) };
        }
    }

    /// "2 fixed heights keep their place in the part: Z -40.000 is now Z
    /// -60.000"; `None` when no operation of the setup has one.
    fn fixed_heights_note(&self, name: &str, was: f64, now: f64) -> Option<String> {
        let mut found = Vec::new();
        for (_, e) in setup::operation_order(&self.world) {
            let Some(op) = model::operation_of(&self.world, &e) else { continue };
            let Operation { setup: declared, params, .. } = &op;
            if ctx(name).is_some_and(|n| !setup::belongs(&self.world, declared.as_deref(), n)) {
                continue;
            }
            // The clearance and retract of these kinds are radii about the
            // rotation axis: no work zero moves them.
            if matches!(params, OpParams::RotaryFlow { .. } | OpParams::RotaryGuided { .. }) {
                continue;
            }
            // A tilted height is measured from its own plane, not the zero: no
            // move of the zero changes it, whatever the numbers are.
            let upright = operation::OpFrame::new(declared.clone(), params.tilt()).checked_frame().is_ok_and(|f| f.is_none_or(|f| f.is_upright()));
            if !upright {
                continue;
            }
            params.for_each_height(|h| {
                if h.reference == HeightReference::Fixed && field_shift(&self.world, declared.as_deref(), params.tilt(), &h) == now {
                    found.push(h.offset);
                }
            });
        }
        let first = *found.first()?;
        let u = self.units();
        let z = |zero: f64| units::len_signed(first - zero, u, 3);
        let count = if found.len() == 1 { "1 fixed height keeps its place".to_owned() } else { format!("{} fixed heights keep their place", found.len()) };
        Some(format!("{count} in the part: Z {} is now Z {}", z(was), z(now)))
    }
}

#[cfg(test)]
#[path = "state_heights_follow_tests.rs"]
mod tests;
