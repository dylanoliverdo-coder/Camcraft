//! #8438: a stored work zero that sits off the material an earlier setup left.
//! Provenance: our own Issues row. No vendor material.

use camcraft_app::setup;

use super::rows::{Fix, IssueRow, Level};
use crate::state::State;

pub(crate) fn collect(state: &State, out: &mut Vec<IssueRow>) {
    for name in setup::names(&state.world) {
        let Some(cause) = crate::stock_corner_cache::off_line(state, &name) else {
            continue;
        };
        out.push(IssueRow {
            level: Level::Review,
            cause,
            fix: Fix::ChooseOffset(name),
            op: None,
            say: Default::default(),
        });
    }
}

/// Tests: does the Work zero group of the setup page have a tick for `setup`?
#[cfg(test)]
pub(crate) fn ticked(state: &State, setup: &str) -> bool {
    use crate::egui_app::{op_page::groups::Check, setup_home::checklist::work_zero};
    work_zero(state, Some(setup)).0 == Check::Set
}
