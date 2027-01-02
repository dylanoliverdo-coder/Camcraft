//! The Issues rows of failed actions (#6300 slice A, UI audit #6292 group
//! A): open, save, export, import, drop, panel setup, ribbon, MCP, CLI link
//! and the warning of a post that wrote its file. The status line shows
//! only a state word; the reason is one row for each area, read at draw time
//! from `State::issues_view.reasons`. Default machine notices follow their
//! setup. Each row has a Dismiss fix.
//! Provenance: our own code; no HSMWorks material involved.

use super::rows::{Fix, IssueRow, Level};
use crate::state::State;
use crate::status_reasons::{DefaultMachineReason, ReasonId};

/// The rows of the failed actions that stand, in the order of the areas.
pub(crate) fn rows(state: &State) -> Vec<IssueRow> {
    let mut out: Vec<IssueRow> = state
        .issues_view.reasons
        .iter()
        .filter(|(area, _)| *area != "Post warning" || state.post_warning_current())
        .map(|(area, reason)| {
            let reason = reason.trim_end_matches('.');
            let (level, cause) = if area == "Post warning" {
                (Level::Review, format!("Post wrote its file with a warning: {reason}."))
            } else {
                (Level::Failed, format!("{area}: {reason}."))
            };
            IssueRow { level, cause, fix: Fix::Dismiss(ReasonId::Area(area)), op: None, say: Default::default() }
        })
        .collect();
    out.extend(state.issues_view.reasons.default_machine_notices(state).iter().map(|(&id, notice)| {
        let level = match notice.reason {
            DefaultMachineReason::Refused(_) => Level::Failed,
            DefaultMachineReason::ExistingOperations => Level::Note,
        };
        IssueRow { level, cause: notice.message(), fix: Fix::Dismiss(ReasonId::DefaultMachine(id)), op: None, say: Default::default() }
    }));
    // #9469: the spot drills of a tool table whose point angle is a guess.
    out.extend(state.issues_view.reasons.guessed_angles.warning(&state.world).map(|cause| IssueRow {
        level: Level::Review,
        cause,
        fix: Fix::Dismiss(ReasonId::GuessedAngles),
        op: None,
        say: Default::default(),
    }));
    // #6300 slice B3: the open EDM operation page's refusals.
    out.extend(super::edm_reasons::rows(state));
    out
}
