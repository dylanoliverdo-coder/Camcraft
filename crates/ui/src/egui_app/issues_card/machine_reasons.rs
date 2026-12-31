//! The Issues rows of the Machines pane and its file editor (#6300, UI audit
//! #6292 group B): the reasons that the pane and the editor no longer print.
//! They show only a state word and "See Issues"; the reason is here.
//! Derived at read time from what the pane already holds (the selected
//! catalogue entry, the last open error, the editor's cached refusals), so
//! nothing grows and nothing outlives the pane's own state.
//! Provenance: our own code; no HSMWorks material involved.

use super::rows::{Fix, IssueRow, Level};
use crate::state::State;

fn failed(cause: String) -> IssueRow {
    IssueRow { level: Level::Failed, cause, fix: Fix::ChooseMachine(String::new()), op: None, say: Default::default() }
}

/// The rows for the selected machine, the file that did not open, and the
/// open editor's draft.
pub(crate) fn rows(state: &State) -> Vec<IssueRow> {
    let p = &state.machines_pane;
    let mut out = Vec::new();
    // Only the machine in use: a refused file that is merely selected and
    // viewed raises no issue of the document (#6300). The job holds the
    // machine as it was loaded and posts with it, so the row says that.
    let mounted = camcraft_app::machine::of(&state.world).0;
    let in_use = p.selected.and_then(|i| p.list.as_ref().and_then(|l| l.get(i))).filter(|e| e.source.mount_path() == mounted);
    if let Some(e) = in_use {
        out.extend(e.refusals.iter().map(|r| failed(format!("Machine {} refused: {r}. The job keeps the machine as it was loaded, so this does not stop the post.", e.name))));
    }
    if let Some((name, why)) = &p.open_error {
        out.push(failed(format!("Machine file {name} cannot be opened: {why}")));
    }
    if let Some(ed) = &p.editor {
        out.extend(ed.reasons.iter().map(|r| failed(format!("Machine editor: {r}. Save is blocked."))));
        if let Some(why) = &ed.save_error {
            out.push(failed(format!("Machine editor: the file was not written: {why}")));
        }
    }
    out
}
