//! #6955: what the Browser rows say about generation, and the Cancel of
//! one row. One snapshot is built for each Browser pass (not for each
//! row): a running operation's words, the operations that wait, and the
//! operations of a running Regenerate round. A still frame with nothing
//! generating builds an empty one.
//! Provenance: our own code over the #4444 progress readings; no HSMWorks
//! material.

use std::collections::HashMap;
use std::sync::atomic::Ordering;

use super::GenJobs;
use crate::state::State;

/// One row's generation words: what the count column says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RowGen {
    /// "42 %", "busy" or "wait".
    pub(crate) word: String,
}

/// The generation words of every operation in work, by name. A map, so a
/// row reads its words at a fixed cost whatever the size of the round.
#[derive(Debug, Default)]
pub(crate) struct GenRows(HashMap<String, RowGen>);

impl GenRows {
    /// The words of operation `name`, if a generation is in work for it.
    #[must_use]
    pub(crate) fn of(&self, name: &str) -> Option<&RowGen> {
        self.0.get(name)
    }
}

#[cfg(test)]
thread_local! {
    static ROW_BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// For tests: how many snapshots were built on this thread.
#[cfg(test)]
pub(crate) fn row_builds() -> usize {
    ROW_BUILDS.with(std::cell::Cell::get)
}

/// The short words of a row ("42 %" or "busy"): the Browser row is narrow,
/// and a longer word cuts the operation's name.
fn word(p: &crate::gen_worker::GenProgress) -> String {
    p.percent.map_or_else(|| "busy".to_owned(), |pc| format!("{pc} %"))
}

impl State {
    /// Built once for a Browser pass. It reads the progress counters and
    /// the queue only; no world read, no label search.
    #[must_use]
    pub(crate) fn generation_rows(&self) -> GenRows {
        #[cfg(test)]
        ROW_BUILDS.with(|n| n.set(n.get() + 1));
        let jobs: &GenJobs = &self.gen_jobs;
        let mut out = HashMap::new();
        if let Some(run) = &jobs.batch {
            for p in run.round_progress() {
                let word = word(&p);
                out.insert(p.name, RowGen { word });
            }
        }
        if let Some(r) = &jobs.running && r.targets_live_operation(&self.world) {
            let reading = r.job.progress().reading();
            let p = crate::gen_worker::GenProgress {
                percent: reading.percent.map(|p| p.min(99)),
                steps: reading.steps.saturating_sub(reading.job),
                ..Default::default()
            };
            out.insert(r.name.clone(), RowGen { word: word(&p) });
        }
        for name in &jobs.queue {
            out.entry(name.clone()).or_insert_with(|| RowGen { word: "wait".to_owned() });
        }
        GenRows(out)
    }

    /// The Cancel on a Browser row (#6955), as the Jobs tab does it: a
    /// queued operation leaves the queue; the running one stops and the
    /// queue goes on; an operation of a Regenerate batch cancels the whole
    /// batch (nothing was written, the old paths stay) and keeps the single
    /// operations that wait behind it. Returns whether anything was in work
    /// for `name`.
    pub(crate) fn cancel_generation_of(&mut self, name: &str) -> bool {
        if self.gen_jobs.batch.as_ref().is_some_and(|b| b.round_names().any(|n| n == name)) {
            if let Some(run) = self.gen_jobs.batch.take() {
                run.watch.cancel.store(true, Ordering::Relaxed);
            }
            *self.status = "regenerate all cancelled - nothing was written, the old toolpaths stay".to_owned();
            return true;
        }
        if self.gen_jobs.running.as_ref().is_some_and(|r| r.name == name) {
            return self.gen_jobs.cancel_running().is_some_and(|n| {
                *self.status = format!("generation of {n} cancelled - its old toolpath stays");
                true
            });
        }
        if self.gen_jobs.unqueue(name) {
            *self.status = format!("generation of {name} taken out of the queue - its old toolpath stays");
            return true;
        }
        false
    }
}
