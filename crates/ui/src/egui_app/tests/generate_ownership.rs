//! #4444 S2: a background result lands only while its run owns it. A new
//! request for the operation that runs takes the result over, also when
//! an edit and its undo put the operation's values back. A selection
//! change is no edit: the result still lands. A run reads its staged
//! target (the entity), for the record of its refusal.
//!
//! Gate map: covers ui::gen_worker.
//! Provenance: our own tests over our own UI; no HSMWorks material.

use std::sync::atomic::Ordering;
use std::sync::mpsc;

use camcraft_app::commands::GenerateOperation;

use super::super::*;

const OP: &str = "Contour1";

fn ready(h: &Harness<'static, ShellUi>) -> GenerateOperation {
    GenerateOperation::new(&h.state().state.world, OP).expect("the seed generates")
}

fn edited_params(h: &Harness<'static, ShellUi>) -> OpParams {
    let st = &h.state().state;
    let e = model::find_by_name(&st.world, OP).expect("the seed's op");
    let mut params = model::operation_of(&st.world, &e).expect("op").params.clone();
    if let OpParams::Contour { stepdown, .. } = &mut params {
        *stepdown = 2.5;
    }
    params
}

#[test]
fn superseded_run_cannot_land_after_edit_and_undo() {
    let mut h = shell_harness();
    h.run();
    let done = ready(&h);
    let (tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.background = true;
    h.state_mut().state.gen_jobs.run_with(OP, rx);
    let (cancel, _) = h.state().state.gen_jobs.running_handles().expect("A runs");
    let params = edited_params(&h);
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::EditOperationParams { name: OP.into(), params });
    st.drain_actions();
    st.pending.push_back(CommandKind::Undo);
    st.drain_actions();
    assert!(done.still_current(&st.world), "the values are back to A");
    // The user asks for the operation again: the new request owns it.
    st.pending.push_back(CommandKind::GenerateOperation(OP.into()));
    st.drain_actions();
    assert!(cancel.load(Ordering::Relaxed), "the old run is told to stop");
    assert!(tx.send(Ok(done)).is_err(), "the old run has no listener: it cannot land");
    st.settle();
    assert!(!st.gen_jobs.busy(), "the new run ended");
    assert!(!st.status.contains("discarded"), "{}", st.status);
    let e = model::find_by_name(&st.world, OP).expect("op");
    assert!(model::toolpath_of(&st.world, &e).is_some(), "the new run's path landed: {}", st.status);
}

#[test]
fn a_result_after_a_selection_change_still_lands() {
    let mut h = shell_harness();
    h.run();
    let done = ready(&h);
    let (tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with(OP, rx);
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::Select(Some(OP.into())));
    st.drain_actions();
    st.pending.push_back(CommandKind::Select(None));
    st.drain_actions();
    let before = st.history.done_len();
    tx.send(Ok(done)).expect("the run listens");
    h.run_steps(2);
    let st = &h.state().state;
    assert!(!st.status.contains("discarded"), "{}", st.status);
    assert_eq!(st.history.done_len(), before + 1, "the result landed as one command");
}

/// #4444 S2: a run that starts on the worker reads its staged target, so
/// its refusal cannot land on a new entity of the same name (a Delete,
/// then its Undo, while the run is out).
#[test]
fn a_background_run_reads_its_staged_target() {
    use camcraft_app::commands::GenRead;
    let mut h = shell_harness();
    h.run();
    let st = &mut h.state_mut().state;
    st.gen_jobs.background = true;
    st.generate_now_or_queue(OP.into());
    let live = model::find_by_name(&st.world, OP).expect("op");
    match st.gen_jobs.running_read() {
        Some(GenRead::Staged { entity, .. }) => assert_eq!(entity, live, "the staged entity is the live one"),
        other => panic!("the run must read its staged target: {other:?}"),
    }
    st.settle();
    assert!(!st.gen_jobs.busy(), "the run ended");
}
