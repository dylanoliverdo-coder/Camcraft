//! #7031: a live `generate` call (`camcraft-cli --ui ... call generate`, or
//! an agent on the window's MCP port) runs on the window's background
//! generation worker (#2257), not on the UI thread. The window keeps its
//! frames, its progress overlay and its Cancel while the call waits. Each
//! operation of the call goes through the worker's own queue and lands
//! through `land_generation`, as the user's Generate does; the client gets
//! its one answer when the last operation ends. A cancelled run lands
//! nothing, and its client gets a cancelled answer.
//! Provenance: our own code over the app's live seam
//! (`camcraft_app::mcp::LiveGenerate`); no HSMWorks material.

use camcraft_app::mcp::{LiveGenerate, LiveOptions, LiveStart, Request};

use crate::state::State;

/// The live generate call that waits for the worker, and how its current
/// operation ended. Ephemeral UI state, in [`crate::gen_worker::GenJobs`].
#[derive(Default)]
pub struct LiveSlot {
    job: Option<LiveJob>,
    /// How the current operation landed; `None` while it runs, and when
    /// it ended without landing (a cancel).
    landed: Option<Landed>,
    /// The window's document was replaced (New, Open) while the call
    /// waited: nothing more of it runs, in either document.
    replaced: bool,
}

struct LiveJob {
    request: Request,
    call: LiveGenerate,
    /// The operation that the worker runs for this call.
    current: Option<String>,
}

/// How one operation of the call ended in `land_generation`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Landed {
    Generated,
    /// The refusal text, as the answer gives it.
    Refused(String),
    /// The operation changed while it generated.
    Discarded,
    /// The worker ended with no result.
    Failed(String),
}

impl LiveSlot {
    /// Note how `name` ended, when it is the current operation of the call.
    pub(crate) fn note(&mut self, name: &str, landed: Landed) {
        if self.job.as_ref().and_then(|j| j.current.as_deref()) == Some(name) {
            self.landed = Some(landed);
        }
    }

    /// The document is replaced: the waiting call ends at the next poll,
    /// before it hands another operation to the worker.
    pub(crate) fn document_replaced(&mut self) {
        self.replaced = self.job.is_some();
    }

    /// A live generate call waits for its answer.
    #[must_use]
    pub fn waiting(&self) -> bool {
        self.job.is_some()
    }
}

/// Take `request` when it is a live generate call and the window
/// generates in the background; else hand it back to be answered at once.
pub(crate) fn take(state: &mut State, request: Request, options: &LiveOptions) -> Option<Request> {
    if !state.gen_jobs.background {
        return Some(request);
    }
    let start = camcraft_app::mcp::start_live_generate(
        &state.world,
        &mut state.history,
        state.project_path.as_deref(),
        request.line(),
        options,
    );
    match start {
        LiveStart::Other => return Some(request),
        LiveStart::Answered(answer) => request.answer(answer.reply),
        LiveStart::Started(call) => match state.gen_jobs.live.job.as_ref() {
            Some(running) => {
                // Name what runs: the call's operation on the worker, or the
                // one it waits to hand over behind the window's own run.
                let what = match (running.current.as_deref(), running.call.peek()) {
                    (Some(name), _) => name.to_owned(),
                    (None, Some(name)) => format!("{name}, waiting for the window's own generation"),
                    (None, None) => "waiting for the window's own generation".to_owned(),
                };
                request.answer(Some(call.busy_answer(&what)));
            }
            None => {
                state.gen_jobs.live.landed = None;
                state.gen_jobs.live.replaced = false;
                state.gen_jobs.live.job = Some(LiveJob { request, call, current: None });
                *state.status = "agent: generate (on the background worker)".to_owned();
                advance(state);
            }
        },
    }
    None
}

/// Move the waiting call on: note how its current operation ended, hand
/// the next one to the worker, or answer the client. Runs after each
/// worker poll, so the answer goes out in the frame where the last
/// operation lands.
pub(crate) fn advance(state: &mut State) {
    loop {
        let Some(current) = state.gen_jobs.live.job.as_ref().map(|j| j.current.clone()) else { return };
        // #2257: an operation of the old document never runs in the new.
        if state.gen_jobs.live.replaced {
            let reply = state.gen_jobs.live.job.as_ref().map(|j| j.call.replaced()).unwrap_or_default();
            end(state, reply);
            return;
        }
        if let Some(name) = current {
            let landed = state.gen_jobs.live.landed.take();
            // Still on the worker, or waiting in its queue.
            if landed.is_none() && state.gen_jobs.holds(&name) {
                return;
            }
            let Some(job) = state.gen_jobs.live.job.as_mut() else { return };
            job.current = None;
            let reply = match landed {
                Some(Landed::Generated) => job.call.landed(&state.world, &mut state.history, &name).err(),
                Some(Landed::Refused(text)) => {
                    job.call.refused(text);
                    None
                }
                Some(Landed::Discarded) => Some(job.call.discarded(&name)),
                Some(Landed::Failed(why)) => Some(job.call.failed(&name, &why)),
                // It left the worker with no result: a cancel.
                None => Some(job.call.cancelled(&name)),
            };
            if let Some(reply) = reply {
                end(state, reply);
                return;
            }
            continue;
        }
        // The user's own generation, or a batch, goes first.
        if state.gen_jobs.busy() {
            return;
        }
        let Some(job) = state.gen_jobs.live.job.as_mut() else { return };
        match job.call.next(&state.world) {
            Some(name) => {
                // Current before the hand-over: a refusal at staging lands
                // at once, and `note` must find it.
                job.current = Some(name.clone());
                state.generate_now_or_queue(name);
            }
            None => {
                let reply = job.call.finish();
                end(state, reply);
                return;
            }
        }
    }
}

fn end(state: &mut State, reply: String) {
    state.gen_jobs.live.landed = None;
    state.gen_jobs.live.replaced = false;
    if let Some(job) = state.gen_jobs.live.job.take() {
        job.request.answer(Some(reply));
    }
    state.doc_version += 1;
    *state.status = "agent: generate".to_owned();
}
