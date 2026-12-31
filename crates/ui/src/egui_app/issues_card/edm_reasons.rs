//! The Issues rows of the open Wire Contour and Sinker Burn pages (#6300, UI
//! audit #6292 group B): the compensation refusal of a wire draft, the
//! measured-wear refusal of a sinker draft, and a condition id that the
//! mounted machine does not state. The pages show a state word and "see
//! Issues"; the reason is here. Derived at read time from the open draft,
//! so nothing grows and the rows go with the page.
//! Provenance: our own code over our own refusal texts; no HSMWorks material.

use super::rows::{Fix, IssueRow, Level, Say};
use crate::state::{State, UiTarget};
use camcraft_app::operation::{OpParams, SinkerBurnOp};

fn failed(op: &str, cause: String) -> IssueRow {
    IssueRow { level: Level::Failed, cause, fix: Fix::Open(op.to_owned()), op: Some(op.to_owned()), say: Default::default() }
}

/// The rows of the open EDM operation page, if any.
pub(crate) fn rows(state: &State) -> Vec<IssueRow> {
    let UiTarget::Operation(n) = state.pane_target() else {
        return Vec::new();
    };
    if n != state.op_ui.name {
        return Vec::new();
    }
    match &state.op_ui.params {
        OpParams::WireContour(w) => camcraft_app::operation::wire_comp::refusal(w).map(|why| failed(&n, format!("{n}: {why}"))).into_iter().collect(),
        OpParams::SinkerBurn(p) => sinker_rows(state, &n, p),
        OpParams::SinkerSideBurn(s) => sinker_rows(state, &n, &s.burn),
        _ => Vec::new(),
    }
}

fn sinker_rows(state: &State, n: &str, p: &SinkerBurnOp) -> Vec<IssueRow> {
    let mut out = Vec::new();
    if let Some(why) = p.wear_refusal() {
        out.push(failed(n, format!("{n}: {why}")));
    }
    let live = camcraft_app::model::find_by_name(&state.world, n).and_then(|e| camcraft_app::model::operation_of(&state.world, &e));
    let posts = live.as_ref().is_some_and(|o| !o.suppressed);
    let setup = live.and_then(|o| o.setup);
    let m = camcraft_app::machine::of_setup(&state.world, setup.as_deref()).1;
    let stated = m.as_ref().and_then(|m| m.edm.as_ref()).is_some_and(|e| e.conditions.iter().any(|c| c.id == p.condition));
    if !stated {
        // Post takes the edits of the page first, and no path is made for a
        // condition that the machine does not state: the post is refused.
        let say = if posts { Say::stops() } else { Say::default() };
        let row = failed(n, format!("{n}: the mounted machine states no condition with id \"{}\"; the burn is refused until it does.", p.condition));
        out.push(IssueRow { say, ..row });
    }
    out
}
