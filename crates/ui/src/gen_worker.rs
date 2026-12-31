//! #2257: toolpath generation off the UI thread in the interactive app,
//! so the viewport can show a progress overlay while it runs. The world
//! reads stay on this thread (`StagedGeneration::new`); only the pure
//! generator, verification and stamp run on the worker. The result lands
//! through the same undoable `GenerateOperation` as the synchronous path,
//! and only while its operation is unchanged since staging.
//! #4444: each job carries a cancel flag and a live progress counter.
//! Cancel sets the flag, so the worker stops at its next cancel point and
//! refuses with no path; its late result has no listener and lands
//! nothing. The overlay and the operation page read the counter.
//! #6891: the worker, the flag, the counter and the landing are the app's
//! one job service (`camcraft_app::jobs`), the same as MCP's; this module
//! keeps the queue and what the UI shows.
//! Provenance: our own code over std's mpsc and threads, the import
//! worker's pattern in `state.rs`; no HSMWorks material.

use std::collections::VecDeque;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, TryRecvError};
#[cfg(test)]
use std::sync::Arc;

use camcraft_app::clock::Instant;
use camcraft_app::commands::{GenerateOperation, StagedGeneration};
use camcraft_app::jobs::{self, GenRun, Started};
use camcraft_app::model;
#[cfg(test)]
use camcraft_app::operation::GenStamp;
use flecs_ecs::prelude::{Entity, World};

use crate::state::State;

pub mod ended;
mod land;
mod rows;
#[cfg(test)]
pub(crate) use rows::row_builds;
use ended::{Ended, JobEnd};

/// How the message of a refused generation starts: the refusal that the
/// operation's page carries (#5887: the page does not repeat a stored one).
pub(crate) const GENERATE_FAILED: &str = "generate failed:";

type Outcome = jobs::Outcome;

/// Which inputs a finished run read, for the failure record (#4480).
/// #4444 S2: the app's own type, so a staged run carries its target too.
type Read = camcraft_app::commands::GenRead;

/// The background generation queue. Ephemeral UI state: never a command,
/// never in the undo history.
#[derive(Default)]
pub struct GenJobs {
    /// Off (the default) keeps the synchronous path: tests, headless runs
    /// and scripts see the toolpath as soon as the queue drains. The
    /// interactive shell turns it on.
    pub background: bool,
    rx: Option<Receiver<Outcome>>,
    running: Option<Running>,
    queue: VecDeque<String>,
    /// Jobs that ended in this batch, for the "2 of 5" count.
    done: usize,
    /// #5504: how the jobs of this session ended, for the Jobs tab.
    ended: Ended,
    /// #5504: the document version and the `ended` revision at which
    /// `ended` last dropped the ends of deleted operations.
    ended_seen: (u64, u64),
    pub(crate) counts: crate::gen_batch::GenerationCounts,
    /// Stale or whole-program regeneration on the worker (`crate::gen_batch`).
    pub(crate) batch: Option<crate::gen_batch::BatchRun>,
    pub(crate) live: crate::mcp_generate::LiveSlot, // #7031: a live `generate` call on this worker
}

/// The job on the worker. The name search scans every named entity, so it
/// runs once, when the job starts; a frame reads the label straight from
/// the found entity, which a rename updates in place. No cache, so no key
/// to go stale (#2257, the #2238 frame-cost rule).
struct Running {
    name: String,
    started: Instant,
    /// The operation's entity; `None` until found, or if it was not found.
    entity: Option<Entity>,
    /// The search ran.
    searched: bool,
    /// #6891: the app's job handle: the inputs that the run read (taken
    /// at stage time), the cancel flag that Cancel sets (#4444) and the
    /// counter that the worker counts into and a frame reads.
    job: GenRun,
}

impl Running {
    fn new(job: GenRun) -> Self {
        Self { name: job.name().to_owned(), started: Instant::now(), entity: None, searched: false, job }
    }

    /// A deleted operation can be restored under the same name with a new
    /// entity. The old job still owns its overlay, but no longer its row.
    fn targets_live_operation(&self, world: &World) -> bool {
        !self.searched || self.entity.is_some_and(|entity| world.is_alive(entity))
    }
}

#[cfg(test)]
thread_local! {
    static LABEL_LOOKUPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// For tests: how many label searches ran on this thread.
#[cfg(test)]
pub(crate) fn label_lookups() -> usize {
    LABEL_LOOKUPS.with(std::cell::Cell::get)
}

/// What the overlay shows: the operation's label, its place in the batch
/// and the time it has run. #4444: also the live progress of the running
/// operation, for the overlay, the operation page and the Jobs tab.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GenProgress {
    /// The operation's name (its key; `label` is what the user reads).
    pub name: String,
    pub label: String,
    pub index: usize,
    pub total: usize,
    pub secs: f64,
    /// 0..=99 while it runs, when the generator announced its step count;
    /// `None` when only a step count is known. It never decreases.
    pub percent: Option<u8>,
    /// The steps (levels, lines, edges) done so far, past the job's own
    /// cancel points. 0 for a generator that has none (a 2D job).
    pub steps: u64,
}

impl GenProgress {
    /// The progress words: "42 %", "step 7", or empty before the first step.
    #[must_use]
    pub fn amount_text(&self) -> String {
        match self.percent {
            Some(p) => format!("{p} %"),
            None if self.steps > 0 => format!("step {}", self.steps),
            None => String::new(),
        }
    }
}

impl GenJobs {
    /// A generation runs or waits.
    #[must_use]
    pub fn busy(&self) -> bool {
        self.running.is_some() || !self.queue.is_empty() || self.batch.is_some()
    }

    /// Drop the running job's result and the queue (the document changed
    /// or the user cancelled). #4444: the running worker's cancel flag is
    /// set, so it stops at its next cancel point; whatever it still sends
    /// has no listener and lands nothing. Returns the operation that was
    /// running.
    pub(crate) fn abandon(&mut self) -> Option<String> {
        if let Some(run) = self.batch.take() {
            // #6955: the batch's running jobs stop at their next cancel point.
            run.watch.cancel.store(true, Ordering::Relaxed);
        }
        self.rx = None;
        self.queue.clear();
        self.done = 0;
        self.running.take().map(|r| {
            r.job.cancel();
            self.ended.push(&r.name, JobEnd::Cancelled);
            r.name
        })
    }

    /// For tests: the running job's cancel flag and progress counter.
    #[cfg(test)]
    pub(crate) fn running_handles(&self) -> Option<(Arc<std::sync::atomic::AtomicBool>, Arc<camcraft_app::commands::GenerationProgress>)> {
        self.running.as_ref().map(|r| (r.job.cancel_flag(), Arc::clone(r.job.progress())))
    }

    /// For tests: an operation that waits in the queue.
    #[cfg(test)]
    pub(crate) fn queue_for_test(&mut self, name: &str) {
        self.queue.push_back(name.to_owned());
    }

    /// For tests: a running job whose result arrives through `rx`. Its
    /// entity is found at the next poll, as a started job's is.
    #[cfg(test)]
    pub(crate) fn run_with(&mut self, name: &str, rx: Receiver<Outcome>) {
        self.rx = Some(rx);
        self.running = Some(Running::new(GenRun::new(name, Read::Now)));
    }

    /// For tests: as [`run_with`](Self::run_with), for a run that staged
    /// with the inputs stamp `read`.
    #[cfg(test)]
    pub(crate) fn run_with_read(&mut self, name: &str, rx: Receiver<Outcome>, read: Option<GenStamp>) {
        self.run_with(name, rx);
        if let Some(r) = self.running.as_mut() {
            r.job = GenRun::new(name, Read::At(read));
        }
    }
}

/// The one line the overlay paints.
#[must_use]
pub fn overlay_text(p: &GenProgress) -> String {
    let count = if p.total > 1 { format!(" ({} of {})", p.index, p.total) } else { String::new() };
    let amount = p.amount_text();
    let amount = if amount.is_empty() { amount } else { format!(" - {amount}") };
    format!("Generating {}{count}{amount} - {:.0} s", p.label, p.secs.max(0.0))
}

impl State {
    /// The overlay's readout, `None` while nothing generates. It reads the
    /// label from the job's entity and does no world search. A deleted
    /// entity, or one not found, shows the operation's name.
    #[must_use]
    pub fn gen_progress(&self) -> Option<GenProgress> {
        if let Some(progress) = self.batch_progress() {
            return Some(progress);
        }
        let running = self.gen_jobs.running.as_ref()?;
        let label = running
            .entity
            .and_then(|e| model::live_operation_label(&self.world, &running.name, &e))
            .unwrap_or_else(|| running.name.clone());
        let reading = running.job.progress().reading();
        Some(GenProgress {
            name: running.name.clone(),
            label,
            index: self.gen_jobs.done + 1,
            total: self.gen_jobs.done + 1 + self.gen_jobs.queue.len(),
            secs: running.started.elapsed().as_secs_f64(),
            // A result shows when it lands, not as 100 % before it.
            percent: reading.percent.map(|p| p.min(99)),
            // The job's own cancel points are not work the user can see.
            steps: reading.steps.saturating_sub(reading.job),
        })
    }

    /// #4444: the live progress of operation `name`, if it is the one that
    /// generates now. The Jobs tab and the operation page read this.
    #[must_use]
    pub fn generation_progress_of(&self, name: &str) -> Option<GenProgress> {
        // #6955: an operation of a Regenerate round has its own sink.
        if let Some(p) = self.gen_jobs.batch.as_ref().and_then(|b| b.op_progress(name)) {
            return Some(p);
        }
        let running = self.gen_jobs.running.as_ref()?;
        if running.name != name || !running.targets_live_operation(&self.world) {
            return None;
        }
        self.gen_progress()
    }

    /// #4444: operation `name` waits in the generation queue.
    #[must_use]
    pub fn generation_queued(&self, name: &str) -> bool {
        self.gen_jobs.queue.iter().any(|n| n == name)
    }

    /// #4444: the words for operation `name` while a generation is in
    /// work for it: "Generating 42 %", "Generating step 7", "Generating",
    /// or "Waiting to generate". `None` when no generation is in work.
    #[must_use]
    pub fn generation_word(&self, name: &str) -> Option<String> {
        if let Some(p) = self.generation_progress_of(name) {
            let amount = p.amount_text();
            return Some(if amount.is_empty() { "Generating".to_owned() } else { format!("Generating {amount}") });
        }
        self.generation_queued(name).then(|| "Waiting to generate".to_owned())
    }

    /// Find the running job's entity, once for each job.
    fn find_gen_entity(&mut self) {
        let Some(running) = self.gen_jobs.running.as_mut() else { return };
        if running.searched {
            return;
        }
        #[cfg(test)]
        LABEL_LOOKUPS.with(|n| n.set(n.get() + 1));
        running.entity = model::find_by_name(&self.world, &running.name);
        running.searched = true;
    }

    /// Generate `name`: on the worker when background generation is on,
    /// else here and now.
    pub(crate) fn generate_now_or_queue(&mut self, name: String) {
        if self.gen_jobs.background {
            self.gen_jobs.supersede(&name);
            self.gen_jobs.queue.push_back(name);
            self.start_next_generation();
        } else {
            self.gen_jobs.ended.forget(&name);
            let result = GenerateOperation::new(&self.world, &name);
            self.land_generation(&GenRun::new(name, Read::Now), result, false);
        }
    }

    /// The user's Cancel on the overlay.
    pub(crate) fn cancel_generation(&mut self) {
        let batch = self.gen_jobs.batch.is_some();
        if let Some(name) = self.gen_jobs.abandon() {
            *self.status = format!("generation of {name} cancelled - its old toolpath stays");
        } else if batch {
            *self.status = "regenerate all cancelled - nothing was written, the old toolpaths stay".to_owned();
        }
    }

    /// Once a frame: land a finished job, then start the next one.
    pub(crate) fn poll_generation(&mut self) {
        self.poll_batch();
        let outcome = match &self.gen_jobs.rx {
            Some(rx) => match rx.try_recv() {
                Ok(result) => Some(Some(result)),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(None),
            },
            None => None,
        };
        if let Some(outcome) = outcome {
            self.gen_jobs.rx = None;
            let run = self.gen_jobs.running.take().map_or_else(|| GenRun::new("", Read::Now), |r| r.job);
            self.gen_jobs.done += 1;
            match outcome {
                Some(result) => self.land_generation(&run, result, true),
                // No result (the job service turns a panic into a refusal,
                // so only a lost sender comes here): no verdict on the
                // inputs, so nothing is recorded; it is shown and logged.
                None => {
                    let name = run.name();
                    self.gen_jobs.ended.fail(name, "the worker stopped without a result");
                    self.gen_jobs.live.note(name, crate::mcp_generate::Landed::Failed("the worker stopped without a result".into()));
                    self.report_generation_problem(name, format!("generation of {name} failed: the worker stopped without a result"), true);
                }
            }
        }
        self.start_next_generation();
        self.find_gen_entity();
        // #5504: once for each document change or new end, a deleted
        // operation's ends go with it, in either order: an end that lands
        // after its operation was deleted goes too (no search while nothing
        // is kept or nothing changed).
        let seen = (self.doc_version, self.gen_jobs.ended.rev());
        if self.gen_jobs.ended_seen != seen {
            self.gen_jobs.ended_seen = seen;
            if !self.gen_jobs.ended.is_empty() {
                let w = &self.world;
                self.gen_jobs.ended.retain(|n| model::find_by_name(w, n).is_some());
            }
        }
        if !self.gen_jobs.busy() {
            self.gen_jobs.done = 0;
        }
        crate::mcp_generate::advance(self);
    }

    fn start_next_generation(&mut self) {
        // A single generation waits while a batch runs: its write would
        // make the batch's next round stale.
        while self.gen_jobs.running.is_none() && self.gen_jobs.batch.is_none() {
            let Some(name) = self.gen_jobs.queue.pop_front() else { return };
            self.gen_jobs.ended.forget(&name);
            // The world reads happen here, on this thread; a refusal at
            // this door lands at once.
            let staged = match StagedGeneration::new(&self.world, &name) {
                Ok(s) => s,
                Err(e) => {
                    self.gen_jobs.done += 1;
                    self.land_generation(&GenRun::new(name, Read::Now), Err(e), true);
                    continue;
                }
            };
            let (tx, rx) = mpsc::channel();
            // #4444: a cancelled job refuses at its next cancel point; a
            // send with no listener is dropped, by design.
            let deliver = move |outcome: Outcome| {
                let _ = tx.send(outcome);
            };
            match jobs::start(staged, None, deliver) {
                Started::Worker(job) => {
                    self.gen_jobs.rx = Some(rx);
                    self.gen_jobs.running = Some(Running::new(job));
                    self.find_gen_entity();
                }
                // No thread (as in the browser): the job ran here.
                Started::Here(job, outcome) => {
                    self.gen_jobs.done += 1;
                    self.land_generation(&job, *outcome, false);
                }
            }
        }
    }
}
