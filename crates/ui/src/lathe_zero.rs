//! The proposed work zero of a lathe setup in the window (`spindle_zero`):
//! the page shows it with a button, and nothing is placed before the click.
//! The fit reads each facet of the part, so one answer is kept for the state
//! of the document.
//! Provenance: our own design; no vendor material.

use std::cell::RefCell;

use camcraft_app::geometry::Point3;
use camcraft_app::{model, setup};

use crate::state::{CommandKind, State};

/// What an answer is good for: the document, its version and the setup.
type Key = (u64, u64, Option<String>);

thread_local! {
    static LAST: RefCell<Option<(Key, Option<Point3>)>> = const { RefCell::new(None) };
}

/// The words of a proposed zero.
pub(crate) const PROPOSED: &str = "proposed: spindle axis, front face";
/// The button that places it.
pub(crate) const USE: &str = "Use this work zero";

/// The words of a zero that stands there.
const PLACED: &str = "spindle axis, front face";

/// The proposal of the setup `ctx`, if it has one: its zero is not placed.
pub(crate) fn proposal(state: &State, ctx: Option<&str>) -> Option<Point3> {
    setup::wcs_entity(&state.world, ctx).is_none().then(|| spindle_zero(state, ctx)).flatten()
}

/// Where the setup's zero stands, when that is the proposed place. The turning
/// law refuses a radial miss above 0.0005 mm, so the words end below it.
pub(crate) fn placed_words(state: &State, ctx: Option<&str>) -> Option<&'static str> {
    let at = setup::wcs_entity(&state.world, ctx).and_then(|e| model::transform_of(&state.world, &e))?.pos;
    let z = spindle_zero(state, ctx)?;
    [at.x - z.x, at.y - z.y, at.z - z.z].iter().all(|d| d.abs() < 4e-4).then_some(PLACED)
}

fn spindle_zero(state: &State, ctx: Option<&str>) -> Option<Point3> {
    let key = (state.history.identity(), state.doc_version, ctx.map(str::to_owned));
    if let Some(hit) = LAST.with_borrow(|l| l.as_ref().filter(|(k, _)| *k == key).map(|(_, p)| *p)) {
        return hit;
    }
    let found = camcraft_app::operation::spindle_zero(&state.world, ctx);
    LAST.set(Some((key, found)));
    found
}

/// Place the active setup's zero at `p`, one undo step.
pub(crate) fn place(state: &mut State, p: Point3) {
    state.pending.push_back(CommandKind::SetWcs { pos: [p.x, p.y, p.z], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
}

#[cfg(test)]
#[path = "lathe_zero_tests.rs"]
mod tests;
