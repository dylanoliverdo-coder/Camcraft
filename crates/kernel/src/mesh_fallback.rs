//! The constrained-mesher fallback of the machining mesh (#3444): where the
//! display planner capped a face over its tolerance, solidcore-tess's
//! constrained mesher plans the body again. It runs on a worker thread that
//! the caller stops waiting for when its token is cancelled (#3512): the
//! mesher has no cancellation hook, so a cancelled run finishes on its own
//! inside its bounds and its plan is dropped, never used. Such a run still
//! counts: the next fallback waits for it, so one run at most is alive
//! (#5955). The faces it replaced are said in a note, and a fallback that
//! fails keeps the capped face and its sag in the refusal (#3511).
//! Provenance: our own seam over the public `mesh` and `plan` API of
//! solidcore-tess (Apache-2.0); no HSMWorks material consulted.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

use solidcore::kernel::CancelToken;
use solidcore_record::brep::Brep;
use solidcore_tess::{MeshSpec, PlanStats, TessPlan};

use crate::machining_mesh::MeshRefusal;

/// The stage a cancel while the fallback runs names ([`MeshRefusal::TimedOut`]).
pub(crate) const STAGE: &str = "the constrained mesher";

/// The stage a cancel names while the fallback waits for an earlier run.
pub(crate) const WAIT: &str = "waiting for an earlier constrained-mesher run";

/// How often the caller polls its token while the fallback runs.
const POLL: Duration = Duration::from_millis(20);

/// The worker's stack: the evaluator recurses, as for the sweep pool
/// (`mesh_sweep::sweep_pool`).
const STACK: usize = 8 << 20;

/// The constrained-mesher runs alive in this process, abandoned ones
/// included: at most one at a time (#5955's one import worker), see [`turn`].
static LIVE: AtomicUsize = AtomicUsize::new(0);

/// How many constrained-mesher runs are alive now, a run abandoned after a
/// cancel included, until the mesher's own bounds end it.
#[must_use]
pub fn constrained_mesher_runs() -> usize {
    LIVE.load(Ordering::Acquire)
}

/// One live run, counted in [`LIVE`] until it is dropped.
struct Turn;

impl Drop for Turn {
    fn drop(&mut self) {
        LIVE.fetch_sub(1, Ordering::AcqRel);
    }
}

/// The turn of one run of the constrained mesher: at once when no run is
/// alive, else after the live one ends, polling `stop` while it waits. A
/// cancel while it waits names the wait ([`WAIT`]), not the run.
fn turn(stop: &CancelToken) -> Result<Turn, MeshRefusal> {
    let mut said = false;
    loop {
        if LIVE.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire).is_ok() {
            return Ok(Turn);
        }
        if stop.is_cancelled() {
            return Err(MeshRefusal::TimedOut(WAIT));
        }
        if !said {
            tracing::info!("machining mesh: {STAGE} waits for an earlier run, one a cancel left running, to end");
            said = true;
        }
        std::thread::sleep(POLL);
    }
}

/// A face the display planner left over its tolerance.
struct Capped {
    face: usize,
    sag: f64,
    tol: f64,
}

/// The display plan `display` of `record` at `chord`, or the constrained
/// mesher's plan where the display plan capped a face over its tolerance,
/// with one note for each face so replaced. The caller judges either plan
/// as it judges every plan.
pub(crate) fn display_or_constrained(
    record: &Brep,
    display: (TessPlan, PlanStats),
    chord: f64,
    size: f64,
    stop: &CancelToken,
) -> Result<(TessPlan, PlanStats, Vec<String>), MeshRefusal> {
    let capped: Vec<Capped> = display
        .1
        .over_tolerance
        .iter()
        .filter(|o| !o.within)
        .map(|o| Capped { face: o.face, sag: o.sag, tol: o.tol })
        .collect();
    let Some(first) = capped.first() else {
        return Ok((display.0, display.1, Vec::new()));
    };
    if stop.is_cancelled() {
        return Err(MeshRefusal::TimedOut(STAGE));
    }
    let failed = |why: String| MeshRefusal::FallbackFailed { face: first.face, sag: first.sag, tol: first.tol, why };
    let (plan, stats) = run(record, chord, size, stop)?.map_err(failed)?;
    let notes = capped
        .iter()
        .map(|c| {
            format!(
                "face {}: the display planner capped it at {:.3e} mm sag over the {:e} mm chord; the constrained mesher replaced the display plan",
                c.face, c.sag, c.tol
            )
        })
        .collect::<Vec<_>>();
    for n in &notes {
        tracing::info!("machining mesh: {n}");
    }
    Ok((plan, stats, notes))
}

/// The constrained mesher's plan, or why it failed (`Ok(Err)`); `Err`: a
/// cancel while it ran.
fn run(
    record: &Brep,
    chord: f64,
    size: f64,
    stop: &CancelToken,
) -> Result<Result<(TessPlan, PlanStats), String>, MeshRefusal> {
    let mesh = move |record: &Brep| {
        catch_unwind(AssertUnwindSafe(|| solidcore_tess::mesh(record, &MeshSpec::chord(chord), size, None)))
            .map_err(|_| "the constrained mesher panicked".to_string())
            .and_then(|r| r.map_err(|e| e.to_string()))
    };
    // The worker owns its copy of the record: it may outlive this call.
    let owned = record.clone();
    let held = turn(stop)?;
    // The mesher's own log lines keep the import's span.
    let span = tracing::Span::current();
    let (tx, rx) = channel();
    let spawned = std::thread::Builder::new()
        .name("camcraft-kernel-constrained-mesher".into())
        .stack_size(STACK)
        .spawn(move || {
            let _held = held;
            let _span = span.enter();
            if tx.send(mesh(&owned)).is_err() {
                tracing::debug!("machining mesh: {STAGE} ended after its cancel; its plan is dropped");
            }
        });
    if let Err(e) = spawned {
        // No worker: run it here, as before #3512, to its own bounds. The
        // closure and its turn are gone with the spawn, so take it again.
        tracing::warn!("machining mesh: {STAGE} runs without its cancel: {e}");
        let _held = turn(stop)?;
        return Ok(mesh(record));
    }
    loop {
        if stop.is_cancelled() {
            return Err(MeshRefusal::TimedOut(STAGE));
        }
        match rx.recv_timeout(POLL) {
            Ok(done) => return Ok(done),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(Err(format!("{STAGE} stopped without a plan"))),
        }
    }
}
