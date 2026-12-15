//! #6238: the Issues card rows of the post gate's stock-sim clause, before
//! Post. A gouge that only the stock simulation finds is stored on no
//! toolpath, so no operation row reports it; this row fails with the gate's
//! own text. A line the simulation did not judge is a Note row. The sim runs
//! only where the collision check would otherwise pass (every operation
//! judged, no stored hit: the Checks tab's rule), and one run, cached by the
//! Checks rows' key (`checks_cache`), serves the card and the Checks tab.
//! The post gate runs its own sim and never reads this cache.
//! Provenance: our own code; no HSMWorks material involved.

use std::sync::{Arc, Mutex};

use camcraft_app::posting::{self, NOT_JUDGED, SimClause};

use super::checks;
use super::checks_cache::Key;
use super::rows::{Fix, IssueRow, Level};
use crate::state::State;

/// The one cached sim reading: the key it was read at, and the clause, or
/// `None` where the collision check does not pass and the sim did not run.
#[derive(Default)]
pub(crate) struct SimRows {
    slot: Mutex<Option<(Key, Option<Arc<SimClause>>)>>,
    /// How many times the sim ran (the counter test reads it).
    #[cfg_attr(not(test), allow(dead_code))]
    runs: Mutex<usize>,
}

impl SimRows {
    /// How many times the sim ran.
    #[cfg(test)]
    pub(crate) fn runs(&self) -> usize {
        self.runs.lock().map_or(0, |n| *n)
    }
}

fn read(state: &State) -> Option<Arc<SimClause>> {
    if !checks::collision_passes(state) {
        return None;
    }
    let _span = crate::frame_cost::span("issues_sim");
    if let Ok(mut n) = state.checks_cache.sim.runs.lock() {
        *n += 1;
    }
    Some(Arc::new(posting::sim_clause(&state.world)))
}

/// The sim clause of the program as it stands, from the cache while the
/// Checks rows' inputs are unchanged; `None` where the collision check does
/// not pass (its own rows say why).
pub(crate) fn clause(state: &State) -> Option<Arc<SimClause>> {
    let key = Key::of(state);
    match state.checks_cache.sim.slot.lock() {
        Ok(mut slot) => match slot.as_ref() {
            Some((k, sim)) if *k == key => sim.clone(),
            _ => {
                let sim = read(state);
                *slot = Some((key, sim.clone()));
                sim
            }
        },
        Err(_) => read(state),
    }
}

/// The rows of one clause: the gate's refusal fails, a line the sim did
/// not judge is a note (said once, where the refusal does not already say it).
fn rows_of(sim: &SimClause) -> Vec<IssueRow> {
    let mut out = Vec::new();
    if let Some(p) = &sim.problem {
        let cause = format!("The post gate refuses: {p}. Nothing can be posted until it is fixed.");
        out.push(IssueRow { level: Level::Failed, cause, fix: Fix::ShowChecks, op: None });
    }
    if let Some(line) = &sim.not_judged
        && !sim.problem.as_deref().is_some_and(|p| p.contains(line.as_str()))
    {
        let line = line.strip_prefix(NOT_JUDGED).map_or(line.as_str(), |rest| rest.trim_start_matches(':').trim());
        let cause = format!("The stock simulation did not judge every line: {line}.");
        out.push(IssueRow { level: Level::Note, cause, fix: Fix::ShowChecks, op: None });
    }
    out
}

/// Add the sim rows of the program.
pub(crate) fn collect(state: &State, out: &mut Vec<IssueRow>) {
    if let Some(sim) = clause(state) {
        out.extend(rows_of(&sim));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_fails_and_a_line_not_judged_is_a_note() {
        let sim = SimClause { problem: Some("gouge: worst 1 mm".into()), not_judged: Some("note: carry engine".into()) };
        let rows = rows_of(&sim);
        assert_eq!(rows.iter().map(|r| r.level).collect::<Vec<_>>(), [Level::Failed, Level::Note], "{rows:?}");
        assert!(rows[0].cause.contains("gouge: worst 1 mm"), "{rows:?}");
        assert!(rows[1].cause.contains("note: carry engine"), "{rows:?}");
        let line = format!("{NOT_JUDGED}: no stock");
        let refused = SimClause { problem: Some(format!("{line} - and Pocket1 is stale; refusing")), not_judged: Some(line) };
        let rows = rows_of(&refused);
        assert_eq!(rows.len(), 1, "the refusal already says the line: {rows:?}");
        let note = rows_of(&SimClause { problem: None, not_judged: Some(format!("{NOT_JUDGED}: no stock")) });
        assert_eq!(note.len(), 1, "{note:?}");
        assert_eq!(note[0].level, Level::Note);
        assert_eq!(note[0].cause, "The stock simulation did not judge every line: no stock.");
        assert!(rows_of(&SimClause::default()).is_empty());
    }
}
