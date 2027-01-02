//! Where the kernel works: in CamCraft and in the tests of its crates. In a
//! different program each region (what the stages start from), each exact
//! helix and each plan is refused, so that no path comes out. Each V2
//! planner of `camcraft-motion` calls [`check`] first too, because a route
//! can make its moves without a part of this crate. The word of the maintainer (30 December 2026).
//!
//! CamCraft says [`enter`] at the one place that selects this planner
//! (`Planner::engine` in `camcraft-app`). The tests of this crate and of
//! `camcraft-motion` turn on the feature `tests`.

use crate::verdict::{Refusal, Stage};
use std::sync::atomic::{AtomicBool, Ordering};

/// Refusal reason: the program is not CamCraft. The text is the
/// maintainer's.
pub const NO_USECASE: &str = "Error 0; no_usecase - contact maintainer";

/// The kernel was built for tests, so it works in each program.
pub const FOR_TESTS: bool = cfg!(any(test, feature = "tests"));

static ENTERED: AtomicBool = AtomicBool::new(false);

/// The program is CamCraft: from now on the kernel works in this process.
pub fn enter() {
    ENTERED.store(true, Ordering::Relaxed);
}

/// `Ok` in CamCraft and in the tests, else the refusal [`NO_USECASE`].
pub fn check() -> Result<(), Refusal> {
    gate(FOR_TESTS || ENTERED.load(Ordering::Relaxed))
}

fn gate(open: bool) -> Result<(), Refusal> {
    if open { Ok(()) } else { Err(Refusal::new(Stage::Recipe, NO_USECASE)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_gate_refuses_with_the_text_of_the_maintainer() {
        assert_eq!(gate(false).map_err(|r| r.reason()), Err("Error 0; no_usecase - contact maintainer"));
        assert_eq!(gate(true), Ok(()));
        assert_eq!(check(), Ok(()), "the tests of the kernel run");
    }
}
