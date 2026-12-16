//! #6955: the generation words and the Cancel action of a Browser row.
//! `mark_live` writes the words of an operation in work onto its row, from
//! one snapshot for the whole pass (`State::generation_rows`), so a row
//! read costs no more than a scan of the few operations in work. The kit
//! draws the Cancel as the row's trailing action.
//! Provenance: our own code over the #4444 progress readings; no HSMWorks
//! material.

use solidcraft_ui_kit::TreeAction;

use super::browser_tree::Leaf;
use super::tree_rows::Row;
use super::tree_state::Tone;
use crate::state::State;

/// The trailing action of a row in work: "Cancel generation of <name>".
pub(super) const CANCEL_GEN: &str = "browser:cancel-generation:";
/// The trailing action of a refused row: "Show in Issues".
pub(super) const SHOW_ISSUES: &str = "browser:show-issues:";

/// The accessible name and tooltip of a refused row's action (#5887's
/// "Show <operation> in Issues").
pub(crate) fn show_issues_label(name: &str) -> String {
    format!("Show {name} in Issues")
}

/// The accessible name and tooltip of the Cancel of an operation's row.
pub(crate) fn cancel_label(name: &str) -> String {
    format!("Cancel generation of {name}")
}

/// Put the generation words on the operation rows in work. One snapshot
/// for the pass; nothing is built when no generation is in work.
pub(super) fn mark_live(state: &State, rows: &mut [Row], leaves: &[Leaf]) {
    if !state.gen_jobs.busy() {
        return;
    }
    let _span = crate::frame_cost::span("ui/browser_live_rows");
    let live = state.generation_rows();
    for (row, leaf) in rows.iter_mut().zip(leaves) {
        if let Leaf::Op(name) = leaf {
            row.live = live.of(name).map(|g| g.word.clone());
        }
    }
}

#[cfg(test)]
thread_local! {
    static CANCEL_PAIRS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// For tests: how many Cancel texts were built on this thread.
#[cfg(test)]
pub(crate) fn cancel_pairs() -> usize {
    CANCEL_PAIRS.with(std::cell::Cell::get)
}

/// The owned texts that the rows' trailing actions borrow. A text is made
/// only for a row that has the action: a refused row's "Show in Issues", a
/// row in work's Cancel. A still frame with no row in work makes no Cancel text.
pub(super) struct RowActions {
    show: Vec<Option<(String, String)>>,
    cancel: Vec<Option<(String, String)>>,
}

impl RowActions {
    pub(super) fn new(rows: &[Row], keys: &[String]) -> Self {
        let pairs = |has: &dyn Fn(&Row) -> bool, prefix: &str, text: &dyn Fn(&str) -> String| -> Vec<Option<(String, String)>> {
            rows.iter()
                .zip(keys)
                .map(|(row, key)| has(row).then(|| (format!("{prefix}{key}"), text(&row.label))))
                .collect()
        };
        let refused = |row: &Row| row.state.as_ref().is_some_and(|st| st.tone == Tone::Refused);
        let live = |row: &Row| {
            #[cfg(test)]
            if row.live.is_some() {
                CANCEL_PAIRS.with(|n| n.set(n.get() + 1));
            }
            row.live.is_some()
        };
        Self { show: pairs(&refused, SHOW_ISSUES, &show_issues_label), cancel: pairs(&live, CANCEL_GEN, &cancel_label) }
    }

    /// Each row's trailing actions: a refused row's "Show in Issues", then
    /// the Cancel of a row in work.
    pub(super) fn of<'a>(&'a self, rows: &[Row]) -> Vec<Vec<TreeAction<'a>>> {
        let action = |icon, hover_only, (target, label): &'a (String, String)| TreeAction { icon, hover_only, label, reason: None, target };
        (0..rows.len())
            .map(|ix| {
                let mut acts = Vec::new();
                acts.extend(self.show.get(ix).and_then(Option::as_ref).map(|p| action("row_warning", false, p)));
                acts.extend(self.cancel.get(ix).and_then(Option::as_ref).map(|p| action("close", true, p)));
                acts
            })
            .collect()
    }
}
