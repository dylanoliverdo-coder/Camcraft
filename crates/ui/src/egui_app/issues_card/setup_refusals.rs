//! The refusals that the Machine page and its library row only name by a
//! word (#6185): a trunnion mount the post refuses, a rotary stack or a
//! stated figure the index-swing check refuses. The word stays where it
//! was; the reason is a row of the Issues card, once. The setup rows are built once per edit
//! revision (the #2201 per-frame rule in `crates/ui/AGENTS.md`): the
//! cache holds the rows of the current revision only. `doc_version` only
//! grows, so opening a document replaces the rows at the next collect.
//! Provenance: our own code over `camcraft_app::{setup_trunnion, rotary_stack}`;
//! no HSMWorks material.

use std::sync::{Arc, Mutex};

use camcraft_app::{machine, rotary_stack, setup, setup_trunnion};

use super::rows::{Fix, IssueRow, Level};
use crate::state::State;

/// The setup rows of one edit revision.
#[derive(Default)]
pub(crate) struct SetupRefusals {
    slot: Mutex<Option<(u64, Arc<Vec<IssueRow>>)>>,
}

impl SetupRefusals {
    /// How many rows the cache holds (the leak test reads it).
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.slot.lock().ok().and_then(|s| s.as_ref().map(|(_, r)| r.len())).unwrap_or(0)
    }
}

fn failed(cause: String, setup: &str) -> IssueRow {
    IssueRow { level: Level::Failed, cause, fix: Fix::ChooseMachine(setup.to_owned()), op: None }
}

/// The rows of every setup: the trunnion mount and the rotary figures.
fn build(state: &State) -> Vec<IssueRow> {
    let w = &state.world;
    let names = setup::names(w);
    let ctxs: Vec<Option<&str>> = if names.is_empty() { vec![None] } else { names.iter().map(|n| Some(n.as_str())).collect() };
    // #6385: the setups that share a work offset get one warning row.
    let mut out = super::same_offset::rows(w);
    for ctx in ctxs {
        let which = ctx.unwrap_or_default();
        if let Err(why) = setup_trunnion::effective(w, ctx) {
            out.push(failed(format!("The post refuses the trunnion mount: {why}."), which));
        }
        let Some(m) = machine::of_setup(w, ctx).1 else { continue };
        let noses: Vec<Option<f64>> =
            m.axes.iter().filter(|a| a.rotary && a.turns_part == Some(true)).map(|a| a.nose_to_axis).collect();
        if noses.is_empty() {
            continue;
        }
        let base = noses.iter().filter_map(|n| *n).fold(f64::INFINITY, f64::min);
        if let rotary_stack::Rise::Refused(why) = rotary_stack::rise(w, ctx) {
            out.push(failed(format!("The index swing check refuses the rotary stack: {why}."), which));
        }
        if let Some(v) = rotary_stack::stated(w, ctx)
            && base.is_finite()
            && let Err(why) = rotary_stack::check_stated(w, ctx, v, base)
        {
            out.push(failed(format!("The index swing check refuses the stated figure: {why}."), which));
        }
    }
    out
}

/// Add the setup rows (cached by `doc_version`). The library list adds no
/// row: viewing a refused file is not an issue (UI owner); the machine in
/// use is reported by `machine_reasons::rows` (#6300).
pub(crate) fn collect(state: &State, out: &mut Vec<IssueRow>) {
    let cache = &state.checks_cache.setup_refusals;
    let rows = match cache.slot.lock() {
        Ok(mut slot) => match slot.as_ref() {
            Some((v, rows)) if *v == state.doc_version => Arc::clone(rows),
            _ => {
                let _span = crate::frame_cost::span("issues_setup_refusals");
                let rows = Arc::new(build(state));
                *slot = Some((state.doc_version, Arc::clone(&rows)));
                rows
            }
        },
        Err(_) => Arc::new(build(state)),
    };
    out.extend(rows.iter().cloned());
}
