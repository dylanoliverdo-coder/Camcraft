//! #4444: a background generation shows its live progress (the progress
//! card, #5955 the kit's `progress_action`, and
//! operation page), and Cancel stops the worker: the job's cancel flag is
//! set, and a result that comes after Cancel lands nothing - the
//! operation keeps the state it had, never a partial path.
//!
//! Gate map: covers ui::gen_worker, ui::egui_app::view_notices, ui::egui_app::op_page.
//! Provenance: our own tests over our own UI; no HSMWorks material.

use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::Duration;

use camcraft_app::commands::GenerateOperation;

use super::super::view_notices::CANCEL;
use super::super::op_page::status_text;
use super::structural::painted;
use egui_kittest::kittest::NodeT;
use super::*;
use crate::gen_worker::{GenProgress, overlay_text};

// #4444 S2: the run-ownership pins sit next to the cancel pins (the test
// list in `tests.rs` is over its size and must not grow).
#[path = "generate_ownership.rs"]
mod generate_ownership;

fn overlay(h: &Harness<'static, ShellUi>) -> Option<String> {
    // The card's row ends in its seconds; the op page's line does not.
    painted(h).into_iter().map(|(t, _)| t).find(|t| t.starts_with("Generating ") && t.ends_with(" s"))
}

#[test]
fn the_overlay_and_the_op_page_show_the_live_percent_and_it_never_goes_back() {
    let mut h = shell_harness();
    h.run();
    let (_tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    let (_, progress) = h.state().state.gen_jobs.running_handles().expect("a running job");
    h.run_steps(2);
    let text = overlay(&h).expect("the overlay shows");
    assert!(!text.contains('%') && !text.contains("step"), "no amount before the first step: {text}");
    progress.add_total(4);
    progress.add_steps(1);
    h.run_steps(2);
    let text = overlay(&h).expect("the overlay shows");
    assert!(text.starts_with("Generating Contour1 - 25 % - "), "{text}");
    let (line, _, _) = status_text(&h.state().state, "Contour1");
    assert!(line.starts_with("Generating 25 % \u{b7} "), "the op page says it: {line}");
    progress.add_total(36); // a second pass: raw 2 %, shown stays 25 %
    h.run_steps(2);
    assert!(overlay(&h).expect("shows").contains("- 25 % -"), "the percent does not go back");
    progress.complete();
    let p = h.state().state.gen_progress().expect("still running until it lands");
    assert_eq!(p.percent, Some(99), "100 % shows only when the result lands");
    let (other, _, _) = status_text(&h.state().state, "NoSuchOp");
    assert!(!other.starts_with("Generating"), "another operation is not generating: {other}");
}

#[test]
fn the_overlay_text_says_the_step_count_when_no_total_is_known() {
    let p = GenProgress { label: "Pencil1".into(), index: 1, total: 1, secs: 2.0, steps: 7, ..GenProgress::default() };
    assert_eq!(overlay_text(&p), "Generating Pencil1 - step 7 - 2 s");
    let q = GenProgress { percent: Some(42), ..p };
    assert_eq!(overlay_text(&q), "Generating Pencil1 - 42 % - 2 s");
}

#[test]
fn cancel_sets_the_workers_flag_and_a_result_after_cancel_lands_nothing() {
    let mut h = shell_harness();
    h.run();
    let before = h.state().state.history.done_len();
    let done = GenerateOperation::new(&h.state().state.world, "Contour1").expect("the seed generates");
    let (tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    let (flag, _) = h.state().state.gen_jobs.running_handles().expect("a running job");
    h.run_steps(2);
    assert!(!flag.load(Ordering::Relaxed), "not cancelled yet");
    h.get_by_label(CANCEL).click();
    h.run_steps(2);
    assert!(flag.load(Ordering::Relaxed), "Cancel tells the worker to stop at its next cancel point");
    // The race: the worker finished just as Cancel came. Its result has
    // no listener, and a later job has a channel of its own.
    let (_tx2, rx2) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx2);
    assert!(tx.send(Ok(done)).is_err(), "the cancelled job's result is dropped");
    h.run_steps(4);
    assert_eq!(h.state().state.history.done_len(), before, "no history entry from the cancelled job");
    assert!(h.state().state.gen_jobs.busy(), "the new job still runs");
}

#[test]
fn a_real_worker_cancelled_at_once_leaves_no_toolpath() {
    let mut h = shell_harness();
    h.run();
    let st = &mut h.state_mut().state;
    st.gen_jobs.background = true;
    st.pending.push_back(CommandKind::ClearToolpath("Contour1".into()));
    st.drain_actions();
    let before = st.history.done_len();
    st.pending.push_back(CommandKind::GenerateOperation("Contour1".into()));
    st.drain_actions();
    let (flag, progress) = st.gen_jobs.running_handles().expect("the worker runs");
    st.cancel_generation();
    assert!(flag.load(Ordering::Relaxed), "the worker's flag is set");
    assert!(!st.gen_jobs.busy(), "nothing runs or waits after Cancel");
    // Give the worker time to reach a cancel point or to end.
    std::thread::sleep(Duration::from_millis(200));
    for _ in 0..5 {
        st.poll_generation();
    }
    let e = model::find_by_name(&st.world, "Contour1").expect("op");
    assert!(model::toolpath_of(&st.world, &e).is_none(), "a cancelled job never lands a path");
    assert_eq!(st.history.done_len(), before, "and writes no history");
    assert!(st.status.contains("cancelled"), "{}", st.status);
    let r = progress.reading();
    assert!(r.percent != Some(100) || r.complete, "a reading of 100 % is only a complete result");
}

/// #5955: the reading of the kit progress meter in the progress card
/// ("40%"), from its AccessKit progress node.
fn meter(h: &Harness<'static, ShellUi>) -> Option<String> {
    h.query_all_by_role(egui::accesskit::Role::ProgressIndicator).find_map(|n| n.accesskit_node().label())
}

#[test]
fn the_overlay_bar_fills_to_the_percent() {
    let mut h = shell_harness();
    h.run();
    let (_tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    let (_, progress) = h.state().state.gen_jobs.running_handles().expect("a running job");
    progress.add_total(5);
    progress.add_steps(2); // 40 %
    h.run_steps(2);
    assert_eq!(meter(&h).as_deref(), Some("40%"), "the kit meter fills to the percent");
}

#[test]
fn a_2d_job_with_no_generator_count_shows_no_percent_and_no_filled_bar() {
    let mut h = shell_harness();
    h.run();
    let (_tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    let (_, progress) = h.state().state.gen_jobs.running_handles().expect("a running job");
    // run_job's own two cancel points, both passed: the 2D generator runs.
    progress.add_job(2);
    progress.add_steps(2);
    h.run_steps(2);
    let text = overlay(&h).expect("the overlay shows");
    assert!(text.starts_with("Generating Contour1 - "), "{text}");
    assert!(!text.contains('%') && !text.contains("step"), "a 2D job never reads nearly done: {text}");
    let (line, _, _) = status_text(&h.state().state, "Contour1");
    assert!(line.starts_with("Generating \u{b7} "), "the op page says only that it works: {line}");
    // #5955: the kit meter stays empty; it never reads nearly done.
    assert_eq!(meter(&h).as_deref(), Some("0%"), "no filled meter without a count");
    // A generator that does announce its count gives the percent.
    progress.add_total(4);
    progress.add_steps(1);
    h.run_steps(2);
    assert!(overlay(&h).expect("shows").contains(" - 50 % - "), "3 of 6 steps");
    assert_eq!(meter(&h).as_deref(), Some("50%"), "the meter follows");
}

#[test]
fn a_queued_operation_says_waiting_to_generate_and_a_running_one_does_not() {
    let mut h = shell_harness();
    h.run();
    let (_tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.state_mut().state.gen_jobs.queue_for_test("Pocket9");
    let st = &h.state().state;
    assert!(st.generation_queued("Pocket9"));
    assert_eq!(st.generation_word("Pocket9").as_deref(), Some("Waiting to generate"));
    assert_eq!(st.generation_word("Contour1").as_deref(), Some("Generating"));
    assert_eq!(st.generation_word("Other"), None);
    let (line, _, _) = status_text(st, "Pocket9");
    assert!(line.starts_with("Waiting to generate \u{b7} "), "{line}");
}
