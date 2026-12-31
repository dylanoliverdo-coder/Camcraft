//! #2257: a finished generation lands here, on the UI thread: through the
//! history as one undoable `GenerateOperation`, or as its refusal. #4480:
//! a refusal goes on the operation as a stored failure, so every surface
//! reads Failed. #5504: how a background job ended goes to the Jobs tab's
//! log (`ended`); a failure that no operation state records stays there.
//! Moved out of `gen_worker.rs` for its size; the code is unchanged apart
//! from the Jobs log. #6891: the write, the discard and the failure
//! record are the app's one landing (`camcraft_app::jobs::land`), the
//! same as MCP's; this file shows what it did.
//! Provenance: our own code; no HSMWorks material.

use camcraft_app::commands::{CommandError, GenerateOperation};
use camcraft_app::jobs::{self, GenRun, Landed};
use camcraft_app::mcp::LiveGenerate;
use camcraft_app::model;

use super::GENERATE_FAILED;
use super::ended::job_end;
use crate::mcp_generate::Landed as LiveLanded;
use crate::state::{ErrorScope, State, UiTarget};

impl State {
    /// Write a finished generation through the history, or show its
    /// refusal. A background result whose operation changed since it was
    /// staged is discarded, named.
    pub(super) fn land_generation(&mut self, run: &GenRun, result: Result<GenerateOperation, CommandError>, background: bool) {
        let name = run.name();
        match jobs::land(&self.world, &mut self.history, run, result, background) {
            // A cancelled run's result has no listener; nothing to show.
            Landed::Cancelled => {}
            Landed::Discarded => {
                // #5504: no operation state records a discarded result, so
                // the Jobs tab keeps it until the operation generates again.
                self.gen_jobs.ended.fail(name, "the operation changed while it generated");
                self.gen_jobs.live.note(name, LiveLanded::Discarded);
                self.report_generation_problem(
                    name,
                    format!("generation of {name} discarded: the operation changed while it generated - generate it again"),
                    background,
                );
            }
            Landed::Written => {
                self.doc_version += 1;
                self.gen_jobs.live.note(name, LiveLanded::Generated);
                let cache = model::find_by_name(&self.world, name).and_then(|e| model::toolpath_of(&self.world, &e));
                // #5488: the count and the refusal come from the one operation state.
                let os = model::find_by_name(&self.world, name).map(|e| crate::operation_state::OperationState::of(&self.world, &e));
                // #5504: a refused path stands in the Jobs tab from the
                // operation state; only a clean end is a short log item.
                if background && let Some(end) = job_end(os.as_ref()) {
                    self.gen_jobs.ended.push(name, end);
                }
                *self.status = match (cache, os) {
                    // What the generator could not do as asked rides the same line (M8.1).
                    (Some(tp), Some(o)) => {
                        let est = model::find_by_name(&self.world, name).and_then(|e| crate::operation_state::estimate_text(&self.world, &e, o.word));
                        let facts = tp.path.facts(self.units());
                        std::iter::once(o.generated_text(name, est.as_deref(), &facts)).chain(tp.path.notes.iter().cloned()).collect::<Vec<_>>().join(" - ")
                    }
                    _ => format!("{name} is generated"),
                };
            }
            Landed::Refused { err, wrote, recorded } => {
                // #4480: the failure went on the operation, as one undo
                // step, before the refusal below is taken against the
                // document (it would retire otherwise). A staged run
                // records only against the inputs it read (#6876, #6891).
                if wrote {
                    self.doc_version += 1;
                }
                // #7031: a live generate call answers with the same text.
                self.gen_jobs.live.note(name, LiveLanded::Refused(LiveGenerate::refusal_text(name, &err)));
                // #5504: a failure that the operation does not record (its
                // inputs changed while it ran) stays in the Jobs tab.
                if !recorded {
                    self.gen_jobs.ended.fail(name, &err.to_string());
                }
                if self.report_generation_problem(name, format!("{GENERATE_FAILED} {err}"), background) {
                    // #261: the refusal's spot and the moves it had built.
                    self.feedback_at = err.location().map(|p| [p.x, p.y, p.z]);
                    self.feedback_ghost = err.ghost().cloned();
                }
                crate::issues_view::tell_in_issues(self, name);
            }
        }
    }

    /// Keep a background result visible without attaching its inline
    /// refusal and viewport marks to another operation's page.
    pub(super) fn report_generation_problem(&mut self, name: &str, message: String, background: bool) -> bool {
        if background && !matches!(self.pane_target(), UiTarget::Operation(target) if target == name) {
            *self.status = message;
            return false;
        }
        self.refuse(ErrorScope::Operation, message);
        true
    }

    /// For tests: land `result` for `name` as a run that read the live
    /// inputs; `background` false is a foreground generation.
    #[cfg(test)]
    pub(crate) fn land_for_test(&mut self, name: &str, result: Result<GenerateOperation, CommandError>, background: bool) {
        self.land_generation(&GenRun::new(name, super::Read::Now), result, background);
    }
}

impl super::GenJobs {
    /// #4444 S2: a new request for the operation that runs now owns its
    /// result. The running run is retired: its cancel flag is set and its
    /// receiver dropped, so it lands nothing, also when the operation's
    /// values return to those it read (an edit, then an undo). Its thread
    /// still runs to its next cancel point; a bound on such draining runs
    /// is slice S3's work.
    pub(super) fn supersede(&mut self, name: &str) {
        if self.running.as_ref().is_some_and(|r| r.name == name) {
            self.rx = None;
            if let Some(old) = self.running.take() {
                old.job.cancel();
                // As `abandon`: the Jobs tab names the retired run.
                self.ended.push(&old.name, super::JobEnd::Cancelled);
            }
        }
    }

    /// #7031: `name` runs on the worker or waits in its queue.
    pub(crate) fn holds(&self, name: &str) -> bool {
        self.running.as_ref().is_some_and(|r| r.name == name) || self.queue.iter().any(|q| q == name)
    }

    /// For tests: what the running job read, for its refusal record.
    #[cfg(test)]
    pub(crate) fn running_read(&self) -> Option<super::Read> {
        self.running.as_ref().map(|r| r.job.read())
    }
}
