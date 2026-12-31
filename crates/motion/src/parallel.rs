//! #4444 part 2: the independent parts of one generation (Z levels, region
//! pieces, guide sets, entry proofs) run on the shared thread pool, and the
//! output is the same for any thread count. A planner that holds a list of
//! independent parts calls [`map_parts`]. A stage that reads an earlier
//! part's result (remaining stock) stays serial and does not call it.
//!
//! Provenance: our own design (`docs/decisions/4444-part-threads.md`).
//! rayon's ordered collect (as the batch generation of M5.3 B uses it) and
//! the standard library's `catch_unwind`. No vendor material consulted.
//!
//! The laws, pinned in `parallel_tests.rs`:
//! - The results come back in input order, the same for 1 and N threads.
//! - The refusal is the one of the lowest failing part, for any thread
//!   count (the serial order of refusals).
//! - A panic in one part gives one clean refusal and no toolpath.
//! - The caller's cancel flag and progress sink reach every worker thread,
//!   so Cancel stops the threaded parts and their cancel points count on
//!   the caller's progress. A count only adds: it never changes the output.
//! - The pool is rayon's global pool, the one that the batch generation of
//!   the app uses, so a batch and the parts of one operation share it. The
//!   browser build (wasm32) runs the parts serially, without threads.
//! - In a round of multiple jobs ([`batch_map`], #4444 S7a), each job runs
//!   its parts on its own thread so the pool can run jobs side by side.
//!   A singleton round keeps the usual part-thread limit.

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use crate::machining2d::GenError;

/// The process limit of threads for the parts of one operation; 0 means
/// the size of the current pool.
static PART_THREADS: AtomicUsize = AtomicUsize::new(0);

/// Set the process limit of threads for the parts of one operation. 0 is
/// the size of the current pool, 1 runs every part on the caller's thread.
pub fn set_part_threads(n: usize) {
    PART_THREADS.store(n, Ordering::Relaxed);
}

/// The process limit of threads for the parts of one operation (0: the
/// size of the current pool).
#[must_use]
pub fn part_threads() -> usize {
    PART_THREADS.load(Ordering::Relaxed)
}

/// The refusal of a part that panicked.
pub const PART_PANICKED: &str = "a part of the generation stopped with an internal error";

/// Run `f` on each item, the parts on at most [`part_threads`] threads of
/// the shared pool, and give the results in input order, or the refusal of
/// the lowest failing part.
pub fn map_parts<T, R, F>(items: &[T], f: F) -> Result<Vec<R>, GenError>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> Result<R, GenError> + Sync,
{
    map_parts_with(part_threads(), items, f)
}

/// [`map_parts`] with an explicit thread limit (0: the size of the current
/// pool; 1: serial on the caller's thread).
pub fn map_parts_with<T, R, F>(threads: usize, items: &[T], f: F) -> Result<Vec<R>, GenError>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> Result<R, GenError> + Sync,
{
    let threads = effective_threads(threads).min(items.len());
    if threads <= 1 {
        return items.iter().map(|t| guarded(&f, t)).collect();
    }
    threaded(threads, items, &f)
}

/// The number of threads a limit gives in the current pool: one on the
/// browser build and inside a batch task.
fn effective_threads(limit: usize) -> usize {
    if cfg!(target_arch = "wasm32") || in_batch() {
        return 1;
    }
    let pool = rayon::current_num_threads().max(1);
    if limit == 0 { pool } else { limit.min(pool) }
}

/// One part, with a panic turned into a refusal.
fn guarded<T, R, F>(f: &F, item: &T) -> Result<R, GenError>
where
    F: Fn(&T) -> Result<R, GenError>,
{
    catch_unwind(AssertUnwindSafe(|| f(item))).unwrap_or_else(|_| Err(GenError::Invalid(PART_PANICKED.to_owned())))
}

/// The parts in `threads` contiguous groups, one task each, so that at
/// most `threads` parts run at one time. Each task inherits the caller's
/// cancel flag and progress sink.
fn threaded<T, R, F>(threads: usize, items: &[T], f: &F) -> Result<Vec<R>, GenError>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> Result<R, GenError> + Sync,
{
    use rayon::prelude::*;

    let flag = crate::cancel::current_flag();
    let sink = crate::progress::current_sink();
    // The lowest index that failed so far: a later part is not needed (its
    // result is dropped) and is skipped; a lower part still runs, so the
    // refusal is the serial one.
    let failed = AtomicUsize::new(usize::MAX);
    let size = items.len().div_ceil(threads);
    let groups: Vec<Vec<Option<Result<R, GenError>>>> = items
        .par_chunks(size)
        .enumerate()
        .map(|(g, chunk)| {
            let _cancel = flag.as_ref().map(|a| crate::cancel::Scope::install(Arc::clone(a)));
            let _progress = sink.as_ref().map(|p| crate::progress::Scope::install(Arc::clone(p)));
            let mut out = Vec::with_capacity(chunk.len());
            for (k, item) in chunk.iter().enumerate() {
                let i = g * size + k;
                if i > failed.load(Ordering::Relaxed) {
                    out.push(None);
                    break;
                }
                let r = guarded(f, item);
                if r.is_err() {
                    failed.fetch_min(i, Ordering::Relaxed);
                    out.push(Some(r));
                    break;
                }
                out.push(Some(r));
            }
            out
        })
        .collect();
    let mut results = Vec::with_capacity(items.len());
    for r in groups.into_iter().flatten() {
        // A skipped part lies after a failed one, which returns first.
        let Some(r) = r else { break };
        results.push(r?);
    }
    if results.len() == items.len() {
        Ok(results)
    } else {
        Err(GenError::Invalid(PART_PANICKED.to_owned()))
    }
}

thread_local! {
    /// Whether this thread runs a task of a batch of jobs now.
    static IN_BATCH: Cell<bool> = const { Cell::new(false) };
}

/// The number of batch tasks that [`batch_map`] started in this process (a
/// diagnostic count; it only adds).
static BATCH_TASKS: AtomicU64 = AtomicU64::new(0);

/// Marks this thread as the thread of a batch task until the scope ends;
/// the mark before it comes back on drop (also on an unwind).
#[derive(Debug)]
#[must_use]
pub struct BatchScope {
    was: bool,
}

impl BatchScope {
    /// Marks this thread as the thread of a batch task.
    pub fn install() -> Self {
        Self { was: IN_BATCH.with(|b| b.replace(true)) }
    }
}

impl Drop for BatchScope {
    fn drop(&mut self) {
        let was = self.was;
        IN_BATCH.with(|b| b.set(was));
    }
}

/// Whether this thread runs a batch task now: then the parts of its job
/// run on this thread only.
#[must_use]
pub fn in_batch() -> bool {
    IN_BATCH.with(Cell::get)
}

/// The number of batch tasks that [`batch_map`] started so far.
#[must_use]
pub fn batch_tasks_run() -> u64 {
    BATCH_TASKS.load(Ordering::SeqCst)
}

/// Runs `f(index, job)` on the shared pool and gives results in input order.
/// Rounds of two or more jobs mark each job as a batch task ([`BatchScope`]).
pub fn batch_map<T, R, F>(jobs: Vec<T>, f: F) -> Vec<R>
where
    T: Send,
    R: Send,
    F: Fn(usize, T) -> R + Sync + Send,
{
    use rayon::prelude::*;

    let is_batch = jobs.len() > 1;
    jobs.into_par_iter()
        .enumerate()
        .map(|(ix, job)| {
            let _batch = is_batch.then(|| {
                let scope = BatchScope::install();
                BATCH_TASKS.fetch_add(1, Ordering::SeqCst);
                scope
            });
            f(ix, job)
        })
        .collect()
}

#[cfg(test)]
#[path = "parallel_tests.rs"]
mod tests;
