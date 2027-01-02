//! #10067: the status line of a running import. It is written over the
//! import's own line only, and a queued import leaves a refusal.
//!
//! Gate map: covers ui::state, ui::egui_app::status_alert.
//! Provenance: our own tests over our own UI; no HSMWorks material.

use std::sync::atomic::Ordering;
use std::sync::mpsc;

use crate::state::{CommandKind, State};

#[test]
fn the_elapsed_text_of_an_import_goes_on_until_another_line_is_written() {
    let mut state = State::new();
    let (_tx, rx) = mpsc::channel();
    let _flags = state.import_with_for_test(std::path::PathBuf::from("bracket.step"), rx);
    state.age_import_for_test();
    for poll in 1..=2 {
        let before = state.status.serial();
        state.poll_workers();
        assert!(state.status.starts_with("importing bracket\u{2026} ") && state.status.ends_with('s'), "{}", *state.status);
        assert!(state.status.serial() > before, "poll {poll} writes the text again");
    }
    *state.status = "saved part.camproj".to_owned();
    state.poll_workers();
    assert_eq!(state.status, "saved part.camproj");
}

/// A queued import starts by itself, so it does not take a refusal away. It
/// takes the place of an ordinary line, as before.
#[test]
fn a_queued_import_that_starts_leaves_a_refusal() {
    for (said, stays) in [("cannot add an operation: no tool", true), ("saved part.camproj", false)] {
        let mut state = State::new();
        let (_tx, rx) = mpsc::channel();
        let (_stop, ended) = state.import_with_for_test(std::path::PathBuf::from("bracket.step"), rx);
        state.cancel_import();
        state.run(CommandKind::ImportFile(std::env::temp_dir().join("camcraft-10067-missing.step")));
        assert!(state.import_progress().is_some_and(|row| row.waiting), "it waits for the cancelled worker");
        *state.status = said.to_owned();
        ended.store(true, Ordering::Release);
        // One poll starts it; its result can land at the next poll only.
        state.poll_workers();
        assert!(state.import_progress().is_some_and(|row| !row.waiting), "it runs now");
        assert_eq!(state.status == said, stays, "{said:?} became {:?}", *state.status);
    }
}
