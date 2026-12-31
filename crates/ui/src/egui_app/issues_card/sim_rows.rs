//! #6238: the Issues card rows of the post gate's stock-sim clause, before
//! Post. A gouge that only the stock simulation finds is stored on no
//! toolpath, so no operation row reports it; this row fails with the gate's
//! own text. A single identified operation opens from the row, while an
//! issue without a single target opens Checks. A line the simulation did
//! not judge is a Note row. The sim runs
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

/// The operation whose cut the stock simulation refuses: its path can be up
/// to date, and it stops the post all the same.
pub(crate) fn held_operation(state: &State) -> Option<String> {
    clause(state).filter(|sim| sim.problem.is_some()).and_then(|sim| sim.operation.clone())
}

/// Whether a row of the stock simulation says the reason `why`.
pub(super) fn says(state: &State, why: &str) -> bool {
    clause(state).is_some_and(|sim| [&sim.problem, &sim.not_judged].into_iter().flatten().any(|line| line.contains(why)))
}

/// The rows of one clause: the gate's refusal fails, a line the sim did
/// not judge is a note (said once, where the refusal does not already say it).
/// `taken` are the carry reasons that the stock row of a setup (#6300,
/// `stock_reasons`) already says: they are not said twice, and what only
/// this row says stays.
fn rows_of(sim: &SimClause, taken: &[String]) -> Vec<IssueRow> {
    let mut out = Vec::new();
    if let Some(p) = &sim.problem {
        let rest = taken.iter().find_map(|w| p.split_once(&format!("{w} - and ")).map(|(_, rest)| rest));
        let cause = match rest {
            Some(rest) => format!("The post gate refuses: {rest}. Nothing can be posted until it is fixed."),
            None => format!("The post gate refuses: {p}. Nothing can be posted until it is fixed."),
        };
        let fix = sim.operation.clone().map_or(Fix::ShowChecks, Fix::Open);
        out.push(IssueRow { level: Level::Failed, cause, fix, op: None, say: super::rows::Say::stops() });
    }
    if let Some(raw) = &sim.not_judged {
        // #8772: peel the missing-part sentence before asking whether the
        // refusal already says the rest. The refusal is the sim line alone,
        // so a contains of the joined line is always false, and the reason
        // was said twice.
        let mentions_no_part = raw.contains(posting::NO_PART);
        let rest = if mentions_no_part {
            raw.split("; ").filter(|part| *part != posting::NO_PART && !part.is_empty()).collect::<Vec<_>>().join("; ")
        } else {
            raw.clone()
        };
        let reason_already_in_the_refusal = sim.problem.as_deref().is_some_and(|p| {
            let probe = if rest.is_empty() { raw.as_str() } else { rest.as_str() };
            !probe.is_empty() && p.contains(probe)
        });
        if mentions_no_part {
            out.push(IssueRow { level: Level::Note, cause: posting::NO_PART.to_owned(), fix: Fix::ShowChecks, op: None, say: Default::default() });
        }
        if reason_already_in_the_refusal || rest.is_empty() {
            return out;
        }
        let line = rest.strip_prefix(NOT_JUDGED).map_or(rest.as_str(), |tail| tail.trim_start_matches(':').trim());
        let only_said_by_the_stock_row =
            taken.iter().any(|w| line.contains(w.as_str()) && !line.replace(w.as_str(), "").chars().any(char::is_alphanumeric));
        if !only_said_by_the_stock_row {
            let cause = format!("The stock simulation did not judge every line: {line}.");
            out.push(IssueRow { level: Level::Note, cause, fix: Fix::ShowChecks, op: None, say: Default::default() });
        }
    }
    out
}

/// Add the sim rows of the program.
pub(crate) fn collect(state: &State, out: &mut Vec<IssueRow>) {
    if let Some(sim) = clause(state) {
        out.extend(rows_of(&sim, &super::stock_reasons::taken_reasons(state)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_fails_and_a_line_not_judged_is_a_note() {
        let sim = SimClause {
            problem: Some("gouge: worst 1 mm".into()),
            not_judged: Some("note: carry engine".into()),
            operation: None,
        };
        let rows = rows_of(&sim, &[]);
        assert_eq!(rows.iter().map(|r| r.level).collect::<Vec<_>>(), [Level::Failed, Level::Note], "{rows:?}");
        assert!(rows[0].cause.contains("gouge: worst 1 mm"), "{rows:?}");
        assert!(rows[1].cause.contains("note: carry engine"), "{rows:?}");
        let line = format!("{NOT_JUDGED}: no stock");
        let refused = SimClause {
            problem: Some(format!("{line} - and Pocket1 is stale; refusing")),
            not_judged: Some(line),
            operation: None,
        };
        let rows = rows_of(&refused, &[]);
        assert_eq!(rows.len(), 1, "the refusal already says the line: {rows:?}");
        let note = rows_of(&SimClause { not_judged: Some(format!("{NOT_JUDGED}: no stock")), ..SimClause::default() }, &[]);
        assert_eq!(note.len(), 1, "{note:?}");
        assert_eq!(note[0].level, Level::Note);
        assert_eq!(note[0].cause, "The stock simulation did not judge every line: no stock.");
        assert!(rows_of(&SimClause::default(), &[]).is_empty());
    }

    /// #8772: the Issues row is the same sentence the post carries.
    #[test]
    fn a_program_with_no_part_names_that_line_in_issues() {
        let note = rows_of(
            &SimClause { not_judged: Some(posting::NO_PART.to_owned()), ..SimClause::default() },
            &[],
        );
        assert_eq!(note.len(), 1, "{note:?}");
        assert_eq!(note[0].level, Level::Note);
        assert_eq!(note[0].cause, posting::NO_PART);
        assert!(!note[0].say.stops, "a missing part is a note, it stops no post: {note:?}");
    }

    /// #8772: a refusal that already quotes the sim line names the missing
    /// part once. The reason is not a second note.
    #[test]
    fn a_refusal_that_already_says_the_reason_names_the_missing_part_once() {
        let line = format!("{NOT_JUDGED}: no stock");
        let rows = rows_of(
            &SimClause {
                problem: Some(format!("{line} - and Pocket1 is stale; refusing")),
                not_judged: Some(format!("{line}; {}", posting::NO_PART)),
                operation: None,
            },
            &[],
        );
        assert_eq!(rows.iter().map(|r| r.level).collect::<Vec<_>>(), [Level::Failed, Level::Note], "{rows:?}");
        assert_eq!(rows[1].cause, posting::NO_PART);
        assert_eq!(rows.iter().filter(|r| r.cause.contains("no stock")).count(), 1, "{rows:?}");
    }

    /// #6300: a refusal that the stock row of a setup says is not said twice;
    /// what only the sim row says stays, and nothing is dropped without it.
    #[test]
    fn a_reason_of_the_stock_row_is_not_said_twice() {
        let why = "carrying 'A' into 'B': a turn".to_owned();
        let taken = [why.clone()];
        let line = format!("{NOT_JUDGED}: {why}");
        // The note says only the carry reason: the stock row has it.
        let only = SimClause { not_judged: Some(line.clone()), ..SimClause::default() };
        assert!(rows_of(&only, &taken).is_empty());
        assert_eq!(rows_of(&only, &[]).len(), 1, "no stock row: the note stays");
        // The note says more: it stays.
        let more = SimClause {
            not_judged: Some(format!("{line} and the Pocket1 path is stale")),
            ..SimClause::default()
        };
        assert_eq!(rows_of(&more, &taken).len(), 1);
        // The refusal keeps what only it says.
        let refused = SimClause {
            problem: Some(format!("{line} - and Pocket1 is stale, so nothing judged it; refusing")),
            not_judged: Some(line),
            operation: None,
        };
        let rows = rows_of(&refused, &taken);
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0].level, Level::Failed);
        assert!(rows[0].cause.contains("Pocket1 is stale") && !rows[0].cause.contains("a turn"), "{}", rows[0].cause);
        assert!(rows_of(&refused, &[])[0].cause.contains("a turn"), "no stock row: the whole refusal stays");
    }
}
