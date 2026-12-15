//! Regenerate stale or all operations off the UI thread in the interactive app, as a
//! single Generate is (#2257, `crate::gen_worker`). The batch runs in
//! rounds (`RegenerateBatch` or `ProgramBatch`): each round is staged here, generated on a
//! worker and landed here, so the window keeps drawing, the progress
//! overlay shows, and Cancel works. The world is untouched between
//! frames; the whole batch lands as one undoable command at the
//! end, and only while its operations are unchanged since staging.
//! Provenance: our own code over std's mpsc and threads, the pattern of
//! `gen_worker.rs`; no HSMWorks material.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};

use camcraft_app::clock::Instant;
use camcraft_app::commands::{
    FinishedProgramRound, FinishedRound, ProgramBatch, ProgramRound, RegenerateAll,
    RegenerateBatch, RegenerateProgram, RegenerateRound,
};

use crate::gen_worker::GenProgress;
use crate::state::{ErrorScope, State};

mod watch;
pub(crate) use watch::Watch;
#[cfg(test)]
pub(crate) use watch::sink_finds;

/// The batch on the worker. Ephemeral UI state: never in the history
/// until the whole batch lands.
pub(crate) struct BatchRun {
    pending: Pending,
    started: Instant,
    /// The running round's operations, for the overlay.
    label: String,
    /// #6955: the cancel flag and the progress sinks of the running round.
    pub(crate) watch: Watch,
}

/// Keep each receiver paired with the batch that knows how to land it.
enum Pending {
    Stale(RegenerateBatch, Receiver<FinishedRound>),
    Program(ProgramBatch, Receiver<FinishedProgramRound>, u64),
}

/// One worker for both kinds of round. A failed spawn (for example in a
/// browser) returns the job to the caller for synchronous generation.
fn submit<R: Send + 'static, T: Send + 'static>(
    round: R,
    finish: impl FnOnce(R) -> T + Send + 'static,
) -> Result<Receiver<T>, Option<R>> {
    let (tx, rx) = mpsc::channel();
    let slot = Arc::new(Mutex::new(Some(round)));
    let worker_slot = Arc::clone(&slot);
    let spawned = std::thread::Builder::new().name("regenerate".into()).spawn(move || {
        let job = worker_slot.lock().ok().and_then(|mut s| s.take());
        if let Some(job) = job {
            let _ = tx.send(finish(job));
        }
    });
    spawned.map(|_| rx).map_err(|_| slot.lock().ok().and_then(|mut s| s.take()))
}

/// One status-strip scan shared by the shell. History identity changes on
/// document replacement, the top entry on edits, undo and redo. Include
/// the document revision for changes outside the undo history.
#[derive(Default)]
pub(crate) struct GenerationCounts {
    seen: Option<(u64, Option<u64>, u64)>,
    pub(crate) any: bool,
    pub(crate) stale: usize,
    #[cfg(test)]
    pub(crate) builds: usize,
}

impl State {
    pub(crate) fn refresh_generation_counts(&mut self) {
        use camcraft_app::{model, operation};

        let key = (self.history.identity(), self.history.top_id(), self.doc_version);
        let counts = &mut self.gen_jobs.counts;
        if counts.seen == Some(key) {
            return;
        }
        let _span = crate::frame_cost::span("ui/generation_counts");
        counts.any = false;
        counts.stale = 0;
        for (_, entity) in model::named_entities(&self.world) {
            if model::is_operation(&self.world, &entity) {
                counts.any = true;
                if operation::status_of(&self.world, &entity) == operation::OpStatus::Stale {
                    counts.stale += 1;
                }
            }
        }
        counts.seen = Some(key);
        #[cfg(test)]
        { counts.builds += 1; }
    }

    /// The status bar's "Regenerate all stale": on the worker when
    /// background generation is on, else here and now.
    pub(crate) fn regenerate_all(&mut self) {
        self.regenerate_sparing(Vec::new());
    }

    /// #6721: as `regenerate_all`, with the Stale operations named in
    /// `spared` left alone (`RegenerateBatch::sparing`).
    pub(crate) fn regenerate_sparing(&mut self, spared: Vec<String>) {
        if !self.gen_jobs.background {
            let command = RegenerateBatch::new(&self.world).sparing(spared).run_here(&self.world);
            self.land_regenerate_all(command);
            return;
        }
        if self.can_start_batch() {
            let batch = RegenerateBatch::new(&self.world).sparing(spared);
            self.run_batch(batch, Instant::now(), None);
        }
    }

    fn can_start_batch(&mut self) -> bool {
        if self.gen_jobs.busy() {
            self.refuse(
                ErrorScope::Operation,
                "regenerate all not started: a generation is running - try again when it ends".to_owned(),
            );
            return false;
        }
        true
    }

    pub(crate) fn regenerate_program(&mut self) {
        if !self.gen_jobs.background {
            self.land_program(RegenerateProgram::new(&self.world));
        } else if self.can_start_batch() {
            self.run_program(ProgramBatch::new(&self.world), Instant::now(), None);
        }
    }

    /// Tests: a batch that runs, whose first round the test holds and sends
    /// back through the returned sender when it chooses.
    #[cfg(test)]
    pub(crate) fn hold_batch_for_test(&mut self) -> (RegenerateRound, mpsc::Sender<FinishedRound>) {
        let mut batch = RegenerateBatch::new(&self.world);
        let round = batch.next_round(&self.world).expect("a Stale operation to regenerate");
        let (tx, rx) = mpsc::channel();
        let label = round_label(round.names());
        let watch = Watch::first(&round.names().map(str::to_owned).collect::<Vec<_>>());
        self.gen_jobs.batch = Some(BatchRun { pending: Pending::Stale(batch, rx), started: Instant::now(), label, watch });
        (round, tx)
    }

    /// Stage the next round and give it to a worker, or land the batch
    /// when no round is left.
    fn run_batch(&mut self, mut batch: RegenerateBatch, started: Instant, prev: Option<Watch>) {
        let mut prev = prev;
        loop {
            let Some(round) = batch.next_round(&self.world) else {
                let command = batch.finish(&self.world);
                self.land_regenerate_all(command);
                return;
            };
            let label = round_label(round.names());
            let names: Vec<String> = round.names().map(str::to_owned).collect();
            let watch = prev.take().map_or_else(|| Watch::first(&names), |p| p.next(&names));
            let (cancel, sinks) = watch.handles();
            match submit(round, move |round: RegenerateRound| round.finish_watched(cancel, sinks)) {
                Ok(rx) => {
                    let pending = Pending::Stale(batch, rx);
                    self.gen_jobs.batch = Some(BatchRun { pending, started, label, watch });
                    return;
                }
                Err(Some(round)) => {
                    batch.land(round.finish());
                    prev = Some(watch);
                }
                Err(None) => return self.worker_failed(),
            }
        }
    }

    fn run_program(&mut self, mut batch: ProgramBatch, started: Instant, prev: Option<Watch>) {
        let mut prev = prev;
        while let Some(round) = batch.next_round(&self.world) {
            let label = round_label(round.names());
            // The program batch installs no flag and has no sinks (#6955 covers Regenerate stale / all).
            let watch = prev.take().map_or_else(|| Watch::first(&[]), |p| p.next(&[]));
            match submit(round, ProgramRound::finish) {
                Ok(rx) => {
                    let pending = Pending::Program(batch, rx, self.doc_version);
                    self.gen_jobs.batch = Some(BatchRun { pending, started, label, watch });
                    return;
                }
                Err(Some(round)) => {
                    batch.land(&self.world, round.finish());
                    prev = Some(watch);
                }
                Err(None) => return self.worker_failed(),
            }
        }
        self.land_program(batch.finish());
    }

    fn worker_failed(&mut self) {
        self.refuse(
            ErrorScope::Operation,
            "regenerate all failed: the worker stopped without a result - nothing was written".to_owned(),
        );
    }

    /// Once a frame: land a finished round, then start the next one.
    pub(crate) fn poll_batch(&mut self) {
        let Some(mut run) = self.gen_jobs.batch.take() else { return };
        let started = run.started;
        let result = match &mut run.pending {
            Pending::Stale(batch, rx) => rx.try_recv().map(|round| {
                if !batch.still_current(&self.world, &round) {
                    return false;
                }
                batch.land(round);
                true
            }),
            Pending::Program(batch, rx, version) => rx.try_recv().map(|round| {
                if *version != self.doc_version || !batch.still_current(&self.world, &round) {
                    return false;
                }
                batch.land(&self.world, round);
                true
            }),
        };
        match result {
            Err(TryRecvError::Empty) => self.gen_jobs.batch = Some(run),
            Err(TryRecvError::Disconnected) => self.worker_failed(),
            Ok(false) => {
                self.refuse(
                    ErrorScope::Operation,
                    "regenerate all discarded: an operation changed while it ran - nothing was written; run it again"
                        .to_owned(),
                );
            }
            Ok(true) => match run.pending {
                Pending::Stale(batch, _) => self.run_batch(batch, started, Some(run.watch)),
                Pending::Program(batch, _, _) => self.run_program(batch, started, Some(run.watch)),
            },
        }
    }

    fn land_program(&mut self, command: RegenerateProgram) {
        let n = command.regenerated();
        let refused: Vec<_> = command.refusals().iter().map(|(name, _)| name.as_str()).collect();
        let notice = (!refused.is_empty()).then(|| format!("Regeneration refused for {}. See Issues.", refused.join(", ")));
        if !command.is_empty() {
            self.history.execute(&self.world, command);
            self.doc_version += 1;
        }
        if let Some(notice) = notice {
            self.refuse(ErrorScope::Operation, notice);
        } else {
            *self.status = format!("regenerated {n} operation(s)");
        }
    }

    /// The overlay's readout while the batch runs (#6955: the round and
    /// the finished count; the amount only when one operation runs).
    #[must_use]
    pub(crate) fn batch_progress(&self) -> Option<GenProgress> {
        self.gen_jobs.batch.as_ref().map(BatchRun::overlay)
    }

    /// Write the batch through the history as one undo step, or say why
    /// nothing was written.
    fn land_regenerate_all(&mut self, command: RegenerateAll) {
        let skipped: Vec<String> = command.skipped().iter().map(|(name, err)| format!("{name}: {err}")).collect();
        if command.is_empty() {
            match command.skipped().first() {
                Some((name, err)) => {
                    self.refuse(ErrorScope::Operation, format!("nothing regenerated - {name}: {err}"));
                }
                None => *self.status = "nothing is stale".to_owned(),
            }
            return;
        }
        let n = command.regenerated();
        self.history.execute(&self.world, command);
        self.doc_version += 1;
        *self.status = if skipped.is_empty() {
            format!("regenerated {n} operation(s)")
        } else {
            format!("regenerated {n} operation(s); {} skipped - {}", skipped.len(), skipped.join("; "))
        };
    }
}

/// The overlay's name for a round: its one operation, or the first and a
/// count.
fn round_label<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<&str> = names.collect();
    match names.as_slice() {
        [] => "stale operations".to_owned(),
        [one] => (*one).to_owned(),
        [first, rest @ ..] => format!("{first} and {} more", rest.len()),
    }
}
