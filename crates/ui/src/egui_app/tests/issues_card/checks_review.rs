//! #5504, the safety-floor review of #5700: the Checks rows close whole
//! classes. Every warning kind that stops the post fails its row or leaves
//! its operation unjudged, so no blocking warning lets a check pass; a
//! setup without a machine keeps the program's travel from passing; the
//! rows come from a cache that `State` owns, keyed by the inputs (a still
//! frame computes nothing, a changed input computes once). The Jobs log
//! frees the ends of a deleted operation (also an end that lands after the
//! deletion) and of a replaced document; a work-offset edit recomputes the
//! cached rows.
//! Gate map: covers ui::egui_app::issues_card (check_class, checks,
//! checks_cache) and ui::gen_worker (ended).
//! Provenance: our own tests over our own UI; no HSMWorks material.

use std::sync::mpsc;

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, LoadMachine, SetSetupMachine, SetStock, SetWcsOrigin};
use camcraft_app::geometry::Point3;
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::schema::{Location, Toolpath};
use camcraft_app::stock::StockShape;

use super::super::operation_state::generate_shallow;
use super::super::pane_fold::{make_stale, seeded};
use super::super::structural::painted;
use super::*;
use crate::egui_app::issues_card::check_class::{CheckClass, class, every_kind};
use crate::egui_app::issues_card::checks::{self, Verdict};
use crate::operation_state::{OperationState, Word};
use crate::unsaved::UnsavedChoice;

/// Put `warnings` on Contour1's current path, as a generation would.
fn set_warnings(h: &mut H, warnings: Vec<camcraft_app::verify::Warning>) {
    let w = &h.state().state.world;
    let e = model::find_by_name(w, "Contour1").expect("op");
    let tp = model::toolpath_of(w, &e).expect("generated");
    e.entity_view(w).set(Toolpath::new(tp.path.clone(), warnings));
}

#[test]
fn no_warning_that_stops_the_post_lets_its_check_pass() {
    let mut h = seeded();
    generate_shallow(&mut h);
    let rows = checks::collect(&h.state().state);
    assert_eq!(rows[0].verdict, Verdict::Passed, "the clean path passes collision first: {rows:?}");
    // #6123: the checks read the live warnings, as the post does. The live
    // first-traverse recheck owns the first-traverse kinds (a cached one is
    // dropped and judged again), so they are pinned by the live case below.
    let live_owned = |w: &camcraft_app::verify::Warning| {
        matches!(w, camcraft_app::verify::Warning::FirstTraverseLow { .. } | camcraft_app::verify::Warning::FirstTraverseUnderTable { .. })
    };
    for warn in every_kind().into_iter().filter(|w| w.blocks_post() && !live_owned(w)) {
        set_warnings(&mut h, vec![warn]);
        let rows = checks::collect(&h.state().state);
        let (collision, fixture) = (&rows[0], &rows[2]);
        match class(&warn) {
            CheckClass::Collision => assert_eq!(collision.verdict, Verdict::Failed, "{warn:?}: {rows:?}"),
            CheckClass::Fixture => assert_eq!(fixture.verdict, Verdict::Failed, "{warn:?}: {rows:?}"),
            CheckClass::Unjudged => {
                assert_eq!(collision.verdict, Verdict::DidNotRun, "{warn:?}: {rows:?}");
                assert_ne!(fixture.verdict, Verdict::Passed, "{warn:?}: {rows:?}");
            }
            CheckClass::Advisory => panic!("{warn:?} stops the post, so it is no advice"),
        }
    }
}

mod live_checks;

const TOOL: &str = "EM-0400-2FL";

/// Two setups, each with one generated face, a document mill with stated
/// X/Y/Z travel, and Setup2 deliberately without a machine when `split`.
fn two_setups(split: bool) -> State {
    let mut state = State::new();
    let (w, hist) = (&state.world, &mut state.history);
    let stock = || SetStock::new(w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock");
    hist.execute(w, stock());
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    hist.execute(w, AddTool::new(w, TOOL, tool).expect("add tool"));
    let axis = |name: &str| AxisLimits { name: name.into(), travel: Some((-1000.0, 1000.0)), ..Default::default() };
    let mill = Machine { kind: Some("mill".into()), axes: vec![axis("X"), axis("Y"), axis("Z")], ..Default::default() };
    hist.execute(w, LoadMachine::new(w, "mill.mch".to_owned(), Some(mill)).expect("document machine"));
    for i in 1..=2 {
        hist.execute(w, CreateSetup::new(w, None, None).expect("setup"));
        if i > 1 {
            hist.execute(w, stock());
        }
        let name = format!("Face{i}");
        let face = OpParams::Face {
            floor_stock: 0.0,
            holes: Default::default(),
            blend_turns: false,
            blend_radius: None,
            tilt: None,
            stepover: 3.0,
            clearance_z: Height::fixed(25.0),
            cut_z: Height::fixed(19.5),
            top_z: None,
            stepdown: None,
            feed: 1200.0,
            plunge_feed: 300.0,
            climb: true,
            picks: Default::default(),
        };
        hist.execute(w, CreateOperation::new(w, &name, TOOL, SrcRef::Stock, face).expect("create"));
        hist.execute(w, GenerateOperation::new(w, &name).expect("generate"));
    }
    if split {
        hist.execute(w, SetSetupMachine::new(w, "Setup2", Some((String::new(), None))).expect("no machine"));
    }
    state
}

#[test]
fn a_setup_without_a_machine_keeps_travel_from_passing() {
    let both = checks::collect(&two_setups(false));
    assert_ne!(both[1].verdict, Verdict::Failed, "control: the mill judges both setups: {both:?}");
    let split = checks::collect(&two_setups(true));
    let travel = &split[1];
    assert_eq!(travel.verdict, Verdict::DidNotRun, "{split:?}");
    assert!(travel.cause.starts_with("1 of 2 setups have no machine"), "{travel:?}");
    assert_ne!(split[2].verdict, Verdict::Passed, "nor does fixture pass: {split:?}");
}

/// A Jobs entry for Contour1 that no state records: its worker stopped.
fn lose_contour(h: &mut H) {
    let (tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(1);
    drop(tx);
    h.run_steps(2);
    assert_eq!(h.state().state.gen_jobs.lost().len(), 1, "the stopped worker is kept");
}

#[test]
fn a_deleted_operation_frees_its_job_ends() {
    let mut h = seeded();
    lose_contour(&mut h);
    h.state_mut().state.pending.push_back(CommandKind::DeleteOperation("Contour1".into()));
    h.run_steps(3);
    assert!(model::find_by_name(&h.state().state.world, "Contour1").is_none(), "deleted");
    assert!(h.state().state.gen_jobs.lost().is_empty(), "nothing kept: {:?}", h.state().state.gen_jobs.lost());
}

#[test]
fn a_replaced_document_frees_every_job_end() {
    let mut h = seeded();
    lose_contour(&mut h);
    h.state_mut().state.pending.push_back(CommandKind::NewDocument);
    h.run_steps(2);
    crate::actions::resolve_unsaved(&mut h.state_mut().state, UnsavedChoice::DontSave);
    h.run_steps(3);
    let st = &h.state().state;
    assert!(st.gen_jobs.lost().is_empty() && st.gen_jobs.ended().is_empty(), "nothing of the old document is kept");
}

/// The review's late end: the worker of Contour1 still runs when the
/// operation is deleted, and its end (here: it stops without a result)
/// lands after the deletion. The end goes with the operation all the same.
#[test]
fn a_late_worker_end_of_a_deleted_operation_is_not_kept() {
    let mut h = seeded();
    let (tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(1);
    h.state_mut().state.pending.push_back(CommandKind::DeleteOperation("Contour1".into()));
    h.run_steps(3);
    assert!(model::find_by_name(&h.state().state.world, "Contour1").is_none(), "deleted");
    assert!(h.state().state.gen_jobs.lost().is_empty(), "nothing ended yet");
    drop(tx);
    h.run_steps(3);
    let st = &h.state().state;
    assert!(st.gen_jobs.lost().is_empty(), "the late end is not kept: {:?}", st.gen_jobs.lost());
    assert!(st.gen_jobs.ended().iter().all(|j| j.name != "Contour1"), "nor logged");
}

/// The review's stale pass: moving a setup's work offset (the undoable
/// `SetWcsOrigin`) changes no stamp, state word or machine, but the machine
/// check judges the moves in that offset. The cached rows follow it, and
/// its undo and redo, with no other edit counted (`doc_version` unchanged).
#[test]
fn a_work_offset_edit_recomputes_the_cached_travel() {
    let mut state = two_setups(false);
    assert_eq!(state.check_rows()[1].verdict, Verdict::Passed, "control: inside the stroke");
    let far = Location { pos: Point3::new(5000.0, 0.0, 0.0), ..Location::default() };
    let cmd = SetWcsOrigin::for_setup(&state.world, Some("Setup2"), far).expect("offset");
    state.history.execute(&state.world, cmd);
    let moved = checks::collect(&state);
    assert_eq!(moved[1].verdict, Verdict::Failed, "the far offset puts travel out of the stroke: {moved:?}");
    assert_eq!(state.check_rows(), moved, "the cache follows the offset");
    assert!(state.history.undo(&state.world), "undo");
    assert_eq!(state.check_rows(), checks::collect(&state), "and its undo");
    assert_eq!(state.check_rows()[1].verdict, Verdict::Passed);
    assert!(state.history.redo(&state.world), "redo");
    assert_eq!(state.check_rows(), checks::collect(&state), "and its redo");
    assert_eq!(state.check_rows()[1].verdict, Verdict::Failed);
}

/// The frame-cost rule (#2238): a still frame computes no Checks rows; a
/// changed input computes them once.
#[test]
fn the_checks_rows_compute_once_for_each_input_change() {
    let mut h = seeded();
    open_card(&mut h);
    crate::egui_app::issues_card::CardTab::Checks.set_open(&h.ctx);
    h.run_steps(2);
    h.run_steps(3);
    let still = h.state().state.checks_cache.computed();
    assert!(still >= 1, "computed for the first frame");
    h.run_steps(10);
    assert_eq!(h.state().state.checks_cache.computed(), still, "a still frame computes nothing");
    make_stale(&mut h);
    h.run_steps(3);
    assert_eq!(h.state().state.checks_cache.computed(), still + 1, "a changed input computes once");
    h.run_steps(10);
    assert_eq!(h.state().state.checks_cache.computed(), still + 1);
}

/// A mill with stated travel, loaded as the document machine.
fn with_mill(state: &mut State) {
    let axis = |name: &str| AxisLimits { name: name.into(), travel: Some((-1000.0, 1000.0)), ..Default::default() };
    let mill = Machine { kind: Some("mill".into()), axes: vec![axis("X"), axis("Y"), axis("Z")], ..Default::default() };
    let w = &state.world;
    state.history.execute(w, LoadMachine::new(w, "mill.mch".to_owned(), Some(mill)).expect("document machine"));
}

/// #6583: with nothing to check, no row fails and none passes, whether or
/// not a machine is loaded (the machine case read "The check refused").
fn assert_none_ran(rows: &[checks::CheckRow], what: &str) {
    assert_eq!(rows.len(), 3, "{what}: {rows:?}");
    for r in rows {
        assert_eq!(r.verdict, Verdict::DidNotRun, "{what}: {r:?}");
        assert!(!r.cause.contains("refused"), "{what}: {r:?}");
    }
}

#[test]
fn an_empty_project_with_a_machine_shows_no_failed_and_no_passed_check() {
    let mut state = State::new();
    with_mill(&mut state);
    let rows = checks::collect(&state);
    assert_none_ran(&rows, "empty project, machine loaded");
    assert_eq!(rows[1].cause, "No operation to check.", "{rows:?}");
}

#[test]
fn an_empty_project_without_a_machine_shows_no_failed_and_no_passed_check() {
    let rows = checks::collect(&State::new());
    assert_none_ran(&rows, "empty project, no machine");
}

#[test]
fn a_program_with_every_operation_suppressed_shows_no_failed_check() {
    let mut state = two_setups(false);
    for name in ["Face1", "Face2"] {
        state.pending.push_back(crate::state::CommandKind::SuppressOperation { name: name.into(), suppressed: true });
    }
    state.drain_actions();
    let rows = checks::collect(&state);
    assert_ne!(rows[1].verdict, Verdict::Failed, "nothing is in the program: {rows:?}");
    assert_ne!(rows[1].verdict, Verdict::Passed, "{rows:?}");
    // Collision and fixture have nothing to judge either: none passes.
    assert_none_ran(&rows, "every operation suppressed");
    for r in &rows {
        assert_eq!(r.cause, "Every operation is suppressed: nothing to check.", "{r:?}");
    }
}

#[test]
fn the_checks_tab_with_every_operation_suppressed_shows_no_passed_word() {
    let mut h = super::super::pane_fold::harness();
    h.state_mut().state = two_setups(false);
    for name in ["Face1", "Face2"] {
        h.state_mut().state.pending.push_back(crate::state::CommandKind::SuppressOperation { name: name.into(), suppressed: true });
    }
    h.run_steps(3);
    open_card(&mut h);
    crate::egui_app::issues_card::CardTab::Checks.set_open(&h.ctx);
    h.run_steps(2);
    h.run_steps(3);
    let texts: Vec<String> = painted(&h).into_iter().map(|(t, _)| t).collect();
    assert!(!texts.iter().any(|t| t.ends_with(" passed") || t.ends_with(" failed")), "{texts:?}");
    assert_eq!(texts.iter().filter(|t| t.ends_with("did not run")).count(), 3, "{texts:?}");
}

#[test]
fn the_checks_tab_of_a_fresh_project_with_a_machine_has_no_failed_word() {
    let mut h = super::super::pane_fold::harness();
    with_mill(&mut h.state_mut().state);
    h.run_steps(3);
    assert!(h.query_by_label_contains("Checks \u{b7}").is_none(), "no failed count in the tab label");
    open_card(&mut h);
    crate::egui_app::issues_card::CardTab::Checks.set_open(&h.ctx);
    h.run_steps(2);
    h.run_steps(3);
    let texts: Vec<String> = painted(&h).into_iter().map(|(t, _)| t).collect();
    assert!(!texts.iter().any(|t| t.ends_with(" failed") || t.ends_with(" passed")), "{texts:?}");
    assert!(texts.iter().any(|t| t.ends_with("did not run")), "{texts:?}");
}

/// #6583 review: suppression reaches the cache key by value. The edit here
/// does not bump `doc_version`, so only the key's own flag can see it.
#[test]
fn suppressing_an_operation_without_an_edit_revision_moves_the_checks_rows() {
    use camcraft_app::commands::EditOperationParams;
    let mut st = two_setups(false);
    assert_eq!(st.check_rows()[0].verdict, Verdict::Partial, "control: both faces are judged; a box with no part is partly checked (#8772)");
    let (computed, version) = (st.checks_cache.computed(), st.doc_version);
    for name in ["Face1", "Face2"] {
        let cmd = EditOperationParams::with_suppressed(&st.world, name, true).expect("suppress");
        st.history.execute(&st.world, cmd);
    }
    assert_eq!(st.doc_version, version, "no edit revision moved");
    let rows = st.check_rows();
    assert_eq!(rows[0].verdict, Verdict::DidNotRun, "{rows:?}");
    assert_eq!(st.checks_cache.computed(), computed + 1, "computed once for the change");
    assert!(st.history.undo(&st.world), "undo the second suppress");
    assert!(st.history.undo(&st.world), "undo the first suppress");
    assert_eq!(st.doc_version, version, "still no edit revision");
    assert_eq!(st.check_rows()[0].verdict, Verdict::Partial, "back in the program; a box with no part is partly checked (#8772)");
}

fn suppress(h: &mut H, name: &str) {
    h.state_mut().state.pending.push_back(crate::state::CommandKind::SuppressOperation { name: name.into(), suppressed: true });
    h.run_steps(3);
}

/// A harness over the two-setup program (Face1 in Setup1, Face2 in Setup2).
fn two_op_harness() -> H {
    let mut h = super::super::pane_fold::harness();
    h.state_mut().state = two_setups(false);
    h.run_steps(3);
    h
}

#[test]
fn a_partly_suppressed_program_is_judged_on_its_active_operation_only() {
    let mut h = two_op_harness();
    suppress(&mut h, "Face1");
    let rows = checks::collect(&h.state().state);
    assert_eq!(rows[0].verdict, Verdict::Partial, "control: the one active face is judged; a box with no part is partly checked (#8772): {rows:?}");
    // The active operation's generation fails: it has no current path. The
    // suppressed one has a current path, which must not stand in for it.
    let (tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Face2", rx);
    h.run_steps(1);
    let err = camcraft_app::commands::CommandError::Machining("Face2: the test refuses it".into());
    assert!(tx.send(Err(err)).is_ok());
    h.run_steps(3);
    let rows = checks::collect(&h.state().state);
    assert_eq!(rows[0].verdict, Verdict::DidNotRun, "{rows:?}");
    assert_eq!(rows[0].cause, "No operation has a current toolpath.", "{rows:?}");
    assert_ne!(rows[2].verdict, Verdict::Passed, "{rows:?}");
}

#[test]
fn a_collision_hit_on_a_suppressed_operation_still_fails_its_row() {
    let mut h = two_op_harness();
    let hit = every_kind().into_iter().find(|w| w.blocks_post() && class(w) == CheckClass::Collision).expect("a collision kind");
    {
        let w = &h.state().state.world;
        let e = model::find_by_name(w, "Face1").expect("op");
        let tp = model::toolpath_of(w, &e).expect("generated");
        e.entity_view(w).set(Toolpath::new(tp.path.clone(), vec![hit]));
    }
    suppress(&mut h, "Face1");
    let rows = checks::collect(&h.state().state);
    assert_eq!(rows[0].verdict, Verdict::Failed, "a hit is never hidden by suppression: {rows:?}");
    assert!(rows[0].cause.contains("Face1"), "{rows:?}");
}
