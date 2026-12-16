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
//! Provenance: our own code over std's mpsc and threads, the import
//! worker's pattern in `state.rs`; no HSMWorks material.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};

use camcraft_app::clock::Instant;
use camcraft_app::commands::{CommandError, GenerateOperation, GenerationProgress, StagedGeneration};
use camcraft_app::model;
#[cfg(test)]
use camcraft_app::operation::GenStamp;
use flecs_ecs::prelude::Entity;

use crate::state::{ErrorScope, State};

pub mod ended;
mod land;
mod rows;
#[cfg(test)]
pub(crate) use rows::row_builds;
use ended::{Ended, JobEnd};

/// How the message of a refused generation starts: the refusal that the
/// operation's page carries (#5887: the page does not repeat a stored one).
pub(crate) const GENERATE_FAILED: &str = "generate failed:";

type Outcome = Result<GenerateOperation, CommandError>;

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
    /// The inputs that the run read (taken at stage time).
    read: Read,
    /// #4444: set by Cancel; the worker reads it at each cancel point.
    cancel: Arc<AtomicBool>,
    /// #4444: the worker counts into it; a frame reads it.
    progress: Arc<GenerationProgress>,
}

impl Running {
    fn new(name: String) -> Self {
        Self {
            name,
            started: Instant::now(),
            entity: None,
            searched: false,
            read: Read::Now,
            cancel: Arc::new(AtomicBool::new(false)),
            progress: Arc::new(GenerationProgress::new()),
        }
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
            r.cancel.store(true, Ordering::Relaxed);
            self.ended.push(&r.name, JobEnd::Cancelled);
            r.name
        })
    }

    /// For tests: the running job's cancel flag and progress counter.
    #[cfg(test)]
    pub(crate) fn running_handles(&self) -> Option<(Arc<AtomicBool>, Arc<GenerationProgress>)> {
        self.running.as_ref().map(|r| (Arc::clone(&r.cancel), Arc::clone(&r.progress)))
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
        self.running = Some(Running::new(name.to_owned()));
    }

    /// For tests: as [`run_with`](Self::run_with), for a run that staged
    /// with the inputs stamp `read`.
    #[cfg(test)]
    pub(crate) fn run_with_read(&mut self, name: &str, rx: Receiver<Outcome>, read: Option<GenStamp>) {
        self.run_with(name, rx);
        if let Some(r) = self.running.as_mut() {
            r.read = Read::At(read);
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
        let reading = running.progress.reading();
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
        self.gen_progress().filter(|p| p.name == name)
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
            self.land_generation(&name, result, false, Read::Now);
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
            let (name, read) = self.gen_jobs.running.take().map_or((String::new(), Read::Now), |r| (r.name, r.read));
            self.gen_jobs.done += 1;
            match outcome {
                Some(result) => self.land_generation(&name, result, true, read),
                None => {
                    self.gen_jobs.ended.fail(&name, "the worker stopped without a result");
                    self.refuse(ErrorScope::Operation, format!("generation of {name} failed: the worker stopped without a result"));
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
                    self.land_generation(&name, Err(e), true, Read::Now);
                    continue;
                }
            };
            let read = staged.read();
            let (tx, rx) = mpsc::channel();
            let running = Running::new(name.clone());
            let cancel = Arc::clone(&running.cancel);
            let progress = Arc::clone(&running.progress);
            // The slot lets a failed spawn (no threads, as in the browser)
            // take the job back and run it here.
            let slot = Arc::new(Mutex::new(Some(staged)));
            let worker_slot = Arc::clone(&slot);
            let spawned = std::thread::Builder::new().name("generate".into()).spawn(move || {
                let job = worker_slot.lock().ok().and_then(|mut s| s.take());
                if let Some(job) = job {
                    // #4444: a cancelled job refuses at its next cancel
                    // point; a send with no listener is dropped, by design.
                    let _ = tx.send(job.finish_watched(cancel, progress));
                }
            });
            if spawned.is_ok() {
                self.gen_jobs.rx = Some(rx);
                self.gen_jobs.running = Some(Running { read, ..running });
                self.find_gen_entity();
            } else {
                let job = slot.lock().ok().and_then(|mut s| s.take());
                self.gen_jobs.done += 1;
                match job {
                    Some(job) => self.land_generation(&name, job.finish(), false, Read::Now),
                    None => {
                        self.gen_jobs.ended.fail(&name, "the worker could not start");
                        self.refuse(ErrorScope::Operation, format!("generation of {name} failed: the worker could not start"));
                    }
                }
            }
        }
    }
}
