//! #7121: a stop point inside the verifier's longest scan. The thread that
//! runs a generation job installs the job's cancel flag with
//! [`Scope::install`]. The plane scan of the shank and holder law reads it
//! one time for each cut plane and ends early when it is set.
//!
//! Provenance: our own design; the cooperative stop flag is the common
//! pattern of the standard library's `AtomicBool`, the same as
//! `camcraft_motion::cancel` (this crate is below that one and cannot name
//! it). No vendor material consulted.
//!
//! A scan that ended early is NOT a verdict: it names no finding for the
//! planes that it did not read. So the stop is sticky for its scope:
//! [`cut_short`] stays true until the scope drops, also if the flag is
//! cleared. The caller that installs a scope must read [`cut_short`] after
//! the job and refuse the whole result when it is true. A thread with no
//! scope (a test, the CLI, the synchronous MCP tool) never stops.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

thread_local! {
    static FLAG: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
    static CUT_SHORT: Cell<bool> = const { Cell::new(false) };
}

/// The stop flag of this thread while the scope lives. Drop restores the
/// flag and the reading that were there before.
#[must_use = "the flag is uninstalled when the scope drops"]
pub struct Scope {
    prev: Option<Arc<AtomicBool>>,
    prev_cut: bool,
}

impl Scope {
    /// Install `flag` as this thread's stop flag, with a clear reading.
    pub fn install(flag: Arc<AtomicBool>) -> Self {
        let prev = FLAG.with(|f| f.borrow_mut().replace(flag));
        let prev_cut = CUT_SHORT.with(|c| c.replace(false));
        Self { prev, prev_cut }
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        let prev = self.prev.take();
        FLAG.with(|f| *f.borrow_mut() = prev);
        // An inner scope that was cut short leaves the outer one cut short.
        let prev_cut = self.prev_cut;
        CUT_SHORT.with(|c| c.set(prev_cut || (c.get() && FLAG.with(|f| f.borrow().is_some()))));
    }
}

/// A stop point: true when this thread's stop flag is set. A true answer
/// is recorded, because the scan that asked ends early.
#[must_use]
pub fn requested() -> bool {
    let stop = FLAG.with(|f| f.borrow().as_ref().is_some_and(|a| a.load(Ordering::Relaxed)));
    if stop {
        CUT_SHORT.with(|c| c.set(true));
    }
    stop
}

/// True when a scan of this thread ended early in the current scope. The
/// verify result of such a job is not complete and must not be used.
#[must_use]
pub fn cut_short() -> bool {
    CUT_SHORT.with(Cell::get)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thread_without_a_scope_never_stops() {
        assert!(!requested());
        assert!(!cut_short());
    }

    #[test]
    fn a_stop_is_sticky_for_its_scope_and_ends_with_it() {
        let flag = Arc::new(AtomicBool::new(false));
        {
            let _s = Scope::install(Arc::clone(&flag));
            assert!(!requested());
            assert!(!cut_short(), "a clear flag cuts nothing short");
            flag.store(true, Ordering::Relaxed);
            assert!(!cut_short(), "a set flag that no scan read cut nothing short");
            assert!(requested());
            flag.store(false, Ordering::Relaxed);
            assert!(cut_short(), "a cleared flag does not make the scan complete");
        }
        assert!(!cut_short(), "the scope's drop ends the reading");
        assert!(!requested());
    }

    #[test]
    fn an_inner_scope_cut_short_leaves_the_outer_scope_cut_short() {
        let outer = Scope::install(Arc::new(AtomicBool::new(false)));
        {
            let _inner = Scope::install(Arc::new(AtomicBool::new(true)));
            assert!(requested());
        }
        assert!(cut_short(), "the outer job holds the inner scan's result");
        drop(outer);
        assert!(!cut_short());
    }
}
