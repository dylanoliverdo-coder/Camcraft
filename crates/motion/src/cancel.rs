//! #3035: a cancel point inside the generators. A caller that runs a
//! generation on its own thread (the stdio MCP server's worker) installs
//! a shared flag for that thread with [`Scope::install`]. A long
//! generator calls [`check`] at a coarse step (one Z level), and a set
//! flag ends the generation with [`GenError::Cancelled`] there.
//!
//! Provenance: our own design; the cooperative cancel flag is the
//! common pattern of the standard library's `AtomicBool`. No vendor
//! material consulted.
//!
//! The flag is per thread, so a generator signature does not change and
//! a thread with no scope (the GUI, a test, the CLI) never cancels. The
//! generators run single-threaded inside one job, except the parts of
//! `crate::parallel`, whose worker threads inherit the caller's flag. A cancelled
//! generation emits no toolpath: it is a refusal, never a cut path.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::machining2d::GenError;

thread_local! {
    static FLAG: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
    static PASSED: Cell<u64> = const { Cell::new(0) };
    static INNER_PASSED: Cell<u64> = const { Cell::new(0) };
}

/// The cancel flag of this thread while the scope lives. Drop restores
/// the flag that was there before.
#[must_use = "the flag is uninstalled when the scope drops"]
pub struct Scope {
    prev: Option<Arc<AtomicBool>>,
}

impl Scope {
    /// Install `flag` as this thread's cancel flag.
    pub fn install(flag: Arc<AtomicBool>) -> Self {
        let prev = FLAG.with(|f| f.borrow_mut().replace(flag));
        Self { prev }
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        let prev = self.prev.take();
        FLAG.with(|f| *f.borrow_mut() = prev);
    }
}

/// True when this thread's cancel flag is set.
#[must_use]
pub fn requested() -> bool {
    FLAG.with(|f| f.borrow().as_ref().is_some_and(|a| a.load(Ordering::Relaxed)))
}

/// This thread's cancel flag, if a scope installed one. #4444: the parts
/// of a generation (`crate::parallel`) install it on their worker threads.
#[must_use]
pub fn current_flag() -> Option<Arc<AtomicBool>> {
    FLAG.with(|f| f.borrow().clone())
}

/// How many cancel points this thread reached, with or without a scope.
/// The count wraps. It is a reading only: a test takes the difference
/// around one generation to see that a generator has its cancel points.
#[must_use]
pub fn points_reached() -> u64 {
    PASSED.with(Cell::get)
}

/// How many inner-loop cancel points this thread reached, with or without a
/// scope. Separate from [`points_reached`] so callers that pin exact
/// progress step counts per level keep their counts unchanged.
#[must_use]
pub fn inner_points_reached() -> u64 {
    INNER_PASSED.with(Cell::get)
}

/// A cancel point: `Err(GenError::Cancelled)` when this thread's cancel
/// flag is set. It also counts one step on this thread's progress sink.
pub fn check() -> Result<(), GenError> {
    PASSED.with(|n| n.set(n.get().wrapping_add(1)));
    // #4444: a cancel point is also one step of the progress reading.
    crate::progress::step();
    if requested() {
        return Err(GenError::Cancelled);
    }
    Ok(())
}

/// Inner-loop cancel point: returns `Err(GenError::Cancelled)` when the
/// thread's cancel flag is set, without emitting a progress step.
pub fn check_inner() -> Result<(), GenError> {
    INNER_PASSED.with(|n| n.set(n.get().wrapping_add(1)));
    if requested() {
        return Err(GenError::Cancelled);
    }
    Ok(())
}

/// Poll [`check_inner`] whenever `idx & mask == 0` (`mask = 2^k - 1`).
pub fn check_every(idx: usize, mask: usize) -> Result<(), GenError> {
    if idx & mask == 0 {
        return check_inner();
    }
    Ok(())
}

/// Poll [`check`] on iteration 0 and [`check_every`] afterwards.
pub fn check_first_and_every(idx: usize, mask: usize) -> Result<(), GenError> {
    if idx == 0 {
        return check();
    }
    check_every(idx, mask)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thread_without_a_scope_never_cancels() {
        assert!(check().is_ok());
    }

    #[test]
    fn a_set_flag_cancels_only_inside_its_scope() {
        let flag = Arc::new(AtomicBool::new(true));
        {
            let _s = Scope::install(Arc::clone(&flag));
            assert_eq!(check(), Err(GenError::Cancelled));
        }
        assert!(check().is_ok(), "the scope's drop uninstalls the flag");
    }

    #[test]
    fn each_check_is_counted_with_or_without_a_scope() {
        let n0 = points_reached();
        assert!(check().is_ok());
        let _s = Scope::install(Arc::new(AtomicBool::new(true)));
        assert_eq!(check(), Err(GenError::Cancelled));
        assert_eq!(points_reached().wrapping_sub(n0), 2);
    }

    #[test]
    fn a_flag_set_later_is_seen_at_the_next_check() {
        let flag = Arc::new(AtomicBool::new(false));
        let _s = Scope::install(Arc::clone(&flag));
        assert!(check().is_ok());
        flag.store(true, Ordering::Relaxed);
        assert_eq!(check(), Err(GenError::Cancelled));
    }
}
