//! #4674 (#3998, #3960): the Face and the hole kinds (Drill, Bore, Thread)
//! take the viewport pick of their Start point and Exit point. The Pick
//! button arms it on the tab of the groups, a viewport hit writes the
//! draft (the Face: the clicked point; a hole kind: the centre of the
//! hole under the click), a click on no hole writes nothing and says so by
//! name, and Apply commits through the history - undo included.
//! Provenance: our own page law; no vendor material consulted.

use super::*;

use crate::egui_app::dialog_tests::opened_with;

use camcraft_app::drilling::Hole;
use camcraft_app::pick::{FeaturePick, PickTarget};

use crate::start_exit_pick::{self, StartExitRole};

fn hit(at: [f64; 3]) -> FeaturePick {
    FeaturePick { entity: "part".into(), target: PickTarget::Face { facet: 0, face: 0, sel: None }, at, surface: None }
}

fn hole(x: f64, y: f64) -> Hole {
    Hole { xy: Point2 { x, y }, radius: 4.0, entry_z: 0.0, floor_z: -5.0, through: false, stepped: false }
}

/// The catalog tool that a `label` operation cuts with (the kind's gate).
fn fitting_tool(label: &str) -> String {
    let mut scratch = State::new();
    for (name, tool) in camcraft_app::tools::catalog() {
        scratch.history.execute(&scratch.world, camcraft_app::commands::AddTool::new(&scratch.world, name, tool).expect("tool"));
    }
    camcraft_app::operation::tool_gate::fitting_tools(&scratch.world, &KindInfo::ALL[kind(label)])
        .last()
        .cloned()
        .expect("the catalog holds a tool for the kind")
}

/// A page on a REAL operation of `label`: the world holds an operation of
/// that kind (so Apply commits - `EditOperationParams` refuses a draft of a
/// different kind), with three holes for a hole kind.
fn kind_page(label: &str) -> Harness<'static, State> {
    let mut params = crate::operations::retype(&face(), kind(label));
    if let OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } = &mut params {
        *holes = vec![hole(-10.0, 5.0), hole(0.0, 5.0), hole(10.0, 5.0)];
    }
    let mut state = opened_with(params, &fitting_tool(label));
    let world_kind = model::find_by_name(&state.world, "Op")
        .and_then(|e| model::operation_of(&state.world, &e))
        .map(|o| o.params.kind());
    assert_eq!(world_kind, Some(state.op_ui.params.kind()), "{label}: the draft is the world's kind");
    state.op_tab = start_exit_pick::pick_tab(&state.op_ui.params).expect("the kind takes a viewport pick");
    state.properties_shown = true;
    state.panels_open.properties = true;
    let mut harness = page(state);
    harness.run();
    harness
}

fn commit(h: &mut Harness<'static, State>) {
    h.get_by_label("Apply").click();
    h.run();
    h.state_mut().drain_actions();
    h.run();
}

#[test]
fn the_face_start_and_exit_pick_take_a_viewport_hit_and_undo() {
    let mut h = kind_page("Face");
    assert_eq!(h.state().op_tab, SEC_GEO, "the Face groups sit on Geometry");
    for (button, role, at) in [("Pick start", StartExitRole::Start, [12.0, -8.0, 10.0]), ("Pick exit", StartExitRole::Exit, [-9.0, 7.0, 10.0])] {
        h.get_by_label(button).click();
        h.run();
        assert_eq!(h.state().op_ui.start_exit_pick, Some(role), "{button} arms the pick");
        assert!(start_exit_pick::collecting(h.state()), "the Geometry tab of a Face collects the click");
        start_exit_pick::take(h.state_mut(), &hit(at));
        h.run();
    }
    let (start, exit) = draft(&h);
    assert!(same(start, 12.0, -8.0), "the start pick is in the draft: {start:?}");
    assert!(same(exit, -9.0, 7.0), "the exit pick is in the draft: {exit:?}");
    assert_eq!(live(h.state()), (None, None), "the world waits for Apply");
    commit(&mut h);
    assert!(same(live(h.state()).0, 12.0, -8.0) && same(live(h.state()).1, -9.0, 7.0), "Apply committed both");
    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    assert_eq!(live(h.state()), (None, None), "undo puts the automatic start and exit back");
}

#[test]
fn leaving_the_face_geometry_tab_disarms_the_pick() {
    let mut h = kind_page("Face");
    h.get_by_label("Pick start").click();
    h.run();
    assert!(start_exit_pick::collecting(h.state()));
    // Flow slice 13: the Face is on the group page; folding Geometry (only
    // Heights open) disarms it, as leaving the tab did.
    let st = h.state_mut();
    st.op_groups.show_only(st.op_ui.params.kind(), crate::egui_app::op_tabs::SEC_HEIGHTS);
    st.op_tab = crate::egui_app::op_tabs::SEC_HEIGHTS;
    h.run_steps(2);
    assert_eq!(h.state().op_ui.start_exit_pick, None, "another group disarms the pick");
}

#[test]
fn a_hole_pick_snaps_to_the_hole_centre_and_a_miss_says_so() {
    for label in ["Drill", "Bore", "Thread"] {
        let mut h = kind_page(label);
        h.get_by_label("Pick start").click();
        h.run();
        assert!(start_exit_pick::collecting(h.state()), "{label}: the groups' tab collects the click");
        // A click inside the circle, off its centre, snaps to the centre.
        start_exit_pick::take(h.state_mut(), &hit([0.8, 5.9, -2.0]));
        assert!(same(draft(&h).0, 0.0, 5.0), "{label}: the pick is the centre of the middle hole: {:?}", draft(&h).0);
        // A click on no hole writes nothing and says so by name.
        start_exit_pick::take(h.state_mut(), &hit([5.0, 5.0, 10.0]));
        assert!(same(draft(&h).0, 0.0, 5.0), "{label}: a miss leaves the earlier pick");
        let status = h.state().status.clone();
        assert!(status.contains("no hole"), "{label}: {status}");
        // The exit pick takes the last hole.
        h.run();
        h.get_by_label("Pick exit").click();
        h.run();
        start_exit_pick::take(h.state_mut(), &hit([10.5, 4.5, 0.0]));
        assert!(same(draft(&h).1, 10.0, 5.0), "{label}: the exit is the last hole: {:?}", draft(&h).1);
    }
}

/// #3960 Done-means on a real operation of each hole kind: the picked hole
/// centre is committed by Apply, and undo puts the earlier pick back.
#[test]
fn a_hole_pick_applies_to_the_operation_and_undo_restores_the_earlier_pick() {
    for label in ["Drill", "Bore", "Thread"] {
        let mut h = kind_page(label);
        assert_eq!(live(h.state()), (None, None), "{label}: no pick yet");
        // Round 1: the start is the middle hole.
        h.get_by_label("Pick start").click();
        h.run();
        start_exit_pick::take(h.state_mut(), &hit([0.8, 5.9, -2.0]));
        h.run();
        assert_eq!(live(h.state()), (None, None), "{label}: the world waits for Apply");
        commit(&mut h);
        assert!(same(live(h.state()).0, 0.0, 5.0), "{label}: Apply committed the middle hole: {:?}", live(h.state()));
        // Round 2: the start moves to the last hole, the exit to the first.
        start_exit_pick::arm(h.state_mut(), StartExitRole::Start);
        start_exit_pick::take(h.state_mut(), &hit([10.5, 4.5, 0.0]));
        start_exit_pick::arm(h.state_mut(), StartExitRole::Exit);
        start_exit_pick::take(h.state_mut(), &hit([-10.2, 5.3, 0.0]));
        h.run();
        commit(&mut h);
        let (start, exit) = live(h.state());
        assert!(same(start, 10.0, 5.0) && same(exit, -10.0, 5.0), "{label}: Apply committed both: {start:?} {exit:?}");
        // Undo brings the earlier pick back, then the automatic choice.
        let st = h.state_mut();
        assert!(st.history.undo(&st.world));
        let (start, exit) = live(h.state());
        assert!(same(start, 0.0, 5.0) && exit.is_none(), "{label}: undo restores the earlier pick: {start:?} {exit:?}");
        let st = h.state_mut();
        assert!(st.history.undo(&st.world));
        assert_eq!(live(h.state()), (None, None), "{label}: the second undo restores the automatic choice");
    }
}

#[test]
fn the_marks_show_on_the_picked_holes() {
    for label in ["Drill", "Bore", "Thread"] {
        let mut h = kind_page(label);
        assert_eq!(start_exit_pick::marks(h.state(), 1.5), (Vec::new(), Vec::new()), "{label}: no mark before a pick");
        start_exit_pick::arm(h.state_mut(), StartExitRole::Start);
        start_exit_pick::take(h.state_mut(), &hit([0.8, 5.9, -2.0]));
        start_exit_pick::arm(h.state_mut(), StartExitRole::Exit);
        start_exit_pick::take(h.state_mut(), &hit([10.5, 4.5, 0.0]));
        let (start, exit) = start_exit_pick::marks(h.state(), 1.5);
        assert_eq!(start.len(), 4, "{label}: the start hole shows its diamond");
        assert_eq!(exit.len(), 2, "{label}: the exit hole shows its X-cross");
    }
}
