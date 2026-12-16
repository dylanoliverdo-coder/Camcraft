//! #6955: what a running regenerate batch shares with its worker: one
//! cancel flag for the whole batch, one progress sink for each operation
//! of the running round, and the counts the overlay shows. UI state only;
//! never in the project or the history.
//! Provenance: our own code over `camcraft_motion::progress` and the
//! cancel flag of `gen_worker`; no HSMWorks material.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use camcraft_app::commands::GenerationProgress;

use super::BatchRun;
use crate::gen_worker::GenProgress;

#[cfg(test)]
thread_local! {
    static SINK_FINDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// For tests: how many searches of a round's sinks by name ran on this thread.
#[cfg(test)]
pub(crate) fn sink_finds() -> usize {
    SINK_FINDS.with(std::cell::Cell::get)
}

/// The shared handles of one batch.
pub(crate) struct Watch {
    /// Set by Cancel: every running job of the batch stops at its next
    /// cancel point, and no later round starts.
    pub(crate) cancel: Arc<AtomicBool>,
    /// The running round's operations, in program order, each with its sink.
    pub(crate) sinks: Vec<(String, Arc<GenerationProgress>)>,
    /// Operations of the earlier rounds.
    pub(crate) completed: usize,
    /// The running round, counted from 1.
    pub(crate) round: usize,
}

impl Watch {
    /// The first round of a batch whose operations are `names`.
    pub(crate) fn first(names: &[String]) -> Self {
        Self { cancel: Arc::new(AtomicBool::new(false)), sinks: Vec::new(), completed: 0, round: 0 }.next(names)
    }

    /// The next round: the same flag, fresh sinks, the counts moved on.
    pub(crate) fn next(self, names: &[String]) -> Self {
        let sinks = names.iter().map(|n| (n.clone(), Arc::new(GenerationProgress::new()))).collect();
        Self { cancel: self.cancel, sinks, completed: self.completed + self.sinks.len(), round: self.round + 1 }
    }

    pub(super) fn handles(&self) -> (Arc<AtomicBool>, Vec<Arc<GenerationProgress>>) {
        (Arc::clone(&self.cancel), self.sinks.iter().map(|(_, s)| Arc::clone(s)).collect())
    }
}

impl BatchRun {
    /// The live progress of operation `name` in the running round.
    pub(crate) fn op_progress(&self, name: &str) -> Option<GenProgress> {
        #[cfg(test)]
        SINK_FINDS.with(|n| n.set(n.get() + 1));
        let (_, sink) = self.watch.sinks.iter().find(|(n, _)| n == name)?;
        Some(self.reading_of(name, sink))
    }

    /// The live progress of each operation of the running round, read from
    /// the sinks in hand: no search by name.
    pub(crate) fn round_progress(&self) -> impl Iterator<Item = GenProgress> + '_ {
        self.watch.sinks.iter().map(|(name, sink)| self.reading_of(name, sink))
    }

    fn reading_of(&self, name: &str, sink: &GenerationProgress) -> GenProgress {
        let reading = sink.reading();
        GenProgress {
            name: name.to_owned(),
            label: name.to_owned(),
            index: self.watch.completed + 1,
            total: self.watch.completed + self.watch.sinks.len(),
            secs: self.started.elapsed().as_secs_f64(),
            percent: reading.percent.map(|p| p.min(99)),
            steps: reading.steps.saturating_sub(reading.job),
        }
    }

    /// The names of the running round, for the rows.
    pub(crate) fn round_names(&self) -> impl Iterator<Item = &str> {
        self.watch.sinks.iter().map(|(n, _)| n.as_str())
    }

    /// The overlay's words: the round and the finished count, and the
    /// operation's own amount when the round has just one (a percentage
    /// only when its generator announced a total).
    pub(super) fn overlay(&self) -> GenProgress {
        let one = match self.watch.sinks.as_slice() {
            [(name, _)] => self.op_progress(name),
            _ => None,
        };
        let finished = self.watch.completed;
        // A program batch has no sinks and no counts: its label only.
        let label = if self.watch.sinks.is_empty() {
            self.label.clone()
        } else {
            format!("{} - {finished} finished, round {}", self.label, self.watch.round)
        };
        GenProgress {
            name: self.label.clone(),
            label,
            index: 1,
            total: 1,
            secs: self.started.elapsed().as_secs_f64(),
            percent: one.as_ref().and_then(|p| p.percent),
            steps: one.as_ref().map_or(0, |p| p.steps),
        }
    }
}
