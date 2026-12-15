//! #6386: the Rest machining group names the earlier operations that
//! supply its stock, read from the generator's own chain (only the
//! operations that cut), and caches the read.
//! Provenance: our own page law over `camcraft_app::rest::rest_sources`.

use super::*;
use camcraft_app::cl::{Move, MoveKind, Toolpath as ClPath};
use camcraft_app::commands::GenerateOperation;
use camcraft_app::schema::Toolpath;
use camcraft_app::operation::Height;

fn set_path(state: &State, name: &str, moves: Vec<Move>) {
    let e = model::find_by_name(&state.world, name).expect("op");
    e.entity_view(&state.world).set(Toolpath::new(ClPath { moves, ..Default::default() }, Vec::new()));
}

fn a_cut() -> Vec<Move> {
    vec![Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 5.0), Point3::new(5.0, 0.0, 5.0), Some(800.0))]
}

/// "P1" (cut) and "E2" (never generated) come before "P3", the rest pass.
fn rest_after_two(rest: RestParams) -> State {
    let mut state = opened_pocket(PocketStrategy::Auto, None);
    set_path(&state, "P1", a_cut());
    for (name, rest) in [("E2", None), ("P3", Some(rest))] {
        state.history.execute(
            &state.world,
            CreateOperation::new(&state.world, name, "EM-0400-2FL", SrcRef::Stock, pocket(PocketStrategy::Auto, rest))
                .expect("operation"),
        );
    }
    state.pending.push_back(CommandKind::Select(Some("P3".into())));
    state.drain_actions();
    state.ui_target = UiTarget::Operation("P3".into());
    state.sync_ops_ui();
    state
}

fn from_ops() -> RestParams {
    RestParams { source: RestSource::PreviousOperations, ..entered() }
}

#[test]
fn the_group_names_the_earlier_operations_that_cut_and_not_the_ones_that_did_not() {
    let mut h = page(rest_after_two(from_ops()));
    h.run();
    let line = "Rest from previous operations: P1";
    assert_eq!(h.query_all_by_label(line).count(), 1, "the open group names the source once");
    assert!(h.query_by_label("Rest from previous operations: P1, E2").is_none());
    fold_rest_group(&mut h);
    assert!(h.query_by_label(line).is_some(), "folded, the same names show");

    // E2 starts to cut: it joins the list, in program order.
    set_path(h.state(), "E2", a_cut());
    h.state_mut().doc_version += 1; // a landed path bumps the revision
    h.run_steps(2);
    assert!(h.query_by_label("Rest from previous operations: P1, E2").is_some(), "a new cut is a new source");
}

#[test]
fn an_entered_tool_names_no_operation_and_a_missing_cut_says_so() {
    let mut h = page(rest_after_two(entered()));
    h.run();
    assert_eq!(h.state().frame_cache.rest_sources.builds(), 0, "an entered tool reads no chain");
    assert!(
        h.query_all_by_label("Rest from previous operations: P1").next().is_none(),
        "the entered tool reads no earlier operation"
    );

    let state = rest_after_two(from_ops());
    set_path(&state, "P1", Vec::new());
    let mut h = page(state);
    h.run();
    assert!(
        h.query_by_label("Rest from previous operations: no earlier operation has cut a path").is_some(),
        "no operation that cut: the list is empty and says so, never a stale name"
    );
}

#[test]
fn a_still_frame_walks_no_chain_and_a_moved_input_walks_it_once() {
    use camcraft_app::rest::rest_source_walks as walks;
    let mut h = page(rest_after_two(from_ops()));
    h.run_steps(3);
    let (builds, w0) = (h.state().frame_cache.rest_sources.builds(), walks());
    assert!(builds >= 1 && w0 >= 1, "the first frames read the chain");
    h.run_steps(5);
    assert_eq!((h.state().frame_cache.rest_sources.builds(), walks()), (builds, w0), "a still frame walks no chain");
    set_path(h.state(), "E2", a_cut());
    h.state_mut().doc_version += 1;
    h.run_steps(2);
    assert_eq!((h.state().frame_cache.rest_sources.builds(), walks()), (builds + 1, w0 + 1), "a moved revision walks once");
    // Another consumer at the same revision has its own list.
    let st = h.state_mut();
    let op = CreateOperation::new(&st.world, "P4", "EM-0400-2FL", SrcRef::Stock, pocket(PocketStrategy::Auto, Some(from_ops())));
    st.history.execute(&st.world, op.expect("operation"));
    h.state_mut().pending.push_back(CommandKind::Select(Some("P4".into())));
    h.state_mut().drain_actions();
    h.state_mut().ui_target = UiTarget::Operation("P4".into());
    h.state_mut().sync_ops_ui();
    h.run_steps(3);
    assert!(h.query_by_label("Rest from previous operations: P1, E2").is_some(), "the new consumer names its own list");
}

#[test]
fn a_refused_reading_shows_its_state_word_and_not_the_reason() {
    let state = rest_after_two(from_ops());
    // A turning pass that cut stands ahead: the reading refuses it.
    let e = model::find_by_name(&state.world, "P1").expect("op");
    let op = model::operation_of(&state.world, &e).expect("op");
    let params = OpParams::MultiPassTurning {
        tolerance: 0.01,
        clearance_z: Height::fixed(30.0),
        top_z: Height::fixed(16.0),
        bottom_z: Height::fixed(-16.0),
        stepdown: 0.5,
        stock_to_leave: 0.25,
        passes: 3,
        feed: 200.0,
        plunge_feed: 50.0,
        picks: Default::default(),
    };
    e.entity_view(&state.world).set(camcraft_app::schema::Operation { params, ..op });
    let mut h = page(state);
    h.run_steps(3);
    assert!(h.query_by_label("Rest from previous operations: refused").is_some(), "the state word shows");
    assert!(h.query_by_label_contains("turning pass").is_none(), "the reason stays with the Issues card");
    assert!(h.query_by_label_contains("P1").is_none(), "a refused operation is not named");
}

#[test]
fn a_draft_operation_that_does_not_exist_names_nothing_and_walks_no_chain() {
    let mut h = page(rest_after_two(from_ops()));
    let builds = h.state().frame_cache.rest_sources.builds();
    h.state_mut().op_ui.name = "Draft".into();
    h.run_steps(3);
    assert!(h.query_by_label("Rest from previous operations").is_some(), "the bare source line shows");
    assert!(h.query_by_label_contains("P1").is_none());
    assert_eq!(h.state().frame_cache.rest_sources.builds(), builds, "no read for a draft");
}

#[test]
fn a_landed_generation_bumps_the_revision_and_the_line_follows() {
    let mut h = page(rest_after_two(from_ops()));
    h.run_steps(3);
    assert!(h.query_by_label("Rest from previous operations: P1").is_some(), "only P1 cut so far");
    let st = h.state_mut();
    let before = st.doc_version;
    let generated = GenerateOperation::new(&st.world, "E2").expect("E2 generates");
    st.land_for_test("E2", Ok(generated), false);
    assert!(st.doc_version > before, "a landed path bumps the revision itself");
    h.run_steps(3);
    assert!(h.query_by_label("Rest from previous operations: P1, E2").is_some(), "the line follows the landing");
}

#[test]
fn the_chain_is_read_only_on_the_passes_tab() {
    let mut state = rest_after_two(from_ops());
    state.op_tab = sec_index("Heights");
    let mut h = page(state);
    h.run_steps(3);
    assert_eq!(h.state().frame_cache.rest_sources.builds(), 0, "no read off the Passes tab");
}
