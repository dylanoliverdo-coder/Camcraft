//! #6891: the one generation job service of the app. The GUI and the MCP
//! server start a staged generation (#2257 `StagedGeneration`) on a worker
//! thread here, cancel it and read its progress through one handle
//! (`GenRun`), and land its result here (`land`): through the History as
//! one undoable `GenerateOperation`, or as a refusal that goes on the
//! operation (#4480, #6876). A cancelled run lands nothing, a result whose
//! operation changed while it ran is discarded, and a generator panic is
//! a refusal by name, never a silent end. The surfaces keep only their
//! queue and what they show.
//!
//! Provenance: our own code over std's threads and `catch_unwind`, from the
//! two runners that it replaces (the GUI's `gen_worker`, MCP's
//! `background`); no HSMWorks material.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use flecs_ecs::prelude::World;

use crate::commands::{record_refusal, CommandError, GenRead, GenerateOperation, GenerationProgress, History, StagedGeneration};
use crate::model;
use crate::operation::{self, OpStatus};

/// What a generation job gives back.
pub type Outcome = Result<GenerateOperation, CommandError>;

/// A hook that runs on the worker before the job (tests hold a job there).
pub type BeforeRun = Box<dyn FnOnce() + Send>;

/// One generation job: its operation, the inputs that it read when it
/// staged, its cancel flag and its live progress counter.
#[derive(Debug)]
pub struct GenRun {
    name: String,
    read: GenRead,
    cancel: Arc<AtomicBool>,
    progress: Arc<GenerationProgress>,
}

impl GenRun {
    /// A run for `name` that read `read`, with a clear flag and no progress.
    #[must_use]
    pub fn new(name: impl Into<String>, read: GenRead) -> Self {
        Self { name: name.into(), read, cancel: Arc::new(AtomicBool::new(false)), progress: Arc::new(GenerationProgress::new()) }
    }

    /// The operation's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The inputs that the run read, for its failure record.
    #[must_use]
    pub fn read(&self) -> GenRead {
        self.read
    }

    /// Stop the job at its next cancel point; its result lands nothing.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// The run was cancelled.
    #[must_use]
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// The cancel flag that the worker reads.
    #[must_use]
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.cancel)
    }

    /// The counter that the worker counts into.
    #[must_use]
    pub fn progress(&self) -> &Arc<GenerationProgress> {
        &self.progress
    }
}

/// How a start ended.
pub enum Started {
    /// The job runs on a worker; its outcome goes to the `deliver` sink.
    Worker(GenRun),
    /// No thread started: the job ran here, on the caller's thread. Land
    /// its outcome as a foreground run (`background` false). The outcome
    /// is boxed: it is large, and a worker start is the usual case.
    Here(GenRun, Box<Outcome>),
}

/// Run `staged` on a worker thread and hand its outcome to `deliver`. A
/// panic in the generator is a refusal by name, so `deliver` always gets
/// an outcome. Without a thread the job runs here (as in a browser).
pub fn start(staged: StagedGeneration, before: Option<BeforeRun>, deliver: impl FnOnce(Outcome) + Send + 'static) -> Started {
    let run = GenRun::new(staged.name(), staged.read());
    let name = run.name.clone();
    // The slot lets a failed spawn take the job back.
    let slot = Arc::new(Mutex::new(Some(staged)));
    let worker_slot = Arc::clone(&slot);
    let (cancel, progress) = (run.cancel_flag(), Arc::clone(&run.progress));
    let spawned = std::thread::Builder::new().name("generate".into()).spawn(move || {
        if let Some(before) = before {
            before();
        }
        let job = worker_slot.lock().ok().and_then(|mut s| s.take());
        let outcome = match job {
            Some(job) => catch_unwind(AssertUnwindSafe(|| job.finish_watched(cancel, progress))).unwrap_or_else(|_| Err(internal(&name, "the generator stopped unexpectedly"))),
            None => Err(internal(&name, "the worker found no job")),
        };
        // The listener may be gone (a cancel, a closed session): by design.
        deliver(outcome);
    });
    if let Err(e) = spawned {
        tracing::warn!(op = %run.name, "no generate worker ({e}); generating on this thread");
        let outcome = match slot.lock().ok().and_then(|mut s| s.take()) {
            Some(job) => job.finish(),
            None => Err(internal(&run.name, "the worker could not start")),
        };
        return Started::Here(run, Box::new(outcome));
    }
    Started::Worker(run)
}

fn internal(name: &str, what: &str) -> CommandError {
    CommandError::Machining(format!("{name}: internal error - {what} (a bug; please report it)"))
}

/// How one outcome landed.
#[derive(Debug)]
#[must_use]
pub enum Landed {
    /// The generation is written, as one undo step.
    Written,
    /// The run was cancelled: nothing is written and nothing recorded.
    Cancelled,
    /// A background result whose operation changed while it ran: nothing
    /// is written and nothing recorded.
    Discarded,
    /// The generator refused. `wrote`: a failure record went on the
    /// operation (one undo step). `recorded`: the operation reads Failed
    /// now, or is gone; false when its inputs changed while it ran.
    Refused { err: CommandError, wrote: bool, recorded: bool },
}

/// Land `outcome` of `run` in `world`. `background`: the result comes from
/// a worker, so it lands only if its operation is still what it staged.
pub fn land(world: &World, history: &mut History, run: &GenRun, outcome: Outcome, background: bool) -> Landed {
    if run.cancelled() {
        return Landed::Cancelled;
    }
    match outcome {
        Ok(command) if background && !command.still_current(world) => Landed::Discarded,
        Ok(command) => {
            history.execute(world, command);
            Landed::Written
        }
        Err(err) => {
            let wrote = record_refusal(world, history, &run.name, &err, run.read);
            let recorded = model::find_by_name(world, &run.name).is_none_or(|e| operation::status_of(world, &e) == OpStatus::Failed);
            Landed::Refused { err, wrote, recorded }
        }
    }
}
