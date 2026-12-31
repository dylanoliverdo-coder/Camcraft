//! An old cut in the simulation, a
//! draft whose operation is gone, and the acts that read the page's Source.
//! Gate map: covers ui::op_draft (op_draft_runs, op_draft_delete), ui::state_sync.
//! Provenance: our own tests; no vendor material.

use camcraft_app::commands::{CreateOperation, DeleteEntity, GenerateOperation};
use camcraft_app::operation::{OpStatus, SrcRef, status_of};

use super::*;
use crate::op_draft::Mode;

/// Both pockets generated, and Rough typed 25 mm deep, not applied.
fn typed() -> State {
    let mut state = two_pockets();
    for name in ["Rough", "Finish"] {
        let world = &state.world;
        state.history.execute(world, GenerateOperation::new(world, name).expect("a pocket path"));
    }
    state.doc_version += 1;
    state.sync_ops_ui();
    type_depth(&mut state, -25.0);
    state
}

fn status(state: &State, name: &str) -> OpStatus {
    model::find_by_name(&state.world, name).map(|e| status_of(&state.world, &e)).unwrap_or_else(|| panic!("no {name}"))
}

/// Another operation's page is open, or none: the edited pocket still
/// generates before the simulation or the deviation starts.
#[test]
fn no_mode_plays_the_old_path_of_an_operation_whose_page_was_left() {
    for mode in [Mode::Simulate, Mode::Deviate] {
        for close in [false, true] {
            let mut state = typed();
            if close {
                state.close_property_editor();
                state.drain_actions();
                state.sync_ops_ui();
            } else {
                open(&mut state, "Finish");
            }
            assert_eq!((depth(&state, "Rough"), status(&state, "Rough")), (-25.0, OpStatus::Stale), "applied, not generated");
            assert!(!state.page_before_mode(mode), "{mode:?}, closed {close}: the old path would play");
            assert!(state.sim.is_none() && state.program_sim.is_none() && state.status.contains("out of date"), "{}", *state.status);
            // Finish cuts after Rough, so the new path of Rough makes it old too.
            state.settle();
            assert_eq!((status(&state, "Rough"), status(&state, "Finish")), (OpStatus::Ok, OpStatus::Ok));
            assert!(state.sim.is_some() || state.program_sim.is_some(), "{mode:?}: {}", *state.status);
        }
    }
}

/// A suppressed operation is not generated for a mode and does not play.
#[test]
fn a_suppressed_operation_is_not_generated_for_the_simulation() {
    let mut state = typed();
    open(&mut state, "Finish");
    run(&mut state, CommandKind::SuppressOperation { name: "Rough".into(), suppressed: true });
    assert!(state.page_before_mode(Mode::Simulate), "nothing to wait for: {}", *state.status);
    state.drain_actions();
    assert_eq!(status(&state, "Rough"), OpStatus::Stale);
    assert_eq!(crate::egui_app::shell::sim_script(&state).ops, ["Finish"]);
}

/// An agent deletes the operation of the page and makes another one with its
/// name: the old edits do not land on it.
#[test]
fn the_edits_of_a_deleted_operation_do_not_land_on_another_of_its_name() {
    let mut state = two_pockets();
    type_depth(&mut state, -25.0);
    let params = live(&state, "Finish").params;
    let gone = DeleteEntity::new(&state.world, "Rough").expect("deleted");
    state.history.execute(&state.world, gone);
    state.doc_version += 1;
    crate::actions::target(&mut state, UiTarget::Stock);
    state.pending.push_back(CommandKind::Select(None));
    state.drain_actions();
    state.sync_ops_ui();
    let new = CreateOperation::new(&state.world, "Rough", TOOL, SrcRef::Stock, params).expect("another Rough");
    state.history.execute(&state.world, new);
    state.doc_version += 1;
    state.sync_ops_ui();
    state.drain_actions();
    assert!(!state.has_page_edits());
    open(&mut state, "Finish");
    assert_eq!(depth(&state, "Rough"), -5.0, "the number of the new operation");
}

/// The holes are looked for with the edits of the page in the document; edits
/// that it refuses stop the search and stay on the page.
#[test]
fn detect_holes_stops_on_refused_edits_and_keeps_them() {
    let mut state = two_pockets();
    type_depth(&mut state, 5.0); // above its top
    let before = live(&state, "Rough");
    state.detect_holes("Rough");
    state.drain_actions();
    assert_eq!(live(&state, "Rough"), before, "nothing was stored");
    assert!(state.has_page_edits() && state.status.contains("holes not detected"), "{}", *state.status);
}

/// A pick is a later word than the edits on the page, so they go in first.
#[test]
fn a_pick_waits_for_the_edits_of_the_page() {
    let mut state = two_pockets();
    type_depth(&mut state, -25.0);
    run(&mut state, CommandKind::SetOperationGeometry { name: "Rough".into(), items: Vec::new() });
    assert_eq!(depth(&state, "Rough"), -25.0, "{}", *state.status);
}

/// A Face whose cut is above its first level. The page shows program Z,
/// so the refusal has program Z too, and the cut's row has the mark; a floor
/// allowance without a first level marks its own row.
#[test]
fn a_refused_face_speaks_the_numbers_of_the_page_and_marks_its_row() {
    let mut state = two_pockets();
    run(&mut state, CommandKind::SetWcs { pos: [0.0, 0.0, 22.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    let face = |top: Option<f64>, cut: f64, floor: f64| {
        let mut params = seed_params(OpType::Face.ordinal());
        if let OpParams::Face { clearance_z, top_z, cut_z, stepdown, floor_stock, .. } = &mut params {
            (*clearance_z, *top_z, *cut_z) = (Height::fixed(60.0), top.map(Height::fixed), Height::fixed(cut));
            (*stepdown, *floor_stock) = (Some(1.0), floor);
        }
        params
    };
    let made = CreateOperation::new(&state.world, "Top", TOOL, SrcRef::Stock, face(Some(20.0), 19.0, 0.0)).expect("a Face");
    state.history.execute(&state.world, made);
    state.doc_version += 1;
    open(&mut state, "Top");
    state.op_ui.params = face(Some(20.0), 21.0, 0.0);
    state.apply_operation_params("Top");
    let mark = |s: &State| s.op_page.mark.as_ref().and_then(|(_, m)| m.label);
    assert!(state.status.contains("Top Z (first cut level) at Z -2.000 is below Cut Z at Z -1.000"), "{}", *state.status);
    assert_eq!(mark(&state), Some("Cut Z"));
    state.discard_page_edits();
    state.op_ui.params = face(None, 19.0, 0.5);
    state.apply_operation_params("Top");
    assert!(state.status.contains("not applied"), "{}", *state.status);
    assert_eq!(depth(&state, "Rough"), -5.0);
    assert!(matches!(mark(&state), Some("Floor stock" | "Top Z")), "{:?}", mark(&state));
}

/// Apply and then a click on another row in one frame: the edits land once,
/// as the queued command, and not again from the page that was left.
#[test]
fn apply_then_a_click_away_lands_the_edits_once() {
    let mut state = two_pockets();
    type_depth(&mut state, -25.0);
    let steps = state.history.done_len();
    assert!(state.apply_open_page("Apply"));
    crate::actions::target(&mut state, UiTarget::Operation("Finish".into()));
    state.pending.push_back(CommandKind::Select(Some("Finish".into())));
    for _ in 0..2 {
        state.drain_actions();
        state.sync_ops_ui();
    }
    assert_eq!(depth(&state, "Rough"), -25.0);
    assert_eq!(state.history.done_len(), steps + 1, "one undo step, not two");
}

/// A delete of another operation keeps the draft of the page that stays: it is
/// not put away with that delete.
#[test]
fn the_delete_of_another_operation_leaves_the_draft_on_its_page() {
    let mut state = two_pockets();
    open(&mut state, "Rough");
    type_depth(&mut state, -25.0);
    run(&mut state, CommandKind::DeleteByName("Finish".into()));
    assert!(model::find_by_name(&state.world, "Finish").is_none());
    assert!(state.op_page.deleted.is_empty(), "no draft is kept for a delete that did not take its operation");
    assert!(state.has_page_edits(), "the edit of Rough is still pending");
}

/// A Face whose first level equals its cut has no order to refuse: the page
/// says nothing of the planes.
#[test]
fn a_face_with_equal_planes_has_no_order_refusal() {
    let mut state = two_pockets();
    let mut params = seed_params(OpType::Face.ordinal());
    if let OpParams::Face { clearance_z, top_z, cut_z, stepdown, .. } = &mut params {
        (*clearance_z, *top_z, *cut_z, *stepdown) = (Height::fixed(60.0), Some(Height::fixed(20.0)), Height::fixed(20.0), Some(1.0));
    }
    let made = CreateOperation::new(&state.world, "Top", TOOL, SrcRef::Stock, params.clone()).expect("a Face");
    state.history.execute(&state.world, made);
    state.doc_version += 1;
    open(&mut state, "Top");
    assert_eq!(crate::feedback::face_order(&state.world, None, &state.op_ui), None);
    let OpParams::Face { cut_z, .. } = &mut state.op_ui.params else { panic!("a Face page") };
    *cut_z = Height::fixed(21.0);
    assert!(crate::feedback::face_order(&state.world, None, &state.op_ui).is_some(), "a cut above the first level is refused");
}

/// A refusal that stands keeps the line: the words of an applied edit do not
/// cover it.
#[test]
fn the_line_of_an_applied_edit_does_not_cover_a_standing_refusal() {
    let mut state = two_pockets();
    state.refuse(crate::state::ErrorScope::Operation, "generation refused: test".to_owned());
    state.op_page.note = Some("Rough: 1 edit applied".to_owned());
    state.say_applied_edits();
    assert!(!state.status.contains("applied"), "{}", *state.status);
    state.feedback = None;
    state.op_page.note = Some("Rough: 1 edit applied".to_owned());
    state.say_applied_edits();
    assert!(state.status.contains("Rough: 1 edit applied"), "without a refusal the line is said: {}", *state.status);
}

/// A suppressed operation with a current path does not play.
#[test]
fn a_suppressed_operation_does_not_play() {
    let mut state = typed();
    state.discard_page_edits();
    let played = |s: &State| crate::egui_app::shell::sim_script(s).ops;
    assert!(played(&state).iter().any(|n| n == "Finish"), "{:?}", played(&state));
    run(&mut state, CommandKind::SuppressOperation { name: "Finish".into(), suppressed: true });
    assert!(!played(&state).iter().any(|n| n == "Finish"), "{:?}", played(&state));
    assert!(played(&state).iter().any(|n| n == "Rough"), "the rest plays");
}


/// A waiting mode does not ask again for an operation whose path could not be
/// made: it is left out and named, and the mode starts.
#[test]
fn a_waiting_mode_does_not_ask_again_for_an_operation_that_failed() {
    let mut state = typed();
    state.discard_page_edits();
    let entity = model::find_by_name(&state.world, "Finish").expect("Finish");
    let mut broken = live(&state, "Finish");
    if let OpParams::Pocket { bottom_z, .. } = &mut broken.params {
        bottom_z.offset = 30.0; // above the top, written past the door
    }
    broken.stamp = None;
    entity.entity_view(&state.world).set(broken);
    run(&mut state, CommandKind::GenerateOperation("Finish".into()));
    state.settle();
    assert!(camcraft_app::operation::failure_of(&state.world, &entity).is_some(), "Finish failed: {}", *state.status);
    state.op_page.then = Some((Vec::new(), Mode::Simulate));
    state.start_waiting_mode();
    assert!(!state.pending.iter().any(|c| matches!(c, CommandKind::GenerateOperation(n) if n == "Finish")), "asked again");
    assert!(state.sim.is_some() && state.status.contains("Finish is left out"), "{}", *state.status);
}

/// A mode waits while the path of its operation is being made, also when no
/// command of it is queued any more.
#[test]
fn a_mode_waits_while_a_path_is_made() {
    let mut state = typed();
    state.discard_page_edits();
    let (tx, rx) = std::sync::mpsc::channel();
    state.gen_jobs.run_with("Rough", rx);
    state.op_page.then = Some((vec!["Rough".to_owned()], Mode::Simulate));
    state.start_waiting_mode();
    assert!(state.sim.is_none() && state.op_page.then.is_some(), "it waits: {}", *state.status);
    drop(tx);
}

/// A kept draft whose history step is gone is dropped.
#[test]
fn a_kept_draft_of_a_step_that_is_gone_is_dropped() {
    let mut state = two_pockets();
    open(&mut state, "Rough");
    state.op_page.deleted.insert(9_999, state.op_ui.clone());
    state.keep_deleted_draft(None);
    assert!(state.op_page.deleted.is_empty(), "{:?}", state.op_page.deleted.keys().collect::<Vec<_>>());
}
