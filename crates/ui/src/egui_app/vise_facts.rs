//! What the setup page says of a built-in vise is what the seat check of the app finds
//! (`camcraft_app::seat_check::facts`), and nothing of its own: a good word stands only
//! where the check has nothing against the vise. The stock of a later setup is the
//! machined one, which the program simulation gives: it is read once for each change of
//! the document (the #2238 frame-cost rule in `crates/ui/AGENTS.md`).
//! Provenance: our own code.

use std::sync::Mutex;

use camcraft_app::held_stock;
use camcraft_app::seat_check::facts::{ViseFact, vise_facts};

use crate::state::State;

/// Below this two lengths are one, mm: the contact of the seat check.
pub(super) const SAME: f64 = held_stock::TOL;

/// The document, its state, and the setup that was read.
type Key = (u64, u64, Option<u64>, Option<String>);

#[derive(Default)]
pub(crate) struct ViseFacts {
    slot: Mutex<Option<(Key, Vec<ViseFact>)>>,
    #[cfg(test)]
    reads: std::sync::atomic::AtomicUsize,
}

/// How many times the stock was read for the vises of a setup.
#[cfg(test)]
pub(super) fn reads(state: &State) -> usize {
    state.holding.facts.reads.load(std::sync::atomic::Ordering::Relaxed)
}

/// What stands true of vise `name` in `setup`; `None` when it is not there.
pub(super) fn of(state: &State, name: &str, setup: Option<&str>) -> Option<ViseFact> {
    // A command moves the history step, and not each one the document version.
    let key = (state.history.identity(), state.doc_version, state.history.top_id(), setup.map(str::to_owned));
    let pick = |all: &[ViseFact]| all.iter().find(|f| f.vise == name).cloned();
    let Ok(mut slot) = state.holding.facts.slot.lock() else { return pick(&read(state, setup)) };
    if slot.as_ref().is_none_or(|(of, _)| *of != key) {
        *slot = Some((key, read(state, setup)));
    }
    slot.as_ref().and_then(|(_, all)| pick(all))
}

fn read(state: &State, setup: Option<&str>) -> Vec<ViseFact> {
    let _span = crate::frame_cost::span("ui/properties.setup.vise");
    #[cfg(test)]
    state.holding.facts.reads.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    vise_facts(&state.world, setup)
}
